//! A selection in the diff: it lives on one side and runs between two positions (line and byte offset into that
//! line's text); a double click takes a word (`word_at`), a triple click the line, and a drag or ⇧-click from
//! either grows by words or lines, what was taken kept whole (#250).

use crate::review::Review;
pub use artoo_core::select::{Pos, Sel, Unit, grow, word_at};

impl Review {
    /// A press on a line at byte `byte`: the caret, a word or the line, by click count; ⇧ extends, by the unit a
    /// double or triple click took.
    pub fn press(&mut self, old: bool, line: u32, byte: usize, clicks: usize, shift: bool) {
        let at = Pos { line, byte };
        let text = self.line_text(old, line);
        self.selecting = true;
        if shift
            && clicks == 1
            && let Some(sel) = self.grown(old, at)
        {
            self.sel = Some(sel);
            return;
        }
        self.sel = match (self.sel, clicks, shift) {
            (Some(sel), 1, true) if sel.old == old => Some(Sel { head: at, ..sel }),
            (_, 2, _) => {
                let w = word_at(&text, byte);
                Some(Sel {
                    old,
                    anchor: Pos {
                        line,
                        byte: w.start,
                    },
                    head: Pos { line, byte: w.end },
                })
            }
            (_, n, _) if n >= 3 => Some(Sel {
                old,
                anchor: Pos { line, byte: 0 },
                head: Pos {
                    line,
                    byte: text.len(),
                },
            }),
            _ => Some(Sel {
                old,
                anchor: at,
                head: at,
            }),
        };
        self.sel_unit = match clicks {
            2 => self.sel.map(|s| (Unit::Word, s)),
            n if n >= 3 => self.sel.map(|s| (Unit::Line, s)),
            _ => None,
        };
    }

    /// The selection grown to the word or line at `at`, by what the last double or triple click took; none
    /// without one, or on the other side.
    fn grown(&self, old: bool, at: Pos) -> Option<Sel> {
        let (unit, taken) = self.sel_unit.filter(|(_, t)| t.old == old)?;
        let text = self.line_text(old, at.line);
        let around = match unit {
            Unit::Word => {
                let w = word_at(&text, at.byte);
                (
                    Pos {
                        line: at.line,
                        byte: w.start,
                    },
                    Pos {
                        line: at.line,
                        byte: w.end,
                    },
                )
            }
            Unit::Line => (
                Pos {
                    line: at.line,
                    byte: 0,
                },
                Pos {
                    line: at.line,
                    byte: text.len(),
                },
            ),
        };
        let (anchor, head) = grow(taken.ends(), around);
        Some(Sel { old, anchor, head })
    }

    /// The pointer moved over a line with the button down: the selection reaches it — by words or lines after a
    /// double or triple click. True when it moved.
    pub fn drag(&mut self, old: bool, line: u32, byte: usize) -> bool {
        let head = Pos { line, byte };
        if !self.selecting {
            return false;
        }
        if let Some(grown) = self.grown(old, head) {
            let moved = self.sel != Some(grown);
            self.sel = Some(grown);
            return moved;
        }
        if let Some(sel) = &mut self.sel
            && sel.old == old
            && sel.head != head
        {
            sel.head = head;
            return true;
        }
        false
    }

    /// The selected text, `None` when nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        let sel = self.sel.filter(|s| !s.is_empty())?;
        let data = self.data.as_ref()?;
        let side = data.side(sel.old);
        let (start, end) = sel.ends();
        let lines: Vec<&str> = (start.line..=end.line)
            .map(|n| {
                let text = side.line(n).0;
                let from = if n == start.line {
                    start.byte.min(text.len())
                } else {
                    0
                };
                let to = if n == end.line {
                    end.byte.min(text.len())
                } else {
                    text.len()
                };
                text.get(from..to).unwrap_or_default()
            })
            .collect();
        Some(lines.join("\n"))
    }

    pub fn line_text(&self, old: bool, line: u32) -> String {
        self.data
            .as_ref()
            .map(|d| d.side(old).line(line).0.to_owned())
            .unwrap_or_default()
    }
}
