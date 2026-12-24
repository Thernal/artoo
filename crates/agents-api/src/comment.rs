//! Line comments for a coding agent (#165: the agents' model, which the tab's composer and lists speak): attached to
//! a file and to the text of a line rather than its number, so a rebase does not detach them, and exported as
//! markdown to paste into an agent. The agents keep them, per repository on this Mac (never in the repository).

/// Where a comment is now: the core finds a line written on again.
pub use artoo_core::anchor::{Place, find_line};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: u64,
    pub path: String,
    /// On the removed side of the diff.
    pub old: bool,
    /// The line number when it was written; the text below decides where it belongs now.
    pub line: u32,
    /// The commented line, as it was.
    pub code: String,
    /// A comment on several lines: the ones above `line`, as they were. The comment follows its
    /// last line; the range is that many lines above it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub above: Vec<String>,
    pub body: String,
    /// Where it was written: a commit or a version range, for the reader of the export.
    pub at: String,
    /// When it was written, seconds since the epoch (#201): its row says how long ago before the agent answers. 0
    /// for one written before it was kept.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub written: i64,
    /// The commit its line was read from, so the line can be followed when it changes (#46).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Where it is in its life with an agent.
    #[serde(default)]
    pub state: State,
    /// The chat it was sent to, once sent (`crate::bus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<Sent>,
    /// What the agent said about it since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<Reply>,
    /// The reviewer's answer to the agent's last question, to go with the next send (#10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answered>,
    /// Written on a GitLab / GitHub discussion (#50 G): that discussion as the agent should read
    /// it. Kept on this Mac, never posted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    /// The branch of the page it was written on: it goes to the chat working on that branch (#77).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Put away once it was read, addressed or resolved: out of the lists and off its line (#76).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// Begun by an agent, by its name (`Claude Code`; the owner, 2026-12-22: an agent comments as the reviewer does, no
    /// notes of its own): its first words are `replies[0]`, `body` the reviewer's answer to them, empty until written.
    /// On no line (an empty `path`, no `on`), it is a general comment on the changes it was left on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Its place when a plugin defines it (#212): an issue's paragraph, a board as it is filtered. None is the app's
    /// own kind, `line`: the file, line and code above, which are empty for a plugin's place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<On>,
    /// The reviewer's own words since, each a note of its own in the thread as on a merge request (the owner,
    /// 2026-12-24); `body` is the first of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yours: Vec<Yours>,
    /// The page it was written on, as `Route::text`: the comparison, the commit, the working tree, the request. A
    /// click on it goes back there (the owner, 2026-12-24). None for one kept before this was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// The section it was written in (#252): `code` for a file or folder read in Code, `request:398` for a request's
    /// diff, `branches` for one under Branches. It is drawn there alone; one kept before this is drawn wherever its
    /// file is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// `Comment::page` of one written on a file or folder read in Code.
pub const IN_CODE: &str = "code";

/// `Comment::page` of one written on a diff under Branches: a branch, its commits, two refs compared, the working
/// tree.
pub const IN_BRANCHES: &str = "branches";

/// `Comment::page` of one written on request `iid`'s diff, its commits or its versions.
pub fn in_request(iid: u64) -> String {
    format!("request:{iid}")
}

impl Comment {
    /// Whether it is drawn in section `here` (a `Comment::page`): the one it was written in, or anywhere when that
    /// was not kept.
    pub fn drawn_in(&self, here: &str) -> bool {
        self.page.as_deref().is_none_or(|page| page == here)
    }
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// The kind of the app's own place: a file, a line, the code on it (#212).
pub const LINE: &str = "line";

/// A note's place of a kind a plugin declares (#212, `crate::places`). The plugin's words for it are kept with the
/// note as they were when it was written, so the Agents window reads them while the plugin is off, and the MCP
/// server, which loads no plugin, gives them to the agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct On {
    /// `jira.issue`: the plugin's namespace, a dot, its name.
    pub kind: String,
    /// What the plugin finds the place again by, in its own form (a key and a paragraph, a board and its filter).
    pub data: String,
    /// How it reads on the note and in the Agents window: `PAY-412 · description · ¶4`.
    pub reads: String,
    /// The text an agent gets as the note's context: the paragraph, what the board shows.
    pub digest: String,
    /// The plugin's MCP tool that reads more of it (#213), as the agent calls it: `jira_issue`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}

/// A small form an agent asks with (#10 C, Design `design/next/agent-answer/kinds.html`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Form {
    pub kind: FormKind,
    /// The choices (one, many, plan, files, code, scale, line, text's suggestions, order's items).
    #[serde(default)]
    pub options: Vec<FormOption>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormKind {
    /// One of the options.
    #[default]
    One,
    /// Any of them.
    Many,
    /// Yes or no: the first two options (a default pair when none are given).
    Confirm,
    /// Steps to approve, each on or off.
    Plan,
    /// Versions of code, one to pick, stacked.
    Code,
    /// Files to touch, each on or off.
    Files,
    /// A name or text: suggestions to pick, or one's own in the note.
    Text,
    /// The items in the order they should go.
    Order,
    /// How far: one of a range of scopes.
    Scale,
    /// Which line: one of the lines given.
    Line,
}

impl FormKind {
    /// Whether several options can be on at once.
    pub fn many(self) -> bool {
        matches!(self, FormKind::Many | FormKind::Plan | FormKind::Files)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormOption {
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// For code: the lines of this version.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub code: Vec<String>,
    /// On to begin with (plan steps, files).
    #[serde(default)]
    pub on: bool,
}

impl Form {
    /// The options as drawn: Confirm's default pair when the agent gave none.
    pub fn choices(&self) -> Vec<FormOption> {
        if self.kind == FormKind::Confirm && self.options.len() < 2 {
            return ["Yes", "No"]
                .map(|l| FormOption {
                    label: l.to_owned(),
                    ..Default::default()
                })
                .to_vec();
        }
        self.options.clone()
    }
}

/// The reviewer's answer: the options picked (for Order, the new order), "your call", a note.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    #[serde(default)]
    pub picks: Vec<usize>,
    #[serde(default)]
    pub your_call: bool,
    #[serde(default)]
    pub note: String,
    /// Text's own value, typed in the form's field instead of a suggestion (#10 C).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
}

impl Answered {
    /// The answer short, as its row says it under the question (#201, `Your answer: From the toast`): what was
    /// picked, one's own value, your call, else the note's first line.
    pub fn gist(&self, form: Option<&Form>) -> String {
        if self.your_call {
            return "Your call".to_owned();
        }
        if !self.value.trim().is_empty() {
            return self.value.trim().to_owned();
        }
        let picked: Vec<String> = form.map_or_else(Vec::new, |form| {
            let choices = form.choices();
            (self.picks.iter())
                .filter_map(|&i| choices.get(i).map(|c| c.label.clone()))
                .collect()
        });
        match form.map(|f| f.kind) {
            _ if picked.is_empty() => (self.note.lines())
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .to_owned(),
            Some(FormKind::Order) => picked.join(" → "),
            _ => picked.join("; "),
        }
    }

    /// The answer as your own note says it under the question (Design round 70, C2): what was picked, then the note
    /// after a dash — `From the toast — keep the toast short.`; the note alone when nothing was picked.
    pub fn said(&self, form: Option<&Form>) -> String {
        let note = self.note.trim();
        let picked = self.your_call || !self.value.trim().is_empty() || !self.picks.is_empty();
        if !picked {
            return note.to_owned();
        }
        let gist = self.gist(form);
        match note.is_empty() {
            true => gist,
            false => format!("{gist} — {note}"),
        }
    }

    /// The answer in words, for the agent: what was picked, then the note.
    pub fn words(&self, form: Option<&Form>) -> String {
        let mut parts = Vec::new();
        if self.your_call {
            parts.push("Your call — decide yourself.".to_owned());
        } else if !self.value.trim().is_empty() {
            parts.push(format!("Use: {}", self.value.trim()));
        } else if let Some(form) = form {
            let choices = form.choices();
            let picked: Vec<String> = self
                .picks
                .iter()
                .filter_map(|&i| choices.get(i).map(|c| c.label.clone()))
                .collect();
            if !picked.is_empty() {
                parts.push(match form.kind {
                    FormKind::Order => format!("In this order: {}", picked.join(" → ")),
                    k if k.many() => format!("Picked: {}", picked.join("; ")),
                    _ => format!("Picked: {}", picked[0]),
                });
            }
        }
        if !self.note.trim().is_empty() {
            parts.push(self.note.trim().to_owned());
        }
        parts.join("\n")
    }
}

/// A comment's life with an agent: written, sent to a chat, done by the agent, confirmed by the
/// reviewer. Reopening puts it back to a draft, to be sent again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Draft,
    Sent,
    /// The agent says it is done; the reviewer has not looked yet.
    Addressed,
    Resolved,
}

/// What the agent did on comment `c`, as it is said: asked, your answer waiting to be sent, done, commented.
pub fn verb(c: &Comment) -> &'static str {
    match c.state {
        State::Addressed if c.by.is_some() && c.replies.len() < 2 => "commented",
        State::Addressed => "addressed your note",
        State::Draft => "asks you · answered, a draft",
        _ => "asks you",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    /// The chat's session id; empty for "whichever chat asks" (a new chat).
    pub session: String,
    /// What the reviewer saw the chat as, for the comment's line.
    pub title: String,
    /// The batch it went in: answers name it, so an old answer never touches a resent comment.
    pub batch: String,
    /// The chat's watcher has handed it over.
    #[serde(default)]
    pub delivered: bool,
    /// When it was sent, seconds since the epoch: its place in the conversation. 0 for one sent before it was kept
    /// (the conversation then reads `Comment::written`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    /// Unique, so an answer applied twice is applied once.
    pub uid: String,
    pub body: String,
    /// The form the agent asked with (#10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
    /// Seconds since the epoch.
    pub at: i64,
    /// The reviewer's answer to its form, kept when the agent asked again: an earlier question
    /// still shows what was picked (the developer, 2026-10-23: its options went).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<Answered>,
}

/// A note of the reviewer's in a comment's thread.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yours {
    /// How many of the agent's (`Comment::replies`) were there when it was written: it stands after them.
    pub after: usize,
    pub body: String,
    /// Seconds since the epoch.
    pub at: i64,
}

impl Comment {
    /// The reviewer's words added to the thread, a draft until it is sent.
    pub fn say(&mut self, words: &str, at: i64) {
        self.yours.push(Yours {
            after: self.replies.len(),
            body: words.trim().to_owned(),
            at,
        });
        self.state = State::Draft;
        self.archived = false;
    }

    /// The reviewer's notes that stand after `n` of the agent's, each with its place in `yours`.
    pub fn yours_after(&self, n: usize) -> impl Iterator<Item = (usize, &Yours)> {
        (self.yours.iter().enumerate()).filter(move |(_, y)| y.after == n)
    }

    /// Whether the reviewer spoke after the agent's last words: a pick on its form, or a note.
    pub fn answered(&self) -> bool {
        self.answer.is_some() || (self.yours.last()).is_some_and(|y| y.after >= self.replies.len())
    }

    /// Never sent: the reviewer's first words, still theirs alone.
    pub fn unsent(&self) -> bool {
        self.state == State::Draft && self.replies.is_empty() && self.yours.is_empty()
    }

    /// Still for the agent: not done by it, not confirmed by the reviewer.
    pub fn open(&self) -> bool {
        matches!(self.state, State::Draft | State::Sent)
    }

    /// `path:line`, or `path:first-last` for several lines, its last line now on `line`.
    pub fn at_line(&self, line: u32) -> String {
        match self.above.len() as u32 {
            0 => format!("{}:{line}", self.path),
            n => format!("{}:{}-{line}", self.path, line.saturating_sub(n)),
        }
    }

    /// A note on a whole folder (#97): its path ends with a slash, it has no line.
    pub fn is_folder(&self) -> bool {
        self.on.is_none() && self.path.ends_with('/')
    }

    /// An agent's comment on its changes as a whole, on no line (`by`).
    pub fn is_general(&self) -> bool {
        self.on.is_none() && self.path.is_empty()
    }

    /// The agent's own first words, on a comment it began (`by`).
    pub fn opening(&self) -> Option<&Reply> {
        self.by.as_ref().and(self.replies.first())
    }

    /// What the agent said after its first words: every reply, or all but the first on a comment it began.
    pub fn answers(&self) -> &[Reply] {
        match self.by {
            Some(_) => self.replies.get(1..).unwrap_or_default(),
            None => &self.replies,
        }
    }

    /// Its place's kind: `line`, or the plugin's (#212).
    pub fn kind(&self) -> &str {
        self.on.as_ref().map_or(LINE, |on| on.kind.as_str())
    }

    /// Where it is, short: `Money.kt:23`, `refunds/`, a plugin's words (`PAY-412 · description · ¶4`).
    pub fn reads(&self) -> String {
        if let Some(on) = &self.on {
            return on.reads.clone();
        }
        if self.is_general() {
            return self.changes();
        }
        if self.is_folder() {
            return self.path.clone();
        }
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        format!("{name}:{}", self.line)
    }

    /// Where it is, whole: `app/src/Money.kt:23`, a folder and everything in it, a plugin's words.
    pub fn reads_whole(&self) -> String {
        match &self.on {
            Some(on) => on.reads.clone(),
            None if self.is_general() => self.changes(),
            None if self.is_folder() => format!("{} — the folder and everything in it", self.path),
            None => format!("{}:{}", self.path, self.line),
        }
    }

    /// The changes a general comment is on, as `at` names them (`feature/login-state`, `the working tree`).
    fn changes(&self) -> String {
        match self.at.is_empty() {
            true => "The changes".to_owned(),
            false => self.at.clone(),
        }
    }

    /// The commented code as it was: the lines above, then the line.
    pub fn quoted(&self) -> String {
        let mut lines: Vec<&str> = self.above.iter().map(String::as_str).collect();
        lines.push(&self.code);
        lines.join("\n").trim_end().to_owned()
    }
}

/// The drafts the next sending takes, of `comments`.
pub fn drafts(comments: &[Comment]) -> Vec<u64> {
    comments
        .iter()
        .filter(|c| c.state == State::Draft)
        .map(|c| c.id)
        .collect()
}

/// The id a new one of `comments` takes.
pub fn next_id(comments: &[Comment]) -> u64 {
    comments.iter().map(|c| c.id).max().unwrap_or(0) + 1
}

/// Marks `ids` as sent to `session` in one new batch; returns the batch.
pub fn send(comments: &mut [Comment], ids: &[u64], session: &str, title: &str) -> String {
    let batch = artoo_core::platform::uid();
    let at = crate::bus::now();
    for c in comments.iter_mut().filter(|c| ids.contains(&c.id)) {
        c.state = State::Sent;
        c.sent = Some(Sent {
            session: session.to_owned(),
            title: title.to_owned(),
            batch: batch.clone(),
            delivered: false,
            at,
        });
    }
    batch
}

/// Where a comment is in its life with the agent, as the Agents window says it (#76).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The agent asked something and waits for the answer.
    Asks,
    /// Not sent yet, or sent back.
    Draft,
    /// Sent, not taken by its chat yet.
    Sent,
    /// Sent to a chat that is gone, never taken.
    Waiting,
    /// Taken by its chat.
    Working,
    Addressed,
    Resolved,
}

/// `c`'s kind; `alive` says whether a chat (by session) still listens.
pub fn kind_of(c: &Comment, alive: &dyn Fn(&str) -> bool) -> Kind {
    match c.state {
        State::Draft => Kind::Draft,
        // An agent's own first words are no answer: your reply to them, sent, is being worked on.
        State::Sent if !c.answers().is_empty() && !c.answered() => Kind::Asks,
        State::Sent => match &c.sent {
            Some(s) if s.delivered => Kind::Working,
            Some(s) if !s.session.is_empty() && !alive(&s.session) => Kind::Waiting,
            _ => Kind::Sent,
        },
        State::Addressed => Kind::Addressed,
        State::Resolved => Kind::Resolved,
    }
}

/// Finds `comment`'s line in a side of a file: where it was if it still reads the same, else the one
/// line that does; ambiguous or missing means outdated.
pub fn place<'a>(comment: &Comment, count: u32, line: impl Fn(u32) -> &'a str) -> Place {
    find_line(comment.line, &comment.code, count, line)
}

/// The repository's name in the data folder's file names.
pub fn key(root: &Path) -> String {
    root.display()
        .to_string()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}

/// `text` as a markdown quote.
pub fn quote(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    format!("> {}", text.replace('\n', "\n> "))
}

/// The comments as markdown for an agent: the file and line, the code, then what to change.
/// `places` gives each comment's current line, `None` when it is outdated.
pub fn export(repo: &str, comments: &[(Comment, Place)]) -> String {
    let mut out = format!(
        "# Review of {repo}\n\nAddress each comment below. Each names a file and line, quotes the line as the reviewer saw it, and says what to change.\n"
    );
    for (comment, place) in comments {
        if let Some(on) = &comment.on {
            out.push_str(&format!(
                "\n## {}\n\n{}\n\n{}\n\n_Written at {}._\n",
                on.reads,
                quote(&on.digest),
                comment.body.trim(),
                comment.at
            ));
            continue;
        }
        if comment.is_folder() {
            out.push_str(&format!(
                "\n## {} (the folder and everything in it)\n\n{}\n\n_Written at {}._\n",
                comment.path,
                comment.body.trim(),
                comment.at
            ));
            continue;
        }
        let at = match place {
            Place::Line(n) => comment.at_line(*n),
            Place::Outdated => format!("{} (the line has changed since)", comment.path),
        };
        let side = if comment.old { " (removed line)" } else { "" };
        out.push_str(&format!(
            "\n## {at}{side}\n\n```\n{}\n```\n\n{}\n\n_Written at {}._\n",
            comment.quoted(),
            comment.body.trim(),
            comment.at
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_is_said_with_its_note_after_a_dash() {
        let form = Form {
            kind: FormKind::One,
            options: ["From the toast", "From the form"]
                .map(|label| FormOption {
                    label: label.into(),
                    ..FormOption::default()
                })
                .to_vec(),
        };
        let mut a = Answered {
            picks: vec![0],
            note: " keep the toast short. ".into(),
            ..Answered::default()
        };
        assert_eq!(
            a.said(Some(&form)),
            "From the toast — keep the toast short."
        );
        a.note.clear();
        assert_eq!(a.said(Some(&form)), "From the toast");
        a.picks.clear();
        a.note = "Neither: ask me again\nlater".into();
        assert_eq!(a.said(Some(&form)), "Neither: ask me again\nlater");
    }

    #[test]
    fn a_comment_is_drawn_in_its_own_section_alone() {
        let on = |page: Option<String>| Comment {
            page,
            ..Default::default()
        };
        let branch = on(Some(IN_BRANCHES.into()));
        assert!(branch.drawn_in(IN_BRANCHES));
        assert!(!branch.drawn_in(&in_request(398)));
        assert!(!branch.drawn_in(IN_CODE));
        let request = on(Some(in_request(398)));
        assert!(request.drawn_in(&in_request(398)));
        assert!(!request.drawn_in(&in_request(399)));
        assert!(!request.drawn_in(IN_BRANCHES));
        // One kept before sections were: wherever its file is.
        assert!(on(None).drawn_in(IN_CODE) && on(None).drawn_in(&in_request(1)));
        // Kept and read back with its section; one without reads none.
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(
            serde_json::from_str::<Comment>(&json).unwrap().page,
            request.page
        );
        assert!(!serde_json::to_string(&on(None)).unwrap().contains("page"));
    }

    #[test]
    fn an_answer_is_said_short_under_its_question() {
        let form = Form {
            kind: FormKind::One,
            options: ["From the toast", "From the form"]
                .map(|l| FormOption {
                    label: l.to_owned(),
                    ..Default::default()
                })
                .to_vec(),
        };
        let picked = Answered {
            picks: vec![0],
            note: "and keep the form".into(),
            ..Default::default()
        };
        assert_eq!(picked.gist(Some(&form)), "From the toast");
        let call = Answered {
            your_call: true,
            ..Default::default()
        };
        assert_eq!(call.gist(Some(&form)), "Your call");
        let note = Answered {
            note: "\nNeither: retry on its own.\nThen a toast.".into(),
            ..Default::default()
        };
        assert_eq!(note.gist(Some(&form)), "Neither: retry on its own.");
    }

    fn comment(line: u32, code: &str) -> Comment {
        Comment {
            id: 1,
            path: "src/a.rs".into(),
            old: false,
            line,
            code: code.into(),
            body: "Clamp this.".into(),
            at: "c41d7be".into(),
            ..Default::default()
        }
    }

    fn lines<'a>(text: &'a [&'a str]) -> impl Fn(u32) -> &'a str {
        move |n| text[n as usize - 1]
    }

    #[test]
    fn a_comment_stays_where_its_line_is_unchanged() {
        let text = ["a", "let x = 1;", "b"];
        assert_eq!(
            place(&comment(2, "let x = 1;"), 3, lines(&text)),
            Place::Line(2)
        );
    }

    #[test]
    fn a_comment_follows_its_line_when_the_file_shifts() {
        let text = ["new", "a", "let x = 1;", "b"];
        assert_eq!(
            place(&comment(2, "let x = 1;"), 4, lines(&text)),
            Place::Line(3)
        );
    }

    #[test]
    fn a_changed_or_repeated_line_is_outdated() {
        let text = ["let x = 2;", "y", "y"];
        assert_eq!(
            place(&comment(1, "let x = 1;"), 3, lines(&text)),
            Place::Outdated
        );
        // Two candidates: guessing would attach the comment to the wrong one.
        assert_eq!(place(&comment(9, "y"), 3, lines(&text)), Place::Outdated);
        assert_eq!(place(&comment(1, "  "), 3, lines(&text)), Place::Outdated);
    }

    #[test]
    fn the_export_names_file_line_code_and_comment() {
        let c = comment(2, "let x = 1;");
        let text = export(
            "payments",
            &[(c.clone(), Place::Line(2)), (c, Place::Outdated)],
        );
        assert!(text.contains("## src/a.rs:2\n"));
        assert!(text.contains("```\nlet x = 1;\n```"));
        assert!(text.contains("Clamp this."));
        assert!(text.contains("(the line has changed since)"));
    }

    #[test]
    fn a_comment_on_several_lines_names_and_quotes_them_all() {
        let mut c = comment(12, "    x");
        c.above = vec!["fn f() {".into(), "    let y = 2;".into()];
        assert_eq!(c.at_line(14), "src/a.rs:12-14");
        assert_eq!(c.quoted(), "fn f() {\n    let y = 2;\n    x");
        let export = export("repo", &[(c, Place::Line(14))]);
        assert!(export.contains("## src/a.rs:12-14"));
    }

    #[test]
    fn comments_round_trip_as_json() {
        let c = vec![comment(2, "let x = 1;")];
        let body = serde_json::to_string_pretty(&c).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Comment>>(&body).unwrap(), c);
    }
}
