//! The review (#165 stage 4): the diff on screen and how it is read (its files and rows, the find over it, the
//! marks of files read, the annotations), an entity the tab holds (`Workspace::review`). It loads and builds in
//! its own tasks and says what came (`ReviewEvent`); the tab follows. It draws its rows and the files' headers
//! itself, with what the tab gives it (`Host`): the rows other features pin, what a line's and a file's events do.

use crate::diff::{Diff, Header, Notice};
use crate::diff_view::{self, CODE_SIZE, DIFF_ROW, RowStyle};
use crate::pins::Pins;
use crate::select::Sel;
use artoo_core::git::{DiffSettings, FileDiff};
use artoo_core::rows::{self, FileData, Row};
use artoo_core::storage::{DiffMode, Settings, ViewOptions};
use artoo_review_api::Source;
use artoo_ui_kit::{ISLAND_RADIUS, motion, px, theme};
use gpui::{
    App, Context, ListAlignment, ListState, ScrollStrategy, ScrollWheelEvent, Task,
    UniformListScrollHandle, canvas, div, list, prelude::*,
};
use std::cell::Cell as Shared;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub use artoo_review_api::Opt;

/// Where the diff's top is: the file, the line (and whether on the old side) of the nearest row
/// that has one, how far into that row.
pub type Anchor = (usize, Option<(u32, bool)>, gpui::Pixels);

pub struct Review {
    /// The repository's folder, a copy of the tab's (`Workspace::root`): the marks' keys, blame.
    pub root: Option<PathBuf>,
    /// The app's settings, a copy the tab keeps equal to its own (`Workspace::save_settings`): how code is
    /// drawn (its zoom, the marks of changed words), generated files folded.
    pub settings: Settings,
    /// Advance of one code character, measured on the first render and again in another face.
    pub char_width: f32,
    /// How the diff and its files are shown: split or unified, wrap, context, whitespace, the files as a list,
    /// one file at a time, reviewed files folded.
    pub options: ViewOptions,
    /// The Changes list's path filter.
    pub pfilter: String,
    /// The Changes list's keyboard cursor: the key of the file or folder it is on.
    pub fcursor: Option<String>,
    /// The comment marks of the open file's gutter (`pins.rs`).
    pub notes: Vec<diff_view::LineNote>,
    /// How changed images are shown (`image_view.rs`).
    pub images: crate::image_view::Images,
    /// How changed documents are read (`md_page.rs`); its files read as Source are every viewer's.
    pub page: crate::md_page::Page,
    /// The ways a changed file is looked at besides its text diff, in their order (`artoo_review_api::viewers`): the
    /// page's and the images' until the tab's review is given every one offered.
    pub viewers: Vec<artoo_review_api::viewers::Viewer>,
    /// The annotation column (who wrote each line) is on, and what blame said of the open file.
    pub annotate: bool,
    pub annotations: Vec<diff_view::AnnCell>,
    pub annot_task: Option<Task<()>>,
    /// Blame for a long hover on a line number (D19), and the tip shown.
    pub blames: crate::annotate::Blames,
    pub blame_tip: Option<crate::annotate::BlameTip>,
    /// A file the diff does not change, shown in its place (D18), and its read.
    pub file_view: Option<crate::file_view::FileView>,
    pub file_reading: crate::file_view::Reading,
    /// Code shows a file on screen (the tab says it each frame): only then does the find count in `file_view`, which
    /// stays read while another page — a request's diff — is shown (#248).
    pub code_shown: bool,
    /// The marks of files read, and the scope and file fingerprints of the open diff.
    pub reviewed: std::rc::Rc<std::cell::RefCell<crate::reviewed::Store>>,
    /// The card that comes up when the last file of a diff is marked reviewed.
    pub done_card: bool,
    pub review_scope: Option<String>,
    pub fps: Vec<u64>,
    /// Each file's fingerprint as marks were made before #182: an older mark still counts.
    pub legacy_fps: Vec<u64>,
    /// Each file read in another reading of the same change (#182).
    pub crossed: Vec<bool>,
    /// Generated files the reader asked to see in full.
    pub unfolded: HashSet<String>,
    /// The diff is narrower than 700 px: it is drawn unified whatever the option says.
    pub narrow: bool,
    /// The diff is narrower than 600 px: a comment's secondary buttons keep only their icon, the
    /// keycaps go and its indent gives way (#69).
    pub tight: bool,
    /// Where the toolbar's View ▾ was last drawn: its menu hangs from it.
    pub view_button: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// The toolbar's widths as last drawn: what folds into View ▾ (#187).
    pub tools: Rc<crate::toolbar::ToolRoom>,
    /// The diff is what changed since the version you read of a request, as the tab said (#187).
    pub since: Option<artoo_review_api::SinceRead>,
    /// The line number being typed for a quick comment.
    pub goline: Option<String>,
    /// The line a range after `c` started at (⇧↑↓, #191): the marker's line is its other end.
    pub goline_anchor: Option<u32>,
    /// The diff row the `c` marker stands on.
    pub goline_row: Option<usize>,
    pub jump_line: Option<(u32, bool)>,
    /// The jump shows the whole function around its line (#46 C).
    pub jump_whole: bool,
    pub diff: Option<Arc<Diff>>,
    pub file: usize,
    /// The files picked with shift, ⌘ or ⌘A, by their place in `diff`: lit in place of the one open.
    pub file_picks: artoo_ui_kit::picks::Picks<usize>,
    /// Folders closed in the file tree.
    pub collapsed: HashSet<String>,
    /// The Changes list's rows as last built, and what they were built from (`Review::items`): a diff of thousands of
    /// files is not laid out as a tree again at every frame (#249).
    /// Changes drawn as a new request's (Design's): one flat list, no boxes, no file glyphs, no Tree | List. Set
    /// each time the side panel draws the section.
    pub plain: std::cell::Cell<bool>,
    /// The diff is on screen: the file it shows is lit in the Changes list (`changes_view`).
    pub lit: std::cell::Cell<bool>,
    pub items_built: std::cell::RefCell<
        Option<(
            crate::lists::ItemsOf,
            std::rc::Rc<Vec<crate::changes::FileItem>>,
        )>,
    >,
    /// The selected text of the open diff, and whether the button is down (a drag extends it).
    pub sel: Option<Sel>,
    pub selecting: bool,
    /// What a double or triple click took, a drag or ⇧-click from it growing by its unit (#250).
    pub sel_unit: Option<(artoo_core::select::Unit, Sel)>,
    /// The find bar's text over the open diff, and what it looks for.
    pub dfind: Option<String>,
    pub dterms: Arc<artoo_core::search::Terms>,
    /// ⌘F's `.*`: the text is a regular expression (#113); what is wrong with it, when it is.
    pub dfind_regex: bool,
    /// ⌘F's `Aa` and `W`: the case matched, whole words only.
    pub dfind_case: bool,
    pub dfind_word: bool,
    pub dfind_error: Option<String>,
    /// The find bar's field: its caret, selection and undo.
    pub find_area: artoo_ui_kit::input::Area,
    /// The path filter's field (`path_filter`), and whether it is open to take the keyboard: pressed, or ⌥⌘P.
    pub filter_area: artoo_ui_kit::input::Area,
    pub filter_open: bool,
    /// The working tree's commit at the foot of its Changes (`commit_box`).
    pub commit: crate::commit_box::CommitBox,
    /// Its lists' widths: the Changes list's (`changes`).
    pub widths: artoo_ui_kit::room::Widths,
    /// The field of the line typed after `c`.
    pub goline_area: artoo_ui_kit::input::Area,
    /// The repository's search (⌥⌘F, `find_files`): its words and what it found, kept while its window is closed.
    pub ffind: Option<crate::find_files::FindFiles>,
    /// Rows where a change begins, and the one stepped to (F7).
    pub changes: Vec<usize>,
    pub change_at: Option<usize>,
    /// Rows of the open diff that hold the find text, and the one stepped to.
    pub matches: Vec<usize>,
    pub match_at: usize,
    /// The find's hits in the file read in Code (#206), each by its line: a line holding it twice is here twice,
    /// as The Design's 111 counts them (`4/5`).
    pub file_matches: Vec<usize>,
    /// The declarations of a name ⌘-clicked or F12'd in Code's file, open under its line (#207).
    pub peek: Option<crate::names::Peek>,
    /// The repository's names, read once at the first peek, for the folder they were read in; and their read.
    pub names: Option<(PathBuf, Arc<artoo_core::symbols::Names>)>,
    pub names_reading: Option<Task<()>>,
    /// The name under the pointer in Code's file: its line (0-based) and bytes; and whether ⌘ is held, which
    /// underlines it (#207).
    pub pointed: Option<(usize, std::ops::Range<usize>)>,
    pub cmd: bool,
    /// How many columns a tab is in this project (`.editorconfig`, #205).
    pub tab: usize,
    /// Each commit's files by their fingerprints, read when its row asks how much of it you viewed (#209).
    pub commit_fps: HashMap<git2::Oid, Vec<(String, u64)>>,
    /// Those being read.
    pub commit_fps_reading: Option<Task<()>>,
    /// How much of each commit read you viewed, as of the marks' generation and the commits read then.
    pub viewed_counts: ((u64, usize), HashMap<git2::Oid, (usize, usize)>),
    /// ⌃G's `Line` in Code's file head, as typed (#207).
    pub file_line: Option<String>,
    /// The line (0-based) of Code's file gone to last: tinted.
    pub file_target: Option<usize>,
    /// Said above the diff when it changed under the user.
    pub notice: Option<Notice>,
    /// Scroll position (file path, offset) to put back once the reloaded file is laid out.
    pub restore_scroll: Option<(String, gpui::ListOffset)>,
    /// The selected file, built in the background.
    pub data: Option<Arc<FileData>>,
    /// `data` laid out for `options`.
    pub rows: Vec<Row>,
    /// Every file of the diff in one scroll (`stack.rs`); `None` while files are shown one at a
    /// time.
    pub stack: Option<crate::stack::Stack>,
    /// Unchanged runs of the selected file the user opened.
    pub expanded: HashSet<usize>,
    /// Comments folded, and which of them are open.
    pub folds: crate::folds::Folds,
    pub diff_list: ListState,
    /// Horizontal scroll of the diff, in pixels.
    pub offset: f32,
    /// Width of the diff body at the last paint.
    pub body_width: Rc<Shared<f32>>,
    pub file_scroll: UniformListScrollHandle,
    /// The working tree's Staged section's list (its side as Design's two sections).
    pub staged_scroll: UniformListScrollHandle,
    pub diff_task: Option<Task<()>>,
    pub view_task: Option<Task<()>>,
    /// The tab as its parts reach it, once the review's are made (`install`): a press in a field of the column
    /// asks it for the keyboard. Weak: the tab's services hold the review.
    pub frame: Option<std::rc::Weak<dyn artoo_shell_api::Frame>>,
    /// The side panel's Changes section is open (⌥⌘2), as the user left it (`changes_view::changes_left_open`) or
    /// folded for zen a while.
    pub changes_open: bool,
    /// Its toggle's mark: its rows stay drawn while it folds.
    pub changes_motion: motion::Marks,
}

impl Review {
    /// A tab's review, nothing shown yet: the app's `settings` (the tab keeps its copy equal to its own), the view's
    /// options and the marks of what is reviewed as last saved.
    /// What the decorators say beside `file`'s name (`artoo_review_api::decorations`).
    pub fn badges(&self, file: &FileDiff, cx: &gpui::App) -> Vec<gpui::AnyElement> {
        artoo_review_api::decorations::of(file, self.root.as_deref(), cx)
            .into_iter()
            .filter_map(|d| d.badge)
            .collect()
    }

    /// The viewer that draws `file`: the first claiming it, unless it is read as Source.
    pub fn viewer_of(&self, file: &FileDiff) -> Option<&artoo_review_api::viewers::Viewer> {
        if self.page.is_source(file.path()) {
            return None;
        }
        artoo_review_api::viewers::of(&self.viewers, file)
    }

    pub fn new(settings: Settings) -> Self {
        Self {
            root: None,
            pfilter: String::new(),
            fcursor: None,
            options: ViewOptions::load(&settings),
            settings,
            char_width: 0.,
            notes: Vec::new(),
            images: Default::default(),
            view_button: Default::default(),
            tools: Default::default(),
            since: None,
            page: Default::default(),
            viewers: vec![crate::md_page::viewer(), crate::image_view::viewer()],
            annotate: false,
            annotations: Vec::new(),
            annot_task: None,
            blames: Default::default(),
            blame_tip: None,
            file_view: None,
            file_reading: None,
            code_shown: true,
            reviewed: crate::reviewed::Store::shared(),
            done_card: false,
            review_scope: None,
            fps: Vec::new(),
            legacy_fps: Vec::new(),
            crossed: Vec::new(),
            unfolded: HashSet::new(),
            narrow: false,
            tight: false,
            goline: None,
            goline_anchor: None,
            goline_row: None,
            jump_line: None,
            jump_whole: false,
            diff: None,
            file: 0,
            file_picks: Default::default(),
            collapsed: HashSet::new(),
            plain: Default::default(),
            lit: std::cell::Cell::new(true),
            items_built: Default::default(),
            sel: None,
            selecting: false,
            sel_unit: None,
            dfind: None,
            dterms: Arc::default(),
            dfind_regex: false,
            dfind_case: false,
            dfind_word: false,
            dfind_error: None,
            find_area: Default::default(),
            goline_area: Default::default(),
            filter_area: Default::default(),
            filter_open: false,
            commit: Default::default(),
            widths: Default::default(),
            ffind: None,
            changes: Vec::new(),
            change_at: None,
            matches: Vec::new(),
            file_matches: Vec::new(),
            peek: None,
            pointed: None,
            cmd: false,
            names: None,
            names_reading: None,
            tab: 4,
            commit_fps: HashMap::new(),
            commit_fps_reading: None,
            viewed_counts: ((u64::MAX, 0), HashMap::new()),
            file_line: None,
            file_target: None,
            match_at: 0,
            notice: None,
            restore_scroll: None,
            data: None,
            rows: Vec::new(),
            expanded: HashSet::new(),
            folds: Default::default(),
            diff_list: ListState::new(0, ListAlignment::Top, px(400.)),
            stack: None,
            offset: 0.,
            body_width: Rc::new(Shared::new(0.)),
            file_scroll: UniformListScrollHandle::new(),
            staged_scroll: UniformListScrollHandle::new(),
            diff_task: None,
            view_task: None,
            frame: None,
            changes_open: crate::changes_view::changes_left_open(),
            changes_motion: Default::default(),
        }
    }
}

pub use artoo_review_api::Event as ReviewEvent;

impl gpui::EventEmitter<ReviewEvent> for Review {}

/// What a line's and a file's events ask and what the review's host draws on its rows: the contract's.
pub use artoo_review_api::{ChangesEvent, FileEvent, Host, LineEvent, PaneEvent};

impl Review {
    /// The rows in the diff's list (the selected file's, or every file's in one scroll), scrolled
    /// vertically by the list and horizontally by `offset`; what other features pin on lines, the
    /// stack's headers and notes, and what a line's events do come from `host`.
    pub fn render_rows(
        &self,
        host: Rc<dyn crate::review::Host>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        use crate::review::LineEvent;
        self.folds.draws(self.diff_list.viewport_bounds());
        let this = cx.entity().downgrade();
        let outer = this.clone();
        let (row_host, list_host) = (host.clone(), host);
        let row = move |ix: usize, cx: &mut App| -> gpui::AnyElement {
            let host = &row_host;
            let Some(review) = this.upgrade() else {
                return div().into_any_element();
            };
            let review = review.read(cx);
            let at = ix;
            // With all files in one scroll: the file of the row, and its place among the file's
            // rows (the active file's are the review's own).
            let (file, ix) = match &review.stack {
                Some(stack) => {
                    let (b, inside) = stack.locate(ix);
                    let file = stack.blocks[b].file;
                    if inside == 0 {
                        return review.render_header(file, false, this.clone(), host, cx);
                    }
                    if review.body(b) != crate::stack::Body::Rows {
                        return review.render_note(b, file, this.clone(), host, cx);
                    }
                    (Some((b, file)), inside - 1)
                }
                None => (None, ix),
            };
            let active = file.is_none_or(|(_, f)| f == review.file);
            let file_ix = file.map_or(review.file, |(_, f)| f);
            let (data, row, mut style) = match file {
                Some((b, _)) if !active => {
                    let Some(stack) = &review.stack else {
                        return div().into_any_element();
                    };
                    let block = &stack.blocks[b];
                    let (Some(data), Some(&row)) = (block.data.clone(), block.rows.get(ix)) else {
                        return div().into_any_element();
                    };
                    let style = review.row_style_for(Some(&data), &block.notes, false);
                    (data, row, style)
                }
                _ => {
                    let (Some(data), Some(&row)) = (review.data.clone(), review.rows.get(ix))
                    else {
                        return div().into_any_element();
                    };
                    (data, row, review.row_style())
                }
            };
            style.last = file.is_some_and(|_| {
                (review.stack.as_ref()).is_some_and(|stack| stack.last_of_block(at))
            });
            let under = match file {
                Some((b, _)) if !active => {
                    (review.stack.as_ref()).and_then(|stack| stack.blocks[b].rows.get(ix + 1))
                }
                _ => review.rows.get(ix + 1),
            };
            style.open = matches!(
                under,
                Some(Row::Thread(_) | Row::Request(_) | Row::Draft(_))
            );
            style.end = under.is_none();
            style.strong = match (&review.stack, file) {
                (Some(stack), Some((_, f))) => stack.matches.get(stack.match_at) == Some(&(f, ix)),
                _ => review.matches.get(review.match_at) == Some(&ix),
            };
            let indent = if review.tight { 24. } else { style.gutter + 8. };
            if matches!(
                row,
                Row::Thread(_)
                    | Row::Request(_)
                    | Row::Draft(_)
                    | Row::Composer
                    | Row::Decoration(_)
            ) {
                return host.pin(row, active, indent, cx);
            }
            let marking = active && review.goline.is_some();
            let in_range = marking && review.in_goline_range(&row);
            // The marker alone outlines its row (Design round 91, D3); a range keeps its bar.
            let outlined = marking && !in_range && review.goline_row == Some(ix);
            let send = {
                let host = host.clone();
                move |event, cx: &mut App| host.line(file_ix, active, event, cx)
            };
            let on = || send.clone();
            let events = diff_view::Events {
                blame: {
                    let send = on();
                    Box::new(move |old, line, at, cx| send(LineEvent::Number { old, line, at }, cx))
                },
                annotate: {
                    let send = on();
                    Box::new(move |_, line, cx| send(LineEvent::Annotation { line }, cx))
                },
                toggle: {
                    let send = on();
                    Box::new(move |old, line, cx| send(LineEvent::Toggle { old, line }, cx))
                },
                comment: {
                    let send = on();
                    Box::new(move |old, line, cx| send(LineEvent::Comment { old, line }, cx))
                },
                press: {
                    let send = on();
                    Box::new(move |old, line, byte, clicks, shift, cx| {
                        send(
                            LineEvent::Press {
                                old,
                                line,
                                byte,
                                clicks,
                                shift,
                            },
                            cx,
                        )
                    })
                },
                drag: {
                    let send = on();
                    Box::new(move |old, line, byte, cx| {
                        send(LineEvent::Drag { old, line, byte }, cx)
                    })
                },
                context: {
                    let send = on();
                    Box::new(move |old, line, at, cx| {
                        send(LineEvent::Context { old, line, at }, cx)
                    })
                },
            };
            let element = diff_view::row(
                &data,
                row,
                style,
                move |segment, cx| send(LineEvent::Expand { segment }, cx),
                Rc::new(events),
            );
            if in_range {
                return div()
                    .w_full()
                    .border_l_2()
                    .border_color(theme::focus())
                    .bg(theme::hover())
                    .child(element)
                    .into_any_element();
            }
            if outlined {
                // Over the row, so its height stays the line's: the accent's 45 tint round it, a 2 wide accent bar at
                // its left (The Design's `.dr.pz-mark`).
                return div()
                    .relative()
                    .w_full()
                    .child(element)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .border_1()
                            .border_color(theme::tint(theme::T::Accent, 45)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.))
                            .bg(theme::focus()),
                    )
                    .into_any_element();
            }
            element
        };
        // With all files in one scroll, a file's rows are framed as its card.
        let rows = list(self.diff_list.clone(), move |ix, _, cx| {
            // Its own id: the ids inside a row (a line number's, its +) repeat from file to file.
            let element = div()
                .id(("list-row", ix))
                .w_full()
                .child(row(ix, cx))
                .into_any_element();
            let Some(review) = outer.upgrade() else {
                return element;
            };
            let review = review.read(cx);
            let height = review.row_height();
            match &review.stack {
                Some(stack) if stack.locate(ix).1 > 0 => {
                    let (b, inside) = stack.locate(ix);
                    let file = stack.blocks[b].file;
                    // A page or a note has no lines.
                    let lines = review.body(b) == crate::stack::Body::Rows;
                    let element = match lines {
                        true => review.moving_row(file, inside - 1, element, height),
                        false => element,
                    };
                    // A file just opened: its rows fade in (#56, 9).
                    let element = if list_host.opening(file, cx) {
                        motion::appear(
                            div().w_full().child(element),
                            ("row-opening", ix),
                            motion::BASE,
                            |row, v| row.opacity(v),
                        )
                        .into_any_element()
                    } else {
                        element
                    };
                    let card = review.card_row(element, stack.last_of_block(ix));
                    match lines {
                        true => {
                            let inset = crate::stack::CARD_MARGIN + 1.;
                            review.marked_row(file, inside - 1, inset, card, &outer)
                        }
                        false => card,
                    }
                }
                Some(_) => element,
                None => {
                    let element = review.moving_row(review.file, ix, element, height);
                    review.marked_row(review.file, ix, 0., element, &outer)
                }
            }
        })
        .flex_1();

        let width = self.body_width.clone();
        let max = self.max_offset();
        let thumb = (!self.options.wrap && max > 0.).then(|| {
            // Its track keeps clear of the island's round bottom corners.
            let inset = ISLAND_RADIUS;
            let track = (self.body_width.get() - 2. * inset).max(0.);
            let share = track / (track + max);
            let thumb = (track * share).max(32.).min(track);
            div()
                .absolute()
                .bottom(px(2.))
                .h(px(4.))
                .w(px(thumb))
                .left(px(inset + (track - thumb) * self.offset / max))
                .rounded_full()
                .bg(theme::scrollbar())
        });
        // The find's hits down the diff's right edge, the one stepped to strong (Design round 89, C1).
        let ticks = self.find_ticks();
        let ticks = (!ticks.is_empty()).then(|| {
            let hit = theme::warning();
            let faint = gpui::Rgba {
                a: hit.a * 0.6,
                ..hit
            };
            div()
                .absolute()
                .right(px(2.))
                .top(px(8.))
                .bottom(px(8.))
                .w(px(6.))
                .children(ticks.into_iter().map(move |(at, current)| {
                    div()
                        .absolute()
                        .left_0()
                        .top(gpui::relative(at))
                        .w(px(6.))
                        .h(px(3.))
                        .rounded(px(1.))
                        .bg(if current { hit } else { faint })
                }))
        });
        div()
            .id("diff-body")
            .relative()
            // The files' cards stand on the island's own colour, as the design's: no darker ground under them (the
            // owner, 2026-11-26).
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .on_scroll_wheel(cx.listener(|rv, event, _, cx| {
                if rv.scroll_horizontally(event) {
                    // The code takes the swipe: the page goes back only from its edge, on a new one.
                    artoo_ui_kit::swipe::claim();
                    cx.stop_propagation();
                    cx.emit(ReviewEvent::Changed);
                }
            }))
            .font_family(theme::code_font())
            .text_size(px(self.code_size()))
            .line_height(px(self.row_height()))
            .child(rows)
            .child(
                canvas(
                    move |bounds, _, _| width.set(f32::from(bounds.size.width)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(thumb)
            .children(ticks)
    }

    /// Where the find's hits stand down the diff, each a share of its rows, and whether it is the one stepped to. A
    /// folded file's hits have no place.
    fn find_ticks(&self) -> Vec<(f32, bool)> {
        match &self.stack {
            Some(stack) => {
                let total = stack.total().max(1) as f32;
                (stack.matches.iter().enumerate())
                    .filter_map(|(i, &(file, row))| {
                        let b = stack.block_of(file)?;
                        let ix = stack.starts[b] + 1 + row;
                        (row < stack.shown(b)).then_some((ix as f32 / total, i == stack.match_at))
                    })
                    .collect()
            }
            None => {
                let total = self.rows.len().max(1) as f32;
                (self.matches.iter().enumerate())
                    .map(|(i, &ix)| (ix as f32 / total, i == self.match_at))
                    .collect()
            }
        }
    }
}

impl Review {
    /// Generated file `path` shown in full anyway, its rows built.
    pub fn unfold(&mut self, path: &str, cx: &mut Context<Self>) {
        self.unfolded.insert(path.to_owned());
        self.sync_stack();
        self.build_stack(cx);
    }

    pub fn clear_file(&mut self) {
        self.stack = None;
        self.page.leave();
        self.annotations.clear();
        self.data = None;
        self.view_task = None;
        self.rows.clear();
        self.expanded.clear();
        self.sel = None;
        self.sel_unit = None;
        self.matches.clear();
        self.match_at = 0;
        self.changes.clear();
        self.change_at = None;
        self.offset = 0.;
        self.diff_list.reset(0);
    }

    /// The commit the shown diff's new side is: what a comment written now is read from.
    pub fn shown_head(&self) -> Option<git2::Oid> {
        self.diff.as_ref()?.header.head()
    }

    /// What the diff's top shows: the file, the line of the nearest row with one (none on its
    /// header), and how far into that row it is scrolled.
    pub(crate) fn scroll_anchor(&self) -> Option<Anchor> {
        let top = self.diff_list.logical_scroll_top();
        let (file, rows, inside) = match &self.stack {
            Some(stack) => {
                let (b, inside) = stack.locate(top.item_ix);
                let block = stack.blocks.get(b)?;
                let rows = if block.file == self.file {
                    &self.rows
                } else {
                    &block.rows
                };
                (block.file, rows, inside.checked_sub(1))
            }
            None => (self.file, &self.rows, Some(top.item_ix)),
        };
        let line = inside.and_then(|at| {
            rows.get(..=at.min(rows.len().checked_sub(1)?))?
                .iter()
                .rev()
                .find_map(rows::line_of)
        });
        Some((file, line, top.offset_in_item))
    }

    /// Back to what `scroll_anchor` saw, in the rows as they are laid out now.
    pub(crate) fn restore_anchor(&mut self, (file, line, offset): Anchor) {
        let item_ix = match &self.stack {
            Some(stack) => {
                let (Some(b), Some(header)) = (stack.block_of(file), stack.header(file)) else {
                    return;
                };
                let rows = if file == self.file {
                    &self.rows
                } else {
                    &stack.blocks[b].rows
                };
                match line.and_then(|l| rows::row_with(rows, l)) {
                    Some(at) if at < stack.shown(b) => header + 1 + at,
                    _ => header,
                }
            }
            None if file == self.file => match line.and_then(|l| rows::row_with(&self.rows, l)) {
                Some(at) => at,
                None => return,
            },
            None => return,
        };
        // A line folded away since: its seam has no height to be scrolled into.
        let seam = match &self.stack {
            Some(stack) => {
                let (b, inside) = stack.locate(item_ix);
                (self.laid_out(stack.blocks[b].file))
                    .zip(inside.checked_sub(1))
                    .and_then(|((_, rows), at)| rows.get(at))
            }
            None => self.rows.get(item_ix),
        };
        let offset = match seam {
            Some(Row::Comments { .. }) => px(0.),
            _ => offset,
        };
        self.diff_list.scroll_to(gpui::ListOffset {
            item_ix,
            offset_in_item: offset,
        });
    }

    pub fn option(&self, opt: Opt) -> bool {
        match opt {
            Opt::Unified => self.options.unified,
            Opt::Wrap => self.options.wrap,
            Opt::FullContext => self.options.full_context,
            Opt::Whitespace => self.options.ignore_whitespace,
            Opt::OneFile => self.options.one_file,
            Opt::FoldReviewed => self.options.fold_reviewed,
            Opt::Comments => self.options.fold_comments,
        }
    }

    /// The new-side line shown at `row`, to open the editor where the reader is.
    pub fn new_line_of_row(&self, row: usize) -> Option<u32> {
        match *self.rows.get(row)? {
            rows::Row::Split { right, .. } => right.map(|c| c.line),
            rows::Row::Unified { new_line, .. } => new_line,
            _ => None,
        }
    }

    /// The revision whose files the open diff shows on its new side; none for the working tree.
    pub fn viewed_rev(&self) -> Option<git2::Oid> {
        match &self.diff.as_ref()?.header {
            Header::Commit(c) => Some(c.id),
            Header::Compare { head, .. } => Some(head.1),
            Header::Versions { to, .. } => Some(to.tip),
            Header::Interdiff { new, .. } => Some(new.id),
            Header::WorkingTree { .. } => None,
        }
    }

    /// The options the rows are laid out with: a diff under 700 px wide is unified.
    pub(crate) fn view_options(&self) -> ViewOptions {
        let mut options = self.options;
        options.unified |= self.narrow;
        options
    }

    /// The code's font size and line height with the zoom applied.
    pub fn code_size(&self) -> f32 {
        (CODE_SIZE * f32::from(self.settings.zoom) / 100.).round()
    }

    /// A file's code in Code, a point over a diff's (The Design's 109: 13 on 20).
    pub fn file_code_size(&self) -> f32 {
        ((CODE_SIZE + 1.) * f32::from(self.settings.zoom) / 100.).round()
    }

    pub(crate) fn row_height(&self) -> f32 {
        (DIFF_ROW * f32::from(self.settings.zoom) / 100.).round()
    }

    /// A generated file with a long change starts folded; the reader can open it. Generated: as the repository's
    /// `.gitattributes` says, else by its name (#205).
    pub fn generated_folded(&self, file: &FileDiff) -> bool {
        artoo_core::generated::is_generated_in(self.root.as_deref(), file.path())
            && file.added + file.removed > artoo_core::generated::FOLD_ABOVE
            && !self.unfolded.contains(file.path())
    }

    pub(crate) fn row_style(&self) -> RowStyle<'_> {
        self.row_style_for(self.data.as_deref(), &self.notes, true)
    }

    /// How a row of a file built as `data` is drawn; the selection and blame only in the `active`
    /// file.
    pub(crate) fn row_style_for<'a>(
        &'a self,
        data: Option<&FileData>,
        notes: &'a [diff_view::LineNote],
        active: bool,
    ) -> RowStyle<'a> {
        let digits = data.map_or(2, |d| d.gutter_digits);
        RowStyle {
            wrap: self.options.wrap,
            offset: self.offset,
            marks: self.settings.mark_style,
            terms: &self.dterms,
            strong: false,
            sel: self.sel.filter(|_| active),
            notes,
            annot: self
                .annotate
                .then_some(if active { &self.annotations[..] } else { &[] }),
            row: self.row_height(),
            // Room for the comment mark (15 px) left of the number; 44 for two digits, as Design's `.ln`.
            gutter: digits.max(2) as f32 * self.char_width + 29.6,
            last: false,
            open: false,
            end: false,
            tab: self.tab,
        }
    }

    /// How far the longest line can scroll before its end reaches the right edge.
    pub(crate) fn max_offset(&self) -> f32 {
        let Some(widest) = self.widest() else {
            return 0.;
        };
        let style = self.row_style();
        let sides = if self.view_options().unified { 1. } else { 2. };
        // A file's card is inset from the sides, and framed.
        let card = if self.stack.is_some() {
            2. * crate::stack::CARD_MARGIN + 2.
        } else {
            0.
        };
        let visible =
            (self.body_width.get() - card - style.chrome(self.view_options().unified)) / sides;
        (widest as f32 * self.char_width + 24. - visible).max(0.)
    }

    /// Lays the selected file out again for the current options, with `pins` under their lines; the diff
    /// scrolls to the top (with all files in one scroll, only its rows that changed are replaced).
    pub fn relayout(&mut self, pins: &Pins) {
        let block = self
            .stack
            .as_ref()
            .and_then(|s| s.block_of(self.file))
            .map(|b| (b, self.shown_rows(b)));
        let rows = self
            .data
            .as_ref()
            .map(|data| {
                let shown = (self.current_path())
                    .map(|path| self.pinned_lines(&path, data, pins))
                    .unwrap_or_default();
                let rows = rows::layout_showing(data, &self.view_options(), &self.expanded, &shown);
                self.fold_rows(self.file, data, rows, &shown)
            })
            .unwrap_or_default();
        self.rows = self.with_pins(rows, pins);
        self.notes = self.line_notes(pins);
        match block {
            Some((b, before)) => self.stack_changed(b, before),
            None => self.diff_list.reset(self.rows.len()),
        }
        self.offset = self.offset.min(self.max_offset());
        self.recompute_matches();
    }

    /// Every file laid out again: the open one, or all of them in one scroll. The line at the top
    /// stays there — a narrow window's unified diff and back has other rows above it (the
    /// developer, 2026-10-23: the place seemed lost).
    pub fn relayout_all(&mut self, pins: &Pins) {
        let anchor = self.scroll_anchor();
        if self.stack.is_some() {
            self.relayout_stack(pins);
        } else {
            self.relayout(pins);
        }
        if let Some(anchor) = anchor {
            self.restore_anchor(anchor);
        }
    }

    /// Shows the hidden lines of an unchanged run in place, keeping the scroll position; false when
    /// there is nothing to show.
    pub fn expand_gap(&mut self, segment: usize, pins: &Pins) -> bool {
        let Some(data) = self.data.clone() else {
            return false;
        };
        if self.stack.is_some() {
            self.expanded.insert(segment);
            self.relayout(pins);
            return true;
        }
        // Lines shown may be more of a comment above or below: what changes is not the gap alone.
        if self.options.fold_comments {
            self.expanded.insert(segment);
            self.relayout_all(pins);
            return true;
        }
        let Some(at) = self
            .rows
            .iter()
            .position(|r| matches!(r, Row::Gap { segment: s, .. } if *s == segment))
        else {
            return false;
        };
        self.expanded.insert(segment);
        // A run opened around its comments has several gaps: the list is laid out again.
        let gaps = (self.rows.iter())
            .filter(|r| matches!(r, Row::Gap { segment: s, .. } if *s == segment))
            .count();
        if gaps > 1 {
            self.relayout(pins);
            return true;
        }
        let shown = (self.current_path())
            .map(|path| self.pinned_lines(&path, &data, pins))
            .unwrap_or_default();
        let rows = self.with_pins(
            rows::layout_showing(&data, &self.view_options(), &self.expanded, &shown),
            pins,
        );
        let inserted = rows.len() + 1 - self.rows.len();
        self.rows = rows;
        self.diff_list.splice(at..at + 1, inserted);
        self.recompute_matches();
        true
    }

    /// No diff any more.
    pub fn clear(&mut self) {
        self.unfolded.clear();
        self.notice = None;
        self.diff = None;
        self.diff_task = None;
        self.clear_file();
        self.file = 0;
        self.file_picks.clear();
    }

    /// Shows what `source` is, read with the review's root and settings in its task (`load`); `keep` is the file
    /// to open in it. Nothing without a root.
    pub fn open(&mut self, source: Source, keep: Option<String>, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let settings = DiffSettings {
            ignore_whitespace: self.options.ignore_whitespace,
        };
        self.load(keep, move || crate::diff::read(&root, source, settings), cx);
    }

    /// Loads a diff with `load` in the background; once it came, it is shown (`Review::loaded`) and said
    /// (`ReviewEvent::Loaded`), or why it could not be read.
    pub fn load(
        &mut self,
        keep: Option<String>,
        load: impl FnOnce() -> anyhow::Result<Diff> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.diff_task = Some(cx.spawn(async move |this, cx| {
            let loaded = cx.background_executor().spawn(async move { load() }).await;
            this.update(cx, |rv, cx| {
                cx.emit(match loaded {
                    Ok(diff) => ReviewEvent::Loaded(rv.loaded(diff, keep)),
                    Err(err) => ReviewEvent::Failed(format!("{err:#}")),
                });
            })
            .ok();
        }));
    }

    /// Diff `diff` came: it replaces the one shown and is indexed. The file to open in it is returned (`keep`
    /// while it is there), `None` when it has no files.
    pub(crate) fn loaded(&mut self, diff: Diff, keep: Option<String>) -> Option<usize> {
        // The file asked for, else the one a page comes back to (#71): the one at the same place
        // while it is still there — a file partly staged is listed twice (#22) —, else the first
        // with its path.
        let keep = keep.or_else(|| self.restore_scroll.as_ref().map(|(path, _)| path.clone()));
        let ix = keep.and_then(|path| {
            let at = self.file;
            (diff.files.get(at).map(|f| f.path()) == Some(path.as_str()))
                .then_some(at)
                .or_else(|| diff.files.iter().position(|f| f.path() == path))
        });
        let empty = diff.files.is_empty();
        // The files picked were the diff's it replaces, by their places.
        self.file_picks.clear();
        self.diff = Some(Arc::new(diff));
        // The files of the diff it replaces are gone.
        self.stack = None;
        self.forget_folds();
        self.index();
        // A request opens at its first file not reviewed (#72); anything else at the first file as
        // the island lists it (a tree sorts folders first), so → walks on from the top.
        let request = matches!(
            self.diff.as_ref().map(|d| &d.header),
            Some(Header::Compare {
                request: Some(_),
                ..
            })
        );
        let order = self.file_order();
        let unread = order
            .iter()
            .copied()
            .find(|&ix| self.review_state(ix) != Some(crate::reviewed::State::Done));
        let ix = ix
            .or(unread.filter(|_| request))
            .or_else(|| order.first().copied())
            .unwrap_or(0);
        self.file_scroll.scroll_to_item(0, ScrollStrategy::Top);
        (!empty).then_some(ix)
    }

    /// File `ix` (`file`) alone becomes the one shown; its rows are built in the background, then said
    /// (`ReviewEvent::FileBuilt`).
    pub fn show_file(&mut self, ix: usize, file: FileDiff, cx: &mut Context<Self>) {
        self.file = ix;
        self.fcursor = None;
        self.clear_file();
        self.scroll_file_into_view(ix);
        let mode = self.options.mode;
        self.view_task = Some(cx.spawn(async move |this, cx| {
            let data = cx
                .background_executor()
                .spawn(async move { FileData::build(&file, mode) })
                .await;
            this.update(cx, |rv, cx| {
                rv.data = Some(Arc::new(data));
                cx.emit(ReviewEvent::FileBuilt);
            })
            .ok();
        }));
    }

    /// The place a reload kept, when it was in the file shown alone.
    pub fn restore_file_scroll(&mut self) {
        if let Some((path, offset)) = self.restore_scroll.take()
            && self
                .diff
                .as_ref()
                .and_then(|d| d.files.get(self.file))
                .map(|f| f.path())
                == Some(path.as_str())
        {
            self.diff_list.scroll_to(offset);
        }
    }

    /// Turns view option `opt` on or off; false when it already was.
    pub fn set_option(&mut self, opt: Opt, value: bool) -> bool {
        if self.option(opt) == value {
            return false;
        }
        match opt {
            Opt::Unified => self.options.unified = value,
            Opt::Wrap => self.options.wrap = value,
            Opt::FullContext => self.options.full_context = value,
            Opt::Whitespace => self.options.ignore_whitespace = value,
            Opt::OneFile => self.options.one_file = value,
            Opt::FoldReviewed => self.options.fold_reviewed = value,
            Opt::Comments => self.options.fold_comments = value,
        }
        true
    }

    /// What changed lines mark inside becomes `mode`; false when it already was.
    pub fn set_mode(&mut self, mode: DiffMode) -> bool {
        if self.options.mode == mode {
            return false;
        }
        self.options.mode = mode;
        true
    }

    /// A sideways scroll of the rows, when they do not wrap; false when nothing moved.
    pub fn scroll_horizontally(&mut self, event: &ScrollWheelEvent) -> bool {
        if self.options.wrap {
            return false;
        }
        let delta = f32::from(event.delta.pixel_delta(px(self.row_height())).x);
        if delta == 0. {
            return false;
        }
        let offset = (self.offset - delta).clamp(0., self.max_offset());
        if offset == self.offset {
            return false;
        }
        self.offset = offset;
        true
    }
}
