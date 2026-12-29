//! The right edge (Design `design/shell/`, #49) drawn: an icon stripe that opens one tool window at a time beside the
//! page, and the window's frame — a title with a faint count, buttons in its header, the body, a foot. Which tools a
//! space has, what each shows and what opening one does are the tab's (the contract `artoo_shell_api::tools`).

use artoo_shell_api::tools::{Button, OnClose, OnTool, Place, ToolView, ToolsRenderer};
use artoo_ui_kit::hover::{self, Tip, TipOwned};
use artoo_ui_kit::{ROW_RADIUS, icons, island_frame, keys, motion, px, theme};
use gpui::{AnyElement, ClickEvent, FontWeight, div, prelude::*};

/// The right edge's renderer, installed by `install`.
pub(crate) struct Renderer;

impl ToolsRenderer for Renderer {
    fn stripe(&self, buttons: Vec<Button>, toggle: OnTool) -> AnyElement {
        stripe(buttons, toggle).into_any_element()
    }

    fn window(&self, view: ToolView, place: Place, close: OnClose) -> AnyElement {
        window(view, place, close).into_any_element()
    }
}

/// The stripe's width, the page's edge to the window's (The Design's `.tools`).
pub const STRIPE: f32 = 40.;

/// The stripe of `buttons`: 28 px ghost buttons 2 apart, the first 6 under the header (The Design's `.tools`).
fn stripe(buttons: Vec<Button>, toggle: OnTool) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(STRIPE))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.))
        .pt(px(6.))
        .children(buttons.into_iter().map(|mut b| {
            let under = b.under.take();
            let button = button(b, toggle.clone());
            match under {
                None => button.into_any_element(),
                Some(under) => div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .child(button)
                    .child(under)
                    .into_any_element(),
            }
        }))
}

fn button(b: Button, toggle: OnTool) -> impl IntoElement {
    let Button {
        id,
        icon,
        tip,
        on,
        badge,
        what,
        ..
    } = b;
    // ⌘ held: its key over it (#193), the one its tip ends with.
    let cap = (tip.split_once("  ").map(|(_, key)| key.trim()))
        .filter(|key| !key.is_empty())
        .and_then(keys::held_cap);
    div()
        .id(id)
        .relative()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ROW_RADIUS))
        .group(id)
        .cursor_pointer()
        .when(on, |s| s.bg(theme::selected()))
        .hover(|s| s.bg(theme::hover()))
        .child(
            // Two over the kit's 18 (the owner, 2026-12-29: small).
            icons::icon(icon)
                .size(px(20.))
                .text_color(if on { theme::text() } else { theme::muted() })
                .group_hover(id, |s| s.text_color(theme::text())),
        )
        // The Design's count: 15 round at the button's top right corner, its figure white.
        .children(badge.map(|(text, color)| {
            div()
                .absolute()
                .right(px(-1.5))
                .top_0()
                .min_w(px(15.))
                .h(px(15.))
                .px(px(3.))
                .rounded_full()
                .bg(color)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(theme::on_accent())
                .child(text)
        }))
        .tooltip_show_delay(hover::LONG)
        .tooltip(move |_, cx| {
            let tip = keys::text(&tip).into_owned();
            let tip = if what.is_empty() {
                tip
            } else {
                format!("{tip}  ·  {what}")
            };
            cx.new(|_| TipOwned(tip.into())).into()
        })
        .children(cap)
        .on_click(move |_: &ClickEvent, window, cx| toggle(id, window, cx))
}

/// Tool window `view` at its place; `close` hides it (its ✕).
fn window(view: ToolView, place: Place, close: OnClose) -> impl IntoElement {
    // A head's icon button, 28 (Design's `twh`: its ✕ an `ibtn`).
    let close = artoo_ui_kit::components::icon_button(
        "tool-close",
        "x",
        artoo_ui_kit::components::Size::Bar,
    )
    .tooltip_show_delay(hover::LONG)
    .tooltip(|_, cx| cx.new(|_| Tip("Hide  esc")).into())
    .on_click(move |_: &ClickEvent, window, cx| close(window, cx));
    let over = place.over;
    let room = place.width + place.handle_width;
    let pane = div()
        .absolute()
        .top(px(0.))
        .bottom(px(0.))
        .right(px(0.))
        .w(px(room))
        .flex()
        // Over the page, a press on it is its own, never the page's under it.
        .when(over, |s| s.shadow_lg().occlude())
        .children(place.handle)
        .child(
            island_frame()
                .w(px(place.width))
                .h_full()
                .border_color(place.border)
                .child(
                    div()
                        .flex_none()
                        // 44 with the frame's own edge over it: its rule in line with the page's (The Design's `.tw-h`).
                        .h(px(43.))
                        .pl(px(14.))
                        .pr(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .border_b_1()
                        .border_color(theme::island_border())
                        .when(view.head.is_some(), |s| s.pl(px(6.)))
                        .child(match (view.head, view.level) {
                            // The tool's own head: the Agents window's open chat (Design round 75 D1).
                            (Some(head), _) => {
                                div().flex_1().min_w_0().flex().items_center().child(head)
                            }
                            // A level open: the window's title, then its name (Design round 68, A1).
                            (None, Some(level)) => level_head(view.title, level),
                            (None, None) => div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                // A long one (`Search in` a repository's name) is cut, its whole in its hover.
                                .child(
                                    hover::cut("tool-title", view.title)
                                        .flex_shrink(1.)
                                        .min_w_0()
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .children(view.count.map(|c| {
                                    hover::cut("count", c)
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::muted())
                                })),
                        })
                        .children(view.actions)
                        .child(close),
                )
                .child(div().flex_1().min_h_0().flex().flex_col().child(view.body))
                .children(
                    view.foot
                        .map(|foot| artoo_ui_kit::controls::tool_foot().child(foot)),
                ),
        );
    // It stands where it will be, as wide as it is, and fades in or out there: the page alone moves, off it and back
    // over it (the owner, 2026-12-24: its width never changes on the way).
    let (shown, recent) = (place.shown, place.recent);
    let pane = motion::toward(pane, "tool-pane", shown, recent, motion::BASE, |pane, v| {
        pane.opacity(v)
    });
    if over {
        return pane;
    }
    // Its room beside the page, whose edge uncovers it.
    motion::toward(
        div()
            .relative()
            .flex_none()
            .h_full()
            .overflow_hidden()
            .child(pane),
        "tool-room",
        shown,
        recent,
        motion::BASE,
        move |slot, v| slot.w(px(room * v)),
    )
}

/// A level's head, a path as the page bar's: the window's title, quiet, a click back to it; then where you are, its glyph
/// and its name, cut where the head is narrow — the name in its middle, the title last.
fn level_head(title: gpui::SharedString, level: artoo_shell_api::Level) -> gpui::Div {
    use artoo_ui_kit::hover::Hover;
    let artoo_shell_api::Level {
        name,
        icon,
        place,
        back,
    } = level;
    let glyph = match icon {
        Some(icon) => Some(
            icons::icon(icon)
                .flex_none()
                .size(px(13.))
                .text_color(theme::muted())
                .into_any_element(),
        ),
        None if place => {
            let file = name.rsplit_once(':').map_or(name.as_str(), |(f, _)| f);
            Some(icons::file_icon(file, 13.))
        }
        None => None,
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .id("tool-level-back")
                .flex_none()
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|s| s.text_color(theme::accent_text()))
                .child(title)
                .tip(keys::text("Back  ⌘[").into_owned())
                .on_click(move |_: &ClickEvent, _, cx| back(cx)),
        )
        .child(
            icons::icon("chevron-right")
                .flex_none()
                .size(px(12.))
                .text_color(theme::muted()),
        )
        .children(glyph.map(|glyph| div().flex_none().mr(px(2.)).child(glyph)))
        .child(
            hover::name("tool-level", name)
                .flex_shrink(1.)
                .min_w_0()
                .when(!place, |s| s.font_weight(FontWeight::SEMIBOLD))
                .when(place, |s| {
                    s.font_family(theme::code_font())
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(12.))
                }),
        )
}
