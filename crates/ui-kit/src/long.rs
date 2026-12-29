//! What someone wrote, when it is long (the owner, 2026-12-29): in a panel at the right, whose comments do not fold, over
//! six lines show three and `Show more`; six or fewer are always whole. In the diff and on a page a comment is whole: it
//! folds. What was opened stays open until the app quits.

use crate::{px, theme};
use gpui::{AnyElement, Div, SharedString, TextLayout, canvas, div, prelude::*};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// A line of a comment's words.
const LINE: f32 = 21.;
/// The most lines shown whole, and how many a longer text keeps.
const WHOLE: usize = 6;
const KEPT: usize = 3;
/// Pictures and the like have no lines: as tall as this many, they are long too.
const TALL: f32 = 12.;

/// A text as last drawn: how many lines it has, where the last one kept ends, and how tall it all is.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Drawn {
    lines: usize,
    kept: f32,
    height: f32,
}

thread_local! {
    static OPEN: RefCell<HashSet<String>> = RefCell::default();
    static DRAWN: RefCell<HashMap<String, Drawn>> = RefCell::default();
    /// The lines of the text being laid out, top and bottom; None while no one asks.
    static LINES: RefCell<Option<Vec<(f32, f32)>>> = const { RefCell::new(None) };
}

/// Laid over a text of `layout`: tells the long text it is in where its lines are.
pub(crate) fn lines_of(layout: TextLayout) -> impl IntoElement {
    canvas(
        move |_, _, _| {
            LINES.with_borrow_mut(|lines| {
                let Some(lines) = lines else { return };
                let (bounds, height) = (layout.bounds(), f32::from(layout.line_height()));
                let count = (f32::from(bounds.size.height) / height).round() as usize;
                let top = f32::from(bounds.top());
                lines.extend(
                    (0..count).map(|n| (top + n as f32 * height, top + (n + 1) as f32 * height)),
                );
            })
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// `full`, the words `text` as drawn, cut to three lines when they take more than six. `key` names the comment they are
/// of, one name wherever it is drawn.
pub fn long(key: impl Into<String>, text: &str, full: AnyElement) -> Div {
    let key: String = key.into();
    let id = SharedString::from(format!("long-{key}"));
    let line = f32::from(px(LINE));
    // As last drawn; before it is, by its own lines.
    let drawn = DRAWN.with_borrow(|d| d.get(&key).copied());
    let drawn = drawn.unwrap_or_else(|| guess(text, line));
    let measured = key.clone();
    let inner = div()
        .relative()
        .flex_none()
        .child(canvas(|_, _, _| LINES.set(Some(Vec::new())), |_, _, _, _| {}).absolute())
        .child(full)
        .child(
            canvas(
                move |bounds, window, _| {
                    let lines = LINES.take().unwrap_or_default();
                    let now = drawn_as(
                        lines,
                        f32::from(bounds.top()),
                        f32::from(bounds.size.height),
                        line,
                    );
                    let was = DRAWN.with_borrow_mut(|d| d.insert(measured.clone(), now));
                    let same = was.is_some_and(|was| {
                        was.lines == now.lines
                            && (was.kept - now.kept).abs() < 0.5
                            && (was.height - now.height).abs() < 0.5
                    });
                    if !same {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );
    if !is_long(drawn, line) {
        return div().child(inner);
    }
    let open = OPEN.with(|o| o.borrow().contains(&key));
    div()
        .child(
            div()
                .overflow_hidden()
                .when(!open, |s| s.max_h(gpui::px(drawn.kept)))
                .child(inner),
        )
        .child(
            div().flex().pt(px(2.)).child(
                div()
                    .id(id)
                    .h(px(LINE))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(theme::accent_text())
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .child(if open { "Show less" } else { "Show more" })
                    // Not the card's press, which folds it or goes to its line.
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        OPEN.with(|o| {
                            let mut o = o.borrow_mut();
                            if !o.remove(&key) {
                                o.insert(key.clone());
                            }
                        });
                        window.refresh();
                    }),
            ),
        )
}

/// A text from `top`, `height` tall, by its `lines`: those side by side (a table's cells) are one, so what is kept ends
/// under a line and never cuts one.
fn drawn_as(mut lines: Vec<(f32, f32)>, top: f32, height: f32, line: f32) -> Drawn {
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows: Vec<(f32, f32)> = Vec::new();
    for (from, to) in lines {
        match rows.last_mut() {
            Some(row) if from < row.1 - 1. => row.1 = row.1.max(to),
            _ => rows.push((from, to)),
        }
    }
    // What stands before the third line may be a picture: no more of it than the tallest kept.
    let ends = rows.iter().take(KEPT).map(|row| row.1 - top);
    let kept = ends.rev().find(|&end| end <= line * TALL);
    Drawn {
        lines: rows.len(),
        kept: kept.unwrap_or(line * KEPT as f32),
        height,
    }
}

/// Whether words drawn so are more than six lines of `line`.
fn is_long(drawn: Drawn, line: f32) -> bool {
    drawn.lines > WHOLE || drawn.height > line * TALL
}

/// How `text` is drawn, at the least: a long line wraps about every 120 characters.
fn guess(text: &str, line: f32) -> Drawn {
    let lines = text.trim().lines().filter(|l| !l.trim().is_empty());
    let lines = lines.map(|l| 1 + l.len() / 120).sum::<usize>();
    Drawn {
        lines,
        kept: line * KEPT as f32,
        height: line * lines as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_lines_are_whole_and_seven_are_cut() {
        let long = |text: &str| is_long(guess(text, LINE), LINE);
        let lines = |n: usize| vec!["a line"; n].join("\n");
        assert!(!long(&lines(6)));
        assert!(long(&lines(7)));
        // One line that wraps past six is as long as seven of its own.
        assert!(long(&"word ".repeat(200)));
        assert!(!long(&"word ".repeat(60)));
    }

    #[test]
    fn what_is_kept_ends_under_its_third_line() {
        // A heading, two cells side by side, one of them two lines, then a paragraph: rooms between them.
        let lines = vec![
            (100., 126.),
            (136., 157.),
            (136., 178.),
            (188., 209.),
            (209., 230.),
        ];
        let drawn = drawn_as(lines, 100., 130., 21.);
        assert_eq!((drawn.lines, drawn.kept), (4, 109.));
        // Nothing but a picture: three lines' worth of it.
        let picture = drawn_as(Vec::new(), 0., 400., 21.);
        assert_eq!(picture.kept, 63.);
        assert!(is_long(picture, 21.));
    }
}
