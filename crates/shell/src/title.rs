//! The title bar, the window's header and never the page's (#70; Design round 66, A1): the menu's fold, the project
//! (or the tabs, in Tabs mode), where you are, and on its right the items features put there, search, then Settings.
//! What a click does is the tab's (`TitleHost`; the contract `artoo_shell_api::title`).

use artoo_shell_api::tabs::TabInfo;
use artoo_shell_api::title::{TitleBar, TitleHost, TitleRenderer};
use artoo_ui_kit::hover::{self, Tip};
use artoo_ui_kit::monogram::{initials, monogram};
use artoo_ui_kit::{GAP, ROW_RADIUS, icons, keys, px, theme};
use gpui::{
    AnyElement, Bounds, FontWeight, MouseButton, MouseDownEvent, Pixels, ScrollWheelEvent, canvas,
    deferred, div, prelude::*,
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
    /// The pointer is over the project: ⌃ held shows its neighbours.
    static OVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Where the project is drawn: its menu drops from under it.
    static AT: std::cell::Cell<Option<Bounds<Pixels>>> = const { std::cell::Cell::new(None) };
}

/// Where the head's menus open: under its row's edge, at its left.
pub(crate) fn head_menu_at() -> Option<gpui::Point<gpui::Pixels>> {
    AT.with(std::cell::Cell::get)
        .map(|b| gpui::point(b.left(), b.bottom() + px(4.)))
}

/// The project: its mark, its name and ▾ (Design round 66). A click lists the window's projects under it (B2),
/// ⌘-clicked the folders it lives in (round 67, D2), its right click is the rail's menu; ⌃ + scroll over it steps
/// from project to project, and while ⌃ is held its neighbours show as whole rows below it, with the way said (B1).
fn project_row(
    repo: String,
    projects: Vec<TabInfo>,
    host: Rc<dyn TitleHost>,
    menu: Rc<dyn TitleHost>,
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
    let n = projects.len();
    let wheel = host.clone();
    let near = (OVER.with(std::cell::Cell::get) && keys::control() && n > 1)
        .then_some(at)
        .flatten()
        .map(|at| neighbours(&projects, at));
    div()
        .id("repo-menu")
        .relative()
        // Its right click, the rail's: name and colour, show, a window, close.
        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
            menu.project_menu(e.position, window, cx)
        })
        .flex()
        .items_center()
        // The Design's `.ws`: 30 high, the mark (18) 6 in, the name semibold. No chevron (the owner, 2026-12-19: at
        // the row's end it looked stuck there); the row lights under the pointer and while its list is open.
        .w_full()
        .gap(px(8.))
        .h(px(30.))
        .pl(px(6.))
        .pr(px(4.))
        .rounded(px(ROW_RADIUS))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(lit, |s| s.bg(theme::hover()))
        .hover(|s| s.bg(theme::hover()))
        .child(monogram(&mark, hue, 18.))
        .child(div().flex_1().min_w_0().child(repo))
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
        .on_hover(|over, window, _| {
            if OVER.with(|o| o.replace(*over)) != *over && keys::control() {
                window.refresh();
            }
        })
        .on_scroll_wheel(move |e: &ScrollWheelEvent, window, cx| {
            let Some(at) = at.filter(|_| e.modifiers.control) else {
                return;
            };
            cx.stop_propagation();
            let dy = f32::from(e.delta.pixel_delta(px(16.)).y);
            if let Some(to) = crate::rail::scroll_step(dy).and_then(|d| step(at, d, n)) {
                wheel.switch_project(to, window, cx);
            }
        })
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
        .children(near)
        .into_any_element()
}

/// The project heading the menu of spaces (Design's `.ws`: the projects not a rail nor tabs): the same row as the title
/// bar's — its mark, its name and ▾, a click listing the window's projects, ⌃ + scroll stepping through them. The menu
/// folded to its glyphs, the mark alone tops them (Design's rail: `.ri.proj`).
pub fn project_head(
    repo: String,
    projects: Vec<TabInfo>,
    host: Rc<dyn TitleHost>,
    folded: bool,
    lit: bool,
) -> AnyElement {
    if !folded {
        return project_row(repo, projects, host.clone(), host, lit);
    }
    let (at, n) = (projects.iter().position(|p| p.active), projects.len());
    let here = at.map(|ix| &projects[ix]);
    let (mark, hue) = match here {
        Some(p) => (
            initials(&p.title),
            crate::rail::project_hue(p.root.as_deref(), &p.title),
        ),
        None => (initials(&repo), crate::rail::project_hue(None, &repo)),
    };
    let (list, menu, wheel) = (host.clone(), host.clone(), host);
    div()
        .id("repo-mark")
        // Folded, the Design's: a 32 px square, the mark 20.
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .child(monogram(&mark, hue, 20.))
        .tooltip_show_delay(hover::LONG)
        .tooltip(move |_, cx| {
            cx.new(|_| hover::TipOwned(format!("{repo} · ⌃ + scroll to switch").into()))
                .into()
        })
        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
            menu.project_menu(e.position, window, cx)
        })
        .on_scroll_wheel(move |e: &ScrollWheelEvent, window, cx| {
            let Some(at) = at.filter(|_| e.modifiers.control) else {
                return;
            };
            cx.stop_propagation();
            let dy = f32::from(e.delta.pixel_delta(px(16.)).y);
            if let Some(to) = crate::rail::scroll_step(dy).and_then(|d| step(at, d, n)) {
                wheel.switch_project(to, window, cx);
            }
        })
        .on_click(move |e, window, cx| list.project_list(e.position(), window, cx))
        .into_any_element()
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

/// Project `at` of `n` stepped `d` by ⌃ + scroll: a reel past three (The Design's, mobile-shell over the first), the
/// last's next the first again; two step to each other and stop.
fn step(at: usize, d: isize, n: usize) -> Option<usize> {
    match n {
        0..=2 => at.checked_add_signed(d).filter(|&to| to < n),
        _ => Some((at as isize + d).rem_euclid(n as isize) as usize),
    }
}

/// ⌃ held over the project (Design round 66 B1): the one before it, itself and the one after as whole rows — mark,
/// name, the way ⌃ + scroll goes to it — under the title bar, and the way said beside them.
fn neighbours(projects: &[TabInfo], at: usize) -> impl IntoElement + use<> {
    // The Design's: the head's own row stays where it is, lit, its neighbours 26 above and below it in one card; the
    // tip beside the head.
    const ROW: f32 = 26.;
    const HEAD: f32 = 30.;
    let n = projects.len();
    let rows: Vec<(usize, &'static str)> = [
        step(at, -1, n)
            .filter(|&ix| ix != at)
            .map(|ix| (ix, "arrow-up")),
        Some((at, "")),
        step(at, 1, n)
            .filter(|&ix| ix != at)
            .map(|ix| (ix, "arrow-down")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let lit = rows.iter().position(|(ix, _)| *ix == at).unwrap_or(0);
    let panel = div()
        .absolute()
        .left(px(-4.))
        .top(px(HEAD / 2. - 4. - lit as f32 * ROW - ROW / 2.))
        .w(px(218.))
        .p(px(4.))
        .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::floating())
        .shadow_lg()
        .children(rows.into_iter().map(|(ix, way)| {
            let p = &projects[ix];
            div()
                .h(px(ROW))
                .pl(px(6.))
                .pr(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(ROW_RADIUS))
                .when(ix == at, |s| {
                    s.bg(theme::selected())
                        .text_color(theme::text())
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(ix != at, |s| {
                    s.text_color(theme::muted()).font_weight(FontWeight::MEDIUM)
                })
                .child(monogram(
                    &initials(&p.title),
                    crate::rail::project_hue(p.root.as_deref(), &p.title),
                    18.,
                ))
                .child(hover::cut(("near", ix), p.title.clone()).flex_1())
                .children(
                    (!way.is_empty())
                        .then(|| icons::icon(way).size(px(12.)).text_color(theme::faint())),
                )
        }));
    // A tooltip's box, the kit's (Design round 67, 85), beside the head.
    let said = div()
        .absolute()
        .left(px(221.))
        .top_0()
        .h(px(HEAD))
        .flex()
        .items_center()
        .child(
            artoo_ui_kit::components::tooltip_box()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_color(theme::secondary())
                .font_weight(FontWeight::NORMAL)
                .whitespace_nowrap()
                .child(keys::cap_one("⌃"))
                .child("+ scroll to switch"),
        );
    deferred(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(panel)
            .child(said),
    )
    .with_priority(2)
}

/// The window's header (Design round 66, A1): the menu's fold and the project, where you are — the page's path, starting
/// over the page's panel —, then the fetch and the refresh status, and search at its end; Settings is the menu's last
/// row (round 67). With Settings open it says where you are and nothing else (A4).
fn title_bar(bar: TitleBar, host: Rc<dyn TitleHost>) -> impl IntoElement {
    let tabbed = bar.tabs.is_some();
    let controls = !bar.settings;
    let (fold, menu, projects, search) = (host.clone(), host.clone(), host.clone(), host.clone());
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
        // Over the stripe's column nothing: the header ends 4 inside the page's end (The Design's, the owner,
        // 2026-12-19).
        .pr(px(if bar.stripe && controls {
            crate::tools::STRIPE + 4.
        } else {
            GAP
        }))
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
                        // Design's header has no fold: ⌘B folds the menu, the project heading it (`project_head`)
                        // when neither a rail nor tabs show the projects.
                        .children(
                            (controls && bar.open && (bar.project.is_some() || tabbed)).then(
                                || {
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
                                },
                            ),
                        ),
                )
                .children(bar.tabs.filter(|_| controls))
                .children(
                    (bar.project.filter(|_| controls))
                        .map(|repo| project_row(repo, bar.projects, projects, menu, false)),
                ),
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
                            .relative()
                            .children(keys::field_cap("⌘K"))
                            .on_click(move |_, window, cx| host.search(window, cx))
                    })),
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

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn three_projects_are_a_reel_two_are_not() {
        assert_eq!(step(0, -1, 3), Some(2));
        assert_eq!(step(2, 1, 3), Some(0));
        assert_eq!(step(1, 1, 3), Some(2));
        assert_eq!(step(0, -1, 2), None);
        assert_eq!(step(1, 1, 2), None);
        assert_eq!(step(0, 1, 2), Some(1));
        assert_eq!(step(0, 1, 1), None);
    }
}
