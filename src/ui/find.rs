//! Commit search: the field above the commit list and its keyboard handling; what it finds is the history's
//! (`artoo_branches::find`).

use super::Workspace;
use super::typing::Input;
use gpui::{App, Context, KeyDownEvent};

impl Workspace {
    pub(super) fn refilter(&mut self, cx: &mut App) {
        if let Some(branches) = self.branches() {
            branches.refilter(cx);
        }
    }

    pub(super) fn start_find(&mut self, cx: &mut Context<Self>) {
        self.settings_open = false;
        if let Some(branches) = self.branches() {
            branches.open_find(cx);
        }
        self.take_keyboard(Input::Part(artoo_branches_api::SEARCH_INPUT), cx);
        cx.notify();
    }

    pub(super) fn close_find(&mut self, cx: &mut Context<Self>) {
        if let Some(branches) = self.branches() {
            branches.close_find(cx);
        }
        cx.notify();
    }

    /// ⌘G / ⇧⌘G: the match after or before (`Review::step_find`).
    pub(super) fn step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let found = self.rv().step_find(forward, cx);
        self.go_found(found, cx);
    }

    /// Where a find went in the one scroll (`ReviewEvent::Found`): its file the active one, the row in view.
    pub(super) fn go_found(&mut self, found: Option<(usize, usize)>, cx: &mut Context<Self>) {
        if let Some((file, row)) = found {
            self.activate_file(file, cx);
            self.rv().scroll_to_row(row, cx);
        }
        cx.notify();
    }

    /// F7 / ⇧F7: the next (or previous) change in the open file, and no further (the owner, 2026-12-29: N threw them into
    /// the next file; V goes on to it).
    pub(super) fn step_change(&mut self, forward: bool, cx: &mut Context<Self>) {
        super::tours::did(super::tours::Did::Change);
        // A document read as a page: its changed blocks (#11).
        if self.step_page(forward, cx) {
            return;
        }
        if self.rv().step_change(forward, cx) {
            return cx.notify();
        }
        self.no_change_past(forward, cx);
    }

    /// Said where N or P has no change left to go to in the file.
    pub(super) fn no_change_past(&mut self, forward: bool, cx: &mut Context<Self>) {
        let said = match forward {
            true => "No change after this one in the file",
            false => "No change before this one in the file",
        };
        self.toast_info(said.into(), cx);
    }

    /// A key: to the input with the keyboard (#168), else the keys of what is on screen.
    pub(super) fn find_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_keyboard(cx);
        // Esc ends a tour first, whatever has the keyboard: what is being written stays (the owner, 2026-12-30).
        if event.keystroke.key == "escape" && super::tours::leave() {
            return cx.notify();
        }
        match self.typing(cx) {
            Some(Input::Palette) => return self.palette_key(event, window, cx),
            Some(Input::OpenAsk) => return self.open_ask_key(event, cx),
            Some(Input::Overlay) => return self.overlay_key(event, window, cx),
            Some(Input::Merge) => return self.merge_key(event, cx),
            Some(Input::Reactions) => return self.reaction_key(event, cx),
            Some(Input::Submit) => return self.submit_key(event, cx),
            Some(Input::Tool) => return self.tool_key(event, window, cx),
            Some(Input::Compose) => return self.compose_key(event, cx),
            Some(Input::Field) => {
                self.filter_key(event, cx);
                return;
            }
            Some(Input::Part(id)) => return self.part_input_key(id, event, window, cx),
            None => {}
        }
        let key = &event.keystroke;
        // ⌫ in a tool window that lists: the Agents window deletes the draft picked, Undo in its
        // toast (#76).
        if key.key == "backspace"
            && let Some(id) = self.tool()
            && self.part_list_key(id, artoo_shell_api::ListKey::Delete, cx)
        {
            return;
        }
        // Esc closes the innermost thing — a card, menu or popover, the find bar, a filter, the
        // tool window with the keyboard — then goes one page up (#71).
        if key.key == "escape" {
            if self.dismiss_toast(cx) {
                // The toast on top goes first, then what was open (round 40).
            } else if self.pushing_over.take().is_some() {
                cx.notify();
            } else if self.label_edit.is_some() {
                self.close_label(cx);
            } else if self.overlay_open() {
                self.close_overlay(cx);
            } else if self.shortcuts {
                self.shortcuts = false;
                cx.notify();
            } else if self.ctx_menu.read(cx).is_open() {
                self.close_menu(cx);
            } else if self.rv().goline_open(cx) {
                self.close_goline(cx);
                cx.notify();
            } else if self.rv().find_open(cx) {
                self.close_dfind(cx);
            } else if self.branches().is_some_and(|b| b.searching(cx)) {
                self.close_find(cx);
            } else if self.side_drawer() {
                self.close_drawer(cx);
            } else if !self.nav.picked.is_empty() {
                self.nav.picked.clear();
                cx.notify();
            } else if self.inbox && self.inbox_let_go(cx) {
                // The Inbox's rows picked let go, the one selected stays.
            } else if !self.inbox && self.files_let_go(cx) {
                // Changes' files picked let go, the one open stays.
            } else if self.close_setup(cx)
                || (self.settings_open && self.settings_escape(self.settings_section, cx))
            {
            } else if self.settings_open
                && (self.settings_focus.is_some() || self.settings_lit.is_some())
            {
                // The keyboard's row and a lit one let go before the search does (#203).
                self.settings_focus = None;
                self.settings_lit = None;
                cx.notify();
            } else if self.settings_open && !self.settings_query.is_empty() {
                // What was searched goes before Settings does (#203).
                self.settings_query.clear();
                cx.notify();
            } else if self.settings_open {
                self.settings_open = false;
                cx.notify();
            } else if self.note_sel.take().is_some() || self.rv().clear_sel(cx) {
                cx.notify();
            } else if self.thread_at.take().is_some() {
                // The ringed discussion lets go (#191).
                self.refresh_rows(cx);
                cx.notify();
            } else if self.tool().is_some() && self.zone == super::zones::Zone::Tool {
                self.set_tool(None, cx);
            } else if self.clear_filter(cx) {
                cx.notify();
            } else if self.unpick_compare(cx) {
            } else {
                self.go_up(cx);
            }
            return;
        }
        // 0…9 answer the agent's form in view (#10 C).
        if key.modifiers.number_of_modifiers() == 0
            && let Some(digit) = key.key.parse::<usize>().ok().filter(|d| *d < 10)
        {
            self.answer_by_key(digit, cx);
        }
    }

    /// Esc after esc: the filter that was left with text, of the list on screen, is cleared.
    fn clear_filter(&mut self, cx: &mut App) -> bool {
        if !self.rv().path_filter(cx).is_empty()
            && self.shown_diff(cx).is_some()
            && self.space().is_some_and(|s| s != super::spaces::CODE)
        {
            self.rv().clear_path_filter(cx);
            return true;
        }
        if !self.bfilter.is_empty() && (self.at_root_list() || self.at_inbox()) {
            self.bfilter.clear();
            return true;
        }
        false
    }

    // ---- find in the diff ----------------------------------------------------------------

    /// ⌘F: a find bar over the open diff, like the page find of a browser or an IDE.
    pub(super) fn start_dfind(&mut self, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.rv().open_find(cx);
        self.take_keyboard(Input::Part(artoo_review_api::FIND_INPUT), cx);
        cx.notify();
    }

    pub(super) fn close_dfind(&mut self, cx: &mut Context<Self>) {
        self.rv().close_find(cx);
        cx.notify();
    }

    /// Find `text` in the diff (`Review::find`), where it goes followed.
    pub(super) fn set_dfind(&mut self, text: String, cx: &mut Context<Self>) {
        let found = self.rv().find(text, cx);
        self.go_found(found, cx);
    }

    /// Reads the paths of every loaded commit (`History::index_paths`).
    pub(super) fn index_paths(&mut self, cx: &mut Context<Self>) {
        if let Some(branches) = self.branches() {
            branches.index_paths(cx);
        }
    }
}
