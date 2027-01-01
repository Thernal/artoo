//! What the tab keeps of merge requests: the lists — open, merged or closed, by scope —, the request open with its
//! discussions, pending comments, approvals, pipeline and versions, what its host compares it from, and the changes
//! sent to it not yet read back. The tab reads and draws them.

use crate::group::Group;
use artoo_core::git::{BranchRef, RefKind, Version};
use artoo_hosts_api::{self as mr, Draft, Edits, Mr, Pipeline, Thread};
use artoo_requests_api::{
    Answered, Change, DraftLook, Drafted, Editable, InboxFilter, InboxRow, Moved, OnDraft, OnInbox,
    OnThread, Pair, Since, SubmitLook, ThreadLook,
};
use artoo_ui_kit::fresh::SlotAction;
use gpui::KeyDownEvent;
use gpui::{AnyElement, IntoElement};
use gpui::{App, Entity, Task, WeakEntity};
use std::rc::Rc;

pub use artoo_requests_api::Scope;

/// The merged or the closed requests (#114): each scope's own, as the host picks them (#169).
#[derive(Default)]
pub struct Past {
    /// Which they are; Opened shows the open list.
    pub of: mr::MrState,
    /// All's, To review's and Mine's.
    pub scopes: [Pages; 3],
}

impl Past {
    /// `state`'s requests, none read yet: each scope's first page to come.
    pub fn unread(state: mr::MrState) -> Past {
        let mut past = Past {
            of: state,
            ..Default::default()
        };
        for pages in &mut past.scopes {
            pages.more = true;
        }
        past
    }

    pub fn of_scope(&self, scope: Scope) -> &Pages {
        &self.scopes[scope as usize]
    }

    pub fn of_scope_mut(&mut self, scope: Scope) -> &mut Pages {
        &mut self.scopes[scope as usize]
    }
}

/// One scope's merged or closed requests, read a page at a time as the list is scrolled.
#[derive(Default)]
pub struct Pages {
    pub list: Vec<Mr>,
    /// Where the next page starts (none: the first), and whether one follows.
    pub at: Option<String>,
    pub more: bool,
    /// How many there are in all, where the host says.
    pub total: Option<u32>,
    pub loading: bool,
    pub error: Option<String>,
    pub task: Option<Task<()>>,
}

pub use artoo_requests_api::Event;

impl gpui::EventEmitter<Event> for Requests {}

pub use artoo_requests_api::{Act, Acts};

#[derive(Default)]
pub struct Requests {
    /// The tab's services the requests were made in: the image viewer is asked there (#211).
    pub services: std::rc::Weak<artoo_shell_api::Services>,
    /// The repository open and its remote's web address: what is read, and the host asked.
    pub root: Option<std::path::PathBuf>,
    pub web: Option<artoo_core::git::WebRemote>,
    pub scope: Scope,
    /// The project's members, for `@` completion (#51).
    pub members: Vec<(String, String)>,
    /// Members a mention does not reach (a private project's guests): "not notified" (#51).
    pub unreached: Vec<String>,
    pub available: bool,
    /// A GitLab project without a token: the rail offers to connect instead of listing.
    pub connectable: bool,
    pub list: Vec<Mr>,
    /// The state the list shows (the state menu, #114), and the merged or closed read so far.
    pub view: mr::MrState,
    pub past: Past,
    /// `All states` is shown: the open beside the merged (`past`) and the closed.
    pub every: bool,
    pub closed: Past,
    /// Requests open in the menu that left the open list: what became of them (merged, closed),
    /// kept until closed there.
    pub left: Vec<Mr>,
    /// Requests whose head was fetched, its branch not being here: one try for each head, so a push after it is
    /// fetched too.
    pub heads_fetched: std::collections::HashSet<(u64, String)>,
    /// Requests whose base or head the host compares from was fetched, not being here: one try for each pair of
    /// them (#145).
    pub sides_fetched: std::collections::HashSet<(u64, HostSides)>,
    /// Requests read one by one (gone from the open list, or a link's): one try each.
    pub tried: std::collections::HashSet<u64>,
    /// Those of them the host did not answer, with why: their page says it, with Retry (report #32).
    pub unread: std::collections::HashMap<u64, String>,
    pub loading: bool,
    pub error: Option<String>,
    /// When the list last came in: an error or being offline says how old the list is (#72).
    pub listed_at: Option<i64>,
    /// The list is the one the last run kept on disk, not yet read again (shown with "From HH:MM").
    pub from_disk: bool,
    /// What a read brought that the list does not show yet (a new, a moved, a gone request), until the person asks.
    pub held: Option<crate::held::Held>,
    /// Requests merged from here: their rows stay in the open list until the next apply.
    pub merged_here: Vec<u64>,
    /// The host refused the token on the last read.
    pub refused: bool,
    /// The head's slot and hairline, and the first read's skeleton, between frames (round 41).
    pub fresh: crate::freshness::Freshness,
    /// The open page's slot, new comments, scroll and merge seen (round 41).
    pub page: crate::pagefresh::PageFresh,
    /// The request of the open branch, when it is one's source branch.
    pub current: Option<u64>,
    /// The open request and the group it was in when it was opened: ⌥↓ goes on from its place
    /// there, not from Reviewed, where reviewing it to the end moved it (#136).
    pub walk: Option<(u64, Group)>,
    /// Your reading of each open request, as the review keeps it (#251): `true` every file of it read at its head
    /// (in Changes on All), `false` read at an earlier head; one not here not read whole. The list groups by it.
    pub reviews: std::collections::HashMap<u64, bool>,
    /// The marks' generation and the open list's heads `reviews` was read at.
    pub reviews_at: Option<(u64, u64)>,
    /// Its discussions are being read: Discussions shimmers instead of saying there are none.
    pub reading: bool,
    /// What shows of its discussions, pending comments and approvals: `base` with the changes
    /// still `waiting` on it (#139).
    pub threads: Vec<Thread>,
    /// One's own pending comments on the current request.
    pub drafts: Vec<Draft>,
    /// The request's newest pipeline.
    pub pipeline: Option<Pipeline>,
    /// Who approved the request, and where the reviewer stands.
    pub approvals: Option<mr::Approvals>,
    /// What the host says of merging an open one (#164), and the call about it on its way: its
    /// word in Merge's place.
    pub merge: Option<mr::MergeState>,
    /// The files that conflict with the target (`clash`).
    pub clash: crate::clash::Clash,
    pub merge_busy: Option<&'static str>,
    pub merge_task: Option<Task<()>>,
    /// Merge's card, open.
    pub merging: Option<crate::merging::MergeCard>,
    /// Submit review's card, while it is open.
    pub submitting: Option<crate::submit::SubmitCard>,
    /// The New merge request form, while it is open.
    pub creating: Option<crate::create::NewRequest>,
    /// The list's rows: their previews, its scroll, the groups folded, the requests opened.
    pub rows: crate::list::Rows,
    /// The host's last answer for them, and the tick the read that gave it began at.
    pub base: crate::waiting::Base,
    pub from: u64,
    /// The changes sent to the host and not yet read back, on any request (#139).
    pub waiting: crate::waiting::Waiting,
    /// The merged requests by their source branch (`read_merged`), and when they were read for which project.
    pub merged_sources: Rc<std::collections::HashMap<String, (String, u64)>>,
    pub merged_read: Option<(String, i64)>,
    /// The project whose comments that did not go were read from disk.
    pub unsent_of: Option<String>,
    pub reload_task: Option<Task<()>>,
    /// Its description, labels, milestone and assignees, for its Overview (#8, #73).
    pub details: Option<mr::Details>,
    /// The files of a request's whole diff when it was last loaded: its Changes tab's count, on a
    /// commit of it too (#73).
    pub files: Option<(u64, usize)>,
    /// Suggested changes put in the batch, to land as one commit (Design round 70 D1).
    pub batch: Vec<artoo_requests_api::Suggestion>,
    /// The jobs of a request's pipeline, by the request: its Overview's Pipeline (Design round 86).
    pub jobs: Option<(u64, Vec<artoo_hosts_api::Job>)>,
    /// Discussions written on an earlier version: what became of their line, by thread id (#46).
    pub histories: std::collections::HashMap<String, crate::outdated::LineHistory>,
    /// The history notes whose code is folded, by the thread's id and the version (`thread:v3`, `thread:same`).
    pub history_folded: std::collections::HashSet<String>,
    pub history_task: Option<Task<()>>,
    /// The reactions on its notes, by note id (#9).
    pub awards: crate::reactions::Awards,
    pub award_task: Option<Task<()>>,
    /// ☺+, open on a note.
    pub reaction_grid: Option<crate::reactions::Grid>,
    /// The pushes GitLab kept for a request, as versions of this repository.
    pub versions: Option<(u64, Vec<Version>)>,
    /// A comparison opened from an outdated discussion, with the versions that changed its line.
    pub since: Option<crate::outdated::Since>,
    /// The base and head the host compares that request from — its latest push's, as given, here
    /// or not (#145).
    pub host: Option<(u64, HostSides)>,
    /// GitLab's id of each of that request's versions, by its head: a link to two of them compared
    /// names the newer by it (#162).
    pub version_ids: Option<(u64, Vec<(git2::Oid, u64)>)>,
    pub version_task: Option<Task<()>>,
    /// The token's username: one's own notes are the ones it wrote, and can be edited.
    pub login: Option<String>,
    pub task: Option<Task<()>>,
    pub thread_task: Option<Task<()>>,
    /// The open page's pipeline, approvals, details and merge state, read beside its discussions.
    pub side_task: Option<Task<()>>,
    /// The last pages left, newest last, shown at once on a reopen (`forget_open`).
    pub pages: Vec<(u64, crate::reading::KeptPage)>,
}

pub use artoo_core::mr::HostSides;

impl Requests {
    /// The remote's host, when the repository has one.
    pub fn host(&self, cx: &App) -> Option<std::sync::Arc<dyn artoo_hosts_api::Host>> {
        Some(artoo_hosts_api::get(cx).of(self.web.as_ref()?))
    }

    /// The request on branch `b`: a local or remote branch's, by the branch it is from; a request's own ref's, by
    /// its number.
    pub fn of_branch(&self, b: &BranchRef) -> Option<&Mr> {
        let name = match b.kind {
            RefKind::Remote => b.name.split_once('/').map_or(b.name.as_str(), |(_, n)| n),
            RefKind::Local => b.name.as_str(),
            RefKind::Request => {
                let iid = b.name.rsplit('/').next()?.parse().ok()?;
                return self.find(iid);
            }
        };
        self.list.iter().find(|m| m.source == name)
    }

    /// Request `iid` wherever it was read: the open list, the merged or closed, or the ones that
    /// left the open list while open in the menu.
    /// What shows of request `number` once its host took `edits`, before it is read again; `title` as the host
    /// keeps it.
    fn edited(&mut self, number: u64, edits: &Edits, title: Option<String>) {
        let past = self.past.scopes.iter_mut().flat_map(|p| &mut p.list);
        let closed = self.closed.scopes.iter_mut().flat_map(|p| &mut p.list);
        let all = (self.list.iter_mut().chain(past).chain(closed)).chain(&mut self.left);
        for m in all.filter(|m| m.iid == number) {
            if edits.reopen {
                m.state = mr::MrState::Opened;
            }
            if edits.close {
                m.state = mr::MrState::Closed;
            }
            if let Some(target) = &edits.target {
                m.target = target.clone();
            }
            if let Some(people) = &edits.reviewers {
                (m.reviewers, m.reviewer_names) = people.iter().cloned().unzip();
            }
            if let Some(title) = &title {
                m.title = title.clone();
            }
            if let Some(draft) = edits.draft {
                m.draft = draft;
            }
            if let Some(description) = &edits.description {
                m.description = description.clone();
            }
        }
        if self.current == Some(number)
            && let Some(details) = self.details.as_mut()
        {
            if let Some(description) = &edits.description {
                details.description = description.clone();
            }
            if let Some(people) = &edits.reviewers {
                details.reviewers = (people.iter())
                    .map(|(login, name)| match name.is_empty() {
                        true => login.clone(),
                        false => name.clone(),
                    })
                    .collect();
            }
            if let Some(labels) = &edits.labels {
                details.labels = labels.clone();
            }
            if let Some(milestone) = &edits.milestone {
                details.milestone = milestone.clone().map(|m| (m.title, m.due));
            }
        }
    }

    pub fn find(&self, iid: u64) -> Option<&Mr> {
        self.known().find(|m| m.iid == iid)
    }

    /// Whether request `number`'s head is to be fetched: once for each head it has had.
    pub(crate) fn head_once(&mut self, number: u64) -> bool {
        let head = self.find(number).map(|m| m.head.clone());
        (self.heads_fetched).insert((number, head.unwrap_or_default()))
    }

    /// Whether what its host compares it from is to be fetched: once for each pair.
    pub(crate) fn sides_once(&mut self, number: u64) -> bool {
        let sides = self.host.filter(|h| h.0 == number).map(|h| h.1);
        (self.sides_fetched).insert((number, sides.unwrap_or_default()))
    }

    /// Every request read here, the open ones first.
    pub(crate) fn known(&self) -> impl Iterator<Item = &Mr> {
        self.list
            .iter()
            .chain(self.past.scopes.iter().flat_map(|p| &p.list))
            .chain(self.closed.scopes.iter().flat_map(|p| &p.list))
            .chain(&self.left)
    }

    /// The discussions on lines of file `path`.
    pub fn request_threads_in(&self, path: &str) -> Vec<(usize, bool, u32)> {
        self.threads
            .iter()
            .enumerate()
            .filter(|(_, t)| t.path.as_deref() == Some(path))
            .filter_map(|(ix, t)| {
                let (old, line) = self.thread_line_now(t)?;
                Some((ix, old, line))
            })
            .collect()
    }

    /// Where discussion `t` is drawn in the diff on screen: (old side, line).
    fn thread_line_now(&self, t: &Thread) -> Option<(bool, u32)> {
        // Written on an earlier version: drawn at its line now, or not at all (#46).
        if self.thread_is_old(t) {
            let h = self.histories.get(&t.id)?;
            return h.line_now.map(|n| (false, n));
        }
        Some(line_or_top(t.new_line, t.old_line))
    }

    /// The discussion pending comment `d` replies to, when it is one of the request's.
    pub fn draft_thread(&self, d: &Draft) -> Option<usize> {
        let id = d.reply_to.as_deref()?;
        self.threads.iter().position(|t| t.id == id)
    }

    /// Your pending replies to discussion `t`.
    pub fn pending_in<'a>(&'a self, t: &'a Thread) -> impl Iterator<Item = &'a Draft> {
        (self.drafts.iter()).filter(|d| d.reply_to.as_deref() == Some(t.id.as_str()))
    }

    /// Where pending comment `d` is drawn in the diff: (path, old side, line), its own place, or for a reply its
    /// discussion's now (#166). Line 0, over the file's first, for a whole file's and where the line is gone.
    fn draft_spot(&self, d: &Draft) -> Option<(String, bool, u32)> {
        let (path, (old, line)) = match self.draft_thread(d).map(|ix| &self.threads[ix]) {
            Some(t) => (&t.path, self.thread_line_now(t).unwrap_or((false, 0))),
            None => (&d.path, line_or_top(d.new_line, d.old_line)),
        };
        Some((path.clone()?, old, line))
    }

    /// Where pending comment `d` is: (path, new line, old line); the path alone for a file's or one whose line is
    /// gone, nothing for the request's.
    pub fn draft_place(&self, d: &Draft) -> Option<(String, Option<u32>, Option<u32>)> {
        let (path, old, line) = self.draft_spot(d)?;
        let line = Some(line).filter(|n| *n > 0);
        Some((path, line.filter(|_| !old), line.filter(|_| old)))
    }

    /// Where pending comment `d` is, said in a list: `file.rs:12`, or why it has no line.
    pub fn draft_where(&self, d: &Draft) -> (String, Option<(String, u32)>, bool) {
        let spot = self.draft_spot(d);
        let old = spot.as_ref().is_some_and(|(_, old, _)| *old);
        let target = spot.map(|(path, _, line)| (path, line));
        let said = match &target {
            Some((p, 0)) => p.rsplit('/').next().unwrap_or(p).to_owned(),
            Some((p, n)) => format!("{}:{n}", p.rsplit('/').next().unwrap_or(p)),
            // A reply whose discussion is not among the request's: not General, it was in one.
            None if d.reply_to.is_some() && self.draft_thread(d).is_none() => {
                "A reply to a discussion not here".to_owned()
            }
            None => "General".to_owned(),
        };
        (said, target, old)
    }

    /// The pending comments of file `path`: (index, old side, line).
    pub fn drafts_in(&self, path: &str) -> Vec<(usize, bool, u32)> {
        self.drafts
            .iter()
            .enumerate()
            .filter_map(|(ix, d)| {
                let (of, old, line) = self.draft_spot(d)?;
                (of == path).then_some((ix, old, line))
            })
            .collect()
    }

    /// Whether `m` is one the scope lists, by the token's user.
    pub fn in_scope(&self, m: &Mr, scope: Scope) -> bool {
        let me = self.login.as_deref().unwrap_or_default();
        match scope {
            Scope::All => true,
            Scope::ReviewMe => !me.is_empty() && m.reviewers.iter().any(|r| r == me),
            Scope::Mine => !me.is_empty() && m.author_login == me,
        }
    }

    /// Whether the token's user approved the current request already.
    pub fn approved_already(&self) -> bool {
        self.approvals.as_ref().is_some_and(|a| a.mine)
    }
}

/// (old side, line) of what stands at `new` or `old`; line 0 for a whole file's.
fn line_or_top(new: Option<u32>, old: Option<u32>) -> (bool, u32) {
    match (new, old) {
        (Some(n), _) => (false, n),
        (None, Some(o)) => (true, o),
        (None, None) => (false, 0),
    }
}

/// The tab's requests as other features ask them (`artoo_requests_api::Requests`, a service); a click in what it
/// draws asks the tab's acts in `services`.
pub(crate) fn handle(
    requests: &Entity<Requests>,
    services: &Rc<artoo_shell_api::Services>,
) -> Rc<dyn artoo_requests_api::Requests> {
    Rc::new(Handle(requests.downgrade(), Rc::downgrade(services)))
}

/// How the requests' views ask: the past page read again is theirs, the rest the tab's (`tab`).
pub(crate) fn acts(requests: &Entity<Requests>, tab: artoo_requests_api::TabActs) -> Acts {
    let (tab, requests) = (tab.0, requests.downgrade());
    Rc::new(move |act, cx| match act {
        Act::FoldCard(id) => {
            if let Some(requests) = requests.upgrade() {
                requests.update(cx, |rq, cx| {
                    rq.page.folding.marks.mark(id.clone());
                    if !rq.page.folded.remove(&id) {
                        rq.page.folded.insert(id);
                    }
                    artoo_ui_kit::motion::redraw_after(cx);
                    cx.notify();
                });
            }
        }
        // A history note's code folded: the diff lays its rows out again (`Event::Histories`).
        Act::FoldHistory(key) => {
            if let Some(requests) = requests.upgrade() {
                requests.update(cx, |rq, cx| {
                    if !rq.history_folded.remove(&key) {
                        rq.history_folded.insert(key);
                    }
                    cx.emit(Event::Histories);
                    cx.notify();
                });
            }
        }
        Act::ShowConflicts(open) => {
            if let Some(requests) = requests.upgrade() {
                requests.update(cx, |rq, cx| rq.toggle_clash(open, cx));
            }
        }
        Act::RetryPast => {
            if let Some(requests) = requests.upgrade()
                && let Some(host) = requests.read(cx).host(cx)
            {
                requests.update(cx, |rq, cx| rq.retry_past_page(host, cx));
            }
        }
        act => tab(act, cx),
    })
}

/// Weak: the services hold it.
#[derive(Clone)]
struct Handle(
    WeakEntity<Requests>,
    std::rc::Weak<artoo_shell_api::Services>,
);

impl Handle {
    /// The Inbox's row `row`: its key, and what it is about in a few words.
    fn row_said(
        &self,
        row: InboxRow,
        answers: artoo_requests_api::Answers,
        cx: &App,
    ) -> Option<(String, String)> {
        let notices = self.notices()?;
        Some(match row {
            InboxRow::Notice(ix) => {
                let n = notices.read(cx).list.get(ix)?;
                (
                    n.key.clone(),
                    format!(
                        "{} {}",
                        artoo_ui_kit::words::number(n.iid),
                        artoo_core::emoji::shown(&n.title)
                    ),
                )
            }
            InboxRow::Agent(id) => {
                let a = answers.iter().find(|a| a.id == id)?;
                (
                    a.key.clone(),
                    a.text.lines().next().unwrap_or_default().to_owned(),
                )
            }
            InboxRow::Part(id) => {
                let r = (self.shown(cx).into_iter())
                    .find(|r| artoo_shell_api::notices::row_id(&r.key) == id)?;
                (r.key, r.about)
            }
        })
    }

    /// Runs `f` on the requests with their host, when they have one.
    fn with_host(
        &self,
        cx: &mut App,
        f: impl FnOnce(
            &mut Requests,
            std::sync::Arc<dyn artoo_hosts_api::Host>,
            &mut gpui::Context<Requests>,
        ),
    ) {
        let Some(requests) = self.0.upgrade() else {
            return;
        };
        let Some(host) = requests.read(cx).host(cx) else {
            return;
        };
        requests.update(cx, |rq, cx| f(rq, host, cx));
    }

    /// Runs `f` on the requests.
    fn update<R>(
        &self,
        cx: &mut App,
        f: impl FnOnce(&mut Requests, &mut gpui::Context<Requests>) -> R,
    ) -> Option<R> {
        Some(self.0.upgrade()?.update(cx, f))
    }

    /// The Inbox's notices, from the tab's services.
    fn notices(&self) -> Option<Entity<crate::notices::Notices>> {
        self.1.upgrade()?.get()
    }

    fn branch_list(&self, cx: &App) -> std::sync::Arc<Vec<BranchRef>> {
        self.1
            .upgrade()
            .and_then(|s| s.get::<Rc<dyn artoo_branches_api::Branches>>())
            .map(|b| b.list(cx))
            .unwrap_or_default()
    }

    /// The Inbox's view, from the tab's services.
    fn inbox(&self) -> Option<Entity<crate::inbox::InboxView>> {
        self.1.upgrade()?.get()
    }

    /// The agents' answers the Inbox lists now (#116).
    fn answers(&self, cx: &App) -> Vec<artoo_core::notice::Answer> {
        (self.1.upgrade())
            .and_then(|s| s.get::<Rc<dyn artoo_agents_api::tab::Agents>>())
            .map(|a| a.inbox_answers(cx))
            .unwrap_or_default()
    }

    /// The host's name, the requests' notices' source in the Inbox: `GitLab`.
    fn host_name(&self, cx: &App) -> Option<&'static str> {
        let requests = self.0.upgrade()?;
        let web = requests.read(cx).web.as_ref()?;
        Some(web.name())
    }

    /// The parts' rows the Inbox lists now (#196).
    fn parts(&self, cx: &App) -> Vec<artoo_shell_api::notices::Listed> {
        (self.1.upgrade())
            .map(|s| artoo_shell_api::notices::Listers::of(&s).rows(cx))
            .map(|rows| crate::parts_done::not_done(rows, cx))
            .unwrap_or_default()
    }

    /// The rows the Inbox lists beside the notices: the parts', and the other projects' while All projects is on.
    fn shown(&self, cx: &App) -> Vec<artoo_shell_api::notices::Listed> {
        let all = self.inbox().is_some_and(|v| v.read(cx).all);
        (self.1.upgrade())
            .map(|s| crate::inbox::shown_parts(&s, all, cx))
            .unwrap_or_default()
    }

    /// Reads the notices.
    fn read_notices_with<R>(
        &self,
        cx: &App,
        f: impl FnOnce(&crate::notices::Notices) -> R,
    ) -> Option<R> {
        Some(f(self.notices()?.read(cx)))
    }

    /// How a view's click asks the tab.
    fn acts(&self) -> Acts {
        self.1
            .upgrade()
            .and_then(|s| s.get::<Acts>())
            .unwrap_or_else(|| Rc::new(|_, _| {}))
    }
}

impl artoo_requests_api::Requests for Handle {
    fn of_branch(&self, branch: &BranchRef, cx: &App) -> Option<(u64, String)> {
        let requests = self.0.upgrade()?;
        let m = requests.read(cx).of_branch(branch)?;
        Some((m.iid, m.title.clone()))
    }

    fn merged_sources(&self, cx: &App) -> Rc<std::collections::HashMap<String, (String, u64)>> {
        (self.0.upgrade())
            .map(|rq| rq.read(cx).merged_sources.clone())
            .unwrap_or_default()
    }

    fn read_merged(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.read_merged(host, cx));
    }

    fn current(&self, cx: &App) -> Option<u64> {
        self.0.upgrade()?.read(cx).current
    }

    fn sync_reviews(&self, cx: &mut App) {
        let (Some(requests), Some(services)) = (self.0.upgrade(), self.1.upgrade()) else {
            return;
        };
        let Some(review) = services.get::<Rc<dyn artoo_review_api::Review>>() else {
            return;
        };
        let generation = review.marks_generation(cx);
        let rq = requests.read(cx);
        let heads = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for m in &rq.list {
                (m.iid, &m.head).hash(&mut h);
            }
            h.finish()
        };
        if rq.reviews_at == Some((generation, heads)) {
            return;
        }
        let reviews: std::collections::HashMap<u64, bool> = (rq.list.iter())
            .filter_map(|m| {
                let head = git2::Oid::from_str(&m.head).ok();
                match review.request_seen(m.iid, head, cx) {
                    artoo_review_api::Seen::Done => Some((m.iid, true)),
                    artoo_review_api::Seen::Earlier => Some((m.iid, false)),
                    _ => None,
                }
            })
            .collect();
        requests.update(cx, |rq, cx| {
            rq.reviews_at = Some((generation, heads));
            if rq.reviews != reviews {
                rq.reviews = reviews;
                cx.notify();
            }
        });
    }

    fn listing(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| r.read(cx).loading)
    }

    fn connectable(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| r.read(cx).connectable)
    }

    fn unlisted(&self, numbers: &[u64], cx: &App) -> Vec<u64> {
        let Some(requests) = self.0.upgrade() else {
            return Vec::new();
        };
        let rq = requests.read(cx);
        if rq.error.is_some() {
            return Vec::new();
        }
        numbers
            .iter()
            .copied()
            .filter(|n| rq.find(*n).is_none())
            .collect()
    }

    fn versions(&self, cx: &App) -> Option<(u64, Vec<artoo_core::git::Version>)> {
        self.0.upgrade()?.read(cx).versions.clone()
    }

    fn back_to_list(&self, number: u64, cx: &mut App) {
        if let Some(requests) = self.0.upgrade() {
            requests.update(cx, |rq, _| rq.rows.picked = Some(number));
            requests.read(cx).rows.reveal.set(true);
        }
    }

    fn find(&self, number: u64, cx: &App) -> Option<Mr> {
        self.0.upgrade()?.read(cx).find(number).cloned()
    }

    fn list(&self, cx: &App) -> Vec<Mr> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).list.clone())
            .unwrap_or_default()
    }

    fn available(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| r.read(cx).available)
    }

    fn login(&self, cx: &App) -> Option<String> {
        self.0.upgrade()?.read(cx).login.clone()
    }

    fn members(&self, cx: &App) -> Vec<(String, String)> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).members.clone())
            .unwrap_or_default()
    }

    fn approvals(&self, cx: &App) -> Option<mr::Approvals> {
        self.0.upgrade()?.read(cx).approvals.clone()
    }

    fn threads(&self, cx: &App) -> Vec<Thread> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).threads.clone())
            .unwrap_or_default()
    }

    fn thread(&self, ix: usize, cx: &App) -> Option<Thread> {
        self.0.upgrade()?.read(cx).threads.get(ix).cloned()
    }

    fn drafts(&self, cx: &App) -> Vec<Draft> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).drafts.clone())
            .unwrap_or_default()
    }

    fn draft_place(&self, ix: usize, cx: &App) -> Option<(String, Option<u32>, Option<u32>)> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        rq.draft_place(rq.drafts.get(ix)?)
    }

    fn threads_in(&self, path: &str, cx: &App) -> Vec<(usize, bool, u32)> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).request_threads_in(path))
            .unwrap_or_default()
    }

    fn request_tip(&self, number: u64, cx: &App) -> Option<String> {
        self.0.upgrade()?.read(cx).request_tip(number)
    }

    fn version_id(&self, number: u64, head: git2::Oid, cx: &App) -> Option<u64> {
        let requests = self.0.upgrade()?;
        let (of, ids) = requests.read(cx).version_ids.as_ref()?;
        (*of == number)
            .then(|| ids.iter().find(|(h, _)| *h == head).map(|(_, id)| *id))
            .flatten()
    }

    fn tried(&self, number: u64, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).tried.contains(&number))
    }

    fn count_in(&self, scope: Scope, cx: &App) -> usize {
        self.0.upgrade().map_or(0, |r| {
            let rq = r.read(cx);
            rq.list.iter().filter(|m| rq.in_scope(m, scope)).count()
        })
    }

    fn grid_open(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).reaction_grid.is_some())
    }

    fn merge_card_open(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).merging.is_some())
    }

    fn completion(
        &self,
        text: &str,
        caret: usize,
        closed: Option<usize>,
        cx: &App,
    ) -> Option<(usize, Vec<artoo_ui_kit::complete::Choice>)> {
        self.0.upgrade()?.read(cx).completion(text, caret, closed)
    }

    fn files(&self, number: u64, cx: &App) -> Option<usize> {
        let (of, n) = self.0.upgrade()?.read(cx).files?;
        (of == number).then_some(n)
    }

    fn set_files(&self, files: Option<(u64, usize)>, cx: &mut App) {
        if let Some(requests) = self.0.upgrade() {
            requests.update(cx, |rq, _| rq.files = files);
        }
    }

    fn picked_row(&self, cx: &App) -> Option<u64> {
        self.0.upgrade()?.read(cx).rows.picked
    }

    fn approval_chip(&self, compact: bool, cx: &mut App) -> Option<gpui::AnyElement> {
        let acts = self.acts();
        let chip = self
            .0
            .upgrade()?
            .read(cx)
            .render_approval_chip(compact, acts)?;
        Some(gpui::IntoElement::into_any_element(chip))
    }

    fn merge_control(&self, github: bool, cx: &mut App) -> Option<gpui::AnyElement> {
        let acts = self.acts();
        self.0
            .upgrade()?
            .read(cx)
            .render_merge_control(github, cx.reduce_motion(), acts)
    }

    fn set_repository(
        &self,
        root: Option<std::path::PathBuf>,
        web: Option<artoo_core::git::WebRemote>,
        cx: &mut App,
    ) {
        self.update(cx, |rq, _| (rq.root, rq.web) = (root, web));
    }

    fn reset(&self, cx: &mut App) {
        self.update(cx, |rq, _| {
            let (root, web) = (rq.root.take(), rq.web.take());
            *rq = Requests::default();
            (rq.root, rq.web) = (root, web);
        });
    }

    fn set_token(&self, available: bool, connectable: bool, loading: bool, cx: &mut App) {
        self.update(cx, |rq, _| {
            rq.available = available;
            rq.connectable = connectable;
            rq.loading = loading;
        });
    }

    fn clear_list(&self, cx: &mut App) {
        self.update(cx, |rq, _| {
            rq.list.clear();
            rq.held = None;
            rq.merged_here.clear();
            rq.error = None;
        });
    }

    fn read_list(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.read_list(host, cx));
    }

    fn slot(&self, cx: &App) -> artoo_ui_kit::fresh::Slot {
        self.0
            .upgrade()
            .map_or(artoo_ui_kit::fresh::Slot::Reading, |r| r.read(cx).slot())
    }

    fn held(&self, cx: &App) -> usize {
        self.0
            .upgrade()
            .map_or(0, |r| r.read(cx).held.as_ref().map_or(0, |h| h.count()))
    }

    fn fresh_slot(&self, cx: &App) -> Option<gpui::AnyElement> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        if !crate::freshness::open_view(rq) {
            return None;
        }
        // Current, it says nothing here: the title bar says when it was fetched (Design's list head has none), as
        // the Inbox's; its host away, the band under it does, or the empty list's middle (`reach`).
        if matches!(
            rq.slot(),
            artoo_ui_kit::fresh::Slot::Updated(_)
                | artoo_ui_kit::fresh::Slot::Kept(_)
                | artoo_ui_kit::fresh::Slot::CantReach(_)
                | artoo_ui_kit::fresh::Slot::TokenExpired
                | artoo_ui_kit::fresh::Slot::CantRead
        ) {
            return None;
        }
        let this = self.clone();
        Some(crate::freshness::head_slot(rq, self.acts(), move |cx| {
            this.apply_held(cx);
        }))
    }

    fn fresh_hairline(&self, cx: &App) -> Option<gpui::AnyElement> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        crate::freshness::open_view(rq).then(|| crate::freshness::head_hairline(rq, cx))
    }

    fn first_reading(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| {
            let rq = r.read(cx);
            let reading = crate::freshness::stage(rq, true) == crate::freshness::Stage::Loading;
            crate::freshness::open_view(rq)
                && (reading || rq.fresh.phase(std::time::Instant::now()).content == 0.)
        })
    }

    fn answered(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| {
            let rq = r.read(cx);
            rq.listed_at.is_some() || !rq.list.is_empty()
        })
    }

    fn page_slot(&self, cx: &App) -> Option<gpui::AnyElement> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        rq.current?;
        // Merging, its button says it.
        if rq.merges_now() {
            return None;
        }
        // Current, it says nothing the window's Fetched does not: Design's bar has no slot (round 86). Reading, kept
        // from disk or holding new notes, it stays; out of reach, the band under the bar says it (`reach`).
        if matches!(
            rq.page_slot(),
            artoo_ui_kit::fresh::Slot::Updated(_)
                | artoo_ui_kit::fresh::Slot::CantReach(_)
                | artoo_ui_kit::fresh::Slot::TokenExpired
                | artoo_ui_kit::fresh::Slot::CantRead
        ) {
            return None;
        }
        let this = self.0.clone();
        Some(crate::pagefresh::head_slot(rq, self.acts(), move |cx| {
            let _ = this.update(cx, |rq, cx| {
                rq.show_new_notes();
                cx.notify();
            });
        }))
    }

    fn page_hairline(&self, cx: &App) -> Option<gpui::AnyElement> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        rq.current?;
        Some(crate::pagefresh::head_hairline(rq, cx))
    }

    fn page_first_reading(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| {
            let rq = r.read(cx);
            rq.current.is_some() && rq.page.read_at.is_none() && rq.page.reading
        })
    }

    fn merged_on_page(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).merged_on_page())
    }

    fn force_page_fresh(&self, state: &str, cx: &mut App) {
        self.update(cx, |rq, cx| {
            rq.force_page_fresh(state);
            cx.notify();
        });
    }

    fn inbox_slot(&self, retry: Rc<dyn Fn(&mut App)>, cx: &App) -> Option<gpui::AnyElement> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        if !rq.available {
            return None;
        }
        let notices = self.notices()?;
        let n = notices.read(cx);
        let waiting = n.waiting_new().filter(|n| n.listed(cx)).count();
        let slot = n.slot(waiting, rq.error.is_some(), rq.refused);
        // Current, it says nothing here: the title bar says when it was fetched (Design round 73 A1's head has none).
        // Its host away, the band under it says so, or the empty list's middle (`reach`).
        if matches!(
            slot,
            artoo_ui_kit::fresh::Slot::Updated(_)
                | artoo_ui_kit::fresh::Slot::Kept(_)
                | artoo_ui_kit::fresh::Slot::CantReach(_)
                | artoo_ui_kit::fresh::Slot::TokenExpired
                | artoo_ui_kit::fresh::Slot::CantRead
        ) {
            return None;
        }
        let (acts, into) = (self.acts(), notices.downgrade());
        Some(
            n.current
                .clock
                .slot_element("inbox-fresh", slot, move |action, cx| match action {
                    SlotAction::ShowHeld => {
                        let _ = into.update(cx, |n, cx| {
                            n.apply_held();
                            cx.notify();
                        });
                    }
                    SlotAction::Retry => retry(cx),
                    SlotAction::Reconnect => acts(Act::RenewToken, cx),
                }),
        )
    }

    fn inbox_hairline(&self, cx: &App) -> Option<gpui::AnyElement> {
        let n = self.notices()?;
        Some(
            n.read(cx)
                .current
                .clock
                .hairline_element("inbox-hairline", cx),
        )
    }

    fn inbox_counted(&self, cx: &App) -> bool {
        let available = self.0.upgrade().is_some_and(|r| r.read(cx).available);
        !available
            || self.notices().is_some_and(|n| {
                let n = n.read(cx);
                n.loaded || !n.list.is_empty()
            })
    }

    fn inbox_first_reading(&self, cx: &App) -> bool {
        let available = self.0.upgrade().is_some_and(|r| r.read(cx).available);
        available
            && self.notices().is_some_and(|n| {
                let n = n.read(cx);
                !n.loaded && !n.failed && n.list.is_empty()
            })
    }

    fn watch_inbox(&self, on: bool, cx: &mut App) {
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, cx| {
                if n.watch(on) {
                    cx.notify();
                }
            });
        }
    }

    fn apply_inbox_held(&self, cx: &mut App) {
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, cx| {
                if n.apply_held() {
                    cx.notify();
                }
            });
        }
    }

    fn force_inbox_fresh(&self, state: &str, cx: &mut App) {
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, cx| {
                n.force_fresh(state);
                cx.notify();
            });
        }
    }

    fn force_fresh(&self, state: &str, cx: &mut App) {
        self.update(cx, |rq, cx| {
            rq.force_fresh(state);
            cx.notify();
        });
    }

    fn apply_held(&self, cx: &mut App) -> bool {
        let waited = self.held(cx) > 0;
        self.with_host(cx, |rq, host, cx| rq.apply_held(host, cx));
        waited
    }

    fn set_view(&self, state: mr::MrState, cx: &mut App) {
        let reads = self.update(cx, |rq, _| {
            rq.view = state;
            rq.every = false;
            rq.rows.picked = None;
            if state == mr::MrState::Opened || rq.past.of == state {
                return false;
            }
            // Every scope's first page at once: the chips count them all.
            rq.past = Past::unread(state);
            true
        });
        if reads == Some(true) {
            for scope in [Scope::All, Scope::ReviewMe, Scope::Mine] {
                self.load_past_page(scope, cx);
            }
        }
    }

    fn every_state(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| r.read(cx).every)
    }

    fn set_every_state(&self, cx: &mut App) {
        self.update(cx, |rq, _| {
            rq.view = mr::MrState::Merged;
            rq.every = true;
            rq.rows.picked = None;
            if rq.past.of != mr::MrState::Merged {
                rq.past = Past::unread(mr::MrState::Merged);
            }
            if rq.closed.of != mr::MrState::Closed {
                rq.closed = Past::unread(mr::MrState::Closed);
            }
        });
        for scope in [Scope::All, Scope::ReviewMe, Scope::Mine] {
            self.load_past_page(scope, cx);
        }
    }

    fn state_count(&self, state: mr::MrState, cx: &App) -> Option<usize> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        if state == mr::MrState::Opened {
            return Some(rq.list.iter().filter(|m| rq.in_scope(m, rq.scope)).count());
        }
        let past = [&rq.past, &rq.closed].into_iter().find(|p| p.of == state)?;
        let pages = past.of_scope(rq.scope);
        pages
            .total
            .map(|n| n as usize)
            .or_else(|| (!pages.more && !pages.loading).then_some(pages.list.len()))
    }

    fn scope(&self, cx: &App) -> Scope {
        self.0
            .upgrade()
            .map(|r| r.read(cx).scope)
            .unwrap_or_default()
    }

    fn load_past_page(&self, scope: Scope, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.load_past_page(scope, host, cx));
    }

    fn retry_past_page(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.retry_past_page(host, cx));
    }

    fn read_left(&self, numbers: Vec<u64>, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.read_left(numbers, host, cx));
    }

    fn reload_threads(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.reload_threads(host, cx));
    }

    fn read_open(&self, number: u64, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.read_open(number, host, cx));
    }

    fn load_versions(&self, number: u64, cx: &mut App) {
        self.update(cx, |rq, _| {
            rq.versions = None;
            rq.host = None;
        });
        self.with_host(cx, |rq, host, cx| {
            if let Some(root) = rq.root.clone() {
                rq.load_versions(number, host, root, cx);
            }
        });
    }

    fn compute_histories(&self, cx: &mut App) {
        self.update(cx, |rq, cx| {
            if let Some(root) = rq.root.clone() {
                rq.compute_histories(root, cx);
            }
        });
    }

    fn load_awards(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.load_awards(host, cx));
    }

    fn toggle_reaction(&self, note: u64, name: &str, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.toggle_reaction(note, name, host, cx));
    }

    fn read_preview(&self, request: &Mr, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| {
            if let Some(root) = rq.root.clone() {
                rq.read_preview(request, host, root, cx);
            }
        });
    }

    fn reload_merge(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.reload_merge(host, cx));
    }

    fn run_merge(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.run_merge(host, cx));
    }

    fn rebase(&self, skip_ci: bool, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| rq.run_rebase(host, skip_ci, cx));
    }

    fn rebase_skips_ci(&self, cx: &App) -> bool {
        (self.0.upgrade()).is_some_and(|rq| rq.read(cx).rows.skip_ci)
    }

    fn cancel_auto_merge(&self, cx: &mut App) {
        self.with_host(cx, |rq, host, cx| {
            rq.merge_call(
                "Cancelling…",
                host,
                |host, iid, node| host.cancel_auto_merge(iid, node),
                cx,
            )
        });
    }

    fn merged(&self, number: u64, merge: &mr::Merge, github: bool, cx: &mut App) -> Option<String> {
        self.update(cx, |rq, _| {
            let here = rq.current == Some(number);
            let reference = crate::merging::reference(number, github);
            if merge.when_pipeline_succeeds {
                if let Some(host) = rq.merge.as_mut().filter(|_| here) {
                    host.auto_set = true;
                }
                if here {
                    rq.page.reading = false;
                    rq.page.fresh.end(std::time::Instant::now());
                }
                return Some(format!("{reference} merges when the pipeline succeeds"));
            }
            let deletes = here && rq.merge.as_ref().is_some_and(|h| h.deletes_itself);
            let said = rq.find(number).map(|m| {
                let deleted = match merge.delete_branch || deletes {
                    true => format!(" · {} deleted", m.source),
                    false => String::new(),
                };
                format!("{reference} merged into {}{deleted}", m.target)
            });
            rq.merged_here_now(number);
            said
        })
        .flatten()
    }

    fn open_merge_card(&self, when: bool, github: bool, cx: &mut App) -> bool {
        self.update(cx, |rq, _| rq.open_merge_card(when, github))
            .unwrap_or(false)
    }

    fn merge_key(&self, event: &gpui::KeyDownEvent, cx: &mut App) -> bool {
        self.update(cx, |rq, cx| rq.merge_key(event, cx))
            .unwrap_or(false)
    }

    fn drop_merge(&self, cx: &mut App) {
        self.update(cx, |rq, _| {
            rq.merging = None;
            rq.merge = None;
        });
    }

    fn merge_stand(&self, cx: &App) -> Option<artoo_requests_api::Stand> {
        self.0.upgrade()?.read(cx).merge_stand()
    }

    fn pipeline_url(&self, cx: &App) -> Option<String> {
        Some(self.0.upgrade()?.read(cx).pipeline.as_ref()?.url.clone())
    }

    fn merge_card(
        &self,
        look: artoo_requests_api::CardLook,
        cx: &mut App,
    ) -> Option<gpui::AnyElement> {
        let acts = self.acts();
        self.update(cx, |rq, cx| {
            rq.render_merge_card(look, acts, cx)
                .map(gpui::IntoElement::into_any_element)
        })
        .flatten()
    }

    fn description_place(&self, number: u64, k: u32, cx: &App) -> Option<String> {
        self.0.upgrade()?.read(cx).description_place(number, k)
    }

    fn merges_now(&self, cx: &App) -> bool {
        (self.0.upgrade()).is_some_and(|r| r.read(cx).merges_now())
    }

    fn your_draft(&self, cx: &App) -> bool {
        (self.0.upgrade()).is_some_and(|r| r.read(cx).your_draft())
    }

    fn overview_end(&self, cx: &App) {
        if let Some(requests) = self.0.upgrade() {
            requests.read(cx).page.scroll.scroll_to_bottom();
        }
    }

    fn edit(&self, number: u64, edits: Edits, done: Answered, cx: &mut App) -> bool {
        let mut sent = false;
        self.with_host(cx, |_, host, cx| {
            sent = true;
            cx.spawn(async move |this, cx| {
                let saved = edits.clone();
                let result = (cx.background_executor())
                    .spawn(async move { host.edit_request(number, &saved) })
                    .await;
                let answer = this.update(cx, |rq, cx| {
                    cx.notify();
                    match result {
                        Ok(title) => {
                            rq.edited(number, &edits, title);
                            Ok(())
                        }
                        Err(e) => Err(Some(format!("{e:#}"))),
                    }
                });
                if let Ok(answer) = answer {
                    cx.update(|cx| done(answer, cx));
                }
            })
            .detach();
        });
        sent
    }

    fn editable(&self, number: u64, cx: &App) -> Option<Editable> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        let m = rq.find(number).filter(|_| rq.current == Some(number))?;
        let details = rq.details.as_ref()?;
        Some(Editable {
            title: m.title.clone(),
            description: rq.description_of(m).to_owned(),
            draft: m.draft,
            can: details.can_edit && m.state == artoo_hosts_api::MrState::Opened,
            reviewers: (m.reviewers.iter())
                .map(|login| {
                    let name = m.reviewer_name(login).map(str::to_owned).or_else(|| {
                        (rq.members.iter())
                            .find(|(l, _)| l == login)
                            .map(|(_, name)| name.clone())
                    });
                    (login.clone(), name.unwrap_or_default())
                })
                .collect(),
            labels: details.labels.clone(),
            milestone: details.milestone.as_ref().map(|(title, _)| title.clone()),
            target: m.target.clone(),
        })
    }

    fn open_grid(&self, note: u64, cx: &mut App) {
        self.update(cx, |rq, _| rq.open_reaction_grid(note));
    }

    fn close_grid(&self, cx: &mut App) {
        self.update(cx, |rq, _| rq.close_reaction_grid());
    }

    fn grid_note(&self, cx: &App) -> Option<u64> {
        self.0.upgrade()?.read(cx).grid_note()
    }

    fn reaction_key(
        &self,
        event: &gpui::KeyDownEvent,
        github: bool,
        cx: &mut App,
    ) -> Option<artoo_requests_api::GridKey> {
        self.update(cx, |rq, cx| rq.reaction_key(event, github, cx))
            .flatten()
    }

    fn submit_create(&self, cx: &mut App) -> Option<u64> {
        let requests = self.0.upgrade()?;
        let host = requests.read(cx).host(cx)?;
        requests.update(cx, |rq, cx| rq.submit_create(host, cx))
    }

    fn send(&self, number: u64, change: Change, answered: Answered, cx: &mut App) -> bool {
        let notices = self.notices();
        let mut sent = false;
        self.with_host(cx, |rq, host, cx| {
            sent = true;
            // One the host had not taken: sent again, written again, or let go here.
            let Some(change) = rq.over_unsent(change) else {
                return;
            };
            let words = crate::unsent::Words::of(&change);
            let (ops, work) = rq.ops_of(number, change);
            rq.send_ops(number, (ops, work, words), host, notices, answered, cx);
        });
        sent
    }

    fn submit(&self, answered: Answered, cx: &mut App) -> bool {
        let notices = self.notices();
        let mut sent = false;
        self.with_host(cx, |rq, host, cx| {
            let Some(crate::submit::Submission {
                iid,
                ops,
                work,
                card,
            }) = rq.submission(cx)
            else {
                return;
            };
            // Refused, the card comes back saying why, unless another is open or another request shows.
            let this = cx.weak_entity();
            let answered: Answered = Box::new(move |result, cx| {
                let result = match result {
                    Err(Some(why)) => {
                        let back = this.update(cx, |rq, cx| {
                            cx.notify();
                            rq.submit_refused(iid, card, why.clone())
                        });
                        Err((!back.unwrap_or(false)).then_some(why))
                    }
                    other => other,
                };
                answered(result, cx);
            });
            rq.send_ops(iid, (ops, work, None), host, notices, answered, cx);
            sent = true;
        });
        sent
    }

    fn show_waiting(&self, number: u64, me: &str, cx: &mut App) -> Option<Moved> {
        let requests = self.0.upgrade()?;
        let login = requests.read(cx).login.clone().unwrap_or_default();
        let me = (me, login.as_str());
        let moved = requests.update(cx, |rq, _| rq.show_waiting(number, me));
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, cx| n.show(number, &requests.read(cx).waiting, me));
        }
        moved
    }

    fn settle_waiting(&self, cx: &mut App) {
        let notices = self.notices();
        self.update(cx, |rq, cx| rq.settle_waiting(notices.as_ref(), cx));
    }

    fn is_temp(&self, id: u64) -> bool {
        crate::waiting::is_temp(id)
    }

    fn is_temp_thread(&self, id: &str) -> bool {
        crate::waiting::is_temp_thread(id)
    }

    fn is_unsent(&self, id: u64, cx: &App) -> bool {
        (self.0.upgrade()).is_some_and(|rq| rq.read(cx).unsent(id).is_some())
    }

    fn read_notices(&self, me: &str, cx: &mut App) {
        if let Some(notices) = self.notices() {
            let me = me.to_owned();
            self.update(cx, |rq, cx| rq.read_notices(notices, me, cx));
        }
    }

    fn refresh_notices(&self, me: &str, cx: &mut App) {
        let Some(notices) = self.notices() else {
            return;
        };
        // Before a first read there is nothing to refresh: read it all. After it, the to-dos alone.
        if notices.read(cx).loaded {
            self.update(cx, |rq, cx| rq.read_todos(notices, cx));
        } else {
            self.read_notices(me, cx);
        }
    }

    fn open_notice(&self, ix: usize, cx: &mut App) -> Option<(u64, Option<u64>)> {
        let notices = self.notices()?;
        let (n, was_unread) = notices.update(cx, |n, _| n.open(ix))?;
        if was_unread {
            self.update(cx, |rq, cx| {
                rq.mark_notice_read_on_host(notices, n.clone(), cx)
            });
        }
        Some((n.iid, n.note))
    }

    fn dismiss_notice(&self, ix: usize, cx: &mut App) -> Option<artoo_requests_api::Dismissed> {
        let notices = self.notices()?;
        self.update(cx, |rq, cx| rq.dismiss_notice(notices, ix, cx))
            .flatten()
    }

    fn dismiss_part(
        &self,
        key: String,
        says: String,
        about: String,
        cx: &mut App,
    ) -> Option<artoo_requests_api::Dismissed> {
        let row = crate::parts_done::DonePart {
            key: key.clone(),
            says,
            about: about.clone(),
            done: artoo_core::clock::now(),
        };
        crate::parts_done::done(row, cx);
        Some(artoo_requests_api::Dismissed {
            about,
            undo: Rc::new(move |cx| crate::parts_done::undone(&key, artoo_core::clock::now(), cx)),
        })
    }

    fn snooze_row(
        &self,
        row: InboxRow,
        answers: artoo_requests_api::Answers,
        until: i64,
        cx: &mut App,
    ) -> Option<artoo_requests_api::Dismissed> {
        let notices = self.notices()?;
        let (key, about) = self.row_said(row, answers, cx)?;
        notices.update(cx, |n, cx| {
            n.mark_unread(&key);
            cx.notify();
        });
        crate::snoozed::snooze(key.clone(), until, cx);
        Some(artoo_requests_api::Dismissed {
            about,
            undo: Rc::new(move |cx| crate::snoozed::wake(&key, cx)),
        })
    }

    fn read_rows(&self, rows: &[InboxRow], answers: artoo_requests_api::Answers, cx: &mut App) {
        let keys: Vec<String> = (rows.iter())
            .filter_map(|&row| self.row_said(row, answers, cx))
            .map(|(key, _)| key)
            .collect();
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, cx| {
                for key in keys {
                    n.mark_read(key);
                }
                cx.notify();
            });
        }
    }

    fn snooze_choices(&self) -> Vec<(&'static str, i64)> {
        crate::snoozed::choices(artoo_ui_kit::format::now()).to_vec()
    }

    fn read_all_notices(&self, others: Vec<String>, cx: &mut App) {
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, _| n.read_all(others));
        }
    }

    fn mark_read(&self, key: String, cx: &mut App) {
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, _| n.mark_read(key));
        }
    }

    fn mark_unread(&self, key: String, cx: &mut App) {
        if let Some(notices) = self.notices() {
            notices.update(cx, |n, cx| {
                n.mark_unread(&key);
                cx.notify();
            });
        }
    }

    fn notice_key(&self, ix: usize, cx: &App) -> Option<String> {
        self.read_notices_with(cx, |n| n.list.get(ix).map(|n| n.key.clone()))?
    }

    fn notice_says(&self, ix: usize, cx: &App) -> Option<String> {
        self.read_notices_with(cx, |n| {
            let n = n.list.get(ix)?;
            let said = n.text.lines().next().unwrap_or_default().trim();
            let who = format!("{} {}", n.who, n.kind.verb());
            let about = format!("{} · !{} {}", who.trim(), n.iid, n.title);
            Some(match said.is_empty() {
                true => about,
                false => format!("{about}: {said}"),
            })
        })?
    }

    fn notice_note(&self, ix: usize, note: u64, cx: &App) -> Option<(String, Option<String>)> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        let (iid, body, on_code) = self.read_notices_with(cx, |n| {
            let notice = n.list.get(ix)?;
            let t = n.thread_of(notice.iid, notice.note?)?;
            let body = t.notes.iter().find(|x| x.id == note)?.body.clone();
            Some((notice.iid, body, t.path.is_some()))
        })??;
        let link = rq.web.as_ref().map(|web| {
            let page = rq
                .find(iid)
                .map_or_else(|| web.request(iid), |m| m.url.clone());
            artoo_requests_api::comment_link(&page, note, web.github, on_code)
        });
        Some((body, link))
    }

    fn notice_link(&self, ix: usize, cx: &App) -> Option<String> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        let web = rq.web.as_ref()?;
        let (iid, note, on_code) = self.read_notices_with(cx, |n| {
            let notice = n.list.get(ix)?;
            let note = notice.note?;
            let on_code = n
                .thread_of(notice.iid, note)
                .is_some_and(|t| t.path.is_some());
            Some((notice.iid, note, on_code))
        })??;
        let page = rq
            .find(iid)
            .map_or_else(|| web.request(iid), |m| m.url.clone());
        Some(artoo_requests_api::comment_link(
            &page, note, web.github, on_code,
        ))
    }

    fn notice_by_key(&self, key: &str, cx: &App) -> Option<usize> {
        self.read_notices_with(cx, |n| n.list.iter().position(|n| n.key == key))?
    }

    fn notice_request(&self, ix: usize, cx: &App) -> Option<u64> {
        self.read_notices_with(cx, |n| n.list.get(ix).map(|n| n.iid))?
    }

    fn selected_notice(&self, cx: &App) -> Option<u64> {
        self.read_notices_with(cx, |n| n.list.get(n.at).map(|n| n.iid))?
    }

    fn unread_of(&self, number: u64, cx: &App) -> bool {
        self.read_notices_with(cx, |n| n.unread_of(number, cx))
            .unwrap_or(false)
    }

    fn unread_with(&self, answers: artoo_requests_api::Answers, cx: &App) -> usize {
        let parts = self.parts(cx);
        self.read_notices_with(cx, |n| n.unread_with(answers, &parts, cx))
            .unwrap_or(0)
    }

    fn waiting_threads(&self, number: u64, cx: &App) -> Vec<Thread> {
        let Some(requests) = self.0.upgrade() else {
            return Vec::new();
        };
        let rq = requests.read(cx);
        // The row's threads, as the preview says them; before they are read, the Inbox's.
        if let Some(f) = rq.rows.facts(number) {
            return rq.waiting_for_me(&f.threads).into_iter().cloned().collect();
        }
        self.read_notices_with(cx, |n| {
            rq.waiting_for_me(n.threads_of(number).unwrap_or_default())
                .into_iter()
                .cloned()
                .collect()
        })
        .unwrap_or_default()
    }

    fn inbox_rows(
        &self,
        answers: artoo_requests_api::Answers,
        query: &str,
        cx: &App,
    ) -> Vec<InboxRow> {
        let (Some(view), Some(notices)) = (self.inbox(), self.notices()) else {
            return Vec::new();
        };
        // Done lists the notices done, which no key acts on.
        if view.read(cx).done {
            return Vec::new();
        }
        let parts = self.shown(cx);
        view.read(cx)
            .rows(notices.read(cx), answers, &parts, query, cx)
    }

    fn inbox_current(&self, answers: artoo_requests_api::Answers, cx: &App) -> Option<InboxRow> {
        let parts = self.shown(cx);
        let view = self.inbox()?;
        if view.read(cx).done {
            return None;
        }
        view.read(cx)
            .current(self.notices()?.read(cx), answers, &parts, cx)
    }

    fn inbox_step(
        &self,
        answers: artoo_requests_api::Answers,
        query: &str,
        down: bool,
        cx: &App,
    ) -> Option<InboxRow> {
        let parts = self.shown(cx);
        self.inbox()?
            .read(cx)
            .step(self.notices()?.read(cx), answers, &parts, query, down, cx)
    }

    fn inbox_picks(&self, cx: &App) -> artoo_ui_kit::picks::Picks<InboxRow> {
        self.inbox()
            .map(|v| v.read(cx).picks.clone())
            .unwrap_or_default()
    }

    fn set_inbox_picks(&self, picks: artoo_ui_kit::picks::Picks<InboxRow>, cx: &mut App) {
        if let Some(view) = self.inbox() {
            view.update(cx, |v, cx| {
                v.picks = picks;
                cx.notify();
            });
        }
    }

    fn inbox_pick(&self, row: Option<InboxRow>, cx: &mut App) {
        let (Some(view), Some(notices)) = (self.inbox(), self.notices()) else {
            return;
        };
        // A part's row looked at: read, until its key changes (#196).
        let part = match row {
            Some(InboxRow::Part(id)) => (self.shown(cx).into_iter())
                .find(|r| artoo_shell_api::notices::row_id(&r.key) == id)
                .map(|r| r.key),
            _ => None,
        };
        view.update(cx, |v, cx| {
            notices.update(cx, |n, _| {
                crate::inbox::pick(row, v, n);
                if let Some(key) = part {
                    n.mark_read(key);
                }
            })
        });
    }

    fn read_excerpt(&self, cx: &mut App) {
        let (Some(view), Some(notices)) = (self.inbox(), self.notices()) else {
            return;
        };
        self.update(cx, |rq, cx| rq.read_excerpt(&notices, &view, cx));
    }

    fn set_inbox_filter(&self, filter: InboxFilter, cx: &mut App) {
        if let Some(view) = self.inbox() {
            view.update(cx, |v, _| {
                v.filter = filter;
                v.done = false;
            });
        }
    }

    fn inbox_row_of(
        &self,
        key: &str,
        answers: artoo_requests_api::Answers,
        cx: &App,
    ) -> Option<InboxRow> {
        let parts = self.parts(cx);
        self.read_notices_with(cx, |n| {
            if let Some(ix) = n.list.iter().position(|o| o.key == key) {
                return Some(InboxRow::Notice(ix));
            }
            if let Some(a) = answers.iter().find(|a| a.key == key) {
                return Some(InboxRow::Agent(a.id));
            }
            (parts.iter().find(|r| r.key == key))
                .map(|r| InboxRow::Part(artoo_shell_api::notices::row_id(&r.key)))
        })
        .flatten()
    }

    fn inbox_filter(&self, cx: &App) -> InboxFilter {
        self.inbox()
            .map(|view| view.read(cx).filter)
            .unwrap_or_default()
    }

    fn inbox_filters(&self, on: OnInbox, compact: bool, cx: &App) -> AnyElement {
        let (Some(view), Some(notices)) = (self.inbox(), self.notices()) else {
            return gpui::div().into_any_element();
        };
        let (parts, answers) = (self.shown(cx), self.answers(cx));
        let v = view.read(cx);
        let counts = v.counts(notices.read(cx), &answers, &parts, cx);
        crate::inbox_view::filters(
            &view,
            v.filter,
            &counts,
            (compact, self.inbox_first_reading(cx), v.done),
            &on,
        )
        .into_any_element()
    }

    fn inbox_tools(&self, cx: &App) -> Option<AnyElement> {
        let (view, notices) = (self.inbox()?, self.notices()?);
        let (parts, answers) = (self.shown(cx), self.answers(cx));
        let v = view.read(cx);
        let counts = v.counts(notices.read(cx), &answers, &parts, cx);
        let sources = crate::inbox::sources(self.host_name(cx), &counts, cx);
        Some(
            crate::inbox_view::tools(
                &view,
                v.source_at.clone(),
                v.filter,
                &sources,
                (v.all, v.done),
            )
            .into_any_element(),
        )
    }

    fn inbox_reply_to(&self, cx: &App) -> Option<artoo_requests_api::ReplyTo> {
        self.read_notices_with(cx, crate::inbox::reply_to)?
    }

    fn inbox_reply(&self, cx: &App) -> Option<(u64, Option<String>)> {
        self.inbox()?.read(cx).reply.clone()
    }

    fn set_inbox_reply(&self, reply: Option<(u64, Option<String>)>, cx: &mut App) {
        if let Some(view) = self.inbox() {
            view.update(cx, |v, _| v.reply = reply);
        }
    }

    fn follow(&self, number: Option<u64>, cx: &mut App) {
        let group = number
            .and_then(|n| self.find(n, cx))
            .map(|m| artoo_requests_api::Requests::group_of(self, &m, cx));
        self.update(cx, |rq, _| {
            if number != rq.current {
                rq.forget_open();
            }
            rq.current = number;
            if let Some(iid) = number {
                if rq.walk.as_ref().is_none_or(|(walked, _)| *walked != iid)
                    && let Some(group) = group
                {
                    rq.walk = Some((iid, group));
                }
                rq.mark_opened(iid);
            }
            rq.reading = false;
        });
    }

    fn reading(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| r.read(cx).reading)
    }

    fn fetch_head_once(&self, number: u64, cx: &mut App) -> bool {
        self.update(cx, |rq, _| rq.head_once(number))
            .unwrap_or(false)
    }

    fn fetch_sides_once(&self, number: u64, cx: &mut App) -> bool {
        self.update(cx, |rq, _| rq.sides_once(number))
            .unwrap_or(false)
    }

    fn host_sides(&self, number: u64, cx: &App) -> Option<HostSides> {
        let (iid, sides) = self.0.upgrade()?.read(cx).host?;
        (iid == number).then_some(sides)
    }

    fn shown(&self, filter: &str, cx: &App) -> Vec<Mr> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).shown(filter))
            .unwrap_or_default()
    }

    fn comes_from(&self, name: &str, cx: &App) -> bool {
        (self.0.upgrade()).is_some_and(|rq| rq.read(cx).known().any(|m| m.source == name))
    }

    fn next_request(&self, filter: &str, done: &dyn Fn(&Mr) -> bool, cx: &App) -> Option<Mr> {
        self.0.upgrade()?.read(cx).next_request(filter, done)
    }

    fn group_of(&self, m: &Mr, cx: &App) -> Group {
        self.0
            .upgrade()
            .map_or(Group::Others, |r| r.read(cx).group_of(m))
    }

    fn view(&self, cx: &App) -> mr::MrState {
        self.0
            .upgrade()
            .map(|r| r.read(cx).view)
            .unwrap_or_default()
    }

    fn set_scope(&self, scope: Scope, cx: &mut App) {
        self.update(cx, |rq, cx| {
            rq.scope = scope;
            cx.notify();
        });
    }

    fn scope_count(&self, scope: Scope, filter: &str, cx: &App) -> String {
        let Some(requests) = self.0.upgrade() else {
            return String::new();
        };
        let rq = requests.read(cx);
        let filter = filter.to_lowercase();
        let terms: Vec<&str> = filter.split_whitespace().collect();
        let lets = |m: &&Mr| crate::list::filter_lets(m, &terms);
        if rq.view == mr::MrState::Opened {
            let n = rq
                .list
                .iter()
                .filter(|m| rq.in_scope(m, scope))
                .filter(lets)
                .count();
            return n.to_string();
        }
        // The merged or the closed: as many as the host says, or counted as far as read (#114, #169); filtered,
        // as many of those read as the filter leaves (#191). All states, the open beside both.
        let mut n = 0;
        let mut more = false;
        let lists: Vec<&Past> = match rq.every {
            true => vec![&rq.past, &rq.closed],
            false => vec![&rq.past],
        };
        if rq.every {
            n += (rq.list.iter())
                .filter(|m| rq.in_scope(m, scope))
                .filter(lets)
                .count();
        }
        for past in lists {
            let pages = past.of_scope(scope);
            match pages.total {
                Some(total) if terms.is_empty() => n += total as usize,
                _ => {
                    n += pages.list.iter().filter(lets).count();
                    more |= pages.more;
                }
            }
        }
        format!("{n}{}", if more { "+" } else { "" })
    }

    fn toggle_group(&self, group: Group, cx: &mut App) -> String {
        use crate::group::Band;
        let key = format!("group-{}", group.key());
        self.update(cx, |rq, cx| {
            rq.rows.toggle(group);
            cx.notify();
        });
        key
    }

    fn pick_row(&self, number: Option<u64>, cx: &mut App) {
        self.update(cx, |rq, _| rq.rows.picked = number);
    }

    fn reveal_row(&self, cx: &mut App) {
        if let Some(requests) = self.0.upgrade() {
            requests.read(cx).rows.reveal.set(true);
        }
    }

    fn folds(&self, group: &Group, filtering: bool, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).rows.folds(group, filtering))
    }

    fn display(&self, cx: &App) -> (crate::group::GroupBy, crate::group::SortBy) {
        self.0
            .upgrade()
            .map(|r| r.read(cx).rows.display)
            .unwrap_or_default()
    }

    fn set_display(
        &self,
        group: Option<crate::group::GroupBy>,
        sort: Option<crate::group::SortBy>,
        cx: &mut App,
    ) {
        self.update(cx, |rq, cx| {
            rq.rows.set_display(group, sort);
            cx.notify();
        });
    }

    fn past_display(&self, cx: &App) -> (crate::group::PastGroupBy, crate::group::PastSortBy) {
        self.0
            .upgrade()
            .map(|r| r.read(cx).rows.past_display)
            .unwrap_or_default()
    }

    fn set_past_display(
        &self,
        group: Option<crate::group::PastGroupBy>,
        sort: Option<crate::group::PastSortBy>,
        cx: &mut App,
    ) {
        self.update(cx, |rq, cx| {
            rq.rows.set_past_display(group, sort);
            cx.notify();
        });
    }

    fn row_opened(&self, number: u64, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).rows.opened(number))
    }

    fn load_rows(&self, key: &str, cx: &mut App) {
        self.update(cx, |rq, _| {
            rq.rows.load(key);
            rq.load_kept_list();
        });
    }

    fn render_thread(&self, ix: usize, look: ThreadLook, on: OnThread, cx: &App) -> AnyElement {
        let Some(requests) = self.0.upgrade() else {
            return gpui::div().into_any_element();
        };
        crate::thread::render_thread(&requests, ix, look, self.acts(), on, cx)
    }

    fn render_draft(&self, ix: usize, look: DraftLook, on: OnDraft, cx: &App) -> AnyElement {
        let Some(requests) = self.0.upgrade() else {
            return gpui::div().into_any_element();
        };
        crate::thread::render_draft(requests.read(cx), ix, look, on, cx)
    }

    fn drafts_in(&self, path: &str, cx: &App) -> Vec<(usize, bool, u32)> {
        self.0
            .upgrade()
            .map(|r| r.read(cx).drafts_in(path))
            .unwrap_or_default()
    }

    fn draft_thread(&self, ix: usize, cx: &App) -> Option<usize> {
        let requests = self.0.upgrade()?;
        let rq = requests.read(cx);
        rq.draft_thread(rq.drafts.get(ix)?)
    }

    fn open_submit(&self, approve: bool, cx: &mut App) -> bool {
        self.update(cx, |rq, _| rq.open_submit_card(approve))
            .unwrap_or(false)
    }

    fn close_submit(&self, cx: &mut App) {
        self.update(cx, |rq, cx| rq.close_submit(cx));
    }

    fn submitting(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).submitting.is_some())
    }

    fn submit_key(&self, event: &KeyDownEvent, cx: &mut App) -> bool {
        self.update(cx, |rq, cx| rq.submit_key(event, cx))
            .unwrap_or(false)
    }

    fn submit_card(
        &self,
        look: SubmitLook,
        cx: &mut App,
    ) -> Option<(gpui::Stateful<gpui::Div>, gpui::Div)> {
        let acts = self.acts();
        self.update(cx, |rq, cx| rq.submit_card(look, acts, cx))?
    }

    fn open_create(
        &self,
        branch: &BranchRef,
        drafted: Option<Drafted>,
        cx: &mut App,
    ) -> Option<Pair> {
        let requests = self.0.upgrade()?;
        let host = requests.read(cx).host(cx)?;
        let branches = self.branch_list(cx);
        let here = requests.read(cx).here()?;
        requests.update(cx, |rq, cx| {
            rq.open_create(&here.of(&branches), branch, drafted, host, cx)
        })
    }

    fn use_template(&self, ix: usize, cx: &mut App) {
        self.update(cx, |rq, _| rq.use_template(ix));
    }

    fn open_create_menu(&self, name: &str, cx: &mut App) {
        self.update(cx, |rq, cx| rq.open_create_menu(name, cx));
    }

    fn creating(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|r| r.read(cx).creating.is_some())
    }

    fn create_bar(&self, cx: &App) -> Option<artoo_requests_api::CreateBar> {
        self.0.upgrade()?.read(cx).create_bar()
    }

    fn close_create(&self, cx: &mut App) {
        if let Some(rq) = self.0.upgrade() {
            rq.update(cx, |rq, cx| rq.close_create(cx));
        }
    }

    fn show_create_changes(&self, cx: &mut App) {
        if let Some(rq) = self.0.upgrade() {
            rq.update(cx, |rq, cx| rq.show_create_changes(cx));
        }
    }

    fn set_create_changes(&self, changes: bool, cx: &mut App) {
        if let Some(rq) = self.0.upgrade() {
            rq.update(cx, |rq, cx| rq.set_create_changes(changes, cx));
        }
    }

    fn pick_branch(&self, name: String, source: bool, cx: &mut App) -> Option<Pair> {
        let branches = self.branch_list(cx);
        let here = self.0.upgrade()?.read(cx).here()?;
        self.update(cx, |rq, _| {
            let here = here.of(&branches);
            if source {
                rq.pick_source(&here, name)
            } else {
                rq.pick_target(&here, name)
            }
        })?
    }

    fn step_branch_list(&self, down: bool, cx: &mut App) -> bool {
        let branches = self.branch_list(cx);
        self.update(cx, |rq, cx| {
            let took = rq.step_branch_list(&branches, down);
            if took {
                cx.notify();
            }
            took
        })
        .unwrap_or(false)
    }

    fn start_since(&self, ix: usize, latest: usize, cx: &mut App) -> Option<usize> {
        self.update(cx, |rq, _| {
            let iid = rq.current?;
            let t = rq.threads.get(ix)?;
            let (h, path) = (rq.histories.get(&t.id)?, t.path.clone()?);
            let stops = h.stops(t.new_line.or(t.old_line), latest);
            let last = stops.len().checked_sub(1)?;
            let thread = t.id.clone();
            rq.since = Some(Since {
                iid,
                thread,
                path,
                stops,
            });
            Some(last)
        })?
    }

    fn since(&self, cx: &App) -> Option<Since> {
        self.0.upgrade()?.read(cx).since.clone()
    }

    fn leave_since(&self, cx: &mut App) -> Option<u64> {
        self.update(cx, |rq, _| rq.since.take().map(|s| s.iid))?
    }

    fn on_event(&self, hear: artoo_requests_api::Hears, cx: &mut App) {
        if let Some(requests) = self.0.upgrade() {
            cx.subscribe(&requests, move |_, event: &Event, cx| hear(event, cx))
                .detach();
        }
    }

    fn on_change(&self, hear: Rc<dyn Fn(&mut App)>, cx: &mut App) {
        if let Some(requests) = self.0.upgrade() {
            cx.observe(&requests, move |_, cx| hear(cx)).detach();
        }
    }

    fn line_changed(&self, thread: &str, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|r| {
            r.read(cx)
                .histories
                .get(thread)
                .is_some_and(crate::outdated::LineHistory::changed)
        })
    }
}
