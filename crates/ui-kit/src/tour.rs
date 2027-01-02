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
use std::time::Instant;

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
    /// At the place, an arrow to it: under it, or over it where there is no room; beside the top of a tall one.
    Beside,
    /// In the middle of this room, where the eyes are (the owner, 2027-01-02: at its right foot nobody saw it): under
    /// what is lit, near the room's foot over a large place, in its very middle where nothing is lit.
    In(Bounds<Pixels>),
}

/// What a step about the rows of `list` lights: they as far as they go, not the empty room under them; None while it has
/// none on screen (the owner, 2026-12-29: a light on nothing says nothing).
pub fn rows_of(list: &gpui::ListState) -> Option<Bounds<Pixels>> {
    let view = list.viewport_bounds();
    let last = list.item_count().checked_sub(1)?;
    let end = list.bounds_for_item(last).map(|b| b.bottom());
    filled(view, end)
}

/// `view` down to `end`, where its last row is drawn that far up.
fn filled(view: Bounds<Pixels>, end: Option<Pixels>) -> Option<Bounds<Pixels>> {
    let bottom = end.map_or(view.bottom(), |end| end.min(view.bottom()));
    let some = f32::from(bottom - view.top()) >= 1. && f32::from(view.size.width) >= 1.;
    some.then(|| Bounds::from_corners(view.origin, point(view.right(), bottom)))
}

/// One step as it is drawn now.
pub struct Step {
    pub at: usize,
    pub of: usize,
    pub title: SharedString,
    pub text: Option<SharedString>,
    /// Its keys, each with whether it is down.
    pub keys: Vec<(&'static str, bool)>,
    /// The place, in the window. Another than before, the light and the card go there from where they are. None: the
    /// step is about no one place, and the whole window is dimmed.
    pub place: Option<Bounds<Pixels>>,
    pub side: Side,
    /// It was done: a tick, until the next step.
    pub done: bool,
}

/// What a tour keeps between its frames: how tall its card was drawn, and its motion. It is the tour's and no
/// element's, so it goes on where it was when another tab draws it.
#[derive(Clone, Default)]
pub struct Drawn(Rc<Kept>);

#[derive(Default)]
struct Kept {
    height: Cell<f32>,
    light: Cell<Option<Glide>>,
    card: Cell<Option<Glide>>,
    came: Cell<Option<Instant>>,
    left: Cell<Option<Instant>>,
    /// The step on the card, since when, and since when it is done.
    step: Cell<Option<(usize, Instant)>>,
    done: Cell<Option<Instant>>,
}

/// A box on its way to another since `at`.
#[derive(Clone, Copy)]
struct Glide {
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    at: Instant,
    opening: bool,
}

impl Glide {
    fn now(&self) -> Bounds<Pixels> {
        between(
            self.from,
            self.to,
            motion::way(self.at, motion::BASE, self.opening),
        )
    }

    /// `kept` sent `to` a box, from where it is — the first time from `first`; where it is now.
    fn toward(
        kept: &Cell<Option<Glide>>,
        first: Bounds<Pixels>,
        to: Bounds<Pixels>,
        opening: bool,
    ) -> Glide {
        let glide = match kept.get() {
            Some(g) if near(g.to, to) => return g,
            was => Glide {
                from: was.map_or(first, |g| g.now()),
                to,
                at: Instant::now(),
                opening,
            },
        };
        kept.set(Some(glide));
        glide
    }
}

/// The same box, but for less than a pixel's half.
fn near(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    let by = |a: Pixels, b: Pixels| f32::from(a - b).abs() < 0.5;
    by(a.left(), b.left())
        && by(a.top(), b.top())
        && by(a.size.width, b.size.width)
        && by(a.size.height, b.size.height)
}

/// Since when `kept` is so; now, when it was not.
fn since(kept: &Cell<Option<Instant>>) -> Instant {
    let at = kept.get().unwrap_or_else(Instant::now);
    kept.set(Some(at));
    at
}

/// The step over the window; `leaving` it goes: the light grows back to the window, fading, as the card fades. `skip` ends it.
pub fn view(
    step: Step,
    drawn: &Drawn,
    leaving: bool,
    skip: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
) -> AnyElement {
    let kept = drawn.0.clone();
    let all = window.viewport_size();
    let (wide, tall) = (f32::from(all.width), f32::from(all.height));
    let whole = Bounds::new(
        point(gpui::px(-20.), gpui::px(-20.)),
        size(gpui::px(wide + 40.), gpui::px(tall + 40.)),
    );
    let place = step.place;
    let step_at = step.at;
    let came = since(&kept.came);
    let on_card = match kept.step.get() {
        Some((at, since)) if at == step_at => since,
        _ => {
            let now = Instant::now();
            kept.step.set(Some((step_at, now)));
            kept.done.set(None);
            now
        }
    };
    let light = match place {
        Some(place) => Some(Glide::toward(
            &kept.light,
            whole,
            if leaving { whole } else { place },
            !leaving,
        )),
        None => {
            kept.light.set(None);
            None
        }
    };
    // Where the card is for its place, by its height as last drawn.
    let height = match kept.height.get() {
        h if h > 0. => h,
        _ => 132.,
    };
    let card_w = f32::from(px(WIDTH));
    let side = step.side;
    let by = match side {
        Side::In(room) => room,
        Side::Beside => place.unwrap_or(whole),
    };
    let (left, top, from) = stands(side, place, (card_w, height), (wide, tall));
    let spot = |left: f32, top: f32| {
        Bounds::new(
            point(gpui::px(left), gpui::px(top)),
            size(gpui::px(0.), gpui::px(0.)),
        )
    };
    let card = Glide::toward(&kept.card, spot(left, top + 8.), spot(left, top), true);
    let card_at = card.now().origin;
    let arrow = light.zip(from).map(|(light, from)| {
        let at = match from {
            // Its title's line, which stands at the place's top.
            From::Left | From::Right => 24.,
            _ if leaving => f32::from(by.center().x) - left,
            _ => f32::from(light.now().center().x - card_at.x),
        };
        let at = at.clamp(18., card_w - 18.);
        match from {
            From::Top | From::Bottom => arrow(at, from == From::Bottom).into_any_element(),
            From::Left | From::Right => pointer(at, from).into_any_element(),
        }
    });
    let ticked = step.done.then(|| since(&kept.done));
    if !step.done {
        kept.done.set(None);
    }
    let gone = leaving.then(|| since(&kept.left));
    let opacity = match gone {
        Some(at) => 1. - motion::way(at, motion::FAST, false),
        None => motion::way(came, motion::BASE, true),
    };
    // The light goes out on its way to the window's edges, not only past them.
    let shown = gone.map_or(1., |at| 1. - motion::way(at, motion::BASE, false));
    if [
        light.map(|l| l.at),
        Some(card.at),
        Some(came),
        Some(on_card),
        ticked,
        gone,
    ]
    .into_iter()
    .flatten()
    .any(motion::under_way)
    {
        window.request_animation_frame();
    }
    let last = step_at + 1 == step.of;
    let measured = kept.clone();
    // Beside the keys, once they were pressed.
    let tick = ticked.map(|at| {
        icons::icon("check")
            .size(px(16.))
            .text_color(theme::success_text())
            .opacity(motion::way(at, motion::FAST, true))
    });
    let words = div()
        .opacity(motion::way(on_card, motion::FAST, true))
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
        .left(card_at.x)
        .top(card_at.y)
        .opacity(opacity)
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
        .child(words)
        .child(foot)
        .child(
            canvas(
                move |b, window, _| {
                    let h = f32::from(b.size.height) + 2.;
                    if (measured.height.replace(h) - h).abs() > 0.5 {
                        window.refresh();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(match light {
            Some(light) => lit(div().absolute().opacity(shown), light.now()),
            None => div().absolute().inset_0().bg(dim()).opacity(opacity),
        })
        .child(card)
        .into_any_element()
}

/// The card's edge its arrow leaves from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum From {
    Top,
    Bottom,
    Left,
    Right,
}

/// A place taller than this is pointed at from beside its top: under it the card would be far from what it is about (⌘K's
/// field over its list).
const TALL: f32 = 240.;

/// Where a `card` (its width and height) stands in the `window` for `place`, and which of its edges the arrow leaves, if
/// any.
fn stands(
    side: Side,
    place: Option<Bounds<Pixels>>,
    (w, h): (f32, f32),
    (wide, tall): (f32, f32),
) -> (f32, f32, Option<From>) {
    let edges = |b: Bounds<Pixels>| {
        let (left, top) = (f32::from(b.left()), f32::from(b.top()));
        (left, top, f32::from(b.right()), f32::from(b.bottom()))
    };
    let middle = |left: f32, right: f32| (left + right - w) / 2.;
    let (x, y, from) = match (side, place.map(edges)) {
        (Side::In(room), lit) => {
            let (left, top, right, bottom) = edges(room);
            let y = match lit {
                // Right under what is lit, as far as the room goes.
                Some((.., end)) => (end + APART).min(bottom - h - 32.),
                None => (top + bottom - h) / 2.,
            };
            (middle(left, right), y, None)
        }
        (Side::Beside, None) => (middle(0., wide), (tall - h) / 2., None),
        (Side::Beside, Some((left, top, right, bottom))) => {
            let long = bottom - top > TALL;
            if long && right + APART + w + EDGE <= wide {
                (right + APART, top, Some(From::Left))
            } else if long && left - APART - w >= EDGE {
                (left - APART - w, top, Some(From::Right))
            } else if bottom + APART + h + EDGE <= tall {
                (middle(left, right), bottom + APART, Some(From::Top))
            } else {
                (middle(left, right), top - h - APART, Some(From::Bottom))
            }
        }
    };
    (
        x.min(wide - w - EDGE).max(EDGE),
        y.min(tall - h - EDGE).max(EDGE),
        from,
    )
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

/// Lighter than under a dialog: the page is still what the step is about.
fn dim() -> Rgba {
    let dim = theme::scrim();
    Rgba {
        a: dim.a * 0.62,
        ..dim
    }
}

/// The dim around `b` with a ring at its edge. The dim is one frame's border, so its inner corners are round: wide
/// enough to pass any window, and the frame's own corner is that much more than the place's.
fn lit(el: gpui::Div, b: Bounds<Pixels>) -> gpui::Div {
    const PAST: f32 = 6000.;
    let round = tokens::RADIUS_MD;
    let dim: Hsla = dim().into();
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
    pointer(at, if over { From::Bottom } else { From::Top })
}

/// An arrow out of the card's edge `from`, `at` along it.
fn pointer(at: f32, from: From) -> impl IntoElement {
    const LONG: f32 = 12.;
    const OUT: f32 = 6.;
    let upright = matches!(from, From::Top | From::Bottom);
    let (w, h) = if upright { (LONG, OUT) } else { (OUT, LONG) };
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            // Its foot is a pixel in the card, over the card's own edge.
            let (one, mid) = (gpui::px(1.), b.center());
            let corners = match from {
                From::Top => [
                    point(b.left(), b.bottom() + one),
                    point(mid.x, b.top()),
                    point(b.right(), b.bottom() + one),
                ],
                From::Bottom => [
                    point(b.left(), b.top() - one),
                    point(mid.x, b.bottom()),
                    point(b.right(), b.top() - one),
                ],
                From::Left => [
                    point(b.right() + one, b.top()),
                    point(b.left(), mid.y),
                    point(b.right() + one, b.bottom()),
                ],
                From::Right => [
                    point(b.left() - one, b.top()),
                    point(b.right(), mid.y),
                    point(b.left() - one, b.bottom()),
                ],
            };
            let mut fill = gpui::PathBuilder::fill();
            fill.add_polygon(&corners, true);
            if let Ok(path) = fill.build() {
                window.paint_path(path, theme::floating());
            }
            let mut edge = gpui::PathBuilder::stroke(gpui::px(1.));
            edge.add_polygon(&corners, false);
            if let Ok(path) = edge.build() {
                window.paint_path(path, theme::float_ring());
            }
        },
    )
    .absolute()
    .w(gpui::px(w))
    .h(gpui::px(h))
    .map(|el| {
        let (along, out) = (gpui::px(at - LONG / 2. - 1.), gpui::px(-OUT - 1.));
        match from {
            From::Top => el.left(along).top(out),
            From::Bottom => el.left(along).bottom(out),
            From::Left => el.top(along).left(out),
            From::Right => el.top(along).right(out),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(
            point(gpui::px(x), gpui::px(y)),
            size(gpui::px(w), gpui::px(h)),
        )
    }

    #[test]
    fn the_light_goes_on_from_where_it_is_and_only_when_its_place_moved() {
        let kept = Cell::new(None);
        let (whole, head) = (at(0., 0., 1000., 800.), at(8., 50., 220., 32.));
        let first = Glide::toward(&kept, whole, head, true);
        assert!(near(first.from, whole) && near(first.to, head));
        // The same place, as another project's tab draws it: no new motion.
        let again = Glide::toward(&kept, whole, at(8.2, 50., 220., 32.), true);
        assert_eq!(again.at, first.at);
        // The list opened round it: from here, not from the window's edges.
        let since = Instant::now() - std::time::Duration::from_secs(2);
        kept.set(Some(Glide { at: since, ..first }));
        let list = at(4., 24., 228., 86.);
        let next = Glide::toward(&kept, whole, list, true);
        assert!(near(next.from, head) && near(next.to, list));
    }

    #[test]
    fn the_card_stands_by_its_place_and_else_in_the_middle() {
        let (card, window) = ((304., 130.), (1400., 900.));
        let by = |side, place| stands(side, place, card, window);
        // A field: under it. One at the window's foot: over it.
        let field = at(600., 10., 200., 28.);
        assert_eq!(by(Side::Beside, Some(field)), (548., 52., Some(From::Top)));
        let foot = at(600., 800., 200., 60.);
        assert_eq!(
            by(Side::Beside, Some(foot)),
            (548., 656., Some(From::Bottom))
        );
        // \u{2318}K's window: at its field, on the right; on the left where there is no room; else under it.
        let list = at(380., 96., 640., 500.);
        assert_eq!(by(Side::Beside, Some(list)), (1034., 96., Some(From::Left)));
        let moved = at(600., 96., 640., 500.);
        assert_eq!(
            by(Side::Beside, Some(moved)),
            (282., 96., Some(From::Right))
        );
        let wide = at(100., 96., 1200., 500.);
        assert_eq!(by(Side::Beside, Some(wide)), (548., 610., Some(From::Top)));
        // No place of its own: the window's middle; over a whole diff, the middle of its foot.
        let room = at(0., 0., 1400., 900.);
        assert_eq!(by(Side::In(room), None), (548., 385., None));
        assert_eq!(by(Side::In(room), Some(room)), (548., 738., None));
        // Few rows are lit: right under them.
        let rows = at(0., 100., 1400., 80.);
        assert_eq!(by(Side::In(room), Some(rows)), (548., 194., None));
    }

    #[test]
    fn a_light_goes_as_far_as_the_rows_and_never_on_none() {
        let view = at(100., 50., 600., 400.);
        assert_eq!(filled(view, None), Some(view));
        assert_eq!(filled(view, Some(gpui::px(900.))), Some(view));
        let few = filled(view, Some(gpui::px(130.)));
        assert_eq!(few, Some(at(100., 50., 600., 80.)));
        assert_eq!(filled(view, Some(gpui::px(50.))), None);
        assert_eq!(filled(at(0., 0., 0., 0.), None), None);
        assert_eq!(
            rows_of(&gpui::ListState::new(
                0,
                gpui::ListAlignment::Top,
                gpui::px(0.)
            )),
            None
        );
    }
}
