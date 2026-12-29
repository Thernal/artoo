//! Keyboard focus zones: a list of the tab's, the commits, the files, the diff and the tool window on the
//! right. One of them has the keyboard at a time (the row its keys are on is ringed, Design round 94), Tab and
//! ⇧Tab move between them, ↑ ↓ ← → work in the one that has it, and ↵ goes one step in. Which there are the page's pages say (`Pages::screen`): a list
//! (the branches', the requests'), an item's screen, or a page of its own with the tool window alone; what the keys
//! do in each is the tab's, as the lists' clicks and the item's screen are (#171 D15).

use super::px;
use super::{Workspace, theme};
use artoo_review_api::ItemKey;
use artoo_shell_api::ListKey;
use gpui::{App, Context, Rgba, Window};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Zone {
    /// The list a space's own page is (`Screen::List`).
    List,
    #[default]
    Commits,
    Files,
    Diff,
    /// The tool window (`super::tools`).
    Tool,
}

/// How far a key scrolls the diff.
const LINE: f32 = 60.;
const PAGE: f32 = 520.;

impl Workspace {
    /// The edge of a zone's pane: none on a pane of the page's panel, the tool window's (a panel of its own) its
    /// edge. Which has the keyboard no outline says: the row the keys are on is ringed (Design round 94, States).
    pub(super) fn zone_border(&self, zone: Zone) -> Rgba {
        match zone {
            Zone::Tool => theme::island_border(),
            _ => theme::clear(),
        }
    }

    /// " · ⌃2": the island that has the keyboard says so in its label, and how to get back to it.
    pub(super) fn zone_tag(&self, zone: Zone) -> std::borrow::Cow<'static, str> {
        if self.zone != zone {
            return "".into();
        }
        super::keys::text(match zone {
            Zone::List => " · ⌃1",
            Zone::Commits => " · ⌃2",
            Zone::Files => " · ⌃3",
            Zone::Diff => " · ⌃4",
            Zone::Tool => "",
        })
    }

    pub(super) fn set_zone(&mut self, zone: Zone, cx: &mut Context<Self>) {
        if self.zone != zone {
            self.zone = zone;
            cx.notify();
        }
    }

    /// The panel's commits are not to be seen: a comparison on its Changes tab, else their section folded.
    pub(super) fn commits_away(&self, cx: &App) -> bool {
        self.compare_tab(cx)
            .unwrap_or_else(|| self.branches().is_some_and(|b| b.commits_folded(cx)))
    }

    /// The zones that exist right now, in Tab order.
    fn zones(&self, cx: &App) -> Vec<Zone> {
        let mut out = Vec::new();
        // A page with no side panel and no diff: a space's list, the Inbox, Code (#71).
        let item = self.screen() == artoo_shell_api::Screen::Item;
        // A request's Overview and Commits: no side panel and no diff (#73).
        let tab_page = matches!(
            self.page_tab(cx),
            Some(super::nav::Section::Overview | super::nav::Section::Commits)
        );
        if !item || tab_page {
            if self.at_root_list() {
                out.push(Zone::List);
            }
            if self.tool_shown(cx) && !self.settings_open {
                out.push(Zone::Tool);
            }
            return out;
        }
        // A tabbed item's commits are its Commits tab, not a section of the panel (#73, #74).
        if self.side_open()
            && !self.commits_away(cx)
            && (self.panel_shows(cx).commits || self.shown_compare(cx))
        {
            out.push(Zone::Commits);
        }
        if self.shown_diff(cx).is_some() && !self.settings_open {
            if self.files_zone(cx) {
                out.push(Zone::Files);
            }
            out.push(Zone::Diff);
        }
        if self.tool_shown(cx) && !self.settings_open {
            out.push(Zone::Tool);
        }
        out
    }

    /// The zone that has the keyboard as its rows ask for their focus ring (`artoo_ui_kit::focus`): the Inbox's list
    /// while it has the window, a request's commits on its Commits tab; the diff has no rows.
    pub(super) fn focus_zone(&self, cx: &App) -> Option<&'static str> {
        use artoo_ui_kit::focus;
        match self.zone {
            Zone::Tool => Some(focus::TOOL),
            _ if self.inbox => Some(focus::LIST),
            _ if self.page_tab(cx) == Some(super::nav::Section::Commits) => Some(focus::COMMITS),
            Zone::List => Some(focus::LIST),
            Zone::Commits => Some(focus::COMMITS),
            Zone::Files => Some(focus::FILES),
            Zone::Diff => None,
        }
    }

    /// macOS's Keyboard navigation read again, as the window comes to the front (System Settings' switch, turned
    /// while Artoo was away): off the main thread, the window drawn again when it changed. A snapshot has it from
    /// `ARTOO_SNAPSHOT_KEYBOARD_NAVIGATION` alone, never from the machine it runs on.
    pub(super) fn read_keyboard_navigation(window: &mut Window, cx: &mut Context<Self>) {
        use artoo_ui_kit::focus;
        if cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some() {
            let on = std::env::var_os("ARTOO_SNAPSHOT_KEYBOARD_NAVIGATION").is_some();
            if focus::set_full_keyboard(on) {
                window.refresh();
            }
            return;
        }
        let read = gpui::AppContext::background_spawn(cx, async { focus::read_full_keyboard() });
        cx.spawn_in(window, async move |_, cx| {
            let on = read.await;
            cx.update(|window, _| {
                if focus::set_full_keyboard(on) {
                    window.refresh();
                }
            })
            .ok();
        })
        .detach();
    }

    /// ⇥ and ⇧⇥. While macOS's Keyboard navigation is on (the owner, 2026-12-14) the walk goes on past the last list
    /// to the buttons and switches in the window's order (`focus::stop`), and past the last of them back to the
    /// first list: the root has the keyboard while a list does.
    pub(super) fn step_zone(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        artoo_ui_kit::focus::keys_moved();
        let zones = self.zones(cx);
        if artoo_ui_kit::focus::full_keyboard() {
            let at = zones.iter().position(|z| *z == self.zone);
            let on_control = !self.focus.is_focused(window);
            let past = match (at, forward) {
                (Some(i), true) => i + 1 == zones.len(),
                (Some(i), false) => i == 0,
                (None, _) => true,
            };
            if on_control || past {
                if forward {
                    window.focus_next(cx);
                } else {
                    window.focus_prev(cx);
                }
                cx.notify();
                if !self.focus.is_focused(window) {
                    return;
                }
                // Back on the root from a control: the walk came round to the lists.
                if on_control {
                    if let Some(zone) = if forward { zones.first() } else { zones.last() } {
                        self.set_zone(*zone, cx);
                    }
                    return;
                }
                // Still on the root, no control to go to: the lists' walk wraps as before.
            }
        }
        if zones.is_empty() {
            return;
        }
        let at = zones.iter().position(|z| *z == self.zone);
        let next = match (at, forward) {
            (Some(i), true) => (i + 1) % zones.len(),
            (Some(i), false) => (i + zones.len() - 1) % zones.len(),
            (None, _) => 0,
        };
        self.set_zone(zones[next], cx);
    }

    /// The zone that has the keyboard, kept to one on screen: a zone the page left (Commits after a plugin's space
    /// was entered, the list after an item opened) gives the keys to the first there is, so ↑ ↓ ↵ never act on
    /// nothing.
    pub(super) fn settle_zone(&mut self, cx: &mut Context<Self>) {
        let zones = self.zones(cx);
        if !zones.contains(&self.zone)
            && let Some(first) = zones.first()
        {
            self.zone = *first;
        }
    }

    /// ⇧↑ and ⇧↓ in the zone that has the keyboard: the rows picked grow or shrink by one where a list picks several
    /// (the Inbox, a Commits page, a comparison's commits, Changes); elsewhere as ↑ ↓.
    pub(super) fn zone_extend(&mut self, down: bool, cx: &mut Context<Self>) {
        artoo_ui_kit::focus::keys_moved();
        self.settle_zone(cx);
        if self.inbox && self.zone != Zone::Tool {
            return self.inbox_extend(down, cx);
        }
        if self.page_tab(cx) == Some(super::nav::Section::Commits) && self.zone != Zone::Tool {
            if let Some(branches) = self.branches() {
                branches.extend_pick(down, cx);
            }
            return;
        }
        if self.zone == Zone::Commits && self.shown_compare(cx) {
            let (route, keep) = (self.nav_page().cloned(), self.current_path(cx));
            if self.root.is_some()
                && self
                    .branches()
                    .is_some_and(|b| b.extend_compare(route.as_ref(), down, keep, cx))
            {
                cx.notify();
            }
            return;
        }
        if self.zone == Zone::Files && self.diff_data(cx).is_some() {
            return self.files_extend(down, cx);
        }
        self.zone_vertical(down, cx)
    }

    /// ⌘A on a list that picks several: every row of it. Whether one had the keyboard.
    pub(super) fn pick_all_rows(&mut self, cx: &mut Context<Self>) -> bool {
        artoo_ui_kit::focus::keys_moved();
        self.settle_zone(cx);
        if self.inbox && self.zone != Zone::Tool {
            self.inbox_pick_all(cx);
            return true;
        }
        if self.page_tab(cx) == Some(super::nav::Section::Commits) && self.zone != Zone::Tool {
            if let Some(branches) = self.branches() {
                branches.pick_all(cx);
            }
            return true;
        }
        if self.zone == Zone::Commits && self.shown_compare(cx) {
            let (route, keep) = (self.nav_page().cloned(), self.current_path(cx));
            if self.root.is_some()
                && self
                    .branches()
                    .is_some_and(|b| b.pick_all_compare(route.as_ref(), keep, cx))
            {
                cx.notify();
            }
            return true;
        }
        // In the diff too, with no text of it selected: the files first, ⌘A again its text (the owner, 2026-12-29).
        let in_diff = self.zone == Zone::Diff
            && self.files_zone(cx)
            && self.rv().file_picks(cx).is_empty()
            && !self.rv().sel(cx).is_some_and(|s| !s.is_empty());
        if (self.zone == Zone::Files || in_diff) && self.shown_diff(cx).is_some() {
            self.files_pick_all(cx);
            return true;
        }
        false
    }

    /// ↑ and ↓ in the zone that has the keyboard.
    pub(super) fn zone_vertical(&mut self, down: bool, cx: &mut Context<Self>) {
        artoo_ui_kit::focus::keys_moved();
        self.settle_zone(cx);
        // The New merge request card's From or Into list (#159).
        if self.step_branch_list(down, cx) {
            return;
        }
        // The Inbox has the window: j k walk its list.
        if self.inbox && self.zone != Zone::Tool {
            return self.inbox_step(down, cx);
        }
        if self.page_tab(cx) == Some(super::nav::Section::Commits) && self.zone != Zone::Tool {
            return self.step_commit_pick(down, cx);
        }
        match self.zone {
            Zone::Commits if self.shown_compare(cx) => {
                return self.step_compare_pick(down, cx);
            }
            Zone::Commits => self.step_commit_row(down, cx),
            Zone::List => self.step_pick(down, cx),
            Zone::Files => self.step_file_item(down, cx),
            Zone::Diff => self
                .diff_list(cx)
                .scroll_by(px(if down { LINE } else { -LINE })),
            Zone::Tool => {
                if let Some(id) = self.tool() {
                    let key = if down { ListKey::Down } else { ListKey::Up };
                    self.part_list_key(id, key, cx);
                }
            }
        }
        cx.notify();
    }

    /// ← and → : the neighbouring file, or in the file tree open and close folders.
    pub(super) fn zone_horizontal(&mut self, forward: bool, cx: &mut Context<Self>) {
        artoo_ui_kit::focus::keys_moved();
        match self.zone {
            Zone::Files
                if !self.view_options(cx).list_files
                    && self.rv().path_filter(cx).trim().is_empty() =>
            {
                self.tree_horizontal(forward, cx)
            }
            Zone::List if forward => self.set_zone(Zone::Commits, cx),
            Zone::Tool if !forward => self.set_zone(Zone::Diff, cx),
            Zone::Tool => {}
            Zone::Diff if !forward => self.set_zone(
                if self.files_zone(cx) {
                    Zone::Files
                } else {
                    Zone::Commits
                },
                cx,
            ),
            // A diff loaded but not on screen keeps its file (#252).
            _ if self.diff_on_screen(cx) => self.step_file(forward, cx),
            _ => {}
        }
    }

    pub(super) fn step_file(&mut self, forward: bool, cx: &mut Context<Self>) {
        let order = self.rv().file_order(cx);
        let Some(at) = order.iter().position(|&ix| ix == self.diff_file(cx)) else {
            return;
        };
        let to = if forward {
            (at + 1 < order.len()).then(|| at + 1)
        } else {
            at.checked_sub(1)
        };
        if let Some(to) = to {
            self.select_file(order[to], cx);
        }
    }

    /// ↵: one step in.
    pub(super) fn activate(&mut self, cx: &mut Context<Self>) {
        // A link's menu open: ↵ opens the link.
        if self.link_key(super::linked::LinkKey::Open, cx) {
            return;
        }
        // Set up's Next, or Done on its last part (#143).
        if self.setup_open(cx) {
            return self.setup_next(cx);
        }
        if self.inbox && self.zone != Zone::Tool {
            return self.inbox_open(cx);
        }
        self.settle_zone(cx);
        // A space's list: what is selected in it opens (#71).
        if self.at_root_list() && self.zone == Zone::List {
            return self.open_pick(cx);
        }
        if self.page_tab(cx) == Some(super::nav::Section::Commits) && self.zone != Zone::Tool {
            return self.open_commit_pick(cx);
        }
        match self.zone {
            Zone::Tool => {
                if let Some(id) = self.tool() {
                    self.part_list_key(id, ListKey::Enter, cx);
                }
            }
            Zone::List => {}
            Zone::Commits => {
                if self.shown_diff(cx).is_some() {
                    self.set_zone(
                        if self.files_zone(cx) {
                            Zone::Files
                        } else {
                            Zone::Diff
                        },
                        cx,
                    );
                }
            }
            Zone::Files => {
                if let Some(dir) = self.rv().fcursor(cx) {
                    self.toggle_dir(&dir, cx);
                } else {
                    self.set_zone(Zone::Diff, cx);
                }
            }
            Zone::Diff => {
                // A folded generated file opens on ↵.
                if let Some(path) = (self.shown_diff(cx).as_ref())
                    .and_then(|d| d.files.get(self.diff_file(cx)))
                    .filter(|f| self.rv().generated_folded(f, cx))
                    .map(|f| f.path().to_owned())
                {
                    self.rv().unfold_generated(path, cx);
                    cx.notify();
                }
            }
        }
    }

    /// PageUp, PageDown, Space: a screen of the diff.
    pub(super) fn page(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.scroll_page(down, cx) {
            return;
        }
        self.diff_list(cx)
            .scroll_by(px(if down { PAGE } else { -PAGE }));
        cx.notify();
    }

    /// Home and End: the top or the bottom of the diff.
    pub(super) fn diff_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        if !self.diff_on_screen(cx) {
            return;
        }
        if end {
            self.diff_list(cx).scroll_to_end();
        } else {
            self.diff_list(cx).scroll_to(gpui::ListOffset {
                item_ix: 0,
                offset_in_item: px(0.),
            });
        }
        cx.notify();
    }

    /// The working tree entry above the commits counts as the row before the first commit.
    fn step_commit_row(&mut self, down: bool, cx: &mut Context<Self>) {
        match self.branches().and_then(|b| b.step_row(down, cx)) {
            Some(super::Selection::Commit(ix)) => self.pick(super::Selection::Commit(ix), cx),
            Some(super::Selection::WorkingTree) => self.open_working_tree(cx),
            _ => {}
        }
    }

    /// ↑ ↓ in a space's list: the row selected, nothing opened (#71); the picked request's
    /// preview is read (#72).
    pub(super) fn step_pick(&mut self, down: bool, cx: &mut Context<Self>) {
        if !self.at_root_list() {
            return;
        }
        let step = |at: Option<usize>, n: usize| match (at, down) {
            (Some(i), true) => Some((i + 1).min(n.saturating_sub(1))),
            (Some(i), false) => Some(i.saturating_sub(1)),
            (None, _) => (n > 0).then_some(0),
        };
        if self.nav.space == super::spaces::REQUESTS {
            let shown: Vec<u64> = self.listed_requests(cx).iter().map(|m| m.iid).collect();
            let at = self
                .requests_api()
                .and_then(|r| r.picked_row(cx))
                .and_then(|iid| shown.iter().position(|i| *i == iid));
            if let Some(iid) = step(at, shown.len()).map(|i| shown[i]) {
                self.pick_request(iid, cx);
            }
        } else if self.nav.space == super::spaces::BRANCHES {
            let rows = self.branch_rows(cx);
            let at = self
                .picked_branch_row(cx)
                .and_then(|r| rows.iter().position(|x| *x == r));
            let picked = step(at, rows.len()).map(|i| rows[i]);
            if let Some(branches) = self.branches() {
                branches.pick_row(picked, cx);
            }
        } else if let Some(keys) = self.list_keys() {
            // Another space's list (a plugin's) moves its own pick, after this update: a plugin reads the tab.
            cx.defer(move |cx| (keys.step)(down, cx));
        }
        cx.notify();
    }

    /// The keys of the space's own page, when it is a list the tab does not step itself (`Pages::keys`).
    fn list_keys(&self) -> Option<artoo_shell_api::ListKeys> {
        self.space_pages(self.nav.space)?.keys.clone()
    }

    /// ↵ in a space's list: the row selected opens.
    pub(super) fn open_pick(&mut self, cx: &mut Context<Self>) {
        if self.nav.space == super::spaces::REQUESTS {
            let shown: Vec<u64> = self.listed_requests(cx).iter().map(|m| m.iid).collect();
            let pick = self
                .requests_api()
                .and_then(|r| r.picked_row(cx))
                .filter(|iid| shown.contains(iid));
            if let Some(iid) = pick.or(shown.first().copied()) {
                self.open_picked_request(iid, cx);
            }
        } else if self.nav.space == super::spaces::BRANCHES {
            let rows = self.branch_rows(cx);
            let pick = self.picked_branch_row(cx).filter(|r| rows.contains(r));
            if let Some(row) = pick.or(rows.first().copied()) {
                self.open_branch_row(row, cx);
            }
        } else if let Some(keys) = self.list_keys() {
            cx.defer(move |cx| (keys.open)(cx));
        }
    }

    /// ↑ ↓ over what the files island shows, folders included.
    fn step_file_item(&mut self, down: bool, cx: &mut Context<Self>) {
        let items = self.rv().item_keys(cx);
        let here = match &self.rv().fcursor(cx) {
            Some(dir) => items
                .iter()
                .position(|k| matches!(k, ItemKey::Dir(d) if d == dir)),
            None => items
                .iter()
                .position(|k| matches!(k, ItemKey::File(ix) if *ix == self.diff_file(cx))),
        };
        let to = match (here, down) {
            (Some(i), true) => (i + 1 < items.len()).then(|| i + 1),
            (Some(i), false) => i.checked_sub(1),
            (None, _) => (!items.is_empty()).then_some(0),
        };
        match to.map(|i| items[i].clone()) {
            Some(ItemKey::File(ix)) => {
                self.rv().set_fcursor(None, cx);
                self.select_file(ix, cx);
            }
            Some(ItemKey::Dir(path)) => {
                self.rv().set_fcursor(Some(path), cx);
                cx.notify();
            }
            None => {}
        }
    }

    /// In the tree: → opens a folder or goes into the diff, ← closes a folder or goes up to it.
    fn tree_horizontal(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(dir) = self.rv().fcursor(cx) {
            let open = !self.rv().dir_folded(&dir, cx);
            match (forward, open) {
                (true, false) | (false, true) => self.toggle_dir(&dir, cx),
                (true, true) => self.step_file_item(true, cx),
                (false, false) => {}
            }
            return;
        }
        if forward {
            self.set_zone(Zone::Diff, cx);
            return;
        }
        // ← on a file: the folder it is in, or its group (#22).
        if let Some(path) = self.rv().file_key(self.diff_file(cx), cx) {
            let parent = (self.rv().item_keys(cx))
                .into_iter()
                .filter_map(|k| match k {
                    ItemKey::Dir(d) if path.starts_with(&format!("{d}/")) => Some(d),
                    _ => None,
                })
                .next_back();
            if parent.is_some() {
                self.rv().set_fcursor(parent, cx);
                cx.notify();
            }
        }
    }
}
