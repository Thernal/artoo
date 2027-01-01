//! Selecting text in the diff like in an editor: a click puts the caret, a drag selects characters,
//! a double click a word, a triple click the line, ⇧-click extends; after a double or triple click a drag or
//! ⇧-click grows by words or lines, what the click took kept whole either way (#250). A selection lives on one side of
//! the diff and runs between two positions (line and byte offset into that line's text).

use super::{CopySelection, SelectAll, Workspace};
use artoo_core::select::{Pos, Sel, Unit, grow, word_at};
use gpui::{App, ClipboardItem, Context, Window};

/// What a double or triple click in a comment's text took: its note, the unit and the ends it took.
pub(super) type NoteUnit = (gpui::SharedString, Unit, ((usize, usize), (usize, usize)));

impl Workspace {
    /// A press on a line at byte `byte`: the caret, a word or the line, by click count; ⇧ extends.
    pub(super) fn select_press(
        &mut self,
        old: bool,
        line: u32,
        byte: usize,
        clicks: usize,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        self.ctx_menu.update(cx, |m, cx| m.shut(cx));
        self.note_sel = None;
        self.rv().press(old, line, byte, clicks, shift, cx);
        cx.notify();
    }

    /// The pointer moved over a line with the button down: the selection reaches it.
    pub(super) fn select_drag(
        &mut self,
        old: bool,
        line: u32,
        byte: usize,
        cx: &mut Context<Self>,
    ) {
        let moved = self.rv().drag(old, line, byte, cx);
        if moved {
            cx.notify();
        }
    }

    /// ⌘C.
    pub(super) fn copy_selection(
        &mut self,
        _: &CopySelection,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A selection in the field being typed in wins; then one in a comment's text; then the
        // diff's.
        let text = self
            .field_selection(cx)
            .or_else(|| self.note_sel.as_ref().and_then(|s| s.text()))
            .or_else(|| self.rv().selected_text(cx));
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// The text selected in the field that has the keyboard (never in the token's).
    fn field_selection(&self, cx: &App) -> Option<String> {
        use super::typing::Input;
        let shared = match self.typing(cx)? {
            Input::Compose => {
                return self
                    .compose
                    .as_ref()?
                    .edit
                    .selected_text()
                    .map(str::to_owned);
            }
            Input::Field => true,
            Input::Part(id) => return self.part_input(id).and_then(|i| (i.selected)(cx)),
            Input::Palette => return self.palette_selected(cx),
            Input::Submit => true,
            _ => false,
        };
        shared
            .then(|| self.field_edit.selected_text().map(str::to_owned))
            .flatten()
    }

    /// ⌘A: every row of a list that picks several when one has the keyboard (the owner, 2026-12-23), else the whole
    /// side of the diff that is being read (the new one, unless the old is selected).
    pub(super) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        if self.pick_all_rows(cx) {
            return;
        }
        let Some(data) = &self.diff_data(cx) else {
            return;
        };
        let old = self.rv().sel(cx).is_some_and(|s| s.old);
        let side = data.side(old);
        let last = side.count().max(1);
        let sel = Sel {
            old,
            anchor: Pos { line: 1, byte: 0 },
            head: Pos {
                line: last,
                byte: side.line(last).0.len(),
            },
        };
        self.rv().set_sel(Some(sel), cx);
        cx.notify();
    }
}

impl Workspace {
    /// How the text of comments can be selected: the selection now, and presses back to here.
    pub(super) fn selecting(&self, this: gpui::WeakEntity<Self>) -> super::markdown::Selecting {
        let link = this.clone();
        let mention = this.clone();
        let menu = this.clone();
        // The kinds of link the tab's features find in its texts, in their order (#171, D11).
        let mut patterns: Vec<_> = self.parts.iter().flat_map(|p| p.links.clone()).collect();
        // Web addresses written bare, first: a number or a key inside one is the address's.
        patterns.push(artoo_shell_api::links::Pattern {
            id: "web.address",
            order: 0,
            find: std::rc::Rc::new(|text, _| {
                (artoo_core::links::addresses(text).into_iter())
                    .map(|r| (r.clone(), text[r].to_owned()))
                    .collect()
            }),
        });
        // The files of this computer it names, while they are there.
        let root = self.root.clone();
        patterns.push(artoo_shell_api::links::Pattern {
            id: "shell.file",
            order: 50,
            find: std::rc::Rc::new(move |text, cx| super::named::find(text, root.as_deref(), cx)),
        });
        // A tracker's keys (#217): links to the tracker's issues, none while no tracker is offered.
        patterns.push(artoo_shell_api::links::Pattern {
            id: "issues.key",
            order: 100,
            find: std::rc::Rc::new(|text, cx| artoo_shell_api::issues::links(cx, text)),
        });
        patterns.sort_by_key(|p| p.order);
        super::markdown::Selecting {
            find: std::rc::Rc::new(move |text, cx| {
                artoo_shell_api::links::find(&patterns, text, cx)
            }),
            // A key's tracker before it: its first letter on its hue, Design's `pmark('J', 'Jira')` (rounds 85, 89;
            // the owner, 2026-12-14: Design's letter box, not the tab's glyph).
            mark: Some(std::rc::Rc::new(|url, cx| {
                use artoo_ui_kit::markdown::LinkMark;
                let card =
                    artoo_shell_api::issues::card(cx, artoo_shell_api::issues::key_of(url)?)?;
                let letter = card.source.chars().next()?.to_uppercase().collect();
                Some(LinkMark::Letters(
                    letter,
                    artoo_ui_kit::monogram::hue(&card.source),
                ))
            })),
            current: self.note_sel.clone(),
            on: std::rc::Rc::new(move |press, cx| {
                this.update(cx, |this, cx| this.note_press(press, cx)).ok();
            }),
            link: std::rc::Rc::new(move |url, cx| {
                link.update(cx, |this, cx| this.open_url_here(url, cx))
                    .unwrap_or(false)
            }),
            // ⌘/Ctrl-click on a key: the tracker's address of it.
            browser: Some(std::rc::Rc::new(|url, cx| {
                artoo_shell_api::issues::browser_url(cx, url)
            })),
            // A link right-clicked in a text: its menu.
            link_menu: Some(std::rc::Rc::new(move |url, at, cx| {
                menu.update(cx, |this, cx| this.link_menu(url, at, cx))
                    .unwrap_or(false)
            })),
            mention: std::rc::Rc::new(move |hit, cx| {
                mention
                    .update(cx, |this, cx| this.hover_mention(hit, cx))
                    .ok();
            }),
            // A page whose images open whole sets these (#211).
            image: None,
            shown: None,
            place: None,
        }
    }

    /// A press in a comment's text: the caret (nothing selected yet), a word, the block, or
    /// growing the selection with ⇧ or a drag — by words or blocks after a double or triple click, what it took
    /// kept whole (#250). The diff's selection goes.
    fn note_press(&mut self, press: super::markdown::Press, cx: &mut Context<Self>) {
        use super::markdown::{Press, TextSel};
        match press {
            Press::Down {
                note,
                block,
                at,
                clicks,
                shift,
                texts,
            } => {
                self.rv().set_sel(None, cx);
                self.ctx_menu.update(cx, |m, cx| m.shut(cx));
                let same = self.note_sel.as_ref().is_some_and(|s| s.note == note);
                if shift
                    && clicks == 1
                    && same
                    && let Some(ends) = self.note_grown(&note, block, at)
                    && let Some(s) = self.note_sel.as_mut()
                {
                    (s.anchor, s.head) = ends;
                    return cx.notify();
                }
                let text = texts.borrow().get(block).cloned().unwrap_or_default();
                let sel = match (clicks, shift) {
                    (1, true) if same => {
                        let mut s = self.note_sel.clone().expect("checked");
                        s.head = (block, at);
                        s
                    }
                    (2, _) => {
                        let w = word_at(&text, at);
                        TextSel {
                            note: note.clone(),
                            anchor: (block, w.start),
                            head: (block, w.end),
                            texts,
                        }
                    }
                    (c, _) if c >= 3 => TextSel {
                        note: note.clone(),
                        anchor: (block, 0),
                        head: (block, text.len()),
                        texts,
                    },
                    _ => TextSel {
                        note: note.clone(),
                        anchor: (block, at),
                        head: (block, at),
                        texts,
                    },
                };
                self.note_unit = match clicks {
                    2 => Some((note, Unit::Word, sel.ends())),
                    n if n >= 3 => Some((note, Unit::Line, sel.ends())),
                    _ if shift && same => self.note_unit.take(),
                    _ => None,
                };
                self.note_sel = Some(sel);
            }
            Press::Drag { note, block, at } => {
                let grown = self.note_grown(&note, block, at);
                match self.note_sel.as_mut() {
                    Some(s) if s.note == note => match grown {
                        Some(ends) => (s.anchor, s.head) = ends,
                        None => s.head = (block, at),
                    },
                    _ => return,
                }
            }
        }
        cx.notify();
    }

    /// The text selection's anchor and head grown to the word or block at `(block, at)` of `note`, by what the
    /// last double or triple click there took; none without one.
    fn note_grown(
        &self,
        note: &gpui::SharedString,
        block: usize,
        at: usize,
    ) -> Option<((usize, usize), (usize, usize))> {
        let (on, unit, taken) = self.note_unit.as_ref()?;
        let sel = self
            .note_sel
            .as_ref()
            .filter(|s| s.note == *note && on == note)?;
        let text = sel.texts.borrow().get(block).cloned().unwrap_or_default();
        let around = match unit {
            Unit::Word => {
                let w = word_at(&text, at);
                ((block, w.start), (block, w.end))
            }
            Unit::Line => ((block, 0), (block, text.len())),
        };
        Some(grow(*taken, around))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(a: (u32, usize), b: (u32, usize)) -> Sel {
        Sel {
            old: false,
            anchor: Pos {
                line: a.0,
                byte: a.1,
            },
            head: Pos {
                line: b.0,
                byte: b.1,
            },
        }
    }

    #[test]
    fn a_selection_covers_part_of_its_first_and_last_lines() {
        let s = sel((2, 4), (4, 3));
        assert_eq!(s.in_line(1, 10), None);
        assert_eq!(s.in_line(2, 10), Some(4..10));
        assert_eq!(s.in_line(3, 10), Some(0..10));
        assert_eq!(s.in_line(4, 10), Some(0..3));
        assert_eq!(s.in_line(5, 10), None);
    }

    #[test]
    fn the_ends_are_the_same_whichever_way_it_was_dragged() {
        let a = sel((2, 4), (4, 3));
        let b = sel((4, 3), (2, 4));
        assert_eq!(a.ends(), b.ends());
        assert_eq!(b.in_line(2, 10), Some(4..10));
    }

    #[test]
    fn a_caret_selects_nothing() {
        let s = sel((2, 4), (2, 4));
        assert!(s.is_empty());
        assert_eq!(s.in_line(2, 10), None);
    }

    #[test]
    fn a_double_click_takes_the_word_under_it() {
        let text = "let max_len = 10;";
        assert_eq!(word_at(text, 5), 4..11);
        assert_eq!(word_at(text, 3), 3..4);
        assert_eq!(word_at(text, text.len()), text.len() - 1..text.len());
        assert_eq!(word_at("", 0), 0..0);
    }
}
