//! Going to a line (#7): the line typed after `c` — digits, a minus first for a removed line, ↑ ↓ stepping it, ⇧↑ ⇧↓
//! making a range, `n` `p` the next or the previous change, carried into the next file at the last (#191) —; with
//! nothing typed, the change you are at; the marker on its row, the run of unchanged lines that holds it opened,
//! where ↵ writes, and the prompt drawn:
//! under the marked line, or over the diff while the line is on no row. Its field is one of the tab's inputs
//! (`input`); the tab lays the rows out and opens the composer (`ReviewEvent::GoLine`).

use crate::review::{Review, ReviewEvent};
use artoo_core::rows::Segment;
use artoo_core::textedit::TextEdit;
use artoo_shell_api::{Input, Typed};

use artoo_ui_kit::components::{Cap, keycap};
use artoo_ui_kit::input::{self, Area, Edit};
use artoo_ui_kit::{ROW_RADIUS, hover, px, theme};
use gpui::{App, Div, Entity, Keystroke, WeakEntity, div, prelude::*};
use std::rc::Rc;

pub use artoo_review_api::GoLineKey;
/// The field of the line typed after `c` among the tab's inputs.
pub const INPUT: &str = artoo_review_api::GOLINE_INPUT;

impl Review {
    /// The line after `c` starts empty: it stands for the change you are at (#191), the first when none; the card's
    /// header counts it, `change 1 of 5`.
    pub fn open_goline(&mut self) {
        self.goline_area = Area::default();
        self.goline = Some(String::new());
        self.goline_anchor = None;
        if !self.changes.is_empty() {
            self.change_at.get_or_insert(0);
        }
    }

    /// The marker goes, nothing written.
    pub fn close_goline(&mut self) {
        self.goline = None;
        self.goline_row = None;
        self.goline_anchor = None;
    }

    /// Key `key` on the line typed.
    pub fn goline_key(&mut self, key: &Keystroke, cx: &mut App) -> GoLineKey {
        let Some(mut text) = self.goline.clone() else {
            return GoLineKey::Kept;
        };
        if matches!(key.key.as_str(), "up" | "down") {
            let step: i64 = if key.key == "up" { -1 } else { 1 };
            let Some((old, line)) = self.goline_target() else {
                return GoLineKey::Kept;
            };
            // ⇧ makes a range from where the marker was; a plain step leaves it.
            self.goline_anchor = match key.modifiers.shift {
                true => Some(self.goline_anchor.unwrap_or(line)),
                false => None,
            };
            let next = (i64::from(line) + step).max(1);
            self.goline = Some(format!("{}{next}", if old { "-" } else { "" }));
            return GoLineKey::Moved;
        }
        // `n` `p`: the next or the previous change; past the file's last, the next file's first (#191).
        let plain = !key.modifiers.shift
            && !key.modifiers.control
            && !key.modifiers.alt
            && !key.modifiers.platform;
        if plain && matches!(key.key.as_str(), "n" | "p") {
            let forward = key.key == "n";
            let n = self.changes.len();
            let at = self.change_at;
            let next = match (at, forward) {
                (None, true) => Some(0),
                (Some(at), true) => (at + 1 < n).then_some(at + 1),
                (None, false) => n.checked_sub(1),
                (Some(at), false) => at.checked_sub(1),
            };
            let Some(next) = next.filter(|&next| next < n) else {
                return GoLineKey::Carry { forward };
            };
            self.change_at = Some(next);
            self.goline_anchor = None;
            if let Some((old, line)) = self.change_line(next) {
                self.goline = Some(format!("{}{line}", if old { "-" } else { "" }));
                self.goline_area = Area::default();
            }
            return GoLineKey::Moved;
        }
        let edit = &mut self.goline_area.edit;
        let done = input::edit(&mut text, edit, key, cx);
        self.goline = Some(text.clone());
        match done {
            Edit::Escape => GoLineKey::Close,
            // Digits, and a minus first for a removed line.
            Edit::Changed => {
                let keep = |(i, c): &(usize, char)| c.is_ascii_digit() || (*i == 0 && *c == '-');
                let filtered: String = text
                    .chars()
                    .enumerate()
                    .filter(keep)
                    .map(|(_, c)| c)
                    .collect();
                if filtered != text {
                    // The caret stays after the chars it followed.
                    let before = text[..edit.caret()]
                        .chars()
                        .enumerate()
                        .filter(keep)
                        .count();
                    *edit = TextEdit::new(filtered.as_str());
                    edit.place(before, false);
                    self.goline = Some(filtered);
                }
                GoLineKey::Moved
            }
            Edit::Enter { .. } => GoLineKey::Finish,
            Edit::Selected | Edit::Ignored => GoLineKey::Kept,
        }
    }

    /// The marker on the row of the typed line, it and the prompt under it in view; folded away, the run that
    /// holds it, which ↵ opens. The rows are laid out first: the prompt's row moves with the marker.
    pub fn place_marker(&mut self) {
        self.goline_row = self
            .goline_target()
            .and_then(|(old, line)| self.row_of_line(line, old));
        if let Some(at) = self.goline_row {
            self.reveal_rows(at..at + 2);
        } else if let Some(gap) = self
            .goline_target()
            .and_then(|(old, line)| self.gap_of(line, old))
        {
            self.reveal_rows(gap..gap + 1);
        }
    }

    /// Where ↵ on the line typed writes — a line of the file read in Code (`file`), else a side's line of the
    /// diff's file —, the marker gone; why not when there is no such line; None with no file laid out.
    pub fn goline_at(&mut self, file: bool) -> Option<Result<(bool, u32, u32), String>> {
        if file {
            let line = self
                .goline
                .as_deref()
                .and_then(|t| t.parse::<u32>().ok())
                .unwrap_or(0);
            let count = self.file_view.as_ref().map_or(0, |v| v.line_count());
            if line == 0 || line as usize > count {
                return Some(Err(format!("This file has {count} lines.")));
            }
            self.goline = None;
            return Some(Ok((false, line, line)));
        }
        let data = self.data.clone()?;
        let (old, first, last) = self.goline_range()?;
        let count = data.side(old).count();
        if first == 0 || last > count {
            let side = if old { "old" } else { "new" };
            return Some(Err(format!("This file has {count} {side} lines.")));
        }
        self.close_goline();
        Some(Ok((old, first, last)))
    }

    /// The collapsed run of unchanged lines (or the folded comment) that holds `line` opened, unless the line shows: whether there was one
    /// (the rows are laid out again then).
    pub fn open_run_of(&mut self, line: u32, old: bool) -> bool {
        if self.row_of_line(line, old).is_some() {
            return false;
        }
        // In a folded comment, which may be in such a run itself.
        if self.open_comment_of(line, old) {
            return true;
        }
        let Some(data) = &self.data else {
            return false;
        };
        let hit = data.segments.iter().position(|s| match s {
            Segment::Same {
                old: o,
                new: n,
                len,
            } => {
                let start = if old { *o } else { *n };
                line >= start && line < start + len
            }
            Segment::Change(_) => false,
        });
        hit.map(|segment| self.expanded.insert(segment)).is_some()
    }

    /// The line typed, as a field: with its caret while it has the keyboard (`active`).
    fn goline_field(&self, text: &str, active: bool, this: WeakEntity<Review>) -> Div {
        self.goline_area.field_of(
            text,
            active,
            "",
            false,
            |rv: &mut Review| Some(&mut rv.goline_area),
            this,
        )
    }

    /// The prompt of `c` under the marked line, `indent` in; its field `active` with the keyboard. None while
    /// nothing is typed.
    pub fn render_goline_row(
        &self,
        indent: f32,
        active: bool,
        this: WeakEntity<Review>,
    ) -> Option<Div> {
        let text = self.goline.as_ref()?;
        // With nothing typed the line is the change you are at, said; a range says its ends (#191).
        let (label, said) = match (self.goline_anchor, self.goline_range()) {
            (Some(_), Some((_, first, last))) if first != last => {
                (format!("Lines {first}–{last}"), None)
            }
            (_, Some((_, line, _))) if text.is_empty() => {
                ("Line".to_owned(), Some(line.to_string()))
            }
            _ => ("Line".to_owned(), None),
        };
        let ranged = label.starts_with("Lines");
        let field = (!ranged).then(|| self.goline_field(text, active, this));
        Some(
            div()
                .w_full()
                .flex()
                .pl(px(indent))
                .pr(px(12.))
                .py(px(4.))
                .child(
                    div()
                        .max_w(px(640.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py(px(6.))
                        // A quiet card under the line (Design round 91, D3): the comment glyph, Line and its number, how
                        // to take a range.
                        .rounded(px(ROW_RADIUS))
                        .border_1()
                        .border_color(theme::float_ring())
                        .bg(theme::floating())
                        .shadow_md()
                        .font_family(theme::ui_font())
                        .text_size(px(12.))
                        .child(
                            artoo_ui_kit::icons::icon("message")
                                .size(px(13.))
                                .text_color(theme::accent_text()),
                        )
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .child(label),
                        )
                        .children(said.map(|line| {
                            div()
                                .font_family(theme::code_font())
                                .text_color(theme::text())
                                .child(line)
                        }))
                        .children(field.map(|field| {
                            div()
                                .min_w(px(24.))
                                .font_family(theme::code_font())
                                .child(field)
                        }))
                        // How to take more lines, past a hairline: the keys a cap each, then the words (the owner,
                        // 2026-12-22: no Enter hint, the range drawn better).
                        .child(div().w(px(1.)).h(px(14.)).bg(theme::island_border()))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(11.))
                                .text_color(theme::muted())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(2.))
                                        .children(["⇧", "↑", "↓"].map(|k| keycap(k, Cap::Plain))),
                                )
                                .child("select lines"),
                        ),
                ),
        )
    }

    /// The prompt of `c` over the diff while the line is on no row: what it aims at and the line's text; None
    /// while the marker is on a row or nothing is typed. Its field `active` with the keyboard.
    pub fn render_goline(&self, active: bool, this: WeakEntity<Review>) -> Option<Div> {
        if self.goline_row.is_some() {
            return None;
        }
        let text = self.goline.as_ref()?;
        let field = self.goline_field(text, active, this);
        let target = self.goline_target();
        let preview = target.and_then(|(old, line)| {
            let data = self.data.as_ref()?;
            (line >= 1 && line <= data.side(old).count())
                .then(|| data.side(old).line(line).0.trim().to_owned())
        });
        let hint = match (target, &preview, self.goline_row) {
            (None, ..) if !text.is_empty() => "type a line number".to_owned(),
            (None, ..) => "no changes in this file".to_owned(),
            (Some(_), None, _) => "no such line in this file".to_owned(),
            (Some(_), Some(_), None) => "inside unchanged lines · ↵ opens them".to_owned(),
            _ => "↵ comment here".to_owned(),
        };
        Some(
            div()
                .absolute()
                .bottom(px(16.))
                .left(px(16.))
                .max_w(px(520.))
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .py_2()
                .rounded(px(ROW_RADIUS))
                .border_2()
                .border_color(theme::focus())
                .bg(theme::floating())
                .shadow_lg()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_color(theme::muted()).child("Comment on line"))
                        .child(
                            div()
                                .min_w(px(60.))
                                .font_family(theme::code_font())
                                .child(field),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme::faint())
                                .child(hint),
                        ),
                )
                .children(preview.map(|code| {
                    hover::cut("preview", code)
                        .font_family(theme::code_font())
                        .text_size(px(12.))
                        .text_color(theme::muted())
                }))
                .child(
                    div().text_size(px(11.)).text_color(theme::faint()).child(
                        "digits move the marker · ↑↓ step · −12 a removed line · ↵ open · esc",
                    ),
                ),
        )
    }
}

/// The line typed after `c` as one of the tab's inputs: ↑ ↓ step it; what moves the marker, writes there or closes
/// is the tab's to follow (`ReviewEvent::GoLine`); one left closes.
pub fn input(review: Entity<Review>) -> Input {
    let (open, key, left, selected) = (
        review.downgrade(),
        review.downgrade(),
        review.downgrade(),
        review.downgrade(),
    );
    Input {
        id: INPUT,
        open: Rc::new(move |cx| {
            open.upgrade()
                .is_some_and(|rv| rv.read(cx).goline.is_some())
        }),
        key: Rc::new(move |event, _, cx| {
            key.update(cx, |rv, cx| match rv.goline_key(&event.keystroke, cx) {
                GoLineKey::Close => Typed::Leave,
                GoLineKey::Kept => Typed::Kept,
                done => {
                    cx.emit(ReviewEvent::GoLine(done));
                    Typed::Kept
                }
            })
            .unwrap_or(Typed::Kept)
        }),
        left: Rc::new(move |cx| {
            left.update(cx, |rv, cx| {
                if rv.goline.is_some() {
                    rv.close_goline();
                    cx.emit(ReviewEvent::GoLine(GoLineKey::Close));
                }
            })
            .ok();
        }),
        selected: Rc::new(move |cx| {
            let rv = selected.upgrade()?;
            rv.read(cx)
                .goline_area
                .edit
                .selected_text()
                .map(str::to_owned)
        }),
        caret: Rc::new(|_| true),
    }
}
