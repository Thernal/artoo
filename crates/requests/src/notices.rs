//! Notifications for the open repository's project (#72): the user's to-dos (mentions, review requests, being
//! addressed), new comments where they take part — in discussions they wrote in, on any open merge request, and on
//! their own merge requests — and their discussions resolved by someone else. The tab's Inbox lists them and reads
//! them again (`read`, in the background); the menu counts the unread.
//!
//! A request seen for the first time sets its comments so far as read, and its resolved discussions as known: only
//! what comes after is news. Kept per project in `seen-notes.txt` and `seen-resolved.txt`; what was opened or marked
//! read in `seen-read.txt`. A request's discussions are read again only when it changed (`updated_at`), or when the
//! list is opened.

use crate::requests::{Event, Requests};
use crate::seen;
use crate::waiting::{Me, Waiting};
use artoo_core::links::{self, Target};
use artoo_hosts_api::{Host, Mr, Thread, Todo};
use artoo_requests_api::{Dismissed, News};
use artoo_ui_kit::words;
use futures::channel::oneshot;
use gpui::{App, Context, Entity, Task};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How often the list is read again while the app runs.
pub const EVERY: Duration = Duration::from_secs(180);
/// Open requests whose discussions are read, at most.
const MOST_REQUESTS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Mention,
    Review,
    /// Assigned to you (GitLab's `assigned`, GitHub's `assign`).
    Assigned,
    /// Your approval asked (GitLab's `approval_required`).
    Approval,
    /// Another to-do.
    Todo,
    /// A comment in a discussion the user wrote in.
    Reply,
    /// A comment on the user's own merge request.
    OnYours,
    /// A discussion the user took part in, resolved by someone else.
    Resolved,
    /// A to-do for a pipeline that failed (GitLab's `build_failed`).
    Failed,
    /// A to-do for a request that can't merge (GitLab's `unmergeable`).
    Unmergeable,
}

impl Kind {
    pub(crate) fn verb(self) -> &'static str {
        match self {
            Kind::Mention => "mentioned you",
            Kind::Review => "asked for your review",
            Kind::Assigned => "assigned you",
            Kind::Approval => "asked for your approval",
            Kind::Todo => "has a to-do for you",
            Kind::Reply => "replied",
            Kind::OnYours => "commented on your request",
            Kind::Resolved => "resolved your discussion",
            Kind::Failed => "has a failed pipeline",
            Kind::Unmergeable => "has a request that can't merge",
        }
    }

    /// Its kind among the notices Settings switches (#196): a reply and a comment on yours are both Comments, a
    /// failed pipeline and a request that can't merge one kind.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Review => REVIEW,
            Kind::Mention => MENTION,
            Kind::Reply | Kind::OnYours => COMMENT,
            Kind::Resolved => RESOLVED,
            Kind::Failed | Kind::Unmergeable => FAILED,
            Kind::Assigned | Kind::Approval | Kind::Todo => TODO,
        }
    }

    /// What happened, with nobody named (a host that names no one, GitHub's notifications).
    pub(crate) fn alone(self) -> &'static str {
        match self {
            Kind::Mention => "Mentioned you",
            Kind::Review => "You were asked to review",
            Kind::Assigned => "Assigned to you",
            Kind::Approval => "Your approval is asked",
            Kind::Todo => "A to-do for you",
            Kind::Reply => "A reply",
            Kind::OnYours => "A comment on your request",
            Kind::Resolved => "Your discussion was resolved",
            Kind::Failed => "Pipeline failed",
            Kind::Unmergeable => "It can't merge",
        }
    }

    /// Whether it is answered from the Inbox: a comment is, a request to look at or a to-do is only opened.
    pub fn answerable(self) -> bool {
        !matches!(
            self,
            Kind::Review
                | Kind::Assigned
                | Kind::Approval
                | Kind::Todo
                | Kind::Failed
                | Kind::Unmergeable
        )
    }
}

const REVIEW: &str = "requests.review";
const MENTION: &str = "requests.mention";
const COMMENT: &str = "requests.comment";
const RESOLVED: &str = "requests.resolved";
const FAILED: &str = "requests.failed";
const TODO: &str = "requests.todo";

/// The requests' kinds of notice, as Settings → Notifications lists them (#196, Design round 6, M4).
pub fn source() -> artoo_shell_api::notices::Source {
    use artoo_shell_api::notices::{Kind as K, Source, Why};
    Source::new(
        artoo_requests_api::NOTICES,
        "Merge requests",
        vec![
            K::listed(REVIEW, "Review requests")
                .system()
                .why(Why::Reviews),
            // Someone naming you sounds by default (Design round 90, A2).
            K::listed(MENTION, "Mentions")
                .system()
                .sound()
                .why(Why::Mentions),
            K::listed(COMMENT, "Comments").system(),
            K::listed(RESOLVED, "Discussions resolved"),
            K::listed(FAILED, "Pipeline failed, can't merge")
                .system()
                .why(Why::Failures),
            K::listed(TODO, "Other to-dos"),
        ],
    )
    .order(10)
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Notice {
    /// `todo:<id>` or `note:<id>`.
    pub key: String,
    pub kind: Kind,
    pub iid: u64,
    pub title: String,
    pub who: String,
    pub text: String,
    pub created: i64,
    pub note: Option<u64>,
    pub todo: Option<u64>,
    /// `base|iid|discussion` of a resolved discussion.
    pub resolved: Option<String>,
}

mod current;

#[derive(Default)]
pub struct Notices {
    pub list: Vec<Notice>,
    pub at: usize,
    /// Opened or looked at: no longer bold, not counted. Kept for the project `read_base`.
    read: HashSet<String>,
    read_base: Option<String>,
    /// `base|iid` → the newest comment id already known.
    seen: HashMap<String, u64>,
    /// `base|iid|discussion` of resolved discussions already known.
    known_resolved: HashSet<String>,
    seen_loaded: bool,
    /// The read and told notices of `read_base` came in from disk (with a read's result). Until then a write of them
    /// waits (`unsaved`), so a partial set never replaces the file's.
    base_loaded: bool,
    unsaved: bool,
    seen_unsaved: bool,
    /// A request's discussions as last read, with its `updated_at` then.
    cache: HashMap<u64, (i64, Vec<Thread>)>,
    /// The tick the read of each began at, and what shows of those with changes waiting on them
    /// (#139).
    from: HashMap<u64, u64>,
    shown: HashMap<u64, Vec<Thread>>,
    /// The read under way, and the one every `EVERY`.
    pub task: Option<Task<()>>,
    pub poll: Option<Task<()>>,
    /// A first read finished, whatever it found: before it the Inbox shows rows loading (#72).
    pub loaded: bool,
    /// The last read failed: an Inbox with nothing listed says so rather than "nothing" (#185).
    pub failed: bool,
    /// Notices already there or already said to the system's notifications: each is said once,
    /// and none of those listed at the first read (#26).
    told: HashSet<String>,
    /// The keys of notices done here and not yet done at their source (its toast can still undo it, or the host has
    /// not answered): a read still lists them, and none of those show again. Cleared when the source takes it, or
    /// when the notice is put back.
    pending_done: HashSet<String>,
    /// How current the list is, and what waits to be shown (round 41).
    pub current: current::Current,
    /// The notices done in project `.0`, oldest first: the Inbox's Done lists them (the owner, 2026-12-03). Read from
    /// disk the first time they are asked for.
    archive: Option<(String, Vec<Notice>)>,
}

/// The most notices done kept per project.
const ARCHIVED: usize = 300;

/// Notice `n` done at its source: no read lists it again, and it is kept among the done ones of project `base`, written
/// in the background.
fn done_kept(ns: &mut Notices, n: &Notice, base: Option<&str>, cx: &mut gpui::Context<Notices>) {
    ns.confirm_done(n, base);
    if let Some(base) = base {
        let (rows, base) = (ns.archive(n, base), base.to_owned());
        let at = now_secs();
        cx.background_executor()
            .spawn(async move { crate::disk::write(crate::disk::DONE_FILE, &base, at, &rows) })
            .detach();
    }
}

/// Now, in seconds.
fn now_secs() -> i64 {
    artoo_core::clock::now()
}

impl Notice {
    /// "mentioned you", "asked for your review", …
    /// Whether the Inbox lists it: its kind's Inbox is on (#196).
    pub fn listed(&self, cx: &App) -> bool {
        artoo_shell_api::notices::is_on(
            cx,
            self.kind.id(),
            artoo_shell_api::notices::Channel::Inbox,
        ) && !crate::snoozed::is_snoozed(&self.key, cx)
    }

    /// What happened, whole (#197): `Ember Lind mentioned you`; a pipeline's and a request that can't merge with no
    /// one in it; `Mentioned you` when the host names nobody.
    pub fn says(&self) -> String {
        match self.kind {
            Kind::Failed | Kind::Unmergeable => self.kind.alone().to_owned(),
            _ if self.who.trim().is_empty() => self.kind.alone().to_owned(),
            _ => format!("{} {}", self.who, self.kind.verb()),
        }
    }
}

impl Notices {
    /// The notices done in project `base`, oldest first.
    pub fn archived(&mut self, base: &str) -> &[Notice] {
        if self.archive.as_ref().is_none_or(|(of, _)| of != base) {
            let kept = crate::disk::read::<Notice>(crate::disk::DONE_FILE, base)
                .map(|(_, list)| list)
                .unwrap_or_default();
            self.archive = Some((base.to_owned(), kept));
        }
        self.archive
            .as_ref()
            .map_or(&[], |(_, list)| list.as_slice())
    }

    /// Notice `n` done in project `base`: kept among the done ones, the newest last. What is to be written.
    pub fn archive(&mut self, n: &Notice, base: &str) -> Vec<Notice> {
        self.archived(base);
        let Some((_, list)) = self.archive.as_mut() else {
            return Vec::new();
        };
        list.retain(|m| m.key != n.key);
        list.push(n.clone());
        let over = list.len().saturating_sub(ARCHIVED);
        list.drain(..over);
        list.clone()
    }

    /// Request `iid`'s discussions as last read, with the changes waiting on them, when it is one
    /// of those read.
    pub fn threads_of(&self, iid: u64) -> Option<&[Thread]> {
        match self.shown.get(&iid) {
            Some(threads) => Some(threads),
            None => self.cache.get(&iid).map(|(_, threads)| threads.as_slice()),
        }
    }

    /// The discussion of request `iid` holding note `note`, as it shows.
    pub fn thread_of(&self, iid: u64, note: u64) -> Option<&Thread> {
        self.threads_of(iid)?
            .iter()
            .find(|t| t.notes.iter().any(|n| n.id == note))
    }

    /// Request `iid`'s discussions are read again on the next load (after a change to it); until
    /// then they show as they are.
    pub fn stale(&mut self, iid: u64) {
        if let Some((updated, _)) = self.cache.get_mut(&iid) {
            *updated = i64::MIN;
        }
    }

    /// What shows of request `iid`'s discussions made again with the changes waiting on them.
    pub fn show(&mut self, iid: u64, waiting: &Waiting, me: Me) {
        let from = self.from.get(&iid).copied().unwrap_or(0);
        match self.cache.get(&iid) {
            Some((_, threads)) if waiting.any(iid, from) => {
                let mut threads = threads.clone();
                waiting.apply(iid, from, me, &mut threads, &mut Vec::new(), &mut None);
                self.shown.insert(iid, threads);
            }
            _ => {
                self.shown.remove(&iid);
            }
        }
    }

    /// Whether what shows of request `iid` was read after the answer at tick `done`, or is not
    /// read at all.
    pub fn holds(&self, iid: u64, done: u64) -> bool {
        !self.cache.contains_key(&iid) || self.from.get(&iid).is_some_and(|&from| from > done)
    }

    /// Whether `key` (a notice's, or an agent's answer's in the Inbox) was looked at.
    /// The notices of `list` not listed before, and not read: each once, none at the `first`
    /// read (#26).
    fn news(&mut self, list: &[Notice], first: bool) -> Vec<Notice> {
        let before = self.told.len();
        let news = list
            .iter()
            .filter(|n| self.told.insert(n.key.clone()))
            .filter(|n| !first && !self.read.contains(&n.key))
            .cloned()
            .collect();
        if self.told.len() != before {
            self.save_told();
        }
        news
    }

    pub fn is_read(&self, key: &str) -> bool {
        self.read.contains(key)
    }

    /// A part's row is not read yet: here, or in its own tab when it is another project's.
    pub fn part_fresh(&self, r: &artoo_shell_api::notices::Listed) -> bool {
        !r.seen && !self.is_read(&r.key)
    }

    /// `key` not read again: a row snoozed comes back so (Design round 73 B1).
    pub fn mark_unread(&mut self, key: &str) {
        self.current.read_here.remove(key);
        if self.read.remove(key) {
            self.save_read();
        }
    }

    /// `key` looked at: no longer bold, not counted.
    pub fn mark_read(&mut self, key: String) {
        if self.read_one(key) {
            self.save_read();
        }
    }

    /// `key` is read; while the Inbox is on screen its row stays under New. Whether it was not before.
    fn read_one(&mut self, key: String) -> bool {
        if self.read.contains(&key) {
            return false;
        }
        if self.current.watched {
            self.current.read_here.insert(key.clone());
        }
        self.read.insert(key)
    }

    /// Whether `key`'s row is listed under New: not read, or read since the Inbox came on screen.
    pub fn under_new(&self, key: &str) -> bool {
        !self.is_read(key) || self.current.read_here.contains(key)
    }

    /// The notices listed: those of a kind whose Inbox is on (#196).
    pub fn listed<'a>(&'a self, cx: &'a App) -> impl Iterator<Item = &'a Notice> + 'a {
        self.list.iter().filter(|n| n.listed(cx))
    }

    pub fn unread(&self, cx: &App) -> usize {
        self.listed(cx)
            .filter(|n| !self.read.contains(&n.key))
            .count()
    }

    /// The Inbox's count: notices listed and not read, the agents' `answers` not looked at (keys last) and the parts'
    /// rows not looked at (#196).
    pub fn unread_with(
        &self,
        answers: &[artoo_core::notice::Answer],
        parts: &[artoo_shell_api::notices::Listed],
        cx: &App,
    ) -> usize {
        let awake = |key: &str| !crate::snoozed::is_snoozed(key, cx);
        self.unread(cx)
            + (answers.iter())
                .filter(|a| !self.is_read(&a.key) && awake(&a.key))
                .count()
            + (parts.iter())
                .filter(|r| self.part_fresh(r) && awake(&r.key))
                .count()
    }

    /// Something listed about request `iid` is not read yet: the menu's blue dot on it (#71).
    pub fn unread_of(&self, iid: u64, cx: &App) -> bool {
        self.listed(cx)
            .any(|n| n.iid == iid && !self.read.contains(&n.key))
    }

    /// Notice `ix` is not read yet.
    pub fn unread_at(&self, ix: usize) -> bool {
        self.list
            .get(ix)
            .is_some_and(|n| !self.read.contains(&n.key))
    }

    /// The requests whose discussions were read.
    pub fn iids(&self) -> Vec<u64> {
        self.cache.keys().copied().collect()
    }

    /// Lists project `base`'s notices as the last run kept them, when nothing is listed and no read came in yet. They
    /// are not news (the first read tells nothing old) and a read replaces them.
    fn load_kept(&mut self, base: &str) {
        if self.loaded || !self.list.is_empty() {
            return;
        }
        if let Some((at, list)) = crate::disk::read::<Notice>(crate::disk::NOTICES_FILE, base) {
            self.list = list;
            self.date_kept(at);
        }
    }

    /// What a read of project `base`'s notices starts from. What is kept on disk is not read here: the read job takes
    /// it in (`Reading::wants`) and `arrive` takes it from there.
    pub fn begin(&mut self, base: &str, login: Option<String>) -> Reading {
        if self.read_base.as_deref() != Some(base) {
            // Another project's list is not this one's: nothing of it waits or dates what comes.
            if self.read_base.is_some() {
                self.forget_reads();
            }
            self.read.clear();
            self.read_base = Some(base.to_owned());
            self.base_loaded = false;
        }
        self.reading_begins(true);
        Reading {
            base: base.to_owned(),
            login: login.filter(|l| !l.is_empty()),
            wants: seen::Wants {
                seen: !self.seen_loaded,
                base: !self.base_loaded,
            },
            seen: self.seen.clone(),
            known: self.known_resolved.clone(),
            cache: self.cache.clone(),
        }
    }

    /// A read arrived, begun at tick `tick`: what it learned is kept and its discussions show as read (the changes
    /// waiting go on them after, `show`). None when it failed. Its notices go in with `put`.
    pub fn arrive(&mut self, found: anyhow::Result<Found>, tick: u64) -> Option<Arrived> {
        // Only a read that came in makes the next ones news: after a failed first read nothing old is told.
        let mut found = match found {
            Ok(found) => found,
            Err(e) => {
                self.reading_ends(true, Some(format!("{e:#}")));
                return None;
            }
        };
        self.take_loaded(std::mem::take(&mut found.loaded));
        let first = !self.loaded;
        self.loaded = true;
        self.reading_ends(true, None);
        found.list.retain(|n| !self.is_pending(n));
        // What came since the last read, not read yet: to the system too (#26).
        let news = self.news(&found.list, first);
        let changed = !found.floors.is_empty()
            || !found.first_resolved.is_empty()
            || !found.reopened.is_empty();
        self.seen.extend(found.floors);
        self.known_resolved.extend(found.first_resolved);
        for key in found.reopened {
            self.known_resolved.remove(&key);
        }
        if changed {
            self.save_seen();
        }
        self.cache = found.fresh;
        // What was read again holds the changes answered before it began (#139).
        for iid in found.read_again {
            self.from.insert(iid, tick);
        }
        let cache = &self.cache;
        self.from.retain(|iid, _| cache.contains_key(iid));
        self.shown.clear();
        Some(Arrived {
            news,
            list: found.list,
            complete: found.complete,
        })
    }

    /// A read's notices listed, or held while the Inbox shows the ones before (`take`).
    pub fn put(&mut self, arrived: Arrived) {
        let mut list = arrived.list;
        list.retain(|n| !self.is_pending(n));
        let read = list.clone();
        self.take(list);
        // Everything read: only then may read keys no longer listed be forgotten — the notices' own. An agent's answer
        // or a plugin's row (a tracker's news) is read by a key of its own, listed elsewhere: it stays read while it is
        // listed there, not unread again after this read.
        if arrived.complete {
            let before = self.read.len();
            let (shown, pending) = (&self.list, &self.pending_done);
            self.read.retain(|k| {
                !own_key(k) || pending.contains(k) || read.iter().chain(shown).any(|n| &n.key == k)
            });
            if self.read.len() != before {
                self.save_read();
            }
        }
        // What was told is kept on disk, so it is bounded: past the bound only what is still listed stays.
        if self.told.len() > TOLD_MOST {
            let listed: HashSet<&String> = self.list.iter().chain(&read).map(|n| &n.key).collect();
            self.told.retain(|k| listed.contains(k));
            self.save_told();
        }
    }

    /// The list as the host last gave it: what waits included.
    pub(crate) fn latest(&self) -> &[Notice] {
        self.current.held.as_deref().unwrap_or(&self.list)
    }

    /// Whether `n` was done here and its source has not taken it yet.
    fn is_pending(&self, n: &Notice) -> bool {
        self.pending_done.contains(&n.key)
    }

    /// The to-dos alone were read (opening the Inbox): they replace the listed to-dos, the notices from discussions
    /// stay. The notices new among them. A failed read changes nothing.
    pub fn arrive_todos(&mut self, found: anyhow::Result<Vec<Todo>>) -> Vec<Notice> {
        let todos = match found {
            Ok(todos) => todos,
            Err(e) => {
                self.reading_ends(false, Some(format!("{e:#}")));
                return Vec::new();
            }
        };
        self.reading_ends(false, None);
        let mut fresh: Vec<Notice> = todos.iter().map(from_todo).collect();
        fresh.retain(|n| !self.is_pending(n));
        // Before the first full read has come in nothing is known as read or told: it tells nothing.
        let news = if self.loaded {
            self.news(&fresh, false)
        } else {
            Vec::new()
        };
        let mut list: Vec<Notice> = self
            .latest()
            .iter()
            .filter(|n| n.todo.is_none())
            .cloned()
            .collect();
        list.extend(fresh);
        list.sort_by_key(|n| std::cmp::Reverse(n.created));
        self.put(Arrived {
            news: Vec::new(),
            list,
            complete: false,
        });
        news
    }

    /// Notice `ix` opened: read from now on. Whether it was unread until now comes with it.
    pub fn open(&mut self, ix: usize) -> Option<(Notice, bool)> {
        let n = self.list.get(ix).cloned()?;
        let was_unread = !self.is_read(&n.key);
        self.mark_read(n.key.clone());
        Some((n, was_unread))
    }

    /// The host did not take notice `key` as read: it is unread again.
    pub fn put_unread(&mut self, key: &str) {
        if self.read.remove(key) {
            self.save_read();
        }
    }

    /// Done with notice `ix`: gone from the list at once, its row drawn on its way out; nothing is written or sent
    /// until `confirm_done`. The notice, to put back on Undo or a refusal.
    pub fn dismiss(&mut self, ix: usize) -> Option<Notice> {
        if ix >= self.list.len() {
            return None;
        }
        let n = self.list.remove(ix);
        let new = self.under_new(&n.key);
        if let Some(held) = self.current.held.as_mut() {
            held.retain(|m| m.key != n.key);
        }
        self.pending_done.insert(n.key.clone());
        if self.at == ix {
            self.at = self.shown_after(ix, new);
        } else if self.at > ix {
            self.at -= 1;
        }
        self.at = self.at.min(self.list.len().saturating_sub(1));
        self.current.leave(n.clone(), Instant::now());
        Some(n)
    }

    /// The row shown after the one just taken from `ix` of group `new`: the next of its group; after New's last, the
    /// first read one; else the one before it.
    fn shown_after(&self, ix: usize, new: bool) -> usize {
        let len = self.list.len();
        let same = |i: &usize| self.under_new(&self.list[*i].key) == new;
        (ix..len)
            .find(same)
            .or_else(|| new.then(|| (0..len).find(|i| !same(i))).flatten())
            .or_else(|| (0..ix.min(len)).rev().find(same))
            .unwrap_or(ix)
    }

    /// Notice `n` of project `base` is done at its source: a discussion resolved is known, a comment counts as read
    /// from now on; it is no longer held back.
    pub fn confirm_done(&mut self, n: &Notice, base: Option<&str>) {
        self.pending_done.remove(&n.key);
        if let Some(key) = n.resolved.clone() {
            self.known_resolved.insert(key);
            self.save_seen();
        } else if let (Some(id), Some(base)) = (n.note.filter(|_| n.todo.is_none()), base) {
            let key = format!("{base}|{}", n.iid);
            let floor = self.seen.entry(key).or_default();
            *floor = (*floor).max(id);
            self.save_seen();
        }
    }

    /// Notice `n`, dismissed at `ix`, back where it was and selected: undone, or not marked done.
    pub fn put_back(&mut self, ix: usize, n: Notice) {
        self.pending_done.remove(&n.key);
        self.current.stay(&n.key);
        if let Some(held) = self.current.held.as_mut()
            && !held.iter().any(|m| m.key == n.key)
        {
            held.push(n.clone());
            held.sort_by_key(|n| std::cmp::Reverse(n.created));
        }
        if !self.list.iter().any(|m| m.key == n.key) {
            // By its time, newest first; `ix` among those of the same time. Two done undone in either order land
            // in their places.
            let from = self.list.partition_point(|m| m.created > n.created);
            let to = self.list.partition_point(|m| m.created >= n.created);
            let at = ix.clamp(from, to);
            self.list.insert(at, n);
            self.at = at;
        }
    }

    /// The rows done a moment before `at`, newest first: still drawn, fading and closing their gap.
    pub fn leaving(&self, at: Instant) -> Vec<&Notice> {
        self.current.leaving(at)
    }

    /// Everything listed, and the `others` (an agent's answers in the Inbox), counts as read.
    pub fn read_all(&mut self, others: impl IntoIterator<Item = String>) {
        let keys: Vec<String> = self.list.iter().map(|n| n.key.clone()).collect();
        for key in keys.into_iter().chain(others) {
            self.read_one(key);
        }
        self.save_read();
    }

    /// What a read took in from disk. What was marked read meanwhile stays.
    fn take_loaded(&mut self, loaded: seen::Loaded) {
        if let Some((seen, known)) = loaded.seen {
            self.seen_loaded = true;
            // What was dismissed before the disk came in stays over what it held.
            for (key, floor) in std::mem::replace(&mut self.seen, seen) {
                let at = self.seen.entry(key).or_default();
                *at = (*at).max(floor);
            }
            self.known_resolved.extend(known);
            if std::mem::take(&mut self.seen_unsaved) {
                self.save_seen();
            }
        }
        if let Some((read, told)) = loaded.base {
            self.base_loaded = true;
            self.read.extend(read);
            self.told.extend(told);
            if std::mem::take(&mut self.unsaved) {
                self.save_read();
                self.save_told();
            }
        }
    }

    /// Hands what was seen to the background writer.
    fn save_seen(&mut self) {
        if self.seen_loaded {
            seen::save_seen(&self.seen, &self.known_resolved);
        } else {
            self.seen_unsaved = true;
        }
    }

    /// Hands this project's read notices to the background writer.
    fn save_read(&mut self) {
        match &self.read_base {
            Some(base) if self.base_loaded => seen::save_read(base, &self.read),
            _ => self.unsaved = true,
        }
    }

    /// Hands this project's told notices to the background writer.
    fn save_told(&mut self) {
        match &self.read_base {
            Some(base) if self.base_loaded => seen::save_told(base, &self.told),
            _ => self.unsaved = true,
        }
    }
}

/// The most notices told that are kept on disk.
const TOLD_MOST: usize = 3000;

/// The read notice keys of project `base` in `text`: lines `base<TAB>key`.
/// A key of the notices' own (`todo:<id>`, `note:<id>`, `resolved:<…>`), not an agent's answer's or a plugin row's.
fn own_key(key: &str) -> bool {
    ["todo:", "note:", "resolved:"]
        .iter()
        .any(|p| key.starts_with(p))
}

pub(crate) fn read_of(text: &str, base: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(b, _)| *b == base)
        .map(|(_, key)| key.to_owned())
        .collect()
}

/// `text` with project `base`'s lines replaced by `read`.
pub(crate) fn with_read(text: &str, base: &str, read: &HashSet<String>) -> String {
    let mut keys: Vec<&String> = read.iter().collect();
    keys.sort_unstable();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| l.split_once('\t').is_some_and(|(b, _)| b != base))
        .map(str::to_owned)
        .chain(keys.into_iter().map(|k| format!("{base}\t{k}")))
        .collect();
    lines.sort_unstable();
    lines.join("\n") + "\n"
}

/// The new comments of request `mr` for user `me`: after `floor` (the newest already known), by
/// someone else — in a discussion `me` wrote in only those after `me`'s last note there (what came
/// before was answered), and in any discussion of `me`'s own request.
pub fn replies(me: &str, mr: &Mr, threads: &[Thread], floor: u64) -> Vec<Notice> {
    let mine = mr.author_login == me;
    let mut out = Vec::new();
    for t in threads {
        let last_mine = t.notes.iter().filter(|n| n.login == me).map(|n| n.id).max();
        let took_part = last_mine.is_some();
        if !(took_part || mine) {
            continue;
        }
        let after = floor.max(last_mine.unwrap_or(0));
        for n in t.notes.iter().filter(|n| n.id > after && n.login != me) {
            out.push(Notice {
                key: format!("note:{}", n.id),
                kind: if took_part {
                    Kind::Reply
                } else {
                    Kind::OnYours
                },
                iid: mr.iid,
                title: mr.title.clone(),
                who: n.author.clone(),
                text: n.body.clone(),
                created: n.created,
                note: Some(n.id),
                todo: None,
                resolved: None,
            });
        }
    }
    out
}

/// The discussions of request `mr` that `me` took part in and someone else resolved, not yet in
/// `known` (keys `base|iid|discussion`).
pub fn resolutions(
    me: &str,
    base: &str,
    mr: &Mr,
    threads: &[Thread],
    known: &HashSet<String>,
) -> Vec<Notice> {
    threads
        .iter()
        .filter(|t| t.resolved && t.notes.iter().any(|n| n.login == me))
        .filter_map(|t| {
            let (who, login) = t.resolved_by.clone()?;
            let key = format!("{base}|{}|{}", mr.iid, t.id);
            (login != me && !known.contains(&key)).then(|| Notice {
                key: format!("resolved:{key}"),
                kind: Kind::Resolved,
                iid: mr.iid,
                title: mr.title.clone(),
                who,
                text: t.notes.first().map(|n| n.body.clone()).unwrap_or_default(),
                created: t.resolved_at,
                note: t.notes.first().map(|n| n.id),
                todo: None,
                resolved: Some(key),
            })
        })
        .collect()
}

fn from_todo(t: &Todo) -> Notice {
    let note = match links::parse(&t.url).map(|l| l.target) {
        Some(Target::Request { note, .. }) => note,
        _ => None,
    };
    Notice {
        key: format!("todo:{}", t.id),
        kind: match t.action.as_str() {
            "mentioned" | "directly_addressed" => Kind::Mention,
            "review_requested" => Kind::Review,
            "assigned" => Kind::Assigned,
            "approval_required" => Kind::Approval,
            "build_failed" => Kind::Failed,
            "unmergeable" => Kind::Unmergeable,
            _ => Kind::Todo,
        },
        iid: t.iid,
        title: t.title.clone(),
        who: t.author.clone(),
        text: t.body.clone(),
        created: t.created,
        note,
        todo: Some(t.id),
        resolved: None,
    }
}

/// What a read of the notices takes from what is kept: the project, the newest comment known of each request, the
/// resolved discussions known, the discussions as last read.
pub struct Reading {
    base: String,
    /// The login the requests already hold; asked of the host only when there is none.
    login: Option<String>,
    /// What the read takes in from disk itself.
    wants: seen::Wants,
    seen: HashMap<String, u64>,
    known: HashSet<String>,
    cache: HashMap<u64, (i64, Vec<Thread>)>,
}

/// What a read found.
pub struct Found {
    list: Vec<Notice>,
    floors: HashMap<String, u64>,
    first_resolved: Vec<String>,
    reopened: Vec<String>,
    fresh: HashMap<u64, (i64, Vec<Thread>)>,
    read_again: Vec<u64>,
    complete: bool,
    /// What the read took in from disk (`Reading::wants`).
    loaded: seen::Loaded,
}

/// A read taken in (`Notices::arrive`): the notices news to the user, and the list for `Notices::put`.
pub struct Arrived {
    pub news: Vec<Notice>,
    list: Vec<Notice>,
    complete: bool,
}

/// Threads read at once, at most.
const LANES: usize = 3;

/// The discussions of requests `iids`, read in `LANES` lanes.
fn read_threads(host: &dyn Host, iids: &[u64]) -> HashMap<u64, anyhow::Result<Vec<Thread>>> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(HashMap::new());
    std::thread::scope(|s| {
        for _ in 0..LANES.min(iids.len()) {
            s.spawn(|| {
                while let Some(&iid) = iids.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let read = host.threads(iid);
                    out.lock().unwrap().insert(iid, read);
                }
            });
        }
    });
    out.into_inner().unwrap()
}

/// Reads the to-dos and the discussions of `requests` from `host`: what changed since `reading`, in the
/// background.
pub fn read(host: &dyn Host, requests: &[Mr], reading: Reading) -> anyhow::Result<Found> {
    let Reading {
        base,
        login,
        wants,
        seen,
        known,
        cache,
    } = reading;
    // The disk is read here, in the background: what was seen is the base the discussions are measured against.
    let mut loaded = seen::load(&base, wants);
    let (seen, known) = match loaded.seen.take() {
        Some((seen, known)) => {
            loaded.seen = Some((seen.clone(), known.clone()));
            (seen, known)
        }
        None => (seen, known),
    };
    let me = match login {
        Some(login) => login,
        None => host.username()?,
    };
    let todos = host.todos_all();
    // Everything read: only then may read keys no longer listed be forgotten. A full last page of to-dos may hide more.
    let mut complete = todos.as_ref().is_ok_and(|(_, all)| *all);
    let todos = todos.map(|(list, _)| list).unwrap_or_default();
    let mut notices: Vec<Notice> = todos.iter().map(from_todo).collect();
    let mut floors = HashMap::new();
    let mut first_resolved = Vec::new();
    let mut reopened = Vec::new();
    let mut fresh = HashMap::new();
    let mut read_again = Vec::new();
    let requests = &requests[..requests.len().min(MOST_REQUESTS)];
    // Read again only what changed since the last look, in a few lanes at once.
    let changed: Vec<u64> = requests
        .iter()
        .filter(|m| !matches!(cache.get(&m.iid), Some((updated, _)) if *updated == m.updated))
        .map(|m| m.iid)
        .collect();
    let mut read_now = read_threads(host, &changed);
    for m in requests {
        let threads = match read_now.remove(&m.iid) {
            None => match cache.get(&m.iid) {
                Some((_, threads)) => threads.clone(),
                None => continue,
            },
            Some(Ok(threads)) => {
                read_again.push(m.iid);
                threads
            }
            Some(Err(_)) => {
                complete = false;
                continue;
            }
        };
        let key = format!("{base}|{}", m.iid);
        let resolved_keys: Vec<String> = threads
            .iter()
            .filter(|t| t.resolved)
            .map(|t| format!("{key}|{}", t.id))
            .collect();
        match seen.get(&key) {
            Some(&floor) => {
                notices.extend(replies(&me, m, &threads, floor));
                notices.extend(resolutions(&me, &base, m, &threads, &known));
                // Opened again: a later resolve is news again.
                reopened.extend(
                    threads
                        .iter()
                        .filter(|t| !t.resolved)
                        .map(|t| format!("{key}|{}", t.id))
                        .filter(|k| known.contains(k)),
                );
            }
            // A request seen for the first time: what is there now is not news.
            None => {
                let top = threads
                    .iter()
                    .flat_map(|t| t.notes.iter().map(|n| n.id))
                    .max()
                    .unwrap_or(0);
                floors.insert(key, top);
                first_resolved.extend(resolved_keys);
            }
        }
        fresh.insert(m.iid, (m.updated, threads));
    }
    notices.sort_by_key(|n| std::cmp::Reverse(n.created));
    Ok(Found {
        list: notices,
        floors,
        first_resolved,
        reopened,
        fresh,
        read_again,
        complete,
        loaded,
    })
}

impl Requests {
    /// Reads the to-dos and the discussions of the user's requests again into `notices`, in the background, and every
    /// `EVERY` after; `me` the name the changes waiting show by. What is new is told (`Event::Noticed`).
    pub(crate) fn read_notices(
        &mut self,
        notices: Entity<Notices>,
        me: String,
        cx: &mut Context<Self>,
    ) {
        let (Some(host), Some(base)) = (self.host(cx), self.web.as_ref().map(|w| w.base.clone()))
        else {
            return;
        };
        if !self.available {
            notices.update(cx, |n, _| {
                n.list.clear();
                n.forget_reads();
            });
            return;
        }
        let login = self.login.clone();
        // Before anything came in, the Inbox lists the last run's notices, from disk.
        notices.update(cx, |n, _| n.load_kept(&base));
        let reading = notices.update(cx, |n, _| n.begin(&base, login));
        let (requests, tick) = (self.list.clone(), self.waiting.tick());
        let (into, again) = (notices.clone(), me.clone());
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { read(&*host, &requests, reading) })
                .await;
            this.update(cx, |rq, cx| {
                if let Some(mut arrived) = into.update(cx, |n, _| n.arrive(found, tick)) {
                    let news = std::mem::take(&mut arrived.news);
                    rq.settle_waiting(Some(&into), cx);
                    let login = rq.login.clone().unwrap_or_default();
                    let waiting = &rq.waiting;
                    into.update(cx, |n, _| {
                        for iid in n.iids() {
                            n.show(iid, waiting, (&me, &login));
                        }
                        n.put(arrived);
                    });
                    // Kept for the next start: the rows as they are now.
                    let rows = into.read(cx).latest().to_vec();
                    let key = base.clone();
                    cx.background_executor()
                        .spawn(async move {
                            let at = artoo_ui_kit::format::now();
                            crate::disk::write(crate::disk::NOTICES_FILE, &key, at, &rows)
                        })
                        .detach();
                    cx.emit(Event::Noticed(news.into_iter().map(told).collect()));
                }
                cx.notify();
            })
            .ok();
        });
        notices.update(cx, |n, _| n.task = Some(task));
        if notices.read(cx).poll.is_none() {
            let watched = notices.clone();
            let poll = cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(EVERY).await;
                    let (notices, me) = (watched.clone(), again.clone());
                    if this
                        .update(cx, |rq, cx| rq.read_notices(notices, me, cx))
                        .is_err()
                    {
                        return;
                    }
                }
            });
            notices.update(cx, |n, _| n.poll = Some(poll));
        }
    }

    /// Reads the to-dos alone again into `notices` (the Inbox opened), and tells the new ones. A read of everything
    /// goes on by its own poll.
    pub(crate) fn read_todos(&mut self, notices: Entity<Notices>, cx: &mut Context<Self>) {
        let Some(host) = self.host(cx) else {
            return;
        };
        if !self.available {
            return;
        }
        notices.update(cx, |n, cx| {
            n.reading_begins(false);
            cx.notify();
        });
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { host.todos() })
                .await;
            this.update(cx, |_, cx| {
                let news = notices.update(cx, |n, _| n.arrive_todos(found));
                if !news.is_empty() {
                    cx.emit(Event::Noticed(news.into_iter().map(told).collect()));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The changes the request open and the Inbox's `notices` both hold now are let go.
    pub(crate) fn settle_waiting(&mut self, notices: Option<&Entity<Notices>>, cx: &App) {
        let (current, from) = (self.current, self.from);
        let notices = notices.map(|n| n.read(cx));
        self.waiting.settle(|iid, done| {
            (current != Some(iid) || from > done) && notices.is_none_or(|n| n.holds(iid, done))
        });
    }

    /// Notice `n` was opened and is read here at once; a to-do is marked read on the host too (GitHub's PATCH). A
    /// refusal puts it back as unread and says why, as `dismiss_notice` does.
    pub(crate) fn mark_notice_read_on_host(
        &mut self,
        notices: Entity<Notices>,
        n: Notice,
        cx: &mut Context<Self>,
    ) {
        let (Some(id), Some(host)) = (n.todo, self.host(cx)) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { host.mark_todo_read(id) })
                .await;
            this.update(cx, |_, cx| {
                if let Err(e) = done {
                    notices.update(cx, |ns, _| ns.put_unread(&n.key));
                    cx.emit(Event::Failed(format!("Not marked read — {e:#}")));
                }
            })
            .ok();
        })
        .detach();
    }

    /// `e`: done with notice `ix` of `notices`: gone at once. It is done at its source only once nothing can undo
    /// it — the toast that holds `Dismissed::undo` has gone, or the app quits —, as a host takes no Done back; a
    /// refusal puts it back where it was and says why (#139).
    pub(crate) fn dismiss_notice(
        &mut self,
        notices: Entity<Notices>,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> Option<Dismissed> {
        let base = self.web.as_ref().map(|w| w.base.clone());
        let n = notices.update(cx, |ns, cx| {
            cx.notify();
            ns.dismiss(ix)
        })?;
        let about = format!(
            "{} {}",
            words::number(n.iid),
            artoo_core::emoji::shown(&n.title)
        );
        let host = n.todo.and_then(|id| Some((id, self.host(cx)?)));
        // Taken by whichever comes first: the toast gone, or the app quitting.
        let work = Rc::new(Cell::new(Some(host)));
        let (undo, undone) = oneshot::channel::<()>();
        let quit = {
            let (work, notices, n, base) = (work.clone(), notices.clone(), n.clone(), base.clone());
            cx.on_app_quit(move |_, cx| {
                let taken = work.take();
                if taken.is_some() {
                    notices.update(cx, |ns, cx| done_kept(ns, &n, base.as_deref(), cx));
                }
                cx.background_executor().spawn(async move {
                    if let Some(Some((id, host))) = taken {
                        // Quitting: nowhere left to say a refusal; the to-do is listed again next time.
                        let _ = host.mark_todo_done(id);
                    }
                })
            })
        };
        cx.spawn(async move |this, cx| {
            // An answer is Undo; the sender dropped, the toast has gone.
            let undone = undone.await.is_ok();
            drop(quit);
            let Some(host) = work.take() else {
                return;
            };
            // Another project opened in the tab since: its list takes no row of this one.
            let here = |this: &gpui::WeakEntity<Requests>, cx: &mut gpui::AsyncApp| {
                this.read_with(cx, |rq, _| {
                    rq.web.as_ref().map(|w| &w.base) == base.as_ref()
                })
                .unwrap_or(false)
            };
            if undone {
                if here(&this, cx) {
                    notices.update(cx, |ns, cx| {
                        ns.put_back(ix, n);
                        cx.notify();
                    });
                }
                return;
            }
            let done = match host {
                Some((id, host)) => {
                    cx.background_executor()
                        .spawn(async move { host.mark_todo_done(id) })
                        .await
                }
                None => Ok(()),
            };
            match done {
                Ok(()) => notices.update(cx, |ns, cx| done_kept(ns, &n, base.as_deref(), cx)),
                Err(e) => {
                    if here(&this, cx) {
                        notices.update(cx, |ns, cx| {
                            ns.put_back(ix, n);
                            cx.notify();
                        });
                    }
                    this.update(cx, |_, cx| {
                        cx.emit(Event::Failed(format!("Not marked done — {e:#}")));
                    })
                    .ok();
                }
            }
        })
        .detach();
        cx.notify();
        let undo = Cell::new(Some(undo));
        Some(Dismissed {
            about,
            undo: Rc::new(move |_| {
                if let Some(undo) = undo.take() {
                    let _ = undo.send(());
                }
            }),
        })
    }
}

/// A notice new since the last read, as the tab says it to the system.
fn told(n: Notice) -> News {
    News {
        says: n.says(),
        kind: n.kind.id(),
        key: n.key,
        iid: n.iid,
        title: n.title,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use artoo_hosts_api::Note;

    fn note(id: u64, login: &str) -> Note {
        Note {
            id,
            author: login.to_uppercase(),
            login: login.into(),
            body: format!("note {id}"),
            created: id as i64,
            edited: false,
        }
    }

    fn thread(notes: Vec<Note>) -> Thread {
        Thread {
            id: "t".into(),
            notes,
            path: Some("a.rs".into()),
            new_line: Some(1),
            old_line: None,
            resolved: false,
            resolvable: true,
            resolved_by: None,
            resolved_at: 0,
            commit: None,
            outdated: false,
        }
    }

    fn request(author: &str) -> Mr {
        Mr {
            iid: 7,
            title: "Clamp".into(),
            author: author.into(),
            source: "f".into(),
            target: "main".into(),
            url: String::new(),
            updated: 0,
            created: 0,
            head: String::new(),
            comments: 0,
            draft: false,
            author_login: author.into(),
            reviewers: vec!["you".into()],
            description: String::new(),
            ..Default::default()
        }
    }

    #[test]
    fn replies_come_from_discussions_one_wrote_in_after_the_floor() {
        let threads = [
            thread(vec![note(1, "you"), note(2, "anna"), note(5, "boris")]),
            thread(vec![note(3, "anna"), note(6, "boris")]),
        ];
        let got = replies("you", &request("anna"), &threads, 2);
        let ids: Vec<_> = got.iter().map(|n| n.note).collect();
        assert_eq!(ids, vec![Some(5)]);
        assert_eq!(got[0].kind, Kind::Reply);
    }

    #[test]
    fn a_discussion_one_wrote_in_resolved_by_someone_else_is_news_once() {
        let mut done = thread(vec![note(1, "you"), note(2, "anna")]);
        done.resolved = true;
        done.resolved_by = Some(("Anna".into(), "anna".into()));
        let mut mine = thread(vec![note(3, "you")]);
        mine.id = "u".into();
        mine.resolved = true;
        mine.resolved_by = Some(("You".into(), "you".into()));
        let threads = [done, mine];
        let got = resolutions("you", "b", &request("anna"), &threads, &HashSet::new());
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].kind, got[0].who.as_str()), (Kind::Resolved, "Anna"));
        let known: HashSet<String> = ["b|7|t".to_owned()].into();
        assert!(resolutions("you", "b", &request("anna"), &threads, &known).is_empty());
    }

    #[test]
    fn on_ones_own_request_every_new_comment_counts() {
        let threads = [thread(vec![
            note(3, "anna"),
            note(4, "you"),
            note(6, "boris"),
        ])];
        let got = replies("you", &request("you"), &threads, 3);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].note, Some(6));
    }

    #[test]
    fn a_comment_one_answered_is_not_a_reply() {
        // #2: boris comments on your line on anna's request; you answer. Boris did not reply to you.
        let answered = [thread(vec![note(5, "boris"), note(6, "you")])];
        assert!(replies("you", &request("anna"), &answered, 4).is_empty());
        // On your own request too: what you answered is not news.
        let own = [thread(vec![
            note(5, "boris"),
            note(6, "you"),
            note(8, "boris"),
        ])];
        let got = replies("you", &request("you"), &own, 4);
        assert_eq!(
            got.iter().map(|n| n.note).collect::<Vec<_>>(),
            vec![Some(8)]
        );
        assert_eq!(got[0].kind, Kind::Reply);
    }

    #[test]
    fn only_what_comes_after_the_first_read_is_news_and_once() {
        let notice = |key: &str| Notice {
            key: key.into(),
            kind: Kind::Review,
            iid: 1,
            title: String::new(),
            who: String::new(),
            text: String::new(),
            created: 0,
            note: None,
            todo: None,
            resolved: None,
        };
        let mut notices = Notices::default();
        let keys = |news: Vec<Notice>| news.into_iter().map(|n| n.key).collect::<Vec<_>>();
        assert!(notices.news(&[notice("todo:1")], true).is_empty());
        notices.read.insert("todo:3".into());
        let list = [notice("todo:1"), notice("todo:2"), notice("todo:3")];
        assert_eq!(keys(notices.news(&list, false)), ["todo:2"]);
        assert!(notices.news(&list, false).is_empty());
    }

    #[test]
    fn a_full_read_forgets_its_own_read_keys_alone() {
        let notice = |key: &str| Notice {
            key: key.into(),
            kind: Kind::Review,
            iid: 1,
            title: String::new(),
            who: String::new(),
            text: String::new(),
            created: 0,
            note: None,
            todo: None,
            resolved: None,
        };
        let mut notices = Notices::default();
        for key in [
            "todo:1",
            "todo:9",
            "agent:4:1",
            "acme.atlassian.net:PAY-412:Assigned:1",
        ] {
            notices.read.insert(key.into());
        }
        notices.put(Arrived {
            news: Vec::new(),
            list: vec![notice("todo:1")],
            complete: true,
        });
        // A to-do no longer listed is forgotten; an agent's answer and a tracker's news stay read.
        assert!(notices.is_read("todo:1") && !notices.is_read("todo:9"));
        assert!(notices.is_read("agent:4:1"));
        assert!(notices.is_read("acme.atlassian.net:PAY-412:Assigned:1"));
    }

    #[test]
    fn a_notice_says_what_happened_and_names_who_did_it() {
        let todo = |action: &str, author: &str| Todo {
            id: 1,
            action: action.into(),
            iid: 412,
            title: String::new(),
            author: author.into(),
            body: String::new(),
            url: String::new(),
            created: 0,
        };
        let says = |action, author| from_todo(&todo(action, author)).says();
        assert_eq!(
            says("assigned", "Juniper Hale"),
            "Juniper Hale assigned you"
        );
        assert_eq!(
            says("approval_required", "Juniper Hale"),
            "Juniper Hale asked for your approval"
        );
        // Nobody named (GitHub's notifications): what happened alone, never a blank before a verb.
        assert_eq!(says("review_requested", ""), "You were asked to review");
        // A pipeline is nobody's doing.
        assert_eq!(says("build_failed", "Juniper Hale"), "Pipeline failed");
        assert_eq!(says("unmergeable", "Juniper Hale"), "It can't merge");
        // An assignment and a failure are no longer the same words.
        assert_ne!(
            from_todo(&todo("assigned", "")).kind,
            from_todo(&todo("build_failed", "")).kind
        );
    }

    #[test]
    fn read_notices_are_kept_per_project() {
        let disk = "a\tnote:1\nb\tnote:2\nb\ttodo:3\n";
        let read = read_of(disk, "b");
        assert_eq!(read, ["note:2".to_owned(), "todo:3".to_owned()].into());
        // b's lines replaced, a's (another tab) kept.
        let now: HashSet<String> = ["todo:3".to_owned(), "note:9".to_owned()].into();
        let saved = with_read(disk, "b", &now);
        assert_eq!(saved, "a\tnote:1\nb\tnote:9\nb\ttodo:3\n");
        assert_eq!(read_of(&saved, "b"), now);
        assert_eq!(read_of(&saved, "a"), ["note:1".to_owned()].into());
    }

    pub(super) fn todo_notice(id: u64) -> Notice {
        Notice {
            key: format!("todo:{id}"),
            kind: Kind::Review,
            iid: 1,
            title: String::new(),
            who: String::new(),
            text: String::new(),
            created: id as i64,
            note: None,
            todo: Some(id),
            resolved: None,
        }
    }

    fn found(list: Vec<Notice>, complete: bool) -> Found {
        Found {
            list,
            floors: HashMap::new(),
            first_resolved: Vec::new(),
            reopened: Vec::new(),
            fresh: HashMap::new(),
            read_again: Vec::new(),
            complete,
            loaded: seen::Loaded::default(),
        }
    }

    #[test]
    fn a_failed_host_read_puts_the_notice_back_as_unread() {
        let mut notices = Notices {
            list: vec![todo_notice(4)],
            ..Notices::default()
        };
        let (n, was_unread) = notices.open(0).unwrap();
        assert!(was_unread && notices.is_read(&n.key));
        // Opened again it was read already: no second host call.
        assert!(!notices.open(0).unwrap().1);
        // The host refused: unread again, counted again.
        notices.put_unread(&n.key);
        assert!(!notices.is_read(&n.key));
        assert!(notices.open(0).unwrap().1);
    }

    #[test]
    fn what_the_disk_brings_joins_what_was_done_before_it_came() {
        let mut notices = Notices::default();
        let reading = notices.begin("b", None);
        assert!(
            reading.wants.seen && reading.wants.base,
            "the first read takes both in itself"
        );
        // Dismissed while the disk is still being read.
        notices.seen.insert("b|1".into(), 9);
        notices.read.insert("note:5".into());
        notices.take_loaded(seen::Loaded {
            seen: Some((
                [("b|1".into(), 4), ("b|2".into(), 6)].into(),
                HashSet::new(),
            )),
            base: Some((["note:1".into()].into(), ["note:2".into()].into())),
        });
        assert_eq!(notices.seen["b|1"], 9);
        assert_eq!(notices.seen["b|2"], 6);
        assert!(notices.read.contains("note:1") && notices.read.contains("note:5"));
        assert!(notices.told.contains("note:2"));
        let again = notices.begin("b", None);
        assert!(!again.wants.seen && !again.wants.base, "once is enough");
        assert!(
            notices.begin("c", None).wants.base,
            "another project is read in"
        );
    }

    #[test]
    fn to_dos_alone_before_the_first_read_tell_nothing() {
        let mut notices = Notices::default();
        let todo = Todo {
            id: 1,
            action: "mentioned".into(),
            iid: 1,
            title: String::new(),
            author: String::new(),
            body: String::new(),
            url: String::new(),
            created: 0,
        };
        assert!(notices.arrive_todos(Ok(vec![todo])).is_empty());
        assert!(notices.told.is_empty());
    }

    #[test]
    fn a_failed_then_succeeded_read_announces_nothing_old() {
        let mut notices = Notices::default();
        assert!(notices.arrive(Err(anyhow::anyhow!("offline")), 0).is_none());
        assert!(!notices.loaded && notices.failed);
        let arrived = notices
            .arrive(Ok(found(vec![todo_notice(1), todo_notice(2)], true)), 1)
            .unwrap();
        assert!(arrived.news.is_empty());
        assert!(notices.loaded && !notices.failed);
        let arrived = notices
            .arrive(
                Ok(found(
                    vec![todo_notice(1), todo_notice(2), todo_notice(3)],
                    true,
                )),
                2,
            )
            .unwrap();
        assert_eq!(arrived.news.len(), 1);
    }

    #[test]
    fn a_done_with_a_read_in_flight_stays_gone() {
        let mut notices = Notices::default();
        let first = notices
            .arrive(Ok(found(vec![todo_notice(1), todo_notice(2)], true)), 0)
            .unwrap();
        notices.put(first);
        // Done on to-do 1; a read begun before it still lists it.
        notices.dismiss(0).unwrap();
        let late = notices
            .arrive(Ok(found(vec![todo_notice(1), todo_notice(2)], true)), 1)
            .unwrap();
        assert!(late.list.iter().all(|n| n.todo != Some(1)));
        notices.put(late);
        assert_eq!(notices.list.len(), 1);
        assert_eq!(notices.list[0].todo, Some(2));
    }

    #[test]
    fn undo_returns_the_row_to_its_place_and_selects_it() {
        let mut notices = Notices::default();
        let at = |id, created| Notice {
            created,
            ..todo_notice(id)
        };
        let first = notices
            .arrive(Ok(found(vec![at(1, 30), at(2, 20), at(3, 10)], true)), 0)
            .unwrap();
        notices.put(first);
        let keys = |n: &Notices| n.list.iter().filter_map(|n| n.todo).collect::<Vec<_>>();
        // Two done in the middle and undone oldest toast first.
        let two = notices.dismiss(1).unwrap();
        let three = notices.dismiss(1).unwrap();
        assert_eq!(keys(&notices), [1]);
        notices.put_back(1, two);
        assert_eq!(keys(&notices), [1, 2]);
        notices.put_back(1, three);
        assert_eq!(keys(&notices), [1, 2, 3]);
        assert_eq!(notices.at, 2, "the one put back is selected");
        assert!(notices.leaving(Instant::now()).is_empty());
    }

    #[test]
    fn done_notices_are_kept_newest_last_once_each() {
        let mut notices = Notices::default();
        // A project no file has kept anything of.
        let base = "host/archive-test-nothing-kept";
        notices.archive(&todo_notice(1), base);
        notices.archive(&todo_notice(2), base);
        let kept = notices.archive(&todo_notice(1), base);
        let keys: Vec<&str> = kept.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(
            keys,
            [todo_notice(2).key.as_str(), todo_notice(1).key.as_str()]
        );
        assert_eq!(notices.archived(base).len(), 2);
        assert!(notices.archived("host/other-archive-test").is_empty());
    }

    #[test]
    fn a_comment_done_counts_as_read_only_once_confirmed() {
        let mut notices = Notices::default();
        let comment = Notice {
            todo: None,
            note: Some(9),
            iid: 4,
            ..todo_notice(1)
        };
        notices.list = vec![comment];
        let n = notices.dismiss(0).unwrap();
        assert!(notices.seen.is_empty(), "Undo has nothing to take back");
        assert_eq!(notices.leaving(Instant::now()).len(), 1);
        notices.confirm_done(&n, Some("host/pay"));
        assert_eq!(notices.seen.get("host/pay|4"), Some(&9));
    }

    #[test]
    fn a_failed_done_is_listed_again() {
        let mut notices = Notices::default();
        let first = notices
            .arrive(Ok(found(vec![todo_notice(7)], true)), 0)
            .unwrap();
        notices.put(first);
        let n = notices.dismiss(0).unwrap();
        assert!(notices.list.is_empty());
        notices.put_back(0, n);
        assert_eq!(notices.list.len(), 1);
        let again = notices
            .arrive(Ok(found(vec![todo_notice(7)], true)), 1)
            .unwrap();
        notices.put(again);
        assert_eq!(notices.list.len(), 1);
    }

    #[test]
    fn a_full_page_keeps_the_read_keys_it_did_not_list() {
        let mut notices = Notices::default();
        notices.read.insert("todo:9".into());
        let incomplete = Arrived {
            news: Vec::new(),
            list: vec![todo_notice(1)],
            complete: false,
        };
        notices.put(incomplete);
        assert!(notices.read.contains("todo:9"));
    }

    #[test]
    fn the_to_dos_alone_replace_the_listed_to_dos_and_keep_the_rest() {
        let mut notices = Notices::default();
        let mut reply = todo_notice(0);
        reply.todo = None;
        reply.key = "note:5".into();
        let first = notices
            .arrive(Ok(found(vec![todo_notice(1), reply], true)), 0)
            .unwrap();
        notices.put(first);
        let news = notices.arrive_todos(Ok(vec![]));
        assert!(news.is_empty());
        assert_eq!(notices.list.len(), 1);
        assert_eq!(notices.list[0].key, "note:5");
        // A failed read changes nothing.
        notices.arrive_todos(Err(anyhow::anyhow!("offline")));
        assert_eq!(notices.list.len(), 1);
    }

    /// A request whose `updated` moves between two reads: the next read fetches its discussions again and lists
    /// the new comment (audit step 7: the refreshed list is what the notices poll reads).
    #[test]
    fn a_request_updated_between_two_reads_lists_its_new_comment() {
        use artoo_core::git::WebRemote;
        use artoo_core::http;
        use std::sync::{Arc, Mutex};
        // SAFETY: the only test here that reads the token variable, set before it starts a thread of its own.
        unsafe { std::env::set_var("GITLAB_TOKEN", "test") };
        let state = Arc::new(Mutex::new((0usize, Vec::<String>::new())));
        let seen = state.clone();
        let _guard = http::with_transport(move |r| {
            let (step, log) = &mut *seen.lock().unwrap();
            log.push(r.url.clone());
            let note = |id: u64| {
                serde_json::json!({ "id": format!("d{id}"), "individual_note": true, "notes": [{
                    "id": id, "body": format!("note {id}"), "author": { "username": "ann", "name": "Ann" },
                    "created_at": "2026-11-01T10:00:00Z", "system": false }] })
            };
            let value = if r.url.ends_with("/user") {
                serde_json::json!({ "username": "me", "name": "Me" })
            } else if r.url.contains("/merge_requests?state=opened") {
                let updated = if *step == 0 {
                    "2026-11-01T10:00:00Z"
                } else {
                    "2026-11-01T10:05:00Z"
                };
                serde_json::json!([{ "iid": 1, "state": "opened", "title": "t", "sha": "abc",
                    "updated_at": updated, "created_at": "2026-11-01T09:00:00Z",
                    "author": { "username": "me", "name": "Me" } }])
            } else if r.url.contains("/discussions?") {
                serde_json::Value::Array(if *step == 0 {
                    vec![note(1)]
                } else {
                    vec![note(1), note(2)]
                })
            } else {
                serde_json::json!([])
            };
            http::reply(200, &value.to_string())
        });
        let host = artoo_hosts::hosts().of(&WebRemote {
            base: "https://gl.example/team/proj".into(),
            github: false,
        });
        let mut notices = Notices::default();
        let threads_read = || {
            state
                .lock()
                .unwrap()
                .1
                .iter()
                .filter(|u| u.contains("/discussions?"))
                .count()
        };
        let mut round = |step: usize| {
            state.lock().unwrap().0 = step;
            let list = host.list().unwrap();
            let reading = notices.begin("https://gl.example/team/proj", Some("me".into()));
            let found = read(&*host, &list, reading);
            let arrived = notices.arrive(found, step as u64).unwrap();
            let news = arrived.news.len();
            notices.put(arrived);
            news
        };
        assert_eq!(round(0), 0);
        let first = threads_read();
        assert_eq!(first, 1);
        // Nothing moved: the discussions are not read again.
        assert_eq!(round(0), 0);
        assert_eq!(threads_read(), first);
        // `updated` moved: read again, and the new comment is listed.
        assert_eq!(round(1), 1);
        assert_eq!(threads_read(), first + 1);
        assert!(notices.list.iter().any(|n| n.note == Some(2)));
    }
}
