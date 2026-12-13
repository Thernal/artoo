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
        if let Some(Page::Branch(refname)) = self.shown_page()
            && let Some(b) = self.branches()
            && b.main_line(&refname, cx)
        {
            return Some(self.main_tabs(b.main_changes(cx), cx));
        }
        let at = self.page_section(cx)?;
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
                let label = match count(section).filter(|_| !tinted) {
                    Some(n) => format!("{} {n}", section.label()),
                    None => section.label().to_owned(),
                };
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
                    .child(label)
                    .when(tinted, |s| {
                        s.flex()
                            .items_center()
                            .gap(artoo_ui_kit::px(5.))
                            .child(artoo_ui_kit::fresh::tint(artoo_ui_kit::px(10.).into(), 10.))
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

    /// The working tree's views as its page's tabs (Design round 67, C2): All changes, Not staged only.
    fn worktree_tabs(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if !matches!(self.shown_page(), Some(Page::WorkingTree)) {
            return None;
        }
        let only_unstaged = match self.shown_diff(cx).as_deref().map(|d| &d.header) {
            Some(Header::WorkingTree {
                only_unstaged,
                since: None,
            }) => *only_unstaged,
            _ => return None,
        };
        Some(
            [(false, "All changes"), (true, "Not staged only")]
                .into_iter()
                .fold(artoo_ui_kit::components::tabs(), |group, (on, name)| {
                    group.child(
                        artoo_ui_kit::components::tab(
                            SharedString::from(format!("worktree-{on}")),
                            on == only_unstaged,
                        )
                        .child(name)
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
                let label = match n {
                    Some(n) => format!("{name} {n}"),
                    None => name.to_owned(),
                };
                group.child(
                    artoo_ui_kit::components::tab(
                        SharedString::from(format!("section-{name}")),
                        on == changes,
                    )
                    .child(label)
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
