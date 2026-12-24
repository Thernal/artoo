//! The Agents tab's sessions (#220): what each of the project's sessions is doing, in the order the list shows them —
//! those waiting for the reviewer first, then by their last message, the ended ones last and only for the day they
//! ended; one asleep is said so, whatever waits for it. Pure: the window draws what this says.

use crate::agents::{Chat, Life};
use artoo_agents_api::comment::{Comment, FormKind, Kind, State, kind_of};
use artoo_agents_api::conversation::{Entry, Message, Said, conversation, working_on};
use artoo_ui_kit::format;

/// What a session is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doing {
    /// It asked a question and waits for the answer.
    Asks(String),
    /// It proposed a plan and waits for the OK.
    WaitsOk,
    /// Working on this many of the reviewer's comments.
    Working(usize),
    /// Listening, nothing to do; `last` the words it ended on, if any.
    Done,
    /// Nobody wrote in it for hours, so it does not listen; this many comments wait until someone does.
    Asleep(usize),
    /// Gone, with nothing waiting.
    Ended,
}

/// One session of the list.
#[derive(Clone, Debug)]
pub struct Session {
    pub chat: Chat,
    pub doing: Doing,
    /// Its last message, seconds since the epoch (else when it was last heard).
    pub last: i64,
    /// Its first message, seconds since the epoch (else when it was last heard): when it started, for the row's tip.
    pub first: i64,
    /// The words it last said, for the row.
    pub said: String,
}

impl Session {
    /// Waiting for the reviewer.
    pub fn waits(&self) -> bool {
        matches!(self.doing, Doing::Asks(_) | Doing::WaitsOk)
    }

    pub fn ended(&self) -> bool {
        self.doing == Doing::Ended
    }

    /// The row's tip: who it is, and for an ended one when it began and ended and that it leaves the list tomorrow.
    pub fn tip(&self) -> String {
        let head = format!("{} · {}", self.chat.agent, name(&self.chat));
        if self.ended() {
            format!(
                "{head}\nStarted at {}; ended at {}. It leaves this list tomorrow.",
                format::clock(self.first),
                format::clock(self.last)
            )
        } else {
            head
        }
    }

    /// The row's second line.
    pub fn line(&self) -> String {
        match &self.doing {
            Doing::Asks(q) if !q.is_empty() => format!("Asks you · {q}"),
            Doing::Asks(_) => "Asks you".to_owned(),
            Doing::WaitsOk => "Waits for your OK".to_owned(),
            Doing::Working(1) => "Working on your comment".to_owned(),
            Doing::Working(n) => format!("Working on {n} of your comments"),
            Doing::Done if !self.said.is_empty() => self.said.clone(),
            Doing::Done => format!("Done {}", format::clock(self.last)),
            Doing::Asleep(0) => "Asleep · listens again once you write in it".to_owned(),
            Doing::Asleep(n) => format!(
                "Asleep · takes your {} once you write in it",
                format::plural(*n, "comment")
            ),
            Doing::Ended => format!("Ended {}", format::clock(self.last)),
        }
    }

    /// The head's words under the name: the agent and how it is.
    pub fn head_line(&self) -> String {
        let how = match &self.doing {
            Doing::Asks(_) => "asks you".to_owned(),
            Doing::WaitsOk => "waits for your OK".to_owned(),
            Doing::Working(1) => "working on your comment".to_owned(),
            Doing::Working(_) => "working on your comments".to_owned(),
            Doing::Done => format!("done {}", format::clock(self.last)),
            Doing::Asleep(_) => "asleep, listens again once you write in it".to_owned(),
            Doing::Ended => format!("ended {}", format::clock(self.last)),
        };
        format!("{} · {how}", self.chat.agent)
    }
}

/// The session's name: its title, else its agent.
pub fn name(chat: &Chat) -> String {
    if chat.title.is_empty() {
        chat.agent.clone()
    } else {
        chat.title.clone()
    }
}

/// The sessions to list, in order: waiting, the rest by last message, then the ones that ended today. `now` is
/// seconds since the epoch.
pub fn sessions(
    chats: &[Chat],
    comments: &[Comment],
    messages: &[Message],
    said: &[Said],
    now: i64,
) -> Vec<Session> {
    let alive = |s: &str| chats.iter().any(|c| c.session == s && c.listening());
    let offset = format::local_offset(now);
    let midnight = (now + offset).div_euclid(86400) * 86400 - offset;
    let mut out: Vec<Session> = chats
        .iter()
        .map(|chat| {
            let talk = conversation(comments, messages, said, &chat.session);
            let last = talk.iter().map(Entry::at).max().unwrap_or(chat.beat);
            let first = talk.iter().map(Entry::at).min().unwrap_or(chat.beat);
            let words = talk
                .iter()
                .rev()
                .find_map(|e| match e {
                    Entry::Claude { text, .. } if !text.is_empty() => Some(text.as_str()),
                    _ => None,
                })
                .map(|t| format::one_line(t, false))
                .unwrap_or_default();
            let asks = comments
                .iter()
                .filter(|c| {
                    c.sent.as_ref().is_some_and(|s| s.session == chat.session)
                        && kind_of(c, &alive) == Kind::Asks
                })
                .filter_map(|c| c.replies.last())
                .next_back();
            let working = working_on(comments, &chat.session).len();
            let doing = match asks {
                Some(r) if r.form.as_ref().is_some_and(|f| f.kind == FormKind::Plan) => {
                    Doing::WaitsOk
                }
                Some(r) => Doing::Asks(format::one_line(&r.body, false)),
                None if chat.asleep() => Doing::Asleep(working),
                None if chat.life == Life::Ended => Doing::Ended,
                None if working > 0 => Doing::Working(working),
                None if chat.listening() => Doing::Done,
                None => Doing::Ended,
            };
            Session {
                chat: chat.clone(),
                doing,
                last,
                first,
                said: words,
            }
        })
        .filter(|s| !s.ended() || s.last >= midnight)
        .collect();
    out.sort_by_key(|s| (s.ended(), !s.waits(), std::cmp::Reverse(s.last)));
    out
}

/// The comments not sent that go to `chat`: the ones written for it (`crate::targets`); of those written for no chat,
/// or for one that ended, the ones on its branch, the ones written on no branch, and the
/// ones on a branch no chat of `chats` listens on, which a send takes past their branch (artoo-reports #25: drafts on
/// a compare whose head no agent has checked out were in no session, and Send all had nothing to send).
pub fn drafts_of<'a>(comments: &'a [Comment], chat: &Chat, chats: &[Chat]) -> Vec<&'a Comment> {
    let taken = |b: &str| chats.iter().any(|c| c.listening() && c.branch == b);
    let mut out: Vec<&Comment> = comments
        .iter()
        .filter(|c| c.state == State::Draft && !c.archived)
        .filter(|c| {
            if let Some(ours) = crate::targets::waits_for(c, &chat.session, chats) {
                return ours;
            }
            chat.branch.is_empty()
                || c.branch
                    .as_deref()
                    .is_none_or(|b| b.is_empty() || b == chat.branch || !taken(b))
        })
        .collect();
    out.sort_by_key(|c| c.id);
    out
}

/// How many comments wait to be sent to `chat` (the `Drafts` count).
pub fn drafts(comments: &[Comment], chat: &Chat, chats: &[Chat]) -> usize {
    drafts_of(comments, chat, chats).len()
}

/// The summary over the list (`8 sessions · 2 wait for you`), only when there are many.
pub fn summary(list: &[Session]) -> Option<String> {
    if list.len() < MANY {
        return None;
    }
    let waiting = list.iter().filter(|s| s.waits()).count();
    let mut head = format::plural(list.len(), "session");
    if waiting > 0 {
        head = format!("{head} · {waiting} wait for you");
    }
    Some(head)
}

/// From this many sessions the list says how many there are.
pub const MANY: usize = 5;

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_agents_api::comment::{Form, Reply, Sent};

    fn chat(session: &str, beat: i64) -> Chat {
        Chat {
            session: session.into(),
            agent: "Claude Code".into(),
            title: session.into(),
            beat,
            watcher: 1,
            ..Default::default()
        }
    }

    fn sent(id: u64, session: &str, at: i64) -> Comment {
        Comment {
            id,
            state: State::Sent,
            sent: Some(Sent {
                session: session.into(),
                at,
                delivered: true,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn those_waiting_come_first_then_by_last_message_and_the_ended_last() {
        let now = crate::agents::now();
        let chats = [
            chat("quiet", now),
            chat("busy", now),
            chat("asks", now),
            chat("gone", now - 3600),
        ];
        let mut asked = sent(3, "asks", now - 300);
        asked.replies.push(Reply {
            body: "Which error text?".into(),
            form: Some(Form::default()),
            at: now - 290,
            ..Default::default()
        });
        let comments = [
            sent(1, "busy", now - 10),
            asked,
            sent(2, "quiet", now - 900),
        ];
        let comments = {
            let mut c = comments.to_vec();
            c[2].replies.push(Reply {
                body: "Done".into(),
                at: now - 800,
                ..Default::default()
            });
            c[2].state = State::Addressed;
            c
        };
        // The day it is judged on is the one the ended session's last message is in, whatever the time of day.
        let list = sessions(&chats, &comments, &[], &[], now - 3600);
        let names: Vec<_> = list.iter().map(|s| s.chat.session.as_str()).collect();
        assert_eq!(names, ["asks", "busy", "quiet", "gone"]);
        assert_eq!(list[0].doing, Doing::Asks("Which error text?".into()));
        assert_eq!(list[1].doing, Doing::Working(1));
        assert_eq!(list[2].doing, Doing::Done);
        assert!(list[3].ended());
    }

    #[test]
    fn a_plan_waits_for_the_ok_and_an_ended_session_leaves_the_next_day() {
        let now = crate::agents::now();
        let mut planned = sent(1, "p", now - 60);
        planned.replies.push(Reply {
            form: Some(Form {
                kind: FormKind::Plan,
                ..Default::default()
            }),
            at: now - 30,
            ..Default::default()
        });
        let list = sessions(&[chat("p", now)], &[planned], &[], &[], now);
        assert_eq!(list[0].doing, Doing::WaitsOk);
        assert_eq!(list[0].head_line(), "Claude Code · waits for your OK");
        let old = chat("old", now - 3 * 86400);
        assert!(sessions(&[old], &[], &[], &[], now).is_empty());
    }

    #[test]
    fn one_asleep_is_not_working_on_what_waits_for_it_and_one_over_has_ended() {
        let now = crate::agents::now();
        let mut asleep = chat("a", now);
        asleep.life = Life::Asleep;
        let waits = sent(1, "a", now - 5);
        let list = sessions(std::slice::from_ref(&asleep), &[waits], &[], &[], now);
        assert_eq!(list[0].doing, Doing::Asleep(1));
        assert!(!list[0].ended());
        assert_eq!(
            list[0].line(),
            "Asleep · takes your 1 comment once you write in it"
        );
        let list = sessions(&[asleep.clone()], &[], &[], &[], now);
        assert_eq!(
            list[0].line(),
            "Asleep · listens again once you write in it"
        );
        asleep.life = Life::Ended;
        let list = sessions(&[asleep], &[sent(1, "a", now)], &[], &[], now);
        assert!(list[0].ended());
    }

    #[test]
    fn not_sent_counts_the_drafts_alone() {
        let draft = Comment::default();
        let archived = Comment {
            archived: true,
            ..Default::default()
        };
        let chat = chat("a", 1);
        assert_eq!(drafts(&[draft, archived, sent(1, "a", 1)], &chat, &[]), 1);
    }

    #[test]
    fn not_sent_counts_the_drafts_of_the_sessions_branch() {
        let mut chat = chat("a", 1);
        chat.branch = "fix".into();
        let on = |id, branch: Option<&str>| Comment {
            id,
            branch: branch.map(str::to_owned),
            ..Default::default()
        };
        let all = [on(1, Some("fix")), on(2, Some("other")), on(3, None)];
        let mut other = chat.clone();
        other.branch = "other".into();
        other.watcher = 1;
        other.beat = crate::agents::now();
        assert!(other.listening());
        assert_eq!(drafts(&all, &chat, &[chat.clone(), other]), 2);
        // No chat listens on "other": its draft goes with a send to any (artoo-reports #25).
        assert_eq!(drafts(&all, &chat, std::slice::from_ref(&chat)), 3);
        chat.branch.clear();
        assert_eq!(drafts(&all, &chat, &[]), 3);
    }

    #[test]
    fn the_list_counts_itself_only_when_many() {
        let at = |n: usize| -> Vec<Session> {
            (0..n)
                .map(|i| Session {
                    chat: chat(&i.to_string(), 1),
                    doing: if i == 0 { Doing::WaitsOk } else { Doing::Done },
                    last: 1,
                    first: 1,
                    said: String::new(),
                })
                .collect()
        };
        assert_eq!(summary(&at(3)), None);
        assert_eq!(
            summary(&at(8)).as_deref(),
            Some("8 sessions · 1 wait for you")
        );
    }
}
