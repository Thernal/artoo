//! The title bar, the window's header and never the page's (#70; Design round 66, A1): the menu's fold, the project
//! (or the tabs, in Tabs mode), where you are, and on its right the items features put there, search, then Settings.
//! What a click does is the tab's (`TitleHost`; the contract `artoo_shell_api::title`).

use artoo_shell_api::title::{TitleBar, TitleHost, TitleRenderer};
use artoo_ui_kit::hover::{self, Tip};
use artoo_ui_kit::{GAP, ROW_RADIUS, icons, keys, px, theme};
use gpui::{AnyElement, FontWeight, MouseButton, MouseDownEvent, div, prelude::*};
use std::rc::Rc;

/// The title bar's height.
const TITLE_BAR: f32 = 38.;

/// The title bar's renderer, installed by `install`.
pub(crate) struct Renderer;

impl TitleRenderer for Renderer {
    fn render(&self, bar: TitleBar, host: Rc<dyn TitleHost>) -> AnyElement {
        title_bar(bar, host).into_any_element()
    }
}

/// The window's header (Design round 66, A1): the menu's fold and the project, where you are — the page's path, starting
/// over the page's panel —, then the fetch and the refresh status, search and Settings at its end. With Settings open
/// it says where you are and nothing else (A4).
fn title_bar(bar: TitleBar, host: Rc<dyn TitleHost>) -> impl IntoElement {
    let tabbed = bar.tabs.is_some();
    let controls = !bar.settings;
    let (fold, menu, projects, search, settings) = (
        host.clone(),
        host.clone(),
        host.clone(),
        host.clone(),
        host.clone(),
    );
    let inset = artoo_core::platform::TITLEBAR_INSET;
    // The path starts over the page's panel when the left has room for it: the fold and the project as wide as the
    // menu under them, less the gap after them.
    let left_at = (bar.path_at - inset - 12.).max(0.);
    div()
        .h(px(TITLE_BAR))
        .flex_none()
        .flex()
        .items_center()
        .gap_3()
        .pl(px(inset))
        .pr(px(GAP))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_3()
                .when(controls && bar.path.is_some(), |s| s.min_w(px(left_at)))
                .child(
                    div()
                        .flex()
                        .gap(px(2.))
                        .children((controls && bar.open).then(|| {
                            // What a click does, its tooltip's words and the hint's after it (#193).
                            let folding = if bar.folded {
                                "Expand the menu"
                            } else {
                                "Collapse the menu"
                            };
                            nav_button(
                                "fold-places",
                                "sidebar",
                                format!("{folding}  ⌘B").into(),
                                true,
                            )
                            .on_click(move |_, window, cx| {
                                fold.fold(window, cx);
                                keys::teach(folding, "⌘B", window, cx)
                            })
                            .relative()
                            .children(keys::held_cap("⌘B"))
                        })),
                )
                .children(bar.tabs.filter(|_| controls))
                .children(bar.project.filter(|_| controls).map(|repo| {
                    // The repository is a menu: open, refresh and the recent repositories.
                    div()
                        .id("repo-menu")
                        // Its right click, the rail's: name and colour, show, a window, close.
                        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
                            menu.project_menu(e.position, window, cx)
                        })
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(px(artoo_ui_kit::height::ROW))
                        .px_2()
                        .rounded(px(ROW_RADIUS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::hover()))
                        .child(repo)
                        .child(icons::icon("chevron").text_color(theme::muted()))
                        // Open a repository (⌘T): the projects filtered as you type, a path, Browse
                        // (the developer, 2026-10-23: its old menu took no typing). ⌘-clicked, the folders it lives
                        // in (Design round 67, D2).
                        .on_click(move |e, window, cx| match e.modifiers().platform {
                            true => projects.folders(e.position(), window, cx),
                            false => projects.projects(window, cx),
                        })
                })),
        )
        .child(
            // Where you are, then the empty part of the bar: a double click zooms the window, as in other apps. The
            // path gives way before search's icon, its folders folding into `…`.
            div()
                .id("title-bar")
                .flex_1()
                .min_w(px(if bar.path.is_some() { 120. } else { 0. }))
                .overflow_hidden()
                .h_full()
                .flex()
                .items_center()
                .on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
                .children(bar.path),
        )
        // The right end: its items give way (the fetch status cut, #186), then search's field; the gear never does.
        .when(controls, |s| {
            s.child(
                div()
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
                            .on_click(move |_, window, cx| search.search(window, cx))
                    }))
                    .children((bar.open && !bar.compact).then(|| {
                        div()
                            .id("title-search")
                            .flex_shrink(1.)
                            .min_w(px(40.))
                            .w(px(if tabbed { 220. } else { 280. }))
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
                            .child(keys::caps("⌘K", keys::On::Plain))
                            .on_click(move |_, window, cx| host.search(window, cx))
                    }))
                    .child(
                        icon_button("settings-open", "settings", "Settings  ⌘,")
                            .flex_none()
                            .relative()
                            .children(keys::held_cap("⌘,"))
                            .on_click(move |_, window, cx| settings.settings(window, cx)),
                    ),
            )
        })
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

/// Back / forward: dim when there is nowhere to go (the handlers check again).
fn nav_button(
    id: &'static str,
    icon: &'static str,
    tip: gpui::SharedString,
    enabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let button = div()
        .id(id)
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ROW_RADIUS))
        .group(id)
        .child(
            icons::icon(icon)
                .text_color(if enabled {
                    theme::muted()
                } else {
                    theme::faint()
                })
                .when(enabled, |s| {
                    s.group_hover(id, |s| s.text_color(theme::text()))
                }),
        );
    if enabled {
        button
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .tooltip_show_delay(hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
    } else {
        button.opacity(0.45)
    }
}
