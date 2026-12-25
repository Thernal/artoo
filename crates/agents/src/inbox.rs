//! Your notes an agent answered, in the Inbox (#116): purple where a notice is blue. A row says what it is about (the
//! request, else the note's place) and the start of what the agent wrote; the answer selected shows the request, its
//! thread (the tab's) and the way to its line. A note on no request shows its place and its lines instead. A click asks the tab an `AnswerEvent`.

use crate::review::{Comment, State};
use artoo_core::git::LineKind;
use artoo_core::markdown::plain;
use artoo_ui_kit::excerpt::{Excerpt, ExcerptLine, excerpt_view};
use artoo_ui_kit::hover::{self, CutInTip, Hover as _, RowTip};
use artoo_ui_kit::{components, discussion, format, icons, motion, px, theme, words};
use gpui::{AnyElement, ClickEvent, Div, FontWeight, Stateful, div, prelude::*};

/// What an answer is drawn with and a click on it asks, the contract's.
pub use artoo_agents_api::view::{About, AnswerEvent, AnswerLook, From, OnAnswer};

/// What the agent did, as the row's tip says it: asked, your answer waiting to be sent, done.
pub use artoo_agents_api::comment::verb;

/// Where a note is written: `refunds/`, `Money.kt:23`, a plugin's place (`PAY-412 · description · ¶4`, #212).
pub fn note_place(c: &Comment) -> String {
    c.reads()
}

/// What an answer is about, as its row's title says it: `!398 Refactor the login screen state`, else the note's
/// place.
fn about_title(c: &Comment, about: Option<&About>) -> String {
    match about {
        Some(a) => format!("{} {}", words::number(a.number), a.title),
        None => note_place(c),
    }
}

/// The answer to note `c` (#116): what it is about, the start of what the agent wrote; who, what and where in the tip.
pub fn answer_row(c: &Comment, from: From, look: AnswerLook, on: &OnAnswer) -> Stateful<Div> {
    let AnswerLook {
        fresh,
        on: picked,
        wide,
        ..
    } = look;
    let From { agent, chat, about } = from;
    let id = c.id;
    let at = c.replies.last().map_or(0, |r| r.at);
    let said = c.replies.last().map(|r| plain(&r.body)).unwrap_or_default();
    let gist = said
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_owned();
    let place = note_place(c);
    let verb = verb(c);
    let title = about_title(c, about.as_ref());
    // Under the title what the agent wrote, else what it did, as the requests' rows say it.
    let line = if gist.is_empty() {
        format!("{agent} {verb}")
    } else {
        gist
    };
    let mut tip = vec![format!("{agent} {verb}"), place];
    if !chat.is_empty() {
        tip.push(format!("chat “{chat}”"));
    }
    tip.push(hover::full_date(at));
    if !said.trim().is_empty() {
        tip.push(said.trim().to_owned());
    }
    let on = on.clone();
    // The Inbox's own row (`artoo_requests::inbox_view`): the same box, edge and insets as every other row (the
    // owner, 2026-12-22, on The Design's 213), a face, the title and the short time, the gist.
    components::list_item(
        div()
            .id(("inbox-agent", id as usize))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer(),
        picked,
    )
    .mx(px(components::LIST_SIDE))
    .mb(px(components::LIST_ITEM_GAP))
    .when(look.picked, components::many_picked)
    // Read where it is, as the requests' rows (round 41).
    .child(motion::toward(
        div()
            .flex_none()
            .size(px(7.))
            .rounded_full()
            .bg(theme::agent()),
        ("inbox-agent-dot", id as usize),
        fresh,
        false,
        motion::FAST,
        |dot, v| dot.opacity(v),
    ))
    // Claude's mark: the bot in the agent's colour, as big as the requests' rows' faces (`ROW_FACE`); no source
    // mark at the row's end (the owner, 2026-11-27: a row clean of small marks).
    .child(
        div()
            .flex_none()
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(gpui::Rgba {
                a: 0.22,
                ..theme::agent()
            })
            .child(icons::icon("bot").size(px(16.)).text_color(theme::agent())),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .line_height(px(20.))
                    .child(motion::toward(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().cut_in_tip().child(title)),
                        ("inbox-agent-title", id as usize),
                        fresh,
                        false,
                        motion::FAST,
                        discussion::unread_title,
                    ))
                    .child(
                        format::time_cell(at)
                            .text_size(px(11.))
                            .text_color(theme::time_on(look.on)),
                    ),
            )
            .children(wide.then(|| {
                div()
                    .cut_in_tip()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(theme::muted())
                    .child(line)
            })),
    )
    .row_tip(picked, tip.join("\n"))
    .on_click(move |e: &ClickEvent, _, cx| {
        let how = artoo_ui_kit::picks::Click::of(&e.modifiers());
        if how.plain() {
            on(AnswerEvent::Pick(id), cx)
        } else {
            on(AnswerEvent::PickMore(id, how), cx)
        }
    })
}

/// The answer to note `c` selected (Design round 90, A1 and A5): its pane's head — the agent's face, the request by
/// its number and title (else the note's place), Done and the way to its line —, then its body: the lines it is on
/// when on no request, and its thread (`thread`, the tab's), headed by its place as a discussion is.
pub fn answer_preview(
    c: &Comment,
    from: From,
    thread: AnyElement,
    on: &OnAnswer,
) -> (AnyElement, AnyElement) {
    let head = answer_head(c, &from, on);
    let what = what_happened(c, &from.agent);
    let about = from.about;
    // The lines the note is on, as they were when it was written; on a request the thread's head names the place.
    let lines = about.is_none() && !c.is_folder() && c.on.is_none() && !c.code.is_empty();
    let code = lines.then(|| {
        let first = c.line.saturating_sub(c.above.len() as u32);
        let lines = c
            .above
            .iter()
            .chain([&c.code])
            .enumerate()
            .map(|(k, text)| {
                let n = Some(first + k as u32);
                ExcerptLine {
                    kind: LineKind::Context,
                    old: if c.old { n } else { None },
                    new: if c.old { None } else { n },
                    text: text.clone(),
                    on: true,
                }
            })
            .collect();
        excerpt_view(&c.path, c.line, Some(Some(&Excerpt { lines })))
    });
    // As a merge request's comment is drawn in the Inbox (the owner, 2026-12-22; The Design's 213): who did what where
    // on one line, the lines, then the thread's card, all on one edge.
    let body = div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(28.))
        .py(px(22.))
        .max_w(px(820.))
        .child(what)
        .children(code)
        .child(thread)
        .into_any_element();
    (head, body)
}

/// What the agent did and where, over its thread, as a notice's line is (The Design's 213): `Claude Code asks you on
/// LoginViewModel.kt:51 · 14m`.
fn what_happened(c: &Comment, agent: &str) -> Div {
    let did = match c.state {
        State::Draft => "asks you",
        _ => verb(c),
    };
    let place = (!c.path.is_empty() || c.on.is_some()).then(|| {
        div()
            .id("answer-where")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(5.))
            .font_family(theme::code_font())
            .text_size(px(12.))
            .text_color(theme::body())
            .when(!c.is_folder() && c.on.is_none(), |s| {
                s.child(icons::file_icon(&c.path, 13.))
            })
            .child(note_place(c))
            .tip(match c.line {
                0 => c.path.clone(),
                line => format!("{}:{line}", c.path),
            })
    });
    let at = c.replies.last().map_or(c.written, |r| r.at);
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .text_size(px(13.))
        .text_color(theme::muted())
        .child(discussion::agent_face(20.))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(agent.to_owned()),
        )
        .child(match place {
            Some(_) => format!("{did} on"),
            None => did.to_owned(),
        })
        .children(place)
        .when(at > 0, |s| {
            s.child(div().text_color(theme::faint()).child("·")).child(
                div()
                    .id("answer-when")
                    .text_color(theme::faint())
                    .child(format::short_ago(at))
                    .tip(hover::full_date(at)),
            )
        })
}

/// The answer's pane's head, staying over it as it scrolls (Design round 90, A1): the agent's face, the request's
/// number and title or the note's place, then Snooze's clock, Done, primary the way to the question's line, and ⋯.
fn answer_head(c: &Comment, from: &From, on: &OnAnswer) -> AnyElement {
    let id = c.id;
    let (open_on, done_on, snooze_on, more_on) = (on.clone(), on.clone(), on.clone(), on.clone());
    // The question is asked on its line: the button says where it leads (I1).
    let asking = c.state != State::Addressed && c.replies.last().is_some_and(|r| r.form.is_some());
    let open = if asking {
        "Open at the question"
    } else {
        "Open at the line"
    };
    // As tall as a notice's head and as far in, so stepping between the rows moves nothing (the owner, 2026-12-22).
    div()
        .flex_none()
        .h(px(44.))
        .pl(px(24.))
        .pr(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(theme::island_border())
        .text_size(px(13.))
        .child(discussion::agent_face(22.))
        .children(from.about.as_ref().map(|a| {
            div()
                .flex_none()
                .text_color(theme::faint())
                .child(words::number(a.number))
        }))
        .child(
            hover::cut(
                "inbox-agent-title",
                from.about
                    .as_ref()
                    .map_or_else(|| note_place(c), |a| a.title.clone()),
            )
            .flex_1()
            .min_w_0()
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::text()),
        )
        .child(
            components::icon_button("inbox-agent-snooze", "clock", components::Size::Row)
                .tip("Snooze  H")
                .on_click(move |e: &ClickEvent, _, cx| {
                    snooze_on(AnswerEvent::Snooze(e.position()), cx)
                }),
        )
        .child(
            components::button_with(
                "inbox-agent-done",
                components::Kind::Outlined,
                components::Size::Row,
                Some("check"),
                "Done",
            )
            .tip("Done  E")
            .on_click(move |_: &ClickEvent, _, cx| done_on(AnswerEvent::Done, cx)),
        )
        .child(
            components::button_with(
                "inbox-agent-open",
                components::Kind::Primary,
                components::Size::Row,
                None,
                open,
            )
            .tip(format!("{open}  ↵"))
            .on_click(move |_: &ClickEvent, _, cx| open_on(AnswerEvent::Open(id), cx)),
        )
        .child(
            components::icon_button("inbox-agent-more", "ellipsis", components::Size::Row)
                .tip("More")
                .on_click(move |e: &ClickEvent, _, cx| {
                    more_on(AnswerEvent::More(id, e.position()), cx)
                }),
        )
        .into_any_element()
}
