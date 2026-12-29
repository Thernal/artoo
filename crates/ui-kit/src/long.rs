//! What someone wrote, when it is long (the owner, 2026-12-29): over six lines it shows three and `Show more`, wherever
//! a comment is drawn; six or fewer are always whole. What was opened stays open until the app quits.

use crate::{px, room::Heights, theme};
use gpui::{AnyElement, Div, SharedString, div, prelude::*};
use std::cell::RefCell;
use std::collections::HashSet;

/// A line of a comment's words.
const LINE: f32 = 21.;
/// The most lines shown whole, and how many a longer text keeps.
const WHOLE: f32 = 6.;
const KEPT: f32 = 3.;

thread_local! {
    static OPEN: RefCell<HashSet<String>> = RefCell::default();
    static HEIGHTS: Heights = Heights::default();
}

/// `full`, the words `text` as drawn, cut to three lines when they take more than six. `key` names the comment they are
/// of, one name wherever it is drawn.
pub fn long(key: impl Into<String>, text: &str, full: AnyElement) -> Div {
    let key: String = key.into();
    let id = SharedString::from(format!("long-{key}"));
    let heights = HEIGHTS.with(Heights::clone);
    // Measured as last drawn; before it is, by its own lines.
    let height = match heights.get(&key) {
        0. => guess(text) * f32::from(px(LINE)),
        height => height,
    };
    let inner = div()
        .relative()
        .flex_none()
        .child(full)
        .child(heights.measure(key.clone()));
    if !is_long(height, f32::from(px(LINE))) {
        return div().child(inner);
    }
    let open = OPEN.with(|o| o.borrow().contains(&key));
    div()
        .child(
            div()
                .overflow_hidden()
                .when(!open, |s| s.max_h(px(LINE * KEPT)))
                .child(inner),
        )
        .child(
            div().flex().child(
                div()
                    .id(id)
                    .h(px(LINE))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::text()))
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

/// Whether words `height` tall are more than six lines of `line`.
fn is_long(height: f32, line: f32) -> bool {
    height > line * WHOLE + 2.
}

/// How many lines `text` takes at the least, a long one wrapping about every 120 characters.
fn guess(text: &str) -> f32 {
    let lines = text.trim().lines().filter(|l| !l.trim().is_empty());
    lines.map(|l| 1. + (l.len() / 120) as f32).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_lines_are_whole_and_seven_are_cut() {
        let text = |n: usize| vec!["a line"; n].join("\n");
        let long = |n| is_long(guess(&text(n)) * LINE, LINE);
        assert!(!long(5));
        assert!(!long(6));
        assert!(long(7));
        // One line that wraps past six is as long as seven of its own.
        assert!(is_long(guess(&"word ".repeat(200)) * LINE, LINE));
        assert!(!is_long(guess(&"word ".repeat(60)) * LINE, LINE));
    }
}
