//! A page's side panel (#49): one island of sections one under the other, each folding to a header that still
//! says what is in it (a count, the first item, how far the review is). An open section with a list shares the
//! room left with the other (`open_share`); one without takes what its rows need. The features draw their own
//! sections with these; the tab puts them in the panel.

use crate::hover::cut;
use crate::{icons, island, motion, px, theme, tokens};
use gpui::{AnyElement, App, ClickEvent, Div, SharedString, Stateful, div, prelude::*};

/// The height of a section's header, folded or open.
pub const HEADER: f32 = 33.;

/// The height of the band inside it.
const BAND: f32 = 28.;

/// A section's header: its words, folded or open.
pub struct Head {
    pub title: String,
    /// How many it holds, after the title.
    pub count: Option<String>,
    /// What it holds, said while it is folded.
    pub summary: Option<String>,
    /// At its right: its controls.
    pub end: Vec<AnyElement>,
    /// Folded, or it does not open.
    pub folded: bool,
    /// Whether it opens at all (one file's Changes does not).
    pub opens: bool,
    /// A band or not whatever it is, else folded alone: open under one folded to its own (The Design's 103), plain
    /// folded at the panel's foot (its 107).
    pub band: Option<bool>,
}

/// Section `id`'s header (`fold-commits`): the fold chevron, its title and count, what it holds when folded at its
/// right, then its controls; a click on it calls `fold`. Folded it is a band (The Design's `.cs-h.band`), open plain
/// (`.cs-h`).
pub fn head(id: &'static str, h: Head, fold: impl Fn(&mut App) + 'static) -> Stateful<Div> {
    let folded = h.folded;
    let (title, key) = split_key(&h.title);
    let band = div()
        .flex_1()
        .min_w_0()
        .h(px(BAND))
        .pl(px(6.))
        .pr(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(tokens::RADIUS_SM))
        .when(h.band.unwrap_or(folded), |s| s.bg(theme::overlay(3)));
    let inside = div()
        .id(id)
        .flex_none()
        .h(px(HEADER))
        .pt(px(3.))
        .px(px(8.))
        .flex()
        .when(h.opens, |s| {
            s.cursor_pointer().on_click(
                // A double click folds or opens it once, as one click does.
                move |e: &ClickEvent, _, cx| {
                    if e.click_count() < 2 {
                        fold(cx)
                    }
                },
            )
        });
    let band = band
        // The chevron turns as it folds (#56, 1).
        .child(motion::toward(
            icons::icon("chevron").size(px(14.)).text_color(if h.opens {
                theme::faint()
            } else {
                theme::panel()
            }),
            (id, 1usize),
            !folded,
            false,
            motion::FAST,
            |chevron, v| {
                chevron.with_transformation(gpui::Transformation::rotate(gpui::radians(
                    -std::f32::consts::FRAC_PI_2 * (1. - v),
                )))
            },
        ))
        .child(crate::components::section_head(title).flex_none())
        .children(h.count.map(|n| {
            div()
                .flex_none()
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::faint())
                .child(SharedString::from(n))
        }))
        // The key that gives its list the keyboard, while it has it: a keycap, not words (#208).
        .children(key.map(|key| crate::keys::caps(&key, crate::keys::On::Plain)))
        // What it holds, at the right while it is folded.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_end()
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::faint())
                .children(
                    h.summary
                        .filter(|_| folded)
                        .map(|said| cut("summary", said)),
                ),
        )
        .children(h.end);
    inside.child(band)
}

/// The line over a list a page's tab opened: what the tab does not say (`said`: a comparison's range, how far the
/// review is), the key of `tag` (a title's, `Head`), its controls at the right. No name, no count and no fold: the tab
/// has them. As tall as a section's header, its words on the rows' line.
pub fn line(said: AnyElement, tag: &str, end: Vec<AnyElement>) -> Div {
    div()
        .flex_none()
        .h(px(HEADER))
        .pt(px(3.))
        .pl(px(16.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::muted())
        .child(div().flex_1().min_w_0().flex().child(said))
        .children(
            split_key(tag)
                .1
                .map(|key| crate::keys::caps(&key, crate::keys::On::Plain)),
        )
        .children(end)
}

/// A title and the key at its end, `Commits · ⌃2` (`Ctrl+2` off a Mac): the key apart.
fn split_key(title: &str) -> (String, Option<String>) {
    match title.rsplit_once(" · ") {
        Some((t, key)) if key.starts_with('⌃') || key.starts_with("Ctrl") => {
            (t.to_owned(), Some(key.to_owned()))
        }
        _ => (title.to_owned(), None),
    }
}

/// The panel at `width`, its sections one under the other; with none of them open (`open_lists`) they sit at the
/// top. No outline says which of its lists has the keyboard: the row the keys are on is ringed (Design round 94,
/// States: focus from the keyboard alone, a ring inside a row).
pub fn panel(width: f32, sections: Vec<AnyElement>, open_lists: usize) -> Div {
    island()
        .w(px(width))
        .flex_none()
        .h_full()
        // The Design's `.cside`: its first header 10 under its top, 3 of them the header's own.
        .pt(px(7.))
        .children(sections)
        // Everything folded: the sections sit at the top.
        .when(open_lists == 0, |s| s.child(div().flex_1()))
}

/// The room between two sections, no rule (The Design's `.cside`: 10 apart, less the 6 under a section's rows and
/// the 3 a header has over its band); the one over it `folded` has 2 under its band alone.
pub fn gap(folded: bool) -> Div {
    div().flex_none().h(px(if folded { 5. } else { 1. }))
}

/// A section that shares the panel's height with the other open one: its share grows from nothing (its header
/// alone) as it opens, and back as it folds (#56, 1).
pub fn open_share(section: Div, id: &'static str, open: bool) -> impl IntoElement {
    motion::toward(section, id, open, false, motion::BASE, |s, v| {
        s.flex_grow(v)
            .flex_shrink(1.)
            .flex_basis(px(0.))
            .min_h(px(motion::mix(HEADER, 120., v)))
    })
}

/// A section at the panel's foot under one that takes the room (The Design's commit page, `.cside`): as tall as its
/// rows, half the panel at most, its list scrolling past that; it opens from its header and folds back to it.
pub fn foot_share(section: Div, id: &'static str, open: bool) -> impl IntoElement {
    motion::toward(section, id, open, false, motion::BASE, |s, v| {
        s.flex_none()
            .min_h(px(HEADER))
            .max_h(gpui::relative(0.5 * v))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_titles_key_is_drawn_apart() {
        use super::split_key;
        assert_eq!(
            split_key("Commits · ⌃2"),
            ("Commits".into(), Some("⌃2".into()))
        );
        assert_eq!(
            split_key("Changes ✓ · Ctrl+3"),
            ("Changes ✓".into(), Some("Ctrl+3".into()))
        );
        assert_eq!(split_key("Versions · 3"), ("Versions · 3".into(), None));
    }
}
