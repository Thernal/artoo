//! Search in the repository (⌥⌘F, #206), the review's tool window (`artoo_review::find_files`): the tab opens it
//! and opens what it found — in the diff on screen when it changes that file, else in Code at its line; going to a
//! name and to a line in Code's file (#207).

use super::Workspace;
use super::zones::Zone;
use artoo_review_api::SEARCH;
use gpui::Context;

impl Workspace {
    /// ⌥⌘F: the repository's search opened with the keyboard, its words the find's when it has some — in Code's side
    /// panel, Code and its side opened for it (Design round 89, C2; the owner, 2026-12-13).
    pub(super) fn search_repository(&mut self, cx: &mut Context<Self>) {
        if self.root.is_none() || self.settings_open {
            return;
        }
        self.close_palette(cx);
        if self.nav.space != super::spaces::CODE {
            self.go_space(super::spaces::CODE, cx);
        }
        if self.nav.space != super::spaces::CODE {
            return;
        }
        if !self.side_open() {
            if self.side_folded() {
                self.toggle_drawer(None, cx);
            } else {
                self.set_side(true);
                self.save_layout();
            }
        }
        // Open already: its field takes the keyboard again, its words selected (the find's when it has some), as
        // the first ⌥⌘F left it (the owner, 2026-12-23: a second press left the field without the keyboard).
        let again = self.tool() == Some(SEARCH);
        self.set_tool(Some(SEARCH), cx);
        if again {
            self.tool_opened(SEARCH, cx);
        }
        self.sync_keyboard(cx);
        self.take_keyboard(super::typing::Input::Tool, cx);
        self.set_zone(Zone::Tool, cx);
        cx.notify();
    }

    /// ⇧F12 in the peek: the repository searched for `word`, the window open already or not.
    pub(super) fn search_word(&mut self, word: String, cx: &mut Context<Self>) {
        // Open already, `search_repository` reads the new words in.
        self.set_dfind(word, cx);
        self.search_repository(cx);
    }

    /// A line the search opened: shown, the keyboard left with the search so ↓ ↵ go on to the next.
    pub(super) fn found_in_files(
        &mut self,
        found: artoo_review_api::FoundInFiles,
        cx: &mut Context<Self>,
    ) {
        self.open_found_line(found, cx);
        if self.tool() == Some(SEARCH) {
            // The find bar the line opened is looked at first: else, opened since the last look, it takes the
            // keyboard back.
            self.sync_keyboard(cx);
            self.take_keyboard(super::typing::Input::Tool, cx);
            self.set_zone(Zone::Tool, cx);
        }
    }

    /// A line found: in the diff on screen when it changes that file, else read in Code (#206).
    fn open_found_line(&mut self, found: artoo_review_api::FoundInFiles, cx: &mut Context<Self>) {
        let in_diff =
            (self.shown_diff(cx)).is_some_and(|d| d.files.iter().any(|f| f.path() == found.path));
        if in_diff {
            self.set_dfind(found.query, cx);
            self.jump_to_line(&found.path, found.line, found.old, cx);
            return;
        }
        self.open_in_code(found.path, found.line, true, cx);
        self.set_dfind(found.query, cx);
    }

    /// Line `line` of `path` in Code: revealed when the file is the one read, else read there — in the preview tab
    /// the next file opened replaces (`preview`), or in one of its own (#206, #207).
    pub(super) fn open_in_code(
        &mut self,
        path: String,
        line: u32,
        preview: bool,
        cx: &mut Context<Self>,
    ) {
        let shown = self.rv().file_read(cx).map(|v| v.path);
        if shown.as_deref() == Some(path.as_str()) && self.code_file_shown(cx) {
            if !preview && let Some(code) = self.code() {
                code.place_tab(&path, false, cx);
            }
            self.reveal_file_line(line, cx);
        } else {
            self.file_jump = Some((path.clone(), line));
            self.open_code_file(path, preview, cx);
        }
    }

    /// F12 in Code's file: the declarations of the name at the caret (#207).
    pub(super) fn go_to_name(&mut self, cx: &mut Context<Self>) {
        if !self.code_file_shown(cx) {
            return;
        }
        let Some(sel) = self.note_sel.clone() else {
            return;
        };
        let (line, at) = sel.head;
        if self.rv().peek_name(&sel.note, line, at, cx) {
            cx.notify();
        }
    }

    /// ⌃G in Code's file: `Line` in its head.
    pub(super) fn go_to_line(&mut self, cx: &mut Context<Self>) {
        if self.code_file_shown(cx) {
            self.rv().open_file_line(cx);
            cx.notify();
        }
    }
}
