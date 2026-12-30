//! The Changes section drawn (A9, A11, #22, #79, #157): its header in the side panel (`changes_section`: how far
//! the review is, the count), how far the review is with Mark all (X59), the path filter, the files'
//! total, and the files as a folder tree or a flat list — a file's box, status letter, name, words and +/−, a folder's box
//! and fold, a group's header (#22). What the tab puts on it comes in a `SectionLook` and a `ChangesLook`; a click
//! goes to the host (`ChangesEvent`), which also fades a tree's rows in and says the version a mark was made at.

use crate::changes::{FileItem, Group, folder_of};
use crate::diff_view::file_tag;
use crate::review::{ChangesEvent, Host, Review};
use crate::reviewed::State;
use artoo_core::git::{ChangeKind, FileDiff};
use artoo_core::storage;
use artoo_ui_kit::format::{self, plural};
use artoo_ui_kit::hover::{self, CutInTip, Hover, LONG, RowTip, Tip, TipOwned};
use artoo_ui_kit::panel::{self, Head, foot_share, open_share};
use artoo_ui_kit::{icons, motion, px, row, theme};
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, div, prelude::*,
};
use std::collections::HashSet;
use std::rc::Rc;

/// A tree row's start inside its 6 of margin, and a level's step (The Design's 9: a folder's glyph under the filter's,
/// a file under it 12 further).
const TREE_IN: f32 = 8.;
const TREE_STEP: f32 = 12.;

/// What the tab puts on the Changes list.
pub struct ChangesLook {
    /// The path filter has the keyboard (`path_filter`).
    pub filtering: bool,
    /// The working tree's commit message has the keyboard (`commit_box`).
    pub writing: bool,
    /// The file whose comment being written waits without the keyboard: a pencil on its row (#168).
    pub draft: Option<String>,
}

/// What the Changes section needs of the tab besides the review.
pub struct SectionLook {
    /// What the panel asks of it.
    pub ask: artoo_review_api::ChangesAsk,
    /// What goes on its list.
    pub list: ChangesLook,
}

/// The height of a flat list's row, 2 over the next (The Design's `.frow`).
const FLAT_ROW: f32 = 30.;

/// A flat list's words: the file's name, then its folder quiet, cut first.
fn named(name: String, dir: Option<String>, color: gpui::Rgba) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .child(div().min_w_0().text_color(color).name_in_tip().child(name))
        .children(dir.map(|d| {
            div()
                .flex_1()
                .min_w_0()
                .path_in_tip()
                .text_size(px(12.))
                .text_color(theme::faint())
                .child(d)
        }))
}

/// The Changes section's key in `storage::PANEL`: open or folded.
const OPEN_KEY: &str = "show_files";

/// A folder row's element id: its key, which no other row has. Two rows with one id share a press, so a click on
/// one of them was taken for nothing (folders of one depth with paths equally long did).
fn dir_row_id(path: &str) -> gpui::ElementId {
    gpui::ElementId::Name(format!("dir-{path}").into())
}

/// Whether the Changes section was left open.
pub fn changes_left_open() -> bool {
    storage::value(storage::PANEL, OPEN_KEY, storage::LAYOUT).is_none_or(|v| v != "false")
}

/// A click on file `ix`'s row: it alone, or with shift or ⌘ (Ctrl elsewhere) picked along with others (the owner,
/// 2026-12-23).
fn file_click(ix: usize, e: &gpui::ClickEvent) -> ChangesEvent {
    let how = artoo_ui_kit::picks::Click::of(&e.modifiers());
    if how.plain() {
        ChangesEvent::Pick(ix)
    } else {
        ChangesEvent::PickMore(ix, how)
    }
}

impl Review {
    /// Whether file `ix`'s row is lit in the tree: the one open, or one of those picked when several are.
    fn file_lit(&self, ix: usize) -> bool {
        if self.file_picks.is_empty() {
            self.file == ix
        } else {
            self.file_picks.contains(&ix)
        }
    }

    /// Whether the keys are on this row of the files island: the folder or group `cursor` (None: the file shown, no
    /// folder under the cursor), the island having the keyboard and the keys having moved there.
    fn keyed(&self, cursor: Option<&str>) -> bool {
        self.fcursor.as_deref() == cursor && artoo_ui_kit::focus::ringed(artoo_ui_kit::focus::FILES)
    }

    /// The Changes section `open` or folded; `keep`: as the user leaves it, not zen's for a while; `moves`: its rows
    /// fold with it (#56, 1).
    pub fn open_changes(&mut self, open: bool, keep: bool, moves: bool, cx: &mut Context<Self>) {
        self.changes_open = open;
        if keep {
            storage::set_value(storage::PANEL, OPEN_KEY, &open.to_string());
        }
        if moves {
            self.changes_motion.mark(OPEN_KEY);
            motion::redraw_after(cx);
        }
        cx.notify();
    }

    /// The side panel's Changes section while the diff has files: its header (how far the review is or the one
    /// file, the count) over the list; one file's does not open. With it whether it is open.
    pub fn changes_section(
        &self,
        look: SectionLook,
        host: Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, bool)> {
        let Some(diff) = self.diff.as_ref().filter(|d| !d.files.is_empty()) else {
            return self.changes_reading(look, host);
        };
        if self.staging() {
            return Some(self.worktree_sections(look, host, cx));
        }
        // One file's opens too, its file an item (round 72 B3).
        let one = diff.files.len() == 1;
        let folded = look.ask.held.unwrap_or(!self.changes_open);
        let summary = if one && look.ask.held.is_none() {
            diff.files[0].path().to_owned()
        } else {
            match self.review_progress() {
                Some((done, total)) => format!("{done} / {total} viewed"),
                None => plural(diff.file_count(), "file"),
            }
        };
        // Tree | List in the head while it is open, as the design has it (the owner, 2026-11-26); View ▾ has it too.
        // A new request's list has none: Design draws it flat.
        self.plain.set(look.ask.plain);
        self.lit.set(look.ask.lit);
        let list = self.options.list_files;
        let files_as = (!folded && !look.ask.plain).then(|| {
            let switch = |id: &'static str, word: &'static str, on: bool, to: bool| {
                let host = host.clone();
                let glyph = if to { "list" } else { "tree" };
                artoo_ui_kit::components::segment_glyph(id, glyph, on)
                    .tip(word)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        host.changes(ChangesEvent::ListFiles(to), cx)
                    })
            };
            let forms = artoo_ui_kit::controls::group()
                .child(switch("changes-tree", "Tree", !list, false))
                .child(switch("changes-list", "List", list, true));
            // Only what is left to view (the owner, 2026-12-30); View ▾ has it too.
            let unviewed = self.review_progress().map(|_| {
                let on = self.options.only_unviewed;
                let host = host.clone();
                let tip = match on {
                    true => "Show every file",
                    false => "Only files not viewed",
                };
                artoo_ui_kit::controls::group().child(
                    artoo_ui_kit::components::segment_glyph("changes-unviewed", "eye", on)
                        .tip(tip)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            host.changes(ChangesEvent::OnlyUnviewed(!on), cx)
                        }),
                )
            });
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .children(unviewed)
                .child(forms)
                .into_any_element()
        });
        // A comparison's tab names and counts it already: its list has a line, not a head (the owner, 2026-12-24).
        let mut files_as = files_as;
        let line = look.ask.held.map(|_| {
            let done = if self.all_reviewed() { " ✓" } else { "" };
            let said = artoo_ui_kit::hover::cut("changes-said", format!("{summary}{done}"));
            panel::line(
                said.into_any_element(),
                &look.ask.tag,
                files_as.take().into_iter().collect(),
            )
        });
        let header = Head {
            title: format!(
                "Changes{}{}",
                if self.all_reviewed() { " ✓" } else { "" },
                look.ask.tag
            ),
            // What changed since the version you read counts the request's files: those as they were are listed too.
            count: Some(
                (diff.file_count() + self.since.as_ref().map_or(0, |s| s.still.len())).to_string(),
            ),
            summary: Some(summary),
            end: files_as.into_iter().collect(),
            folded,
            opens: true,
            band: look.ask.band,
        };
        let rows = !folded || self.changes_motion.recent(OPEN_KEY);
        let (press, fold) = (host.clone(), host.clone());
        let section = div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, _, cx| {
                press.changes(ChangesEvent::Pressed, cx)
            })
            .child(match line {
                Some(line) => line.into_any_element(),
                None => panel::head("fold-changes", header, move |cx| {
                    fold.changes(ChangesEvent::Section, cx)
                })
                .into_any_element(),
            })
            .when(rows, |s| {
                s.child(self.render_changes(look.list, look.ask.foot, host, cx))
            });
        Some((
            match look.ask.foot {
                true => foot_share(section, "changes-foot", !folded).into_any_element(),
                false => open_share(section, "changes-open", !folded).into_any_element(),
            },
            !folded,
        ))
    }

    /// The Changes section while the diff is first read: its head as it will stand and still tints where its files
    /// will be (round 41), so the side panel keeps its sections as the diff comes. None with no diff on its way.
    fn changes_reading(&self, look: SectionLook, host: Rc<dyn Host>) -> Option<(AnyElement, bool)> {
        if self.diff.is_some() || self.diff_task.is_none() {
            return None;
        }
        let folded = look.ask.held.unwrap_or(!self.changes_open);
        let header = Head {
            title: format!("Changes{}", look.ask.tag),
            count: None,
            summary: None,
            end: Vec::new(),
            folded,
            opens: true,
            band: look.ask.band,
        };
        let foot = look.ask.foot;
        let section = div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(match look.ask.held {
                Some(_) => panel::line(div().into_any_element(), &look.ask.tag, Vec::new())
                    .into_any_element(),
                None => panel::head("fold-changes", header, move |cx| {
                    host.changes(ChangesEvent::Section, cx)
                })
                .into_any_element(),
            })
            .when(!folded, |s| {
                s.child(
                    div()
                        .px(px(12.))
                        .py(px(10.))
                        .child(motion::shimmer("changes-reading", if foot { 2 } else { 8 })),
                )
            });
        Some((
            match foot {
                true => foot_share(section, "changes-foot", !folded).into_any_element(),
                false => open_share(section, "changes-open", !folded).into_any_element(),
            },
            !folded,
        ))
    }

    /// The working tree's side as Design draws it (round 67 C2; its Design session, 2026-12-16): Not staged and
    /// Staged two sections, each with its fold and count, Staged there at 0 too; the path filter over both, under
    /// Not staged's head; the commit box at the foot. No review bar and no total line: the counts say it. Not staged
    /// only shows the one.
    fn worktree_sections(
        &self,
        look: SectionLook,
        host: Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> (AnyElement, bool) {
        let Some(diff) = self.diff.clone() else {
            return (div().into_any_element(), false);
        };
        let len = diff.files.len();
        let distinct = |r: std::ops::Range<usize>| {
            (diff.files[r].iter())
                .map(FileDiff::path)
                .collect::<HashSet<_>>()
                .len()
        };
        let grouped = diff.tags.unstaged.map(|n| n.min(len));
        let (not_staged, staged) = match grouped {
            Some(n) => (distinct(0..n), distinct(n..len)),
            None => (diff.file_count(), 0),
        };
        let (a, b) = self.worktree_ranges();
        let width = self.widths.width("changes");
        let counts = width <= 0. || width >= 240.;
        let draft = look.list.draft.clone();
        // Grouped, each section folds as its group; Not staged alone folds as Changes did.
        let folded_a = match grouped {
            Some(_) => self.collapsed.contains(Group::NotStaged.key()),
            None => !self.changes_open,
        };
        let folded_b = staged == 0 || self.collapsed.contains(Group::Staged.key());
        let list = self.options.list_files;
        let files_as = (!folded_a).then(|| {
            let switch = |id: &'static str, word: &'static str, on: bool, to: bool| {
                let host = host.clone();
                let glyph = if to { "list" } else { "tree" };
                artoo_ui_kit::components::segment_glyph(id, glyph, on)
                    .tip(word)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        host.changes(ChangesEvent::ListFiles(to), cx)
                    })
            };
            artoo_ui_kit::controls::group()
                .child(switch("changes-tree", "Tree", !list, false))
                .child(switch("changes-list", "List", list, true))
                .into_any_element()
        });
        let head_a = {
            let host = host.clone();
            panel::head(
                "fold-not-staged",
                Head {
                    title: format!("Not staged{}", look.ask.tag),
                    count: Some(not_staged.to_string()),
                    summary: None,
                    end: files_as.into_iter().collect(),
                    folded: folded_a,
                    opens: true,
                    band: None,
                },
                move |cx| match grouped {
                    Some(_) => host.changes(ChangesEvent::Fold(Group::NotStaged.key().into()), cx),
                    None => host.changes(ChangesEvent::Section, cx),
                },
            )
        };
        let head_b = grouped.map(|_| {
            let host = host.clone();
            panel::head(
                "fold-staged",
                Head {
                    title: "Staged".to_owned(),
                    count: Some(staged.to_string()),
                    summary: None,
                    end: Vec::new(),
                    folded: folded_b,
                    opens: true,
                    band: None,
                },
                move |cx| host.changes(ChangesEvent::Fold(Group::Staged.key().into()), cx),
            )
        });
        let open_b = head_b.is_some() && !folded_b;
        let filtering = !self.pfilter.trim().is_empty();
        let none_match = filtering && a.is_empty() && b.is_empty();
        let list_a = (!folded_a).then(|| {
            if none_match {
                return div()
                    .py(px(12.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child("No changed file matches.")
                    .into_any_element();
            }
            self.files_list(
                "files",
                a.clone(),
                false,
                counts,
                draft.clone(),
                host.clone(),
                cx,
            )
        });
        let list_b = open_b.then(|| {
            self.files_list(
                "files-staged",
                b.clone(),
                true,
                counts,
                draft,
                host.clone(),
                cx,
            )
        });
        let foot = self.render_commit_box(look.list.writing, &host, cx);
        // Each section as tall as its files, both shrinking to share the height when they are more; the room left
        // goes above the commit box (Design's `flex: 0 1 auto` sections and its grow).
        let section = |head: gpui::Stateful<gpui::Div>| {
            div()
                .flex()
                .flex_col()
                .flex_initial()
                .min_h_0()
                .overflow_hidden()
                .child(head)
        };
        let whole = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.widths.measure("changes"))
            .child(
                section(head_a)
                    .when(!folded_a || open_b, |s| {
                        s.child(self.filter_field(look.list.filtering, cx))
                    })
                    .children(list_a),
            )
            .children(head_b.map(|head| {
                div()
                    .flex()
                    .flex_col()
                    .flex_initial()
                    .min_h_0()
                    .child(panel::gap(false))
                    .child(section(head).children(list_b))
            }))
            .child(div().flex_1())
            .children(foot);
        (
            open_share(whole, "changes-open", true).into_any_element(),
            true,
        )
    }

    /// Items `range` of the files list, one uniform list (`staged`: the working tree's Staged, its own scroll).
    #[allow(clippy::too_many_arguments)]
    fn files_list(
        &self,
        id: &'static str,
        range: std::ops::Range<usize>,
        staged: bool,
        counts: bool,
        draft: Option<String>,
        host: Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let start = range.start;
        // As tall as its rows (a tree's 28, a flat list's 42, each 2 apart as The Design's `.cs-sec`), shrinking to share
        // the height: the list draws no height of its own.
        let tree = !self.flat() && self.pfilter.trim().is_empty();
        let tall = range.len() as f32 * if tree { 30. } else { 44. } + 6.;
        gpui::uniform_list(
            id,
            range.len(),
            cx.processor(move |this, r: std::ops::Range<usize>, _, cx| {
                let items = this.items();
                r.filter_map(|i| items.get(start + i))
                    .map(|item| {
                        let path = match item {
                            FileItem::File { ix, .. } => this.file_key(*ix).unwrap_or_default(),
                            FileItem::Dir { path, .. } => path.clone(),
                            FileItem::Group { group, .. } => group.key().to_owned(),
                            FileItem::Still { .. } => String::new(),
                        };
                        let row = this.render_file_item(item, counts, draft.as_deref(), &host, cx);
                        div().pb(px(2.)).child(host.tree_row(&path, row, cx))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(if staged {
            &self.staged_scroll
        } else {
            &self.file_scroll
        })
        .h(px(tall))
        .flex_shrink(1.)
        .min_h_0()
        .pb(px(6.))
        .into_any_element()
    }

    /// The working tree's two lists in the files' items: what is not staged and what is, each after its group's
    /// row; ungrouped, all of them the first.
    pub(crate) fn worktree_ranges(&self) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let items = self.items();
        let end = items.len();
        let at = |g: Group| {
            items
                .iter()
                .position(|i| matches!(i, FileItem::Group { group, .. } if *group == g))
        };
        match (at(Group::NotStaged), at(Group::Staged)) {
            (Some(a), Some(b)) => (a + 1..b, b + 1..end),
            (Some(a), None) => (a + 1..end, end..end),
            (None, Some(b)) => (0..0, b + 1..end),
            (None, None) => (0..end, end..end),
        }
    }

    /// The Changes section's body: how far the review is, the path filter, the files.
    pub fn render_changes(
        &self,
        look: ChangesLook,
        at_foot: bool,
        host: Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = self.items().len();
        // A file's +/− shows while the list has 240 px (#79).
        let width = self.widths.width("changes");
        let counts = width <= 0. || width >= 240.;
        let draft = look.draft;
        let foot = self.render_commit_box(look.writing, &host, cx);
        div()
            .relative()
            // At the panel's foot it is as tall as its files, else it takes the room there is.
            .when(!at_foot, |s| s.flex_1())
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.widths.measure("changes"))
            // `Filter by path` over three files where files are viewed (#209), or while it filters. No review bar and no
            // total line, as Design's side: the head counts the files, the Overview says how many are reviewed, ⌥⇧V
            // and the bar's Mark all viewed mark them.
            .when(
                !self.viewing()
                    || look.filtering
                    || !self.pfilter.is_empty()
                    || self.diff.as_ref().is_some_and(|d| d.files.len() > 3),
                |s| s.child(self.filter_field(look.filtering, cx)),
            )
            .children(self.total())
            .child(if count == 0 {
                div()
                    .when(!at_foot, |s| s.flex_1())
                    .py(px(10.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(match self.only_unviewed() && self.pfilter.is_empty() {
                        true => "Every file is viewed.",
                        false => "No changed file matches.",
                    })
                    .into_any_element()
            } else {
                // The files list proper: one uniform list, all rows of one height.
                gpui::uniform_list(
                    "files",
                    count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        let items = this.items();
                        range
                            .filter_map(|i| items.get(i))
                            .map(|item| {
                                let path = match item {
                                    FileItem::File { ix, .. } => {
                                        this.file_key(*ix).unwrap_or_default()
                                    }
                                    FileItem::Dir { path, .. } => path.clone(),
                                    FileItem::Group { group, .. } => group.key().to_owned(),
                                    FileItem::Still { ix, .. } => (this.since.as_ref())
                                        .and_then(|s| s.still.get(*ix))
                                        .map(|f| f.path.clone())
                                        .unwrap_or_default(),
                                };
                                let row = this.render_file_item(
                                    item,
                                    counts,
                                    draft.as_deref(),
                                    &host,
                                    cx,
                                );
                                // 2 apart, as The Design's `.cs-sec`.
                                div().pb(px(2.)).child(host.tree_row(&path, row, cx))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.file_scroll)
                .map(|list| match at_foot {
                    true => list.with_sizing_behavior(gpui::ListSizingBehavior::Infer),
                    false => list.flex_1(),
                })
                .pb(px(6.))
                .into_any_element()
            })
            .children(foot)
            .into_any_element()
    }

    /// The whole diff's files and lines over the list (the owner, 2026-12-29: how much there is in all).
    fn total(&self) -> Option<gpui::Div> {
        let files = &self.diff.as_ref().filter(|d| !d.files.is_empty())?.files;
        let (added, removed) =
            (files.iter()).fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
        Some(
            div()
                .flex_none()
                .h(px(24.))
                .mb(px(2.))
                .pl(px(18.))
                .pr(px(16.))
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(artoo_ui_kit::format::plural(files.len(), "file"))
                .child(line_counts(added, removed)),
        )
    }

    fn render_file_item(
        &self,
        item: &FileItem,
        counts: bool,
        draft: Option<&str>,
        host: &Rc<dyn Host>,
        cx: &App,
    ) -> AnyElement {
        let Some(diff) = &self.diff else {
            return div().into_any_element();
        };
        let tree = !self.flat() && self.pfilter.trim().is_empty();
        // A file's row: its status and name always, its +/− while the list has 240 px (#79); its
        // tooltip the whole path.
        match item {
            FileItem::File { ix, depth } if tree => {
                let file = &diff.files[*ix];
                let ix = *ix;
                let name = file
                    .path()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let done = self.review_state(ix) == Some(State::Done);
                let (menu, pick) = (host.clone(), host.clone());
                div()
                    .w_full()
                    .h(px(28.))
                    .px(px(8.))
                    .child(
                        row(("file", ix), self.file_lit(ix))
                            .h(px(artoo_ui_kit::height::ROW))
                            .gap_2()
                            .pl(px(TREE_IN + *depth as f32 * TREE_STEP))
                            // The keys on it: Design's focus ring inside its edge, until the pointer moves.
                            .when(
                                self.file == ix && self.keyed(None),
                                artoo_ui_kit::components::focus_ring,
                            )
                            .when(done, |s| s.text_color(theme::muted()))
                            .children(self.row_box(ix, host, cx))
                            // Its type's glyph, its change the name's colour (Design's Linear rows).
                            .child(icons::file_icon(file.path(), 14.))
                            .map(|s| {
                                let name = div()
                                    .min_w_0()
                                    .when(self.file == ix, |s| {
                                        s.font_weight(gpui::FontWeight::MEDIUM)
                                    })
                                    .text_color(name_color(file, done))
                                    .name_in_tip()
                                    .child(name);
                                // Changed since the version you read: said beside the name (#187).
                                match self.ticked_chip(ix) {
                                    Some(chip) => s
                                        .child(name.flex_shrink(1.))
                                        .child(chip)
                                        .child(div().flex_1()),
                                    None => s.child(name.flex_1()),
                                }
                            })
                            .children(draft_mark(file.path(), draft))
                            .children(self.pick_mark(file.path()))
                            .children(generated_tag(self.root.as_deref(), file))
                            .children(file_tag(diff.tags.row_word(ix)).filter(|_| !self.staging()))
                            .when(counts, |s| s.child(stats(file)))
                            .row_tip(self.file == ix, change_tip(file))
                            .on_mouse_down(
                                MouseButton::Right,
                                move |event: &MouseDownEvent, _, cx| {
                                    menu.changes(
                                        ChangesEvent::Menu {
                                            ix,
                                            at: event.position,
                                        },
                                        cx,
                                    )
                                },
                            )
                            .on_click(move |e: &gpui::ClickEvent, _, cx| {
                                pick.changes(file_click(ix, e), cx)
                            }),
                    )
                    .into_any_element()
            }
            FileItem::File { ix, .. } => self.render_file_row(*ix, counts, draft, host, cx),
            FileItem::Still { ix, depth } => self.render_still(*ix, *depth, counts, host),
            FileItem::Group {
                group,
                count,
                folded,
            } => self.render_group(*group, *count, *folded, tree, host),
            FileItem::Dir {
                path,
                name,
                depth,
                collapsed,
            } => {
                let (target, host) = (path.clone(), host.clone());
                // Its files viewed or not, in its menu and by its box (the owner, 2026-12-29).
                let mark = self.folder_box(path, &host);
                let menu = (self.review_scope.is_some() && !self.staging())
                    .then(|| (folder_of(path).to_owned(), host.clone()));
                div()
                    .w_full()
                    .h(px(28.))
                    .px(px(8.))
                    .child(
                        row(
                            dir_row_id(path),
                            self.fcursor.as_deref() == Some(path.as_str()),
                        )
                        .when(self.keyed(Some(path)), artoo_ui_kit::components::focus_ring)
                        .h(px(artoo_ui_kit::height::ROW))
                        .gap_2()
                        .pl(px(TREE_IN + *depth as f32 * TREE_STEP))
                        // A row's ink, as The Design's `.crow`.
                        .text_color(theme::body())
                        .children(mark)
                        // Its own icon says how it stands, no chevron (the owner, 2026-12-29).
                        .child(
                            icons::icon(if *collapsed { "folder" } else { "folder-open" })
                                .flex_none()
                                .size(px(16.))
                                .text_color(theme::body()),
                        )
                        .child(
                            hover::path(
                                gpui::SharedString::from(format!("dir-name-{path}")),
                                name.clone(),
                            )
                            .flex_1(),
                        )
                        .when_some(menu, |s, (folder, host)| {
                            s.on_mouse_down(
                                MouseButton::Right,
                                move |event: &MouseDownEvent, _, cx| {
                                    host.changes(
                                        ChangesEvent::FolderMenu {
                                            folder: folder.clone(),
                                            at: event.position,
                                        },
                                        cx,
                                    )
                                },
                            )
                        })
                        // Every click turns it, however fast they come (the owner, 2026-12-29).
                        .on_click(move |_: &ClickEvent, _, cx| {
                            host.changes(ChangesEvent::Fold(target.clone()), cx)
                        }),
                    )
                    .into_any_element()
            }
        }
    }

    /// A group's header (#22), as a section's of the side panel: its fold, its name and how many
    /// files it holds; a click folds or opens it. The flat list's rows are taller, and so is it.
    fn render_group(
        &self,
        group: Group,
        count: usize,
        folded: bool,
        tree: bool,
        host: &Rc<dyn Host>,
    ) -> AnyElement {
        let (key, host) = (group.key(), host.clone());
        div()
            .w_full()
            .h(px(if tree { 28. } else { 42. }))
            .px(px(8.))
            .flex()
            .items_end()
            .child(
                row(
                    ("group", group as usize),
                    self.fcursor.as_deref() == Some(key),
                )
                .when(self.keyed(Some(key)), artoo_ui_kit::components::focus_ring)
                .h(px(artoo_ui_kit::fold::BAND))
                .p(px(0.))
                .child(
                    artoo_ui_kit::components::fold_head(
                        group.name(),
                        Some(count.to_string()),
                        Some(folded),
                    )
                    .flex_1(),
                )
                .on_click(move |_: &ClickEvent, _, cx| {
                    host.changes(ChangesEvent::Fold(key.to_owned()), cx)
                }),
            )
            .into_any_element()
    }

    /// A file of the flat list: its name, its folder quiet after it (The Design's `.frow`), its +/− when `counts`.
    fn render_file_row(
        &self,
        ix: usize,
        counts: bool,
        draft: Option<&str>,
        host: &Rc<dyn Host>,
        cx: &App,
    ) -> AnyElement {
        let Some(file) = self.diff.as_ref().and_then(|d| d.files.get(ix)) else {
            return div().into_any_element();
        };
        let tag = self.diff.as_ref().and_then(|d| d.tags.row_word(ix));
        let done = self.review_state(ix) == Some(State::Done);
        let path = file.path();
        let (dir, name) = match path.rsplit_once('/') {
            Some((dir, name)) => (Some(dir.to_owned()), name.to_owned()),
            None => (None, path.to_owned()),
        };
        let (menu, pick) = (host.clone(), host.clone());
        // A new request's rows are Design's, as its commits over them: the name and its counts, its folder under them.
        let plain = self.plain.get();
        let on = if self.file_picks.is_empty() {
            self.file == ix && self.lit.get()
        } else {
            self.file_picks.contains(&ix)
        };
        let height = if plain { 54. } else { FLAT_ROW };
        let item = row(("file", ix), on)
            .when(on && self.keyed(None), artoo_ui_kit::components::focus_ring)
            .h(px(height))
            .gap_2()
            .when(done, |s| s.text_color(theme::muted()))
            .when(!plain, |s| {
                s.children(self.row_box(ix, host, cx))
                    .child(icons::file_icon(path, 14.))
            })
            .map(|s| match plain {
                true => s.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .when(on, |s| s.font_weight(gpui::FontWeight::MEDIUM))
                                        .text_color(if on { theme::text() } else { theme::body() })
                                        .name_in_tip()
                                        .child(name),
                                )
                                .when(counts, |s| s.child(stats(file))),
                        )
                        .children(dir.map(|d| {
                            div()
                                .path_in_tip()
                                .text_size(px(12.))
                                .text_color(theme::faint())
                                .child(d)
                        })),
                ),
                false => s.child(named(name, dir, name_color(file, done))),
            })
            .children(self.ticked_chip(ix))
            .children(draft_mark(path, draft))
            .children(self.pick_mark(path))
            .children(generated_tag(self.root.as_deref(), file))
            .children(file_tag(tag).filter(|_| !self.staging()))
            .when(counts && !plain, |s| s.child(stats(file)))
            .row_tip(on, change_tip(file))
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                menu.changes(
                    ChangesEvent::Menu {
                        ix,
                        at: event.position,
                    },
                    cx,
                )
            })
            .on_click(move |e: &gpui::ClickEvent, _, cx| pick.changes(file_click(ix, e), cx));
        div()
            .w_full()
            // The list puts a row 2 under the one before.
            .h(px(if plain { height + 2. } else { height }))
            .px(px(8.))
            .when(plain, |s| s.py(px(1.)))
            .child(item)
            .into_any_element()
    }

    /// A file as it was at the version you read: its row dimmed, no box of its own to tick, a click its place in all
    /// the changes.
    fn render_still(
        &self,
        ix: usize,
        depth: usize,
        counts: bool,
        host: &Rc<dyn Host>,
    ) -> AnyElement {
        let Some(since) = &self.since else {
            return div().into_any_element();
        };
        let Some(file) = since.still.get(ix) else {
            return div().into_any_element();
        };
        let (path, host) = (file.path.clone(), host.clone());
        let (dir, name) = match file.path.rsplit_once('/') {
            Some((dir, name)) => (Some(dir.to_owned()), name.to_owned()),
            None => (None, file.path.clone()),
        };
        let tree = !self.flat() && self.pfilter.trim().is_empty();
        div()
            .w_full()
            .h(px(if tree { 28. } else { FLAT_ROW }))
            .px(px(8.))
            .child(
                row(("still", ix), false)
                    .h(px(if tree {
                        artoo_ui_kit::height::ROW
                    } else {
                        FLAT_ROW
                    }))
                    .gap_2()
                    .when(tree, |s| s.pl(px(TREE_IN + depth as f32 * TREE_STEP)))
                    .child(artoo_ui_kit::components::checkbox(false))
                    .child(icons::file_icon(&file.path, 14.))
                    .child(
                        named(name, dir.filter(|_| !tree), change_color(file.change)).opacity(0.5),
                    )
                    .when(counts, |s| {
                        s.child(line_counts(file.added, file.removed).opacity(0.5))
                    })
                    .row_tip(
                        false,
                        format!("{} \u{b7} not changed since v{}", file.path, since.version),
                    )
                    .on_click(move |_: &ClickEvent, _, cx| {
                        host.changes(ChangesEvent::Still(path.clone()), cx)
                    }),
            )
            .into_any_element()
    }

    /// What a file's box says on a long hover: when it was marked, at which version (X59).
    fn review_said(&self, ix: usize, state: State, host: &Rc<dyn Host>, cx: &App) -> String {
        let when = self.marked_when(ix);
        let at = when.map(|(time, head)| {
            let version = head
                .and_then(|h| host.version_of(h, cx))
                .map(|number| format!(" at v{number},"))
                .unwrap_or_default();
            format!("{version} {}", format::ago(time))
        });
        if state == State::Answered {
            return "The agent answered here since you viewed it  V".into();
        }
        if self.viewing() {
            return match (state, at) {
                (State::Open, _) => "Viewed  V".into(),
                (State::Done, Some(at)) => format!("Viewed{at} — click to untick  ⇧V"),
                (State::Done, None) => "Viewed — click to untick  ⇧V".into(),
                (State::Stale | State::Answered, _) => "Changed since you ticked it  V".into(),
            };
        }
        match (state, at) {
            (State::Open, _) => "Mark as viewed  ⇧V".into(),
            (State::Done, Some(at)) => format!("Viewed{at} — click to unmark  ⇧V"),
            (State::Done, None) => "Viewed — click to unmark  ⇧V".into(),
            (State::Stale, Some(at)) => format!("Changed since you viewed it{at}  V"),
            (State::Stale | State::Answered, _) => "Changed since you marked it  V".into(),
        }
    }

    /// The box at the left of a file row; a click marks or unmarks without opening the file.
    /// A file's box: in the working tree its staging (`commit_box`), elsewhere its review mark.
    fn row_box(&self, ix: usize, host: &Rc<dyn Host>, cx: &App) -> Option<AnyElement> {
        match self.staging() {
            true => self.stage_box(ix, host),
            false => (self.review_box(ix, host, cx)).map(IntoElement::into_any_element),
        }
    }

    /// A folder's box: ticked when every file under it is, a line in it when some are; staging in the working tree.
    fn folder_box(&self, path: &str, host: &Rc<dyn Host>) -> Option<AnyElement> {
        let folder = folder_of(path).to_owned();
        let files = self.files_under(&folder);
        let staging = self.staging();
        if files.is_empty() || !staging && self.review_scope.is_none() {
            return None;
        }
        let ticked = |ix: &&usize| match staging {
            true => self.staged(**ix),
            false => self.review_state(**ix) == Some(State::Done),
        };
        let done = files.iter().filter(ticked).count();
        let all = done == files.len();
        let said = match (staging, all) {
            (true, true) => "Unstage the folder",
            (true, false) => "Stage the folder",
            (false, true) => "Viewed \u{2014} click to untick the folder",
            (false, false) => "Mark the folder viewed",
        };
        let paths: Vec<String> = (self.diff.iter())
            .flat_map(|d| files.iter().filter_map(|&ix| d.files.get(ix)))
            .map(|f| f.path().to_owned())
            .collect();
        let host = host.clone();
        Some(
            div()
                .id(gpui::ElementId::Name(format!("dir-box-{path}").into()))
                .flex_none()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(match done > 0 && !all {
                    true => artoo_ui_kit::components::checkbox(false)
                        .child(div().w(px(8.)).h(px(2.)).rounded_full().bg(theme::accent())),
                    false => artoo_ui_kit::components::checkbox(all),
                })
                .tooltip_show_delay(LONG)
                .tooltip(move |_, cx| cx.new(|_| TipOwned(said.into())).into())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let event = match staging {
                        true => ChangesEvent::Stage {
                            paths: paths.clone(),
                            on: !all,
                        },
                        false => ChangesEvent::ToggleFolder(folder.clone()),
                    };
                    host.changes(event, cx)
                })
                .into_any_element(),
        )
    }

    fn review_box(
        &self,
        ix: usize,
        host: &Rc<dyn Host>,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        let state = self.review_state(ix)?;
        let said: gpui::SharedString = self.review_said(ix, state, host, cx).into();
        let viewing = self.viewing();
        // The kit's checkbox at rest (`components::checkbox`), 14 and a hairline.
        let empty = theme::overlay(22);
        let (border, fill, glyph) = match state {
            State::Open => (empty, None, ""),
            State::Done => (theme::accent(), Some(theme::accent()), "✓"),
            // Viewed: unticked, `↻` beside its name (#209).
            State::Stale if viewing => (empty, None, ""),
            State::Stale => (theme::warning(), None, "↻"),
            State::Answered => (theme::agent(), None, "↻"),
        };
        let host = host.clone();
        Some(
            div()
                .id(("review-box", ix))
                .flex_none()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(artoo_ui_kit::tokens::RADIUS_XS))
                .border_1()
                .border_color(border)
                .when_some(fill, |s, c| s.bg(c))
                .text_size(px(9.))
                .font_weight(FontWeight::BOLD)
                .text_color(if state == State::Done {
                    theme::on_accent()
                } else if state == State::Answered {
                    theme::agent()
                } else {
                    theme::warning()
                })
                .cursor_pointer()
                .hover(|s| s.border_color(theme::text()))
                .tooltip_show_delay(LONG)
                .tooltip(move |_, cx| cx.new(|_| TipOwned(said.clone())).into())
                // A new mark pops in (#56, 12).
                .child(motion::appear(
                    div().child(glyph),
                    ("review-tick", state as usize),
                    motion::FAST,
                    |tick, v| tick.opacity(v),
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_: &ClickEvent, _, cx| {
                    host.changes(ChangesEvent::ToggleReviewed(ix), cx)
                }),
        )
    }
}

/// On file `path`'s row: a pencil while a comment written there (`draft`) waits without the keyboard (#168).
fn draft_mark(path: &str, draft: Option<&str>) -> Option<AnyElement> {
    (draft == Some(path)).then(|| {
        div()
            .id("draft-mark")
            .flex_none()
            .child(
                icons::icon("pencil")
                    .size(px(13.))
                    .text_color(theme::focus()),
            )
            .tooltip_show_delay(LONG)
            .tooltip(|_, cx| cx.new(|_| Tip("A comment being written")).into())
            .into_any_element()
    })
}

/// "generated" beside a lock or generated file, as the repository at `root` says (#205).
fn generated_tag(root: Option<&std::path::Path>, file: &FileDiff) -> Option<gpui::Div> {
    artoo_core::generated::is_generated_in(root, file.path()).then(|| {
        div()
            .flex_none()
            .text_size(px(10.))
            .text_color(theme::faint())
            .child("generated")
    })
}

/// A file's added and removed line counts.
fn stats(file: &FileDiff) -> impl IntoElement + use<> {
    line_counts(file.added, file.removed)
}

/// A file's name in its change's colour, half toward the body's, as Design's Linear rows: added green, modified
/// blue, deleted red; once reviewed, muted.
fn name_color(file: &FileDiff, reviewed: bool) -> gpui::Rgba {
    if reviewed {
        return theme::muted();
    }
    change_color(file.change)
}

fn change_color(change: ChangeKind) -> gpui::Rgba {
    toward_body(match change {
        ChangeKind::Added => theme::added(),
        ChangeKind::Modified => theme::info(),
        ChangeKind::Deleted => theme::removed(),
        ChangeKind::Renamed | ChangeKind::Copied => theme::renamed(),
        ChangeKind::TypeChanged => theme::warning(),
    })
}

/// `kind` 52 % over the body's ink, as Design mixes a file's name (`color-mix(… 52%, var(--fg-body))`).
pub(crate) fn toward_body(kind: gpui::Rgba) -> gpui::Rgba {
    let (body, t) = (theme::body(), 0.52);
    gpui::Rgba {
        r: kind.r * t + body.r * (1. - t),
        g: kind.g * t + body.g * (1. - t),
        b: kind.b * t + body.b * (1. - t),
        a: 1.,
    }
}

/// Lines added and removed, green and red, each only when there are some.
fn line_counts(added: usize, removed: usize) -> gpui::Div {
    div()
        .flex()
        .gap_2()
        .text_size(px(12.))
        .when(added > 0, |s| {
            s.child(div().text_color(theme::added()).child(format!("+{added}")))
        })
        .when(removed > 0, |s| {
            s.child(
                div()
                    .text_color(theme::removed())
                    .child(format!("−{removed}")),
            )
        })
}

/// What a long hover on a file's name says: its change, its whole path, its +/−.
fn change_tip(file: &FileDiff) -> String {
    format!(
        "{} · {} · +{} −{}",
        status_word(file.change, file.old_path.as_deref()),
        file.path(),
        file.added,
        file.removed
    )
}

/// What a status letter stands for.
fn status_word(change: ChangeKind, old: Option<&str>) -> String {
    match change {
        ChangeKind::Added => "Added".into(),
        ChangeKind::Deleted => "Deleted".into(),
        ChangeKind::Renamed => format!("Renamed from {}", old.unwrap_or_default()),
        ChangeKind::Copied => format!("Copied from {}", old.unwrap_or_default()),
        ChangeKind::TypeChanged => "Type changed".into(),
        ChangeKind::Modified => "Modified".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, Render, TestAppContext, Window, point};
    use std::cell::RefCell;

    /// Folder rows drawn as the tree draws them, one under another, saying which was clicked.
    struct Folders {
        paths: [&'static str; 3],
        clicked: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Render for Folders {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().children(self.paths.map(|path| {
                let clicked = self.clicked.clone();
                row(dir_row_id(path), false)
                    .h(gpui::px(20.))
                    .on_click(move |_, _, _| clicked.borrow_mut().push(path))
            }))
        }
    }

    #[gpui::test]
    fn every_folder_row_takes_its_own_click(cx: &mut TestAppContext) {
        // Paths equally long at one depth.
        let paths = ["core/data", "core/main", "core/test"];
        let clicked = Rc::new(RefCell::new(Vec::new()));
        let heard = clicked.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Folders {
            paths,
            clicked: heard,
        });
        cx.run_until_parked();
        for at in 0..paths.len() {
            let y = 10. + 20. * at as f32;
            cx.simulate_click(point(gpui::px(10.), gpui::px(y)), Modifiers::none());
        }
        assert_eq!(*clicked.borrow(), paths);
    }
}
