//! Comments folded (Design round 104, `screen=folds`): each run of comment lines goes to a mark on the seam it leaves,
//! in every diff and in the file Code reads. The mark says how many lines there are and is the same button, at the
//! same place, that shuts them again: opened, a chevron stands where the count was. While comments are shown every run
//! has its chevron too, however it was opened — by a click, by the option's key or never folded at all (the owner,
//! 2026-12-29) — and shuts alone. A run with something said on it stays open, without a mark.
//!
//! What moves: the rows are laid out open until the motion is over, each drawn at its share of its height, and only
//! then laid out as they stay (`Event::Refold` asks the tab, which has what is pinned on the lines).

use crate::review::{Review, ReviewEvent};
use artoo_core::git::LineKind;
use artoo_core::rows::{self, CommentRun, FileData, Row};
use artoo_ui_kit::{icons, motion, px, theme, tokens};
use gpui::{
    AnyElement, App, Bounds, Context, IntoElement, MouseButton, Pixels, Render, Task, WeakEntity,
    Window, canvas, div, prelude::*,
};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

/// A run in a diff: its file's place in it, and its first line.
pub type Key = (usize, (bool, u32));

/// How long the pointer rests on a mark before its lines show.
const READ: Duration = Duration::from_millis(450);
/// The mark's height, and how far left of the code it stands.
const MARK: f32 = 14.;
const LEFT: f32 = 14.;
/// The room a folded run at a file's end keeps for its mark: no row after it draws it.
pub const TRAIL: f32 = 18.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum What {
    /// Every run: the option turned on or off.
    All,
    Diff(Key),
    /// The run of Code's file that starts on this line (0-based).
    File(usize),
}

#[derive(Clone, Copy)]
struct Moving {
    what: What,
    opening: bool,
}

/// Which runs are not as the option has them, and what is on its way.
#[derive(Default)]
pub struct Folds {
    /// Opened while comments fold, shut while they show.
    turned: HashSet<Key>,
    /// Code's file's, by their first line (0-based).
    file_turned: HashSet<usize>,
    /// Those turned as every run was folded or shown: there already, they do not move.
    there: HashSet<Key>,
    file_there: HashSet<usize>,
    /// The run the find opened for the match it is at: shut again as it goes on.
    found: Option<Key>,
    /// The match the find is at comes into view once the rows are laid out.
    reveal: bool,
    moving: Option<Moving>,
    over: Option<Task<()>>,
    /// Where the topmost mark on screen was last drawn: the tour's second step.
    spot: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The list's room as this frame began: it cannot be asked while it draws its rows.
    room: Cell<Bounds<Pixels>>,
    /// The diff was drawn in this frame, and in the one before.
    drawn: Cell<bool>,
    shown: Cell<bool>,
    /// The runs opened by hand, counted: the tour waits for one.
    pub opens: usize,
}

impl Folds {
    /// The diff is drawn: the marks say anew where they are.
    pub fn draws(&self, room: Bounds<Pixels>) {
        self.room.set(room);
        self.drawn.set(true);
        self.spot.set(None);
    }

    /// A new frame begins: whether the last one had the diff is known.
    pub fn next_frame(&self) {
        self.shown.set(self.drawn.replace(false));
    }

    pub fn on_screen(&self) -> bool {
        // Drawn since the last frame began: nothing asked for another.
        self.shown.get() || self.drawn.get()
    }

    /// Where the topmost mark in view is.
    pub fn seen(&self) -> Option<Bounds<Pixels>> {
        self.spot.get()
    }
}

/// The seam's line: a dashed border is drawn half as thick as it is asked for.
fn dashes() -> impl IntoElement {
    let ink = theme::float_ring();
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (dash, step) = (px(2.5), px(4.5));
            let mut x = b.left();
            while x < b.right() {
                let wide = dash.min(b.right() - x);
                let at = Bounds::new(gpui::point(x, b.top()), gpui::size(wide, b.size.height));
                window.paint_quad(gpui::fill(at, ink));
                x += step;
            }
        },
    )
    .size_full()
}

/// A mark as it is drawn over the row after its seam.
pub struct Mark {
    pub run: CommentRun,
    pub open: bool,
    /// Where the code starts in its half (or the whole row), and whether that is the right one.
    pub at: f32,
    pub right: bool,
    /// The row's inset from the list's edges.
    pub inset: f32,
    /// The run is the file's last thing: the mark stands in the seam's own row.
    pub trail: bool,
}

impl Review {
    /// The lines of run `what` are laid out: it is open, or still moving. `turned`: it is not as the option has it;
    /// `there`: it was so before every run began to move.
    fn laid(&self, turned: bool, there: bool, what: What) -> bool {
        self.options.fold_comments == turned
            || (self.folds.moving)
                .is_some_and(|m| (m.what == What::All && !there) || m.what == what)
    }

    /// `rows` of file `file` with its comments folded, where they are; `held` are the lines something is pinned on.
    pub fn fold_rows(
        &self,
        file: usize,
        data: &FileData,
        rows: Vec<Row>,
        held: &[(bool, u32)],
    ) -> Vec<Row> {
        let own = self.options.fold_comments;
        rows::fold_comments(data, rows, held, own, |first| {
            let key = (file, first);
            let (turned, there) = (&self.folds.turned, &self.folds.there);
            self.laid(turned.contains(&key), there.contains(&key), What::Diff(key))
        })
    }

    /// The runs of the diff it replaces are gone.
    pub fn forget_folds(&mut self) {
        self.folds.turned.clear();
        self.folds.there.clear();
        self.folds.found = None;
    }

    /// Every run folded, or shown: the option as it is now (`fold_comments`).
    pub fn fold_all(&mut self, on: bool, cx: &mut Context<Self>) {
        self.folds.found = None;
        self.folds.there = std::mem::take(&mut self.folds.turned);
        self.folds.file_there = std::mem::take(&mut self.folds.file_turned);
        self.move_folds(What::All, !on, cx);
    }

    /// The mark of run `key` was clicked.
    pub fn toggle_run(&mut self, key: Key, cx: &mut Context<Self>) {
        let turned = !self.folds.turned.remove(&key);
        if turned {
            self.folds.turned.insert(key);
        }
        let opening = turned == self.options.fold_comments;
        self.folds.opens += usize::from(opening);
        self.folds.found = None;
        self.move_folds(What::Diff(key), opening, cx);
    }

    /// The mark of the run of Code's file that starts on `line` was clicked.
    pub fn toggle_file_run(&mut self, line: usize, cx: &mut Context<Self>) {
        let turned = !self.folds.file_turned.remove(&line);
        if turned {
            self.folds.file_turned.insert(line);
        }
        let opening = turned == self.options.fold_comments;
        self.folds.opens += usize::from(opening);
        self.move_folds(What::File(line), opening, cx);
    }

    /// The rows are laid out now, and again once what moves is there.
    fn move_folds(&mut self, what: What, opening: bool, cx: &mut Context<Self>) {
        self.folds.moving = (!cx.reduce_motion()).then_some(Moving { what, opening });
        self.folds.over = self.folds.moving.map(|_| {
            cx.spawn(async move |this, cx| {
                let time = motion::BASE + Duration::from_millis(60);
                cx.background_executor().timer(time).await;
                this.update(cx, |rv, cx| {
                    rv.folds.moving = None;
                    cx.emit(ReviewEvent::Refold);
                })
                .ok();
            })
        });
        cx.emit(ReviewEvent::Refold);
        cx.notify();
    }

    /// The folded run that holds `line` of the open file opened, unless the line shows: whether there was one.
    pub fn open_comment_of(&mut self, line: u32, old: bool) -> bool {
        let run = self.rows.iter().find_map(|r| match r {
            Row::Comments { run, open: false } if run.holds((old, line)) => Some(run.first),
            _ => None,
        });
        run.is_some_and(|first| self.show_run((self.file, first), true))
    }

    /// Run `key` open, or shut, at once: whether it was not.
    fn show_run(&mut self, key: Key, open: bool) -> bool {
        match open == self.options.fold_comments {
            true => self.folds.turned.insert(key),
            false => self.folds.turned.remove(&key),
        }
    }

    /// The run of comments row `ix` of `rows` is in, its seam above it.
    fn run_of(rows: &[Row], ix: usize, data: &FileData) -> Option<CommentRun> {
        let above = rows.get(..=ix)?;
        for row in above.iter().rev() {
            match row {
                Row::Comments { run, .. } => return Some(*run),
                row if rows::comment_row(data, row) => {}
                _ => return None,
            }
        }
        None
    }

    /// The find is at a match in a folded run: it opens, and the one opened for the match before shuts.
    pub fn open_found(&mut self, cx: &mut Context<Self>) {
        if self.file_lines_shown() {
            return;
        }
        let at = match &self.stack {
            Some(stack) => stack.matches.get(stack.match_at).copied(),
            None => (self.matches.get(self.match_at)).map(|&row| (self.file, row)),
        };
        let here = at.and_then(|(file, row)| {
            let (data, rows) = self.laid_out(file)?;
            let run = Self::run_of(rows, row, data)?;
            let folded = matches!(rows.get(row), Some(Row::Comments { open: false, .. }));
            Some(((file, run.first), folded))
        });
        let (key, folded) = match here {
            Some((key, folded)) => (Some(key), folded),
            None => (None, false),
        };
        let before = self.folds.found.filter(|f| Some(*f) != key);
        if let Some(before) = before {
            self.folds.found = None;
            self.show_run(before, false);
        }
        if let Some(key) = key.filter(|_| folded) {
            self.folds.found = Some(key);
            self.show_run(key, true);
        }
        if folded || before.is_some() {
            self.folds.reveal = true;
            cx.emit(ReviewEvent::Refold);
        }
    }

    /// The rows laid out as the folds say: the match the find is at comes into view, when it opened them.
    pub fn reveal_found(&mut self) {
        if !std::mem::take(&mut self.folds.reveal) {
            return;
        }
        let row = match &self.stack {
            Some(stack) => (stack.matches.get(stack.match_at))
                .filter(|(file, _)| *file == self.file)
                .map(|&(_, row)| row),
            None => self.matches.get(self.match_at).copied(),
        };
        if let Some(row) = row {
            self.scroll_to_row(row);
        }
    }

    /// File `file` as it is laid out: its text and its rows.
    pub fn laid_out(&self, file: usize) -> Option<(&FileData, &[Row])> {
        if file == self.file {
            return Some((self.data.as_deref()?, &self.rows));
        }
        let stack = self.stack.as_ref()?;
        let block = &stack.blocks[stack.block_of(file)?];
        Some((block.data.as_deref()?, &block.rows))
    }

    /// `element`, row `ix` of `file`, at its share of its height while its run opens or shuts.
    pub fn moving_row(&self, file: usize, ix: usize, element: AnyElement, row: f32) -> AnyElement {
        let Some(m) = self.folds.moving else {
            return element;
        };
        let moves = (self.laid_out(file)).is_some_and(|(data, rows)| {
            !matches!(rows.get(ix), Some(Row::Comments { .. }))
                && Self::run_of(rows, ix, data).is_some_and(|run| {
                    let key = (file, run.first);
                    match m.what {
                        // What was there already stays where it is.
                        What::All => !self.folds.there.contains(&key),
                        what => what == What::Diff(key),
                    }
                })
        });
        match moves {
            true => grown(element, m.opening, row),
            false => element,
        }
    }

    /// The same for the line of Code's file whose run starts on `first`.
    pub fn moving_line(&self, first: usize, element: AnyElement, row: f32) -> AnyElement {
        match self.folds.moving {
            Some(m) if m.what == What::File(first) => grown(element, m.opening, row),
            Some(m) if m.what == What::All && !self.folds.file_there.contains(&first) => {
                grown(element, m.opening, row)
            }
            _ => element,
        }
    }

    /// The run of Code's file that starts on `first` shows its lines.
    pub fn file_run_laid(&self, first: usize) -> bool {
        let (turned, there) = (&self.folds.file_turned, &self.folds.file_there);
        self.laid(
            turned.contains(&first),
            there.contains(&first),
            What::File(first),
        )
    }

    pub fn open_file_run(&mut self, first: usize) {
        match self.options.fold_comments {
            true => self.folds.file_turned.insert(first),
            false => self.folds.file_turned.remove(&first),
        };
    }

    pub fn forget_file_folds(&mut self) {
        self.folds.file_turned.clear();
        self.folds.file_there.clear();
    }

    /// The mark row `ix` of file `file` draws: the seam right above it, or its own when nothing follows it.
    pub fn mark_of(&self, file: usize, ix: usize, inset: f32) -> Option<Mark> {
        let (data, rows) = self.laid_out(file)?;
        let trail = ix + 1 == rows.len() && matches!(rows[ix], Row::Comments { open: false, .. });
        let seam = if trail { ix } else { ix.checked_sub(1)? };
        let Row::Comments { run, open } = *rows.get(seam)? else {
            return None;
        };
        let options = self.view_options();
        let style = self.row_style_for(Some(data), &[], file == self.file);
        let annot = style.annot.map_or(0., |_| crate::diff_view::ANNOT_W);
        // Side by side it stands on the side that has the text, the old one first.
        let right = !options.unified && run.old.is_none();
        let at = match options.unified {
            // On the numbers' edge: the sign's column is 2 wider than the mark's reach.
            true => style.chrome(true) - 2.,
            false if right => style.gutter + annot,
            false => style.gutter,
        };
        Some(Mark {
            run,
            open,
            at,
            right,
            inset,
            trail,
        })
    }

    /// `mark` over the row it is drawn on: `lines` reads the run for a rest on it, `press` opens or shuts it.
    pub fn draw_mark(
        &self,
        mark: Mark,
        lines: impl Fn(&App) -> Vec<(LineKind, String)> + 'static,
        press: impl Fn(&mut App) + 'static,
    ) -> AnyElement {
        let Mark {
            run,
            at,
            right,
            inset,
            trail,
            ..
        } = mark;
        // On its way shut, the lines still there, it says the count again already.
        let moving = self.folds.moving;
        let open = mark.open
            && !moving.is_some_and(|m| !m.opening && (m.what == What::All || self.shutting(run)));
        let changed = run.added + run.removed > 0;
        let whole = |n: u32| n == run.lines;
        let round = px(tokens::RADIUS_XS);
        let half = |on: bool, hue: theme::T| {
            div()
                .flex_1()
                .h_full()
                .when(on, |s| s.bg(theme::tint(hue, 38)))
        };
        // To the mark's own round corners, under its ring.
        let ground = changed.then(|| {
            let ground = div().absolute().inset_0().flex();
            if whole(run.added) {
                ground.child(half(true, theme::T::Success).rounded(round))
            } else if whole(run.removed) {
                ground.child(half(true, theme::T::Danger).rounded(round))
            } else {
                ground
                    .child(half(run.removed > 0, theme::T::Danger).rounded_l(round))
                    .child(half(run.added > 0, theme::T::Success).rounded_r(round))
            }
        });
        let ring = div()
            .absolute()
            .inset_0()
            .rounded(round)
            .border_1()
            .border_color(theme::float_ring())
            .group_hover("comment-fold", |s| {
                s.border_color(theme::tint(theme::T::Accent, 75))
            });
        let count = motion::toward(
            div().child(run.lines.to_string()),
            "count",
            !open,
            false,
            motion::FAST,
            |el, v| el.opacity(v),
        );
        let ink = if changed {
            theme::text()
        } else {
            theme::muted()
        };
        // In the count's own place, so the pointer need not move to shut what it opened.
        let chevron = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(motion::toward(
                icons::icon("chevron").size(px(12.)).text_color(ink),
                "chevron",
                open,
                false,
                motion::FAST,
                |icon, v| {
                    icon.opacity(v)
                        .with_transformation(gpui::Transformation::rotate(gpui::radians(
                            -std::f32::consts::FRAC_PI_2 * (1. - v),
                        )))
                },
            ));
        let spot = self.folds.spot.clone();
        let view = self.folds.room.get();
        let seen = canvas(
            move |bounds, _, _| {
                // The topmost one in view, read by the tour.
                let above = spot.get().is_none_or(|s| bounds.top() < s.top());
                if above
                    && bounds.top() > view.top() + gpui::px(40.)
                    && bounds.bottom() < view.bottom() - gpui::px(20.)
                {
                    spot.set(Some(bounds));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let face = div()
            .relative()
            .h(px(MARK))
            .min_w(px(18.))
            .px(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(round)
            .bg(theme::floating())
            .font_family(theme::ui_font())
            .text_size(px(tokens::FONT_SIZE_CAPTION))
            .line_height(px(MARK))
            .text_color(ink)
            .group_hover("comment-fold", |s| s.text_color(theme::text()))
            .children(ground)
            .child(ring)
            .child(count)
            .child(chevron)
            .child(seen);
        // The target is larger than the mark.
        let button = div()
            .id((
                "comment-fold",
                u64::from(run.first.1) * 2 + u64::from(run.first.0),
            ))
            .group("comment-fold")
            .absolute()
            .left(px(at - LEFT - 6.))
            .top(px(-MARK / 2. - 5.))
            .px(px(6.))
            .py(px(5.))
            .cursor_pointer()
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| press(cx))
            .when(!open, |s| {
                s.tooltip_show_delay(READ).tooltip(move |_, cx| {
                    let lines = lines(cx);
                    cx.new(|_| Peek { lines, changed }).into()
                })
            })
            .child(face);
        // The seam goes on to the right while it is folded.
        let seam = motion::toward(
            div()
                .absolute()
                .left(px(at + 6.))
                .right_0()
                .top(px(-1.))
                .h(px(1.))
                .child(dashes()),
            "seam",
            !open,
            false,
            motion::FAST,
            |el, v| el.opacity(v),
        );
        let line = div()
            .absolute()
            .top(px(if trail { TRAIL / 2. } else { 0. }))
            .left(px(inset))
            .right(px(inset))
            .h(px(0.))
            .flex()
            .when(right, |s| {
                s.child(div().flex_1()).child(div().flex_none().w(px(1.)))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h(px(0.))
                    .child(seam)
                    .child(button),
            );
        line.into_any_element()
    }

    /// The run that is on its way is `run`, by its first line: the only one that can be.
    fn shutting(&self, run: CommentRun) -> bool {
        match self.folds.moving.map(|m| m.what) {
            Some(What::Diff((_, first))) => first == run.first,
            Some(What::File(line)) => run.first == (false, line as u32 + 1),
            _ => false,
        }
    }

    /// `element`, row `ix` of `file`, with the mark of the seam above it.
    pub fn marked_row(
        &self,
        file: usize,
        ix: usize,
        inset: f32,
        element: AnyElement,
        this: &WeakEntity<Review>,
    ) -> AnyElement {
        let Some(mark) = self.mark_of(file, ix, inset) else {
            return element;
        };
        let (run, read, press) = (mark.run, this.clone(), this.clone());
        let mark = self.draw_mark(
            mark,
            move |cx| {
                let Some(rv) = read.upgrade() else {
                    return Vec::new();
                };
                let rv = rv.read(cx);
                (rv.laid_out(file)
                    .map(|(data, _)| rows::run_lines(data, &run)))
                .unwrap_or_default()
                .into_iter()
                .map(|(kind, line)| (kind, rows::expand_tabs(line, rv.tab).0.to_string()))
                .collect()
            },
            move |cx| {
                press
                    .update(cx, |rv, cx| rv.toggle_run((file, run.first), cx))
                    .ok();
            },
        );
        div()
            .relative()
            .w_full()
            .child(element)
            .child(mark)
            .into_any_element()
    }
}

/// `element` growing to a row's height, or going from it, as it fades.
fn grown(element: AnyElement, opening: bool, row: f32) -> AnyElement {
    motion::toward(
        div().w_full().overflow_hidden().child(element),
        "comment-line",
        opening,
        true,
        motion::BASE,
        move |el, v| match v >= 0.999 {
            true => el,
            false => el.max_h(px(row * v)).opacity(v),
        },
    )
}

/// A folded run read without opening it: its lines over the code, each on its own side's ground.
struct Peek {
    lines: Vec<(LineKind, String)>,
    /// Some of them are new or removed: each says which.
    changed: bool,
}

impl Render for Peek {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Their own indent is the code's: they start at the card's edge.
        let cut = (self.lines.first()).map_or(0, |(_, l)| l.len() - l.trim_start().len());
        let row = |(kind, line): &(LineKind, String)| {
            let from = cut.min(line.len() - line.trim_start().len());
            let (ground, sign, ink) = match kind {
                LineKind::Added => (Some(theme::added_line()), "+", theme::added()),
                LineKind::Removed => (Some(theme::removed_line()), "−", theme::removed()),
                LineKind::Context => (None, "", theme::muted()),
            };
            div()
                .px(px(12.))
                .min_h(px(19.))
                .flex()
                .whitespace_nowrap()
                .when_some(ground, |s, bg| s.bg(bg))
                .when(self.changed, |s| {
                    s.child(div().flex_none().w(px(16.)).text_color(ink).child(sign))
                })
                .child(line[from..].to_owned())
        };
        let card = div()
            .mt(px(6.))
            .max_w(px(760.))
            .py(px(8.))
            .overflow_hidden()
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(theme::float_ring())
            .bg(theme::floating())
            .shadow(theme::shadow(4))
            .font_family(theme::code_font())
            .text_size(px(tokens::FONT_SIZE_CODE))
            .line_height(px(19.))
            .text_color(theme::muted())
            .children(self.lines.iter().map(row));
        motion::appear(card, "comment-peek", motion::FAST, |el, v| el.opacity(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_core::git::{ChangeKind, DiffLine, FileDiff, Hunk};
    use artoo_core::storage::DiffMode;
    use artoo_review_api::{Opt, Pins};
    use std::sync::Arc;

    /// A review of one file shown alone: a class with a comment over it, one in it and one more.
    fn reviewing(cx: &mut gpui::TestAppContext) -> gpui::Entity<Review> {
        let text = "// First.\n// More of it.\nclass A {\n    // Second.\n    val a = 1\n    // Third.\n    val b = 2\n}\n";
        let lines = (1..=8)
            .map(|n| DiffLine {
                kind: LineKind::Added,
                old_line: None,
                new_line: Some(n),
            })
            .collect();
        let file = FileDiff {
            old_path: None,
            new_path: Some("A.kt".into()),
            change: ChangeKind::Added,
            added: 8,
            removed: 0,
            hunks: vec![Hunk { lines }],
            old_text: None,
            new_text: Some(Arc::from(text)),
            note: None,
            old_image: None,
            new_image: None,
            pictures: Vec::new(),
        };
        let data = FileData::build(&file, DiffMode::Lines);
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.new(|_| {
            let mut rv = Review::new(artoo_core::storage::Settings::default());
            rv.options = Default::default();
            rv.options.unified = true;
            rv.code_shown = false;
            rv.data = Some(Arc::new(data));
            rv.relayout(&Pins::default());
            rv
        })
    }

    /// The seams of the open file: how many lines each, and whether it is open.
    fn seams(rv: &Review) -> Vec<(u32, bool)> {
        (rv.rows.iter())
            .filter_map(|r| match r {
                Row::Comments { run, open } => Some((run.lines, *open)),
                _ => None,
            })
            .collect()
    }

    #[gpui::test]
    fn a_mark_opens_its_comment_and_shuts_it_again(cx: &mut gpui::TestAppContext) {
        let rv = reviewing(cx);
        rv.update(cx, |rv, cx| {
            assert_eq!(
                (rv.rows.len(), seams(rv)),
                (11, vec![(2, true), (1, true), (1, true)])
            );
            rv.set_option(Opt::Comments, true);
            rv.fold_all(true, cx);
            rv.relayout_all(&Pins::default());
            assert_eq!(seams(rv), [(2, false), (1, false), (1, false)]);
            for open in [true, false, true] {
                rv.toggle_run((rv.file, (false, 4)), cx);
                rv.relayout_all(&Pins::default());
                assert_eq!(seams(rv), [(2, false), (1, open), (1, false)]);
            }
            // Folded anew, nothing is left open. Shown, one shuts alone; shown again, none is shut.
            rv.set_option(Opt::Comments, false);
            rv.fold_all(false, cx);
            rv.relayout_all(&Pins::default());
            assert_eq!(
                (rv.rows.len(), seams(rv)),
                (11, vec![(2, true), (1, true), (1, true)])
            );
            rv.set_option(Opt::Comments, true);
            rv.fold_all(true, cx);
            rv.relayout_all(&Pins::default());
            assert_eq!(seams(rv), [(2, false), (1, false), (1, false)]);
        });
    }

    #[gpui::test]
    fn the_find_opens_the_comment_it_is_in_and_shuts_the_one_before(cx: &mut gpui::TestAppContext) {
        let rv = reviewing(cx);
        rv.update(cx, |rv, cx| {
            rv.set_option(Opt::Comments, true);
            rv.fold_all(true, cx);
            rv.relayout_all(&Pins::default());
            // In the second comment, then in the third.
            rv.dfind_regex = true;
            rv.find("second|third".to_owned(), cx);
            rv.relayout_all(&Pins::default());
            assert_eq!(seams(rv), [(2, false), (1, true), (1, false)]);
            assert_eq!((rv.matches.len(), rv.match_at), (2, 0));
            rv.step_find(true);
            rv.open_found(cx);
            rv.relayout_all(&Pins::default());
            assert_eq!(seams(rv), [(2, false), (1, false), (1, true)]);
            assert_eq!((rv.matches.len(), rv.match_at), (2, 1));
        });
    }

    #[gpui::test]
    fn a_line_gone_to_opens_the_comment_it_is_in(cx: &mut gpui::TestAppContext) {
        let rv = reviewing(cx);
        rv.update(cx, |rv, cx| {
            rv.set_option(Opt::Comments, true);
            rv.fold_all(true, cx);
            rv.relayout_all(&Pins::default());
            assert_eq!(rv.gap_of(2, false), Some(0));
            assert!(rv.open_run_of(2, false));
            rv.relayout_all(&Pins::default());
            assert_eq!(rv.row_of_line(2, false), Some(2));
            assert!(!rv.open_run_of(2, false));
        });
    }
}
