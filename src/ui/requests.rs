//! Merge requests in the branches island: their titles and authors, a click that opens the source
//! branch, and the discussions other people left on one, in the review panel. Read-only; GitLab
//! only (see `crate::mr`).

use super::nav::Page;
use super::{Header, Selection, Workspace};
use crate::git::Repo;
use crate::mr::{self, Mr};
use artoo_branches_api::RequestOf;
use artoo_core::mr::{Sides, sides};
use artoo_hosts_api::connect::{self, Connect, Here};
use artoo_requests_api::Change;
pub(super) use artoo_requests_api::Scope;
use artoo_requests_api::{Act, Acts, Listing};
use artoo_ui_kit::menu::Lead;
use artoo_ui_kit::theme;
use artoo_ui_kit::toast::{Tone, Words};
use gpui::{App, ClickEvent, Context, WeakEntity, div, prelude::*};
use std::rc::Rc;

impl Workspace {
    /// The list shows the merged or the closed requests, or the open ones again (#114).
    pub(super) fn set_request_view(&mut self, state: mr::MrState, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.set_view(state, cx);
        }
        cx.notify();
    }

    /// The page of the scope shown that could not be read, again.
    pub(super) fn retry_past_page(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.retry_past_page(cx);
        }
    }

    /// What became of requests `iids`, gone from the open list or a link's (`Requests::read_left`).
    pub(super) fn read_left(&mut self, iids: Vec<u64>, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.read_left(iids, cx);
        }
    }

    /// Reads the open merge requests of the repository's project, when a token is configured.
    pub(super) fn load_requests(&mut self, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        let Some(remote) = self.web.clone() else {
            return requests.reset(cx);
        };
        let available = super::host_of(&remote, cx).available();
        // The way picked borrows a token not read yet this run (the CLI's, git's): read first.
        if !available && self.connecting().is_some_and(|c| c.to_borrow(&remote)) {
            requests.set_token(available, false, true, cx);
            return self.borrow_token(cx);
        }
        requests.set_token(available, !available, false, cx);
        if !available {
            requests.clear_list(cx);
            // The ways in this computer offers (#142, #156).
            return self.look_for_token(cx);
        }
        self.renew_ssh_token(cx);
        requests.read_list(cx);
    }

    /// The request whose source branch is branch `ix` (`feat/x` and `origin/feat/x` alike), or
    /// whose head it is.
    pub(super) fn request_of_branch(&self, ix: usize, cx: &App) -> Option<Mr> {
        let list = self.branch_list(cx);
        let (iid, _) = self.requests_api()?.of_branch(list.get(ix)?, cx)?;
        self.find_request(iid, cx)
    }

    /// Reads the current request's discussions, pending comments and approvals again
    /// (`Requests::reload_threads`).
    pub(super) fn reload_threads(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.reload_threads(cx);
        }
    }

    /// What the requests tell the tab after a read of their own.
    pub(super) fn requests_event(
        &mut self,
        event: &artoo_requests_api::Event,
        cx: &mut Context<Self>,
    ) {
        use artoo_requests_api::Event;
        match event {
            Event::Listed => {
                if let Some(ix) = self.branch_ix(cx) {
                    self.sync_request(ix, cx);
                }
                self.requests_listed(cx);
                self.follow_pending_link(cx);
                self.load_notices(cx);
                self.keep_refreshing(cx);
            }
            // A link waiting for one goes on.
            Event::Left => self.follow_pending_link(cx),
            Event::Opened { iid, read } => {
                if *read {
                    self.base_taken(*iid, cx);
                    // A link to a comment waits for the discussions; the diff is in by now or
                    // comes later and tries again.
                    let diff_in = self.showing_request(cx);
                    self.resolve_spot(diff_in, cx);
                }
                self.refresh_rows(cx);
            }
            Event::Read(iid) => self.base_taken(*iid, cx),
            Event::Versions(iid) => {
                self.follow_host_sides(*iid, cx);
                self.apply_mr_versions(cx);
                // Two versions of it waited for them (#71).
                self.finish_pending(cx);
                self.compute_histories(cx);
                self.keep_since_read(cx);
            }
            Event::Histories => {
                self.refresh_rows(cx);
                self.open_since_on_arrival(cx);
            }
            Event::Awards => self.refresh_rows(cx),
            Event::Merged { iid, merge } => self.merged(*iid, merge, cx),
            Event::Rebased(iid) => self.rebased(*iid, cx),
            Event::Created { iid, source } => self.created(*iid, source, cx),
            Event::Drafts => {
                if let Some(branches) = self.branches() {
                    branches.read_drafts(cx);
                }
            }
            Event::Create(asked) => self.create_asked(asked.clone(), cx),
            Event::Failed(e) => self.error = Some(e.clone().into()),
            Event::Noticed(news) => self.notices_read(news, cx),
        }
        cx.notify();
    }

    /// Follows the branch selection: a request opened as one (or being opened) whose source
    /// branch is branch `ix` becomes the current one and its discussions are read. A branch opened
    /// in Branches is a branch: no request rides on it (#71).
    pub(super) fn sync_request(&mut self, ix: usize, cx: &mut Context<Self>) {
        let (pending, open) = self
            .branches()
            .map(|b| b.request_sides(cx))
            .unwrap_or_default();
        let iid = (pending.as_ref())
            .or(open.as_ref())
            .map(|r| r.2)
            .filter(|iid| {
                // Its source branch, or a branch at its head (a merged one's, #114).
                self.request_of_branch(ix, cx)
                    .is_some_and(|m| m.iid == *iid)
                    || self
                        .find_request(*iid, cx)
                        .zip(self.branch_list(cx).get(ix))
                        .is_some_and(|(m, b)| {
                            m.state != mr::MrState::Opened && b.tip.to_string() == m.head
                        })
            });
        if iid == self.current_request(cx) && iid.is_none() {
            return;
        }
        if iid != self.current_request(cx) {
            self.draft_at = None;
        }
        let Some(requests) = self.requests_api() else {
            return;
        };
        requests.follow(iid, cx);
        if let Some(iid) = iid {
            requests.read_open(iid, cx);
        }
    }

    /// Request `iid` opened as its page: kept in the history, and loaded unless it is (`load_page`,
    /// which reads it through `select_request`).
    pub(super) fn open_request(&mut self, iid: u64, cx: &mut Context<Self>) {
        self.go_page(super::nav::Page::Request(iid).route(), cx);
    }

    /// Opens merge request `iid`: its branch in the lists and, as the diff, what the branch adds to
    /// its target — the diff the discussions and new comments belong to.
    pub(super) fn select_request(&mut self, iid: u64, cx: &mut Context<Self>) {
        let Some(m) = self.find_request(iid, cx) else {
            return;
        };
        let (source, target) = (m.source.clone(), m.target.clone());
        self.load_request_versions(iid, cx);
        // A merged one's page says whether its branch is gone, as its preview does.
        if let Some(requests) = self
            .requests_api()
            .filter(|_| m.state == mr::MrState::Merged)
        {
            requests.read_preview(&m, cx);
        }
        if let Some(m) = self.find_request(iid, cx) {
            let (label, detail) = (
                artoo_core::emoji::shown(&m.title),
                super::words::number(iid),
            );
            self.remember_place(super::recents::Key::Request(iid), label, detail);
        }
        if let Some(branches) = self.branches() {
            branches.set_pending_request(None, cx);
        }
        // A GitHub pull request from a fork has no branch here; `pr/<n>` is where the hint below
        // fetches its head.
        let github = self.web.as_ref().is_some_and(|w| w.github);
        let of = RequestOf {
            number: iid,
            source: &source,
            target: &target,
            head: &m.head,
            open: m.state == mr::MrState::Opened,
            merged_with: m.merged_with.as_deref(),
            github,
        };
        let found = self.branches().and_then(|b| b.request_branch(&of, cx));
        let Some((src, sides)) = found else {
            // Not here: its head is fetched from the host, once for each push, and then it opens (#114).
            if self
                .requests_api()
                .is_some_and(|r| r.fetch_head_once(iid, cx))
            {
                return self.fetch_request_head(iid, github, cx);
            }
            self.error = Some(
                if github {
                    format!(
                        "#{iid}: its branch {source} is not here (a fork's, or not fetched) — fetch it: git fetch origin pull/{iid}/head:refs/remotes/origin/pr/{iid}"
                    )
                } else {
                    format!(
                        "!{iid}: the branch {source} is not here yet — fetch (Settings → Fetch in the background, or git fetch)."
                    )
                }
                .into(),
            );
            cx.notify();
            return;
        };
        self.error = None;
        // Its page now, before the branch it is read from replaces what is loaded (#71); the version you read is kept
        // once its diff is in (#187).
        self.since_keep = Some(iid);
        self.arrive(super::nav::Page::Request(iid).route(), cx);
        if let Some(sides) = sides
            && let Some(branches) = self.branches()
        {
            branches.set_pending_request(Some(sides), cx);
        }
        self.select_branch(src, None, cx);
    }

    /// Fetches request `iid`'s head (its branch is gone, or a fork's), reads the branches again
    /// and opens it; says why when the fetch fails.
    fn fetch_request_head(&mut self, iid: u64, github: bool, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let head = self
            .find_request(iid, cx)
            .map(|m| m.head.clone())
            .filter(|h| !h.is_empty());
        let news = format!("Fetching {}…", super::words::number(iid));
        self.toast_info(news.clone().into(), cx);
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    crate::git::fetch::fetch_request(&root, iid, github, head.as_deref())?;
                    Repo::open(&root)
                        .and_then(|r| r.branches())
                        .map_err(|e| format!("{e:#}"))
                })
                .await;
            this.update(cx, |this, cx| {
                this.toast_over(&news, cx);
                match read {
                    Ok(list) => {
                        if let Some(branches) = this.branches() {
                            branches.set_list(list, cx);
                        }
                        this.select_request(iid, cx);
                    }
                    Err(e) => {
                        this.error = Some(
                            format!(
                                "{}: its head could not be fetched — {e}",
                                super::words::number(iid)
                            )
                            .into(),
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Leave the merge request (⌘K): closes the request on screen, back to the list (as ⌘W on it does).
    pub(super) fn leave_request(&mut self, cx: &mut Context<Self>) {
        if let Some(iid) = self.current_request(cx) {
            self.close_open(&super::nav::Page::Request(iid).route(), cx);
        }
    }

    /// The request's state goes: what is loaded is its branch, as a branch.
    pub(super) fn drop_request(&mut self, cx: &mut Context<Self>) {
        if let Some(branches) = self.branches() {
            branches.set_open_request(None, cx);
            branches.set_pending_request(None, cx);
        }
        if let Some(ix) = self.branch_ix(cx) {
            self.sync_request(ix, cx);
        }
    }

    /// ⌥↓: the next merge request to review (`next_request`); ⌥↑: the previous one in the list,
    /// reviewed or not (to look again at what was just done).
    pub(super) fn step_request(&mut self, forward: bool, cx: &mut Context<Self>) {
        let shown = self.shown_requests(cx);
        let n = shown.len();
        if n == 0 {
            return;
        }
        let next = if forward {
            self.next_request(cx)
        } else {
            let at = shown
                .iter()
                .position(|m| Some(m.iid) == self.current_request(cx));
            Some(shown[at.map_or(n - 1, |a| (a + n - 1) % n)].clone())
        };
        let Some(next) = next.map(|m| m.iid) else {
            self.error = Some("Every other merge request in the list is viewed, or yours.".into());
            return cx.notify();
        };
        self.rv().close_done(cx);
        self.open_request(next, cx);
    }

    /// The next request to review below the open one (`Requests::next_request`).
    pub(super) fn next_request(&self, cx: &App) -> Option<Mr> {
        let review = self.review_api();
        let done = |m: &Mr| {
            let head = git2::Oid::from_str(&m.head).ok();
            review
                .as_ref()
                .is_some_and(|r| r.request_seen(m.iid, head, cx) == artoo_review_api::Seen::Done)
        };
        self.requests_api()?.next_request(&self.bfilter, &done, cx)
    }

    /// Reads the pushes GitLab kept for request `iid` (`Requests::load_versions`); they become the
    /// versions timeline once the request's diff is open.
    pub(super) fn load_request_versions(&mut self, iid: u64, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.load_versions(iid, cx);
        }
    }

    /// Request `iid` is compared from the base and head its host gives, once they are known
    /// (#145): the sides waiting for its branch to load take them, or the open request is compared
    /// again when its diff would differ. A side that is not here is fetched first, once.
    fn follow_host_sides(&mut self, iid: u64, cx: &mut Context<Self>) {
        let Some(host) = self.requests_api().and_then(|r| r.host_sides(iid, cx)) else {
            return;
        };
        let Some(branches) = self.branches() else {
            return;
        };
        let (pending, open) = branches.request_sides(cx);
        let waiting = pending.as_ref().is_some_and(|p| p.2 == iid);
        let open = if waiting {
            pending
        } else {
            open.filter(|o| o.2 == iid)
        };
        let (Some((base, head, _)), Some(root)) = (open, self.root.clone()) else {
            return;
        };
        let Ok(repo) = Repo::open(&root) else {
            return;
        };
        match sides(&repo, host, (base.1, head.1)) {
            Sides::Same => {}
            Sides::Missing { base, head } => {
                if self
                    .requests_api()
                    .is_some_and(|r| r.fetch_sides_once(iid, cx))
                {
                    self.fetch_request_sides(iid, base, head, cx);
                }
            }
            Sides::Host(b, h) => {
                let (base, head) = ((base.0, b), (head.0, h));
                if waiting {
                    branches.set_pending_request(Some((base, head, iid)), cx);
                    return;
                }
                branches.set_open_request(Some((base.clone(), head.clone(), iid)), cx);
                // The Commits tab is read again; a commit or a run picked in it stays picked.
                branches.show_request_commits(&base, &head, cx);
                let whole = self.request_loaded(iid, cx)
                    || (self.shown_diff(cx).is_none()
                        && self.shown_page() == Some(Page::Request(iid)));
                if self.selection(cx) == Selection::None && whole {
                    self.run_compare(base, head, true, Some(iid), cx);
                }
                cx.notify();
            }
        }
    }

    /// Fetches what request `iid`'s host compares it from and this clone lacks — its target
    /// branch for the base, its head for the head —, then compares it from them; says why when
    /// the fetch fails.
    fn fetch_request_sides(&mut self, iid: u64, base: bool, head: bool, cx: &mut Context<Self>) {
        let (Some(root), Some(m)) = (self.root.clone(), self.find_request(iid, cx)) else {
            return;
        };
        let target = m.target.clone();
        let github = self.web.as_ref().is_some_and(|w| w.github);
        let sha = (self.requests_api())
            .and_then(|r| r.host_sides(iid, cx))
            .and_then(|h| h.1)
            .map(|h| h.to_string());
        let number = super::words::number(iid);
        let news = if base {
            format!("Fetching {target} for {number}…")
        } else {
            format!("Fetching {number}…")
        };
        self.toast_info(news.clone().into(), cx);
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    if base {
                        crate::git::fetch::fetch_branch(&root, &target)?;
                    }
                    if head {
                        crate::git::fetch::fetch_request(&root, iid, github, sha.as_deref())?;
                    }
                    Repo::open(&root)
                        .and_then(|r| r.branches())
                        .map_err(|e| format!("{e:#}"))
                })
                .await;
            this.update(cx, |this, cx| {
                this.toast_over(&news, cx);
                match read {
                    Ok(list) => {
                        if let Some(branches) = this.branches() {
                            branches.set_list(list, cx);
                        }
                        this.follow_host_sides(iid, cx);
                    }
                    Err(e) => {
                        this.error = Some(
                            format!("{number}: what the host compares it from could not be fetched — {e}")
                                .into(),
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Shows GitLab's versions of the open request in the timeline, when there is more than one
    /// (`History::show_request_versions`).
    pub(super) fn apply_mr_versions(&mut self, cx: &mut App) {
        let versions = self.requests_api().and_then(|r| r.versions(cx));
        if let Some(branches) = self.branches() {
            branches.show_request_versions(versions.as_ref(), cx);
        }
    }

    /// Is the whole request whose discussions are loaded on screen, as its page (#71)? Its keys
    /// (`a`, ⇧N, Submit review) act only then, never on one loaded under another page.
    pub(super) fn showing_request(&self, cx: &App) -> bool {
        self.current_request(cx).is_some_and(|iid| {
            self.request_loaded(iid, cx)
                && self.nav.space == super::spaces::REQUESTS
                && self.shown_page() == Some(super::nav::Page::Request(iid))
        })
    }

    /// The current request's own page is on screen, its diff loaded or still being read.
    pub(super) fn on_request_page(&self, cx: &App) -> bool {
        self.current_request(cx).is_some_and(|iid| {
            self.nav.space == super::spaces::REQUESTS
                && self.shown_page() == Some(super::nav::Page::Request(iid))
        })
    }

    /// The diff loaded is the whole of request `iid`, whatever page is on screen.
    pub(super) fn request_loaded(&self, iid: u64, cx: &App) -> bool {
        self.current_request(cx) == Some(iid)
            && matches!(
                self.shown_diff(cx).as_ref().map(|d| &d.header),
                Some(Header::Compare { request: Some(i), .. }) if *i == iid
            )
    }

    /// The discussions on lines of the open file: (index, old side, line).
    pub(super) fn request_threads_here(&self, cx: &App) -> Vec<(usize, bool, u32)> {
        self.current_path(cx)
            .map(|path| {
                self.requests_api()
                    .map(|r| r.threads_in(&path, cx))
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// A discussion of the request, drawn under its line (`artoo_requests::thread`). A click
    /// anywhere gives it the keyboard, so `r` `x` `o` act on it.
    pub(super) fn render_request_thread(
        &self,
        ix: usize,
        indent: f32,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> gpui::AnyElement {
        use artoo_requests_api::{OnThread, ThreadLook};
        // A reply begun on Overview is drawn there alone (#255).
        let replying = self.overview_reply != Some(ix)
            && self.compose_shown().is_some_and(|c| {
                matches!(
                    c.target,
                    super::composer::Target::Reply(i) | super::composer::Target::ThreadNote(i)
                        if i == ix
                )
            });
        let editing = match self.compose.as_ref().map(|c| c.target) {
            Some(super::composer::Target::Edit(
                change @ super::composer::Change::Note { thread, note },
            )) if thread == ix => self
                .edit_box(change, this.clone(), cx)
                .map(|edit_box| (note, edit_box.into_any_element())),
            _ => None,
        };
        let tab = this.clone();
        let card = |name: &str, login: &str| -> super::discussion::Card {
            let card = Rc::new(self.person_card(name, login, tab.clone(), cx));
            Rc::new(move |_, cx| {
                let c = card.clone();
                cx.new(|_| super::hover::PersonCard::clone_of(&c)).into()
            })
        };
        let fold =
            |key: String, moving: &str, open, content| self.folding(key, moving, open, content);
        // The open file's lines, on their new side: what a suggested change replaces (Design round 70, D1).
        let (data, open_path) = (self.diff_data(cx), self.current_path(cx));
        let line_text = |path: &str, line: u32| -> Option<String> {
            let data = data
                .as_ref()
                .filter(|_| open_path.as_deref() == Some(path))?;
            let side = data.side(false);
            (line >= 1 && line <= side.count()).then(|| side.line(line).0.to_owned())
        };
        let look = ThreadLook {
            indent,
            open: self.mr_open(ix, cx),
            focused: self.thread_at == Some(ix),
            target: self.request_target(cx).is_some(),
            latest: self.latest_version(cx),
            selecting: self.selecting(this.clone()),
            rich: self.settings.rich_comments,
            link_base: self.link_base(),
            tight: self.tight(cx),
            editing,
            replying: replying.then(|| self.reply_editor(this.clone(), cx)),
            composing: self.compose.is_some(),
            mine: self.my_note_in(ix, cx),
            hovered: self.hover_note,
            confirm: self.confirm_note,
            github: self.on_github(),
            marks: &self.motion,
            card: &card,
            fold: &fold,
            moving: self.motion.recent(&format!("thread-{ix}")),
            line_text: &line_text,
        };
        let on: OnThread = Rc::new(move |event, cx| {
            this.update(cx, |this, cx| this.thread_event(ix, event, cx))
                .ok();
        });
        match self.requests_api() {
            Some(requests) => requests.render_thread(ix, look, on, cx),
            None => div().into_any_element(),
        }
    }

    /// A click on discussion `ix` (`artoo_requests::thread::ThreadEvent`).
    fn thread_event(
        &mut self,
        ix: usize,
        event: artoo_requests_api::ThreadEvent,
        cx: &mut Context<Self>,
    ) {
        use artoo_requests_api::ThreadEvent;
        match event {
            ThreadEvent::Fold(open) => {
                self.thread_at = Some(ix);
                self.set_thread_open(ix, open, cx)
            }
            ThreadEvent::Pick => {
                if self.thread_at != Some(ix) {
                    self.thread_at = Some(ix);
                    cx.notify();
                }
            }
            ThreadEvent::Hover { note, on } => {
                if on && self.hover_note != Some(note) {
                    self.hover_note = Some(note);
                    cx.notify();
                } else if !on && self.hover_note == Some(note) {
                    self.hover_note = None;
                    cx.notify();
                }
            }
            ThreadEvent::Reply => self.start_reply(ix, cx),
            ThreadEvent::Resolve => self.toggle_resolved(ix, cx),
            ThreadEvent::Edit(note) => {
                self.start_edit(super::composer::Change::Note { thread: ix, note }, cx)
            }
            ThreadEvent::AskDelete(note) => {
                self.confirm_note = Some(note);
                cx.notify()
            }
            ThreadEvent::Delete(note) => self.delete_own_note(ix, note, cx),
            ThreadEvent::Again(note) => self.request_action(Change::Again(note), cx),
            ThreadEvent::KeepNote => {
                self.confirm_note = None;
                cx.notify()
            }
            ThreadEvent::Menu { note, at } => self.note_menu(ix, note, at, cx),
        }
    }

    /// The discussions on lines of the files of this diff, in reading order.
    fn thread_order(&self, cx: &App) -> Vec<usize> {
        let Some(diff) = &self.shown_diff(cx) else {
            return Vec::new();
        };
        let mut order: Vec<(usize, u32, usize)> = self
            .request_threads(cx)
            .iter()
            .enumerate()
            // ⇧N walks the work left: the resolved ones are passed (#199).
            .filter(|(_, t)| !t.resolved)
            .filter_map(|(ix, t)| {
                let file = diff
                    .files
                    .iter()
                    .position(|f| Some(f.path()) == t.path.as_deref())?;
                Some((file, t.new_line.or(t.old_line)?, ix))
            })
            .collect();
        order.sort_unstable();
        order.into_iter().map(|(_, _, ix)| ix).collect()
    }

    /// ⇧n / ⇧p: the next or previous discussion of the request, shown in the diff.
    pub(super) fn step_thread(&mut self, forward: bool, cx: &mut Context<Self>) {
        if !self.showing_request(cx) {
            return;
        }
        let order = self.thread_order(cx);
        if order.is_empty() {
            return;
        }
        let at = self
            .thread_at
            .and_then(|t| order.iter().position(|&ix| ix == t));
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => order.len() - 1,
            (Some(i), true) => (i + 1) % order.len(),
            (Some(i), false) => (i + order.len() - 1) % order.len(),
        };
        let ix = order[next];
        self.thread_at = Some(ix);
        if !self.mr_open(ix, cx) {
            self.set_thread_open(ix, true, cx);
        }
        let t = &self.request_threads(cx)[ix];
        if let Some(path) = t.path.clone() {
            let (line, old) = (t.new_line.or(t.old_line).unwrap_or(1), t.new_line.is_none());
            self.jump_to_line(&path, line, old, cx);
        }
        cx.notify();
    }

    /// The discussion `r` `x` `o` act on: the ringed one (a click or ⇧N gave it the ring) alone (#191). With none
    /// ringed, a key rings the first open one from the top of the view and does nothing else, so a key never acts
    /// on a discussion nothing marks.
    pub(super) fn acting_thread(&mut self, cx: &mut Context<Self>) -> Option<usize> {
        if self.thread_at.is_some() {
            return self.thread_at;
        }
        let top = self.rv().local_top(cx);
        let first = self
            .rv()
            .rows(cx)
            .iter()
            .skip(top)
            .find_map(|row| match row {
                super::rows::Row::Request(ix) if self.mr_open(*ix, cx) => Some(*ix),
                _ => None,
            });
        if first.is_some() {
            self.thread_at = first;
            self.refresh_rows(cx);
            cx.notify();
        }
        None
    }

    pub(super) fn reply_focused(&mut self, cx: &mut Context<Self>) {
        // In the Inbox, r answers the selected notice.
        if self.inbox && self.zone != super::zones::Zone::Tool {
            return self.reply_in_inbox(cx);
        }
        if let Some(ix) = self
            .acting_thread(cx)
            .filter(|_| self.request_target(cx).is_some())
        {
            self.thread_at = Some(ix);
            self.start_reply(ix, cx);
        }
    }

    /// `x`: the ringed discussion resolved (or opened again) at once, said with Undo ⌘Z (#191).
    pub(super) fn resolve_focused(&mut self, cx: &mut Context<Self>) {
        if let Some(ix) = self
            .acting_thread(cx)
            .filter(|_| self.request_target(cx).is_some())
        {
            self.thread_at = Some(ix);
            let said = self.request_thread(ix, cx).map(|t| {
                let place = t.path.as_deref().map(|p| {
                    let name = p.rsplit('/').next().unwrap_or(p);
                    match t.new_line.or(t.old_line) {
                        Some(line) => format!("{name}:{line}"),
                        None => name.to_owned(),
                    }
                });
                // Resolved is a good thing done, its success glyph; the place is the body.
                let (word, tone) = match t.resolved {
                    true => ("Reopened", Tone::Info),
                    false => ("Resolved", Tone::Success),
                };
                let words = Words::new(word).tone(tone);
                match place {
                    Some(place) => words.about(place),
                    None => words,
                }
            });
            self.toggle_resolved(ix, cx);
            if let Some(words) = said {
                let tab = cx.weak_entity();
                let undo = Rc::new(move |cx: &mut App| {
                    tab.update(cx, |this, cx| this.toggle_resolved(ix, cx)).ok();
                });
                self.toasts
                    .update(cx, |t, cx| t.show_with(words, "Undo", undo, cx));
            }
        }
    }

    /// Is discussion `ix` shown open? A resolved one starts folded, as in GitLab.
    pub(super) fn mr_open(&self, ix: usize, cx: &App) -> bool {
        let default = self.request_thread(ix, cx).is_some_and(|t| !t.resolved);
        default != self.toggled_mr.contains(&ix)
    }

    /// Opens or folds discussion `ix`.
    pub(super) fn set_thread_open(&mut self, ix: usize, open: bool, cx: &mut Context<Self>) {
        // Its notes fade in as it opens (#56, 10).
        self.mark_motion(&format!("thread-{ix}"), cx);
        if self.mr_open(ix, cx) != open && !self.toggled_mr.remove(&ix) {
            self.toggled_mr.insert(ix);
        }
        self.refresh_rows(cx);
        cx.notify();
    }

    /// `o`: folds or opens the discussion the keyboard is on.
    pub(super) fn toggle_focused(&mut self, cx: &mut Context<Self>) {
        if let Some(ix) = self.acting_thread(cx) {
            self.thread_at = Some(ix);
            let open = self.mr_open(ix, cx);
            self.set_thread_open(ix, !open, cx);
        }
    }

    /// A pending comment: a dashed frame, only its author sees it until the review is submitted
    /// (`artoo_requests::thread::render_draft`).
    pub(super) fn render_draft(
        &self,
        ix: usize,
        indent: f32,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> gpui::AnyElement {
        use artoo_requests_api::{DraftEvent, DraftLook, OnDraft};
        let Some(id) = self.request_drafts(cx).get(ix).map(|d| d.id) else {
            return div().into_any_element();
        };
        let look = DraftLook {
            indent,
            focused: self.draft_at == Some(ix),
            selecting: self.selecting(this.clone()),
            rich: self.settings.rich_comments,
            link_base: self.link_base(),
            tight: self.tight(cx),
            one: self.sends_one_draft(),
            agent: self.draft_agent(id, cx),
            me: &self.me,
            // Being written again: the editor in place of its text (#200).
            edit: match self.compose.as_ref().map(|c| c.target) {
                Some(super::composer::Target::Edit(change @ super::composer::Change::Draft(d)))
                    if d == id =>
                {
                    self.edit_box(change, this.clone(), cx)
                        .map(|b| b.into_any_element())
                }
                _ => None,
            },
        };
        let on: OnDraft = Rc::new(move |event, cx| {
            this.update(cx, |this, cx| match event {
                DraftEvent::Send => this.send_draft_now(id, cx),
                DraftEvent::Again => this.request_action(Change::Again(id), cx),
                DraftEvent::ToggleRich => this.toggle_rich_comments(cx),
                DraftEvent::Delete => this.discard_draft(id, cx),
                DraftEvent::Edit => this.start_edit(super::composer::Change::Draft(id), cx),
            })
            .ok();
        });
        match self.requests_api() {
            Some(requests) => requests.render_draft(ix, look, on, cx),
            None => div().into_any_element(),
        }
    }

    /// A change to the open request; a refusal says why in the error bar (#139).
    fn request_action(&mut self, change: Change, cx: &mut Context<Self>) {
        if let Some(iid) = self.current_request(cx) {
            self.send_change(iid, change, Self::say_refused, cx);
        }
    }

    /// Whether discussion `ix` stands on a line of the request's diff, or of the versions compared since it: where its
    /// reply is written. A general one has none, nor one whose line went since.
    fn on_a_line(&self, ix: usize, cx: &App) -> bool {
        let Some(path) = self.request_thread(ix, cx).and_then(|t| t.path) else {
            return false;
        };
        let on = |list: Vec<(usize, bool, u32)>| list.iter().any(|(i, ..)| *i == ix);
        on((self.requests_api()).map_or_else(Vec::new, |r| r.threads_in(&path, cx)))
            || on(self.since_thread_in(&path, cx))
    }

    /// Resolves discussion `ix`, or opens it again: it folds, or opens, at once (#139).
    pub(super) fn toggle_resolved(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(t) = self.request_thread(ix, cx) else {
            return;
        };
        if self.is_temp_thread(&t.id) {
            return;
        }
        let (thread, resolved) = (t.id.clone(), !t.resolved);
        let change = Change::Resolve { thread, resolved };
        self.settled(&change, cx);
        self.request_action(change, cx);
    }

    /// A discussion about to be resolved or opened again (`change`) is shown as its new state shows it.
    pub(super) fn settled(&mut self, change: &Change, cx: &mut Context<Self>) {
        let Change::Resolve { thread, .. } = change else {
            return;
        };
        if let Some(ix) = self
            .request_threads(cx)
            .iter()
            .position(|t| &t.id == thread)
        {
            self.mark_motion(&format!("thread-{ix}"), cx);
            self.toggled_mr.remove(&ix);
        }
    }

    /// `a`: approves the open request, or takes one's approval back.
    pub(super) fn toggle_approval(&mut self, cx: &mut Context<Self>) {
        let (Some(iid), Some(a)) = (
            self.current_request(cx),
            self.requests_api().and_then(|r| r.approvals(cx)).clone(),
        ) else {
            return;
        };
        if !self.on_request_changes(cx) {
            return;
        }
        if a.mine {
            self.request_action(Change::Unapprove, cx);
        } else if a.can && !self.request_drafts(cx).is_empty() {
            // Nothing is approved with comments unsent: they go with it (#188).
            self.open_submit_on(true, cx);
        } else if a.can {
            let head = self
                .find_request(iid, cx)
                .map(|m| m.head.clone())
                .unwrap_or_default();
            self.request_action(Change::Approve { head }, cx);
        } else {
            self.error = Some("GitLab does not let you approve this merge request.".into());
            cx.notify();
        }
    }

    /// ⌥N / ⌥P: the next or previous of one's pending comments, across the files of the request.
    pub(super) fn step_draft(&mut self, forward: bool, cx: &mut Context<Self>) {
        if !self.showing_request(cx) {
            return;
        }
        let order = self.draft_order(cx);
        if order.is_empty() {
            return;
        }
        let at = self
            .draft_at
            .and_then(|d| order.iter().position(|&(_, _, ix)| ix == d));
        let n = order.len();
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        let ix = order[next].2;
        self.draft_at = Some(ix);
        // Where it is drawn: a reply under its discussion.
        let place = self.requests_api().and_then(|r| r.draft_place(ix, cx));
        if let Some((path, new, old)) = place {
            self.jump_to_line(&path, new.or(old).unwrap_or(0), old.is_some(), cx);
        }
        cx.notify();
    }

    /// The agent that wrote each pending comment an agent wrote, by its id (#150).
    pub(super) fn draft_agents(&self, cx: &App) -> std::collections::HashMap<u64, String> {
        self.request_drafts(cx)
            .iter()
            .filter_map(|d| Some((d.id, self.draft_agent(d.id, cx)?.to_owned())))
            .collect()
    }

    /// The pending comments on lines of the diff loaded, in its order: (file, line, index).
    pub(super) fn draft_order(&self, cx: &App) -> Vec<(usize, u32, usize)> {
        let Some(diff) = self.shown_diff(cx) else {
            return Vec::new();
        };
        let mut order: Vec<(usize, u32, usize)> = (0..self.request_drafts(cx).len())
            .filter_map(|ix| {
                let (path, new, old) = self.requests_api()?.draft_place(ix, cx)?;
                let file = diff.files.iter().position(|f| f.path() == path)?;
                Some((file, new.or(old).unwrap_or(0), ix))
            })
            .collect();
        order.sort_unstable();
        order
    }

    pub(super) fn discard_draft(&mut self, id: u64, cx: &mut Context<Self>) {
        if !self.is_temp(id) || self.is_unsent(id, cx) {
            self.request_action(Change::DropDraft(id), cx);
        }
    }

    /// A pending comment's right click in Discussions: Send now, Delete (#199).
    fn pending_menu(&mut self, id: u64, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let send = if self.sends_one_draft() {
            Entry::new(
                "Send now",
                Act::new(move |this, _, cx| this.send_draft_now(id, cx)),
            )
            .icon("send")
        } else {
            Entry::off("Send now: GitHub sends it with the review")
        };
        let delete = Entry::new(
            "Delete",
            Act::new(move |this, _, cx| this.discard_draft(id, cx)),
        )
        .danger();
        let place = (self.request_drafts(cx).iter().position(|d| d.id == id))
            .and_then(|ix| self.requests_api()?.draft_place(ix, cx));
        let old = place.as_ref().is_some_and(|(_, new, _)| new.is_none());
        let place = place.and_then(|(path, new, old)| Some((path, new.or(old)?)));
        let place = self.place_entries(place, old);
        self.open_menu(at, vec![place, vec![send], vec![delete]], cx);
    }

    /// From a comment to what it is on (the owner, 2026-12-29): `place`'s line in the diff, on its removed side
    /// (`old`) or not, and the file itself in Code.
    fn place_entries(&self, place: Option<(String, u32)>, old: bool) -> Vec<super::menu::Entry> {
        use super::menu::{Act, Entry};
        let Some((path, line)) = place else {
            return Vec::new();
        };
        let glyph = |name| Lead::Icon(name, theme::muted());
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let file = path.clone();
        let mut out = vec![
            Entry::new(
                format!("Open {name}:{line} in the diff"),
                Act::new(move |this, _, cx| this.jump_to_line(&path, line, old, cx)),
            )
            .lead(glyph("code")),
        ];
        // A line removed is in no file to read.
        if !old {
            out.push(
                Entry::new(
                    "Open the file in Code",
                    Act::new(move |this, _, cx| this.open_cited(file.clone(), line, cx)),
                )
                .lead(glyph("file")),
            );
        }
        out
    }

    /// A note's right click, in the diff or the Discussions window: Reply and Quote reply; its link and words copied,
    /// it on the host; Edit and Delete for one's own (Delete asked on a toast: the host keeps no undo); Resolve.
    fn note_menu(
        &mut self,
        thread: usize,
        note: u64,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        use super::menu::{Act, Entry};
        let Some(t) = self.request_thread(thread, cx) else {
            return;
        };
        let Some(n) = t.notes.iter().find(|n| n.id == note).cloned() else {
            return;
        };
        let glyph = |name| Lead::Icon(name, theme::muted());
        let can_act = self.request_target(cx).is_some() && !self.is_temp(note);
        let own = self.request_login(cx).as_deref() == Some(n.login.as_str());
        let mut talk = Vec::new();
        if can_act {
            let quote = (n.body.lines())
                .map(|l| format!("> {l}"))
                .collect::<Vec<_>>()
                .join("\n");
            talk.push(
                Entry::new(
                    "Reply",
                    Act::new(move |this, _, cx| this.start_reply(thread, cx)),
                )
                .lead(glyph("message")),
            );
            talk.push(
                Entry::new(
                    "Quote reply",
                    Act::new(move |this, _, cx| {
                        this.start_reply(thread, cx);
                        this.insert_into_compose(&format!("{quote}\n\n"));
                        cx.notify();
                    }),
                )
                .lead(glyph("corner-left-up")),
            );
        }
        let link = self
            .current_request(cx)
            .and_then(|iid| self.request_url(iid, cx))
            .map(|page| {
                artoo_requests_api::comment_link(&page, note, self.on_github(), t.path.is_some())
            });
        let mut copy = Vec::new();
        if let Some(link) = &link {
            copy.push(
                Entry::new(
                    "Copy link to comment",
                    Act::copy_said(link.clone(), "Link to the comment".into()),
                )
                .lead(glyph("link")),
            );
        }
        copy.push(
            Entry::new(
                "Copy text",
                Act::copy_said(n.body.clone(), "Comment".into()),
            )
            .lead(glyph("copy")),
        );
        if let Some(link) = link {
            let host = if self.on_github() { "GitHub" } else { "GitLab" };
            copy.push(
                Entry::new(format!("Open in {host}"), Act::open_url(link)).lead(glyph("external")),
            );
        }
        let place = (t.path.clone()).zip(t.new_line.or(t.old_line));
        let place = self.place_entries(place, t.new_line.is_none());
        let mut change = Vec::new();
        if can_act && own {
            change.push(
                Entry::new(
                    "Edit",
                    Act::new(move |this, _, cx| {
                        this.start_edit(super::composer::Change::Note { thread, note }, cx)
                    }),
                )
                .lead(glyph("pencil")),
            );
        }
        if can_act {
            change.push(
                Entry::new(
                    if t.resolved {
                        "Unresolve thread"
                    } else {
                        "Resolve thread"
                    },
                    Act::new(move |this, _, cx| this.toggle_resolved(thread, cx)),
                )
                .lead(glyph("circle-check")),
            );
        }
        if can_act && own {
            change.push(
                Entry::new(
                    "Delete\u{2026}",
                    Act::new(move |this, _, cx| this.ask_delete_note(thread, note, cx)),
                )
                .danger(),
            );
        }
        let groups = [talk, place, copy, change]
            .into_iter()
            .filter(|g| !g.is_empty())
            .collect();
        self.open_menu(at, groups, cx);
    }

    /// Delete from a note's menu: a toast asks, its Delete deleting it on the host (which keeps no undo).
    fn ask_delete_note(&mut self, thread: usize, note: u64, cx: &mut Context<Self>) {
        let host = if self.on_github() { "GitHub" } else { "GitLab" };
        let tab = cx.weak_entity();
        let delete = Rc::new(move |cx: &mut App| {
            tab.update(cx, |this, cx| this.delete_own_note(thread, note, cx))
                .ok();
        });
        self.toasts.update(cx, |t, cx| {
            t.show_with(
                Words::new(format!("Delete your comment on {host}?")),
                "Delete",
                delete,
                cx,
            )
        });
        cx.notify();
    }

    /// ⌘K's Send now: the pending comment ⌥N stands on, else the only one (#199).
    pub(super) fn send_focused_draft(&mut self, cx: &mut Context<Self>) {
        let drafts = self.request_drafts(cx);
        let id = match self.draft_at.and_then(|ix| drafts.get(ix)) {
            Some(d) => Some(d.id),
            None if drafts.len() == 1 => Some(drafts[0].id),
            None => None,
        };
        match id {
            Some(id) => self.send_draft_now(id, cx),
            None => self.toast_info("Step to a pending comment with ⌥N first".into(), cx),
        }
    }

    /// Send this now: pending comment `id` is published alone and becomes a discussion on its
    /// line; the others stay pending. A failure leaves it pending and says why (#138).
    pub(super) fn send_draft_now(&mut self, id: u64, cx: &mut Context<Self>) {
        if !self.is_temp(id) {
            self.request_action(Change::PublishDraft(id), cx);
        }
    }

    /// Whether a pending comment can be sent alone: GitLab publishes one draft, GitHub only the
    /// whole review (#138).
    pub(super) fn sends_one_draft(&self) -> bool {
        self.web.as_ref().is_some_and(|w| !w.github)
    }

    /// Deletes one's own note `note` of discussion number `thread` on GitLab or GitHub.
    fn delete_own_note(&mut self, thread: usize, note: u64, cx: &mut Context<Self>) {
        self.confirm_note = None;
        let Some(thread) = self.request_thread(thread, cx).map(|t| t.id.clone()) else {
            return;
        };
        self.request_action(Change::Delete { thread, note }, cx);
    }

    /// The requests the scope and filter let through, in the order the list shows them
    /// (`Requests::shown`).
    pub(super) fn shown_requests(&self, cx: &App) -> Vec<Mr> {
        self.requests_api()
            .map(|r| r.shown(&self.bfilter, cx))
            .unwrap_or_default()
    }

    /// All · To review · Mine with their counts, in Merge requests' bar, once the token's user is
    /// known (#70, #71).
    /// The tabs for the page bar; the menus go under them, over the list (`list_menus`, Design round 69 A4).
    pub(super) fn request_filters(&self, cx: &mut Context<Self>) -> Option<(gpui::Div, gpui::Div)> {
        let requests = self.requests_api()?;
        let view = requests.view(cx);
        let every = requests.every_state(cx);
        let past = view != mr::MrState::Opened;
        // The merged and the closed: Group: Day and Sort: Merged, their own choices (Design round 87, A1).
        let past_menus = (past && !every).then(|| self.past_menus(view, cx));
        // What the filter leaves, counted (#191).
        let count = |scope: Scope| requests.scope_count(scope, &self.bfilter, cx);
        // A count is a tint during the first read, and left out until it is known: All's once the list is answered,
        // To review's and Mine's once the token's user is too (round 41).
        let reading = requests.first_reading(cx);
        let answered = past || requests.answered(cx);
        let named = self.request_login(cx).is_some();
        let filter = |scope: Scope, id: &'static str, name: &'static str| {
            let known = answered && (named || scope == Scope::All);
            artoo_ui_kit::components::tab(id, requests.scope(cx) == scope)
                .child(name)
                .children((known && !reading).then(|| {
                    div()
                        .text_color(theme::muted())
                        .child(count(scope).to_string())
                }))
                .when(reading, |s| {
                    s.child(artoo_ui_kit::fresh::tint(artoo_ui_kit::px(10.).into(), 10.))
                })
                .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                .tooltip(|_, cx| {
                    cx.new(|_| super::TipOwned("Next tab ⌃⇥ · back ⌃⇧⇥".into()))
                        .into()
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(requests) = this.requests_api() {
                        requests.set_scope(scope, cx);
                    }
                    cx.notify();
                }))
        };
        // Which are listed (#114): the state menu beside the filter, crossing with the tabs.
        // Each menu says what it sets (Design round 69 A4): State: Open, Group: Whose turn, Sort: Updated.
        let word = match every {
            true => "All",
            false => view.word(),
        };
        let states = self
            .list_select("request-state", format!("State: {word}"))
            // Off its default it is lit (Design's `.sel.mq-on`).
            .when(every || past, |s| s.bg(theme::overlay(7)))
            .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                this.open_select(
                    "request-state",
                    e.position(),
                    Rc::new(Self::listed_states),
                    cx,
                );
            }));
        // How the open rows are grouped and ordered (#189); the merged and the closed are newest first.
        use artoo_requests_api::{GroupBy, SortBy};
        const GROUPS: [(GroupBy, &str); 3] = [
            (GroupBy::Turn, "Whose turn"),
            (GroupBy::Author, "Author"),
            (GroupBy::None, "None"),
        ];
        const SORTS: [(SortBy, &str); 3] = [
            (SortBy::Updated, "Updated"),
            (SortBy::Oldest, "Oldest first"),
            (SortBy::Size, "Size"),
        ];
        let (by, sort) = requests.display(cx);
        let group_name = GROUPS
            .iter()
            .find(|(g, _)| *g == by)
            .map_or("", |(_, n)| *n);
        let sort_name = SORTS
            .iter()
            .find(|(o, _)| *o == sort)
            .map_or("", |(_, n)| *n);
        let grouping = self
            .list_select("request-group", format!("Group: {group_name}"))
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                use super::menu::{Act, Entry};
                let live = move |this: &Self, cx: &App| {
                    let (by, _) = this
                        .requests_api()
                        .map(|r| r.display(cx))
                        .unwrap_or_default();
                    let group = GROUPS
                        .into_iter()
                        .map(|(g, name)| {
                            Entry::new(
                                name,
                                Act::new(move |this, _, cx| {
                                    if let Some(requests) = this.requests_api() {
                                        requests.set_display(Some(g), None, cx);
                                    }
                                    cx.notify();
                                }),
                            )
                            .picked(g == by)
                        })
                        .collect();
                    vec![(None, group)]
                };
                this.open_select("request-group", e.position(), Rc::new(live), cx);
            }));
        let sorting = self
            .list_select("request-sort", format!("Sort: {sort_name}"))
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                use super::menu::{Act, Entry};
                let live = move |this: &Self, cx: &App| {
                    let (_, sort) = this
                        .requests_api()
                        .map(|r| r.display(cx))
                        .unwrap_or_default();
                    let order = SORTS
                        .into_iter()
                        .map(|(o, name)| {
                            Entry::new(
                                name,
                                Act::new(move |this, _, cx| {
                                    if let Some(requests) = this.requests_api() {
                                        requests.set_display(None, Some(o), cx);
                                    }
                                    cx.notify();
                                }),
                            )
                            .picked(o == sort)
                        })
                        .collect();
                    vec![(None, order)]
                };
                this.open_select("request-sort", e.position(), Rc::new(live), cx);
            }));
        // The list's second bar (Design round 69 A4, `.lbar2`): 40 tall with its rule, 12 in from the pane's edges.
        let menus = div()
            .flex_none()
            .h(artoo_ui_kit::px(39.))
            .px(artoo_ui_kit::px(12.))
            .flex()
            .items_center()
            .gap(artoo_ui_kit::px(6.))
            .child(states)
            .children((!past).then_some(grouping))
            .children((!past).then_some(sorting))
            .children(past_menus.into_iter().flatten());
        Some((
            artoo_ui_kit::components::tabs()
                .child(filter(Scope::All, "scope-all", "All"))
                .child(filter(Scope::ReviewMe, "scope-review", "To review"))
                .child(filter(Scope::Mine, "scope-mine", "Mine")),
            menus,
        ))
    }

    /// One of the list's selects; where it is drawn is kept, its menu opening under it.
    fn list_select(&self, id: &'static str, value: String) -> gpui::Stateful<gpui::Div> {
        artoo_ui_kit::components::select(id, value)
            .relative()
            .child(self.placed.mark(id))
    }

    /// State ▾: each state and every one, with how many as far as it is known.
    fn listed_states(&self, cx: &App) -> super::menu::Titled {
        use super::menu::{Act, Entry};
        let Some(requests) = self.requests_api() else {
            return Vec::new();
        };
        let (view, every) = (requests.view(cx), requests.every_state(cx));
        let listed = [
            mr::MrState::Opened,
            mr::MrState::Merged,
            mr::MrState::Closed,
        ]
        .into_iter()
        .map(|s| {
            // Each state by its glyph in its colour (Design round 87, A1).
            let lead = match s {
                mr::MrState::Opened => Lead::Dot(theme::added()),
                mr::MrState::Merged => Lead::Icon("merge", theme::area(theme::Area::Requests)),
                mr::MrState::Closed => Lead::Icon("x", theme::quiet_on_card()),
            };
            let entry = Entry::new(
                s.word(),
                Act::new(move |this, _, cx| this.set_request_view(s, cx)),
            )
            .lead(lead)
            .picked(!every && s == view);
            // How many, as far as it is known without asking.
            match requests.state_count(s, cx) {
                Some(n) => entry.quiet(n.to_string()),
                None => entry,
            }
        })
        .collect();
        // Every state, how many in all when each is known.
        let total = [
            mr::MrState::Opened,
            mr::MrState::Merged,
            mr::MrState::Closed,
        ]
        .into_iter()
        .map(|s| requests.state_count(s, cx))
        .sum::<Option<usize>>();
        let all = Entry::new(
            "Every state",
            Act::new(|this, _, cx| {
                if let Some(requests) = this.requests_api() {
                    requests.set_every_state(cx);
                }
                cx.notify();
            }),
        )
        .lead(Lead::Icon("layers", theme::muted()))
        .picked(every);
        let all = match total {
            Some(n) => all.quiet(n.to_string()),
            None => all,
        };
        vec![(None, listed), (None, vec![all])]
    }

    /// The menu of select `id`, its values `picked`: under it, 200 wide (Design's `.mq-menu`), open while they are picked.
    fn open_select(
        &mut self,
        id: &'static str,
        at: gpui::Point<gpui::Pixels>,
        live: super::menu::Live,
        cx: &mut Context<Self>,
    ) {
        let at = self.placed.under(id).unwrap_or(at);
        self.open_live(at, 200., live, cx);
    }

    /// The merged or closed list's Group (Day, Author, None) and Sort (Merged or Closed, Updated) menus.
    fn past_menus(
        &self,
        view: mr::MrState,
        cx: &mut Context<Self>,
    ) -> [gpui::Stateful<gpui::Div>; 2] {
        use artoo_requests_api::{PastGroupBy, PastSortBy};
        const GROUPS: [(PastGroupBy, &str); 3] = [
            (PastGroupBy::Day, "Day"),
            (PastGroupBy::Author, "Author"),
            (PastGroupBy::None, "None"),
        ];
        let done = match view {
            mr::MrState::Closed => "Closed",
            _ => "Merged",
        };
        let sorts = [(PastSortBy::Done, done), (PastSortBy::Updated, "Updated")];
        let (by, sort) =
            (self.requests_api()).map_or_else(Default::default, |r| r.past_display(cx));
        let name_of = |g| GROUPS.iter().find(|(x, _)| *x == g).map_or("", |(_, n)| *n);
        let sort_of = |o| sorts.iter().find(|(x, _)| *x == o).map_or("", |(_, n)| *n);
        let grouping = self
            .list_select("request-past-group", format!("Group: {}", name_of(by)))
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                use super::menu::{Act, Entry};
                let live = move |this: &Self, cx: &App| {
                    let (by, _) = this
                        .requests_api()
                        .map(|r| r.past_display(cx))
                        .unwrap_or_default();
                    let group = (GROUPS.into_iter())
                        .map(|(g, name)| {
                            Entry::new(
                                name,
                                Act::new(move |this, _, cx| {
                                    if let Some(requests) = this.requests_api() {
                                        requests.set_past_display(Some(g), None, cx);
                                    }
                                    cx.notify();
                                }),
                            )
                            .picked(g == by)
                        })
                        .collect();
                    vec![(None, group)]
                };
                this.open_select("request-past-group", e.position(), Rc::new(live), cx);
            }));
        let sorting = self
            .list_select("request-past-sort", format!("Sort: {}", sort_of(sort)))
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                use super::menu::{Act, Entry};
                let live = move |this: &Self, cx: &App| {
                    let (_, sort) = this
                        .requests_api()
                        .map(|r| r.past_display(cx))
                        .unwrap_or_default();
                    let order = (sorts.into_iter())
                        .map(|(o, name)| {
                            Entry::new(
                                name,
                                Act::new(move |this, _, cx| {
                                    if let Some(requests) = this.requests_api() {
                                        requests.set_past_display(None, Some(o), cx);
                                    }
                                    cx.notify();
                                }),
                            )
                            .picked(o == sort)
                        })
                        .collect();
                    vec![(None, order)]
                };
                this.open_select("request-past-sort", e.position(), Rc::new(live), cx);
            }));
        [grouping, sorting]
    }

    /// Merge requests' first run, a project without a token (#72): the ways in, centred in the
    /// content (#156), hosts' connect panel.
    pub(super) fn render_connect(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        match self.connecting() {
            Some(connecting) => connecting.panel(self.here(cx), cx),
            None => div().into_any_element(),
        }
    }

    /// The connect panel of the tab's host (`artoo_hosts_api::connect`), hosts'.
    pub(super) fn connecting(&self) -> Option<Rc<dyn Connect>> {
        self.services.get()
    }

    /// Where the tab is, as the connect panel is handed it.
    pub(super) fn here(&self, cx: &App) -> Here {
        Here {
            root: self.root.clone(),
            web: self.web.clone(),
            typing: self.has_keyboard(super::typing::Input::Part(connect::INPUT), cx),
        }
    }

    /// The connect panel asked once the update under way is over, with where the tab is then: a project
    /// opening reads its requests before the tab holds its root.
    fn ask_connecting(
        &self,
        ask: impl FnOnce(&dyn Connect, Here, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(connecting) = self.connecting() else {
            return;
        };
        let tab = cx.weak_entity();
        cx.defer(move |cx| {
            if let Some(here) = tab.upgrade().map(|tab| tab.read(cx).here(cx)) {
                ask(&*connecting, here, cx);
            }
        });
    }

    /// No token for the host, or Settings → Merge requests opened: the ways in are looked for.
    pub(super) fn look_for_token(&mut self, cx: &mut Context<Self>) {
        self.ask_connecting(|c, here, cx| c.look(here, cx), cx);
    }

    /// The way picked for the host borrows a token not read yet this run: it is read, then the
    /// requests are (`connected`).
    fn borrow_token(&mut self, cx: &mut Context<Self>) {
        self.ask_connecting(|c, here, cx| c.borrow(here, cx), cx);
    }

    /// The token Artoo made renewed a few days before its end.
    fn renew_ssh_token(&mut self, cx: &mut Context<Self>) {
        if let Some(connecting) = self.connecting() {
            connecting.renew(self.here(cx), cx);
        }
    }

    /// A way in connected the host: the requests read again; a toast saying with what, its button
    /// opening Settings → Merge requests.
    pub(super) fn connected(&mut self, said: Option<String>, cx: &mut Context<Self>) {
        self.load_requests(cx);
        if let Some(text) = said {
            // As The Design's 227 says it: "Connected to GitLab as @you", the way in, its scope and its days under it.
            let (first, about) = match text.split_once('\n') {
                Some((first, second)) => (first.to_owned(), Some(second.to_owned())),
                None => (text, None),
            };
            let first = match &self.web {
                Some(web) => {
                    first.replacen("Connected", &format!("Connected to {}", web.name()), 1)
                }
                None => first,
            };
            let mut toast = artoo_shell_api::Toast::new(first)
                .success()
                .button("Settings", super::settings::RequestsSettings);
            toast.about = about;
            self.show_toast(toast, cx);
        }
    }

    /// Shows `line` of `path`: that file first when it is another one.
    /// The line a job's log names: in the changes on screen, else in Code.
    fn go_log_line(&mut self, path: String, line: u32, cx: &mut Context<Self>) {
        let here = (self.shown_diff(cx)).is_some_and(|d| d.files.iter().any(|f| f.path() == path));
        match here {
            true => self.jump_to_line(&path, line, false, cx),
            false => self.open_in_code(path, line, true, cx),
        }
    }

    /// Asks `login` to review the request open again; the host says no in a sentence.
    fn ask_again(&mut self, login: String, cx: &mut Context<Self>) {
        let (Some(iid), Some(host)) = (self.current_request(cx), self.host.clone()) else {
            return;
        };
        let who = login.clone();
        let asked = (cx.background_executor()).spawn(async move { host.ask_again(iid, &who) });
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            this.update(cx, |this, cx| match answer {
                Ok(()) => {
                    this.toast_info(format!("Asked @{login} to review again").into(), cx);
                    if let Some(requests) = this.requests_api() {
                        requests.read_open(iid, cx);
                    }
                }
                Err(e) => {
                    this.error = Some(format!("Not asked — {e:#}").into());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn jump_to_line(
        &mut self,
        path: &str,
        line: u32,
        old: bool,
        cx: &mut Context<Self>,
    ) {
        // A stop ⌘[ comes back to, with the section it was made from (#194, #242).
        self.jumping(cx, |this, cx| {
            // From Overview or Commits the line is in Changes: that opens first (#242).
            let switched = this.showing_request(cx)
                && this
                    .page_section(cx)
                    .is_some_and(|s| s != super::nav::Section::Changes);
            if switched {
                this.show_section(super::nav::Section::Changes, cx);
            }
            this.rv().set_jump_line(Some((line, old)), cx);
            if !switched && this.current_path(cx).as_deref() == Some(path) {
                this.apply_jump(cx);
                return;
            }
            let ix = this
                .shown_diff(cx)
                .as_ref()
                .and_then(|d| d.files.iter().position(|f| f.path() == path));
            match ix {
                Some(ix) => this.select_file(ix, cx),
                None => {
                    this.rv().set_jump_line(None, cx);
                    this.toast_info("That file is not in the diff shown".into(), cx);
                }
            }
        })
    }

    /// A click on discussion `ix`: Changes at its line with it open and ringed, or — its line is not in the diff
    /// shown — the version it was written on; a general one does what it did (#242).
    pub(super) fn show_thread(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(t) = self.request_thread(ix, cx) else {
            return;
        };
        let Some(path) = t.path.clone() else {
            return;
        };
        let now = (self.requests_api())
            .and_then(|r| r.threads_in(&path, cx).into_iter().find(|(i, ..)| *i == ix))
            .map(|(_, old, line)| (old, line));
        let in_diff = (self.shown_diff(cx).as_ref())
            .is_some_and(|d| d.files.iter().any(|f| f.path() == path));
        match thread_target(now, in_diff) {
            ThreadTarget::Line { old, line } => {
                self.thread_at = Some(ix);
                if !self.mr_open(ix, cx) {
                    self.set_thread_open(ix, true, cx);
                }
                self.jump_to_line(&path, line, old, cx);
            }
            ThreadTarget::Earlier => {
                self.thread_at = Some(ix);
                self.show_section(super::nav::Section::Changes, cx);
                self.compare_since(ix, cx);
            }
        }
        cx.notify();
    }
}

/// What the Pipelines window asks of the tab (`artoo_requests_api::RunsHost`, #257): the branch on screen.
pub(super) struct RunsHost(pub WeakEntity<Workspace>);

impl artoo_requests_api::RunsHost for RunsHost {
    fn branch(&self, cx: &App) -> Option<String> {
        self.0.upgrade()?.read(cx).runs_branch(cx)
    }
}

impl Workspace {
    /// The branch whose pipelines the Pipelines window lists: a request's source branch on its pages, a branch's
    /// own on its.
    pub(super) fn runs_branch(&self, cx: &App) -> Option<String> {
        use super::nav::Page;
        let refname = match self.shown_page()? {
            Page::Request(iid)
            | Page::RequestCommit(iid, _)
            | Page::RequestCommits(iid, ..)
            | Page::RequestVersions(iid, ..) => {
                return self.find_request(iid, cx).map(|m| m.source);
            }
            Page::Branch(r)
            | Page::BranchCommit(r, _)
            | Page::BranchCommits(r, ..)
            | Page::Versions(r, ..) => r,
            _ => return None,
        };
        branch_of(&refname, |iid| self.find_request(iid, cx).map(|m| m.source))
    }
}

/// A ref as the host names its branch: `refs/heads/x` and `refs/remotes/origin/x` are `x`; a request's own ref
/// (`refs/merge-requests/12/head`, `refs/pull/12/head`) is its source branch.
fn branch_of(refname: &str, request: impl Fn(u64) -> Option<String>) -> Option<String> {
    if let Some(name) = refname.strip_prefix("refs/heads/") {
        return Some(name.to_owned());
    }
    if let Some(rest) = refname.strip_prefix("refs/remotes/") {
        return rest.split_once('/').map(|(_, name)| name.to_owned());
    }
    for kind in ["refs/merge-requests/", "refs/pull/"] {
        if let Some(rest) = refname.strip_prefix(kind) {
            return request(rest.split('/').next()?.parse().ok()?);
        }
    }
    Some(refname.to_owned())
}

#[cfg(test)]
mod runs_tests {
    #[test]
    fn a_ref_is_named_as_the_host_names_its_branch() {
        let request = |iid| (iid == 12).then(|| "feature/x".to_owned());
        assert_eq!(
            super::branch_of("refs/heads/main", request).as_deref(),
            Some("main")
        );
        assert_eq!(
            super::branch_of("refs/remotes/origin/feature/y", request).as_deref(),
            Some("feature/y")
        );
        assert_eq!(
            super::branch_of("refs/merge-requests/12/head", request).as_deref(),
            Some("feature/x")
        );
        assert_eq!(super::branch_of("refs/pull/13/head", request), None);
    }
}

/// How the tab `this` answers what the requests' views ask (`requests::Act`).
/// What the requests' Discussions window asks of the tab (`artoo_requests_api::DiscussionsHost`), and whether the
/// request's diff was on screen as the tab began to draw (`Workspace::discussions_showing`).
pub(super) struct DiscussionsHost(pub WeakEntity<Workspace>, pub Rc<std::cell::Cell<bool>>);

impl artoo_requests_api::DiscussionsHost for DiscussionsHost {
    fn showing(&self, _: &App) -> bool {
        self.1.get()
    }

    fn composer(&self, cx: &App) -> Option<(Option<usize>, artoo_ui_kit::thread::Writing)> {
        let tab = self.0.upgrade()?;
        let this = tab.read(cx);
        let compose = this.compose_shown()?;
        let which = match compose.target {
            // A general discussion's reply, and one's whose line is gone: no line in the diff holds it (#199).
            // The same as on Overview and in the diff, a note for your agent (⇥) too.
            super::composer::Target::Reply(ix) | super::composer::Target::ThreadNote(ix)
                if !this.on_a_line(ix, cx) && this.overview_reply != Some(ix) =>
            {
                let editor = this.reply_editor(self.0.clone(), cx)?;
                return Some((Some(ix), editor));
            }
            super::composer::Target::InboxReply if !this.at_inbox() && this.compose.is_some() => {
                None
            }
            _ => return None,
        };
        let boxed = this.compose_box(self.0.clone(), cx)?;
        let writing = artoo_ui_kit::thread::Writing {
            editor: boxed.into_any_element(),
            leaving: false,
        };
        Some((which, writing))
    }

    fn listing(&self, cx: &App) -> Listing {
        let Some(tab) = self.0.upgrade() else {
            return Listing {
                showing: false,
                rich: false,
                github: false,
                agents: Default::default(),
                at: None,
                base: None,
            };
        };
        let this = tab.read(cx);
        Listing {
            showing: self.1.get(),
            rich: this.settings.rich_comments,
            github: this.on_github(),
            agents: this.draft_agents(cx),
            at: this.thread_at,
            base: this.link_base().map(str::to_owned),
        }
    }
}

pub(super) use super::overview::overview_composers;

/// The most files opened in the editor by one press.
const OPEN_AT_ONCE: usize = 8;

pub(super) fn acts_of(this: WeakEntity<Workspace>) -> Acts {
    Rc::new(move |act, cx| {
        this.update(cx, |this, cx| match act {
            Act::ToggleApproval => this.toggle_approval(cx),
            Act::GoFix(fix) => this.go_fix(fix, cx),
            Act::OpenMerge => this.open_merge(cx),
            // The requests' own, taken before it comes here.
            Act::ShowConflicts(_) => {}
            Act::OpenFiles(paths) => {
                for path in paths.iter().take(OPEN_AT_ONCE) {
                    this.open_in_editor(path, 1, cx);
                }
                cx.notify();
            }
            Act::ConflictsToAgent(files) => this.conflicts_to_agent(files, cx),
            Act::LogToAgent { job, log } => this.log_to_agent(&job, log, cx),
            Act::LogLine { path, line } => this.go_log_line(path, line, cx),
            Act::DiscussionsToAgent => this.discussions_to_agent(cx),
            Act::AskAgain(login) => this.ask_again(login, cx),
            Act::Rebase(skip_ci) => this.rebase_request(skip_ci, cx),
            Act::RebaseWays(at) => this.open_rebase_ways(at, cx),
            Act::CancelAutoMerge => this.cancel_auto_merge(cx),
            Act::React { note, name } => this.toggle_reaction(note, &name, cx),
            Act::OpenGrid(note) => this.open_reaction_grid(note, cx),
            Act::CloseGrid(note) => {
                if this.requests_api().and_then(|r| r.grid_note(cx)) == Some(note) {
                    this.close_reaction_grid(cx)
                }
            }
            Act::ThreadNote(thread) => this.start_thread_note(thread, cx),
            Act::Reply(thread) => this.start_reply(thread, cx),
            Act::ToggleResolved(thread) => this.toggle_resolved(thread, cx),
            Act::PickThread(thread) => {
                this.thread_at = Some(thread);
                this.refresh_rows(cx);
                cx.notify();
            }
            Act::CommentOnRequest => this.start_request_comment(cx),
            Act::PendingMenu { id, at } => this.pending_menu(id, at, cx),
            Act::NoteMenu { thread, note, at } => this.note_menu(thread, note, at, cx),
            Act::ReplyMentioning { thread, login } => this.reply_mentioning(thread, &login, cx),
            Act::ShowThread(ix) => this.show_thread(ix, cx),
            Act::DeleteNote { thread, note } => this.ask_delete_note(thread, note, cx),
            Act::ParagraphNote(k) => this.start_paragraph_note(k, cx),
            Act::EditTitle => this.start_title_edit(cx),
            Act::EditDescription => this.start_description_edit(cx),
            Act::ApplySuggestions(items) => this.apply_suggestions(items, cx),
            Act::StateMenu(at) => this.state_menu(at, cx),
            Act::MarkReady => this.mark_ready(cx),
            Act::PickFact(of, at) => this.pick_fact(of, at, cx),
            Act::ChangeTarget(under) => this.change_target(Some(under), cx),
            Act::ReviewersMenu { at, reviewers } => this.reviewers_menu(at, reviewers, cx),
            Act::OverviewReply(ix) => this.start_overview_reply(ix, cx),
            // The requests' own: answered before the tab is asked.
            Act::FoldCard(_) | Act::FoldHistory(_) => {}
            Act::CompareSince(ix) => this.compare_since(ix, cx),
            Act::JumpToLine { path, line, old } => this.jump_to_line(&path, line, old, cx),
            Act::StepThread { down } => this.step_thread(down, cx),
            Act::OpenSubmit { approve } => this.open_submit_on(approve, cx),
            Act::RequestContext { iid, at } => this.request_context(iid, at, cx),
            Act::RunSubmit => this.run_submit(cx),
            Act::CreateGo => this.submit_create(cx),
            Act::UseTemplate(ix) => this.use_template(ix, cx),
            Act::PickSource(name) => this.pick_branch(name, true, cx),
            Act::PickTarget(name) => this.pick_branch(name, false, cx),
            Act::SendNow(id) => this.send_draft_now(id, cx),
            Act::RunMerge => this.run_merge(cx),
            Act::ShowNewVersion => this.show_new_version(cx),
            Act::PickRequest(iid) => {
                this.zone = super::zones::Zone::List;
                this.pick_request(iid, cx);
            }
            Act::OpenRequest { iid, note } => this.open_at_note(iid, note, cx),
            Act::LeaveRequest => this.leave_request(cx),
            Act::SinceStep { a, b } => this.go_since(a, b, cx),
            Act::SinceAll => this.leave_since(cx),
            Act::ToggleGroup(g) => {
                if let Some(requests) = this.requests_api() {
                    let key = requests.toggle_group(g, cx);
                    this.mark_motion(&key, cx);
                }
                cx.notify();
            }
            Act::RetryPast => this.retry_past_page(cx),
            Act::ShowAll => {
                if let Some(requests) = this.requests_api() {
                    requests.set_scope(Scope::All, cx);
                }
                this.bfilter.clear();
                this.field = None;
                cx.notify();
            }
            Act::Relist => {
                this.load_requests(cx);
                cx.notify();
            }
            Act::EveryState => {
                if let Some(requests) = this.requests_api() {
                    requests.set_every_state(cx);
                }
                cx.notify();
            }
            Act::NewRequest => this.open_create(None, cx),
            Act::RenewToken => {
                this.settings_section = super::settings::REQUESTS;
                this.open_settings(cx);
            }
        })
        .ok();
    })
}

/// Where a click on a discussion on a line goes (#242).
#[derive(Debug, PartialEq)]
enum ThreadTarget {
    /// The line in the diff shown, on its side.
    Line { old: bool, line: u32 },
    /// The versions compared from the one it was written on: its line is not in what is shown.
    Earlier,
}

/// `now`: where the discussion's line is in the latest version (`None`: outdated and gone); `in_diff`: its file is
/// in the diff shown.
fn thread_target(now: Option<(bool, u32)>, in_diff: bool) -> ThreadTarget {
    match now {
        Some((old, line)) if in_diff => ThreadTarget::Line { old, line },
        _ => ThreadTarget::Earlier,
    }
}

#[cfg(test)]
mod tests {
    /// `n` commits in a line from `parent`, each a file of its own; `tag` keeps two lines from
    /// the same parent apart.
    fn line(
        repo: &git2::Repository,
        parent: Option<git2::Oid>,
        n: usize,
        tag: &str,
    ) -> Vec<git2::Oid> {
        let mut out = Vec::new();
        let mut parent = parent;
        for i in 0..n {
            let file = (format!("f{i}"), format!("{tag} {i}"));
            let id = crate::git::fixture::commit(repo, parent, &[(&file.0, &file.1)], "c");
            out.push(id);
            parent = Some(id);
        }
        out
    }

    #[test]
    fn a_request_is_compared_from_the_hosts_sides_when_this_clone_would_differ() {
        use super::{Sides, sides};
        let dir = tempfile::TempDir::new().unwrap();
        let git = crate::git::fixture::init(dir.path());
        // The target here is at `a`; on the host it went on to `c`, the request was rebased on
        // it (`d`), and later the target went on again (`e`).
        let main = line(&git, None, 3, "main");
        let (a, c) = (main[0], main[2]);
        let d = line(&git, Some(c), 1, "request")[0];
        let e = line(&git, Some(c), 1, "target")[0];
        let repo = crate::git::Repo::open(dir.path()).unwrap();

        // A target not fetched since: every target commit after `a` would be the request's.
        assert_eq!(sides(&repo, (Some(c), Some(d)), (a, d)), Sides::Host(c, d));
        // Up to date, or ahead: the same merge base, nothing to load again.
        assert_eq!(sides(&repo, (Some(c), Some(d)), (c, d)), Sides::Same);
        assert_eq!(sides(&repo, (Some(c), Some(d)), (e, d)), Sides::Same);
        // Merged by a fast-forward: the head is in the target, which shows nothing.
        let merged = line(&git, Some(d), 1, "merged")[0];
        assert_eq!(
            sides(&repo, (Some(c), Some(d)), (merged, d)),
            Sides::Host(c, d)
        );
        // The source branch here is behind the host's head.
        assert_eq!(sides(&repo, (Some(c), Some(e)), (c, d)), Sides::Host(c, e));
        // What the host names is not here: fetched first.
        let gone = git2::Oid::from_str("1234567890123456789012345678901234567890").unwrap();
        assert_eq!(
            sides(&repo, (Some(gone), Some(d)), (a, d)),
            Sides::Missing {
                base: true,
                head: false
            }
        );
        assert_eq!(
            sides(&repo, (Some(c), Some(gone)), (a, d)),
            Sides::Missing {
                base: false,
                head: true
            }
        );
        // The host gave no base: the target here, with the host's head.
        assert_eq!(sides(&repo, (None, Some(d)), (c, d)), Sides::Same);
    }

    #[test]
    fn a_click_on_a_discussion_goes_to_its_line_or_the_version_it_was_written_on() {
        use super::{ThreadTarget::*, thread_target};
        // On the latest version, its file in the diff: the line, on its side.
        assert_eq!(
            thread_target(Some((false, 12)), true),
            Line {
                old: false,
                line: 12
            }
        );
        assert_eq!(
            thread_target(Some((true, 7)), true),
            Line { old: true, line: 7 }
        );
        // Written on an earlier version and its line gone: the versions compared.
        assert_eq!(thread_target(None, true), Earlier);
        // The file is not in the diff shown: the version, with or without a line now.
        assert_eq!(thread_target(Some((false, 12)), false), Earlier);
        assert_eq!(thread_target(None, false), Earlier);
    }
}
