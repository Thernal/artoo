//! A merge request's page (#73): the section tabs of its bar — Overview, Commits, Changes — and
//! where the first two go; Changes is the diff, the title in the bar over it (#188). Overview holds
//! what the Details tool window held (#8), as a page, and Commits the request's commits with the
//! version each came with, the requests' view (`artoo_requests::tabs`). A request you have never
//! been inside opens on Overview, later ones on Changes (`nav::first_section`). A commit opens as
//! a level under Commits.

use super::nav::{Page, Section};
use super::{Header, Selection, Workspace};
use gpui::{ClickEvent, Context, SharedString, prelude::*};

impl Workspace {
    /// The section tabs in an item's bar with their counts — a request's Overview, Commits and
    /// Changes, a branch's Commits and Changes (#74); ⌃⇥ walks them.
    pub(super) fn section_tabs(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if let Some(tabs) = self.worktree_tabs(cx) {
            return Some(tabs);
        }
        if let Some(tabs) = self.compare_tabs(cx) {
            return Some(tabs);
        }
        if let Some(Page::Branch(refname)) = self.shown_page()
            && let Some(b) = self.branches()
            && b.main_line(&refname, cx)
        {
            return Some(self.main_tabs(b.main_changes(cx), cx));
        }
        let Some(at) = self.page_section(cx) else {
            // A run of the main line's commits as one diff (Design round 72, B1): its Changes alone.
            return matches!(self.shown_page(), Some(Page::BranchCommits(..))).then(|| {
                let files = self.shown_diff(cx).map(|d| d.files.len());
                artoo_ui_kit::components::tabs().child(
                    artoo_ui_kit::components::tab("section-run", true)
                        .child(artoo_ui_kit::components::tab_words("Changes", files)),
                )
            });
        };
        let item = self.item_of(self.nav_page()?)?;
        let (loaded, files) = match Page::from_route(&item)? {
            Page::Request(iid) => (
                self.current_request(cx) == Some(iid),
                self.requests_api().and_then(|r| r.files(iid, cx)),
            ),
            // Tabbed only while it is the branch loaded.
            Page::Branch(_) => (true, self.branches().and_then(|b| b.branch_files(cx))),
            _ => return None,
        };
        let count = |section: Section| match section {
            Section::Overview => None,
            Section::Commits => loaded.then_some(self.commit_count(cx)),
            // A branch's commit counts its own files.
            Section::Changes if matches!(self.shown_page(), Some(Page::BranchCommit(..))) => {
                self.shown_diff(cx).map(|d| d.files.len())
            }
            Section::Changes => files,
        };
        // A request's counts are tints until the first read of its page answers (round 41), Changes' until its diff
        // is in: never a bare word that gains its count a moment later.
        let request = match Page::from_route(&item)? {
            Page::Request(iid) => Some(iid),
            _ => None,
        };
        let reading =
            request.is_some() && (self.requests_api()).is_some_and(|r| r.page_first_reading(cx));
        let diff_out = request.is_some_and(|iid| !self.request_loaded(iid, cx));
        Some(self.item_sections(cx).iter().copied().fold(
            artoo_ui_kit::components::tabs(),
            |group, section| {
                let tinted = section != Section::Overview
                    && (reading || (diff_out && count(section).is_none()));
                // Their keys (#191); ⌃⇥ walks them all.
                let (tip, key) = match section {
                    Section::Overview => ("Overview ⌥1 · ⌘I", "⌥1"),
                    Section::Commits => ("Commits ⌥2", "⌥2"),
                    Section::Changes => ("Changes ⌥3", "⌥3"),
                };
                group.child(
                    artoo_ui_kit::components::tab(
                        SharedString::from(format!("section-{}", section.label())),
                        section == at,
                    )
                    .child(section.label())
                    .children(count(section).filter(|_| !tinted).map(|n| {
                        gpui::div()
                            .text_color(artoo_ui_kit::theme::muted())
                            .child(n.to_string())
                    }))
                    .when(tinted, |s| {
                        s.child(artoo_ui_kit::fresh::tint(artoo_ui_kit::px(10.).into(), 10.))
                    })
                    // ⌘ held: its key over it, ⌘ or not (#193).
                    .relative()
                    .children(artoo_ui_kit::keys::held_cap(key))
                    .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                    .tooltip(move |_, cx| cx.new(|_| artoo_ui_kit::hover::Tip(tip)).into())
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.show_section(section, cx),
                    )),
                )
            },
        ))
    }

    /// The working tree's views as its page's tabs with their counts (Design round 67, C2): All changes N, Not
    /// staged only N.
    fn worktree_tabs(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if !matches!(self.shown_page(), Some(Page::WorkingTree)) {
            return None;
        }
        let diff = self.shown_diff(cx)?;
        let only_unstaged = match &diff.header {
            Header::WorkingTree {
                only_unstaged,
                since: None,
            } => *only_unstaged,
            _ => return None,
        };
        // All of them: the diff's own while it shows all, else the poll's count; not staged: the files before the
        // staged group, or all the diff shows while it shows only those.
        let (all, unstaged) = match (only_unstaged, diff.tags.unstaged) {
            (true, _) => (
                self.branches().map_or(0, |b| b.working_count(cx)),
                diff.file_count(),
            ),
            (false, Some(n)) => (
                diff.file_count(),
                (diff.files.iter().take(n))
                    .map(|f| f.path())
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
            ),
            (false, None) => (diff.file_count(), diff.file_count()),
        };
        Some(
            [
                (false, "All changes", all),
                (true, "Not staged only", unstaged),
            ]
            .into_iter()
            .fold(artoo_ui_kit::components::tabs(), |group, (on, name, n)| {
                group.child(
                    artoo_ui_kit::components::tab(
                        SharedString::from(format!("worktree-{on}")),
                        on == only_unstaged,
                    )
                    .child(artoo_ui_kit::components::tab_words(name, Some(n)))
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some(b) = this.branches() {
                                b.set_only_unstaged(on, cx);
                            }
                        },
                    )),
                )
            }),
        )
    }

    /// A comparison's tabs, `Commits 5 · Changes 1` (Design round 89, B2; its Design session, 2026-12-16): as the main
    /// line's (#208), which section fills the side panel, the diff staying the range or the commits picked. Commits
    /// opens its commits and folds Changes at the foot; Changes folds the commits at the top and opens the files. The
    /// lit one is the section open, so folding a section by its head turns the tabs too. Changes counts the files the
    /// diff shows.
    fn compare_tabs(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if !matches!(self.shown_page(), Some(Page::Compare(..))) {
            return None;
        }
        let b = self.branches()?;
        let commits = b.compare_count(cx)?;
        let changes = b.commits_folded(cx);
        let files = self.shown_diff(cx).map(|d| d.file_count());
        Some(
            [(false, "Commits", Some(commits)), (true, "Changes", files)]
                .into_iter()
                .fold(artoo_ui_kit::components::tabs(), |group, (on, name, n)| {
                    group.child(
                        artoo_ui_kit::components::tab(
                            SharedString::from(format!("compare-{name}")),
                            on == changes,
                        )
                        .child(artoo_ui_kit::components::tab_words(name, n))
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                if let Some(b) = this.branches() {
                                    b.set_commits_folded(on, cx);
                                }
                                this.rv().open_changes(on, true, true, cx);
                                cx.notify();
                            },
                        )),
                    )
                }),
        )
    }

    /// The main line's tabs, `Commits 10 · Changes 3` (#208): which of the two fills the side panel's column, the
    /// diff staying the commit picked; ⌃⇥ turns them over.
    fn main_tabs(&self, changes: bool, cx: &mut Context<Self>) -> gpui::Div {
        let files = self.shown_diff(cx).map(|d| d.files.len());
        [
            (false, "Commits", Some(self.commit_count(cx)), "Commits ⌃⇥"),
            (true, "Changes", files, "Changes ⌃⇥"),
        ]
        .into_iter()
        .fold(
            artoo_ui_kit::components::tabs(),
            |group, (on, name, n, tip)| {
                group.child(
                    artoo_ui_kit::components::tab(
                        SharedString::from(format!("section-{name}")),
                        on == changes,
                    )
                    .child(artoo_ui_kit::components::tab_words(name, n))
                    // ⌘ held: ⌃⇥ over the one it turns to (#193).
                    .relative()
                    .children(
                        (on != changes)
                            .then(|| artoo_ui_kit::keys::held_cap("⌃⇥"))
                            .flatten(),
                    )
                    .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                    .tooltip(move |_, cx| cx.new(|_| artoo_ui_kit::hover::Tip(tip)).into())
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.main_tab(on, cx)),
                    ),
                )
            },
        )
    }

    /// The main line's Changes tab or its Commits.
    pub(super) fn main_tab(&mut self, changes: bool, cx: &mut Context<Self>) {
        if let Some(b) = self.branches() {
            b.set_main_changes(changes, cx);
        }
        cx.notify();
    }

    /// ↑ ↓ in a request's Commits: another commit picked, nothing opened.
    pub(super) fn step_commit_pick(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(branches) = self.branches() {
            branches.step_pick(down, cx);
        }
    }

    /// ↵ in a request's Commits: the commit picked opens as a level under it, or the run picked
    /// as one diff.
    pub(super) fn open_commit_pick(&mut self, cx: &mut Context<Self>) {
        if let Some(picked) = self.branches().and_then(|b| b.picked(cx)) {
            self.pick(picked, cx);
        }
    }

    /// [ and ] on a request's or a branch's commit: the commit before or after it in time (the list is newest
    /// first). Whether the page was one.
    pub(super) fn step_item_commit(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let (Some(Page::RequestCommit(_, id)) | Some(Page::BranchCommit(_, id))) =
            self.shown_page()
        else {
            return false;
        };
        let Some(at) = self.commit_at(id, cx) else {
            return false;
        };
        let to = if forward {
            at.checked_sub(1)
        } else {
            (at + 1 < self.commit_count(cx)).then_some(at + 1)
        };
        if let Some(to) = to {
            self.pick(Selection::Commit(to), cx);
        }
        true
    }
}
