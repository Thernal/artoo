//! Artoo and the coding agents' chats on this Mac: how a review reaches a chat and the agent's
//! answers come back. Everything goes through files in the data folder's `agents/`, so the app,
//! the MCP server (`crate::mcp`) and a chat's watcher (`crate::watch`) need not run at the same
//! time:
//!
//! - `chats/<session>.json` — a chat that listens: its watcher writes it and keeps it fresh.
//! - `silenced/<session>` — a chat told to stop listening (Stop listening): Claude Code's hook starts no watcher for it.
//! - `answers/<repo>.jsonl` — what agents did with the comments, appended by the MCP server and
//!   applied by the app (each answer once, by its uid). Only the app writes the comments.
//!
//! A comment sent to a chat says so itself (`review::Sent`); the watcher hands over the comments
//! of its chat that are not delivered yet, then exits so the agent wakes.

use crate::review::{self, Comment, Reply, State};
pub use artoo_agents_api::bus::{
    Chat, Event, Life, Mark, Place, PluginTool, Presence, RequestDraft, ToolAnswer, ToolCall, What,
    now,
};
use artoo_agents_api::comment::Yours;
/// What goes over the folder, the contract's model.
pub use artoo_agents_api::conversation::{Message, Said};
use artoo_agents_api::provider::{Me, Provider};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// What an agent did with a comment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub uid: String,
    pub id: u64,
    /// The batch the comment was in when the agent answered.
    pub batch: String,
    pub kind: Kind,
    #[serde(default)]
    pub body: String,
    /// A reply asking with a form (#10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<review::Form>,
    pub at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The chat's watcher handed the comment over.
    Delivered,
    /// A question or remark; the comment stays open.
    Reply,
    /// The agent says it is done.
    Addressed,
    /// The chat's watcher handed a message of the reviewer over (`id` is the message's, #220).
    MessageDelivered,
    /// The agent read a message of the reviewer (`list_comments`).
    MessageRead,
}

/// A string no other answer or batch has.
pub use crate::platform::uid;

/// A problem an agent's chat hit and drafted a report of (`report_problem`, #118): the reviewer
/// checks it in the app and sends it, or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportDraft {
    pub title: String,
    pub description: String,
    /// Who drafted it: "Claude Code · payments-service".
    pub by: String,
    pub at: i64,
}

/// How long a window may go quiet and still count as there: it says so every few seconds.
const PRESENT: i64 = 60;

/// What the agent running this asks about `project`.
pub fn event(project: PathBuf, what: What) -> Event {
    Event {
        uid: uid(),
        project,
        agent: agent_name(),
        at: now(),
        what,
    }
}

/// The agent running this, by name, for what it leaves: "Claude Code", else "An agent".
pub fn agent_name() -> String {
    let name = whoami().map(|(p, _)| p.name());
    // Antigravity tells its MCP server nothing, and its chat may not have listened yet.
    let name = name.or_else(|| crate::antigravity::running().map(|_| crate::antigravity::AGENT));
    name.unwrap_or("An agent").to_owned()
}

/// The folder all of this lives in.
#[derive(Clone, Debug)]
pub struct Bus {
    dir: PathBuf,
}

impl Bus {
    /// The data folder's `agents/`.
    pub fn new() -> Option<Self> {
        Some(Self::at(crate::platform::data_dir()?.join("agents")))
    }

    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Keeps an agent's draft of a report for the app to open (#118).
    pub fn draft_report(&self, draft: &ReportDraft) -> std::io::Result<()> {
        let dir = self.dir.join("reports");
        std::fs::create_dir_all(&dir)?;
        let text = serde_json::to_string(draft).unwrap_or_default();
        std::fs::write(dir.join(format!("{}.json", uid())), text)
    }

    /// How many drafts of reports wait to be taken.
    pub fn waiting_reports(&self) -> usize {
        std::fs::read_dir(self.dir.join("reports")).map_or(0, |d| d.flatten().count())
    }

    /// The agents' drafts of reports not taken yet, oldest first; taken, they are gone from here.
    pub fn take_reports(&self) -> Vec<ReportDraft> {
        let Ok(entries) = std::fs::read_dir(self.dir.join("reports")) else {
            return Vec::new();
        };
        let mut out: Vec<ReportDraft> = entries
            .flatten()
            .filter_map(|e| {
                let text = std::fs::read_to_string(e.path()).ok()?;
                std::fs::remove_file(e.path()).ok()?;
                serde_json::from_str(&text).ok()
            })
            .collect();
        out.sort_by_key(|d| d.at);
        out
    }

    /// Forgets chat `session` here (Design round 75 D1, Delete): what Artoo keeps of it, not the agent's transcript. A
    /// watcher still running writes it again at its next beat.
    pub fn forget_chat(&self, session: &str) {
        let _ = std::fs::remove_file(self.chat_file(session));
    }

    fn chat_file(&self, session: &str) -> PathBuf {
        self.dir
            .join("chats")
            .join(format!("{}.json", safe(session)))
    }

    fn answers_file(&self, root: &Path) -> PathBuf {
        self.dir
            .join("answers")
            .join(format!("{}.jsonl", review::key(root)))
    }

    /// The comments file the app keeps, read as it is now.
    pub fn comments_file(&self, root: &Path) -> PathBuf {
        self.dir
            .parent()
            .unwrap_or(&self.dir)
            .join("comments")
            .join(format!("{}.json", review::key(root)))
    }

    /// The reviewer's messages the app keeps (`review::load_messages`), read as they are now.
    pub fn messages_file(&self, root: &Path) -> PathBuf {
        self.dir
            .parent()
            .unwrap_or(&self.dir)
            .join("messages")
            .join(format!("{}.json", review::key(root)))
    }

    fn said_file(&self, root: &Path) -> PathBuf {
        self.dir
            .join("said")
            .join(format!("{}.jsonl", review::key(root)))
    }

    /// What an agent says of its own accord (`say`, #220): appended by the MCP server, read by the app.
    pub fn say(&self, root: &Path, said: &Said) -> std::io::Result<()> {
        append_line(&self.said_file(root), said)
    }

    pub fn said(&self, root: &Path) -> Vec<Said> {
        std::fs::read_to_string(self.said_file(root))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// The reviewer's messages as the app saved them, with the agents' receipts since applied.
    pub fn messages(&self, root: &Path) -> Vec<Message> {
        let mut messages: Vec<Message> = std::fs::read_to_string(self.messages_file(root))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        apply_messages(&mut messages, &self.answers(root));
        messages
    }

    /// Says the chat is listening (again).
    pub fn listen(&self, chat: &Chat) -> std::io::Result<()> {
        write_whole(&self.chat_file(&chat.session), chat)
    }

    fn presence_file(&self, pid: u32, window: u64) -> PathBuf {
        self.dir.join("apps").join(format!("{pid}-{window}.json"))
    }

    /// Says window `window` of the app is there with its projects (#153).
    pub fn present(&self, window: u64, presence: &Presence) -> std::io::Result<()> {
        write_whole(&self.presence_file(presence.pid, window), presence)
    }

    /// The window is gone.
    pub fn absent(&self, pid: u32, window: u64) {
        let _ = std::fs::remove_file(self.presence_file(pid, window));
    }

    /// The app's windows that are there: their process alive and their word fresh. The files of a
    /// process that is gone are cleared.
    pub fn running(&self) -> Vec<Presence> {
        let Ok(entries) = std::fs::read_dir(self.dir.join("apps")) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let Some(p) = std::fs::read_to_string(entry.path())
                .ok()
                .and_then(|t| serde_json::from_str::<Presence>(&t).ok())
            else {
                continue;
            };
            if !crate::platform::alive(p.pid) {
                let _ = std::fs::remove_file(entry.path());
            } else if now() - p.beat <= PRESENT {
                out.push(p);
            }
        }
        out
    }

    fn calls_dir(&self) -> PathBuf {
        self.dir.join("calls")
    }

    /// Plugin tool `tool` called on `args` in process `pid` (#213): the call left for it, its answer waited for
    /// `wait` at most.
    pub fn call_tool(
        &self,
        pid: u32,
        tool: &str,
        args: &str,
        wait: Duration,
    ) -> Result<String, String> {
        let dir = self.calls_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let call = ToolCall {
            uid: uid(),
            pid,
            tool: tool.to_owned(),
            args: args.to_owned(),
            at: now(),
        };
        write_whole(&dir.join(format!("{}.json", call.uid)), &call).map_err(|e| e.to_string())?;
        let answer = dir.join(format!("{}.answer", call.uid));
        let start = std::time::Instant::now();
        while start.elapsed() < wait {
            if let Some(a) = std::fs::read_to_string(&answer)
                .ok()
                .and_then(|t| serde_json::from_str::<ToolAnswer>(&t).ok())
            {
                let _ = std::fs::remove_file(&answer);
                return if a.ok { Ok(a.text) } else { Err(a.text) };
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // Not taken: gone, so a window that comes later does not run it for no one.
        let _ = std::fs::remove_file(dir.join(format!("{}.json", call.uid)));
        Err(format!(
            "Artoo did not answer {tool} within {} s",
            wait.as_secs()
        ))
    }

    /// The calls left for process `pid`, each taken (its file gone) as it is given.
    pub fn take_calls(&self, pid: u32) -> Vec<ToolCall> {
        let Ok(entries) = std::fs::read_dir(self.calls_dir()) else {
            return Vec::new();
        };
        let mut out: Vec<ToolCall> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| {
                let call: ToolCall =
                    serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
                (call.pid == pid && std::fs::remove_file(e.path()).is_ok()).then_some(call)
            })
            .collect();
        out.sort_by_key(|c| c.at);
        out
    }

    /// Call `uid` answered, for the MCP server waiting on it.
    pub fn answer_call(&self, uid: &str, answer: Result<String, String>) {
        let (ok, text) = match answer {
            Ok(text) => (true, text),
            Err(text) => (false, text),
        };
        let _ = write_whole(
            &self.calls_dir().join(format!("{}.answer", safe(uid))),
            &ToolAnswer { ok, text },
        );
    }

    fn marks_file(&self, project: &Path) -> PathBuf {
        self.dir
            .join("marks")
            .join(format!("{}.jsonl", review::key(project)))
    }

    /// Notes that an agent left `mark` in `project` (#150).
    pub fn mark(&self, project: &Path, mark: &Mark) -> std::io::Result<()> {
        append_line(&self.marks_file(project), mark)
    }

    pub fn marks(&self, project: &Path) -> Vec<Mark> {
        std::fs::read_to_string(self.marks_file(project))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// When the marks last changed, to read them only then.
    pub fn marks_stamp(&self, project: &Path) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.marks_file(project))
            .and_then(|m| m.modified())
            .ok()
    }

    /// Keeps an agent's event for the app to take (#153).
    pub fn event(&self, event: &Event) -> std::io::Result<()> {
        let file = self
            .dir
            .join("events")
            .join(format!("{}.json", safe(&event.uid)));
        write_whole(&file, event)
    }

    /// The events not taken yet, oldest first.
    pub fn events(&self) -> Vec<Event> {
        let Ok(entries) = std::fs::read_dir(self.dir.join("events")) else {
            return Vec::new();
        };
        let mut out: Vec<Event> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok())
            .collect();
        out.sort_by_key(|e| e.at);
        out
    }

    /// Takes event `uid`: true for the one taker only, so two windows never both act on it.
    pub fn take_event(&self, uid: &str) -> bool {
        let file = self.dir.join("events").join(format!("{}.json", safe(uid)));
        std::fs::remove_file(file).is_ok()
    }

    /// Keeps an `artoo://` link for the app to open: the system's, or `artoo`'s in a terminal.
    pub fn ask_address(&self, link: &str) -> std::io::Result<()> {
        let dir = self.dir.join("addresses");
        std::fs::create_dir_all(&dir)?;
        // Named whole at once, so a window never reads half of it.
        let half = dir.join(format!("{}.part", safe(&uid())));
        std::fs::write(&half, link)?;
        std::fs::rename(&half, half.with_extension("txt"))
    }

    /// The links not opened yet, each with its file's name for `take_address`.
    pub fn addresses(&self) -> Vec<(String, String)> {
        let Ok(entries) = std::fs::read_dir(self.dir.join("addresses")) else {
            return Vec::new();
        };
        (entries.flatten())
            .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
            .filter_map(|e| {
                let link = std::fs::read_to_string(e.path()).ok()?;
                Some((e.path().file_stem()?.to_str()?.to_owned(), link))
            })
            .collect()
    }

    /// Takes link `name`: true for the one taker only.
    pub fn take_address(&self, name: &str) -> bool {
        let file = (self.dir.join("addresses")).join(format!("{}.txt", safe(name)));
        std::fs::remove_file(file).is_ok()
    }

    /// Event `uid` is chat `session`'s: the comments on what it opens go back to it (`crate::targets`).
    pub fn opened_by(&self, uid: &str, session: &str) -> std::io::Result<()> {
        let file = self.dir.join("openers").join(safe(uid));
        std::fs::create_dir_all(self.dir.join("openers"))?;
        std::fs::write(file, session)
    }

    /// The chat event `uid` is of, taken with it; none for one an older Artoo wrote.
    pub fn take_opener(&self, uid: &str) -> Option<String> {
        let file = self.dir.join("openers").join(safe(uid));
        let session = std::fs::read_to_string(&file).ok()?;
        let _ = std::fs::remove_file(file);
        Some(session).filter(|s| !s.is_empty())
    }

    /// Chat `session`'s record as it is now (`stop` takes it away).
    pub fn chat(&self, session: &str) -> Option<Chat> {
        serde_json::from_str(&std::fs::read_to_string(self.chat_file(session)).ok()?).ok()
    }

    /// Chat `session`'s record held for one change: its watcher, the one taking over from it and the app each write
    /// it only while they hold it, so what one hands over the other does not, and a record taken away stays away.
    /// Each holds it for a moment, waited for; none when it stays held (left by a crash, until `claim` takes it over).
    pub fn hold(&self, session: &str) -> Option<Claim> {
        let name = format!("chat-{session}");
        (0..50).find_map(|_| {
            self.claim(&name).or_else(|| {
                std::thread::sleep(Duration::from_millis(20));
                None
            })
        })
    }

    /// The other chats process `pid` registered and left, going on as `session` (Claude Code's /clear), are over:
    /// their watchers end, their records stay, so the agent still reads what was sent to them.
    pub fn leave_others(&self, pid: u32, session: &str) {
        if pid == 0 {
            return;
        }
        let left = (self.records().into_iter())
            .filter(|c| c.pid == pid && c.session != session && c.life != Life::Ended);
        for c in left {
            self.end(&c.session, |now| now.pid == pid);
        }
    }

    /// Chat `session` is over, when its record still reads as `when` says.
    pub fn end(&self, session: &str, when: impl Fn(&Chat) -> bool) {
        let Some(_held) = self.hold(session) else {
            return;
        };
        if let Some(mut chat) = self.chat(session).filter(|c| when(c)) {
            chat.life = Life::Ended;
            let _ = self.listen(&chat);
        }
    }

    fn silenced_file(&self, session: &str) -> PathBuf {
        self.dir.join("silenced").join(safe(session))
    }

    /// Chat `session` is not to listen (`on`), until it is asked to again.
    pub fn silence(&self, session: &str, on: bool) {
        let file = self.silenced_file(session);
        if on {
            let _ = std::fs::create_dir_all(self.dir.join("silenced"));
            let _ = std::fs::write(file, "");
        } else {
            let _ = std::fs::remove_file(file);
        }
    }

    pub fn silenced(&self, session: &str) -> bool {
        self.silenced_file(session).exists()
    }

    pub fn stop(&self, session: &str) {
        let _ = std::fs::remove_file(self.chat_file(session));
    }

    /// `name` held while the claim lives, so two windows of a project do not both do one thing
    /// (Codex's hand-over, #18); one left over a minute by a crash is taken over.
    pub fn claim(&self, name: &str) -> Option<Claim> {
        let dir = self.dir.join("claims");
        std::fs::create_dir_all(&dir).ok()?;
        let file = dir.join(safe(name));
        let stale = std::fs::metadata(&file)
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().unwrap_or_default().as_secs() > 60);
        if stale {
            let _ = std::fs::remove_file(&file);
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .ok()?;
        Some(Claim(file))
    }

    /// The chats that listened in project `root` (its main working tree), in any of its
    /// worktrees, newest first; a chat whose watcher stopped saying so is still there until the
    /// watcher removes it, and `listening` tells them apart.
    pub fn chats(&self, root: &Path) -> Vec<Chat> {
        let mut chats = self.records();
        chats.retain(|c| c.project == root || (c.project.as_os_str().is_empty() && c.repo == root));
        chats.sort_by_key(|c| std::cmp::Reverse(c.beat));
        chats
    }

    /// Every chat's record, whatever its project.
    /// The chat of `agent`'s process `pid` heard from last.
    pub fn latest_of(&self, pid: u32, agent: &str) -> Option<Chat> {
        (self.records().into_iter())
            .filter(|c| pid != 0 && c.pid == pid && c.agent == agent)
            .max_by_key(|c| c.beat)
    }

    fn records(&self) -> Vec<Chat> {
        let Ok(dir) = std::fs::read_dir(self.dir.join("chats")) else {
            return Vec::new();
        };
        dir.flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok())
            .collect()
    }

    pub fn answer(&self, root: &Path, answer: &Answer) -> std::io::Result<()> {
        append_line(&self.answers_file(root), answer)
    }

    pub fn answers(&self, root: &Path) -> Vec<Answer> {
        std::fs::read_to_string(self.answers_file(root))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// When the answers last changed, to read them only then.
    pub fn answers_stamp(&self, root: &Path) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.answers_file(root))
            .and_then(|m| m.modified())
            .ok()
    }

    /// The comments as the app saved them, with the agents' answers since applied.
    pub fn comments(&self, root: &Path) -> Vec<Comment> {
        let mut comments: Vec<Comment> = std::fs::read_to_string(self.comments_file(root))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        apply(&mut comments, &self.answers(root));
        comments
    }
}

/// Held by `Bus::claim` until dropped.
pub struct Claim(PathBuf);

impl Drop for Claim {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `value` as one more line of `file`.
fn append_line(file: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(value).unwrap_or_default();
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(line.as_bytes())
}

/// `value` as `file`, written beside and renamed, so a reader never sees half a file.
fn write_whole(file: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string(value).unwrap_or_default())?;
    std::fs::rename(tmp, file)
}

fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Applies `answers` to `comments`; an answer already applied, or about an earlier sending of
/// its comment, changes nothing. Returns whether anything changed.
pub fn apply(comments: &mut [Comment], answers: &[Answer]) -> bool {
    let mut changed = false;
    for answer in answers {
        if matches!(answer.kind, Kind::MessageDelivered | Kind::MessageRead) {
            continue;
        }
        let Some(c) = comments.iter_mut().find(|c| c.id == answer.id) else {
            continue;
        };
        let Some(sent) = c.sent.as_mut().filter(|s| s.batch == answer.batch) else {
            continue;
        };
        let sent_at = sent.at;
        match answer.kind {
            Kind::Delivered => {
                if !sent.delivered {
                    sent.delivered = true;
                    changed = true;
                }
            }
            Kind::MessageDelivered | Kind::MessageRead => {}
            Kind::Reply | Kind::Addressed => {
                if c.replies.iter().any(|r| r.uid == answer.uid) {
                    continue;
                }
                if !answer.body.trim().is_empty() {
                    // The last answer was to what the agent said before, and stays with it: a pick on its form, a
                    // note on words without one the reviewer's own in the thread.
                    if let Some(answered) = c.answer.take() {
                        let after = c.replies.len();
                        match c.replies.last_mut().filter(|r| r.form.is_some()) {
                            Some(asked) => asked.answered = Some(answered),
                            None if !answered.note.trim().is_empty() => c.yours.push(Yours {
                                after,
                                body: answered.note,
                                at: sent_at,
                            }),
                            None => {}
                        }
                    }
                    c.replies.push(Reply {
                        uid: answer.uid.clone(),
                        body: answer.body.trim().to_owned(),
                        form: answer.form.clone(),
                        at: answer.at,
                        answered: None,
                    });
                    // Archived (E in the Inbox, its menu's Archive): what the agent says next is news again.
                    c.archived = false;
                }
                if answer.kind == Kind::Addressed && c.state == State::Sent {
                    c.state = State::Addressed;
                }
                changed = true;
            }
        }
    }
    changed
}

/// Applies the receipts in `answers` to `messages`; whether anything changed.
pub fn apply_messages(messages: &mut [Message], answers: &[Answer]) -> bool {
    let mut changed = false;
    for answer in answers {
        let Some(m) = messages.iter_mut().find(|m| m.id == answer.id) else {
            continue;
        };
        match answer.kind {
            Kind::MessageDelivered if !m.delivered => m.delivered = true,
            Kind::MessageRead if !m.read => (m.delivered, m.read) = (true, true),
            _ => continue,
        }
        changed = true;
    }
    changed
}

/// The messages waiting for `session`: sent to it (or to no chat in particular) and not handed over yet.
pub fn waiting_messages<'a>(messages: &'a [Message], session: &str) -> Vec<&'a Message> {
    messages
        .iter()
        .filter(|m| !m.delivered && (m.session.is_empty() || m.session == session))
        .collect()
}

/// The agents' own kinds, in their order: Claude Code, Codex, then Antigravity. `install` offers them; a mode without a window
/// (the MCP server, a chat's watcher) asks them here.
pub fn providers() -> Vec<(u16, Arc<dyn Provider>)> {
    vec![
        (10, Arc::new(crate::claude::ClaudeCode)),
        (20, Arc::new(crate::codex::Codex)),
        (30, Arc::new(crate::antigravity::Antigravity)),
    ]
}

/// Who is running this: the agent and its session, from what it puts in a command's environment (the chat's watcher
/// and the MCP server, #77) — the first of the agents' own kinds whose session it is.
pub fn whoami() -> Option<(Arc<dyn Provider>, Me)> {
    providers()
        .into_iter()
        .find_map(|(_, p)| p.me().map(|me| (p, me)))
}

/// The comments waiting for `session`: sent to it and not handed over yet.
pub fn waiting<'a>(comments: &'a [Comment], session: &str) -> Vec<&'a Comment> {
    comments
        .iter()
        .filter(|c| c.state == State::Sent)
        .filter(|c| {
            c.sent
                .as_ref()
                .is_some_and(|s| s.session == session && !s.delivered)
        })
        .collect()
}

/// The command an agent runs for Artoo's MCP server: this program with `mcp`.
pub fn server_command() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "artoo".into());
    format!("\"{exe}\" mcp")
}

/// Whether agent-watch runs by itself in this program's chat: Claude Code's hook, which Connect adds (`crate::hook`).
pub fn watched_by_hook() -> bool {
    crate::claude::hooked_here()
}

/// The name Artoo had before, GitLance: what an older connection is registered under.
pub const OLD_NAME: &str = "gitlance";

/// Whether an agent is still connected under GitLance's name only: a Claude Code profile with its
/// skill and not Artoo's, or Codex with its server and not Artoo's. Connecting again moves it over.
pub fn connected_as_gitlance() -> bool {
    providers().iter().any(|(_, p)| p.connected_as_gitlance())
}

/// The comments of `root` the agent should work on, as markdown with their ids: what it was sent,
/// placed on the lines of the working tree as it is now.
pub fn brief(root: &Path, comments: &[&Comment]) -> String {
    if comments.is_empty() {
        return "No review comments are waiting. The reviewer sends them from Artoo.".to_owned();
    }
    let mut out = format!(
        "{} review comment(s) from Artoo. Change the code for each, then call address_comment with its id and one line on what you did (or reply_comment to ask the reviewer). Line numbers are of the working tree now.\n",
        comments.len()
    );
    for c in comments {
        // A note on a plugin's place (#212): its words, the context it gave, the tool that reads more of it.
        if let Some(on) = &c.on {
            out.push_str(&format!(
                "\n## Comment {} — {}\n\n{}\n\n{}\n",
                c.id,
                on.reads,
                artoo_agents_api::comment::quote(&on.digest),
                c.body.trim()
            ));
            if let Some(tool) = &on.tool {
                out.push_str(&format!(
                    "\nThis is not a line of code: it is on `{}`. Call the tool `{tool}` for more of it.\n",
                    on.kind
                ));
            }
            said_since(&mut out, c);
            continue;
        }
        // An agent's own comment on its changes as a whole, answered: its words, then the reviewer's.
        if c.is_general() {
            out.push_str(&format!(
                "\n## Comment {} — on your changes as a whole ({})\n",
                c.id,
                c.reads()
            ));
            said_after(&mut out, c);
            continue;
        }
        // A note on a whole folder: no line, no code (#97).
        if c.is_folder() {
            let gone = !root.join(&c.path).is_dir();
            out.push_str(&format!(
                "\n## Comment {} — {} ({})\n\n{}\n",
                c.id,
                c.path,
                if gone {
                    "a folder that is gone since"
                } else {
                    "the folder and everything in it"
                },
                c.body.trim()
            ));
            said_since(&mut out, c);
            continue;
        }
        let at = if c.old {
            format!("{} (a removed line)", c.path)
        } else {
            let text = std::fs::read_to_string(root.join(&c.path)).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            match review::place(c, lines.len() as u32, |n| lines[n as usize - 1]) {
                review::Place::Line(n) => c.at_line(n),
                review::Place::Outdated => format!("{} (the line has changed since)", c.path),
            }
        };
        out.push_str(&format!(
            "\n## Comment {} — {at}\n\n```\n{}\n```\n",
            c.id,
            c.quoted()
        ));
        // One the agent began: its words first, the reviewer's reply after them.
        if c.by.is_some() {
            said_after(&mut out, c);
            continue;
        }
        out.push_str(&format!("\n{}\n", c.body.trim()));
        if let Some(thread) = &c.thread {
            out.push_str(&format!(
                "\nThis note is on a discussion of the merge request (the reviewer's own, not posted):\n{thread}\n"
            ));
        }
        said_since(&mut out, c);
    }
    out
}

/// A comment the agent began, in its brief: its own words, what it said since, then the reviewer's reply to them.
fn said_after(out: &mut String, c: &Comment) {
    if let Some(first) = c.opening() {
        out.push_str(&format!(
            "\nYour own comment here:\n> {}\n",
            first.body.trim().replace('\n', "\n> ")
        ));
    }
    if !c.body.trim().is_empty() {
        out.push_str(&format!("\nThe reviewer replies:\n\n{}\n", c.body.trim()));
    }
    said_since(out, c);
}

/// What was said on a comment after its first words, in order: the agent's answers and the reviewer's, the last of
/// them what it is sent for.
fn said_since(out: &mut String, c: &Comment) {
    let begun = usize::from(c.by.is_some());
    let last = c.replies.len();
    for n in 0..=last {
        if n > begun {
            let r = &c.replies[n - 1];
            out.push_str(&format!("\n> Your earlier answer: {}\n", r.body));
        }
        let form = n.checked_sub(1).and_then(|at| c.replies[at].form.as_ref());
        let picked = match n == last {
            true => c.answer.as_ref(),
            false => n
                .checked_sub(1)
                .and_then(|at| c.replies[at].answered.as_ref()),
        };
        if let Some(a) = picked {
            out.push_str(&format!("\nThe reviewer answered:\n{}\n", a.words(form)));
        }
        for (_, y) in c.yours_after(n) {
            out.push_str(&format!("\nThe reviewer replies:\n\n{}\n", y.body.trim()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_agents_api::comment::send;

    #[test]
    fn a_reply_without_a_form_is_kept_in_the_thread_and_read_by_the_agent_in_its_order() {
        let mut list = vec![Comment {
            id: 1,
            state: State::Sent,
            body: "Why so?".into(),
            ..Default::default()
        }];
        let answer = |list: &[Comment], uid: &str, kind, body: &str| Answer {
            uid: uid.into(),
            id: 1,
            batch: list[0]
                .sent
                .as_ref()
                .map(|s| s.batch.clone())
                .unwrap_or_default(),
            kind,
            body: body.into(),
            form: None,
            at: 5,
        };
        send(&mut list, &[1], "s1", "");
        let said = answer(&list, "a", Kind::Addressed, "Done.");
        apply(&mut list, &[said]);
        list[0].say(" And the test? ", 7);
        list[0].say("One more thing.", 8);
        assert_eq!(list[0].state, State::Draft);
        assert!(list[0].answered());
        send(&mut list, &[1], "s1", "");
        let said = answer(&list, "b", Kind::Reply, "Added.");
        apply(&mut list, &[said]);
        let c = &list[0];
        assert!(!c.answered(), "the agent spoke last");
        assert_eq!(c.yours.len(), 2);
        assert_eq!(c.yours_after(1).count(), 2);
        let text = brief(Path::new("/nowhere"), &[c]);
        let at = |words: &str| {
            text.find(words)
                .unwrap_or_else(|| panic!("{words}: {text}"))
        };
        assert!(at("Why so?") < at("Done."));
        assert!(at("Done.") < at("And the test?"));
        assert!(at("And the test?") < at("One more thing."));
        assert!(at("One more thing.") < at("Added."));
    }

    #[test]
    fn a_note_on_a_plugins_place_reaches_the_agent_with_its_context_and_tool() {
        let mut note = artoo_agents_api::places::note(
            artoo_agents_api::comment::On {
                kind: "jira.issue".into(),
                data: r#"{"key":"PAY-412","para":4}"#.into(),
                reads: "PAY-412 · description · ¶4".into(),
                digest: "Done when the refund equals what was captured.\nCurrencies with 0 and 3 minor units have tests.".into(),
                tool: Some("jira_issue".into()),
            },
            "Work on this, but leave the report export out.".into(),
        );
        note.id = 7;
        let text = brief(Path::new("/no/such/root"), &[&note]);
        assert!(text.contains("## Comment 7 — PAY-412 · description · ¶4"));
        assert!(text.contains("> Done when the refund equals what was captured.\n> Currencies"));
        assert!(text.contains("Work on this, but leave the report export out."));
        assert!(text.contains("Call the tool `jira_issue` for more of it."));
        assert!(!text.contains("```"));
    }

    #[test]
    fn a_folders_note_reaches_the_agent_as_the_folder_and_all_in_it() {
        let note = review::Comment {
            id: 4,
            path: "src/".into(),
            body: "Use Money everywhere here.".into(),
            ..Default::default()
        };
        let here = std::env::temp_dir();
        std::fs::create_dir_all(here.join("src")).ok();
        let text = brief(&here, &[&note]);
        assert!(text.contains("## Comment 4 — src/ (the folder and everything in it)"));
        assert!(text.contains("Use Money everywhere here."));
        assert!(!text.contains("```"));
        let gone = brief(Path::new("/no/such/root"), &[&note]);
        assert!(gone.contains("src/ (a folder that is gone since)"));
    }

    #[test]
    fn an_event_says_once_which_chat_it_is_from() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let event = event("/p".into(), What::WorkingTree { unstaged: false });
        bus.opened_by(&event.uid, "s1").unwrap();
        bus.event(&event).unwrap();
        assert_eq!(bus.events().len(), 1);
        assert_eq!(bus.take_opener(&event.uid).as_deref(), Some("s1"));
        assert_eq!(bus.take_opener(&event.uid), None);
    }

    fn comment(id: u64) -> Comment {
        Comment {
            id,
            path: "src/a.rs".into(),
            line: 2,
            code: "let x = 1;".into(),
            body: "Clamp this.".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_question_with_a_form_is_kept_and_the_answer_goes_with_the_next_send() {
        let form: review::Form = serde_json::from_value(serde_json::json!({
            "kind": "one",
            "options": [{ "label": "Only after a failure" }, { "label": "In both cases" }]
        }))
        .unwrap();
        let mut comments = vec![comment(1)];
        let batch = send(&mut comments, &[1], "s1", "Fix login");
        let ask = Answer {
            uid: "u1".into(),
            id: 1,
            batch,
            kind: Kind::Reply,
            body: "When should lastForm be cleared?".into(),
            form: Some(form),
            at: 2,
        };
        assert!(apply(&mut comments, &[ask]));
        assert_eq!(
            comments[0].replies[0].form.as_ref().unwrap().options.len(),
            2
        );
        comments[0].answer = Some(review::Answered {
            picks: vec![1],
            note: "and on sign-out".into(),
            ..Default::default()
        });
        comments[0].thread = Some("> Ember: is this cleared?".into());
        let text = brief(Path::new("/nope"), &[&comments[0]]);
        assert!(text.contains("The reviewer answered:\nPicked: In both cases\nand on sign-out"));
        assert!(text.contains("> Ember: is this cleared?"));
        // A comment the agent began: its own words first, then the reviewer's reply to them.
        let mut own = comment(3);
        own.by = Some("Claude Code".into());
        own.body = "Then keep it.".into();
        own.replies = vec![Reply {
            body: "Kept as it was.\nThe test covers it.".into(),
            ..Default::default()
        }];
        let text = brief(Path::new("/nope"), &[&own]);
        assert!(
            text.contains("Your own comment here:\n> Kept as it was.\n> The test covers it.\n\nThe reviewer replies:\n\nThen keep it."),
            "{text}"
        );
        assert!(!text.contains("Your earlier answer"), "{text}");
        let confirm = review::Form {
            kind: review::FormKind::Confirm,
            ..Default::default()
        };
        assert_eq!(confirm.choices().len(), 2);
    }

    #[test]
    fn a_sent_comment_waits_for_its_chat_until_delivered() {
        let mut comments = vec![comment(1), comment(2)];
        let batch = send(&mut comments, &[1], "s1", "Fix login");
        assert_eq!(waiting(&comments, "s1").len(), 1);
        assert!(waiting(&comments, "s2").is_empty());
        let delivered = Answer {
            uid: uid(),
            id: 1,
            batch,
            kind: Kind::Delivered,
            body: String::new(),
            form: None,
            at: 0,
        };
        assert!(apply(&mut comments, std::slice::from_ref(&delivered)));
        assert!(waiting(&comments, "s1").is_empty());
        assert!(!apply(&mut comments, &[delivered]));
    }

    #[test]
    fn a_question_asked_again_keeps_the_answer_it_had() {
        use artoo_agents_api::comment::{Answered, Form, FormKind, FormOption};
        let mut comments = vec![comment(1)];
        let form = Form {
            kind: FormKind::One,
            options: ["a", "b"]
                .map(|l| FormOption {
                    label: l.into(),
                    ..Default::default()
                })
                .to_vec(),
        };
        let ask = |batch: String, uid: &str| Answer {
            uid: uid.into(),
            id: 1,
            batch,
            kind: Kind::Reply,
            body: "Which?".into(),
            form: Some(form.clone()),
            at: 5,
        };
        let first = send(&mut comments, &[1], "s1", "");
        apply(&mut comments, &[ask(first, "u1")]);
        let picked = Answered {
            picks: vec![1],
            ..Default::default()
        };
        comments[0].answer = Some(picked.clone());
        let second = send(&mut comments, &[1], "s1", "");
        apply(&mut comments, &[ask(second, "u2")]);
        let c = &comments[0];
        assert_eq!(c.replies.len(), 2);
        assert_eq!(c.replies[0].answered, Some(picked));
        assert_eq!(c.replies[1].answered, None);
        assert_eq!(c.answer, None);
    }

    #[test]
    fn an_answer_counts_once_and_only_for_its_sending() {
        let mut comments = vec![comment(1)];
        let first = send(&mut comments, &[1], "s1", "");
        let done = Answer {
            uid: "u1".into(),
            id: 1,
            batch: first,
            kind: Kind::Addressed,
            body: "Clamped to 0..100.".into(),
            form: None,
            at: 5,
        };
        apply(&mut comments, std::slice::from_ref(&done));
        apply(&mut comments, std::slice::from_ref(&done));
        assert_eq!(comments[0].state, State::Addressed);
        assert_eq!(comments[0].replies.len(), 1);
        // Reopened and sent again: the old answer is about the first sending.
        comments[0].state = State::Draft;
        send(&mut comments, &[1], "s1", "");
        let mut again = done.clone();
        again.uid = "u2".into();
        apply(&mut comments, &[again]);
        assert_eq!(comments[0].state, State::Sent);
    }

    #[test]
    fn chats_listen_while_fresh() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let root = PathBuf::from("/r");
        let chat = Chat {
            session: "s1".into(),
            agent: "Claude Code".into(),
            repo: root.clone(),
            // Its own watcher's process.
            watcher: 4242,
            beat: now(),
            ..Default::default()
        };
        bus.listen(&chat).unwrap();
        let chats = bus.chats(&root);
        assert_eq!(chats.len(), 1);
        assert!(chats[0].listening());
        // Half a minute quiet: a watcher has stopped, a session the app writes (Codex's, no watcher) has not.
        let quiet = Chat {
            beat: now() - 30,
            ..chat.clone()
        };
        assert!(!quiet.listening() && !quiet.limited());
        let codex = Chat {
            agent: "Codex".into(),
            watcher: 0,
            ..quiet
        };
        assert!(codex.listening() && codex.limited());
        assert!(bus.chats(Path::new("/other")).is_empty());
        bus.stop("s1");
        assert!(bus.chats(&root).is_empty());
    }

    #[test]
    fn a_window_is_there_while_its_process_lives_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let here = Presence {
            pid: std::process::id(),
            projects: vec!["/p".into()],
            beat: now(),
            tools: Vec::new(),
        };
        bus.present(1, &here).unwrap();
        // A process that has ended: this test binary run once more, only to list the tests.
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let gone = child.id();
        child.wait().unwrap();
        let ended = Presence {
            pid: gone,
            ..here.clone()
        };
        bus.present(2, &ended).unwrap();
        // Alive but quiet for long: not there, kept.
        let quiet = Presence {
            beat: now() - 120,
            ..here.clone()
        };
        bus.present(3, &quiet).unwrap();
        assert_eq!(bus.running(), vec![here]);
        let files = std::fs::read_dir(dir.path().join("agents/apps")).unwrap();
        assert_eq!(files.count(), 2, "the ended process's file is cleared");
        bus.absent(std::process::id(), 1);
        assert!(bus.running().is_empty());
    }

    #[test]
    fn an_event_is_taken_once() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let event = event("/p".into(), What::Open);
        bus.event(&event).unwrap();
        assert_eq!(bus.events(), vec![event.clone()]);
        assert!(bus.take_event(&event.uid));
        assert!(!bus.take_event(&event.uid));
        assert!(bus.events().is_empty());
    }

    #[test]
    fn a_place_pointed_at_reaches_the_app_and_is_said_short() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let places = [
            Place::File {
                path: "src/ui/nav.rs".into(),
                line: Some(785),
            },
            Place::Commit {
                id: "a1b2c3d4e5f6".into(),
            },
            Place::Request {
                iid: 12,
                note: None,
                draft: Some(9),
            },
        ];
        for place in &places {
            let what = What::Point {
                place: place.clone(),
            };
            bus.event(&event("/p".into(), what)).unwrap();
        }
        let read: Vec<String> = bus
            .events()
            .into_iter()
            .filter_map(|e| match e.what {
                What::Point { place } => Some(place.said(false)),
                _ => None,
            })
            .collect();
        assert_eq!(read.len(), 3);
        for said in ["nav.rs:785", "commit a1b2c3d", "!12, a pending comment"] {
            assert!(read.iter().any(|r| r == said), "{read:?}");
        }
    }

    #[test]
    fn answers_reach_the_comments_the_app_saved() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let root = PathBuf::from("/r");
        let mut comments = vec![comment(1)];
        let batch = send(&mut comments, &[1], "s1", "");
        let file = bus.comments_file(&root);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, serde_json::to_string(&comments).unwrap()).unwrap();
        let answer = Answer {
            uid: uid(),
            id: 1,
            batch,
            kind: Kind::Addressed,
            body: "Done.".into(),
            form: None,
            at: 1,
        };
        bus.answer(&root, &answer).unwrap();
        assert_eq!(bus.comments(&root)[0].state, State::Addressed);
    }

    #[test]
    fn a_message_wakes_its_chat_once_and_is_read_once_and_the_agents_words_are_kept() {
        let dir = tempfile::TempDir::new().unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let root = Path::new("/p");
        let message = Message {
            id: 1,
            session: "s1".into(),
            text: "Start with the form.".into(),
            at: 5,
            ..Default::default()
        };
        std::fs::create_dir_all(bus.messages_file(root).parent().unwrap()).unwrap();
        std::fs::write(
            bus.messages_file(root),
            serde_json::to_string(&[message]).unwrap(),
        )
        .unwrap();
        assert_eq!(waiting_messages(&bus.messages(root), "s1").len(), 1);
        assert!(waiting_messages(&bus.messages(root), "s2").is_empty());
        let receipt = |kind| Answer {
            uid: uid(),
            id: 1,
            batch: String::new(),
            kind,
            body: String::new(),
            form: None,
            at: 6,
        };
        bus.answer(root, &receipt(Kind::MessageDelivered)).unwrap();
        let after = bus.messages(root);
        assert!(after[0].delivered && !after[0].read);
        assert!(waiting_messages(&after, "s1").is_empty());
        bus.answer(root, &receipt(Kind::MessageRead)).unwrap();
        assert!(bus.messages(root)[0].read);
        // A receipt for a message is no answer to a comment of the same number.
        let mut comments = vec![comment(1)];
        let batch = send(&mut comments, &[1], "s1", "t");
        let mut stray = receipt(Kind::MessageRead);
        stray.batch = batch;
        assert!(!apply(&mut comments, &[stray]));
        bus.say(
            root,
            &Said {
                uid: uid(),
                session: "s1".into(),
                text: "Done · 2 files changed".into(),
                at: 9,
                status: true,
            },
        )
        .unwrap();
        assert_eq!(bus.said(root).len(), 1);
    }
}
