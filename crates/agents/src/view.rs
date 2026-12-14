//! How the agents are drawn where the review shows them (#151): a chat's badge, an agent's note under its line in
//! the agent's colour, apart from the reviewer's comments; the summary of its notes is the Agents window's (Design
//! round 90, B1). What a click
//! asks goes to the tab (`NoteEvent`).

use crate::notes::{Note, Notes};
use artoo_ui_kit::discussion::{self, Kind};
use artoo_ui_kit::markdown;
use artoo_ui_kit::{hover, px, theme};
use gpui::{AnyElement, App, FontWeight, Rgba, div, prelude::*};

/// What a note is drawn with and a click on it asks, the contract's.
pub use artoo_agents_api::view::{NoteEvent, NoteLook, OnNote};

/// A chat's mark: its letter in its hue on its tint (`monogram::tint`), hollow when it is gone.
pub fn chat_badge(letter: char, hue: Rgba, gone: bool) -> gpui::Div {
    div()
        .flex_none()
        .size(px(18.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .border_1()
        .border_color(hue)
        .text_color(hue)
        .when(!gone, |s| {
            s.bg(artoo_ui_kit::monogram::tint(hue))
                .border_color(gpui::transparent_black())
        })
        .child(letter.to_string())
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

/// Note `note` of `notes` under its line, `indent` from the left.
pub fn note_card(
    notes: &Notes,
    note: &Note,
    indent: f32,
    look: NoteLook,
    on: OnNote,
    cx: &App,
) -> AnyElement {
    let id = note.id;
    let (letter, hue) = look.mark;
    let (answer, dismiss) = (on.clone(), on);
    let bar = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(chat_badge(letter, hue, false))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(notes.agent.clone()),
        )
        .child(
            hover::cut("note-hint", "· a note on its change")
                .flex_1()
                .text_color(theme::muted()),
        )
        .child(
            // The one word of the head; the rest are icons (Reply is Answer: a comment for the agent on this line).
            discussion::button(
                gpui::SharedString::from(format!("note-answer-{id}")),
                "Reply",
                None,
                Kind::Quiet,
            )
            .h(px(24.))
            .px(px(8.))
            .tooltip_show_delay(hover::LONG)
            .tooltip(|_, cx| {
                cx.new(|_| hover::Tip("A comment for the agent on this line"))
                    .into()
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                answer(NoteEvent::Answer(id), cx);
            }),
        )
        .child(
            discussion::button(
                gpui::SharedString::from(format!("note-hide-{id}")),
                "Hide",
                None,
                Kind::Quiet,
            )
            .h(px(24.))
            .px(px(8.))
            .tooltip_show_delay(hover::LONG)
            .tooltip(|_, cx| {
                cx.new(|_| hover::Tip("Hide this note; Claude is not told"))
                    .into()
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                dismiss(NoteEvent::Hide(id), cx);
            }),
        );
    div()
        .w_full()
        .pl(px(indent))
        .pr(px(12.))
        .py(px(6.))
        .child(note_frame(hue).child(bar).child(markdown::body(
            &note.body,
            look.rich,
            format!("md-agent-note-{id}"),
            None,
            Some(look.selecting),
            cx,
        )))
        .into_any_element()
}

/// A note's frame: a card, its hairline in the agent's colour.
fn note_frame(hue: Rgba) -> gpui::Div {
    div()
        .w_full()
        .max_w(px(720.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(10.))
        .bg(theme::panel())
        // A card is its own surface, a hairline round it: no stripe down its left (round 11, T1).
        .border_1()
        .border_color(gpui::Rgba { a: 0.45, ..hue })
        .px(px(14.))
        .pt(px(8.))
        .pb(px(10.))
        .font_family(theme::ui_font())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(theme::text())
}
