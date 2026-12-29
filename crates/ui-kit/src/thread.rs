//! A discussion's card, whoever it is with (the owner, 2026-12-24: a comment is one thing everywhere): how it folds to its
//! first note and opens, what the folded one says at its line's end, and its foot, a quiet Reply… that grows into the
//! reply. A request's discussions and an agent's are drawn with these in the diff, on Overview, in their windows and
//! the Inbox.

use crate::hover::Hover;
use crate::{discussion, format, motion, px, theme};
use gpui::{AnyElement, ClickEvent, Div, div, prelude::*};

/// What draws something folding (its key, the mark its toggle sets, whether it is open, what it is).
pub type DrawFold<'a> = &'a dyn Fn(String, &str, bool, AnyElement) -> Option<AnyElement>;

/// The room over a card's first note, or one after a band, and under its last: as much over the words as under them.
pub const EDGE: f32 = 12.;
/// The room over a note that follows another, whose own room under it is `EDGE`.
pub const NEXT: f32 = 4.;
/// A line of a note's words.
const LINE: f32 = 21.;

/// A discussion folding (the owner, 2026-12-24): its first note stays where it is, face, name and time; its words
/// close to one line and the rest of the card folds under them.
#[derive(Clone, Copy)]
pub struct Folded<'a> {
    pub open: bool,
    /// Folded or opened a moment ago.
    pub moving: bool,
    /// The mark its toggle sets.
    pub mark: &'a str,
    pub draw: DrawFold<'a>,
    /// How tall what grows is.
    pub heights: &'a crate::room::Heights,
}

impl Folded<'_> {
    /// The first note's words: folded, their first line; opened, they grow from it, the same words in the same place.
    /// Those that begin with something other than a line of text (a heading, a list, a picture) are `line` when
    /// folded, one gone before the other comes. Folded and at rest it is always `line`, which ends in an ellipsis where
    /// there is more (the owner, 2026-12-29).
    pub fn words(self, key: &str, body: &str, line: Div, full: AnyElement) -> Div {
        let key = format!("{key}-words");
        let rest = !self.open && !self.moving;
        let same = starts_as_a_line(body) && !rest;
        let height = self.heights.get(&key).max(LINE);
        let inner = div()
            .relative()
            .flex_none()
            .child(full)
            .child(self.heights.measure(key.clone()));
        let full = motion::toward(
            div().min_h(px(LINE)).overflow_hidden().child(inner),
            gpui::SharedString::from(key.clone()),
            self.open,
            self.moving,
            motion::BASE,
            move |el, v| {
                let el = el.when(!same, |el| el.opacity((2. * v - 1.).clamp(0., 1.)));
                match v >= 0.999 {
                    true => el,
                    false => el.max_h(gpui::px(motion::mix(f32::from(px(LINE)), height, v))),
                }
            },
        );
        let line = (!same && (!self.open || self.moving)).then(|| {
            motion::toward(
                div().absolute().top_0().left_0().right_0().child(line),
                gpui::SharedString::from(format!("{key}-line")),
                !self.open,
                self.moving,
                motion::BASE,
                |el, v| el.opacity((2. * v - 1.).clamp(0., 1.)),
            )
        });
        div().relative().child(full).children(line)
    }

    /// What only the folded card shows, fading as it opens.
    pub fn shut(self, key: String, el: Div) -> Option<AnyElement> {
        (!self.open || self.moving).then(|| {
            motion::toward(
                el,
                gpui::SharedString::from(key),
                !self.open,
                self.moving,
                motion::BASE,
                |el, v| el.opacity(v),
            )
        })
    }

    /// The rest of the card, under the first note.
    pub fn rest(self, key: &str, rest: impl FnOnce() -> AnyElement) -> Option<AnyElement> {
        (self.open || self.moving)
            .then(|| (self.draw)(format!("{key}-rest"), self.mark, self.open, rest()))
            .flatten()
    }
}

/// Whether `body`'s markdown begins with a plain line of text, which reads the same alone.
fn starts_as_a_line(body: &str) -> bool {
    let line = body.trim_start().lines().next().unwrap_or_default();
    let marked = line.starts_with(['#', '>', '-', '*', '+', '|', '!', '<', '~'])
        || line.starts_with("```")
        || line.starts_with(|c: char| c.is_ascii_digit());
    !line.is_empty() && !marked
}

/// How many answers a folded discussion holds, before its chevron.
pub fn replies(count: usize) -> Option<Div> {
    (count > 0).then(|| {
        div()
            .flex_none()
            .text_size(px(12.))
            .text_color(theme::faint())
            .child(format::plural(count, "reply"))
    })
}

/// The chevron that folds a discussion and opens it, in one place in both (the owner, 2026-12-24).
pub fn fold_button(
    id: impl Into<gpui::ElementId>,
    open: bool,
    key: Option<&'static str>,
) -> gpui::Stateful<Div> {
    let said = if open { "Fold" } else { "Expand" };
    div()
        .id(id)
        .flex_none()
        .cursor_pointer()
        .child(discussion::fold_chevron(open))
        .tip(match key {
            Some(key) => format!("{said}  {key}"),
            None => said.to_owned(),
        })
}

/// The reply in a discussion's foot: being written, or `leaving`, drawn a moment longer as the foot closes over it.
pub struct Writing {
    pub editor: AnyElement,
    pub leaving: bool,
}

impl Writing {
    /// It in `with`, still leaving if it was.
    pub fn map(self, with: impl FnOnce(AnyElement) -> AnyElement) -> Self {
        Self {
            editor: with(self.editor),
            ..self
        }
    }
}

/// A discussion's foot, on Overview, in the diff, in the Discussions window and the Inbox alike: your face, which stays
/// where it is, and `line` (a quiet Reply…, Resolve beside it), which grows into the reply being written (`writing`)
/// and back (the owner, 2026-12-24). The card is the only box. Its words stand where the reply's hint does, in its
/// colour (`theme::faint`, 2 in): a click in or out moves and recolours nothing.
pub fn reply_foot(
    heights: &crate::room::Heights,
    key: &str,
    me: &str,
    line: AnyElement,
    writing: Option<Writing>,
) -> Div {
    let on = writing.as_ref().is_some_and(|w| !w.leaving);
    let editor = writing.map(|w| {
        div()
            .id("reply-open")
            .flex()
            .cursor_default()
            .child(w.editor)
            // A press in it is not the card's, which goes to its line.
            .on_click(|_: &ClickEvent, _, cx| cx.stop_propagation())
            .into_any_element()
    });
    let (now, was) = match on {
        true => (editor.unwrap_or(line), None),
        false => (line, editor),
    };
    let foot = crate::motion::grow(heights, format!("reply-{key}"), on, now, was);
    div()
        .py(px(6.))
        .pl(px(14.))
        .pr(px(8.))
        .border_t_1()
        .border_color(theme::island_border())
        .flex()
        .items_start()
        .gap(px(10.))
        // In line with the first line of words.
        .child(div().pt(px(5.)).child(discussion::avatar(me, true, 18.)))
        .child(div().flex_1().min_w_0().child(foot))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_notes_first_line_is_its_own_words_where_they_are_a_line() {
        assert!(starts_as_a_line("If `message` is null\n\nmore"));
        assert!(starts_as_a_line("@ember moved it"));
        for body in [
            "# Head",
            "- one",
            "> said",
            "![shot](a.png)",
            "```rs\nx",
            "1. first",
            "",
        ] {
            assert!(!starts_as_a_line(body), "{body}");
        }
    }
}
