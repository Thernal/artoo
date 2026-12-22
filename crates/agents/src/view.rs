//! How the agents are drawn where the review shows them: a chat's badge, what its agent cannot do here.

use artoo_ui_kit::{hover, px, theme};
use gpui::{App, Rgba, div, prelude::*};

/// A chat's face: the agent's round face in the chat's hue (`discussion::agent_disc`: the owner, 2026-12-15, "an
/// avatar's container with the agent's glyph inside"), hollow when it is gone. `letter` names it where words do.
pub fn chat_badge(letter: char, hue: Rgba, gone: bool) -> gpui::Div {
    let _ = letter;
    artoo_ui_kit::discussion::agent_disc(hue, 18., gone)
}

/// What agent `agent` (a chat's) cannot do here, when it says (`Provider::limits`).
pub fn limits_of(agent: &str, cx: &App) -> Option<&'static str> {
    artoo_agents_api::provider::named(cx, agent).and_then(|p| p.limits())
}

/// "limited" beside a chat the app watches for (#18, Codex's; the developer, 2026-10-23: not "beta"), what its agent
/// cannot do yet (`tip`) in its tooltip.
pub fn limited(
    id: impl Into<gpui::ElementId>,
    tip: Option<&'static str>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme::island_border())
        .font_family(theme::ui_font())
        .text_size(px(10.))
        .text_color(theme::faint())
        .child("limited")
        .when_some(tip, |d, tip| {
            d.tooltip_show_delay(hover::LONG)
                .tooltip(move |_, cx| cx.new(|_| hover::Tip(tip)).into())
        })
}
