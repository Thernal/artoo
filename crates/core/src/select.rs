//! A selection in a side of a diff's text: it runs between two positions (line and byte offset into that line's
//! text); a double click takes a word (`word_at`).

use crate::worddiff;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    /// 1-based.
    pub line: u32,
    /// Byte offset into the line's text.
    pub byte: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sel {
    /// On the removed side of the diff.
    pub old: bool,
    pub anchor: Pos,
    pub head: Pos,
}

impl Sel {
    /// The two ends, first then last.
    pub fn ends(&self) -> (Pos, Pos) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// What of a line of `len` bytes is selected; `None` when none of it is.
    pub fn in_line(&self, line: u32, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ends();
        if self.is_empty() || line < start.line || line > end.line {
            return None;
        }
        let from = if line == start.line {
            start.byte.min(len)
        } else {
            0
        };
        let to = if line == end.line {
            end.byte.min(len)
        } else {
            len
        };
        (from < to).then_some(from..to)
    }
}

/// What a press took, which a drag or a ⇧-click from it grows by (#250): a word (a double click) or a line (a
/// triple click), kept whole whichever way the pointer goes, as editors and browsers do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Word,
    Line,
}

/// The selection's anchor and head once the pointer is over `around` — the unit under it —, the press having
/// taken `taken` (its first and last end): what was taken stays selected, and the selection runs to the far end
/// of the unit under the pointer.
pub fn grow<P: Ord + Copy>(taken: (P, P), around: (P, P)) -> (P, P) {
    if around.0 < taken.0 {
        (taken.1, around.0)
    } else {
        (taken.0, around.1.max(taken.1))
    }
}

/// The word, run of spaces or single symbol at `byte` of `text`.
pub fn word_at(text: &str, byte: usize) -> Range<usize> {
    let words = worddiff::words(text);
    words
        .iter()
        .find(|w| w.start <= byte && byte < w.end)
        .or_else(|| words.last().filter(|w| w.end == byte))
        .cloned()
        .unwrap_or(byte..byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_takes_the_word_and_a_drag_grows_by_words_either_way() {
        let text = "let total_sum = a.b + 42;";
        assert_eq!(word_at(text, 6), 4..13);
        assert_eq!(word_at(text, 4), 4..13);
        // Right after the last character: the last word.
        assert_eq!(word_at(text, text.len()), 24..25);
        let taken = (4, 13);
        // Forward into `a`: the word and everything up to the end of `a`.
        assert_eq!(grow(taken, (16, 17)), (4, 17));
        // Backward into `let`: from the end of the word taken back to the start of `let`.
        assert_eq!(grow(taken, (0, 3)), (13, 0));
        // Back over itself: just the word.
        assert_eq!(grow(taken, (4, 13)), (4, 13));
    }
}
