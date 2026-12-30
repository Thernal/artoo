//! Signing in as The Design draws it (round 98): one way in on a card, the easiest this computer has, and every other a
//! row of a list under Other ways. Drawn alike on Merge requests, the welcome and in Settings → Accounts.

use artoo_ui_kit::components::{self, Kind, Size, button_with};
use artoo_ui_kit::{discussion, hover, icons, motion, px, theme, tokens};
use gpui::{AnyElement, Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*};

/// The card's width, and the list's.
pub(crate) const CARD: f32 = 380.;
pub(crate) const LIST: f32 = 480.;
/// Where a page of its own starts it: it grows downwards, its head staying where it is (The Design's 180).
pub(crate) const TOP: f32 = 180.;
/// The bar of a list it is drawn in instead, over it.
pub(crate) const BAR: f32 = 43.;

/// What stands before a way's words: whose account it is, or the way's glyph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Face(String),
    Glyph(&'static str),
}

fn mark(mark: Mark) -> AnyElement {
    match mark {
        Mark::Face(name) => discussion::avatar(&name, false, 28.)
            .flex_none()
            .into_any_element(),
        Mark::Glyph(glyph) => div()
            .flex_none()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(tokens::RADIUS_MD))
            .bg(theme::overlay(5))
            .child(icons::icon(glyph).size(px(15.)).text_color(theme::muted()))
            .into_any_element(),
    }
}

/// Two lines, each cut at its end: a name and what is said of it.
fn words(id: impl Into<ElementId>, name: String, sub: String, off: bool) -> Div {
    let id = id.into();
    let line = |part: &'static str, text: String| {
        hover::cut(
            ElementId::from((id.clone(), SharedString::from(part))),
            text,
        )
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            line("name", name)
                .text_size(px(tokens::FONT_SIZE_BODY))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if off { theme::muted() } else { theme::text() }),
        )
        .child(
            line("sub", sub)
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::faint()),
        )
}

fn edge(d: Div) -> Div {
    d.w_full()
        .flex()
        .flex_col()
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::overlay(2))
}

/// The card of one way.
pub(crate) fn card() -> Div {
    edge(div()).p(px(16.)).gap(px(12.))
}

/// The list of every way; its rows have a line between them (`row`).
pub(crate) fn list() -> Div {
    edge(div()).overflow_hidden()
}

/// Where a way's words start in Settings: under the account's name.
pub(crate) const UNDER: f32 = 52.;

/// The list of every way in Settings: rows of the account's own card, no box in the box (the owner, 2026-12-26).
pub(crate) fn plain_list() -> Div {
    div().w_full().flex().flex_col()
}

/// What stands in the account's card in Settings instead of its ways: the browser's sign-in.
pub(crate) fn plain() -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.))
        .pl(px(UNDER))
        .pr(px(16.))
        .py(px(12.))
        .border_t_1()
        .border_color(theme::island_border())
}

/// `row` in Settings: a line over each, its glyph with no tile of its own under the account's, its name under the
/// account's name.
pub(crate) fn plain_row(
    id: impl Into<ElementId>,
    glyph: Mark,
    name: String,
    sub: String,
    off: bool,
) -> Stateful<Div> {
    let id = id.into();
    let glyph = match glyph {
        Mark::Face(name) => discussion::avatar(&name, false, 26.).into_any_element(),
        Mark::Glyph(glyph) => icons::icon(glyph)
            .size(px(15.))
            .text_color(theme::muted())
            .into_any_element(),
    };
    div()
        .id(id.clone())
        .min_h(px(48.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_t_1()
        .border_color(theme::island_border())
        .child(
            div()
                .flex_none()
                .size(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .child(glyph),
        )
        .child(words(id, name, sub, off))
}

/// `foot` in Settings: of the way over it, so no line between them.
pub(crate) fn plain_foot(field: impl IntoElement, said: Option<AnyElement>) -> Div {
    div()
        .pl(px(UNDER))
        .pr(px(16.))
        .pt(px(4.))
        .pb(px(8.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(field)
        .children(said)
}

/// Whose account a card is about, and where it was found.
pub(crate) fn who(face: Mark, name: String, sub: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(mark(face))
        .child(words("connect-who", name, sub, false))
}

/// A way's row; `off`, one that cannot be used. The caller adds its button.
pub(crate) fn row(
    id: impl Into<ElementId>,
    glyph: Mark,
    name: String,
    sub: String,
    off: bool,
    first: bool,
) -> Stateful<Div> {
    let id = id.into();
    div()
        .id(id.clone())
        .min_h(px(52.))
        .pl(px(16.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .when(!first, |r| {
            r.border_t_1().border_color(theme::island_border())
        })
        .child(mark(glyph))
        .child(words(id, name, sub, off))
}

/// What a list ends with: the token's field.
pub(crate) fn foot(field: impl IntoElement, said: Option<AnyElement>) -> Div {
    div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .border_t_1()
        .border_color(theme::island_border())
        .child(field)
        .children(said)
}

/// A card's one button, as wide as the card.
pub(crate) fn wide(
    id: &'static str,
    glyph: Option<&'static str>,
    words: &str,
    busy: bool,
) -> Stateful<Div> {
    let button = if busy {
        components::button_off(id, Kind::Primary, Size::Bar).child(words.to_owned())
    } else {
        button_with(id, Kind::Primary, Size::Bar, glyph, words)
    };
    button.w_full().h(px(32.)).justify_center()
}

/// Other ways under the card, Fewer ways under the list.
pub(crate) fn more(open: bool) -> Stateful<Div> {
    let (glyph, words) = match open {
        true => ("chevron-up", "Fewer ways"),
        false => ("chevron-down", "Other ways"),
    };
    button_with(
        "connect-more",
        Kind::Outlined,
        Size::Row,
        Some(glyph),
        words,
    )
}

/// Why the way before did not connect, over the next one.
pub(crate) fn why(text: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::attention_text())
        .child(
            icons::icon("triangle-alert")
                .flex_none()
                .size(px(13.))
                .text_color(theme::attention_text()),
        )
        .child(div().min_w_0().child(text))
}

/// The ways are looked for on this computer: a turning ring, no words.
pub(crate) fn looking() -> Div {
    div()
        .flex()
        .justify_center()
        .child(artoo_ui_kit::fresh::busy(
            "connect-looks",
            "Looking on this computer…",
        ))
}

/// Something waited for of you: a turning ring and what it waits for.
pub(crate) fn waits(text: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(tokens::FONT_SIZE_BODY))
        .text_color(theme::muted())
        .child(motion::turning(
            "connect-waits",
            icons::icon("loader")
                .flex_none()
                .size(px(14.))
                .text_color(theme::muted()),
            // A check draws it still.
            crate::connect::fixture().is_some(),
        ))
        .child(div().min_w_0().child(text))
}
