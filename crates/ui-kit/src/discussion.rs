//! The pieces of a discussion under a diff line, as designed in
//! `../Design/mockups/line-comments/c-conversation.html` (chosen 2026-10-12): a frame with a header
//! bar and a footer, notes laid out avatar | header | body on a timeline, buttons whose keys are
//! keycaps (`crate::keys`).

use crate::keys::{self, On};
use crate::{px, theme};
use gpui::{AnyElement, Div, ElementId, FontWeight, Rgba, SharedString, Stateful, div, prelude::*};

/// Where a discussion lives, which decides its colour.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// On the merge request, for everyone on it.
    GitLab,
    /// Kept on this Mac for a coding agent.
    Agent,
    /// One's own GitLab comment, unpublished until the review is submitted.
    Pending,
}

impl Source {
    pub fn color(self) -> Rgba {
        match self {
            Source::GitLab | Source::Pending => theme::warning(),
            Source::Agent => theme::agent(),
        }
    }

    /// The rail on a card's left, bending with its corners (Design `c-conversation.html`): blue on the request, the
    /// agent's purple, orange while yours waits for the review (the owner, 2026-11-26).
    pub fn rail(self) -> Rgba {
        match self {
            Source::GitLab => theme::accent(),
            Source::Agent => theme::agent(),
            Source::Pending => theme::warning(),
        }
    }

    fn tint(self) -> Rgba {
        match self {
            Source::GitLab => theme::warning_bg(),
            Source::Agent => theme::agent_bg(),
            Source::Pending => gpui::transparent_black().into(),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Source::GitLab => "GitLab",
            Source::Agent => "For your agent",
            Source::Pending => "Pending",
        }
    }
}

/// The card of a discussion: a quiet surface, a rail on its left edge in the source's colour bending with the card's
/// corners (`Source::rail`).
pub fn frame(source: Source, selected: bool) -> Div {
    // The one the keys act on wears a ring (#191, Design K2); it takes its width out of the padding, so the text
    // does not move.
    const RING: f32 = 2.;
    div()
        .relative()
        .w_full()
        .max_w(px(720.))
        .flex()
        .flex_col()
        .rounded(px(10.))
        .bg(theme::panel())
        .when(selected, |s| {
            s.border(px(RING))
                .border_color(theme::focus())
                .pl(px(14. - RING))
                .pr(px(14. - RING))
                .pt(px(10. - RING))
                .pb(px(12. - RING))
        })
        .when(!selected, |s| {
            s.border_l(px(RING))
                .border_color(source.rail())
                .pl(px(14. - RING))
                .pr(px(14.))
                .pt(px(10.))
                .pb(px(12.))
        })
        .font_family(theme::ui_font())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(theme::text())
}

/// The source's pill at the start of a header bar.
pub fn source_pill(source: Source) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .rounded_full()
        .text_size(px(11.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(source.tint())
        .when(source == Source::Pending, |s| {
            s.border_1().border_color(theme::warning())
        })
        .text_color(source.color())
        .child(crate::words::say(source.label()).into_owned())
}

/// The head of a discussion: a chevron that folds it, then whatever the caller puts in. The whole
/// row is the fold target; it has no fill and no rule under it.
pub fn bar(id: impl Into<ElementId>, open: bool) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(px(24.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .ml(px(-6.))
        .when(open, |s| s.mb(px(10.)))
        .text_size(px(12.))
        .text_color(theme::muted())
        .cursor_pointer()
        .child(fold_chevron(open))
}

/// The chevron that folds a discussion, turned as it opens or folds (#56, 10).
pub fn fold_chevron(open: bool) -> Div {
    div()
        .size(px(24.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .hover(|s| s.bg(theme::hover()))
        .child(crate::motion::toward(
            crate::icons::icon("chevron")
                .size(px(16.))
                .text_color(theme::muted()),
            "bar-chevron",
            open,
            false,
            crate::motion::FAST,
            |chevron, v| {
                chevron.with_transformation(gpui::Transformation::rotate(gpui::radians(
                    -std::f32::consts::FRAC_PI_2 * (1. - v),
                )))
            },
        ))
}

/// A state chip at the end of a header bar: Unresolved, Resolved.
pub fn state(resolved: bool) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .rounded_full()
        .text_size(px(11.))
        .line_height(px(18.))
        .when(resolved, |s| {
            s.bg(theme::added_bg()).text_color(theme::added())
        })
        .when(!resolved, |s| {
            s.bg(theme::selected()).text_color(theme::text())
        })
        .child(if resolved {
            "✓ Resolved"
        } else {
            "Unresolved"
        })
}

/// A round avatar: the name's first letter in its hue, on the hue's faint disc (`theme::identity`).
pub fn avatar(name: &str, me: bool, size: f32) -> Div {
    // Their picture once it is in (#89).
    if let Some(picture) = crate::people::picture(name) {
        return div()
            .size(px(size))
            .flex_none()
            .rounded_full()
            .overflow_hidden()
            .child(gpui::img(picture).size(px(size)).rounded_full());
    }
    // The colour from the username, when a host named them (#112): the same person looks the same by name or by
    // username; one hue from it (Design's identities, #276); the initial from what is shown. You in the accent.
    let (color, ground) = match me {
        true => (theme::accent_text(), theme::tint(theme::T::Accent, 16)),
        false => theme::identity(&crate::people::login_of(name)),
    };
    let letter: String = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".into());
    div()
        .size(px(size))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(ground)
        .text_size(px(crate::monogram::letter_size(size, 1)))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(letter)
}

/// A person's card on a long hover over their avatar and name (#51), and when they wrote.
pub type Who = (Card, i64);
/// What builds a card when it shows.
pub type Card = std::rc::Rc<dyn Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView>;

/// One note: avatar | name, role, time | body below the name. `last` leaves out the timeline line
/// that joins this avatar to the next. `who`: the author's card and the note's time (#53).
#[allow(clippy::too_many_arguments)]
pub fn note(
    author: &str,
    me: bool,
    role: Option<&'static str>,
    time: String,
    body: AnyElement,
    last: bool,
    action: Option<AnyElement>,
    who: Option<Who>,
) -> Div {
    use crate::hover::Hover;
    let key = format!("{author}-{time}");
    let (card, when) = match who {
        Some((card, when)) => (Some(card), Some(when)),
        None => (None, None),
    };
    let face = {
        let card = card.clone();
        div()
            .id(SharedString::from(format!("who-face-{key}")))
            .child(avatar(author, me, 28.))
            .when_some(card, |s, card| s.card(move |w, cx| card(w, cx)))
    };
    let name = div()
        .id(SharedString::from(format!("who-name-{key}")))
        .flex_none()
        .font_weight(FontWeight::SEMIBOLD)
        .child(if me {
            "You".to_owned()
        } else {
            author.to_owned()
        })
        .when_some(card, |s, card| s.card(move |w, cx| card(w, cx)));
    // None for a pending comment: its pill says so.
    let stamp = (!time.is_empty()).then(|| {
        div()
            .id(SharedString::from(format!("who-time-{key}")))
            .flex_none()
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(format!("· {time}"))
            .when_some(when, |s, t| s.tip(crate::hover::full_date(t)))
    });
    div()
        .relative()
        .flex()
        .gap(px(12.))
        .pb(px(16.))
        .children((!last).then(|| {
            div()
                .absolute()
                .left(px(13.5))
                .top(px(32.))
                .bottom(px(2.))
                .w(px(1.))
                .bg(theme::selected())
        }))
        .child(face)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .child(name)
                        .children(role.map(|r| {
                            div()
                                .flex_none()
                                .px(px(6.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(theme::selected())
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .text_color(theme::muted())
                                .child(r)
                        }))
                        .children(stamp)
                        // As tall as the name's line: the reaction bar coming on a hover
                        // overhangs it rather than pushing the note down.
                        .children(action.map(|a| {
                            div()
                                .ml_auto()
                                .flex_none()
                                .h(px(20.))
                                .flex()
                                .items_center()
                                .child(a)
                        })),
                )
                .child(div().min_w_0().child(body)),
        )
}

/// What became of the line a discussion is on, told as one of its notes (the owner, 2026-11-27: the history a comment
/// saying what the code became, not a box of its own): a ring with the commit's glyph for its face, `title` and the
/// quieter `what` on the name's line, the commit (`detail`) under them — each whole, going on to the next line where
/// the column is narrow (the owner, 2026-11-27: never cut) —, `action` at the top of its end, the line's text under
/// them; the thread's line runs on from its face unless it is the `last`.
pub fn change_note(
    key: impl Into<SharedString>,
    title: String,
    what: String,
    detail: Option<String>,
    body: Option<AnyElement>,
    last: bool,
    action: Option<AnyElement>,
) -> Div {
    let key: SharedString = key.into();
    div()
        .relative()
        .flex()
        .gap(px(12.))
        .pb(px(16.))
        .children((!last).then(|| {
            div()
                .absolute()
                .left(px(13.5))
                .top(px(32.))
                .bottom(px(2.))
                .w(px(1.))
                .bg(theme::selected())
        }))
        .child(
            div()
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::hover())
                .child(
                    crate::icons::icon("git-commit")
                        .size(px(14.))
                        .text_color(theme::muted()),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .id(SharedString::from(format!("{key}-head")))
                        .flex()
                        .items_start()
                        .gap(px(6.))
                        .min_w_0()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    // As tall as the buttons at its end, their middle its own; a narrow column takes
                                    // `what` to the line under the name.
                                    div()
                                        .min_h(px(24.))
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_x(px(6.))
                                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                                        .children((!what.is_empty()).then(|| {
                                            div()
                                                .text_size(px(12.))
                                                .text_color(theme::muted())
                                                .child(what)
                                        })),
                                )
                                .children(detail.map(|d| {
                                    div().text_size(px(12.)).text_color(theme::muted()).child(d)
                                })),
                        )
                        .children(action.map(|a| div().flex_none().child(a))),
                )
                .children(body.map(|b| div().min_w_0().child(b))),
        )
}

/// A note with no face: its author's name and time over its words (the owner, 2026-11-26: yours to an agent wears no
/// avatar; the card's rail says whose it is).
pub fn faceless_note(name: &str, time: String, body: AnyElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .pb(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.to_owned()),
                )
                .children((!time.is_empty()).then(|| {
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(format!("· {time}"))
                })),
        )
        .child(div().min_w_0().child(body))
}

/// An agent's note: no avatar, the agent's bar at its left is its mark (the owner, 2026-11-26: a face for an agent says
/// nothing); its name and time over its words.
pub fn agent_note(name: &str, time: String, body: AnyElement) -> Div {
    // Its face and name over its words, as a person's note; no line at its left (Design round 70 C2).
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .mb(px(12.))
        .child(agent_face(22.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child(name.to_owned()),
                        )
                        .children((!time.is_empty()).then(|| {
                            div()
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(format!("\u{b7} {time}"))
                        })),
                )
                .child(div().min_w_0().child(body)),
        )
}

/// Your own note in an agent's thread, laid out as its notes are: your face and You over its words (Design round 70,
/// C2: your pick under its question).
pub fn your_note(body: AnyElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .mb(px(12.))
        .child(avatar("You", true, 22.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child("You"),
                )
                .child(div().min_w_0().child(body)),
        )
}

/// The agent's face: its glyph in its colour on a faint disc of it, round as a person's (the owner, 2026-11-27; and
/// 2026-12-15: "an avatar's container with the agent's glyph inside", not Design's square mark).
pub fn agent_face(size: f32) -> Div {
    agent_face_in(theme::agent(), size)
}

/// `agent_face` in a chat's own hue (which of several chats it is); `ring` alone, hollow, for a chat that is gone.
pub fn agent_face_in(hue: Rgba, size: f32) -> Div {
    agent_disc(hue, size, false)
}

/// The agent's round face, hollow (a ring of `hue`) when its chat is gone.
pub fn agent_disc(hue: Rgba, size: f32, gone: bool) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .map(|s| match gone {
            true => s.border_1().border_color(hue),
            false => s.bg(crate::monogram::tint(hue)),
        })
        .child(
            crate::icons::icon("bot")
                .size(px(((size * 0.6) / 2.).round() * 2.))
                .text_color(hue),
        )
}

/// How a button stands.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// A bordered button.
    Plain,
    /// Text only, for Cancel.
    Quiet,
    /// Something that cannot be undone (Delete, a trash): the danger colour on its tint, deeper under the pointer.
    Danger,
    /// Filled with the source's colour: the one action the box is for.
    Primary(Rgba),
}

/// A bar's button (28, the components', #277) with an optional keycap run after its label.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    key: Option<&str>,
    kind: Kind,
) -> Stateful<Div> {
    let filled = matches!(kind, Kind::Primary(_));
    shell(id, kind)
        .child(label.into())
        .children(key.map(|k| keys::caps(k, if filled { On::Filled } else { On::Plain })))
}

/// A secondary button with its icon before the label (#69, Design shell round 4, C). `bare` — a
/// comment in a narrow diff — keeps only the icon: the label, the key and `about` go to the
/// tooltip. The caller sets no tooltip of its own.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    label: impl Into<SharedString>,
    key: Option<&'static str>,
    about: Option<&'static str>,
    kind: Kind,
    bare: bool,
) -> Stateful<Div> {
    const GROUP: &str = "discussion-icon-button";
    let label = label.into();
    let ink = component(kind).map_or_else(theme::on_accent, |kind| kind.ink());
    let glyph = crate::icons::icon(icon)
        .size(px(if bare { 15. } else { 14. }))
        .text_color(ink)
        .when(matches!(kind, Kind::Quiet), |s| {
            s.group_hover(GROUP, |s| s.text_color(theme::text()))
        });
    let tip: Option<SharedString> = if bare {
        let named = match key {
            Some(k) if k.chars().count() == 1 => format!("{label}  {}", k.to_uppercase()),
            Some(k) => format!("{label}  {k}"),
            None => label.to_string(),
        };
        // "Add to review  ⇧⌘↵ — Pending until you submit the review"
        Some(match about {
            Some(about) => format!("{named} — {about}").into(),
            None => named.into(),
        })
    } else {
        about.map(SharedString::from)
    };
    let filled = matches!(kind, Kind::Primary(_));
    let button = shell(id, kind).group(GROUP).child(glyph).map(|s| {
        if bare {
            s.px(px(8.))
        } else {
            s.child(label)
                .children(key.map(|k| keys::caps(k, if filled { On::Filled } else { On::Plain })))
        }
    });
    match tip {
        Some(tip) => button
            .tooltip_show_delay(crate::hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| crate::hover::TipOwned(tip.clone())).into()),
        None => button,
    }
}

/// The ▾ beside a primary button: its tooltip a title and, with `more`, a quieter line under it.
pub fn chevron_button(
    id: impl Into<ElementId>,
    kind: Kind,
    (title, more): (&'static str, Option<&'static str>),
) -> Stateful<Div> {
    let ink = match kind {
        Kind::Primary(_) => theme::base(),
        _ => theme::text(),
    };
    shell(id, kind)
        .px(px(8.))
        .child(crate::icons::icon("chevron").size(px(15.)).text_color(ink))
        .tooltip_show_delay(crate::hover::LONG)
        .tooltip(move |_, cx| match more {
            Some(more) => cx
                .new(|_| crate::hover::TipTwo(title.into(), more.into()))
                .into(),
            None => cx.new(|_| crate::hover::Tip(title)).into(),
        })
}

/// What every discussion button shares: its height, shape and colours by kind. A label never
/// breaks (Design shell round 4).
fn shell(id: impl Into<ElementId>, kind: Kind) -> Stateful<Div> {
    use crate::components::{Size, button, button_fill};
    match (kind, component(kind)) {
        (_, Some(kind)) => button(id, kind, Size::Bar),
        (Kind::Primary(fill), None) => button_fill(id, fill, Size::Bar),
        (_, None) => button(id, crate::components::Kind::Quiet, Size::Bar),
    }
    .gap(px(8.))
}

/// The components' kind a button stands as (#277): None for a fill of its own colour (a source's, a tone's).
fn component(kind: Kind) -> Option<crate::components::Kind> {
    use crate::components::Kind as C;
    Some(match kind {
        Kind::Plain => C::Outlined,
        Kind::Quiet => C::Quiet,
        Kind::Danger => C::Destroys,
        Kind::Primary(fill) if fill == theme::accent() => C::Primary,
        Kind::Primary(fill) if fill == theme::agent() => C::Agent,
        Kind::Primary(_) => return None,
    })
}

/// A quiet word in a discussion's head (Raw, Delete): text that lights up under the pointer.
pub fn lite(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(6.))
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
        .child(label.into())
}

/// ⌥M's switch on a discussion: Raw while comments are drawn `rich`, else Rich.
pub fn rich_switch(id: impl Into<ElementId>, rich: bool) -> Stateful<Div> {
    lite(id, if rich { "Raw" } else { "Rich" })
        .tooltip_show_delay(crate::hover::LONG)
        .tooltip(|_, cx| {
            cx.new(|_| crate::hover::Tip("Markdown as written or formatted  ⌥M"))
                .into()
        })
}
/// An Inbox row's title on its way between read (`v` 0: muted, regular) and unread (1: the text's colour,
/// semibold).
pub fn unread_title(title: Div, v: f32) -> Div {
    let (from, to) = (theme::muted(), theme::text());
    let mix = |a, b| crate::motion::mix(a, b, v);
    title
        .text_color(gpui::Rgba {
            r: mix(from.r, to.r),
            g: mix(from.g, to.g),
            b: mix(from.b, to.b),
            a: mix(from.a, to.a),
        })
        .font_weight(gpui::FontWeight(mix(
            gpui::FontWeight::NORMAL.0,
            gpui::FontWeight::SEMIBOLD.0,
        )))
}
