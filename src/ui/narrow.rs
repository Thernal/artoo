//! Narrow windows (#80): the diff's room comes first, and what folds comes back from the edge it
//! went into, never in the content. Under 1280 px the menu folds to icons (◧ and ⌘B still open
//! it). A diff under 700 px is unified, whatever the window (#186). Under 1100 the side panel
//! folds into the same left column — this
//! page's panels as icons under a line, a click or ⌃3 opening it as a drawer over the content,
//! docked again when there is room — a list's preview goes, the bar's path is the id,
//! secondary actions keep their icon and search its icon. The steps measure the diff too (#195), from the pages' area
//! as it was drawn: when it would keep
//! under 480 px the side panel folds first, and still under 480 a tool window floats over the diff; a drawer and a
//! floating tool window are never open together. The steps are the
//! design's pixels, so at a larger interface size they come sooner (#24): at 115 % the menu folds
//! under 1472.

use super::hover::CutInTip;
use super::zones::Zone;
use super::{Workspace, icons, keys, px, theme};
use gpui::{AnyElement, ClickEvent, Context, SharedString, Window, div, prelude::*};

impl Workspace {
    /// The window's width in the design's pixels: what the steps are measured against.
    pub(super) fn design_width(&self) -> f32 {
        self.win_width / super::ui_zoom()
    }

    /// The window has crossed a step: what it folded comes back as it was.
    pub(super) fn follow_width(&mut self) {
        self.narrowed.follow(self.design_width());
    }

    /// Under 1280 px: the menu folds, unless opened here.
    pub(super) fn menu_narrow(&self) -> bool {
        self.design_width() < MENU
    }

    /// Under 1100 px: the side panel in the menu's column, a list without its preview, the bar's
    /// path as the id, its secondary actions and search as icons.
    pub(super) fn compact(&self) -> bool {
        self.design_width() < SIDE
    }

    /// The menu folded to icons: the setting, or under 1280 px folded unless opened here.
    pub(super) fn menu_folded(&self) -> bool {
        self.narrowed
            .menu_folded(self.design_width(), self.fold_places())
    }

    /// The menu's setting, folded or open: one for every tab, so a project switched to keeps what ⌘B chose (the
    /// owner, 2026-12-22); this tab's `layout.txt` as read gives the first.
    pub(super) fn fold_places(&self) -> bool {
        FOLD.with(|f| f.get().0).unwrap_or(self.layout.fold_places)
    }

    /// The menu about to fold or open, from `was` folded: the pages' area it will leave is aimed at at once, so what
    /// folds for room (the side panel) moves with it from the start, straight to where it ends (the owner,
    /// 2026-12-22: no going and coming back).
    pub(super) fn aim_pages(&mut self, was: bool) {
        let now = self.menu_folded();
        let measured = self.pages_width.get();
        if now == was || measured <= 0. {
            return;
        }
        let width = |folded: bool| if folded { MENU_ICONS } else { self.layout.menu };
        let base = self
            .pages_aim
            .filter(|_| self.motion.recent("places-fold"))
            .unwrap_or(measured);
        self.pages_aim = Some(base + width(was) - width(now));
    }

    /// The menu's setting changed, for every tab: kept in `layout.txt`.
    pub(super) fn set_fold_places(&mut self, on: bool) {
        FOLD.with(|f| f.set((Some(on), f.get().1)));
        self.layout.fold_places = on;
        self.save_layout();
    }

    /// The pointer on the folded menu's glyphs (`rail`) or on the menu it opened over the page: it opens after a
    /// short rest (`PEEK_WAIT`) and folds once the pointer has left both (Design round 67, B2).
    pub(super) fn peek_hover(&mut self, rail: bool, over: bool, cx: &mut Context<Self>) {
        match rail {
            true => self.peek.rail = over,
            false => self.peek.panel = over,
        }
        let on = self.peek.rail || self.peek.panel;
        // A menu opened from it (the project's, a row's) covers the pointer: the peek stays under it, and goes once the
        // menu closes with the pointer elsewhere (the owner, 2026-12-22: the project list closed it).
        if !on && self.peek.open && self.ctx_menu.read(cx).is_open() {
            self.peek.held = true;
            return;
        }
        if !on {
            self.peek.wait = None;
            if self.peek.open {
                self.peek.open = false;
                self.mark_motion("peek", cx);
                cx.notify();
            }
            return;
        }
        if self.peek.open || self.peek.wait.is_some() {
            return;
        }
        self.peek.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PEEK_WAIT).await;
            this.update(cx, |this, cx| {
                this.peek.wait = None;
                if this.peek.rail || this.peek.panel {
                    this.peek.open = true;
                    this.mark_motion("peek", cx);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// The pointer on the folded menu's glyphs or off them. The menu it opened lies over them and takes the pointer
    /// for itself: under that one it is not gone.
    pub(super) fn rail_hover(&mut self, over: bool, window: &Window, cx: &mut Context<Self>) {
        if !over
            && self.peek.open
            && (self.peek.bounds.get()).is_some_and(|b| b.contains(&window.mouse_position()))
        {
            self.peek.panel = true;
        }
        self.peek_hover(true, over, cx);
    }

    /// The menu that held the peek open closed: it stays only while the pointer is on it.
    pub(super) fn peek_menu_closed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.peek.held = false;
        let over = (self.peek.bounds.get()).is_some_and(|b| b.contains(&window.mouse_position()));
        self.peek.panel = over;
        self.peek.rail = false;
        self.peek_hover(false, over, cx);
    }

    /// ◧ and ⌘B: the menu to icons and back — kept in `layout.txt`, or for while the window is
    /// narrow.
    pub(super) fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        // Its names fade while it folds or unfolds; its icons stay put (#56, 2).
        let was = self.menu_folded();
        // A peek open goes with it: the menu folds or opens in its column.
        self.peek = Default::default();
        if self.menu_narrow() {
            self.narrowed.fold_menu(!was);
        } else {
            self.set_fold_places(!self.fold_places());
        }
        self.aim_pages(was);
        self.mark_motion("places-fold", cx);
        cx.notify();
    }

    /// The diff's width in the design's pixels, with the side panel beside it or not and the tool window docked or not:
    /// the pages' area as last drawn (#195) — what the rail, the menu, the stripe and the gaps leave, zen's included —
    /// less the side panel's and the tool window's widths with their handles. Before the area is drawn, the window
    /// less what the frame is known to take.
    pub(super) fn diff_room(&self, side: bool, tool: bool) -> f32 {
        let handle = artoo_shell_api::frame::handle_width;
        let side = if side {
            self.layout.sidebar + handle(super::Split::Sidebar)
        } else {
            0.
        };
        let tool = if tool && self.right_tool().is_some() {
            self.layout.tool_width + handle(super::Split::Tool)
        } else {
            0.
        };
        // While the menu moves, the area it will leave, not the one it leaves at this frame.
        let aim = self.pages_aim.filter(|_| self.motion.recent("places-fold"));
        let pages = match aim.unwrap_or(self.pages_width.get()) {
            measured if measured > 0. => measured,
            _ => {
                let menu = if self.menu_folded() {
                    MENU_ICONS
                } else {
                    self.layout.menu
                };
                self.design_width() - FRAME - menu + 2. * handle(super::Split::Tool)
            }
        };
        pages - side - tool
    }

    /// The side panel folded into the menu's column: the window under 1 100 px, or the diff under 480 px with it
    /// beside (#195) — it folds before the tool window floats.
    pub(super) fn side_folded(&self) -> bool {
        self.compact() || (self.side_on() && self.diff_room(true, true) < ROOM)
    }

    /// The side panel docked beside the page: shown, and room for it.
    pub(super) fn side_docked(&self) -> bool {
        self.side_on() && !self.side_folded()
    }

    /// The side panel as a drawer over the content: folded, and it opened.
    pub(super) fn side_drawer(&self) -> bool {
        self.side_folded() && self.narrowed.drawer
    }

    /// A panel's icon or ⌃3: the drawer opens with the keyboard in `zone`; again, it closes. A
    /// floating tool window goes, as the two are never open together.
    pub(super) fn toggle_drawer(&mut self, zone: Option<Zone>, cx: &mut Context<Self>) {
        let open = !self.narrowed.drawer;
        self.narrowed.drawer = open;
        if open {
            if self.tool_floats() && self.right_tool().is_some() {
                self.set_tool(None, cx);
            }
            if let Some(zone) = zone {
                self.turn_to(zone, cx);
                self.set_zone(zone, cx);
            }
        }
        self.mark_motion("drawer", cx);
        cx.notify();
    }

    /// ⌃2 ⌃3: the keyboard to a section of the side panel; while it is folded, its drawer opens
    /// there, or closes when it is open.
    pub(super) fn focus_panel(&mut self, zone: Zone, cx: &mut Context<Self>) {
        if self.side_folded() && !self.side_icons(cx).is_empty() {
            return self.toggle_drawer(Some(zone), cx);
        }
        self.turn_to(zone, cx);
        self.set_zone(zone, cx)
    }

    /// A comparison's page on the tab that holds `zone`'s list, asked for by its key or its icon.
    fn turn_to(&mut self, zone: Zone, cx: &mut Context<Self>) {
        let changes = zone == Zone::Files;
        if (changes || zone == Zone::Commits) && self.compare_tab(cx) == Some(!changes) {
            self.turn_compare(changes, cx);
        }
    }

    /// The drawer closes: esc, or what was picked in it is on screen.
    pub(super) fn close_drawer(&mut self, cx: &mut Context<Self>) {
        if self.narrowed.drawer {
            self.narrowed.drawer = false;
            self.mark_motion("drawer", cx);
            cx.notify();
        }
    }

    /// Under the spaces, below a line: this page's panels, while they are not beside the page —
    /// the window too narrow for the side panel (a click opens it as a drawer), or the panel hidden
    /// with ⌘J (a click brings it back), so a hidden panel is not lost (the developer,
    /// 2026-10-23). `named` in the open menu, a folded one a hover opened too; icons alone in the folded one.
    pub(super) fn render_panel_icons(
        &self,
        named: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let narrow = self.side_folded();
        if !narrow && self.side_on() {
            return None;
        }
        let panels = self.side_icons(cx);
        if panels.is_empty() {
            return None;
        }
        let on = self.side_drawer();
        let rows = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
                div()
                    .flex_none()
                    .h(px(1.))
                    .mx(px(8.))
                    .my(px(8.))
                    .bg(theme::island_border()),
            )
            .children(panels.into_iter().map(|(icon, name, zone)| {
                let tip: SharedString = if narrow {
                    format!("{name}  ⌃3").into()
                } else {
                    format!("{name} — hidden  ⌘J").into()
                };
                div()
                    .id(SharedString::from(format!("panel-{name}")))
                    .h(px(28.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(11.5))
                    // Where a space's icon sits, folded or open.
                    .pl(px(7.5))
                    .pr(px(8.))
                    .rounded(px(super::ROW_RADIUS))
                    .cursor_pointer()
                    .text_color(theme::muted())
                    .when(on, |s| s.bg(theme::selected()).text_color(theme::text()))
                    .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
                    .child(icons::icon(icon).size(px(17.)).text_color(if on {
                        theme::text()
                    } else {
                        theme::muted()
                    }))
                    .when(named, |s| {
                        s.child(div().flex_1().min_w_0().cut_in_tip().child(name))
                            .when(!narrow, |s| s.child(keys::caps("⌘J", keys::On::Plain)))
                    })
                    .tooltip_show_delay(super::hover::LONG)
                    .tooltip(move |_, cx| cx.new(|_| super::TipOwned(tip.clone())).into())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if narrow {
                            this.toggle_drawer(zone, cx)
                        } else {
                            this.show_side(zone, cx)
                        }
                    }))
                    .into_any_element()
            }));
        // Hidden a moment ago, they fade in as the panel slides away.
        Some(if self.motion.recent("side") {
            super::motion::appear(rows, "panel-icons", super::motion::BASE, |rows, v| {
                rows.opacity(v)
            })
            .into_any_element()
        } else {
            rows.into_any_element()
        })
    }

    /// The side panel hidden with ⌘J comes back, the keyboard in `zone`.
    fn show_side(&mut self, zone: Option<Zone>, cx: &mut Context<Self>) {
        self.set_side(true);
        self.save_layout();
        self.mark_motion("side", cx);
        if let Some(zone) = zone {
            self.set_zone(zone, cx);
        }
        cx.notify();
    }

    /// The side panel brought on screen for a key into one of its lists, as ⌃2 ⌃3 do: back beside the page when
    /// ⌘J hid it, the drawer when the window has no room for it; nothing while it is on screen.
    pub(super) fn bring_side(&mut self, cx: &mut Context<Self>) {
        if !self.side_on() && !self.side_folded() {
            self.show_side(None, cx);
        }
        if self.side_folded() && !self.narrowed.drawer {
            self.toggle_drawer(None, cx);
        }
    }

    /// The side panel on screen: docked, or as the drawer.
    pub(super) fn side_open(&self) -> bool {
        self.side_docked() || self.side_drawer()
    }

    /// The side panel as a drawer: over the content's left edge at its width, on the window's ground as it is docked
    /// (a panel drawn without islands of its own, a plugin's, is not read through), with a shadow; it fades in.
    pub(super) fn drawer(&self, panel: impl IntoElement) -> AnyElement {
        super::motion::appear(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(px(self.layout.sidebar))
                .flex()
                .occlude()
                .bg(theme::panel())
                .border_r_1()
                .border_color(theme::island_border())
                .shadow_lg()
                .child(panel),
            "drawer",
            super::motion::FAST,
            |drawer, v| drawer.opacity(v),
        )
        .into_any_element()
    }
}

/// Under it the menu folds and the diff is unified.
pub const MENU: f32 = 1280.;
/// Under it the side panel folds into the menu's column, and the page is compact.
pub const SIDE: f32 = 1100.;
/// The least the diff keeps: under it the side panel folds, then the tool window floats (#195).
pub const ROOM: f32 = 480.;
/// The menu folded to icons.
pub(super) const MENU_ICONS: f32 = 44.;
/// What the frame takes besides the menu, the side panel and the tool window — the rail, the stripe, the gaps and the
/// two handles: at 1 100 px a 300 px side panel and a 320 px tool window left the diff 305 px, the menu folded. Only
/// until the pages' area is first drawn and measured.
const FRAME: f32 = 123.;

/// The menu folded in a window `width` px wide: as `set` from 1280 px, else folded unless
/// `chosen` there.
fn menu_fold(width: f32, set: bool, chosen: Option<bool>) -> bool {
    if width < MENU {
        chosen.unwrap_or(true)
    } else {
        set
    }
}

/// The folded menu opened whole over the page while the pointer is on it (Design round 67, B2), when a hover on it
/// does that (`Layout::peek_menu`): on its glyphs (`rail`) or on the menu it opened (`panel`).
#[derive(Default)]
pub struct Peek {
    rail: bool,
    panel: bool,
    pub open: bool,
    wait: Option<gpui::Task<()>>,
    /// Held open by a menu opened from it.
    held: bool,
    /// Where it was last drawn, to tell once its menu closes whether the pointer is on it.
    pub bounds: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
}

impl Peek {
    pub fn held(&self) -> bool {
        self.held
    }
}

/// How long the pointer rests on the folded menu before it opens: crossing it opens nothing, and a pointer meant for it
/// is not kept waiting (the owner, 2026-12-22: 250 felt late).
const PEEK_WAIT: std::time::Duration = std::time::Duration::from_millis(120);

thread_local! {
    /// The menu's fold, the same in every tab: the setting once a tab has changed it (`layout.txt` keeps it), and the
    /// one chosen while the window is narrow, for the session (the owner, 2026-12-22: a project switched to keeps it).
    static FOLD: std::cell::Cell<(Option<bool>, Option<bool>)> = const { std::cell::Cell::new((None, None)) };
}

/// What a narrow window keeps for the session: whether the side panel is open as a drawer; the menu's fold chosen
/// while it is narrow is every tab's (`FOLD`).
#[derive(Default)]
pub struct Narrowed {
    pub drawer: bool,
}

impl Narrowed {
    /// The window, `width` design pixels wide, has crossed a step: what it folded comes back as it was.
    pub fn follow(&mut self, width: f32) {
        if width >= MENU {
            FOLD.with(|f| f.set((f.get().0, None)));
        }
        if width >= SIDE {
            self.drawer = false;
        }
    }

    /// The menu folded to icons in a window `width` wide: `set` (the setting), or under 1280 px folded unless
    /// opened there.
    pub fn menu_folded(&self, width: f32, set: bool) -> bool {
        menu_fold(width, set, FOLD.with(|f| f.get().1))
    }

    /// The menu folded (or opened) while the window is narrow, in every tab.
    pub fn fold_menu(&mut self, folded: bool) {
        FOLD.with(|f| f.set((f.get().0, Some(folded))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_folds_under_1280_unless_opened_there() {
        // Wide: the setting.
        assert!(!menu_fold(1480., false, None));
        assert!(menu_fold(1480., true, Some(false)));
        // Narrow: folded, whatever the setting, until ◧ or ⌘B opens it there.
        assert!(menu_fold(1200., false, None));
        assert!(!menu_fold(1200., true, Some(false)));
        assert!(!menu_fold(MENU, false, None));
    }
}
