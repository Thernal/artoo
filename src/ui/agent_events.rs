//! What agents leave for the reviewer, as a tab sees it: the marks that tell an agent's pending
//! comments from one's own (#150) and the requests it gathered (#148), and the events of the tab's
//! project — pending comments an agent wrote on a request, requests it put under Merge requests,
//! the changes it opened under Branches (#149), a place it points at (#154) — taken once, each with
//! a toast offering to go and see. Nothing here moves the screen until the reviewer asks.

use super::Workspace;
use super::goto::Spot;
use super::nav::Page;
use crate::bus::{Event, Mark, Place, RequestDraft, What};
use crate::git::RefKind;
use artoo_core::route::Route;
use artoo_shell_api::Toast;
use gpui::{Action, App, Context};
use std::path::Path;

/// Review on an agent's toast: request `iid` at the first pending comment `agent` left on it
/// (#150).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = agents, no_json, no_register)]
pub(super) struct ReviewPending {
    iid: u64,
    agent: String,
}

/// Review on a gathering's toast: request `iid`, the first of those `agent` gathered under Merge
/// requests (#148).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = agents, no_json, no_register)]
pub(super) struct ReviewGathered {
    iid: u64,
    agent: String,
}

/// Show on an agent's toast: the comparison or the working tree `agent` opened under Branches
/// (#149).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = agents, no_json, no_register)]
pub(super) struct ShowChanges {
    item: Route,
    unstaged: Option<bool>,
    agent: String,
}

/// Show on the toast of an agent's comments: the changes `agent` left them on, opened under Branches and shown.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = agents, no_json, no_register)]
pub(super) struct ShowComments {
    page: Page,
    unstaged: Option<bool>,
    agent: String,
}

/// Open on an agent's toast: the New merge request card for branch `source`, with the request
/// `agent` drafted (#152).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = agents, no_json, no_register)]
pub(super) struct OpenDraft {
    source: String,
    agent: String,
}

/// Show on an agent's toast: the place `agent` pointed at (#154).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = agents, no_json, no_register)]
pub(super) struct ShowPlace {
    place: Place,
    agent: String,
}

impl Workspace {
    /// On the agents' beat (`poll_agents`; the marks are read again in it, `Agents::marks`): this
    /// project's events taken. Only a tab on screen polls, so a tab behind hears its news when it
    /// comes on screen.
    pub(super) fn agent_events(&mut self, project: &Path, cx: &mut Context<Self>) {
        let folder = crate::bus::folder(cx);
        // The window's own beat takes `Open` (`shell::Beat`).
        for event in folder.events() {
            if event.project != project
                || matches!(event.what, What::Open | What::Show { .. })
                || !folder.take_event(&event.uid)
            {
                continue;
            }
            // The chat it is from: comments on what it opens go back there (`aim`).
            let from = artoo_agents::opener(&event.uid);
            self.note_opener(&event.what, from.as_deref(), cx);
            match event.what {
                // A host that gave no id still got one comment.
                What::Pending { iid, ids } => {
                    self.agent_left(event.agent, iid, ids.len().max(1), cx)
                }
                What::Gathered { iids } => self.agent_gathered(event.agent, iids, cx),
                What::Compare { .. } | What::WorkingTree { .. } => {
                    if let Some((page, unstaged)) = changes_page(&event.what) {
                        self.agent_changes(event.agent, page, unstaged, 0, cx);
                    }
                }
                What::Comments { .. } => self.take_agent_comments(event, cx),
                What::NewRequest(draft) => self.agent_drafted(event.agent, draft, cx),
                What::EditRequest {
                    number,
                    title,
                    description,
                } => self.agent_proposed(event.agent, number, title, description, cx),
                What::Point { place } => self.agent_pointed(event.agent, place, cx),
                What::Commit { message, paths } => {
                    self.agent_committing(event.agent, message, paths, cx)
                }
                What::Open | What::Show { .. } => {}
            }
        }
    }

    /// The pages event `what`, of chat `from`, is about keep that chat: the changes it opened or drafted a commit of
    /// take it over from any other; those it only commented on, when they had none.
    fn note_opener(&mut self, what: &What, from: Option<&str>, cx: &mut Context<Self>) {
        let (pages, from, over) = match what {
            What::Compare { .. } | What::WorkingTree { .. } => (
                changes_page(what).map(|(p, _)| p).into_iter().collect(),
                from,
                true,
            ),
            What::Comments {
                changes,
                comments,
                open,
            } => {
                let sent = comments.first().and_then(|c| c.sent.as_ref());
                let pages: Vec<Page> = changes_page(changes).map(|(p, _)| p).into_iter().collect();
                (pages, from.or(sent.map(|s| s.session.as_str())), *open)
            }
            What::Commit { .. } => (vec![Page::WorkingTree], from, true),
            What::Pending { iid, .. } => (vec![Page::Request(*iid)], from, false),
            What::Gathered { iids } => (
                iids.iter().map(|&iid| Page::Request(iid)).collect(),
                from,
                false,
            ),
            _ => return,
        };
        for page in pages {
            if let Some(item) = self.item_of(&page.route()) {
                self.opened_by(&item, from, over, cx);
            }
        }
    }

    /// `#12` on GitHub, `!12` on GitLab, for this tab's host whatever another window last drew.
    fn number(&self, iid: u64) -> String {
        let sign = if self.web.as_ref().is_some_and(|w| w.github) {
            '#'
        } else {
            '!'
        };
        format!("{sign}{iid}")
    }

    /// `agent` wrote `count` pending comments on request `iid`: the request on screen reads them
    /// in, and a toast offers to go to them.
    fn agent_left(&mut self, agent: String, iid: u64, count: usize, cx: &mut Context<Self>) {
        if self.current_request(cx) == Some(iid) {
            self.reload_threads(cx);
        }
        // Its row under Merge requests, quietly, with a dot (#160) — once: a row the reviewer closed after an agent
        // opened it stays closed as more comments come; the toast's Review still opens it (#254).
        let route = Page::Request(iid).route();
        if self.agent_opened.insert(route.clone()) && self.open_quietly(route, cx) {
            self.save_nav();
        }
        self.call_reviewer(
            Page::Request(iid).route(),
            format!("{agent} left {}", super::plural(count, "pending comment")),
        );
        let number = self.number(iid);
        let act = ReviewPending {
            iid,
            agent: agent.clone(),
        };
        let say = move |n| {
            let comments = super::plural(n, "pending comment");
            format!("{agent} left {comments}")
        };
        self.agent_toast(act, "Review", count, say, Some(number), cx);
    }

    /// `agent` gathered `iids` (#148): each becomes a row under Merge requests, in that order, not
    /// loaded; the toasts of its comments on them make way for one that offers the first.
    fn agent_gathered(&mut self, agent: String, iids: Vec<u64>, cx: &mut Context<Self>) {
        let Some(&first) = iids.first() else {
            return;
        };
        for &iid in &iids {
            self.open_quietly(Page::Request(iid).route(), cx);
            if !self.request_loaded(iid, cx) {
                self.agent_fresh.insert(iid);
            }
            self.call_reviewer(Page::Request(iid).route(), format!("{agent} gathered it"));
        }
        self.save_nav();
        let count = iids.len();
        let numbers: Vec<String> = iids.iter().map(|&iid| self.number(iid)).collect();
        let (who, gathered) = (agent.clone(), iids);
        self.drop_toasts(
            move |act| {
                act.as_any()
                    .downcast_ref::<ReviewPending>()
                    .is_some_and(|r| r.agent == who && gathered.contains(&r.iid))
            },
            cx,
        );
        let act = ReviewGathered {
            iid: first,
            agent: agent.clone(),
        };
        let numbers = numbers.join(" ");
        let say = move |n| format!("{agent} gathered {}", super::plural(n, "merge request"));
        self.agent_toast(act, "Review", count, say, Some(numbers), cx);
    }

    /// `agent` opened its changes (#149): `page` a row under Branches, quietly, and a toast that
    /// shows it — the working tree with what is staged or not as the agent asked; the comments it
    /// left on them told as well.
    pub(super) fn agent_changes(
        &mut self,
        agent: String,
        page: Page,
        unstaged: Option<bool>,
        comments: usize,
        cx: &mut Context<Self>,
    ) {
        let page_route = page.route();
        let Some(item) = self.item_of(&page_route) else {
            return;
        };
        let what = changes_said(&page);
        self.open_quietly(page_route, cx);
        self.save_nav();
        self.call_reviewer(
            item.clone(),
            match comments {
                0 => format!("{agent} opened its changes"),
                n => format!(
                    "{agent} opened its changes with {}",
                    super::plural(n, "comment")
                ),
            },
        );
        let act = ShowChanges {
            item,
            unstaged,
            agent: agent.clone(),
        };
        let say = move |_| match comments {
            0 => format!("{agent} opened its changes"),
            n => {
                let comments = super::plural(n, "comment");
                format!("{agent} opened its changes with {comments}")
            }
        };
        self.agent_toast(act, "Show", 1, say, Some(what), cx);
    }

    /// An agent's own comments on its changes come in (`What::Comments`; the owner, 2026-12-22: comments as the
    /// reviewer's, no notes of its own): kept as comments it began, the changes opened under Branches too when it
    /// asked, else a toast offers to show them.
    pub(super) fn take_agent_comments(&mut self, event: Event, cx: &mut Context<Self>) {
        let What::Comments {
            changes,
            comments,
            open,
        } = event.what
        else {
            return;
        };
        let Some((page, unstaged)) = changes_page(&changes) else {
            return;
        };
        let (agent, count) = (event.agent, comments.len());
        let written = page.route().text();
        for mut c in comments {
            // Its page is kept with it: a click on it comes back here.
            c.route = Some(written.clone());
            self.agents.add_comment(c, cx);
        }
        self.map_agent_comments(cx);
        self.refresh_rows(cx);
        if open {
            return self.agent_changes(agent, page, unstaged, count, cx);
        }
        let what = changes_said(&page);
        if let Some(item) = self
            .item_of(&page.route())
            .filter(|item| self.nav.opened(item).is_some())
        {
            let comments = super::plural(count, "comment");
            self.call_reviewer(item, format!("{agent} left {comments} on it"));
        }
        // On the changes before you: the comments came in there, no toast.
        if self.is_shown_route(&page.route(), cx) {
            return cx.notify();
        }
        let act = ShowComments {
            page,
            unstaged,
            agent: agent.clone(),
        };
        let say = move |_| {
            let comments = super::plural(count, "comment");
            format!("{agent} left {comments} on its changes")
        };
        self.agent_toast(act, "Show", 1, say, Some(what), cx);
    }

    /// Show on a toast of an agent's comments: their changes open under Branches, on screen, beside the Agents
    /// window, where they wait for you.
    pub(super) fn show_agent_comments(
        &mut self,
        page: Page,
        unstaged: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        let page = page.route();
        let Some(item) = self.item_of(&page) else {
            return;
        };
        self.open_quietly(page, cx);
        self.save_nav();
        self.show_changes(&item, unstaged, cx);
        self.set_tool(Some(artoo_agents_api::view::WINDOW), cx);
    }

    /// `agent` drafted a commit (`draft_commit`): its message in the working tree's commit field over what was
    /// there, its files named over it; the working tree a row under Branches, quietly, and a toast whose Show goes
    /// there. Nothing is staged or committed.
    pub(super) fn agent_committing(
        &mut self,
        agent: String,
        message: String,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let subject = message.lines().next().unwrap_or_default().to_owned();
        self.rv().draft_commit(message, paths, agent.clone(), cx);
        let page = Page::WorkingTree;
        let route = page.route();
        let Some(item) = self.item_of(&route) else {
            return;
        };
        self.open_quietly(route, cx);
        self.save_nav();
        self.call_reviewer(item.clone(), format!("{agent} drafted a commit"));
        let act = ShowChanges {
            item,
            unstaged: Some(false),
            agent: agent.clone(),
        };
        let say = move |_| format!("{agent} drafted a commit");
        self.agent_toast(act, "Show", 1, say, Some(subject), cx);
    }

    /// `agent` drafted a merge request (#152): kept for its branch, over an earlier draft for it;
    /// the branch a row under Branches, quietly, and a toast whose Open shows the card filled in.
    fn agent_drafted(&mut self, agent: String, draft: RequestDraft, cx: &mut Context<Self>) {
        let said = format!("{} → {}", draft.source, draft.target);
        let source = draft.source.clone();
        let earlier = self
            .agent_requests
            .iter()
            .find(|(_, d)| d.source == source)
            .map(|(_, d)| (d.title.clone(), d.description.clone()));
        self.agent_requests.retain(|(_, d)| d.source != source);
        // Kept on disk too, as the reviewer's own drafts are: a crash or a restart keeps it, under
        // Request drafts in Branches, until the request is created or the draft discarded.
        if let Some(root) = self.root.clone()
            && artoo_core::request_drafts::keep_agent(
                &root,
                artoo_core::request_drafts::Kept {
                    source: source.clone(),
                    target: draft.target.clone(),
                    title: draft.title.clone(),
                    description: draft.description.clone(),
                    labels: draft.labels.clone(),
                    reviewers: draft.reviewers.clone(),
                    delete_branch: true,
                    saved: artoo_core::request_drafts::now(),
                    ..Default::default()
                },
                earlier.as_ref().map(|(t, d)| (t.as_str(), d.as_str())),
            )
            && let Some(branches) = self.branches()
        {
            branches.read_drafts(cx);
        }
        self.agent_requests.push((agent.clone(), draft));
        self.drafts_unseen.insert(source.clone());
        if let Some(ix) = self.draft_branch(&source, cx) {
            let page = Page::Branch(self.branch_list(cx)[ix].refname.clone()).route();
            let mut shown = false;
            if let Some(item) = self.item_of(&page) {
                shown = self.is_shown(&item);
                self.call_reviewer(item, format!("{agent} drafted a merge request: {said}"));
            }
            self.open_quietly(page, cx);
            self.save_nav();
            // The branch is on screen already: no dot can say it, so the card itself shows.
            if shown {
                self.open_waiting_draft(cx);
            }
        }
        let act = OpenDraft {
            source,
            agent: agent.clone(),
        };
        let say = move |_| format!("{agent} drafted a merge request");
        self.agent_toast(act, "Open", 1, say, Some(said), cx);
    }

    /// `agent` proposed a new title or description for request `iid` (`edit_request`): kept over an earlier
    /// proposal, shown over the request's description, and a toast whose Show goes there. Nothing is saved.
    fn agent_proposed(
        &mut self,
        agent: String,
        iid: u64,
        title: Option<String>,
        description: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let proposal = artoo_core::request_edits::Proposal {
            agent: agent.clone(),
            title,
            description,
            at: artoo_core::request_drafts::now() as i64,
        };
        self.set_proposal(iid, Some(proposal));
        self.proposal_plain = false;
        let number = self.number(iid);
        let act = ShowPlace {
            place: Place::Request {
                iid,
                note: None,
                draft: None,
            },
            agent: agent.clone(),
        };
        let say = move |_| format!("{agent} proposes an edit");
        self.agent_toast(act, "Show", 1, say, Some(number), cx);
        cx.notify();
    }

    /// `agent` points at `place` (#154): only a toast says it, its Show going there.
    fn agent_pointed(&mut self, agent: String, place: Place, cx: &mut Context<Self>) {
        let said = place.said(self.web.as_ref().is_some_and(|w| w.github));
        let act = ShowPlace {
            place,
            agent: agent.clone(),
        };
        self.agent_toast(
            act,
            "Show",
            1,
            move |_| format!("{agent} points you there"),
            Some(said),
            cx,
        );
    }

    /// A toast of an agent's news, its button `words` running `act`, about `count` things: to the
    /// system's notifications as well, the newer of the same button replacing the older (#26).
    pub(super) fn agent_toast<A: Action + std::fmt::Debug>(
        &mut self,
        act: A,
        words: &'static str,
        count: usize,
        say: impl Fn(usize) -> String + 'static,
        about: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let tag = format!("{act:?}");
        let mut toast = Toast::new("")
            .counted(count, say)
            .button(words, act)
            .system(tag)
            .kind(artoo_agents_api::notices::SHOWS);
        if let Some(about) = about {
            toast = toast.about(about);
        }
        self.show_toast(toast, cx);
    }

    /// An agent's toast's button, answered; false for another's.
    pub(super) fn answer_agents(&mut self, act: &dyn Action, cx: &mut Context<Self>) -> bool {
        let act = act.as_any();
        if let Some(a) = act.downcast_ref::<ReviewPending>() {
            self.review_agent(a.iid, &a.agent, cx);
        } else if let Some(a) = act.downcast_ref::<ReviewGathered>() {
            self.review_gathered(a.iid, cx);
        } else if let Some(a) = act.downcast_ref::<ShowChanges>() {
            self.show_changes(&a.item, a.unstaged, cx);
        } else if let Some(a) = act.downcast_ref::<ShowComments>() {
            let (page, unstaged) = (a.page.clone(), a.unstaged);
            self.show_agent_comments(page, unstaged, cx);
        } else if let Some(a) = act.downcast_ref::<OpenDraft>() {
            self.open_agent_draft(a.source.clone(), cx);
        } else if let Some(a) = act.downcast_ref::<ShowPlace>() {
            self.show_place(a.place.clone(), cx);
        } else {
            return false;
        }
        true
    }

    /// Show on that toast: a file at its line in the diff on screen when the file is in it, else
    /// in Code; a commit where it is; a request at the comment or the pending comment.
    pub(super) fn show_place(&mut self, place: Place, cx: &mut Context<Self>) {
        match place {
            Place::File { path, line } => {
                let diff_shown = self.nav_page().is_some_and(|p| {
                    !matches!(Page::from_route(p), Some(Page::File(_) | Page::Folder(_)))
                        && self.loaded_page(cx).as_ref() == Some(p)
                });
                let ix = self
                    .shown_diff(cx)
                    .as_ref()
                    .filter(|_| diff_shown)
                    .and_then(|d| d.files.iter().position(|f| f.path() == path));
                match (ix, line) {
                    (Some(_), Some(line)) => self.jump_to_line(&path, line, false, cx),
                    (Some(ix), None) => self.select_file(ix, cx),
                    // The working tree's, as the agent read it, whatever version Code was at.
                    (None, _) => {
                        self.file_jump = line.map(|line| (path.clone(), line));
                        self.nav.space = super::spaces::CODE;
                        if let Some(code) = self.code()
                            && code.revision(cx).is_some()
                        {
                            code.follow(None, cx);
                            code.read_files(false, cx);
                        }
                        self.open_code_file(path, false, cx);
                    }
                }
            }
            Place::Commit { id } => self.go_to(crate::links::Target::Commit(id), cx),
            Place::Request { iid, note, draft } => {
                let line = None;
                self.go_to(crate::links::Target::Request { iid, note, line }, cx);
                if let Some(id) = draft {
                    self.spot = Some(Spot::Drafts(vec![id]));
                    if self.request_loaded(iid, cx)
                        && !self.requests_api().is_some_and(|r| r.reading(cx))
                    {
                        self.resolve_spot(true, cx);
                    }
                }
            }
        }
        cx.notify();
    }

    /// An orange dot on `item`'s row saying `what`, until the row is opened (#160); none on the
    /// page on screen.
    pub(super) fn call_reviewer(&mut self, item: Route, what: String) {
        if !self.is_shown(&item) {
            self.agent_calls.insert(item, what);
        }
    }

    /// Whether page `route` is the diff on screen, the app in front.
    fn is_shown_route(&self, route: &Route, cx: &App) -> bool {
        cx.active_window().is_some() && self.diff_on_screen(cx) && self.nav_page() == Some(route)
    }

    /// The branch a drafted request is for: here, else as origin has it.
    pub(super) fn draft_branch(&self, source: &str, cx: &App) -> Option<usize> {
        let at = |kind: RefKind, name: &str| {
            self.branch_list(cx)
                .iter()
                .position(|b| b.kind == kind && b.name == name)
        };
        at(RefKind::Local, source).or_else(|| at(RefKind::Remote, &format!("origin/{source}")))
    }

    /// Open on that toast: the branch's page, and on it the New merge request card with the
    /// draft once the page is in.
    pub(super) fn open_agent_draft(&mut self, source: String, cx: &mut Context<Self>) {
        let Some(ix) = self.draft_branch(&source, cx) else {
            self.error = Some(format!("{source} is not a branch here any more.").into());
            return cx.notify();
        };
        let page = Page::Branch(self.branch_list(cx)[ix].refname.clone()).route();
        let Some(item) = self.item_of(&page) else {
            return;
        };
        self.open_quietly(page, cx);
        self.save_nav();
        self.show_open(&item, cx);
        self.create_waiting = Some(source);
        self.open_waiting_draft(cx);
    }

    /// The card Open asked for, when its branch's page is in (`select_branch`); another page
    /// shown meanwhile lets it go.
    pub(super) fn open_waiting_draft(&mut self, cx: &mut Context<Self>) {
        // A draft whose card has not opened yet opens with its branch, however the branch was
        // opened: from its row, a link, the toast (#159).
        if !self.creating(cx)
            && !self.branches().is_some_and(|b| b.reading(cx))
            && let Some(ix) = self.branch_ix(cx)
            && let Some(branch) = self.branch_list(cx).get(ix)
            && self.drafts_unseen.contains(match branch.kind {
                RefKind::Remote => branch.name.split_once('/').map_or("", |(_, n)| n),
                _ => branch.name.as_str(),
            })
        {
            self.create_waiting = None;
            return self.open_create(Some(ix), cx);
        }
        let Some(ix) = self
            .create_waiting
            .as_deref()
            .and_then(|source| self.draft_branch(source, cx))
        else {
            self.create_waiting = None;
            return;
        };
        if self.branch_ix(cx) == Some(ix) && self.branches().is_some_and(|b| b.reading(cx)) {
            return;
        }
        self.create_waiting = None;
        if self.branch_ix(cx) == Some(ix) {
            self.open_create(Some(ix), cx);
        }
    }

    /// Show on that toast: the row's page on screen.
    pub(super) fn show_changes(
        &mut self,
        item: &Route,
        unstaged: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        if let Some(on) = unstaged
            && let Some(branches) = self.branches()
        {
            branches.set_only_unstaged(on, cx);
        }
        self.show_open(item, cx);
        // On screen already, it is read again as asked.
        if let Some(on) = unstaged
            && matches!(
                self.shown_diff(cx).as_ref().map(|d| &d.header),
                Some(super::Header::WorkingTree { only_unstaged, .. }) if *only_unstaged != on
            )
        {
            self.set_only_unstaged(on, cx);
        }
    }

    /// Review on that toast: request `iid` comes on screen at the first, in the diff's order, of
    /// the pending comments `agent` left on it, and ⌥N goes on through them; with none, on
    /// Changes.
    pub(super) fn review_agent(&mut self, iid: u64, agent: &str, cx: &mut Context<Self>) {
        let ids: Vec<u64> = (self.agents.marks(cx).iter())
            .filter(|m| m.iid == iid && m.agent == agent)
            .filter_map(|m| m.draft)
            .collect();
        self.go_to(
            crate::links::Target::Request {
                iid,
                note: None,
                line: None,
            },
            cx,
        );
        if ids.is_empty() {
            self.show_section(super::nav::Section::Changes, cx);
            return cx.notify();
        }
        self.spot = Some(Spot::Drafts(ids));
        // Loaded with its comments in: now; else as they come in (`sync_request`).
        if self.request_loaded(iid, cx) && !self.requests_api().is_some_and(|r| r.reading(cx)) {
            self.resolve_spot(true, cx);
        }
        cx.notify();
    }

    /// A gathered request's row opened the first time: at its agent's first pending comment.
    pub(super) fn open_gathered(&mut self, iid: u64, cx: &mut Context<Self>) {
        let agent = self
            .gathered(iid, cx)
            .map(|m| m.agent.clone())
            .unwrap_or_default();
        self.review_agent(iid, &agent, cx);
    }

    /// The agent's line on request `iid`, when one gathered it: the latest.
    pub(super) fn gathered<'a>(&self, iid: u64, cx: &'a App) -> Option<&'a Mark> {
        (self.agents.marks(cx).iter())
            .rev()
            .find(|m| m.iid == iid && m.note.is_some())
    }

    /// The pending comments `agent` left on request `iid` that still wait there: as the host
    /// lists them when the request is loaded, else as the marks say.
    pub(super) fn agent_waiting(&self, iid: u64, agent: &str, cx: &App) -> usize {
        let ids = (self.agents.marks(cx).iter())
            .filter(|m| m.iid == iid && m.agent == agent)
            .filter_map(|m| m.draft);
        if self.current_request(cx) == Some(iid)
            && !self.requests_api().is_some_and(|r| r.reading(cx))
        {
            ids.filter(|id| self.request_drafts(cx).iter().any(|d| d.id == *id))
                .count()
        } else {
            ids.count()
        }
    }

    /// The agent that wrote pending comment `id` of the request open, when one did.
    pub(super) fn draft_agent<'a>(&self, id: u64, cx: &'a App) -> Option<&'a str> {
        let iid = self.current_request(cx)?;
        (self.agents.marks(cx).iter())
            .find(|m| m.iid == iid && m.draft == Some(id))
            .map(|m| m.agent.as_str())
    }

    /// The Review on a gathering's toast: its first request, opened from its row.
    pub(super) fn review_gathered(&mut self, iid: u64, cx: &mut Context<Self>) {
        self.show_open(&Page::Request(iid).route(), cx);
    }
}

/// The page of an agent's changes (`What::Compare` or `What::WorkingTree`), and for the working
/// tree whether only what is not staged.
pub(super) fn changes_page(what: &What) -> Option<(Page, Option<bool>)> {
    match what {
        What::Compare {
            base,
            base_id,
            head,
            head_id,
            direct,
        } => {
            let a = git2::Oid::from_str(base_id).ok()?;
            let b = git2::Oid::from_str(head_id).ok()?;
            let page = Page::Compare((base.clone(), a), (head.clone(), b), !direct);
            Some((page, None))
        }
        What::WorkingTree { unstaged } => Some((Page::WorkingTree, Some(*unstaged))),
        _ => None,
    }
}

/// What changes `page` shows, so that two are told apart.
pub(super) fn changes_said(page: &Page) -> String {
    match page {
        Page::Compare(base, head, _) => format!("{} … {}", base.0, head.0),
        _ => "the working tree".to_owned(),
    }
}
