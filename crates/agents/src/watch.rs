//! `Artoo agent-watch`: a chat's watcher, in the background. It says the chat is listening
//! (`crate::agents`), and when the reviewer sends comments to this chat it prints one line and exits,
//! which wakes the agent; the chat stays known, working. It also ends, and the chat is forgotten, when
//! the agent's process is gone.
//!
//! Two start it. Claude Code's hook (`--hook`, `crate::hook`) at every message written in the chat, the
//! one that wakes it included: the newest watcher takes over and the one before ends without a word, so a
//! chat idles from its last message and no watcher reaches the hook's timeout; after `IDLE` of nothing it
//! ends by itself, the chat asleep until the next message. The agent itself, where there is no hook: that
//! one stays until it has something to say, as its end would wake the agent for nothing. A session nobody is at
//! (`claude -p`) gets none: it would not end while one runs.

use crate::agents::{self, Answer, Bus, Chat, Kind, Life};
use artoo_agents_api::provider::{Me, Provider};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// How long a chat nobody writes in is listened to, in seconds, under the hook.
pub(crate) const IDLE: i64 = 4 * 3600;

const BEAT: Duration = Duration::from_secs(2);

fn alive(pid: u32) -> bool {
    pid == 0 || crate::platform::alive(pid)
}

/// Why a watcher ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    /// Told to (Stop listening), or its chat was deleted in the app.
    Stopped,
    /// A newer watcher listens for the chat, or its process went on under another session.
    Replaced,
    /// The agent's process is gone.
    Closed,
    /// Nobody wrote in the chat for `IDLE`.
    Asleep,
    /// The reviewer sent this many messages and comments.
    Brought(usize, usize),
    /// Artoo's data folder cannot be written.
    Unwritable,
}

/// One chat's watcher.
struct Watch {
    bus: Bus,
    chat: Chat,
    /// When it ends, the chat asleep; never without the hook.
    until: Option<i64>,
}

impl Watch {
    /// Takes the chat over: its record is this watcher's from now on. Without the hook (`by_hook`), not from one that
    /// runs: whether it did.
    fn take(&self, by_hook: bool) -> Result<bool, End> {
        let session = &self.chat.session;
        // Over a minute, so a claim a crash left is out of the way.
        let held = (0..70).find_map(|_| self.bus.hold(session));
        let Some(held) = held else {
            return Err(End::Unwritable);
        };
        let other = (self.bus.chat(session)).filter(|c| {
            c.listening() && c.watcher != 0 && c.watcher != self.chat.watcher && alive(c.watcher)
        });
        if !by_hook && other.is_some() {
            return Ok(false);
        }
        self.bus.listen(&self.chat).map_err(|_| End::Unwritable)?;
        drop(held);
        self.bus.leave_others(self.chat.pid, session);
        Ok(true)
    }

    /// One look at `now`: why it ended, if it did.
    fn beat(&mut self, now: i64) -> Option<End> {
        let session = self.chat.session.clone();
        if self.bus.silenced(&session) {
            self.bus.stop(&session);
            return Some(End::Stopped);
        }
        // Held by another a moment longer: the next look.
        let _held = self.bus.hold(&session)?;
        match self.bus.chat(&session) {
            None => return Some(End::Stopped),
            Some(c) if c.watcher != self.chat.watcher || c.life != Life::Here => {
                return Some(End::Replaced);
            }
            Some(_) => {}
        }
        if !alive(self.chat.pid) {
            self.bus.stop(&session);
            return Some(End::Closed);
        }
        self.chat.beat = now;
        // The branch its folder is on now: the notes of that branch come here (#77).
        if let Some(branch) = crate::git::Repo::open(&self.chat.repo)
            .ok()
            .and_then(|r| r.head_branch())
        {
            self.chat.branch = branch;
        }
        let brought = self.hand_over(now);
        if brought.is_none() && self.until.is_some_and(|until| now >= until) {
            self.chat.life = Life::Asleep;
        }
        if self.bus.listen(&self.chat).is_err() {
            return Some(End::Unwritable);
        }
        brought.or_else(|| self.chat.asleep().then_some(End::Asleep))
    }

    /// What the reviewer sent to the chat since, marked as handed over.
    fn hand_over(&self, at: i64) -> Option<End> {
        let (project, session) = (&self.chat.project, &self.chat.session);
        let comments = self.bus.comments(project);
        let waiting = agents::waiting(&comments, session);
        let messages = self.bus.messages(project);
        let said = agents::waiting_messages(&messages, session);
        if waiting.is_empty() && said.is_empty() {
            return None;
        }
        let deliver = |id: u64, batch: String, kind: Kind| {
            let answer = Answer {
                uid: agents::uid(),
                id,
                batch,
                kind,
                body: String::new(),
                form: None,
                at,
            };
            let _ = self.bus.answer(project, &answer);
        };
        for m in &said {
            deliver(m.id, String::new(), Kind::MessageDelivered);
        }
        for c in &waiting {
            let batch = c.sent.as_ref().map(|s| s.batch.clone()).unwrap_or_default();
            deliver(c.id, batch, Kind::Delivered);
        }
        // The chat stays known while it works on them: without the hook its beat goes stale and the app says it is
        // working (#77), until the agent starts this again.
        Some(End::Brought(said.len(), waiting.len()))
    }
}

/// What the agent reads when the reviewer's words arrive.
fn arrived(messages: usize, comments: usize, by_hook: bool, agent: &str) -> String {
    let then = if by_hook {
        ". Artoo listens again by itself: do not start `agent-watch`.".to_owned()
    } else if agent == crate::antigravity::AGENT {
        // Its hook, at the turn this begins, says to start it again.
        ".".to_owned()
    } else {
        ", then start `agent-watch` again with Bash and run_in_background, never with the Monitor tool."
            .to_owned()
    };
    format!(
        "Artoo: the reviewer sent {messages} message(s) and {comments} review comment(s) to this chat. Call the artoo list_comments tool, read the messages, change the code for each comment, answer each with address_comment{then}"
    )
}

/// What Claude Code hands its hook, of it all.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Input {
    session_id: String,
    cwd: PathBuf,
    prompt: String,
}

/// Run by Claude Code's hook: the chat it names. Silent but for what it wakes the chat with.
fn hooked() -> Option<(Arc<dyn Provider>, Me, Input)> {
    let input: Input = serde_json::from_reader(std::io::stdin().lock()).ok()?;
    let me = crate::claude::me(Some(input.session_id.clone()).filter(|s| !s.is_empty()))?;
    Some((Arc::new(crate::claude::ClaudeCode), me, input))
}

pub fn run(by_hook: bool) {
    let fail = |why: &str| -> ! {
        eprintln!("artoo agent-watch: {why}");
        std::process::exit(1)
    };
    if crate::claude::unattended() {
        if !by_hook {
            println!(
                "Artoo: nobody is at this session, so nothing listens for it. Go on without it."
            );
        }
        return;
    }
    let Some(bus) = Bus::new() else {
        fail("no home folder")
    };
    let found = if by_hook {
        hooked()
    } else {
        agents::whoami().map(|(agent, me)| (agent, me, Input::default()))
    };
    let Some((agent, me, input)) = found else {
        fail(
            "run it from an agent's chat (Claude Code, Antigravity); its session id is not in the environment",
        )
    };
    let cwd = Some(input.cwd)
        .filter(|cwd| cwd.is_dir())
        .or_else(|| std::env::current_dir().ok());
    // Named as the app names them (`git::Repo::root`, `main_root`), or the two would not meet: the
    // chat works in `root`, a worktree maybe, and the project's notes are kept under `project`.
    let Some(repo) = cwd.and_then(|cwd| crate::git::Repo::open(&cwd).ok()) else {
        // The hook runs in every chat: one outside a repository has nothing to listen for.
        if by_hook {
            return;
        }
        fail("not in a git repository")
    };
    if by_hook && bus.silenced(&me.session) {
        return;
    }
    // Started by hand, it was asked for: a chat told to stop listens again.
    bus.silence(&me.session, false);
    let title = Some(agent.title(&me))
        .filter(|t| !t.is_empty() && t != crate::claude::UNTITLED)
        // Its first message is not in its transcript yet as the hook runs.
        .or_else(|| crate::claude::said(&input.prompt))
        .unwrap_or_else(|| agent.title(&me));
    let now = agents::now();
    let mut watch = Watch {
        bus,
        chat: Chat {
            session: me.session,
            agent: agent.name().to_owned(),
            repo: repo.root(),
            project: repo.main_root(),
            branch: repo.head_branch().unwrap_or_default(),
            title,
            pid: me.pid,
            watcher: std::process::id(),
            beat: now,
            life: Life::Here,
        },
        until: by_hook.then(|| now + idle()),
    };
    let end = match watch.take(by_hook) {
        Ok(true) => loop {
            if let Some(end) = watch.beat(agents::now()) {
                break end;
            }
            std::thread::sleep(BEAT);
        },
        Ok(false) => End::Replaced,
        Err(end) => end,
    };
    match end {
        End::Brought(messages, comments) if by_hook => {
            // Exit code 2 wakes the chat with what is on stderr (`asyncRewake`).
            eprintln!("{}", arrived(messages, comments, true, agent.name()));
            std::process::exit(2);
        }
        End::Brought(messages, comments) => {
            println!("{}", arrived(messages, comments, false, agent.name()))
        }
        End::Replaced if !by_hook => {
            println!(
                "Artoo already listens to this chat by itself: do not start `agent-watch` again."
            )
        }
        // Its end wakes the agent all the same: said, so it does not start another.
        End::Stopped if !by_hook => {
            println!(
                "Artoo: the reviewer stopped listening to this chat. Nothing to do; do not start `agent-watch` again."
            )
        }
        End::Unwritable => fail("cannot write to Artoo's data folder"),
        End::Stopped | End::Replaced | End::Closed | End::Asleep => {}
    }
}

/// `IDLE`, shorter in a debug build told so (`ARTOO_WATCH_IDLE`, seconds), to see a chat fall asleep.
fn idle() -> i64 {
    let told = cfg!(debug_assertions)
        .then(|| std::env::var("ARTOO_WATCH_IDLE").ok()?.parse().ok())
        .flatten();
    told.unwrap_or(IDLE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_agents_api::comment::{Comment, send};

    /// A watcher of chat `session`, its process this test's; `watcher` stands for the one run.
    fn watch(bus: &Bus, session: &str, watcher: u32) -> Watch {
        Watch {
            bus: bus.clone(),
            chat: Chat {
                session: session.into(),
                agent: "Claude Code".into(),
                repo: "/p".into(),
                project: "/p".into(),
                pid: std::process::id(),
                watcher,
                beat: agents::now(),
                ..Default::default()
            },
            until: Some(agents::now() + IDLE),
        }
    }

    fn bus() -> (tempfile::TempDir, Bus) {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        (dir, bus)
    }

    /// The comments file the app writes, with one comment sent to `session`.
    fn sent_to(bus: &Bus, session: &str) {
        let mut comments = vec![Comment {
            id: 1,
            path: "a.rs".into(),
            body: "Rename it".into(),
            ..Default::default()
        }];
        send(&mut comments, &[1], session, "t");
        let file = bus.comments_file(std::path::Path::new("/p"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, serde_json::to_string(&comments).unwrap()).unwrap();
    }

    #[test]
    fn the_next_message_takes_the_chat_over_and_the_one_before_ends() {
        let (_dir, bus) = bus();
        let now = agents::now();
        let mut first = watch(&bus, "s", 1);
        assert_eq!(first.take(true), Ok(true));
        assert_eq!(first.beat(now), None);
        let mut second = watch(&bus, "s", 2);
        assert_eq!(second.take(true), Ok(true));
        assert_eq!(first.beat(now), Some(End::Replaced));
        assert_eq!(second.beat(now), None);
        assert!(bus.chat("s").unwrap().listening());
    }

    #[test]
    fn an_idle_chat_falls_asleep_and_what_is_sent_meanwhile_comes_when_it_wakes() {
        let (_dir, bus) = bus();
        let now = agents::now();
        let mut first = watch(&bus, "s", 1);
        first.take(true).unwrap();
        assert_eq!(first.beat(now + IDLE - 1), None);
        assert_eq!(first.beat(now + IDLE), Some(End::Asleep));
        let asleep = bus.chat("s").unwrap();
        assert!(asleep.asleep() && !asleep.listening());
        sent_to(&bus, "s");
        let mut next = watch(&bus, "s", 2);
        next.take(true).unwrap();
        assert!(bus.chat("s").unwrap().listening());
        assert_eq!(next.beat(now), Some(End::Brought(0, 1)));
        // Handed over once.
        let mut after = watch(&bus, "s", 3);
        after.take(true).unwrap();
        assert_eq!(after.beat(now), None);
    }

    #[test]
    fn one_started_by_the_agent_never_sleeps_and_gives_way_to_one_that_runs() {
        let (_dir, bus) = bus();
        let mut by_hand = watch(&bus, "s", 1);
        by_hand.until = None;
        assert_eq!(by_hand.take(false), Ok(true));
        assert_eq!(by_hand.beat(agents::now() + 10 * IDLE), None);
        // The hook's runs, its process this test's: one started by hand is not needed.
        let hook = watch(&bus, "t", std::process::id());
        hook.take(true).unwrap();
        assert_eq!(watch(&bus, "t", 7).take(false), Ok(false));
        assert_eq!(bus.chat("t").unwrap().watcher, std::process::id());
    }

    #[test]
    fn after_clear_the_old_sessions_watcher_ends_and_its_record_stays() {
        let (_dir, bus) = bus();
        let now = agents::now();
        let mut before = watch(&bus, "before", 1);
        before.take(true).unwrap();
        let mut other = watch(&bus, "other", 3);
        other.chat.pid = 0;
        other.take(true).unwrap();
        let mut after = watch(&bus, "after", 2);
        after.take(true).unwrap();
        assert_eq!(before.beat(now), Some(End::Replaced));
        assert_eq!(bus.chat("before").unwrap().life, Life::Ended);
        assert_eq!(after.beat(now), None);
        assert_eq!(other.beat(now), None, "another process's chat");
        // Resumed, it listens again and the one after is over.
        let mut again = watch(&bus, "before", 4);
        again.take(true).unwrap();
        assert_eq!(again.beat(now), None);
        assert_eq!(after.beat(now), Some(End::Replaced));
    }

    #[test]
    fn a_chat_told_to_stop_or_closed_ends_without_a_word() {
        let (_dir, bus) = bus();
        let now = agents::now();
        let mut told = watch(&bus, "told", 1);
        told.take(true).unwrap();
        bus.silence("told", true);
        assert_eq!(told.beat(now), Some(End::Stopped));
        assert!(bus.chat("told").is_none() && bus.silenced("told"));
        bus.silence("told", false);
        assert!(!bus.silenced("told"));
        let mut deleted = watch(&bus, "deleted", 1);
        deleted.take(true).unwrap();
        bus.forget_chat("deleted");
        assert_eq!(deleted.beat(now), Some(End::Stopped));
        // Its process gone, what was sent is kept for when it is resumed.
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        child.wait().unwrap();
        let mut closed = watch(&bus, "closed", 1);
        closed.chat.pid = child.id();
        closed.take(true).unwrap();
        sent_to(&bus, "closed");
        assert_eq!(closed.beat(now), Some(End::Closed));
        assert!(bus.chat("closed").is_none());
        let comments = bus.comments(std::path::Path::new("/p"));
        assert_eq!(agents::waiting(&comments, "closed").len(), 1);
    }

    #[test]
    fn the_line_says_who_listens_next() {
        let hook = arrived(1, 2, true, "Claude Code");
        assert!(hook.contains("1 message(s) and 2 review comment(s)"));
        assert!(hook.contains("do not start `agent-watch`"));
        let by_hand = arrived(0, 1, false, "Claude Code");
        assert!(by_hand.contains("run_in_background, never with the Monitor tool"));
        let theirs = arrived(0, 1, false, crate::antigravity::AGENT);
        assert!(theirs.ends_with("answer each with address_comment."));
    }
}
