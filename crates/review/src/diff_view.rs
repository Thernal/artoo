//! Drawing one row of a file diff, and the small controls above it.

use crate::select::Sel;
use artoo_core::git::LineKind;
use artoo_core::rows::{self, Cell, FileData, Row, Side};
use artoo_core::storage::MarkStyle;
use artoo_ui_kit::hover::{CutInTip, TipOwned};
use artoo_ui_kit::{ROW_RADIUS, icons, px, theme};
use gpui::{
    AnyElement, App, FontStyle, HighlightStyle, MouseButton, Pixels, Point, Rgba, SharedString,
    StyledText, UnderlineStyle, div, prelude::*,
};
use std::rc::Rc;

/// A diff row's height and its code's size at 100 %.
pub const DIFF_ROW: f32 = 20.;
pub use artoo_review_api::CODE_SIZE;

/// Width of the `+`/`−` column in a unified diff.
const SIGN_WIDTH: f32 = 16.;

/// How rows are drawn right now.
#[derive(Clone, Copy)]
pub struct RowStyle<'a> {
    pub wrap: bool,
    /// Horizontal scroll, in pixels, when not wrapping.
    pub offset: f32,
    /// Width of one line-number column.
    pub gutter: f32,
    /// How changed words are drawn.
    pub marks: MarkStyle,
    /// Words the commit search is looking for; highlighted wherever they appear.
    pub terms: &'a artoo_core::search::Terms,
    /// This row is the one the find bar is on: its matches are drawn solid, not tinted.
    pub strong: bool,
    /// The selected text.
    pub sel: Option<Sel>,
    /// The lines of this file that have comments.
    pub notes: &'a [LineNote],
    /// The height of a line of code, in pixels (the zoom applied).
    pub row: f32,
    /// The annotation column is on; its cells (empty until blame is read).
    pub annot: Option<&'a [AnnCell]>,
    /// How many columns a tab is: the project's own (#205).
    pub tab: usize,
    /// The last row of its file's card: its tints round at the card's corners.
    pub last: bool,
    /// What is said on this line is open under it: its mark shows under the pointer alone.
    pub open: bool,
    /// Nothing of the file follows it.
    pub end: bool,
}

/// The card's corner inside its frame.
const CORNER: f32 = crate::stack::CARD_RADIUS - 1.;

impl RowStyle<'_> {
    /// The width taken by line numbers (and signs) in one row.
    pub fn chrome(&self, unified: bool) -> f32 {
        let annot = if self.annot.is_some() { ANNOT_W } else { 0. };
        if unified {
            2. * self.gutter + SIGN_WIDTH + annot
        } else {
            2. * self.gutter + 1. + annot
        }
    }
}

/// What the annotation column says about one line of the new side.
#[derive(Clone, Debug)]
pub struct AnnCell {
    pub id: git2::Oid,
    /// "Anna · 3 d" on the first line of a run by the same commit; nothing on the rest.
    pub label: Option<SharedString>,
    /// The commit's title, hash and age, for the tooltip.
    pub tip: SharedString,
    /// This line comes from the commit being viewed.
    pub current: bool,
}

/// The width of the annotation column.
pub use artoo_review_api::{LineNote, NoteTone};

pub const ANNOT_W: f32 = 172.;

/// A callback about a diff line: (on the removed side, line number, …).
type OnLine = Box<dyn Fn(bool, u32, &mut App)>;
/// … with the byte under the pointer, the click count and whether ⇧ was held.
type OnPress = Box<dyn Fn(bool, u32, usize, usize, bool, &mut App)>;
/// … with the byte under the pointer.
type OnDrag = Box<dyn Fn(bool, u32, usize, &mut App)>;
/// … with a window position.
type OnContext = Box<dyn Fn(bool, u32, Point<Pixels>, &mut App)>;
/// … the pointer on its number (at a window position) or off it.
type OnBlame = Box<dyn Fn(bool, u32, Option<Point<Pixels>>, &mut App)>;

/// What a row reports back.
pub struct Events {
    /// A gutter's + was clicked.
    pub comment: OnLine,
    /// A gutter's comment mark was clicked: open or fold what is on that line.
    pub toggle: OnLine,
    /// An annotation was clicked: open the commit that wrote the line.
    pub annotate: OnLine,
    /// The mouse went down on a line.
    pub press: OnPress,
    /// The pointer moved over a line with the button down.
    pub drag: OnDrag,
    /// A right click on a line, at a window position.
    pub context: OnContext,
    /// A long hover on a line number: who wrote that line (D19).
    pub blame: OnBlame,
    /// The pointer is on a line as it is drawn: where `c` writes.
    pub under: Rc<dyn Fn(bool, u32)>,
}

pub type OnEvents = Rc<Events>;

pub fn row(
    data: &FileData,
    row: Row,
    style: RowStyle<'_>,
    on_expand: impl Fn(usize, &mut App) + 'static,
    events: OnEvents,
) -> AnyElement {
    match row {
        Row::Gap { segment, count } => div()
            .id(("gap", segment))
            .h(px(30.))
            .flex()
            .items_center()
            .gap_2()
            .px(px(16.))
            .when(style.last, |s| s.rounded_b(px(CORNER)))
            .bg(theme::overlay(2))
            .font_family(theme::ui_font())
            .text_size(px(12.))
            .text_color(theme::muted())
            .cursor_pointer()
            .hover(|s| s.bg(theme::overlay(5)).text_color(theme::text()))
            .child(
                icons::icon("unfold")
                    .flex_none()
                    .size(px(14.))
                    .text_color(theme::muted()),
            )
            .child(format!(
                "{count} unchanged line{}",
                if count == 1 { "" } else { "s" }
            ))
            .on_click(move |_, _, cx| on_expand(segment, cx))
            .into_any_element(),
        Row::Split { left, right } => div()
            .w_full()
            .min_h(px(style.row))
            .flex()
            .group("diff-row")
            .child(half(&data.old, left, true, style, events.clone()))
            .child(div().w(px(1.)).flex_none().bg(theme::island_border()))
            .child(half(&data.new, right, false, style, events))
            .into_any_element(),
        // Drawn by the workspace, which owns the comments.
        Row::Thread(_) | Row::Request(_) | Row::Draft(_) | Row::Composer | Row::Decoration(_) => {
            div().into_any_element()
        }
        // No height: the row after it draws its mark (`folds`); a file's last thing, it keeps room for its own.
        Row::Comments { open, .. } => div()
            .when(style.end && !open, |s| s.h(px(crate::folds::TRAIL)))
            .into_any_element(),
        Row::Unified {
            cell,
            old,
            old_line,
            new_line,
        } => {
            let (line_bg, gutter_bg) = tints(cell.kind);
            let picked = picked_whole(&style, old, cell.line);
            // In the change's own colour, as The Design's.
            let (sign, tone) = match cell.kind {
                LineKind::Added => ("+", theme::success_text()),
                LineKind::Removed => ("−", theme::danger_text()),
                LineKind::Context => ("", theme::faint()),
            };
            div()
                .w_full()
                .min_h(px(style.row))
                .flex()
                .when_some(line_bg.filter(|_| !picked), |s, bg| s.bg(bg))
                .when(picked, picked_look)
                .when(style.last, |s| s.rounded_b(px(CORNER)))
                .group("diff-row")
                .children(annot_col(style, new_line, events.clone()))
                .child(gutter(
                    old_line,
                    gutter_bg,
                    style,
                    true,
                    None,
                    Some((true, events.clone())),
                ))
                .child(gutter(
                    new_line,
                    gutter_bg,
                    style,
                    false,
                    Some((old, cell.line, events.clone())),
                    Some((false, events.clone())),
                ))
                .child(
                    div()
                        .w(px(SIGN_WIDTH))
                        .flex_none()
                        .text_color(tone)
                        .child(sign),
                )
                .child(code(data.side(old), cell, old, style, events))
                .into_any_element()
        }
    }
}

/// Whether a selection that runs over lines holds line `line`: it is drawn whole, as what acts on the lines takes it.
fn picked_whole(style: &RowStyle<'_>, old: bool, line: u32) -> bool {
    style.sel.filter(|s| s.old == old).is_some_and(|s| {
        let (start, end) = s.ends();
        start.line < end.line
            && (start.line..=end.line).contains(&line)
            && !(line == end.line && end.byte == 0)
    })
}

/// A line picked whole: the selection's tint over its width, its edge lit.
fn picked_look(s: gpui::Div) -> gpui::Div {
    s.relative().bg(theme::selection()).child(
        div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(px(2.))
            .bg(theme::accent()),
    )
}

/// One side of a split row; an empty side is shaded.
fn half(
    side: &Side,
    cell: Option<Cell>,
    old: bool,
    style: RowStyle<'_>,
    events: OnEvents,
) -> impl IntoElement + use<> {
    let half = (div().flex_1().min_w_0().flex()).when(style.last, |s| match old {
        true => s.rounded_bl(px(CORNER)),
        false => s.rounded_br(px(CORNER)),
    });
    let Some(cell) = cell else {
        return half.bg(theme::panel());
    };
    let (line_bg, gutter_bg) = tints(cell.kind);
    let picked = picked_whole(&style, old, cell.line);
    half.when_some(line_bg.filter(|_| !picked), |s, bg| s.bg(bg))
        .when(picked, picked_look)
        .children(if old {
            None
        } else {
            annot_col(style, Some(cell.line), events.clone())
        })
        .child(gutter(
            Some(cell.line),
            gutter_bg,
            style,
            old,
            Some((old, cell.line, events.clone())),
            Some((old, events.clone())),
        ))
        .child(code(side, cell, old, style, events))
}

/// The annotation column beside a new-side line: who wrote it; a click opens the commit.
fn annot_col(style: RowStyle<'_>, line: Option<u32>, events: OnEvents) -> Option<AnyElement> {
    let cells = style.annot?;
    let n = line?;
    let cell = cells.get(n.checked_sub(1)? as usize);
    let col = div()
        .w(px(ANNOT_W))
        .flex_none()
        .px(px(6.))
        .text_size(px(11.));
    let Some(cell) = cell else {
        return Some(col.into_any_element());
    };
    let tip = cell.tip.clone();
    Some(
        col.id(("annot", u64::from(n)))
            .cut_in_tip()
            .text_color(if cell.current {
                theme::accent()
            } else {
                theme::muted()
            })
            .cursor_pointer()
            .hover(|s| s.text_color(theme::text()))
            .tooltip_show_delay(artoo_ui_kit::hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
            .children(cell.label.clone())
            .on_click(move |_, _, cx| (events.annotate)(false, n, cx))
            .into_any_element(),
    )
}

/// A line-number column; `comment` adds a + that appears on hover and starts a comment on that line,
/// `blame` (the side) a long hover on the column saying who wrote the line; `edge`, it stands at the card's left.
fn gutter(
    line: Option<u32>,
    bg: Option<Rgba>,
    style: RowStyle<'_>,
    edge: bool,
    comment: Option<(bool, u32, OnEvents)>,
    blame: Option<(bool, OnEvents)>,
) -> impl IntoElement + use<> {
    let side = blame.as_ref().is_some_and(|b| b.0);
    let blame = line.zip(blame);
    div()
        .id(("gutter", u64::from(side)))
        .w(px(style.gutter))
        .flex_none()
        .relative()
        .flex()
        .justify_end()
        .pr(px(12.))
        .when(style.last && edge, |s| s.rounded_bl(px(CORNER)))
        .text_color(match bg {
            Some(_) => theme::muted(),
            None => theme::quiet(),
        })
        .when_some(bg, |s, bg| s.bg(bg))
        // The workspace draws the tip: GPUI's tooltip shows on a row's first gutter only.
        .when_some(blame, |s, (l, (old, events))| {
            s.on_hover(move |on, window, cx| {
                (events.blame)(old, l, on.then(|| window.mouse_position()), cx)
            })
        })
        .children(line.map(|l| l.to_string()))
        .children(
            (comment.as_ref()).map(|(old, line, e)| under_pointer(*old, *line, e.under.clone())),
        )
        .children(comment.clone().and_then(|(old, line, events)| {
            let note = style
                .notes
                .iter()
                .find(|n| n.old == old && n.line == line)
                .copied()?;
            let tone = match note.tone {
                NoteTone::Request => theme::warning(),
                NoteTone::Draft => theme::renamed(),
                NoteTone::Agent => theme::agent(),
                NoteTone::Bookmark => theme::renamed(),
                NoteTone::Marked(rgb) => gpui::rgb(rgb),
            };
            Some(
                div()
                    .id(("comment-mark", u64::from(line) * 2 + u64::from(old)))
                    .absolute()
                    .left(px(1.))
                    .top(px(((style.row - 18.) / 2.).max(0.)))
                    .h(px(18.))
                    .px(px(1.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .rounded(px(ROW_RADIUS))
                    .text_size(px(10.))
                    .text_color(tone)
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    // Open under its line it says itself; the mark folds it, under the pointer.
                    .when(style.open && note.tone != NoteTone::Bookmark, |s| {
                        s.invisible().group_hover("diff-row", |s| s.visible())
                    })
                    .child(
                        icons::icon(if note.tone == NoteTone::Bookmark {
                            "bookmark"
                        } else {
                            "message"
                        })
                        .size(px(13.))
                        .text_color(tone),
                    )
                    // A double click opens or folds its notes once, as one click does.
                    .on_click(move |e: &gpui::ClickEvent, _, cx| {
                        if e.click_count() < 2 {
                            (events.toggle)(old, line, cx)
                        }
                    }),
            )
        }))
        .children(comment.and_then(|(old, line, events)| {
            if style.notes.iter().any(|n| n.old == old && n.line == line) {
                return None;
            }
            Some(
                div()
                    .id(("comment-plus", u64::from(line) * 2 + u64::from(old)))
                    .absolute()
                    .left(px(3.))
                    // Centred in its row whatever the code's size; the + an icon, as a glyph
                    // sat low in its box (the developer, 2026-10-23).
                    .top(px(((style.row - 18.) / 2.).max(0.)))
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ROW_RADIUS))
                    .bg(theme::accent())
                    .text_color(theme::base())
                    .cursor_pointer()
                    .invisible()
                    .group_hover("diff-row", |s| s.visible())
                    .child(icons::icon("plus").size(px(13.)).text_color(theme::base()))
                    .on_click(move |_, _, cx| (events.comment)(old, line, cx)),
            )
        }))
}

fn code(
    side: &Side,
    cell: Cell,
    old: bool,
    style: RowStyle<'_>,
    events: OnEvents,
) -> impl IntoElement + use<> {
    let (text, spans, marks) = side.line(cell.line);
    let found = style.terms.ranges(text);
    let picked = style
        .sel
        .filter(|s| s.old == old)
        .and_then(|s| s.in_line(cell.line, text.len()))
        // Within lines drawn whole, only a line picked in part says which part.
        .filter(|r| !(picked_whole(&style, old, cell.line) && r.len() >= text.len()));
    let runs = rows::runs(text, spans, marks, &found, picked);
    let original = text.to_owned();
    let (text, map) = rows::expand_tabs(text, style.tab);
    let highlights: Vec<_> = runs
        .into_iter()
        .map(|run| {
            (
                map[run.range.start]..map[run.range.end],
                HighlightStyle {
                    color: run.color.map(theme::code),
                    font_style: run.italic.then_some(FontStyle::Italic),
                    font_weight: run.bold.then_some(gpui::FontWeight::SEMIBOLD),
                    ..if run.selected {
                        HighlightStyle {
                            background_color: Some(theme::selection().into()),
                            ..Default::default()
                        }
                    } else if run.found && style.strong {
                        HighlightStyle {
                            color: Some(theme::base().into()),
                            background_color: Some(theme::warning().into()),
                            ..Default::default()
                        }
                    } else if run.found {
                        HighlightStyle {
                            background_color: Some(theme::warning_bg().into()),
                            ..Default::default()
                        }
                    } else if run.marked {
                        word_mark(style.marks, old)
                    } else {
                        HighlightStyle::default()
                    }
                },
            )
        })
        .collect();
    let text = StyledText::new(text).with_highlights(highlights);
    // Where a pointer position falls in the line's own text: the shaped text knows its columns, the
    // map undoes the tab expansion.
    let layout = text.layout().clone();
    let at: Rc<dyn Fn(Point<Pixels>) -> usize> = {
        let map = Rc::new((map, original));
        Rc::new(move |position| {
            let expanded = layout.index_for_position(position).unwrap_or_else(|e| e);
            to_original(&map.0, &map.1, expanded)
        })
    };
    let line = div().pl_2().text_color(theme::code_text());
    let line = if style.wrap {
        line.child(text)
    } else {
        line.relative()
            .left(px(-style.offset))
            .whitespace_nowrap()
            .child(text)
    };
    let line_no = cell.line;
    let under = events.under.clone();
    let (press, drag, context) = (events.clone(), events.clone(), events);
    let (at_press, at_drag) = (at.clone(), at);
    div()
        .id("code")
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .cursor_text()
        .relative()
        .child(line)
        .child(under_pointer(old, line_no, under))
        // A press puts the caret (or takes a word, or the line), a drag selects, a right click
        // opens the menu.
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            (press.press)(
                old,
                line_no,
                at_press(event.position),
                event.click_count,
                event.modifiers.shift,
                cx,
            )
        })
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button == Some(MouseButton::Left) {
                (drag.drag)(old, line_no, at_drag(event.position), cx)
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            (context.context)(old, line_no, event.position, cx)
        })
}

/// Laid over a part of line `line`: says it is under the pointer, as each frame draws it, so a scroll under a pointer
/// at rest is told too.
fn under_pointer(old: bool, line: u32, under: Rc<dyn Fn(bool, u32)>) -> impl IntoElement {
    gpui::canvas(
        move |bounds, window, _| {
            let at = window.mouse_position();
            if bounds.contains(&at) && window.content_mask().bounds.contains(&at) {
                under(old, line);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// The byte of the original text that tab-expanded byte `expanded` came from.
fn to_original(map: &[usize], text: &str, expanded: usize) -> usize {
    if expanded >= map[text.len()] {
        return text.len();
    }
    text.char_indices()
        .map(|(i, _)| i)
        .take_while(|&i| map[i] <= expanded)
        .last()
        .unwrap_or(0)
}

/// How a changed word is drawn: a stronger tint, or an underline in the line's own hue.
fn word_mark(marks: MarkStyle, removed: bool) -> HighlightStyle {
    let (tint, ink) = if removed {
        (theme::removed_word(), theme::removed())
    } else {
        (theme::added_word(), theme::added())
    };
    match marks {
        MarkStyle::Tinted => HighlightStyle {
            background_color: Some(tint.into()),
            ..Default::default()
        },
        MarkStyle::Underlined => HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(2.),
                color: Some(ink.into()),
                wavy: false,
            }),
            ..Default::default()
        },
    }
}

/// Two sample lines, for the Settings page: what a changed word looks like in `marks`.
pub fn mark_preview(marks: MarkStyle) -> impl IntoElement {
    // One changed line side by side, as The Design's 238 shows it: each side its line's number on its gutter's tint,
    // then the line with the word that changed marked.
    let side = |text: &'static str, removed: bool, changed: &'static str| {
        let at = text.find(changed).unwrap_or(0);
        let (line_bg, gutter_bg) = tints(if removed {
            LineKind::Removed
        } else {
            LineKind::Added
        });
        div()
            .flex_1()
            .min_w_0()
            .h(px(DIFF_ROW))
            .flex()
            .overflow_hidden()
            .font_family(theme::code_font())
            .text_size(px(CODE_SIZE))
            .line_height(px(DIFF_ROW))
            .child(
                div()
                    .flex_none()
                    .w(px(36.))
                    .pr(px(8.))
                    .flex()
                    .justify_end()
                    .when_some(gutter_bg, |s, bg| s.bg(bg))
                    .text_color(theme::faint())
                    .child("42"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(8.))
                    .overflow_hidden()
                    .when_some(line_bg, |s, bg| s.bg(bg))
                    .child(
                        StyledText::new(text)
                            .with_highlights([(at..at + changed.len(), word_mark(marks, removed))]),
                    ),
            )
    };
    div()
        .flex()
        .child(side("    if commits.len() > MAX_COMMITS {", true, ">"))
        .child(div().flex_none().w(px(1.)).bg(theme::island_border()))
        .child(side("    if commits.len() >= MAX_COMMITS {", false, ">="))
}

fn tints(kind: LineKind) -> (Option<Rgba>, Option<Rgba>) {
    match kind {
        LineKind::Context => (None, None),
        LineKind::Added => (Some(theme::added_line()), Some(theme::added_gutter())),
        LineKind::Removed => (Some(theme::removed_line()), Some(theme::removed_gutter())),
    }
}

/// What a working-tree file's part is, as the glyph on its card's side (Design round 14, W2) with its sentence as the
/// tip: staged a ring with a dot, not staged a dashed ring; untracked and partly staged take the nearer one.
pub fn file_tag(tag: Option<&'static str>) -> Option<gpui::Stateful<gpui::Div>> {
    use artoo_ui_kit::hover::Hover;
    tag.map(|t| {
        let (glyph, tip) = match t {
            "staged" => ("staged", "Staged: in the next commit"),
            "partly staged" => ("staged", "Partly staged: some of it is in the next commit"),
            "untracked" => ("not-staged", "Untracked: not in git yet"),
            _ => ("not-staged", "Not staged: only on disk"),
        };
        div()
            .id(SharedString::from(format!("file-tag-{t}")))
            .size(px(16.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(icons::icon(glyph).size(px(14.)).text_color(theme::muted()))
            .tip(tip)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_in_expanded_text_maps_back_to_the_original_byte() {
        let (_, map) = rows::expand_tabs("\tab\tc", 4);
        // "    ab  c": the tab is columns 0..4, a=4, b=5, tab=6..8, c=8.
        assert_eq!(to_original(&map, "\tab\tc", 0), 0);
        assert_eq!(to_original(&map, "\tab\tc", 3), 0);
        assert_eq!(to_original(&map, "\tab\tc", 4), 1);
        assert_eq!(to_original(&map, "\tab\tc", 6), 3);
        assert_eq!(to_original(&map, "\tab\tc", 99), 5);
    }
}
