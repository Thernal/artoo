//! A few lines of words with code among them, cut with an ellipsis where they end. gpui cuts a text by the width its one
//! font gives it, so words partly in the code face, which is wider, ran past their edge without one.

use std::{cell::RefCell, ops::Range, rc::Rc};

use artoo_ui_kit::theme;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, SharedString, Style, TextAlign, TextRun,
    Window, WrappedLine, size,
};

/// `words` on `lines` lines at most, its `code` in the code face.
pub(crate) fn coded(words: String, code: Vec<Range<usize>>, lines: usize) -> AnyElement {
    Coded { words, code, lines }.into_any_element()
}

struct Coded {
    words: String,
    code: Vec<Range<usize>>,
    lines: usize,
}

/// `words` up to `end`, and an ellipsis right after its last letter.
fn cut(words: &str, end: usize) -> String {
    let kept =
        words[..end].trim_end_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    format!("{kept}…")
}

/// The pieces of `text`, all of `words` or a cut of them, in turn: how long each is and whether it is code. The ellipsis
/// of a cut is none.
fn pieces(text: &str, words: &str, code: &[Range<usize>]) -> Vec<(usize, bool)> {
    let mut made = Vec::new();
    let kept = match text == words {
        true => text.len(),
        false => text.trim_end_matches('…').len(),
    };
    let mut at = 0;
    for r in code {
        let (from, to) = (r.start.clamp(at, kept), r.end.clamp(at, kept));
        // Cut away before it began.
        if from == to {
            continue;
        }
        made.extend([(from - at, false), (to - from, true)]);
        at = to;
    }
    made.push((text.len() - at, false));
    made.retain(|(len, _)| *len > 0);
    made
}

/// The most of `words`, in bytes, that `fits` once cut; all of it when it fits as it is.
fn longest(words: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    if fits(words) {
        return words.to_owned();
    }
    let ends: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
    let (mut low, mut high) = (0, ends.len());
    while high - low > 1 {
        let middle = (low + high) / 2;
        match fits(&cut(words, ends[middle])) {
            true => low = middle,
            false => high = middle,
        }
    }
    cut(words, ends.get(low).copied().unwrap_or(0))
}

type Shaped = Rc<RefCell<Option<WrappedLine>>>;

impl IntoElement for Coded {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Coded {
    type RequestLayoutState = Shaped;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Shaped) {
        let shaped = Shaped::default();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style.line_height_in_pixels(window.rem_size());
        let (words, code, lines) = (self.words.clone(), self.code.clone(), self.lines);
        let kept = shaped.clone();
        let measure = move |known: gpui::Size<Option<Pixels>>,
                            room: gpui::Size<AvailableSpace>,
                            window: &mut Window,
                            _: &mut App| {
            let width = known.width.or(match room.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let shape = |text: &str| {
                let runs: Vec<TextRun> = (pieces(text, &words, &code).into_iter())
                    .map(|(len, code)| {
                        let mut run = style.to_run(len);
                        if code {
                            run.font.family = theme::code_font();
                        }
                        run
                    })
                    .collect();
                let text = SharedString::from(text.to_owned());
                let shaped = window
                    .text_system()
                    .shape_text(text, font_size, &runs, width, None);
                shaped.ok().and_then(|lines| lines.into_iter().next())
            };
            let rows = |line: &WrappedLine| line.wrap_boundaries().len() + 1;
            let said = longest(&words, |text| {
                shape(text).is_none_or(|line| rows(&line) <= lines)
            });
            let line = shape(&said);
            let room = (line.as_ref()).map_or(size(gpui::px(0.), line_height), |line| {
                line.size(line_height)
            });
            *kept.borrow_mut() = line;
            room
        };
        (
            window.request_measured_layout(Style::default(), measure),
            shaped,
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Shaped,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shaped: &mut Shaped,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let line_height = window.text_style().line_height_in_pixels(window.rem_size());
        if let Some(line) = shaped.borrow().as_ref() {
            line.paint(
                bounds.origin,
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_cut_where_they_stop_fitting() {
        let fits = |most: usize| move |text: &str| text.chars().count() <= most;
        assert_eq!(
            longest("from LoginStrings.ERROR", fits(40)),
            "from LoginStrings.ERROR"
        );
        assert_eq!(longest("from LoginStrings.ERROR", fits(12)), "from LoginS…");
        // No space or stop before the ellipsis.
        assert_eq!(longest("from LoginStrings.ERROR", fits(6)), "from…");
        assert_eq!(longest("", fits(0)), "");
    }

    #[test]
    fn a_cut_text_keeps_its_code_in_its_face() {
        let words = "a `when` here";
        let code = [2..8, 9..9];
        assert_eq!(
            pieces(words, words, &code),
            [(2, false), (6, true), (5, false)]
        );
        // Cut in its code, and before it.
        assert_eq!(
            pieces("a `wh…", words, &code),
            [(2, false), (3, true), (3, false)]
        );
        assert_eq!(pieces("a…", words, &code), [(4, false)]);
        assert_eq!(pieces("", "", &[]), []);
    }
}
