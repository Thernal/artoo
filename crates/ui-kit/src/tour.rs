//! A tour done by the person (Design round 104, C2 "Try it"): the window dimmed but for the place a step is about, a
//! card beside it that says one thing to do, and the next step only once it is done. What is dimmed still takes the
//! pointer: the step's own button is pressed where it is. The feature that gives the tour keeps where it is (`Tour`) and
//! hears the keys; this draws it.

use crate::components::{self, Kind, Size};
use crate::{icons, motion, px, theme, tokens};
use artoo_core::storage;
use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement, Pixels, Rgba, SharedString, Window, canvas, div,
    point, prelude::*, size,
};
use std::cell::Cell;
use std::rc::Rc;

/// The card's width, and how far it stands from the place and from the window's edges.
const WIDTH: f32 = 304.;
const APART: f32 = 14.;
const EDGE: f32 = 12.;

/// When the last tour came on its own (`storage::PANEL`), and how long the next one waits after it.
const CAME: &str = "tour-came";
const APART_FOR: i64 = 20 * 3600;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Whether a tour may come on its own now: one a day at most, whichever feature's it is.
pub fn may_come() -> bool {
    let came = storage::value(storage::PANEL, CAME, storage::PANEL);
    came.and_then(|at| at.parse::<i64>().ok())
        .is_none_or(|at| now() - at >= APART_FOR)
}

/// One came on its own now.
pub fn came() {
    storage::set_value(storage::PANEL, CAME, &now().to_string());
}

/// Where a step's card stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Under the place (over it, where there is no room), an arrow to it.
    Beside,
    /// Inside a large place, at its foot on the right.
    In,
}

/// One step as it is drawn now.
pub struct Step {
    pub at: usize,
    pub of: usize,
    pub title: SharedString,
    pub text: Option<SharedString>,
    /// Its keys, each with whether it is down.
    pub keys: Vec<(&'static str, bool)>,
    /// The place, in the window; the step before's, which the light comes from.
    pub place: Bounds<Pixels>,
    pub from: Option<Bounds<Pixels>>,
    pub side: Side,
    /// It was done: a tick, until the next step.
    pub done: bool,
}

/// What a tour keeps between its frames: how tall its card was drawn.
#[derive(Clone, Default)]
pub struct Drawn(Rc<Cell<f32>>);

/// The step over the window; `leaving` it goes: the light grows back to the window as the card fades. `skip` ends it.
pub fn view(
    step: Step,
    drawn: &Drawn,
    leaving: bool,
    skip: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
) -> AnyElement {
    let all = window.viewport_size();
    let (wide, tall) = (f32::from(all.width), f32::from(all.height));
    let whole = Bounds::new(
        point(gpui::px(-20.), gpui::px(-20.)),
        size(gpui::px(wide + 40.), gpui::px(tall + 40.)),
    );
    let from = step.from.unwrap_or(whole);
    let place = step.place;
    let (step_at, first) = (step.at, step.from.is_none());
    let light = motion::toward(
        div().absolute(),
        ("tour-light", step_at),
        !leaving,
        true,
        motion::BASE,
        move |el, v| {
            let b = between(if leaving { whole } else { from }, place, v);
            lit(el, b)
        },
    );
    // Where the card is for a place, by its height as last drawn.
    let height = match drawn.0.get() {
        h if h > 0. => h,
        _ => 132.,
    };
    let card_w = f32::from(px(WIDTH));
    let side = step.side;
    let spot = move |b: Bounds<Pixels>, side: Side| {
        let (x, y) = (f32::from(b.left()), f32::from(b.top()));
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let (left, top, over) = match side {
            Side::In => (x + w - card_w - 20., y + h - height - 20., false),
            Side::Beside => {
                let over = y + h + APART + height > tall - EDGE;
                let top = if over {
                    y - height - APART
                } else {
                    y + h + APART
                };
                (x + w / 2. - card_w / 2., top, over)
            }
        };
        let left = left.min(wide - card_w - EDGE).max(EDGE);
        let top = top.min(tall - height - EDGE).max(EDGE);
        (left, top, over)
    };
    let (left, top, over) = spot(place, side);
    // Two steps in the same large place: the card only says the next thing.
    let came = step.from.map(|b| {
        spot(
            b,
            if side == Side::In {
                Side::Beside
            } else {
                Side::In
            },
        )
    });
    let arrow = (side == Side::Beside).then(|| {
        let at = (f32::from(place.center().x) - left).clamp(18., card_w - 18.);
        arrow(at, over)
    });
    let last = step_at + 1 == step.of;
    let measured = drawn.0.clone();
    // Beside the keys, once they were pressed.
    let tick = step.done.then(|| {
        motion::appear(
            icons::icon("check")
                .size(px(16.))
                .text_color(theme::success_text()),
            ("tour-done", step_at),
            motion::FAST,
            |el, v| el.opacity(v),
        )
    });
    let words = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(tokens::FONT_SIZE_LEAD))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .child(step.title),
        )
        .children(step.text.map(|text| {
            div()
                .mt(px(4.))
                .text_size(px(tokens::FONT_SIZE_BODY))
                .line_height(px(19.))
                .child(text)
        }))
        .children((!step.keys.is_empty()).then(|| {
            div()
                .mt(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .children(step.keys.iter().map(|(key, down)| cap(key, *down)))
                .children(tick)
        }));
    let foot = div()
        .mt(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(dots(step_at, step.of))
        .child(div().flex_1())
        .children(
            match (last, step.keys.is_empty()) {
                (false, _) => Some(("Skip", Kind::Outlined)),
                // Its only step: it can be let go too.
                _ if step.of == 1 => Some(("Skip", Kind::Outlined)),
                // The last one only says something: nothing done would end it.
                (true, true) => Some(("Done", Kind::Primary)),
                (true, false) => None,
            }
            .map(|(word, kind)| {
                components::button("tour-skip", kind, Size::Bar)
                    .child(word)
                    .on_click(move |_, window, cx| skip(window, cx))
            }),
        );
    let card = div()
        .absolute()
        .w(px(WIDTH))
        .px(px(16.))
        .pt(px(14.))
        .pb(px(12.))
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow(theme::shadow(5))
        .font_family(theme::ui_font())
        .text_color(theme::muted())
        .occlude()
        .children(arrow)
        .child(motion::appear(
            words,
            ("tour-words", step_at),
            motion::FAST,
            |el, v| el.opacity(v),
        ))
        .child(foot)
        .child(
            canvas(
                move |b, window, _| {
                    let h = f32::from(b.size.height) + 2.;
                    if (measured.replace(h) - h).abs() > 0.5 {
                        window.refresh();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    let card = motion::toward(
        card,
        ("tour-card", step_at),
        !leaving,
        true,
        if leaving { motion::FAST } else { motion::BASE },
        move |el, v| {
            if leaving {
                return el.left(gpui::px(left)).top(gpui::px(top)).opacity(v);
            }
            let (x, y) = match came {
                Some((x, y, _)) => (x, y),
                None => (left, top + 8.),
            };
            el.left(gpui::px(motion::mix(x, left, v)))
                .top(gpui::px(motion::mix(y, top, v)))
                .when(first, |el| el.opacity(v))
        },
    );
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(light)
        .child(card)
        .into_any_element()
}

fn between(a: Bounds<Pixels>, b: Bounds<Pixels>, v: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| gpui::px(motion::mix(f32::from(a), f32::from(b), v));
    Bounds::new(
        point(mix(a.left(), b.left()), mix(a.top(), b.top())),
        size(
            mix(a.size.width, b.size.width),
            mix(a.size.height, b.size.height),
        ),
    )
}

/// The dim around `b` with a ring at its edge. The dim is one frame's border, so its inner corners are round: wide
/// enough to pass any window, and the frame's own corner is that much more than the place's.
fn lit(el: gpui::Div, b: Bounds<Pixels>) -> gpui::Div {
    const PAST: f32 = 6000.;
    let round = tokens::RADIUS_MD;
    let dim = theme::scrim();
    // Lighter than under a dialog: the page is still what the step is about.
    let dim: Hsla = Rgba {
        a: dim.a * 0.62,
        ..dim
    }
    .into();
    el.left(b.left())
        .top(b.top())
        .w(b.size.width)
        .h(b.size.height)
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let past = gpui::px(PAST);
                    let mut frame = gpui::outline(b.dilate(past), dim, gpui::BorderStyle::Solid)
                        .corner_radii(gpui::px(PAST + round));
                    frame.border_widths = gpui::Edges::all(past);
                    window.paint_quad(frame);
                    let ring = |out: f32, wide: f32, hue: Rgba| {
                        let mut ring =
                            gpui::outline(b.dilate(gpui::px(out)), hue, gpui::BorderStyle::Solid)
                                .corner_radii(gpui::px(round + out));
                        ring.border_widths = gpui::Edges::all(gpui::px(wide));
                        ring
                    };
                    window.paint_quad(ring(5., 3.5, theme::tint(theme::T::Accent, 24)));
                    window.paint_quad(ring(1.5, 1.5, theme::accent_mark()));
                },
            )
            .absolute()
            .size_full(),
        )
}

/// The card's arrow to its place, `at` from its left: over the card, or under it when the card is `over` the place.
fn arrow(at: f32, over: bool) -> impl IntoElement {
    let (w, h) = (12., 6.);
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (left, mid, right) = (b.left(), b.center().x, b.right());
            let (base, tip) = match over {
                false => (b.bottom() + gpui::px(1.), b.top()),
                true => (b.top() - gpui::px(1.), b.bottom()),
            };
            let mut fill = gpui::PathBuilder::fill();
            fill.add_polygon(
                &[point(left, base), point(mid, tip), point(right, base)],
                true,
            );
            if let Ok(path) = fill.build() {
                window.paint_path(path, theme::floating());
            }
            let mut edge = gpui::PathBuilder::stroke(gpui::px(1.));
            edge.add_polygon(
                &[point(left, base), point(mid, tip), point(right, base)],
                false,
            );
            if let Ok(path) = edge.build() {
                window.paint_path(path, theme::float_ring());
            }
        },
    )
    .absolute()
    .left(gpui::px(at - w / 2. - 1.))
    .w(gpui::px(w))
    .h(gpui::px(h))
    .map(|el| match over {
        false => el.top(gpui::px(-h - 1.)),
        true => el.bottom(gpui::px(-h - 1.)),
    })
}

/// How far the tour is: a dot a step, the one it is at long.
fn dots(at: usize, of: usize) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .children((0..of).map(move |i| {
            motion::toward(
                div().h(px(6.)).rounded_full(),
                ("tour-dot", i),
                i == at,
                false,
                motion::BASE,
                move |el, v| {
                    el.w(px(motion::mix(6., 16., v))).bg(if i == at {
                        theme::accent_mark()
                    } else {
                        theme::overlay(15)
                    })
                },
            )
        }))
}

/// A key as large as a hand's: it goes down with the finger on it.
fn cap(key: &'static str, down: bool) -> impl IntoElement {
    let side = if down {
        theme::accent_mark()
    } else {
        theme::float_ring()
    };
    // Its edge below takes no room, as a shadow takes none.
    div().h(px(40.)).when(down, |s| s.pt(px(3.))).child(
        div()
            .h(px(40.))
            .min_w(px(40.))
            .px(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(side)
            .bg(match down {
                true => theme::tint(theme::T::Accent, 24),
                false => theme::hover_card(),
            })
            .when(!down, |s| {
                s.shadow(vec![gpui::BoxShadow {
                    color: theme::float_ring().into(),
                    offset: point(gpui::px(0.), px(3.)),
                    blur_radius: gpui::px(0.),
                    spread_radius: gpui::px(0.),
                    inset: false,
                }])
            })
            .text_size(px(tokens::FONT_SIZE_TITLE))
            .text_color(theme::text())
            .child(key),
    )
}
