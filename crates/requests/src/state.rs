//! A request's state said one way everywhere (the owner, 2026-12-20): its word and glyph in a colour of its own — open
//! green, merged the requests' purple, a draft orange, closed red — on a tint of it, in one shape whatever the state.

use artoo_hosts_api::{Mr, MrState};
use artoo_ui_kit::{icons, px, theme, tokens};
use gpui::{AnyElement, Div, FontWeight, Rgba, div, prelude::*};

/// What a state looks like: its word, its colour, its glyph.
pub(crate) struct Look {
    pub word: &'static str,
    pub hue: Rgba,
    glyph: Glyph,
}

enum Glyph {
    /// A dot: open. A draft's is a ring, as nothing is asked of anyone yet.
    Dot,
    Ring,
    Icon(&'static str),
}

/// `m`'s state; a draft is one of its own, whatever the host calls it, while it is open.
pub(crate) fn look(m: &Mr) -> Look {
    let (word, hue, glyph) = match m.state {
        MrState::Merged => (
            "Merged",
            theme::area(theme::Area::Requests),
            Glyph::Icon("merge"),
        ),
        MrState::Closed => ("Closed", theme::removed(), Glyph::Icon("x")),
        MrState::Opened if m.draft => ("Draft", theme::needs_you(), Glyph::Ring),
        MrState::Opened => ("Open", theme::added(), Glyph::Dot),
    };
    Look { word, hue, glyph }
}

impl Look {
    /// The glyph alone, `size` square.
    pub(crate) fn glyph(&self, size: f32) -> AnyElement {
        let spot = || {
            div()
                .flex_none()
                .size(px(7.))
                .rounded_full()
                .mx(px((size - 7.) / 2.))
        };
        match self.glyph {
            Glyph::Dot => spot().bg(self.hue).into_any_element(),
            Glyph::Ring => spot()
                .border(px(1.5))
                .border_color(self.hue)
                .into_any_element(),
            Glyph::Icon(name) => icons::icon(name)
                .flex_none()
                .size(px(size))
                .text_color(self.hue)
                .into_any_element(),
        }
    }
}

/// `m`'s state as a mark `height` tall: a page's own (a pill among its facts, 28) or one beside a number or a title.
pub(crate) fn mark(m: &Mr, height: f32) -> Div {
    let look = look(m);
    let page = height >= tokens::CONTROL_HEIGHT;
    div()
        .flex_none()
        .h(px(height))
        .px(px(if page { 9. } else { 6. }))
        .flex()
        .items_center()
        .gap(px(if page { 6. } else { 4. }))
        .rounded(px(if page {
            tokens::RADIUS_SM
        } else {
            tokens::RADIUS_XS
        }))
        .bg(Rgba {
            a: 0.16,
            ..look.hue
        })
        .text_size(px(if page { tokens::FONT_SIZE_SMALL } else { 11. }))
        .font_weight(FontWeight::MEDIUM)
        .text_color(look.hue)
        .whitespace_nowrap()
        .child(look.glyph(if page { 14. } else { 12. }))
        .child(look.word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_a_state_of_its_own_only_while_open() {
        let mr = |state, draft| Mr {
            state,
            draft,
            ..Default::default()
        };
        assert_eq!(look(&mr(MrState::Opened, false)).word, "Open");
        assert_eq!(look(&mr(MrState::Opened, true)).word, "Draft");
        assert_eq!(look(&mr(MrState::Merged, true)).word, "Merged");
        assert_eq!(look(&mr(MrState::Closed, true)).word, "Closed");
    }
}
