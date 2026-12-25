//! Changes sent to GitLab or GitHub, shown before the host answers (#139). Each change is a list of
//! `Op`s on a request; what shows is what the host last gave with the changes still waiting applied
//! on top, so two in flight, or a read arriving between them, lose neither, and a refusal takes back
//! only its own. New items get temporary ids, kept in their op, so applying it again gives the same
//! ones. While an op applies, its item is faded and says what it waits for where its time goes.
//!
//! The host's answer to a change stamps it with a tick; a read begun at tick `t` holds every change
//! answered before `t`, so when it arrives those stop applying and the rest go on top of it.

use crate::notices::Notices;
use crate::requests::Requests;
use crate::unsent::{Kept, Words};
use artoo_hosts_api::{Approvals, Draft, Host, Note, Place, Thread};
use artoo_requests_api::{Answered, Change, Moved};
use gpui::{Context, Entity};
use std::sync::Arc;

/// How faded a waiting item is.
pub const FADED: f32 = 0.5;

/// What a change does to a request's discussions, pending comments or approvals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// A reply, note `note`, in discussion `thread`.
    Reply {
        thread: String,
        note: u64,
        body: String,
    },
    /// A new discussion with its first note: on a line, or a comment on the request.
    Discussion {
        thread: String,
        note: u64,
        body: String,
        at: Option<At>,
    },
    Edit {
        note: u64,
        body: String,
    },
    /// The note stays, faded, until the host has taken it away.
    Delete {
        note: u64,
    },
    Resolve {
        thread: String,
        resolved: bool,
    },
    /// A pending comment written.
    Draft(Draft),
    /// Pending comment `id` written again (#200).
    EditDraft {
        id: u64,
        body: String,
    },
    /// A pending comment deleted: it stays, faded, until the host has taken it away.
    DropDraft(u64),
    /// Pending comments published (Send this now, Submit review): each, by its id, becomes a
    /// discussion with a temporary id and note.
    Publish(Vec<(u64, String, u64)>),
    Approve {
        mine: bool,
    },
}

/// A new discussion's line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub path: String,
    pub new_line: Option<u32>,
    pub old_line: Option<u32>,
}

/// What a change shows, and what it waits for.
struct Sent {
    key: u64,
    iid: u64,
    ops: Vec<Op>,
    /// When it was made: the time of what it adds.
    at: i64,
    /// The tick of the host's answer.
    done: Option<u64>,
    /// A comment's words, to keep it when the host does not take it; and it, kept, once it did not.
    words: Option<Words>,
    unsent: Option<Kept>,
}

/// Who makes the changes: their name and their host login.
pub type Me<'a> = (&'a str, &'a str);

#[derive(Default)]
pub struct Waiting {
    changes: Vec<Sent>,
    tick: u64,
    next: u64,
}

/// Temporary ids are counted down from the top, far from any a host gives.
const TEMP: u64 = u64::MAX - (1 << 40);
const TEMP_THREAD: &str = "waiting|";

/// An id `Waiting::temp` gave: the item is not on the host yet.
pub fn is_temp(id: u64) -> bool {
    id > TEMP
}

/// A discussion id `Waiting::temp_thread` gave.
pub fn is_temp_thread(id: &str) -> bool {
    id.starts_with(TEMP_THREAD)
}

impl Waiting {
    /// A temporary id for a new note or pending comment.
    pub fn temp(&mut self) -> u64 {
        self.next += 1;
        u64::MAX - self.next
    }

    /// A temporary id for a new discussion.
    pub fn temp_thread(&mut self) -> String {
        format!("{TEMP_THREAD}{}", self.temp())
    }

    /// The tick a read begun now starts at.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// `ops` on request `iid` go to the host; the key names the change when it answers.
    pub fn send(&mut self, iid: u64, ops: Vec<Op>, at: i64) -> u64 {
        self.say(iid, ops, None, at)
    }

    /// The same for a comment, `words` kept to send it again when the host does not take it.
    pub(crate) fn say(&mut self, iid: u64, ops: Vec<Op>, words: Option<Words>, at: i64) -> u64 {
        self.next += 1;
        let key = self.next;
        self.changes.push(Sent {
            key,
            iid,
            ops,
            at,
            done: None,
            words,
            unsent: None,
        });
        key
    }

    /// A comment that did not go in an earlier run (`ops` as it shows).
    pub(crate) fn hold(&mut self, kept: Kept, ops: Vec<Op>) {
        let key = self.send(kept.number, ops, kept.at);
        if let Some(c) = self.changes.iter_mut().find(|c| c.key == key) {
            c.unsent = Some(kept);
        }
    }

    /// The host did not take change `key`, for `why`: a comment stays, no longer on its way, and is given to be
    /// written on disk; `None` for a change that writes nothing.
    pub(crate) fn not_sent(&mut self, key: u64, project: String, why: String) -> Option<Kept> {
        let c = self.changes.iter_mut().find(|c| c.key == key)?;
        c.unsent = Some(Kept {
            project,
            number: c.iid,
            at: c.at,
            why,
            words: c.words.take()?,
        });
        c.unsent.clone()
    }

    /// The change whose comment `id` was not sent.
    fn unsent_at(&self, id: u64) -> Option<usize> {
        self.changes.iter().position(|c| {
            c.unsent.is_some()
                && c.ops.iter().any(|op| match op {
                    Op::Reply { note, .. } | Op::Discussion { note, .. } => *note == id,
                    Op::Draft(d) => d.id == id,
                    _ => false,
                })
        })
    }

    /// Why comment `id` was not sent.
    pub fn unsent(&self, id: u64) -> Option<&str> {
        let c = &self.changes[self.unsent_at(id)?];
        c.unsent.as_ref().map(|k| k.why.as_str())
    }

    /// Comment `id`, not sent, taken out: to be sent again or let go.
    pub(crate) fn take_unsent(&mut self, id: u64) -> Option<Kept> {
        let ix = self.unsent_at(id)?;
        self.changes.remove(ix).unsent
    }

    /// The host took change `key`: it applies until a read begun after now arrives.
    pub fn took(&mut self, key: u64) {
        if let Some(c) = self.changes.iter_mut().find(|c| c.key == key) {
            c.done = Some(self.tick);
            self.tick += 1;
        }
    }

    /// The host refused change `key`: it is taken back.
    pub fn refused(&mut self, key: u64) {
        self.changes.retain(|c| c.key != key);
    }

    /// The changes answered that every reader holds by now are let go: `held(iid, done)` says
    /// whether what shows of request `iid` was read after the answer at tick `done`.
    pub fn settle(&mut self, held: impl Fn(u64, u64) -> bool) {
        self.changes
            .retain(|c| c.done.is_none_or(|done| !held(c.iid, done)));
    }

    /// Whether any change on request `iid` waits on what a read begun at `from` holds.
    pub fn any(&self, iid: u64, from: u64) -> bool {
        self.on(iid, from).next().is_some()
    }

    /// The changes on request `iid` that a read begun at tick `from` does not hold, oldest first.
    fn on(&self, iid: u64, from: u64) -> impl Iterator<Item = (&Op, i64)> {
        self.changes
            .iter()
            .filter(move |c| c.iid == iid && c.done.is_none_or(|done| done >= from))
            .flat_map(|c| c.ops.iter().map(move |op| (op, c.at)))
    }

    /// Those of them still on their way, newest first: not what the host did not take.
    fn going(&self, iid: u64, from: u64) -> impl Iterator<Item = &Op> {
        (self.changes.iter().rev())
            .filter(move |c| c.iid == iid && c.done.is_none_or(|done| done >= from))
            .filter(|c| c.unsent.is_none())
            .flat_map(|c| c.ops.iter().rev())
    }

    /// The changes waiting on request `iid` applied to what a read begun at `from` gave.
    pub fn apply(
        &self,
        iid: u64,
        from: u64,
        me: Me,
        threads: &mut Vec<Thread>,
        drafts: &mut Vec<Draft>,
        approvals: &mut Option<Approvals>,
    ) {
        let note = |id: u64, body: &str, at: i64| Note {
            id,
            author: me.0.to_owned(),
            login: me.1.to_owned(),
            body: body.to_owned(),
            created: at,
            edited: false,
        };
        let discussion = |id: &str, note: Note, at: Option<&At>| Thread {
            id: id.to_owned(),
            notes: vec![note],
            path: at.map(|a| a.path.clone()),
            new_line: at.and_then(|a| a.new_line),
            old_line: at.and_then(|a| a.old_line),
            resolved: false,
            resolvable: at.is_some(),
            resolved_by: None,
            resolved_at: 0,
            commit: None,
            outdated: false,
        };
        for (op, at) in self.on(iid, from) {
            match op {
                Op::Reply {
                    thread,
                    note: id,
                    body,
                } => {
                    if let Some(t) = threads.iter_mut().find(|t| t.id == *thread)
                        && !t.notes.iter().any(|n| n.id == *id)
                    {
                        t.notes.push(note(*id, body, at));
                    }
                }
                Op::Discussion {
                    thread,
                    note: id,
                    body,
                    at: line,
                } => {
                    if !threads.iter().any(|t| t.id == *thread) {
                        threads.push(discussion(thread, note(*id, body, at), line.as_ref()));
                    }
                }
                Op::Edit { note: id, body } => {
                    if let Some(n) = threads
                        .iter_mut()
                        .flat_map(|t| t.notes.iter_mut())
                        .find(|n| n.id == *id)
                    {
                        n.body.clone_from(body);
                    }
                }
                Op::Resolve { thread, resolved } => {
                    if let Some(t) = threads.iter_mut().find(|t| t.id == *thread) {
                        t.resolved = *resolved;
                        t.resolved_by = resolved.then(|| (me.0.to_owned(), me.1.to_owned()));
                        t.resolved_at = at;
                    }
                }
                Op::Draft(d) => {
                    if !drafts.iter().any(|x| x.id == d.id) {
                        drafts.push(d.clone());
                    }
                }
                Op::EditDraft { id, body } => {
                    if let Some(d) = drafts.iter_mut().find(|d| d.id == *id) {
                        d.body.clone_from(body);
                    }
                }
                Op::Publish(sent) => {
                    for (id, thread, n) in sent {
                        if let Some(ix) = drafts.iter().position(|d| d.id == *id) {
                            let d = drafts.remove(ix);
                            let line = d.path.map(|path| At {
                                path,
                                new_line: d.new_line,
                                old_line: d.old_line,
                            });
                            threads.push(discussion(thread, note(*n, &d.body, at), line.as_ref()));
                        }
                    }
                }
                Op::Approve { mine } => {
                    if let Some(a) = approvals.as_mut().filter(|a| a.mine != *mine) {
                        a.mine = *mine;
                        a.mine_at = mine.then_some(at);
                        if *mine {
                            a.by.push(me.0.to_owned());
                            a.left = a.left.saturating_sub(1);
                        } else {
                            if let Some(ix) = a.by.iter().position(|b| b == me.0) {
                                a.by.remove(ix);
                                if ix < a.at.len() {
                                    a.at.remove(ix);
                                }
                            }
                            if a.required > 0 {
                                a.left = (a.left + 1).min(a.required);
                            }
                        }
                    }
                }
                Op::Delete { .. } | Op::DropDraft(_) => {}
            }
        }
    }

    /// What note `id` waits for, while it does.
    pub fn note(&self, iid: u64, from: u64, id: u64) -> Option<&'static str> {
        self.going(iid, from).find_map(|op| match op {
            Op::Reply { note, .. } | Op::Discussion { note, .. } if *note == id => Some("Sending…"),
            Op::Publish(sent) if sent.iter().any(|(_, _, n)| *n == id) => Some("Sending…"),
            Op::Edit { note, .. } if *note == id => Some("Saving…"),
            Op::Delete { note } if *note == id => Some("Deleting…"),
            _ => None,
        })
    }

    /// What discussion `id` waits for, while it does.
    pub fn thread(&self, iid: u64, from: u64, id: &str) -> Option<&'static str> {
        self.going(iid, from).find_map(|op| match op {
            Op::Discussion { thread, .. } if thread == id => Some("Sending…"),
            Op::Publish(sent) if sent.iter().any(|(_, t, _)| t == id) => Some("Sending…"),
            Op::Resolve { thread, resolved } if thread == id => Some(if *resolved {
                "Resolving…"
            } else {
                "Reopening…"
            }),
            _ => None,
        })
    }

    /// What pending comment `id` waits for, while it does.
    pub fn draft(&self, iid: u64, from: u64, id: u64) -> Option<&'static str> {
        self.going(iid, from).find_map(|op| match op {
            Op::Draft(d) if d.id == id => Some("Saving…"),
            Op::EditDraft { id: d, .. } if *d == id => Some("Saving…"),
            Op::DropDraft(d) if *d == id => Some("Deleting…"),
            _ => None,
        })
    }

    /// Whether an approval, or its taking back, waits.
    pub fn approving(&self, iid: u64, from: u64) -> bool {
        self.going(iid, from)
            .any(|op| matches!(op, Op::Approve { .. }))
    }
}

/// What the request open showed before the waiting changes went on it: the host's last answer.
#[derive(Default)]
pub struct Base {
    pub threads: Vec<Thread>,
    pub drafts: Vec<Draft>,
    pub approvals: Option<Approvals>,
}

impl Requests {
    /// A note's time, short as Design's threads tell it (`19h`), or what it waits for; and whether it waits.
    pub fn note_time(&self, id: u64, created: i64) -> (String, bool) {
        match self
            .current
            .and_then(|iid| self.waiting.note(iid, self.from, id))
        {
            Some(word) => (word.to_owned(), true),
            None if self.waiting.unsent(id).is_some() => ("Not sent".to_owned(), false),
            None => (artoo_ui_kit::format::short_ago(created), false),
        }
    }

    /// What the open request's discussion `id` waits for.
    pub fn thread_waits(&self, id: &str) -> Option<&'static str> {
        let iid = self.current?;
        self.waiting.thread(iid, self.from, id)
    }

    /// What the open request's pending comment `id` waits for.
    pub fn draft_waits(&self, id: u64) -> Option<&'static str> {
        let iid = self.current?;
        self.waiting.draft(iid, self.from, id)
    }

    /// Whether the open request's approval waits.
    pub fn approval_waits(&self) -> bool {
        self.current
            .is_some_and(|iid| self.waiting.approving(iid, self.from))
    }

    /// What `change` on request `iid` shows until the host answers, and the host's call.
    pub(crate) fn ops_of(&mut self, iid: u64, change: Change) -> (Vec<Op>, Work) {
        let w = &mut self.waiting;
        match change {
            // Taken before it gets here (`over_unsent`).
            Change::Again(_) => (Vec::new(), Box::new(|_: Arc<dyn Host>| Ok(()))),
            Change::Reply { thread, body } => (
                vec![Op::Reply {
                    thread: thread.clone(),
                    note: w.temp(),
                    body: body.clone(),
                }],
                Box::new(move |host: Arc<dyn Host>| host.reply(iid, &thread, &body)),
            ),
            Change::Comment { body } => (
                vec![Op::Discussion {
                    thread: w.temp_thread(),
                    note: w.temp(),
                    body: body.clone(),
                    at: None,
                }],
                Box::new(move |host: Arc<dyn Host>| host.comment(iid, &body)),
            ),
            Change::CommentDraft { body } => (
                vec![Op::Draft(Draft {
                    id: w.temp(),
                    body: body.clone(),
                    path: None,
                    new_line: None,
                    old_line: None,
                    reply_to: None,
                })],
                Box::new(move |host: Arc<dyn Host>| host.comment_draft(iid, &body)),
            ),
            Change::OnLine {
                head,
                path,
                old_path,
                new_line,
                old_line,
                range,
                body,
                draft,
            } => {
                // Shown at once where it was written: a pending comment, or a discussion.
                let op = if draft {
                    Op::Draft(Draft {
                        id: w.temp(),
                        body: body.clone(),
                        path: Some(path.clone()),
                        new_line,
                        old_line,
                        reply_to: None,
                    })
                } else {
                    Op::Discussion {
                        thread: w.temp_thread(),
                        note: w.temp(),
                        body: body.clone(),
                        at: Some(At {
                            path: path.clone(),
                            new_line,
                            old_line,
                        }),
                    }
                };
                let work = move |host: Arc<dyn Host>| {
                    let place = Place {
                        path: &path,
                        old_path: &old_path,
                        new_line,
                        old_line,
                        range,
                    };
                    host.post_discussion(iid, &head, &place, &body, draft)
                        .map(|_| ())
                };
                (vec![op], Box::new(work))
            }
            Change::ReplyDraft { thread, body } => (
                vec![Op::Draft(Draft {
                    id: w.temp(),
                    body: body.clone(),
                    path: None,
                    new_line: None,
                    old_line: None,
                    reply_to: Some(thread.clone()),
                })],
                Box::new(move |host: Arc<dyn Host>| host.reply_draft(iid, &thread, &body)),
            ),
            Change::EditDraft { id, body } => (
                vec![Op::EditDraft {
                    id,
                    body: body.clone(),
                }],
                Box::new(move |host: Arc<dyn Host>| host.edit_draft(iid, id, &body)),
            ),
            Change::Edit { thread, note, body } => (
                vec![Op::Edit {
                    note,
                    body: body.clone(),
                }],
                Box::new(move |host: Arc<dyn Host>| host.edit_note(iid, &thread, note, &body)),
            ),
            Change::Delete { thread, note } => (
                vec![Op::Delete { note }],
                Box::new(move |host: Arc<dyn Host>| host.delete_note(iid, &thread, note)),
            ),
            Change::Resolve { thread, resolved } => (
                vec![Op::Resolve {
                    thread: thread.clone(),
                    resolved,
                }],
                Box::new(move |host: Arc<dyn Host>| host.resolve(iid, &thread, resolved)),
            ),
            Change::Approve { head } => (
                vec![Op::Approve { mine: true }],
                Box::new(move |host: Arc<dyn Host>| host.approve(iid, &head)),
            ),
            Change::Unapprove => (
                vec![Op::Approve { mine: false }],
                Box::new(move |host: Arc<dyn Host>| host.unapprove(iid)),
            ),
            Change::DropDraft(id) => (
                vec![Op::DropDraft(id)],
                Box::new(move |host: Arc<dyn Host>| host.delete_draft(iid, id)),
            ),
            Change::PublishDraft(id) => (
                vec![Op::Publish(vec![(id, w.temp_thread(), w.temp())])],
                Box::new(move |host: Arc<dyn Host>| host.publish_draft(iid, id)),
            ),
        }
    }

    /// Sends `ops` on request `iid` with `work` on `host` (`sent`, as `ops_of` makes them): they show at once, faded;
    /// taken, they apply until a read holds them; refused, they are taken back, but a comment (`words`) stays, marked,
    /// and says why itself. The Inbox reads the request again on
    /// its next look; `answered` follows.
    pub(crate) fn send_ops(
        &mut self,
        iid: u64,
        (ops, work, words): (Vec<Op>, Work, Option<Words>),
        host: Arc<dyn Host>,
        notices: Option<Entity<Notices>>,
        answered: Answered,
        cx: &mut Context<Self>,
    ) {
        let key = self
            .waiting
            .say(iid, ops, words, artoo_ui_kit::format::now());
        cx.spawn(async move |this, cx| {
            let mut result = cx
                .background_executor()
                .spawn(async move { work(host) })
                .await
                .map_err(|e| Some(format!("{e:#}")));
            this.update(cx, |rq, _| match &mut result {
                Ok(()) => rq.waiting.took(key),
                Err(why) => {
                    if rq.not_sent(key, why.as_deref().unwrap_or_default()) {
                        *why = None;
                    }
                }
            })
            .ok();
            cx.update(|cx| {
                if let Some(notices) = notices {
                    notices.update(cx, |n, _| n.stale(iid));
                }
                answered(result, cx);
            });
        })
        .detach();
    }

    /// What shows of the open request `iid` made again: the host's last answer with the changes still waiting on
    /// it; where its discussions and pending comments went.
    pub(crate) fn show_waiting(&mut self, iid: u64, me: Me) -> Option<Moved> {
        self.read_unsent();
        if self.current != Some(iid) {
            return None;
        }
        let (mut threads, mut drafts, mut approvals) = (
            self.base.threads.clone(),
            self.base.drafts.clone(),
            self.base.approvals.clone(),
        );
        self.waiting.apply(
            iid,
            self.from,
            me,
            &mut threads,
            &mut drafts,
            &mut approvals,
        );
        let moved = Moved {
            threads: (self.threads.iter())
                .map(|t| threads.iter().position(|n| n.id == t.id))
                .collect(),
            drafts: (self.drafts.iter())
                .map(|d| drafts.iter().position(|n| n.id == d.id))
                .collect(),
        };
        (self.threads, self.drafts, self.approvals) = (threads, drafts, approvals);
        Some(moved)
    }
}

/// A change's call to the host.
pub type Work = Box<dyn FnOnce(Arc<dyn Host>) -> anyhow::Result<()> + Send>;

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, notes: &[u64]) -> Thread {
        Thread {
            id: id.into(),
            notes: notes
                .iter()
                .map(|&id| Note {
                    id,
                    author: "Ann".into(),
                    login: "ann".into(),
                    body: format!("note {id}"),
                    created: 1,
                    edited: false,
                })
                .collect(),
            path: Some("a.rs".into()),
            new_line: Some(3),
            old_line: None,
            resolved: false,
            resolvable: true,
            resolved_by: None,
            resolved_at: 0,
            commit: None,
            outdated: false,
        }
    }

    fn draft(id: u64) -> Draft {
        Draft {
            id,
            body: format!("draft {id}"),
            path: Some("a.rs".into()),
            new_line: Some(7),
            old_line: None,
            reply_to: None,
        }
    }

    const ME: Me = ("Me", "me");

    #[test]
    fn a_change_shows_until_a_read_begun_after_its_answer_holds_it() {
        let mut w = Waiting::default();
        let note = w.temp();
        assert!(is_temp(note) && !is_temp(9_999_999));
        let reply = w.send(
            1,
            vec![Op::Reply {
                thread: "t".into(),
                note,
                body: "thanks".into(),
            }],
            5,
        );
        let base = vec![thread("t", &[10])];
        let shown = |w: &Waiting, from: u64| {
            let (mut t, mut d, mut a) = (base.clone(), Vec::new(), None);
            w.apply(1, from, ME, &mut t, &mut d, &mut a);
            t
        };
        // Waiting: on top of any read, faded; and not on another request.
        let t = shown(&w, 0);
        assert_eq!(t[0].notes.len(), 2);
        assert_eq!(t[0].notes[1].login, "me");
        assert_eq!(t[0].notes[1].created, 5);
        assert_eq!(w.note(1, 0, note), Some("Sending…"));
        assert_eq!(w.note(2, 0, note), None);
        // Taken at tick 0: a read begun before still lacks it, one begun after holds it.
        let from_before = w.tick();
        w.took(reply);
        let from_after = w.tick();
        assert_eq!(shown(&w, from_before)[0].notes.len(), 2);
        assert_eq!(shown(&w, from_after)[0].notes.len(), 1);
        assert_eq!(w.note(1, from_after, note), None);
        // Let go once every reader holds it.
        w.settle(|_, done| from_before > done);
        assert!(w.any(1, from_before));
        w.settle(|_, done| from_after > done);
        assert!(!w.any(1, 0));
    }

    #[test]
    fn a_refusal_takes_back_only_its_own_change() {
        let mut w = Waiting::default();
        let (thread_id, note) = (w.temp_thread(), w.temp());
        assert!(is_temp_thread(&thread_id));
        let on_line = w.send(
            1,
            vec![Op::Discussion {
                thread: thread_id.clone(),
                note,
                body: "why?".into(),
                at: Some(At {
                    path: "b.rs".into(),
                    new_line: None,
                    old_line: Some(4),
                }),
            }],
            0,
        );
        w.send(
            1,
            vec![Op::Resolve {
                thread: "t".into(),
                resolved: true,
            }],
            0,
        );
        let (mut t, mut d, mut a) = (vec![thread("t", &[10])], Vec::new(), None);
        w.apply(1, 0, ME, &mut t, &mut d, &mut a);
        assert_eq!(t.len(), 2);
        assert!(t[0].resolved);
        assert_eq!(t[0].resolved_by, Some(("Me".into(), "me".into())));
        assert_eq!(w.thread(1, 0, "t"), Some("Resolving…"));
        assert_eq!(t[1].id, thread_id);
        assert_eq!((t[1].old_line, t[1].new_line), (Some(4), None));
        assert!(t[1].resolvable);
        w.refused(on_line);
        let (mut t, mut d, mut a) = (vec![thread("t", &[10])], Vec::new(), None);
        w.apply(1, 0, ME, &mut t, &mut d, &mut a);
        assert_eq!(t.len(), 1);
        assert!(t[0].resolved);
    }

    #[test]
    fn pending_comments_and_approvals_change_in_place() {
        let mut w = Waiting::default();
        let (new, thread_id, note) = (w.temp(), w.temp_thread(), w.temp());
        w.send(
            1,
            vec![Op::Draft(Draft {
                id: new,
                ..draft(0)
            })],
            0,
        );
        w.send(1, vec![Op::DropDraft(20)], 0);
        w.send(1, vec![Op::Publish(vec![(21, thread_id.clone(), note)])], 0);
        w.send(1, vec![Op::Approve { mine: true }], 0);
        let (mut t, mut d) = (Vec::new(), vec![draft(20), draft(21)]);
        let mut a = Some(Approvals {
            by: vec!["Ann".into()],
            at: Vec::new(),
            required: 2,
            left: 1,
            mine: false,
            mine_at: None,
            can: true,
        });
        w.apply(1, 0, ME, &mut t, &mut d, &mut a);
        // Deleted stays faded; sent became a discussion on its line; new is last.
        assert_eq!(d.iter().map(|d| d.id).collect::<Vec<_>>(), [20, new]);
        assert_eq!(w.draft(1, 0, 20), Some("Deleting…"));
        assert_eq!(w.draft(1, 0, new), Some("Saving…"));
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].id.as_str(), t[0].new_line),
            (thread_id.as_str(), Some(7))
        );
        assert_eq!(t[0].notes[0].body, "draft 21");
        assert_eq!(w.note(1, 0, note), Some("Sending…"));
        let a = a.unwrap();
        assert!(a.mine && a.left == 0 && a.by == ["Ann", "Me"]);
        assert!(w.approving(1, 0));
    }

    #[test]
    fn a_pending_comment_is_written_again_in_place() {
        let mut w = Waiting::default();
        w.send(
            1,
            vec![Op::EditDraft {
                id: 20,
                body: "again".into(),
            }],
            0,
        );
        let (mut t, mut d, mut a) = (Vec::new(), vec![draft(20), draft(21)], None);
        w.apply(1, 0, ME, &mut t, &mut d, &mut a);
        assert_eq!(
            d.iter().map(|d| d.body.as_str()).collect::<Vec<_>>(),
            ["again", "draft 21"]
        );
        assert_eq!(w.draft(1, 0, 20), Some("Saving…"));
        assert_eq!(w.draft(1, 0, 21), None);
    }
}
