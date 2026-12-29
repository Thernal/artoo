//! The title bar, the window's header and never the page's (#70; Design round 66, A1): where you are, and on its right
//! the items features put there, search, then Settings; and the project heading the menu.
//! What a click does is the tab's (`TitleHost`; the contract `artoo_shell_api::title`).

use artoo_shell_api::tabs::TabInfo;
use artoo_shell_api::title::{TitleBar, TitleHost, TitleRenderer};
use artoo_ui_kit::hover::{self, CutInTip, Tip};
use artoo_ui_kit::monogram::{initials, monogram};
use artoo_ui_kit::{GAP, ROW_RADIUS, icons, keys, motion, px, theme};
use gpui::{
    AnyElement, Bounds, FontWeight, MouseButton, MouseDownEvent, Pixels, SharedString, canvas, div,
    prelude::*,
};
use std::rc::Rc;

/// The title bar's height.
const TITLE_BAR: f32 = 40.;

/// The title bar's renderer, installed by `install`.
pub(crate) struct Renderer;

impl TitleRenderer for Renderer {
    fn render(&self, bar: TitleBar, host: Rc<dyn TitleHost>) -> AnyElement {
        title_bar(bar, host).into_any_element()
    }
}

thread_local! {
    /// Where the project is drawn: its menu drops from under it.
    static AT: std::cell::Cell<Option<Bounds<Pixels>>> = const { std::cell::Cell::new(None) };
    /// Where ⌘K's field, or its icon, is drawn.
    static SEARCH: std::cell::Cell<Option<Bounds<Pixels>>> = const { std::cell::Cell::new(None) };
}

/// ⌘K's field in the title bar as last drawn, or its icon where the bar is narrow.
pub(crate) fn search_bounds() -> Option<Bounds<Pixels>> {
    SEARCH.get()
}

/// Laid over ⌘K's field: keeps where it is.
fn search_here() -> impl IntoElement {
    canvas(|b, _, _| SEARCH.set(Some(b)), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

/// Where the head's menus open: under its row's edge, at its left.
pub(crate) fn head_menu_at() -> Option<gpui::Point<gpui::Pixels>> {
    AT.with(std::cell::Cell::get)
        .map(|b| gpui::point(b.left(), b.bottom() + px(4.)))
}

/// The project: its mark, its name and ▾ (Design round 66). A click lists the window's projects under it (B2),
/// ⌘-clicked the folders it lives in (round 67, D2), its right click is the rail's menu.
#[allow(clippy::too_many_arguments)]
fn project_row(
    repo: String,
    projects: Vec<TabInfo>,
    host: Rc<dyn TitleHost>,
    menu: Rc<dyn TitleHost>,
    folded: bool,
    moving: bool,
    lit: bool,
) -> gpui::AnyElement {
    let at = projects.iter().position(|p| p.active);
    let here = at.map(|ix| &projects[ix]);
    // The welcome alone in its window, no project yet: Artoo's mark and name, as a project heads it (The Design's 224).
    if here.is_none_or(|p| p.root.is_none()) && projects.len() <= 1 {
        return div()
            .id("repo-menu")
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(30.))
            .pl(px(6.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(artoo_mark(20.))
            .child(repo)
            .into_any_element();
    }
    let (mark, hue) = match here {
        Some(p) => (
            initials(&p.title),
            crate::rail::project_hue(p.root.as_deref(), &p.title),
        ),
        None => (initials(&repo), crate::rail::project_hue(None, &repo)),
    };
    // Folded, its name goes and its mark stays where it is: ⌘B moves nothing in the head (the owner, 2026-12-22).
    let name = (!folded || moving).then(|| {
        motion::toward(
            div()
                .flex_1()
                .min_w_0()
                .map(|d| match moving {
                    true => d.overflow_hidden().whitespace_nowrap(), // clip: the moving edge
                    false => d.cut_in_tip(),
                })
                .child(repo.clone()),
            "repo-name",
            !folded,
            moving,
            motion::FAST,
            |name, v| name.opacity(v),
        )
    });
    div()
        .id("repo-menu")
        .relative()
        // Its right click, the rail's: name and colour, show, a window, close.
        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
            menu.project_menu(e.position, window, cx)
        })
        .flex()
        .items_center()
        // The Design's `.ws`, a folded row's height and its mark (24) 4 in, the name semibold, folded or open. No chevron
        // (the owner, 2026-12-19: at the row's end it looked stuck there); the row lights under the pointer and while
        // its list is open.
        .w_full()
        .gap(px(8.))
        .h(px(32.))
        .pl(px(4.))
        .pr(px(4.))
        .rounded(px(ROW_RADIUS))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(lit, |s| s.bg(theme::hover()))
        .hover(|s| s.bg(theme::hover()))
        .child(monogram(&mark, hue, 24.))
        .children(name)
        .when(folded, |s| {
            let tip: SharedString = repo.clone().into();
            s.tooltip_show_delay(hover::LONG)
                .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
        })
        .child(
            // At the row's own corner, not after its padding: the list opens under the row's edge (The Design's 10).
            canvas(
                |bounds, _, _| AT.with(|a| a.set(Some(bounds))),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        // Open a repository (⌘T) is the list's Add a project…, the projects filtered as you type (the developer,
        // 2026-10-23: its old menu took no typing). ⌘-clicked, the folders it lives in (Design round 67, D2).
        .on_click(move |e, window, cx| {
            // Either under the row's edge, as The Design opens both (its `.wsmenu`).
            let under = head_menu_at().unwrap_or(e.position());
            if e.modifiers().platform {
                return host.folders(under, window, cx);
            }
            host.project_list(under, window, cx)
        })
        .into_any_element()
}

/// The project heading the menu of spaces (Design's `.ws`): its mark and its name, a click listing the window's projects.
/// The menu folded to its glyphs, the same row with its mark alone (Design's rail:
/// `.ri.proj`), where it stood.
pub fn project_head(
    repo: String,
    projects: Vec<TabInfo>,
    host: Rc<dyn TitleHost>,
    folded: bool,
    moving: bool,
    lit: bool,
) -> AnyElement {
    project_row(repo, projects, host.clone(), host, folded, moving, lit)
}

/// Artoo's mark, `size` square: the accent's tile darkening downwards, the compare glyph on it.
pub(crate) fn artoo_mark(size: f32) -> gpui::Div {
    use gpui::{linear_color_stop as stop, linear_gradient};
    let top = theme::accent();
    let bottom = gpui::Rgba {
        r: top.r * 0.72,
        g: top.g * 0.72,
        b: top.b * 0.8,
        a: 1.,
    };
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size / 4.))
        .bg(linear_gradient(180., stop(top, 0.), stop(bottom, 1.)))
        .child(
            icons::icon("git-compare")
                .size(px(size * 0.6))
                .text_color(theme::on_accent()),
        )
}

/// The window's header (Design round 66, A1): the menu's fold and the project, where you are — the page's path, starting
/// over the page's panel —, then the fetch and the refresh status, and search at its end; Settings is the menu's last
/// row (round 67). With Settings open it says where you are and nothing else (A4).
fn title_bar(bar: TitleBar, host: Rc<dyn TitleHost>) -> impl IntoElement {
    let controls = !bar.settings;
    let search = host.clone();
    let inset = artoo_core::platform::TITLEBAR_INSET;
    // The path brings its own room, from the inset to the page's left line (the tab's, moving with the menu).
    let left_at = (bar.path_at - inset).max(0.);
    div()
        .h(px(TITLE_BAR))
        .flex_none()
        .flex()
        .items_center()
        // Over the stripe's column nothing: the header ends 4 inside the page's end (The Design's, the owner,
        // 2026-12-19).
        .pr(px(if bar.stripe && controls {
            crate::tools::STRIPE + 4.
        } else {
            GAP
        }))
        // Round the window's buttons: empty, a double click zooms here too.
        .child(
            div()
                .id("title-inset")
                .flex_none()
                .h_full()
                .w(px(inset))
                .on_click(zoom),
        )
        .child(
            // Where you are, then the empty part of the bar: a double click zooms the window, as in other apps. The
            // path gives way before search's icon, its folders folding into `…`.
            div()
                .id("title-bar")
                .flex_1()
                .min_w(px(match bar.path.is_some() {
                    true => left_at + 120.,
                    false => 0.,
                }))
                .overflow_hidden()
                .h_full()
                .flex()
                .items_center()
                .on_click(zoom)
                .children(bar.path),
        )
        // The right end: its items give way (the fetch status cut, #186), then search's field; the gear never does.
        .when(controls, |s| {
            s.child(
                div()
                    .ml_3()
                    .flex_shrink(1.)
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_3()
                    .child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_3()
                            .children(bar.items),
                    )
                    // Narrow, search is its icon (#80).
                    .children((bar.open && bar.compact).then(|| {
                        icon_button("title-search-icon", "search", "Search or run an action  ⌘K")
                            .flex_none()
                            .relative()
                            .child(search_here())
                            .on_click(move |_, window, cx| search.search(window, cx))
                    }))
                    .children((bar.open && !bar.compact).then(|| {
                        div()
                            .id("title-search")
                            .flex_shrink(1.)
                            .min_w(px(40.))
                            .w(px(280.))
                            .h(px(artoo_ui_kit::height::ROW))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(10.))
                            .overflow_hidden()
                            .rounded(px(ROW_RADIUS))
                            .border_1()
                            .border_color(theme::island_border())
                            .bg(theme::panel())
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .cursor_pointer()
                            .hover(|s| s.border_color(theme::border()))
                            .child(
                                icons::icon("search")
                                    .size(px(14.))
                                    .text_color(theme::faint()),
                            )
                            .child(hover::cut("search-hint", "Search or run an action").flex_1())
                            .relative()
                            .child(search_here())
                            .children(keys::field_cap("⌘K"))
                            .on_click(move |_, window, cx| host.search(window, cx))
                    })),
            )
        })
}

/// A double click on the bar's empty part: the window zooms, as in other apps.
fn zoom(event: &gpui::ClickEvent, window: &mut gpui::Window, _: &mut gpui::App) {
    if event.click_count() == 2 {
        window.titlebar_double_click();
    }
}

/// A square icon button for the title bar; the tooltip names it and its shortcut.
fn icon_button(
    id: &'static str,
    icon: &'static str,
    tip: &'static str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ROW_RADIUS))
        .group(id)
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        // An svg takes its colour from itself, not from its parent.
        .child(
            icons::icon(icon)
                .text_color(theme::muted())
                .group_hover(id, |s| s.text_color(theme::text())),
        )
        .tooltip_show_delay(hover::LONG)
        .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
}
