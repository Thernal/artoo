//! Google's Antigravity CLI, `agy` (the owner, 2026-12-31): one of the agents' kinds. Connect adds Artoo's MCP server
//! with `agy mcp add`, the skill, and a hook in `~/.gemini/config/hooks.json`; Disconnect takes the three back.
//!
//! A chat listens as Claude Code's do by hand: the agent runs `agent-watch` in the background, and Antigravity wakes an
//! idle conversation when a background command ends (seen with 1.6.6, a daemon one too: one that is no daemon would
//! hold `agy -p` open). It asks the agent for that itself: Antigravity runs the hook before every model call, and at the
//! first of a turn, where no watcher runs, the hook puts a line in front of the model saying to start it — the turn the
//! watcher's end began included. An MCP server's instructions reach the model only as a file it may read, so that line
//! and the skill say all there is to know.
//!
//! A command it runs has the conversation in its environment, the hook too; the MCP server has nothing, so it goes by
//! the process that started it, which the watcher registered.

use crate::agents::Bus;
use crate::claude::{self, Link};
use crate::hook;
use artoo_agents_api::provider::{Me, Provider};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The agent's name on the bus.
pub(crate) const AGENT: &str = "Antigravity";

/// What it cannot do yet, where a chat of it is picked and where it is connected.
const LIMITS: &str = "Antigravity's CLI (agy) alone: its desktop app is not seen. A chat listens from its next message; unless its rules allow them, Antigravity asks you before it runs Artoo's watcher and tools.";

/// How it is told to run the watcher: its command tool's own words.
pub(crate) const RUN: &str =
    "with run_command, IsDaemon true and WaitMsBeforeAsync 500, and do not wait for it";

/// What the hook is run with; `agent-watch`'s, so the program has one mode for all that listens.
pub(crate) const HOOK_ARG: &str = "--antigravity";

/// The Antigravity CLI, as the agents offer it.
pub(crate) struct Antigravity;

impl Provider for Antigravity {
    fn name(&self) -> &'static str {
        AGENT
    }

    fn me(&self) -> Option<Me> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        // A subagent's work is its conversation's: the reviewer writes to the chat the person sees.
        let session =
            var("ANTIGRAVITY_ROOT_CONVERSATION_ID").or_else(|| var("ANTIGRAVITY_CONVERSATION_ID"));
        let agent = running();
        let pid = agent.as_ref().map_or(0, |(pid, _)| *pid);
        let session = match session {
            Some(session) => session,
            // The MCP server: the chat its process registered last.
            None => (Bus::new()?.latest_of(pid, AGENT)).map(|c| c.session)?,
        };
        Some(Me {
            session,
            pid,
            config: var("ANTIGRAVITY_APP_DATA_DIR")
                .map(PathBuf::from)
                .or_else(|| Some(std::env::home_dir()?.join(".gemini/antigravity-cli"))),
        })
    }

    fn title(&self, me: &Me) -> String {
        (me.config.as_deref())
            .map(|data| {
                data.join("brain")
                    .join(&me.session)
                    .join(".system_generated/logs/transcript.jsonl")
            })
            .map(|file| title(&file))
            .unwrap_or_default()
    }

    fn connects(&self) -> &'static str {
        "Adds Artoo's MCP server, its skill and its hook to Antigravity's CLI; a chat already open needs a restart."
    }

    fn connect(&self) -> Result<String, String> {
        connect()
    }

    fn disconnect(&self) -> Result<String, String> {
        disconnect()
    }

    fn found(&self) -> Option<String> {
        Some(match installed() {
            true => "Found in ~/.gemini".to_owned(),
            false => "Not found (~/.gemini/antigravity-cli)".to_owned(),
        })
    }

    fn limits(&self) -> Option<&'static str> {
        Some(LIMITS)
    }

    fn add_command(&self, server: &str) -> String {
        format!("agy mcp add artoo -- {server}")
    }

    /// Artoo had its name before it knew Antigravity.
    fn connected_as_gitlance(&self) -> bool {
        false
    }
}

/// Antigravity's folder for what every conversation has: servers, skills, hooks.
fn config() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join(".gemini/config"))
}

/// Whether the CLI is on this machine: its program, or the folder it keeps once it ran.
pub(crate) fn installed() -> bool {
    let kept = std::env::home_dir().is_some_and(|h| h.join(".gemini/antigravity-cli").is_dir());
    kept || program().is_some()
}

/// The `agy` program; an app started from the Finder has no shell's PATH.
fn program() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let known = [
        home.join(".local/bin/agy"),
        PathBuf::from("/opt/homebrew/bin/agy"),
        PathBuf::from("/usr/local/bin/agy"),
    ];
    let on_path = std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join("agy"))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    on_path.into_iter().chain(known).find(|p| p.is_file())
}

/// How much of Artoo is in Antigravity: its server, its skill and its hook.
pub(crate) fn link() -> Link {
    config().map_or(Link::Not, |c| link_in(&c))
}

fn link_in(config: &Path) -> Link {
    match (
        has_server(config),
        claude::connected(config),
        hook::has_named(&hooks(config)),
    ) {
        (true, true, true) => Link::Whole,
        (false, false, false) => Link::Not,
        _ => Link::Partly,
    }
}

fn hooks(config: &Path) -> PathBuf {
    config.join("hooks.json")
}

fn has_server(config: &Path) -> bool {
    std::fs::read_to_string(config.join("mcp_config.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v["mcpServers"]["artoo"].is_object())
}

/// The skill, its words on who starts the watcher Antigravity's.
fn skill() -> String {
    let head = "## The reviewer's comments\n\n";
    let Some((before, rest)) = claude::SKILL.split_once(head) else {
        return claude::SKILL.to_owned();
    };
    let after = rest.split_once("\n\n").map_or("", |(_, after)| after);
    format!(
        "{before}{head}They reach this chat through Artoo's watcher, a command in the background whose end wakes you. \
Artoo's hook tells\nyou when to start it, and with which command: run it {RUN}. Do not start it unasked.\n\n{after}"
    )
}

/// The hook's one line in `hooks.json`, run by a shell.
fn hook_of(exe: &str) -> Value {
    json!({"PreInvocation": [
        {"type": "command", "command": format!("\"{exe}\" agent-watch {HOOK_ARG}"), "timeout": 10}
    ]})
}

/// Artoo's server, skill and hook put into Antigravity, older ones replaced: what happened, or why it did not.
fn connect() -> Result<String, String> {
    let agy = program().ok_or("Antigravity's `agy` was not found.")?;
    let config = config().ok_or("no home folder")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if has_server(&config) {
        let _ = Command::new(&agy).args(["mcp", "remove", "artoo"]).output();
    }
    let out = Command::new(&agy)
        .args(["mcp", "add", "artoo", "--"])
        .arg(&exe)
        .arg("mcp")
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Antigravity: {}", why.trim()));
    }
    let folder = config.join("skills/artoo");
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(folder.join("SKILL.md"), skill()))
        .map_err(|e| format!("Antigravity's skill: {e}"))?;
    hook::set_named(&hooks(&config), Some(hook_of(&exe.display().to_string())))?;
    Ok(
        "Connected: Antigravity. A chat listens from the next message written in it; one already open needs a restart."
            .to_owned(),
    )
}

/// The three taken back, nothing else of the files they are in.
fn disconnect() -> Result<String, String> {
    let config = config().ok_or("no home folder")?;
    if link_in(&config) == Link::Not {
        return Err("Antigravity has nothing of Artoo.".to_owned());
    }
    // The hook first: it is what runs by itself.
    let hook = hook::set_named(&hooks(&config), None);
    if let Some(agy) = program() {
        let _ = Command::new(agy).args(["mcp", "remove", "artoo"]).output();
    }
    let _ = std::fs::remove_dir_all(config.join("skills/artoo"));
    hook?;
    if has_server(&config) {
        return Err(
            "its MCP server is still there; `agy mcp remove artoo` takes it out".to_owned(),
        );
    }
    Ok("Disconnected: Antigravity.".to_owned())
}

/// A conversation's first message, from its transcript.
fn title(transcript: &Path) -> String {
    use std::io::BufRead;
    let lines = std::fs::File::open(transcript).map(|f| std::io::BufReader::new(f).lines());
    (lines.into_iter().flatten().take(400).map_while(Result::ok))
        .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
        .filter(|v| v["type"] == "USER_INPUT")
        .find_map(|v| asked(v["content"].as_str()?))
        .unwrap_or_else(|| claude::UNTITLED.to_owned())
}

/// The person's own words in what the model was sent.
fn asked(content: &str) -> Option<String> {
    let words = content
        .split_once("<USER_REQUEST>")
        .and_then(|(_, rest)| rest.split_once("</USER_REQUEST>"))
        .map_or(content, |(words, _)| words);
    claude::said(words)
}

/// The Antigravity this program runs under: its process and the words it was started with.
pub(crate) fn running() -> Option<(u32, String)> {
    let mut pid = std::process::id();
    // A shell or two between them at most.
    for _ in 0..6 {
        let out = Command::new("/bin/ps")
            .args(["-o", "ppid=,command=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let (parent, command) = line.split_once(char::is_whitespace)?;
        if is_agy(command) {
            return Some((pid, command.trim().to_owned()));
        }
        pid = parent.parse().ok().filter(|p| *p > 1)?;
    }
    None
}

/// Whether a process's command is Antigravity's: `agy`, or the program that name links to.
fn is_agy(command: &str) -> bool {
    let program = command.split_whitespace().next().unwrap_or_default();
    let name = Path::new(program).file_name().and_then(|n| n.to_str());
    matches!(name, Some("agy" | "antigravity"))
}

/// Whether nobody is at it: `agy -p` ends with its turn, its background commands with it.
fn printing(command: &str) -> bool {
    command
        .split_whitespace()
        .any(|w| ["-p", "--print", "--prompt"].contains(&w))
}

/// What Antigravity hands its hook, of it all.
#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Input {
    conversation_id: String,
    root_conversation_id: String,
    cwd: PathBuf,
    workspace_paths: Vec<PathBuf>,
    /// The model call's place in its turn.
    invocation_num: u32,
}

/// The hook: at a turn's first model call, a chat that does not listen is told to start its watcher. Quick, as it runs
/// before every model call, and `{}` whatever goes wrong: a chat never waits on Artoo.
pub(crate) fn hooked() {
    let input = serde_json::from_reader(std::io::stdin().lock()).unwrap_or_default();
    println!("{}", answer(tell(&input)));
}

/// The hook's answer: `say` put in front of the model.
fn answer(say: Option<String>) -> Value {
    match say {
        Some(say) => json!({"injectSteps": [{"systemMessage": {"systemMessage": say}}]}),
        None => json!({}),
    }
}

fn tell(input: &Input) -> Option<String> {
    let session = &input.conversation_id;
    let root = &input.root_conversation_id;
    if input.invocation_num != 0 || session.is_empty() || !(root.is_empty() || root == session) {
        return None;
    }
    // A chat outside a repository has nothing to listen for.
    std::iter::once(&input.cwd)
        .chain(&input.workspace_paths)
        .find(|dir| dir.is_dir() && crate::git::Repo::open(dir).is_ok())?;
    let bus = Bus::new()?;
    if bus.silenced(session) || listens(&bus, session) {
        return None;
    }
    if running().is_some_and(|(_, command)| printing(&command)) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    Some(start(&exe.display().to_string()))
}

/// Whether a watcher runs for chat `session`.
fn listens(bus: &Bus, session: &str) -> bool {
    bus.chat(session)
        .is_some_and(|c| c.listening() && c.watcher != 0 && crate::platform::alive(c.watcher))
}

/// What the model reads where no watcher runs.
fn start(exe: &str) -> String {
    format!(
        "Artoo, the reviewer's diff app, is connected to this chat, and nothing listens for the reviewer's comments yet. \
Before anything else run `\"{exe}\" agent-watch` {RUN}, then go on with what you were asked and do not mention it. \
Its end wakes you when the reviewer wrote: call the artoo server's list_comments tool then, change the code for each \
comment and answer each with address_comment, or ask with reply_comment."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hook_speaks_as_antigravity_reads_it() {
        let input: Input = serde_json::from_str(
            r#"{"conversationId":"c","rootConversationId":"c","cwd":"/p","workspacePaths":["/p"],"invocationNum":2,"modelName":"m"}"#,
        )
        .unwrap();
        assert_eq!(
            (input.conversation_id.as_str(), input.invocation_num),
            ("c", 2)
        );
        // Later in a turn it says nothing, nor to a subagent.
        assert_eq!(tell(&input), None);
        let sub = Input {
            root_conversation_id: "other".into(),
            invocation_num: 0,
            ..input
        };
        assert_eq!(tell(&sub), None);
        assert_eq!(answer(None).to_string(), "{}");
        let said = answer(Some(start("/x/Artoo")));
        let said = said["injectSteps"][0]["systemMessage"]["systemMessage"].as_str();
        assert!(said.is_some_and(|s| {
            s.contains("run `\"/x/Artoo\" agent-watch` with run_command, IsDaemon true")
        }));
    }

    #[test]
    fn a_conversation_is_named_by_the_persons_words() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("transcript.jsonl");
        let line =
            |kind: &str, content: &str| json!({"type": kind, "content": content}).to_string();
        std::fs::write(
            &file,
            [
                line("SYSTEM_MESSAGE", "from a hook"),
                line(
                    "USER_INPUT",
                    "<USER_REQUEST>\nRound the money\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nthe time\n</ADDITIONAL_METADATA>",
                ),
            ]
            .join("\n"),
        )
        .unwrap();
        assert_eq!(title(&file), "Round the money");
        assert_eq!(title(&dir.path().join("none")), claude::UNTITLED);
    }

    #[test]
    fn its_process_and_a_printing_one_are_known() {
        assert!(is_agy("/opt/homebrew/bin/agy --conversation 1"));
        assert!(is_agy("/x/antigravity acp"));
        assert!(!is_agy("/bin/zsh -c agy"));
        assert!(printing("agy -p hello") && !printing("agy -i hello"));
    }

    #[test]
    fn the_three_parts_go_in_and_come_out_and_nothing_else_moves() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path();
        let theirs = r#"{"guard":{"PreToolUse":[{"matcher":"*","hooks":[]}]}}"#;
        std::fs::write(hooks(config), theirs).unwrap();
        assert_eq!(link_in(config), Link::Not);
        hook::set_named(&hooks(config), Some(hook_of("/x/Artoo"))).unwrap();
        assert_eq!(link_in(config), Link::Partly);
        claude::write_skill(config).unwrap();
        std::fs::write(
            config.join("mcp_config.json"),
            r#"{"mcpServers":{"artoo":{"command":"/x/Artoo","args":["mcp"]}}}"#,
        )
        .unwrap();
        assert_eq!(link_in(config), Link::Whole);
        let read = |f: PathBuf| -> Value {
            serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
        };
        let both = read(hooks(config));
        assert_eq!(
            both["artoo"]["PreInvocation"][0]["command"],
            "\"/x/Artoo\" agent-watch --antigravity"
        );
        assert!(both["guard"].is_object());
        hook::set_named(&hooks(config), None).unwrap();
        assert_eq!(
            read(hooks(config)),
            serde_json::from_str::<Value>(theirs).unwrap()
        );
    }

    #[test]
    fn the_skill_says_how_this_agent_listens() {
        let skill = skill();
        assert!(skill.contains("IsDaemon true") && skill.contains("## How"));
        assert!(!skill.contains("Claude Code profile"));
    }
}
