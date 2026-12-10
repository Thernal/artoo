//! A monogram: up to two letters of a name on a tint of a colour of its own, in a rounded square (a repository's
//! in the rail).

use crate::hover::Hover as _;
use crate::{icons, px, theme};
use gpui::{ElementId, FontWeight, Rgba, div, prelude::*};

/// Up to two letters for a name: the first of its first two words.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(['-', '_', '.', ' '])
        .filter(|w| !w.is_empty())
        .collect();
    let letters: String = match words.as_slice() {
        [] => "?".to_owned(),
        [one] => one.chars().take(2).collect(),
        [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect(),
    };
    letters.to_uppercase()
}

/// What every avatar of a colour of its own stands on (the owner, 2026-11-27): its colour faint, the letters or the
/// glyph on it in the colour itself — a person's, an agent's, a project's, a source's. The faintness is the theme's
/// identity tint (Design round 79 E4b: 16 % dark, 12 % light).
pub fn tint(hue: Rgba) -> Rgba {
    Rgba {
        a: theme::identity_tint(),
        ..hue
    }
}

/// A name's own colour: one hue from the name, at the theme's identity lightness and chroma, in oklch (Design's
/// identities, #276) — so a name keeps its colour everywhere and always.
pub fn hue(name: &str) -> Rgba {
    theme::identity(name).0
}

/// A colour at `degrees` on the wheel, as loud as every name's hue.
pub fn hue_at(degrees: f32) -> Rgba {
    theme::identity_at(degrees)
}

/// A source's hue (a tracker, a host, a plugin): its name's, as every mark's (Design: one mark for agents, trackers
/// and plugins; no brand colours).
pub fn source_hue(name: &str) -> Rgba {
    hue(name)
}

/// The letters' size on a mark of `size`: Design's monogram (`ui.css` → Avatar and project mark), one letter larger
/// than two.
pub fn letter_size(size: f32, letters: usize) -> f32 {
    match letters {
        0 | 1 => size * 0.375 + 2.5,
        _ => size * 0.3 + 2.3,
    }
}

/// Source `name`'s small mark at the end of an Inbox row, before its time: `mark`'s letters, or its glyph, on a tint
/// of `hue`; the tooltip says `From <name>`.
pub fn source_badge(
    id: impl Into<ElementId>,
    mark: &str,
    glyph: Option<&'static str>,
    hue: Rgba,
    name: &str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(tint(hue))
        .text_color(hue)
        .text_size(px(8.))
        .line_height(px(14.))
        .font_weight(FontWeight::BOLD)
        .map(|badge| match glyph {
            Some(glyph) => badge.child(icons::icon(glyph).size(px(9.)).text_color(hue)),
            None => badge.child(mark.to_owned()),
        })
        .tip(format!("From {name}"))
}

/// The rounded square with `mark`'s letters in `hue` on its tint: a project's, a plugin's, a tracker's mark.
pub fn monogram(mark: &str, hue: Rgba, size: f32) -> gpui::Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size / 4.))
        .bg(tint(hue))
        .text_color(hue)
        .text_size(px(letter_size(size, mark.chars().count())))
        .font_weight(FontWeight::SEMIBOLD)
        .child(mark.to_owned())
}

/// A chat's letter in its hue on its tint (the `To:` chip, its list, #200): a rounded square.
pub fn letter(letter: char, hue: Rgba, size: f32) -> gpui::Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded(px(size / 4.))
        .bg(tint(hue))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(letter_size(size, 1)))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hue)
        .child(letter.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_takes_the_first_letters_of_the_first_two_words() {
        assert_eq!(initials("payments-service"), "PS");
        assert_eq!(initials("Desktop"), "DE");
        assert_eq!(initials("artoo_desktop.app"), "AD");
        assert_eq!(initials(""), "?");
        assert_eq!(hue("payments-service"), hue("payments-service"));
        // One hue a name, whatever its case (Design's `LIN.h.hue`).
        assert_eq!(hue("Eternal"), hue("eternal"));
        assert_eq!(letter_size(20., 2), 8.3);
    }
}
