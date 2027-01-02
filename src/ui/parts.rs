//! The tab's side of the shell's contract (#165 stage 4, `artoo_shell_api`): the parts features made for it,
//! drawn where the frame has room for them, the keys an open card or a tool window takes, and the `Frame` they
//! ask.

use super::menu::{Act, Entry};
use super::spaces::Space;
use super::zones::Zone;
use super::{Workspace, motion, px};
use artoo_code_api::FileRoute;
use artoo_core::route::Place;
use artoo_core::route::Route;
use artoo_shell_api::{
    Chrome, Drawing, Frame, ItemTab, ListZone, MenuItem, Overlay, Pages, Pick, Places, Run,
    Services, Slot, Toast,
};
use artoo_ui_kit::markdown::Selecting;
use gpui::{
    AnyElement, AnyView, App, Context, Div, KeyDownEvent, Pixels, Point, SharedString, WeakEntity,
    Window, div, prelude::*,
};
use std::rc::Rc;

/// A tab as its parts reach it. What it changes waits until the update under way is over: a part asks from
/// its own update, and the tab may be what called it.
pub(super) struct TabFrame(
    pub WeakEntity<Workspace>,
    pub Rc<Services>,
    /// `Workspace::side_shown`.
    pub Rc<std::cell::Cell<bool>>,
);

impl TabFrame {
    fn later(
        &self,
        cx: &mut App,
        f: impl FnOnce(&mut Workspace, &mut Context<Workspace>) + 'static,
    ) {
        let tab = self.0.clone();
        cx.defer(move |cx| {
            tab.update(cx, f).ok();
        });
    }
}

impl Frame for TabFrame {
    fn toast(&self, toast: Toast, cx: &mut App) {
        self.later(cx, |this, cx| this.show_toast(toast, cx));
    }

    fn drop_toasts(&self, over: Pick, cx: &mut App) {
        self.later(cx, move |this, cx| this.drop_toasts(over, cx));
    }

    fn error(&self, text: SharedString, cx: &mut App) {
        self.later(cx, |this, cx| {
            this.error = Some(text);
            cx.notify();
        });
    }

    fn redraw(&self, cx: &mut App) {
        self.later(cx, |_, cx| cx.notify());
    }

    fn selecting(&self, cx: &App) -> Option<Selecting> {
        let tab = self.0.upgrade()?;
        Some(tab.read(cx).selecting(self.0.clone()))
    }

    fn places(&self, cx: &App) -> Places {
        let Some(tab) = self.0.upgrade() else {
            return Places::default();
        };
        let this = tab.read(cx);
        Places {
            root: this.root.clone(),
            project: this.project.clone(),
            recent: this.recent.iter().map(|(p, _)| p.clone()).collect(),
            web: this.web.clone(),
            host: this.host.as_ref().map(|h| h.host()),
        }
    }

    fn side_shown(&self, _: &App) -> bool {
        self.2.get()
    }

    fn show_side(&self, cx: &mut App) {
        self.later(cx, |this, cx| this.bring_side(cx));
    }

    fn show_tool(&self, id: Option<&'static str>, cx: &mut App) {
        self.later(cx, move |this, cx| this.set_tool(id, cx));
    }

    fn toggle_tool(&self, id: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| this.toggle_tool(id, cx));
    }

    fn tool_typing(&self, id: &str, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|tab| {
            let this = tab.read(cx);
            this.tool() == Some(id) && this.has_keyboard(super::typing::Input::Tool, cx)
        })
    }

    fn take_keyboard(&self, id: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| {
            this.take_keyboard(super::typing::Input::Part(id), cx);
            cx.notify();
        });
    }

    fn leave_keyboard(&self, id: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| {
            if this.has_keyboard(super::typing::Input::Part(id), cx) {
                this.leave_input(cx);
            }
        });
    }

    fn titled_menu(
        &self,
        at: Point<Pixels>,
        groups: Vec<(Option<&'static str>, Vec<MenuItem>)>,
        cx: &mut App,
    ) {
        let width = menu_width(&groups);
        let groups = groups
            .into_iter()
            .map(|(title, group)| (title, group.into_iter().map(entry_of).collect()))
            .collect();
        self.later(cx, move |this, cx| {
            this.open_titled_wide(at, groups, width, cx)
        });
    }

    fn live_menu(&self, at: Point<Pixels>, items: artoo_shell_api::LiveItems, cx: &mut App) {
        self.later(cx, move |this, cx| {
            let titled = |groups: Vec<Vec<MenuItem>>| {
                groups.into_iter().map(|g| (None, g)).collect::<Vec<_>>()
            };
            let width = menu_width(&titled(items(cx)));
            let live = move |_: &Workspace, cx: &App| {
                (titled(items(cx)).into_iter())
                    .map(|(title, group)| (title, group.into_iter().map(entry_of).collect()))
                    .collect()
            };
            this.open_live(at, width, Rc::new(live), cx);
        });
    }

    fn close_drawer(&self, cx: &mut App) {
        self.later(cx, |this, cx| this.close_drawer(cx));
    }

    fn open_project(&self, path: std::path::PathBuf, cx: &mut App) {
        self.later(cx, move |this, cx| this.request_open(path, None, cx));
    }

    fn close_item(&self, item: Route, cx: &mut App) {
        self.later(cx, move |this, cx| {
            this.sync_groups();
            let before = this.before_groups();
            this.close_now(&item, cx);
            this.regrouped(before, cx);
        });
    }

    fn rename_item(&self, item: Route, cx: &mut App) {
        self.later(cx, move |this, cx| this.start_rename(item, cx));
    }

    fn open(&self, route: Route, cx: &mut App) {
        self.later(cx, move |this, cx| {
            // Opened as the tab opens one: the item's place put back, what the branches showed coordinated.
            if this.drawn().has(&route) {
                this.go_page(route, cx);
            } else {
                this.toast_info(format!("Nothing here opens {}", route.kind).into(), cx);
            }
        });
    }

    fn open_settings(&self, id: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| {
            // The section shown, not the search's hits over it (a theme's Edit from a hit, #204).
            this.settings_query.clear();
            this.open_settings(cx);
            this.open_settings_section(id, cx);
            cx.notify();
        });
    }

    fn open_space(&self, space: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| {
            let space = Space(space);
            if artoo_shell_api::spaces::known(cx)
                .iter()
                .any(|s| s.space == space)
            {
                // No repository open: a row of the menu's foot beside the welcome's menu (`go_space`).
                match this.root {
                    None => this.go_space(space, cx),
                    Some(_) => this.show(space, None, cx),
                }
            }
        });
    }

    fn go_space(&self, space: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| this.go_space(Space(space), cx));
    }

    fn search(&self, id: &'static str, cx: &mut App) {
        self.later(cx, move |this, cx| this.search(id, cx));
    }

    fn search_under(&self, id: &'static str, under: gpui::Bounds<gpui::Pixels>, cx: &mut App) {
        self.later(cx, move |this, cx| this.search_under(id, under, cx));
    }

    fn command_words(&self, id: &'static str, cx: &App) -> Option<String> {
        self.0.upgrade()?.read(cx).command_words(id, cx)
    }

    fn here(&self, cx: &App) -> Vec<&'static str> {
        self.0
            .upgrade()
            .map(|tab| tab.read(cx).here_commands(cx))
            .unwrap_or_default()
    }

    fn services(&self) -> Rc<Services> {
        self.1.clone()
    }

    fn list_page(&self, list: AnyElement, preview: AnyElement, cx: &mut App) -> AnyElement {
        self.0
            .update(cx, |this, cx| this.list_page(list, preview, cx))
            .unwrap_or_else(|_| div().into_any_element())
    }

    fn filter(&self, cx: &App) -> String {
        self.0
            .upgrade()
            .map(|tab| tab.read(cx).bfilter.clone())
            .unwrap_or_default()
    }

    fn list_width(&self, cx: &App) -> f32 {
        self.0.upgrade().map_or(0., |tab| {
            let tab = tab.read(cx);
            super::roots::list_width(match tab.nav.space {
                super::spaces::INBOX => tab.layout.list,
                _ => tab.layout.feature_list,
            })
        })
    }

    fn list_handle(&self, cx: &mut App) -> AnyElement {
        self.0
            .update(cx, |this, cx| {
                this.handle(super::Split::List, cx).into_any_element()
            })
            .unwrap_or_else(|_| div().into_any_element())
    }

    fn list_head(&self, cx: &mut App) -> Option<AnyElement> {
        self.0
            .update(cx, |this, cx| this.take_list_head(cx))
            .ok()
            .flatten()
    }

    fn identity(&self, cx: &mut App) -> Option<AnyElement> {
        self.0
            .update(cx, |this, cx| this.render_identity(cx))
            .ok()
            .flatten()
    }

    fn pieces(&self, slot: Slot, cx: &mut App) -> Vec<AnyElement> {
        self.0
            .update(cx, |this, cx| this.pieces(slot, cx))
            .unwrap_or_default()
    }

    fn piece(&self, slot: Slot, cx: &mut App) -> Option<AnyElement> {
        self.0
            .update(cx, |this, cx| this.piece(slot, cx))
            .ok()
            .flatten()
    }

    fn list_zone(&self, cx: &mut App) -> Option<(ListZone, SharedString)> {
        self.0
            .update(cx, |this, _| {
                let zone = match this.zone {
                    Zone::Commits => ListZone::Commits,
                    Zone::Files => ListZone::Files,
                    _ => return None,
                };
                Some((zone, this.zone_tag(this.zone).into_owned().into()))
            })
            .ok()
            .flatten()
    }

    fn typing(&self, cx: &mut App) -> Option<&'static str> {
        self.0
            .update(cx, |this, cx| this.part_typing(cx))
            .ok()
            .flatten()
    }

    fn route(&self, cx: &App) -> Option<Route> {
        self.0.upgrade()?.read(cx).nav_page().cloned()
    }

    fn item_tab(&self, cx: &App) -> Option<ItemTab> {
        self.0.upgrade()?.read(cx).item_tab(cx)
    }

    fn instead_shown(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|tab| tab.read(cx).creating(cx))
    }

    fn chrome(&self, cx: &mut App) -> Chrome {
        self.0
            .update(cx, |this, cx| this.chrome(cx))
            .unwrap_or_else(|_| Chrome {
                border: artoo_ui_kit::theme::island_border(),
                menu_open: false,
                alone: None,
                zen_one: false,
                typing: None,
                side: None,
            })
    }

    fn remember(&self, route: Route, cx: &mut App) {
        self.later(cx, move |this, cx| {
            if let Some(FileRoute { path }) = FileRoute::from_route(&route) {
                this.remember_file(&path, None, cx);
            }
        });
    }
}

impl Workspace {
    /// The item's section on screen when it is a page of its own: its Overview or Commits (#73,
    /// #74); none on its Changes.
    fn item_tab(&self, cx: &App) -> Option<ItemTab> {
        // A branch's commit on its Overview: a page of its own with the side panel kept.
        if matches!(self.shown_page(), Some(super::nav::Page::BranchCommit(..)))
            && self.branches().is_some_and(|b| b.commit_overview(cx))
        {
            return Some(ItemTab::CommitOverview);
        }
        match self.page_tab(cx)? {
            super::nav::Section::Overview => Some(ItemTab::Overview),
            super::nav::Section::Commits => Some(ItemTab::Commits),
            super::nav::Section::Changes => None,
        }
    }

    /// The pages a feature draws in `space`, when one does.
    pub(super) fn space_pages(&self, space: Space) -> Option<&Pages> {
        self.parts
            .iter()
            .filter_map(|p| p.pages.as_ref())
            .find(|p| p.space == space.name())
    }

    /// The pages a feature draws in `space` when they draw `page`: one of their kinds, or the
    /// space's own (`None`).
    pub(super) fn pages_drawing(&self, space: Space, page: Option<&Route>) -> Option<&Pages> {
        self.space_pages(space)
            .filter(|p| page.is_none_or(|page| p.kinds.contains(&page.kind.as_str())))
    }

    /// The pages of `space` told what is on screen: `page`, or the space's own (`None`); `opened`
    /// anew, or gone back to.
    pub(super) fn show_pages(
        &self,
        space: Space,
        page: Option<&Route>,
        opened: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(show) = self.space_pages(space).map(|p| p.show.clone()) {
            show(page, opened, cx);
        }
    }

    /// A space's pages a feature draws, zen's keys under an item's changes: its panel beside them —
    /// sliding and fading in and out with ⌘J as the side panel does, with its handle, so no gap is
    /// left to vanish at the end (the developer, 2026-10-23), the handle resizing it as it does the
    /// side panel —, the tool window after them. Narrow, the panel opens over the page (#80).
    pub(super) fn render_pages(&self, pages: &Pages, cx: &mut Context<Self>) -> Div {
        let width = self.layout.sidebar;
        // Folded for room as the tool window opens, or back as it closes: it slides as ⌘J slides it.
        let folded = self.side_folded();
        let (was, at) = self.side_room.get();
        let at = match was != folded {
            true => {
                motion::redraw_after(cx);
                Some(std::time::Instant::now())
            }
            false => at,
        };
        self.side_room.set((folded, at));
        let room_moving =
            at.is_some_and(|at| at.elapsed() < motion::BASE + std::time::Duration::from_millis(80));
        let beside = (!folded || room_moving) && (self.side_on() || self.motion.recent("side"));
        let route = self.nav_page().cloned();
        // An item's Overview or Commits is a page of its own, nothing beside it (#73, #74).
        let tab_page = matches!(
            self.item_tab(cx),
            Some(ItemTab::Overview | ItemTab::Commits)
        );
        let side = pages.side.as_ref().filter(|_| !tab_page);
        // Zen's keys go under an item's changes.
        let item = (pages.screen)(route.as_ref()) == artoo_shell_api::Screen::Item;
        let view = match self.render_zen_keys(cx).filter(|_| item && !tab_page) {
            Some(keys) => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(pages.view.clone())
                .child(keys)
                .into_any_element(),
            None => pages.view.clone().into_any_element(),
        };
        let view = self.page_in(view, cx);
        // The tool window is beside the page's panel, not in it (`render_page_row`).
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .children(
                side.filter(|_| beside)
                    .and_then(|side| side(route.as_ref(), width, cx))
                    .map(|side| {
                        let room =
                            width + artoo_shell_api::frame::handle_width(super::Split::Sidebar);
                        motion::toward(
                            div()
                                .flex()
                                .flex_none()
                                .overflow_hidden()
                                .child(side)
                                .child(self.handle(super::Split::Sidebar, cx)),
                            SharedString::from(format!("{}-side-pane", pages.space)),
                            self.side_on() && !folded,
                            self.motion.recent("side") || room_moving,
                            motion::BASE,
                            move |pane, v| pane.max_w(px(room * v)).opacity(v),
                        )
                    }),
            )
            .child(view)
            .children(
                side.filter(|_| self.side_drawer())
                    .and_then(|side| side(route.as_ref(), width, cx))
                    .map(|side| self.drawer(side)),
            )
    }

    /// The page's own pane, fading in when it is another page or another of an item's tabs than drawn last, so the eye
    /// is led from one to the next (the owner, 2026-12-24). It keeps its place in the tree: nothing in it starts anew.
    fn page_in(&self, view: AnyElement, cx: &App) -> AnyElement {
        let page = format!(
            "{:?} {:?} {:?}",
            self.nav.space,
            self.nav_page(),
            self.item_tab(cx)
        );
        let mut came = self.page_came.borrow_mut();
        if came.0 != page {
            // The first page of a window is simply there.
            let at = (!came.0.is_empty()).then(std::time::Instant::now);
            *came = (page, at);
        }
        let share = came.1.map_or(1., |at| {
            (at.elapsed().as_secs_f32() / motion::BASE.as_secs_f32()).min(1.)
        });
        let moving = share < 1. && !cx.reduce_motion();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .when(moving, |s| {
                s.opacity(motion::mix(0.2, 1., motion::ease_curve(share)))
            })
            .child(view)
            .children(moving.then(|| {
                gpui::canvas(
                    |_, window, _| window.request_animation_frame(),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_0()
            }))
            .into_any_element()
    }

    /// The parts' tool windows, in the order the features were installed.
    pub(super) fn part_tools(&self) -> impl Iterator<Item = &artoo_shell_api::Tool> {
        self.parts
            .iter()
            .flat_map(|p| p.tool.iter().chain(&p.tools))
    }

    pub(super) fn part_tool(&self, id: &str) -> Option<&artoo_shell_api::Tool> {
        self.part_tools().find(|t| t.id == id)
    }

    /// A part's tool window is open, focused and being written in: typed keys go to it.
    pub(super) fn tool_typing(&self) -> bool {
        let Some(id) = self.tool() else {
            return false;
        };
        self.zone == Zone::Tool && self.part_tool(id).is_some_and(|t| t.typing.get())
    }

    /// The first piece the parts draw in `slot` for the route on screen (`artoo_shell_api::Piece`), in the order
    /// they were installed.
    pub(super) fn piece(&self, slot: Slot, cx: &mut Context<Self>) -> Option<AnyElement> {
        let route = self.nav_page()?.clone();
        let drawing = self.drawing(cx);
        self.parts
            .iter()
            .flat_map(|p| &p.pieces)
            .filter(|p| p.slot == slot)
            .find_map(|p| (p.draw)(&route, &drawing, cx))
    }

    /// Every piece the parts draw in `slot` for the route on screen, in the order they were installed.
    pub(super) fn pieces(&self, slot: Slot, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(route) = self.nav_page().cloned() else {
            return Vec::new();
        };
        let drawing = self.drawing(cx);
        self.parts
            .iter()
            .flat_map(|p| &p.pieces)
            .filter(|p| p.slot == slot)
            .filter_map(|p| (p.draw)(&route, &drawing, cx))
            .collect()
    }

    /// What a piece is handed as it is drawn.
    pub(super) fn drawing(&self, cx: &Context<Self>) -> Drawing {
        Drawing {
            selecting: self.selecting(cx.weak_entity()),
            web: self.web.clone(),
            filter: self.bfilter.clone(),
            typing: self.part_typing(cx),
        }
    }

    /// Field `id` of a part's (`artoo_shell_api::Input`).
    pub(super) fn part_input(&self, id: &str) -> Option<&artoo_shell_api::Input> {
        self.parts
            .iter()
            .flat_map(|p| &p.inputs)
            .find(|i| i.id == id)
    }

    /// Whether a part's field `id` takes every key but the app's ⌘ keys (`artoo_shell_api::Parts::every_key`).
    pub(super) fn takes_every_key(&self, id: &str) -> bool {
        self.parts.iter().any(|p| p.every_key.contains(&id))
    }

    /// A key while a part's field has the keyboard: the field's; esc lets it go.
    pub(super) fn part_input_key(
        &mut self,
        id: &'static str,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.part_input(id).map(|i| i.key.clone()) else {
            return;
        };
        match key(event, window, cx) {
            artoo_shell_api::Typed::Leave => self.leave_input(cx),
            artoo_shell_api::Typed::Kept => cx.notify(),
        }
    }

    /// A key while a part's tool window has the keyboard: the window's.
    pub(super) fn tool_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.tool() else {
            return;
        };
        if let Some(key) = self.part_tool(id).map(|t| t.key.clone()) {
            // Once this update of the tab is over: the tool's key may read the tab (the Agents window's ↵ asks its
            // frame where it is, `TabFrame::places`), and a read of the tab while it is updated aborts the app
            // (artoo-reports #22). Keys keep their order: each runs before the next one arrives.
            let (event, tab) = (event.clone(), cx.entity().downgrade());
            window.defer(cx, move |window, cx| {
                key(&event, window, cx);
                tab.update(cx, |_, cx| cx.notify()).ok();
            });
        }
    }

    /// A key of the lists given to part `id`'s tool window (`Tool::list_key`); whether it took it.
    pub(super) fn part_list_key(
        &mut self,
        id: &str,
        key: artoo_shell_api::ListKey,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(on) = self.part_tool(id).and_then(|t| t.list_key.clone()) else {
            return false;
        };
        let took = on(key, cx);
        if took {
            cx.notify();
        }
        took
    }

    /// A part's tool window closed, or another took its place.
    pub(super) fn tool_closed(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(closed) = self.part_tool(id).map(|t| t.closed.clone()) {
            closed(cx);
        }
    }

    /// A part's tool window opened: it gets ready before it is drawn.
    pub(super) fn tool_opened(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(opened) = self.part_tool(id).map(|t| t.opened.clone()) {
            opened(cx);
        }
    }

    /// The parts' card that is open, if one is.
    fn open_overlay(&self) -> Option<&Overlay> {
        self.parts
            .iter()
            .filter_map(|p| p.overlay.as_ref())
            .find(|o| o.open.get())
    }

    pub(super) fn overlay_open(&self) -> bool {
        self.open_overlay().is_some()
    }

    /// The open card's view, drawn over the tab.
    pub(super) fn overlay_view(&self) -> Option<AnyView> {
        self.open_overlay().map(|o| o.view.clone())
    }

    /// A key while a part's card is open: the card's.
    pub(super) fn overlay_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(key) = self.open_overlay().map(|o| o.key.clone()) {
            key(event, window, cx);
            cx.notify();
        }
    }

    /// Escape on an open card that did not take it.
    pub(super) fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if let Some(close) = self.open_overlay().map(|o| o.close.clone()) {
            close(cx);
            cx.notify();
        }
    }

    /// Each frame: a card that opens on its own may, unless something is being written or a card is up.
    pub(super) fn poll_parts(&mut self, cx: &mut Context<Self>) {
        let busy = self.shortcuts || self.label_edit.is_some() || self.typing(cx).is_some();
        if busy {
            return;
        }
        let polls: Vec<_> = self
            .parts
            .iter()
            .filter_map(|p| p.overlay.as_ref()?.poll.clone())
            .collect();
        for poll in polls {
            poll(cx);
        }
    }

    /// The parts' items in the title bar that are shown now and not hidden from their right click (#205), by id.
    pub(super) fn title_items(&self, cx: &App) -> Vec<(&'static str, AnyView)> {
        self.parts
            .iter()
            .filter_map(|p| p.title.as_ref())
            .filter(|t| !self.settings.hidden_bar.iter().any(|h| h == t.id))
            .filter(|t| (t.shown)(cx))
            .map(|t| (t.id, t.view.clone()))
            .collect()
    }

    /// The names of the title bar's items hidden (Settings → Appearance).
    pub(super) fn hidden_bar_names(&self, _: &App) -> Vec<&'static str> {
        (self.parts.iter())
            .filter_map(|p| p.title.as_ref())
            .filter(|t| self.settings.hidden_bar.iter().any(|h| h == t.id))
            .map(|t| t.name)
            .collect()
    }

    /// A title-bar item's right click: Hide (#205).
    fn bar_item_menu(
        &mut self,
        id: &'static str,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        use super::menu::{Act, Entry};
        let hide = Entry::new(
            "Hide",
            Act::new(move |this, _, cx| {
                this.change_settings(|this| this.settings.hidden_bar.push(id.to_owned()), cx)
            }),
        );
        self.open_menu(at, vec![vec![hide]], cx);
    }

    /// The items as the title bar draws them, each hiding from its right click.
    pub(super) fn bar_items(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        (self.title_items(cx).into_iter())
            .map(|(id, view)| {
                gpui::div()
                    .id(id)
                    .child(view)
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.bar_item_menu(id, ev.position, cx);
                        }),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// The parts' rows under a section of Settings, in their places (the sort keeps the install order of one place).
    pub(super) fn settings_rows(&self, section: &str) -> Vec<artoo_shell_api::settings::Rows> {
        let mut rows: Vec<_> = self
            .parts
            .iter()
            .flat_map(|p| &p.settings)
            .filter(|r| r.section == section)
            .cloned()
            .collect();
        rows.sort_by_key(|r| r.order);
        rows
    }

    /// Esc on Settings' section `section`: whether a part's rows took it (the theme editor's token, then the editor).
    pub(super) fn settings_escape(&mut self, section: &str, cx: &mut Context<Self>) -> bool {
        let hooks: Vec<_> = self
            .settings_rows(section)
            .into_iter()
            .filter_map(|r| r.escape)
            .collect();
        hooks.into_iter().any(|took| took(cx))
    }

    /// Settings is shut: what was begun in a part's rows ends (the theme being edited).
    pub(super) fn settings_closed(&mut self, cx: &mut Context<Self>) {
        let hooks: Vec<_> = self
            .parts
            .iter()
            .flat_map(|p| &p.settings)
            .filter_map(|r| r.closed.clone())
            .collect();
        for end in hooks {
            end(cx);
        }
    }

    /// The parts' actions, as this tab runs them.
    pub(super) fn part_actions(&self) -> Vec<(Box<dyn gpui::Action>, Run)> {
        self.parts
            .iter()
            .flat_map(|p| &p.actions)
            .map(|(act, run)| (act.boxed_clone(), run.clone()))
            .collect()
    }

    /// A snapshot view a part opens (`ARTOO_SNAPSHOT_VIEW`); false when no part has it.
    #[cfg(feature = "snapshot")]
    pub(super) fn open_part_snapshot(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        // `theme-edit:night` is `theme-edit:`'s, given `night`.
        let open = self
            .parts
            .iter()
            .flat_map(|p| &p.snapshots)
            .find_map(|(n, open)| {
                let arg = if n.ends_with(':') {
                    name.strip_prefix(n)?
                } else {
                    (*n == name).then_some("")?
                };
                Some((open.clone(), arg.to_owned()))
            });
        if let Some((open, arg)) = &open {
            open(arg, cx);
            cx.notify();
        }
        open.is_some()
    }
}

/// A part's menu as wide as its widest row needs, from the kit's 260 to 420: a name with a command beside it
/// (Terminal's New terminal ▾, The Design's 193) is not cut to `lo…`.
pub(super) fn menu_width(groups: &[(Option<&'static str>, Vec<MenuItem>)]) -> f32 {
    let ticks = (groups.iter().flat_map(|(_, g)| g)).any(|i| i.checked.is_some());
    let need = (groups.iter())
        .flat_map(|(_, g)| g)
        .map(|i| {
            let label = i.label.chars().count() as f32 * 7.2;
            let quiet = (i.quiet.as_ref()).map_or(0., |q| q.chars().count() as f32 * 6.6 + 16.);
            let icon = if i.icon.is_some() { 24. } else { 0. };
            let more = if i.subs.is_empty() { 0. } else { 20. };
            let note = if i.note.is_some() { 20. } else { 0. };
            let tick = if ticks { 22. } else { 0. };
            let key = i.key.chars().count() as f32 * 8.;
            label + quiet + icon + more + note + tick + key + 36.
        })
        .fold(0., f32::max);
    need.clamp(artoo_ui_kit::menu::WIDTH, 420.)
}

/// A part's menu item as the kit's entry: every part of the row it carries, its second menu too — one drawing of a
/// menu row, the kit's.
fn entry_of(item: MenuItem) -> Entry {
    let entry = match item.run {
        Some(run) => Entry::new(item.label, Act::part(run)),
        None => Entry::off(item.label),
    };
    let mut entry = entry.key(item.key);
    if let Some(on) = item.checked {
        entry = entry.checked(on);
    }
    if let Some(icon) = item.icon {
        entry = entry.lead(artoo_ui_kit::menu::Lead::Icon(
            icon,
            artoo_ui_kit::theme::muted(),
        ));
    }
    if let Some(under) = item.under {
        entry = entry.under(under);
    }
    if let Some(quiet) = item.quiet {
        entry = entry.quiet(quiet);
    }
    if let Some(on) = item.switch {
        entry = entry.switch(on);
    }
    if let Some((icon, tip)) = item.note {
        entry = entry.note(icon, tip);
    }
    if let Some((title, line)) = item.tip {
        entry = entry.tip_two(title, line);
    }
    if !item.subs.is_empty() {
        entry = entry.subs(
            (item.subs.into_iter())
                .map(|g| g.into_iter().map(entry_of).collect())
                .collect(),
        );
    }
    entry
}
