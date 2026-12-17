//! Claude Code's chats (#171 phase 5: one of the agents' kinds). Each config folder on this machine (`~/.claude`,
//! `~/.claude-*`) is a profile with its own MCP servers: Connect adds Artoo's to every one with `claude mcp add`, the
//! skill beside it and the hook that keeps a chat's watcher running (`crate::hook`), so it listens by itself;
//! Disconnect takes the three back. Its transcripts name a chat and say which chats in a folder were used lately.

use crate::agents::{self, Bus};
use crate::hook;
use artoo_agents_api::provider::{Me, Provider};
use std::io::BufRead;
use std::path::{Path, PathBuf};

/// Claude Code, as the agents offer it.
pub(crate) struct ClaudeCode;

impl Provider for ClaudeCode {
    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn me(&self) -> Option<Me> {
        me(None)
    }

    fn title(&self, me: &Me) -> String {
        me.config
            .as_deref()
            .and_then(|c| transcript(c, &me.session))
            .map(|t| title(&t))
            .unwrap_or_default()
    }

    fn connects(&self) -> Option<&'static str> {
        Some(
            "Adds Artoo's MCP server, its skill and its hook to every Claude Code profile; a chat already open needs a restart.",
        )
    }

    fn connect(&self) -> Result<String, String> {
        connect()
    }

    fn disconnect(&self) -> Result<String, String> {
        disconnect()
    }

    fn found(&self) -> Option<String> {
        let profiles = profiles()
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join(", ");
        Some(if profiles.is_empty() {
            "No Claude Code profile found.".to_owned()
        } else {
            format!("Profiles: {profiles}")
        })
    }

    fn add_command(&self, server: &str) -> String {
        format!("claude mcp add -s user artoo -- {server}")
    }

    fn connected_as_gitlance(&self) -> bool {
        profiles().iter().any(|p| {
            !connected(p)
                && p.join("skills")
                    .join(agents::OLD_NAME)
                    .join("SKILL.md")
                    .is_file()
        })
    }

    fn chats(&self, root: &Path) -> Vec<(String, String)> {
        chats(root)
    }

    fn program(&self) -> Option<&'static str> {
        Some("claude")
    }

    fn beat(&self, project: &Path) {
        if let Some(bus) = Bus::new() {
            beat(&bus, project);
        }
    }
}

/// The chats of `project` that closed while they slept are over: no watcher is left to say so.
fn beat(bus: &Bus, project: &Path) {
    let closed = |c: &agents::Chat| c.asleep() && c.pid != 0 && !crate::platform::alive(c.pid);
    for chat in bus.chats(project).into_iter().filter(closed) {
        bus.end(&chat.session, |now| now.asleep() && now.pid == chat.pid);
    }
}

/// The chat this program runs in, from its environment: an MCP server's, a command's, a hook's; `session` the one a
/// hook was told, over the environment's.
pub(crate) fn me(session: Option<String>) -> Option<Me> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let session = session.or_else(|| var("CLAUDE_CODE_SESSION_ID"))?;
    let pid = var("CLAUDE_PID").and_then(|p| p.parse().ok()).unwrap_or(0);
    let config = var("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".claude")));
    Some(Me {
        session,
        pid,
        config,
    })
}

/// Whether nobody is at the session this program runs in: `claude -p` or a program's own (the Agent SDK). It ends with
/// its last turn, and Claude Code holds it open while a background hook or command still runs (seen with 2.1.351: a
/// `claude -p` with a watcher never returned), so nothing listens there.
pub(crate) fn unattended() -> bool {
    let var = |name: &str| std::env::var(name).ok();
    nobody_at(
        var("CLAUDE_CODE_SESSION_ATTENDED").as_deref(),
        var("CLAUDE_CODE_ENTRYPOINT").as_deref(),
    )
}

/// `unattended` from what Claude Code says: whether it is attended, else (an older one) how it was started.
fn nobody_at(attended: Option<&str>, entry: Option<&str>) -> bool {
    match attended {
        Some(attended) => attended == "0",
        None => entry.is_some_and(|e| e.starts_with("sdk")),
    }
}

/// Whether the chat this program runs in has its watcher from the hook.
pub(crate) fn hooked_here() -> bool {
    me(None)
        .and_then(|me| me.config)
        .is_some_and(|profile| hook::runs(&profile))
}

/// Chat `session`'s transcript in config folder `config`, to name it by its first message.
fn transcript(config: &Path, session: &str) -> Option<PathBuf> {
    std::fs::read_dir(config.join("projects"))
        .ok()?
        .flatten()
        .map(|dir| dir.path().join(format!("{session}.jsonl")))
        .find(|f| f.is_file())
}

/// Claude Code's chats in `root` that are not listening: from its transcripts, touched in the last
/// day, newest first, as (session, title). Each config folder (`~/.claude`, `~/.claude-*`) counts.
pub(crate) fn chats(root: &Path) -> Vec<(String, String)> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    let folder = folder(root);
    let mut found: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
    for config in std::fs::read_dir(&home).into_iter().flatten().flatten() {
        let name = config.file_name().to_string_lossy().into_owned();
        if name != ".claude" && !name.starts_with(".claude-") {
            continue;
        }
        let dir = config.path().join("projects").join(&folder);
        for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_none_or(|x| x != "jsonl") {
                continue;
            }
            let Ok(modified) = file.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let day = std::time::Duration::from_secs(24 * 3600);
            if modified.elapsed().is_ok_and(|age| age > day) {
                continue;
            }
            let session = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            found.push((modified, session, path));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found
        .into_iter()
        .take(8)
        .map(|(_, session, path)| (session, title(&path)))
        .collect()
}

/// Where Claude Code keeps the transcripts of chats started in `dir`: the path with every
/// character but letters and digits made `-`. A repository's root ends in `/` (libgit2's workdir),
/// a chat's folder does not, so the path is taken by its parts.
pub(crate) fn folder(dir: &Path) -> String {
    dir.components()
        .collect::<PathBuf>()
        .display()
        .to_string()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

/// A chat nothing was said in yet, by `title`.
pub(crate) const UNTITLED: &str = "A chat without messages yet";

/// A chat's first message, shortened: what the person asked it first. Read line by line, as the hook asks at every
/// message and a transcript grows long.
pub(crate) fn title(transcript: &Path) -> String {
    let lines = std::fs::File::open(transcript).map(|f| std::io::BufReader::new(f).lines());
    for line in lines.into_iter().flatten().take(400).map_while(Result::ok) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if value["type"] != "user" {
            continue;
        }
        let content = &value["message"]["content"];
        let text = match content {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(parts) => parts
                .iter()
                .filter(|p| p["type"] == "text")
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join(" "),
            _ => String::new(),
        };
        if let Some(said) = said(&text) {
            return said;
        }
    }
    UNTITLED.to_owned()
}

/// A message as a chat is named by it, shortened; none for one the person did not write.
pub(crate) fn said(text: &str) -> Option<String> {
    let said = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // Commands, hooks and reminders are written in tags; the person's words are not.
    let written = !said.is_empty() && !said.starts_with('<') && !said.starts_with("Caveat:");
    written.then(|| shorten(&said, 60))
}

fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Claude Code's config folders on this machine: `~/.claude` and every `~/.claude-*` profile
/// (`CLAUDE_CONFIG_DIR`), each with its own MCP servers.
pub(crate) fn profiles() -> Vec<PathBuf> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(&home)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (name == ".claude" || name.starts_with(".claude-"))
                && e.path().join("projects").is_dir()
        })
        .map(|e| e.path())
        .collect();
    found.sort();
    found
}

/// The `claude` program: on the PATH, or where its installers put it (an app opened from the
/// Finder does not get the shell's PATH).
fn program() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let known = [
        home.join(".local/bin/claude"),
        home.join(".claude/local/claude"),
        PathBuf::from("/opt/homebrew/bin/claude"),
        PathBuf::from("/usr/local/bin/claude"),
    ];
    let on_path = std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join("claude"))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    on_path.into_iter().chain(known).find(|p| p.is_file())
}

/// The skill written beside the server in each Claude Code profile (#158): when to open the changes for the
/// reviewer, kept in the agent's context apart from the server's instructions, which come once.
pub(crate) const SKILL: &str = include_str!("../../../assets/skills/artoo/SKILL.md");

/// Writes the skill into a Claude Code profile, replacing an older one: `<profile>/skills/artoo/SKILL.md`.
pub(crate) fn write_skill(profile: &Path) -> std::io::Result<()> {
    let dir = profile.join("skills").join("artoo");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("SKILL.md"), SKILL)
}

/// Whether Artoo connected Claude Code profile `profile`: its skill is there.
pub(crate) fn connected(profile: &Path) -> bool {
    profile.join("skills/artoo/SKILL.md").is_file()
}

/// How much of Artoo is in a Claude Code profile: all its parts, some of them, or none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Link {
    Whole,
    Partly,
    Not,
}

/// Whether profile `profile` has Artoo's MCP server: `artoo` among the `mcpServers` of the profile's `.claude.json`
/// (`~/.claude`'s sits beside it in the home folder, a `CLAUDE_CONFIG_DIR` profile's inside it).
pub(crate) fn has_server(profile: &Path) -> bool {
    let mut files = vec![profile.join(".claude.json")];
    if profile.file_name().is_some_and(|n| n == ".claude") {
        files.extend(profile.parent().map(|home| home.join(".claude.json")));
    }
    files.iter().any(|f| {
        std::fs::read_to_string(f)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .is_some_and(|v| v["mcpServers"]["artoo"].is_object())
    })
}

/// Artoo's parts in a Claude Code profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Parts {
    pub server: bool,
    pub skill: bool,
    /// The hook that keeps a chat's watcher running; not there in a profile connected before Artoo had it.
    pub hook: bool,
}

impl Parts {
    pub fn of(profile: &Path) -> Self {
        Self {
            server: has_server(profile),
            skill: connected(profile),
            hook: hook::has(profile),
        }
    }

    pub fn link(self) -> Link {
        match (self.server, self.skill, self.hook) {
            (true, true, true) => Link::Whole,
            (false, false, false) => Link::Not,
            _ => Link::Partly,
        }
    }
}

/// Whether a profile was connected before Artoo had its hook: connecting again adds it.
pub(crate) fn connected_without_hook() -> bool {
    (profiles().iter())
        .map(|p| Parts::of(p))
        .any(|p| p.server && p.skill && !p.hook)
}

/// Takes Artoo out of every Claude Code profile: its server, its skill and its hook, nothing else. Returns what
/// happened, per profile.
fn disconnect() -> Result<String, String> {
    let claude = program();
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for profile in profiles() {
        if Parts::of(&profile).link() == Link::Not {
            continue;
        }
        let name = profile
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // The hook first: it is what runs by itself.
        let hook = hook::remove(&profile);
        if let Some(claude) = &claude {
            let mut remove = std::process::Command::new(claude);
            remove.args(["mcp", "remove", "-s", "user", "artoo"]);
            in_profile(&mut remove, &profile);
            let _ = remove.output();
        }
        let _ = std::fs::remove_dir_all(profile.join("skills").join("artoo"));
        match hook {
            Err(why) => failed.push(format!("{name}: {why}")),
            Ok(()) if has_server(&profile) => failed.push(format!(
                "{name}: its MCP server is still there; `claude mcp remove -s user artoo` takes it out"
            )),
            Ok(()) => done.push(name),
        }
    }
    if !failed.is_empty() {
        return Err(failed.join("; "));
    }
    if done.is_empty() {
        return Err("no Claude Code profile has Artoo.".into());
    }
    Ok(format!("Disconnected: {}.", done.join(", ")))
}

/// `command` run in `profile`; `~/.claude` is the default one, no variable names it.
fn in_profile(command: &mut std::process::Command, profile: &Path) {
    if profile.file_name().is_some_and(|n| n != ".claude") {
        command.env("CLAUDE_CONFIG_DIR", profile);
    }
}

/// Adds Artoo's MCP server to every Claude Code profile, for every project (user scope),
/// replacing an older entry, the skill and the hook beside it. Returns what happened, per profile.
pub(crate) fn connect() -> Result<String, String> {
    let claude = program().ok_or("Claude Code's `claude` was not found.")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let version = (std::process::Command::new(&claude)
        .arg("--version")
        .output())
    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    .unwrap_or_default();
    let hooks = hook::runs_on(&version);
    let profiles = profiles();
    let mut done = Vec::new();
    for profile in &profiles {
        // GitLance's entry too, the name Artoo had: its program may be gone.
        for name in ["artoo", agents::OLD_NAME] {
            let mut remove = std::process::Command::new(&claude);
            remove.args(["mcp", "remove", "-s", "user", name]);
            in_profile(&mut remove, profile);
            let _ = remove.output();
        }
        let mut add = std::process::Command::new(&claude);
        add.args(["mcp", "add", "-s", "user", "artoo", "--"])
            .arg(&exe)
            .arg("mcp");
        in_profile(&mut add, profile);
        let out = add.output().map_err(|e| e.to_string())?;
        let name = profile
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if out.status.success() {
            write_skill(profile).map_err(|e| format!("{name}: {e}"))?;
            if hooks {
                hook::add(profile, &exe.display().to_string())
                    .map_err(|e| format!("{name}: {e}"))?;
            }
            let _ = std::fs::remove_dir_all(profile.join("skills").join(agents::OLD_NAME));
            done.push(name);
        } else {
            return Err(format!(
                "{name}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    if done.is_empty() {
        return Err("No Claude Code profile found (~/.claude).".into());
    }
    let done = done.join(", ");
    Ok(if hooks {
        format!(
            "Connected: {done}. A chat listens from the next message written in it; one already open needs a restart for Artoo's tools."
        )
    } else {
        format!(
            "Connected: {done}, without the hook that lets chats listen by themselves: Claude Code {version} is too old for it. Update it and connect again."
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transcript_is_named_by_the_first_thing_said() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("s.jsonl");
        std::fs::write(
            &file,
            [
                r#"{"type":"summary","summary":"x"}"#,
                r#"{"type":"user","message":{"role":"user","content":"<command-name>/clear</command-name>"}}"#,
                r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"Fix the   login flow on mobile"}]}}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        assert_eq!(title(&file), "Fix the login flow on mobile");
        assert_eq!(folder(Path::new("/Users/a/My.Repo")), "-Users-a-My-Repo");
        // A repository's root as the app has it, with its `/`.
        assert_eq!(folder(Path::new("/Users/a/My.Repo/")), "-Users-a-My-Repo");
    }

    #[test]
    fn the_skill_is_written_into_a_profile_and_names_the_moments() {
        let profile = tempfile::tempdir().unwrap();
        write_skill(profile.path()).unwrap();
        // Again, over an older one.
        write_skill(profile.path()).unwrap();
        let file = profile.path().join("skills/artoo/SKILL.md");
        let text = std::fs::read_to_string(file).unwrap();
        let (_, front) = text.split_once("---\n").unwrap();
        let (front, _) = front.split_once("\n---").unwrap();
        assert!(front.contains("name: artoo"));
        for moment in ["after a commit", "rewritten", "addressed", "to approve"] {
            assert!(front.contains(moment), "{moment}");
        }
    }

    #[test]
    fn a_profile_is_connected_partly_or_not_from_its_parts() {
        let profile = tempfile::tempdir().unwrap();
        let p = profile.path();
        let state = || (Parts::of(p).link(), Parts::of(p));
        let parts = |server, skill, hook| Parts {
            server,
            skill,
            hook,
        };
        // None of them.
        assert_eq!(state(), (Link::Not, parts(false, false, false)));
        // The skill only.
        write_skill(p).unwrap();
        assert_eq!(state(), (Link::Partly, parts(false, true, false)));
        // The server too: as it was connected before the hook, still partly, so Connect is offered.
        std::fs::write(
            p.join(".claude.json"),
            r#"{"mcpServers":{"artoo":{"command":"artoo","args":["mcp"]}}}"#,
        )
        .unwrap();
        assert_eq!(state(), (Link::Partly, parts(true, true, false)));
        // All three.
        hook::add(p, "/x/Artoo").unwrap();
        assert_eq!(state(), (Link::Whole, parts(true, true, true)));
        // Another server is not Artoo's.
        std::fs::remove_dir_all(p.join("skills")).unwrap();
        hook::remove(p).unwrap();
        std::fs::write(p.join(".claude.json"), r#"{"mcpServers":{"other":{}}}"#).unwrap();
        assert_eq!(state(), (Link::Not, parts(false, false, false)));
    }

    #[test]
    fn nobody_is_at_a_headless_run_and_someone_at_a_chat() {
        assert!(nobody_at(Some("0"), Some("sdk-cli")));
        assert!(!nobody_at(Some("1"), Some("cli")));
        assert!(!nobody_at(Some("1"), Some("claude-vscode")));
        assert!(nobody_at(None, Some("sdk-ts")) && !nobody_at(None, Some("cli")));
        assert!(!nobody_at(None, None));
    }

    #[test]
    fn a_chat_closed_while_it_slept_is_over_and_one_open_sleeps_on() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        child.wait().unwrap();
        for (session, pid) in [("closed", child.id()), ("open", std::process::id())] {
            bus.listen(&agents::Chat {
                session: session.into(),
                project: "/p".into(),
                pid,
                watcher: 1,
                beat: agents::now(),
                life: agents::Life::Asleep,
                ..Default::default()
            })
            .unwrap();
        }
        beat(&bus, Path::new("/p"));
        assert_eq!(bus.chat("closed").unwrap().life, agents::Life::Ended);
        assert!(bus.chat("open").unwrap().asleep());
    }
}
