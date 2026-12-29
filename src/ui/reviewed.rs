//! A reviewer's marks: which files of a diff were read. A ✓ per file, a count in the files label,
//! `v` to mark the open file and go on to the next one not yet read. Kept per commit, version
//! range or merge request on this Mac; a file that changes in a newer version loses its mark.
//! Designed in `../Design/mockups/ide-ideas/a-ideas.html` (1).

use super::nav::{Page, Section};
use super::{Header, Workspace};
use artoo_review_api::ReviewState as State;
use gpui::{App, Context};

impl Workspace {
    /// Called when a diff arrives (the review indexed it, `Review::index`): a request's and a branch's pages
    /// learn how many files it has.
    pub(super) fn count_files(&mut self, cx: &mut App) {
        if let Some(d) = &self.shown_diff(cx)
            && let Header::Compare {
                request: Some(iid), ..
            } = d.header
        {
            let files = Some((iid, d.files.len()));
            if let Some(requests) = self.requests_api() {
                requests.set_files(files, cx);
            }
        }
        if let Some(branches) = self.branches() {
            branches.count_files(cx);
        }
    }

    pub(super) fn set_reviewed(&mut self, ix: usize, done: bool, cx: &mut Context<Self>) {
        self.touch_shown(cx);
        if self.rv().set_reviewed(ix, done, cx) {
            cx.notify();
        }
    }

    /// Marks or unmarks files `ixs` at once (all of them, a folder).
    pub(super) fn set_reviewed_many(&mut self, ixs: &[usize], done: bool, cx: &mut Context<Self>) {
        self.touch_shown(cx);
        if self.rv().set_reviewed_many(ixs, done, cx) {
            cx.notify();
        }
    }

    /// The request on screen touched: its open row stays (#194).
    fn touch_shown(&mut self, cx: &App) {
        if self.showing_request(cx)
            && let Some(iid) = self.current_request(cx)
        {
            self.nav.touched(iid);
        }
    }

    /// ⌥⇧V and the buttons: every file the list shows marked, or (when all are) unmarked.
    pub(super) fn toggle_all_reviewed(&mut self, cx: &mut Context<Self>) {
        let shown = self.rv().file_order(cx);
        self.toggle_viewed(&shown, cx);
    }

    /// Files `ixs` marked, or (when all are) unmarked.
    pub(super) fn toggle_viewed(&mut self, ixs: &[usize], cx: &mut Context<Self>) {
        let done = (ixs.iter()).all(|&ix| self.rv().review_state(ix, cx) == Some(State::Done));
        self.set_reviewed_many(ixs, !done, cx);
    }

    /// When an agent last wrote on each file of the diff on screen, told to the review: one you viewed before that is
    /// to be looked at again (the owner, 2026-12-29).
    pub(super) fn sync_answered(&mut self, cx: &mut Context<Self>) {
        let mut said = std::collections::HashMap::<String, i64>::new();
        if self.rv().review_scope(cx).is_some() {
            let here = self.diff_section(cx);
            for c in self.comments(cx) {
                let settled = c.archived || c.state == crate::comment::State::Resolved;
                let Some(at) = c.replies.last().map(|r| r.at) else {
                    continue;
                };
                if !settled && !c.path.is_empty() && c.drawn_in(&here) {
                    let last = said.entry(c.path.clone()).or_default();
                    *last = at.max(*last);
                }
            }
        }
        self.rv().set_answered(said, cx);
    }

    /// Whether comment `c` is before the reviewer: on a file of the diff on screen, the app in front.
    pub(super) fn is_before_you(&self, c: &crate::comment::Comment, cx: &App) -> bool {
        cx.active_window().is_some()
            && self.diff_on_screen(cx)
            && c.drawn_in(&self.diff_section(cx))
            && (self.shown_diff(cx)).is_some_and(|d| d.files.iter().any(|f| f.path() == c.path))
    }

    /// Whether the diff loaded is on screen (#252): a request's or a branch's Changes, a commit's Changes, a page
    /// that is a diff alone (a commit or a run of them, two versions, a comparison, the working tree, the main line
    /// with a commit shown). On Overview, a list of commits, in Code or the Inbox a key never marks, bookmarks,
    /// steps or finds in a diff that is not shown.
    pub(super) fn diff_on_screen(&self, cx: &App) -> bool {
        match self.shown_page() {
            Some(Page::Request(_) | Page::Branch(_)) => {
                self.page_section(cx).is_none_or(|s| s == Section::Changes)
            }
            Some(Page::BranchCommit(..)) => self.page_section(cx) == Some(Section::Changes),
            Some(
                Page::RequestCommit(..)
                | Page::RequestCommits(..)
                | Page::RequestVersions(..)
                | Page::BranchCommits(..)
                | Page::Versions(..)
                | Page::Compare(..)
                | Page::WorkingTree,
            ) => true,
            Some(Page::File(_) | Page::Folder(_)) | None => false,
        }
    }

    /// File `ix` clicked in Changes with shift or ⌘: picked along with others (`artoo_ui_kit::picks`), from the file
    /// open when none were; nothing else opens.
    pub(super) fn file_pick_more(
        &mut self,
        ix: usize,
        how: artoo_ui_kit::picks::Click,
        cx: &mut Context<Self>,
    ) {
        let order = self.rv().file_order(cx);
        let mut picks = self.rv().file_picks(cx);
        let open = self.diff_file(cx);
        if picks.is_empty() && order.contains(&open) {
            picks.only(open);
        }
        picks.click(&order, ix, how);
        self.rv().set_file_picks(picks, cx);
        cx.notify();
    }

    /// ⇧↑ ⇧↓ in Changes: the run of files picked grows or shrinks by one, from the file open.
    pub(super) fn files_extend(&mut self, down: bool, cx: &mut Context<Self>) {
        let order = self.rv().file_order(cx);
        let mut picks = self.rv().file_picks(cx);
        let open = self.diff_file(cx);
        if let Some(to) = picks.step(&order, Some(&open), down) {
            self.rv().set_file_picks(picks, cx);
            self.rv().scroll_file_into_view(to, cx);
        }
        cx.notify();
    }

    /// ⌘A in Changes: every file it lists picked.
    pub(super) fn files_pick_all(&mut self, cx: &mut Context<Self>) {
        let order = self.rv().file_order_all(cx);
        let mut picks = self.rv().file_picks(cx);
        picks.all(&order);
        self.rv().set_file_picks(picks, cx);
        cx.notify();
    }

    /// esc with files picked: they let go, the one open stays. Whether there were any.
    pub(super) fn files_let_go(&mut self, cx: &mut Context<Self>) -> bool {
        if self.rv().file_picks(cx).is_empty() {
            return false;
        }
        self.rv().set_file_picks(Default::default(), cx);
        cx.notify();
        true
    }

    /// The files picked, taken: nothing picked after.
    fn take_file_picks(&mut self, cx: &mut Context<Self>) -> Vec<usize> {
        let mut picks = self.rv().file_picks(cx);
        let set = picks.take();
        if !set.is_empty() {
            self.rv().set_file_picks(picks, cx);
        }
        set
    }

    /// `⇧V`: marks or unmarks the open file; with files picked, all of them — unmarked when every one was marked.
    pub(super) fn toggle_reviewed(&mut self, cx: &mut Context<Self>) {
        if !self.diff_on_screen(cx) {
            return;
        }
        let picked = self.take_file_picks(cx);
        if !picked.is_empty() {
            self.toggle_viewed(&picked, cx);
            return cx.notify();
        }
        let ix = self.diff_file(cx);
        let done = self.rv().review_state(ix, cx) == Some(State::Done);
        self.set_reviewed(ix, !done, cx);
    }

    /// `v`: marks the open file read (the files picked, when there are) and opens the next one that is not.
    pub(super) fn mark_and_advance(&mut self, cx: &mut Context<Self>) {
        if self.rv().review_scope(cx).is_none() || !self.diff_on_screen(cx) {
            return;
        }
        super::tours::did(super::tours::Did::Viewed);
        // With files picked, all of them.
        let picked = self.take_file_picks(cx);
        if picked.is_empty() {
            self.set_reviewed(self.diff_file(cx), true, cx);
        }
        if !picked.is_empty() {
            // Several at once stay where they are; all viewed already, they are not any more.
            self.toggle_viewed(&picked, cx);
            return cx.notify();
        }
        self.next_unreviewed(cx);
    }

    /// Opens the next file, in the tree's order, that is not marked read (`Review::next_unreviewed`).
    pub(super) fn next_unreviewed(&mut self, cx: &mut Context<Self>) {
        if let Some(ix) = self.rv().next_unreviewed(cx) {
            self.select_file(ix, cx);
            self.rv().scroll_file_into_view(ix, cx);
        }
    }
}
