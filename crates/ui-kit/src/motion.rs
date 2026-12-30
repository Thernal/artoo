//! Micro animations (#56, #276: Design's Linear tokens, Material 3 Expressive's springs of round 54), one helper for
//! the app. A pane (`BASE`) moves on the spatial springs, expressive opening and standard shutting; what appears or
//! leaves (`FAST`: a menu, a card, a tooltip, a chevron) on the effects springs. Something that flips between two
//! states (a fold, a width) moves on its spring keyed by a stable id: it does not move when first drawn, and a second
//! flip midway turns it back from where it is. Something that appears (a menu, a card, a toast)
//! plays once from its first frame. Nothing waits for a motion: the state changes at once, only
//! the drawing follows. All of it stops while GPUI's reduce motion is set — macOS Reduce motion,
//! Settings → Appearance → Animations off, or a snapshot, which draws the end state.
//!
//! A snapshot may hold every motion at one share of its way instead (`ARTOO_SNAPSHOT_MOTION_AT`, 0…1): what starts
//! moving after `hold` — which the snapshot calls before its keys, all at rest — is drawn there and stays, whatever
//! the clock says, so the frame is the same on every run.

use gpui::{
    Animation, AnimationExt, AnyElement, App, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, SpringAnimation, SpringConfig, Window,
};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Effects (`--motion-fade-in`): tooltips, cards, menus, pills, chevrons — on the effects springs.
pub const FAST: Duration = Duration::from_millis(crate::tokens::MOTION_FADE_IN_MS);
/// Spatial (`--motion-open`): panes — side sections, the menu of spaces, tool windows, zen — on the spatial springs.
pub const BASE: Duration = Duration::from_millis(crate::tokens::MOTION_OPEN_MS);

// Round 41, loading without a jump (Design `docs/specs/loading-stability.md`): every delay of it in one place to tune.
/// The freshness slot's text cross-fades in the same box.
pub const SLOT_FADE: Duration = Duration::from_millis(150);
/// A read shows the hairline only after this long (a quicker one draws nothing).
pub const HAIRLINE_AFTER: Duration = Duration::from_millis(400);
/// The hairline fades in and out in this time.
pub const HAIRLINE_FADE: Duration = Duration::from_millis(200);
/// One sweep of the hairline's segment across the head.
pub const HAIRLINE_SWEEP: Duration = Duration::from_millis(1200);
/// A read shows the still skeleton only after this long.
pub const SKELETON_AFTER: Duration = Duration::from_millis(200);
/// Once shown, the skeleton stays at least this long (it never flashes).
pub const SKELETON_HOLD: Duration = Duration::from_millis(400);
/// The skeleton fades into the content in this time.
pub const SKELETON_FADE: Duration = Duration::from_millis(150);

/// A notice done in the Inbox: its row's content fades, then the gap closes.
pub const DONE_FADE: Duration = Duration::from_millis(120);
pub const DONE_CLOSE: Duration = Duration::from_millis(160);

/// Settings → Appearance → Animations, shared by every window.
static ON: AtomicBool = AtomicBool::new(true);

/// Keeps Settings' choice and sets GPUI's reduce motion from it, the system's and a snapshot's.
pub fn set(animations: bool, cx: &mut App) {
    ON.store(animations, Relaxed);
    refresh(cx);
}

/// Reads the system's Reduce motion again (the app's beat calls it).
pub fn refresh(cx: &mut App) {
    // A snapshot draws the end state, unless it is asked to show motion midway.
    let snapshot = cfg!(feature = "snapshot")
        && std::env::var_os("ARTOO_SNAPSHOT").is_some()
        && std::env::var_os("ARTOO_SNAPSHOT_MOTION").is_none();
    let still = !ON.load(Relaxed) || snapshot || crate::platform::reduce_motion();
    STILL.store(still, Relaxed);
    cx.set_reduce_motion(still);
}

/// The share of its way a snapshot holds every motion at (`ARTOO_SNAPSHOT_MOTION_AT`, 0…1): the snapshot build's
/// alone, none in any other.
pub fn held() -> Option<f32> {
    #[cfg(feature = "snapshot")]
    {
        static AT: OnceLock<Option<f32>> = OnceLock::new();
        *AT.get_or_init(|| {
            std::env::var_os("ARTOO_SNAPSHOT")?;
            let at = std::env::var("ARTOO_SNAPSHOT_MOTION_AT").ok()?;
            at.trim().parse::<f32>().ok().map(|v| v.clamp(0., 1.))
        })
    }
    #[cfg(not(feature = "snapshot"))]
    None
}

/// Motion is reduced (`refresh`): what `way` draws is at its end.
static STILL: AtomicBool = AtomicBool::new(false);

/// Nothing moves: what closes is gone at once.
pub fn still() -> bool {
    STILL.load(Relaxed) && held().is_none()
}

/// When `hold` was called.
static HOLD: OnceLock<Instant> = OnceLock::new();

/// From now on, a motion that starts is held at `held`'s share of its way; what moved before is at its end. Nothing
/// unless a snapshot holds motion.
pub fn hold() {
    if held().is_some() {
        let _ = HOLD.set(Instant::now());
    }
}

/// Whether what began moving at `at` is still on its way: for its motion's time, or for good once it began after
/// `hold`.
pub(crate) fn on_its_way(at: Instant) -> bool {
    match held() {
        Some(_) => HOLD.get().is_some_and(|from| at >= *from),
        None => at.elapsed() < BASE + Duration::from_millis(80),
    }
}

/// What appears, at share `t` (0…1) of `FAST`: the effects spring coming in (1600, 1), critically damped —
/// x = 1 − (1 + ωt)·e^(−ωt), ω = 40 — reaching its end at 1.
pub fn ease(t: f32) -> f32 {
    let w = crate::tokens::SPRING_FADE_IN.0.sqrt();
    let at = |t: f32| {
        let wt = w * t * FAST.as_secs_f32();
        1. - (1. + wt) * (-wt).exp()
    };
    (at(t.clamp(0., 1.)) / at(1.)).min(1.)
}

/// The CSS cubic Bézier `(0.2, 0, 0.2, 1)` at time `t` (0…1): the old `--motion-ease`, kept for a curve drawn by
/// time alone.
pub fn ease_curve(t: f32) -> f32 {
    bezier((0.2, 0.0), (0.2, 1.0), t.clamp(0., 1.))
}

/// Material 3's emphasized decelerate, `(0.05, 0.7, 0.1, 1)`, at time `t` (0…1): what arrives and settles.
pub fn decelerate(t: f32) -> f32 {
    bezier((0.05, 0.7), (0.1, 1.0), t.clamp(0., 1.))
}

/// The CSS cubic Bézier through (0, 0), `a`, `b`, (1, 1): its height where its x is `t`.
fn bezier(a: (f32, f32), b: (f32, f32), t: f32) -> f32 {
    let at = |p1: f32, p2: f32, s: f32| {
        let r = 1. - s;
        3. * r * r * s * p1 + 3. * r * s * s * p2 + s * s * s
    };
    // The curve's parameter where x is t, by bisection: x grows with it.
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if at(a.0, b.0, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(a.1, b.1, (lo + hi) / 2.)
}

/// What of a spring's way is cut at each end, so it arrives: within 2 % of its target, by 0.23 of
/// `BASE`'s spring — before a mark runs out (`Marks::recent`) and a pane on its way out is dropped.
const TAIL: f32 = 0.02;

/// Where a fold is drawn when its spring is at `v`: 0 and 1 exactly once it is within `TAIL` of
/// them. Its spring alone was 0.7 % short when the pane was dropped — a step of a few pixels at
/// the end (the developer, 2026-10-23).
pub fn settle(v: f32) -> f32 {
    ((v - TAIL) / (1. - 2. * TAIL)).clamp(0., 1.)
}

/// Material 3's spring of (stiffness, damping ratio), mass 1, as GPUI's (`tokens::SPRING_*`).
pub fn m3((stiffness, ratio): (f32, f32)) -> SpringConfig {
    SpringConfig::new(stiffness, 2. * ratio * stiffness.sqrt(), 1.)
}

/// The spring for a motion of `duration` going `opening` (to 1) or shutting: a pane's (`BASE` or longer) the spatial
/// ones — expressive (380, 0.8) opening, standard (700, 0.9) shutting —, the rest the effects ones, (1600, 1) in and
/// (3800, 1) out.
pub fn spring(duration: Duration, opening: bool) -> SpringConfig {
    use crate::tokens::{SPRING_FADE_IN, SPRING_FADE_OUT, SPRING_OPEN, SPRING_SHUT};
    m3(match (duration >= BASE, opening) {
        (true, true) => SPRING_OPEN,
        (true, false) => SPRING_SHUT,
        (false, true) => SPRING_FADE_IN,
        (false, false) => SPRING_FADE_OUT,
    })
}

/// Where what began at `at` is on its way now, 0…1, on `duration`'s spring `opening` or shutting: for what keeps its
/// own motion, not an element's — drawn first in one tab, then in another (a tour while the project changes). It asks
/// for no frame: `under_way` says whether one is needed.
pub fn way(at: Instant, duration: Duration, opening: bool) -> f32 {
    if let Some(share) = held() {
        return if on_its_way(at) { share } else { 1. };
    }
    if STILL.load(Relaxed) {
        return 1.;
    }
    let spring = match (duration >= BASE, opening) {
        (true, true) => crate::tokens::SPRING_OPEN,
        (true, false) => crate::tokens::SPRING_SHUT,
        (false, true) => crate::tokens::SPRING_FADE_IN,
        (false, false) => crate::tokens::SPRING_FADE_OUT,
    };
    settle(sprung(spring, at.elapsed().as_secs_f32()))
}

/// Whether what began at `at` still moves by the clock: its next frame is to be drawn.
pub fn under_way(at: Instant) -> bool {
    held().is_none() && !STILL.load(Relaxed) && on_its_way(at)
}

/// Whether what began to leave at `at` is gone: drawn no more. Held on its way in a snapshot, it stays there.
pub fn gone(at: Instant) -> bool {
    !on_its_way(at)
}

/// The spring of (stiffness, damping ratio), mass 1, let go at 0 toward 1, after `t` seconds.
fn sprung((stiffness, ratio): (f32, f32), t: f32) -> f32 {
    let w = stiffness.sqrt();
    let fall = (-ratio * w * t).exp();
    if ratio >= 1. {
        return 1. - (1. + w * t) * fall;
    }
    let turn = w * (1. - ratio * ratio).sqrt();
    1. - fall * ((turn * t).cos() + ratio * w / turn * (turn * t).sin())
}

/// `element` on its way to on (1) or off (0); `draw` gets where it is, 0…1. Drawn the first time
/// it is where it goes, unless `entering`: then it comes from the other end (a pane just opened,
/// one just closed and drawn on its way out).
pub fn toward<E: IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    on: bool,
    entering: bool,
    duration: Duration,
    draw: impl FnOnce(E, f32) -> E + 'static,
) -> AnyElement {
    let target = if on { 1f32 } else { 0. };
    if held().is_some() {
        let way = Way::To {
            to: target,
            from: entering.then_some(1. - target),
        };
        return Held::new(element, id, way, draw).into_any_element();
    }
    let mut spring = SpringAnimation::new(spring(duration, on)).to(target);
    if entering {
        spring = spring.from(1. - target);
    }
    element
        .with_spring(id, spring, move |e, v| draw(e, settle(v)))
        .into_any_element()
}

/// `element` on its way to `value` (a share, a position); `draw` gets where it is.
pub fn toward_value<E: IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    value: f32,
    duration: Duration,
    draw: impl FnOnce(E, f32) -> E + 'static,
) -> AnyElement {
    if held().is_some() {
        let way = Way::To {
            to: value,
            from: None,
        };
        return Held::new(element, id, way, draw).into_any_element();
    }
    element
        .with_spring(
            id,
            SpringAnimation::new(spring(duration, true)).to(value),
            draw,
        )
        .into_any_element()
}

/// `toward_value`, coming from `from` when first drawn (the rail's marker, from the project before).
pub fn toward_from<E: IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    from: f32,
    value: f32,
    duration: Duration,
    draw: impl FnOnce(E, f32) -> E + 'static,
) -> AnyElement {
    if held().is_some() {
        let way = Way::To {
            to: value,
            from: Some(from),
        };
        return Held::new(element, id, way, draw).into_any_element();
    }
    let spring = SpringAnimation::new(spring(duration, value >= from))
        .to(value)
        .from(from);
    element.with_spring(id, spring, draw).into_any_element()
}

/// When things last opened or closed, to draw them coming and going: a pane closed stays drawn on
/// its way out until its time is up.
#[derive(Default)]
pub struct Marks(HashMap<String, Instant>);

impl Marks {
    pub fn mark(&mut self, key: impl Into<String>) {
        // Held, a mark lasts: what it set moving stays on its way.
        if held().is_none() {
            self.0.retain(|_, at| at.elapsed() < Duration::from_secs(2));
        }
        self.0.insert(key.into(), Instant::now());
    }

    /// Changed within its motion's time.
    pub fn recent(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|at| on_its_way(*at))
    }
}

/// `cx`'s entity drawn again once a motion marked now is over, so it is drawn still.
pub fn redraw_after<T: 'static>(cx: &mut gpui::Context<T>) {
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(BASE + Duration::from_millis(120))
            .await;
        this.update(cx, |_, cx| cx.notify()).ok();
    })
    .detach();
}

/// What each fold was last drawn as, and when one last shut: a fold already shut is not drawn
/// shutting again when a mark it shares with others is set (the developer, 2026-10-23: a click on
/// one agent comment folded the others again, shut as they were).
#[derive(Default)]
pub struct Folds(std::cell::RefCell<HashMap<String, (bool, Option<Instant>)>>);

impl Folds {
    /// Fold `key` drawn `open` now: whether it is on its way shut, open a moment ago.
    pub fn shutting(&self, key: &str, open: bool) -> bool {
        let mut folds = self.0.borrow_mut();
        let (was, shut) = folds.entry(key.to_owned()).or_insert((open, None));
        if *was && !open {
            *shut = Some(Instant::now());
        } else if open {
            *shut = None;
        }
        *was = open;
        shut.is_some_and(on_its_way)
    }
}

/// How soon after its last turn a fold turned again is in a hurry: the time a double click has.
const HURRY: Duration = Duration::from_millis(500);

/// The folders of a tree as they turn, whose rows fade in as one opens and go at once as it shuts. One turned again in
/// a hurry stands as it is, whole: the fade began at nothing at every click, so fast clicks blinked (the owner,
/// 2026-12-29). A folder opened while another's rows still come in leaves those on their way.
#[derive(Default)]
pub struct Turns {
    last: HashMap<String, Turn>,
    count: usize,
}

struct Turn {
    at: Instant,
    /// The fade its opening began, by its number; none when it shut, or stands whole.
    fade: Option<usize>,
}

impl Turns {
    /// Folder `dir` turned now, `open` or shut: whether its rows fade in.
    pub fn turned(&mut self, dir: &str, open: bool) -> bool {
        self.turned_at(dir, open, Instant::now())
    }

    fn turned_at(&mut self, dir: &str, open: bool, at: Instant) -> bool {
        self.last
            .retain(|_, t| at.duration_since(t.at) < Duration::from_secs(2));
        let hurried = (self.last.get(dir)).is_some_and(|t| at.duration_since(t.at) < HURRY);
        let fade = (open && !hurried).then(|| {
            self.count += 1;
            self.count
        });
        self.last.insert(dir.to_owned(), Turn { at, fade });
        fade.is_some()
    }

    /// The fade the row at `path` comes in with: that of the folder above it opened last.
    pub fn fade(&self, path: &str) -> Option<usize> {
        (self.last.iter())
            .filter(|(dir, turn)| {
                on_its_way(turn.at)
                    && path
                        .strip_prefix(dir.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            .max_by_key(|(_, turn)| turn.at)
            .and_then(|(_, turn)| turn.fade)
    }
}

/// `element` coming in: `draw` gets 0 at its first frame, 1 after `duration`, on the curve.
pub fn appear<E: IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    duration: Duration,
    draw: impl Fn(E, f32) -> E + 'static,
) -> AnyElement {
    if held().is_some() {
        return Held::new(element, id, Way::Once, draw).into_any_element();
    }
    element
        .with_animation(id, Animation::new(duration).with_easing(ease), draw)
        .into_any_element()
}

/// `element` played once from its first frame: `draw` gets the share of `duration` gone, 0…1, on no curve (a done
/// row's fade, then its gap closing, each timed by the caller).
pub fn play<E: IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    duration: Duration,
    draw: impl Fn(E, f32) -> E + 'static,
) -> AnyElement {
    if held().is_some() {
        return Held::new(element, id, Way::Once, draw).into_any_element();
    }
    element
        .with_animation(id, Animation::new(duration), draw)
        .into_any_element()
}

/// `glyph` turning, a second a turn, while something goes on; still where motion is reduced (`cx.reduce_motion()`).
pub fn turning(id: impl Into<ElementId>, glyph: gpui::Svg, still: bool) -> AnyElement {
    if still {
        return glyph.into_any_element();
    }
    glyph
        .with_animation(
            id,
            Animation::new(Duration::from_secs(1)).repeat(),
            |glyph, t| {
                glyph.with_transformation(gpui::Transformation::rotate(gpui::radians(
                    t * std::f32::consts::TAU,
                )))
            },
        )
        .into_any_element()
}

/// How a held motion goes.
#[derive(Clone, Copy)]
enum Way {
    /// To `to`: from where it was drawn, or from `from` when first drawn after `hold` (one entering).
    To { to: f32, from: Option<f32> },
    /// 0 to 1 once, from its first frame.
    Once,
}

/// Where a held motion is: from `from` to `to`, at the held share while `moving`, else at `to`.
#[derive(Clone, Copy)]
struct Where {
    from: f32,
    to: f32,
    moving: bool,
}

impl Way {
    /// Where it is now, drawn at `was` last: what starts after `hold` (`holding`) is on its way from there for good,
    /// what started before is at rest.
    fn next(self, was: Option<Where>, holding: bool, share: f32) -> Where {
        match (self, was) {
            (Way::Once, Some(was)) => was,
            (Way::Once, None) => Where {
                from: 0.,
                to: 1.,
                moving: holding,
            },
            (Way::To { to, from }, None) => Where {
                from: from.filter(|_| holding).unwrap_or(to),
                to,
                moving: holding && from.is_some(),
            },
            (Way::To { to, .. }, Some(was)) if was.to != to => Where {
                from: was.at(share),
                to,
                moving: holding,
            },
            (Way::To { .. }, Some(was)) => was,
        }
    }
}

impl Where {
    fn at(&self, share: f32) -> f32 {
        if self.moving {
            mix(self.from, self.to, share)
        } else {
            self.to
        }
    }
}

/// An element whose motion a snapshot holds (`held`): where it came from is kept in its element's state, as GPUI's
/// spring keeps its own, and it is drawn at the held share of the way, frame after frame.
struct Held<E> {
    id: ElementId,
    element: Option<E>,
    way: Way,
    draw: Option<Box<dyn FnOnce(E, f32) -> E>>,
}

impl<E: IntoElement + 'static> Held<E> {
    fn new(
        element: E,
        id: impl Into<ElementId>,
        way: Way,
        draw: impl FnOnce(E, f32) -> E + 'static,
    ) -> Self {
        Held {
            id: id.into(),
            element: Some(element),
            way,
            draw: Some(Box::new(draw)),
        }
    }
}

impl<E: IntoElement + 'static> IntoElement for Held<E> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<E: IntoElement + 'static> Element for Held<E> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let share = held().unwrap_or(1.);
        // What starts before `hold` is at rest at once: the snapshot's views, not its keys.
        let holding = HOLD.get().is_some();
        let way = self.way;
        let element = self.element.take().expect("drawn once");
        let draw = self.draw.take().expect("drawn once");
        let state = |was: Option<Where>| way.next(was, holding, share);
        match global_id {
            Some(id) => window.with_element_state(id, |was: Option<Where>, window| {
                let now = state(was);
                let mut element = draw(element, now.at(share)).into_any_element();
                ((element.request_layout(window, cx), element), now)
            }),
            None => {
                let mut element = draw(element, state(None).at(share)).into_any_element();
                (element.request_layout(window, cx), element)
            }
        }
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        element: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        element: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

/// A still skeleton in place of "Loading…" (#56, 18): `lines` tints of code-like lengths. Never
/// a pulse or a shimmer (Design's loading-stability spec); `fresh::skeleton_phase` times when it shows.
pub fn shimmer(id: impl Into<ElementId>, lines: usize) -> gpui::AnyElement {
    use gpui::{div, prelude::*};
    const WIDTHS: [f32; 7] = [0.62, 0.48, 0.71, 0.36, 0.55, 0.67, 0.42];
    breathe(
        id,
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(super::px(10.))
            .children((0..lines).map(|n| {
                div()
                    .h(super::px(10.))
                    .w(gpui::relative(WIDTHS[n % WIDTHS.len()]))
                    .rounded(super::px(4.))
                    .bg(super::theme::hover())
            })),
    )
}

/// Bars in place of what is being read (a list's rows, a field's values), so a page that is still
/// reading never reads as empty. They stand still: the spec says never shimmer or pulse. `_id` is kept
/// for the callers.
pub fn breathe(_id: impl Into<ElementId>, bars: gpui::Div) -> gpui::AnyElement {
    use gpui::prelude::*;
    bars.into_any_element()
}

/// `from` to `to` at `v`.
pub fn mix(from: f32, to: f32, v: f32) -> f32 {
    from + (to - from) * v
}

/// Something that folds open and shut (#110; the developer, 2026-10-23: every fold moves, in size and in alpha):
/// it grows from nothing to the height its content was last drawn at (`heights`), fading in, and back the same
/// way. `moving` while the mark its toggle set is fresh; shut and still (`folds`), it is not drawn. Open and still,
/// it takes whatever height its content has.
pub fn folding(
    folds: &Folds,
    heights: &crate::room::Heights,
    moving: bool,
    key: impl Into<String>,
    open: bool,
    content: impl IntoElement + 'static,
) -> Option<gpui::AnyElement> {
    use gpui::{div, prelude::*};
    let key: String = key.into();
    // Shut, it is drawn only on its way there; open, it comes in while its mark is fresh.
    let shutting = folds.shutting(&key, open);
    if !open && !shutting {
        return None;
    }
    let height = heights.get(&key);
    let inner = div()
        .relative()
        .flex_none()
        .child(content)
        .child(heights.measure(key.clone()));
    Some(
        toward(
            div().flex_none().overflow_hidden().child(inner),
            gpui::SharedString::from(format!("folding-{key}")),
            open,
            moving,
            BASE,
            move |fold, v| {
                // Not yet measured, it starts from nothing; open and still, it is free.
                let fold = if v >= 0.999 {
                    fold
                } else {
                    // Measured as drawn, the interface's size in it already.
                    fold.max_h(gpui::px(height * v))
                };
                fold.opacity(v)
            },
        )
        .into_any_element(),
    )
}

/// One thing that becomes another in its place: a quiet line the field it opens (`on`), and back. The box goes from the
/// height of the one to the other's (`heights`) as `now` fades in; `was`, what leaves, fades out over it where the
/// caller still has it. Still, `now` alone, as tall as it is.
pub fn swap(
    heights: &crate::room::Heights,
    key: impl Into<String>,
    on: bool,
    now: impl IntoElement + 'static,
    was: Option<AnyElement>,
) -> AnyElement {
    use gpui::{div, prelude::*};
    let key: String = key.into();
    let side = |on: bool| format!("{key}-{}", if on { "open" } else { "shut" });
    let (from, to) = (heights.get(&side(!on)), heights.get(&side(on)));
    let now = div()
        .relative()
        .flex_none()
        .w_full()
        .child(now)
        .child(heights.measure(side(on)));
    toward(
        div().relative().w_full().flex().flex_col(),
        gpui::SharedString::from(format!("swap-{key}")),
        on,
        false,
        BASE,
        move |el, v| {
            let share = if on { v } else { 1. - v };
            if share >= 0.999 {
                return el.child(now);
            }
            // Measured as drawn; one not measured yet starts at the height of what it follows.
            let to = if to > 0. { to } else { from };
            el.overflow_hidden()
                .when(from > 0., |el| el.h(gpui::px(mix(from, to, share))))
                .child(now.opacity(share.clamp(0., 1.)))
                .children(was.map(|was| {
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .opacity((1. - 2. * share).clamp(0., 1.))
                        .child(was)
                }))
        },
    )
}

/// `swap` between two that share their first line, a discussion's Reply… and the reply written there: only the box
/// moves, over `now` as it will stand. A cross-fade had both half gone midway, and the words blinked at every click in
/// and out (the owner, 2026-12-29). `was`, the reply on its way out, stays under the line until the box has closed over
/// it: its hint is the line's own words, so it fades in its second half alone.
pub fn grow(
    heights: &crate::room::Heights,
    key: impl Into<String>,
    on: bool,
    now: impl IntoElement + 'static,
    was: Option<AnyElement>,
) -> AnyElement {
    use gpui::{div, prelude::*};
    let key: String = key.into();
    let side = |on: bool| format!("{key}-{}", if on { "open" } else { "shut" });
    let (from, to) = (heights.get(&side(!on)), heights.get(&side(on)));
    let now = div()
        .relative()
        .flex_none()
        .w_full()
        .child(now)
        .child(heights.measure(side(on)));
    toward(
        div().relative().w_full().flex().flex_col(),
        gpui::SharedString::from(format!("grow-{key}")),
        on,
        false,
        BASE,
        move |el, v| {
            let share = if on { v } else { 1. - v };
            if share >= 0.999 || from <= 0. {
                return el.child(now);
            }
            // Measured as drawn; one not measured yet starts at the height of what it follows.
            let to = if to > 0. { to } else { from };
            el.overflow_hidden()
                .h(gpui::px(mix(from, to, share)))
                .children(was.map(|was| {
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .opacity((2. - 2. * share).clamp(0., 1.))
                        .child(was)
                }))
                .child(now)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_turned_in_a_hurry_stands_whole_and_leaves_anothers_rows_on_their_way() {
        let (mut turns, now) = (Turns::default(), Instant::now());
        assert!(turns.turned_at("a", true, now));
        let a = turns.fade("a/x.rs");
        assert!(a.is_some() && turns.fade("ab/x.rs").is_none() && turns.fade("a").is_none());
        // One inside it: its own rows come in anew, the others go on.
        assert!(turns.turned_at("a/b", true, now + Duration::from_millis(1)));
        assert_eq!(turns.fade("a/x.rs"), a);
        assert_ne!(turns.fade("a/b/y.rs"), a);
        // Shut and open again at once: nothing fades.
        assert!(!turns.turned_at("a", false, now + Duration::from_millis(100)));
        assert!(!turns.turned_at("a", true, now + Duration::from_millis(200)));
        assert_eq!(turns.fade("a/x.rs"), None);
        // Left alone for a while, it comes in as at first.
        assert!(turns.turned_at("a", true, now + Duration::from_millis(900)));
    }

    #[test]
    fn a_spring_by_the_clock_starts_at_rest_and_arrives_in_its_time() {
        use crate::tokens::{SPRING_FADE_IN, SPRING_FADE_OUT, SPRING_OPEN, SPRING_SHUT};
        let end = (BASE + Duration::from_millis(80)).as_secs_f32();
        for spring in [SPRING_OPEN, SPRING_SHUT, SPRING_FADE_IN, SPRING_FADE_OUT] {
            assert!(settle(sprung(spring, 0.)) == 0.);
            assert!(settle(sprung(spring, end)) > 0.99, "{spring:?}");
        }
    }

    #[test]
    fn the_curve_starts_slow_ends_settled_and_leads_the_clock() {
        assert!(ease(0.).abs() < 1e-4 && (ease(1.) - 1.).abs() < 1e-4);
        // An ease-out: past three quarters of the way at half the time.
        assert!(ease(0.5) > 0.75, "{}", ease(0.5));
        let mut last = 0.;
        for i in 1..=20 {
            let v = ease(i as f32 / 20.);
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn turned_around_midway_it_goes_back_from_where_it_is() {
        // Folding, then unfolding a moment later: no jump, and it heads back at once.
        let config = spring(BASE, true);
        let rest = gpui::SpringState {
            position: 1.,
            velocity: 0.,
        };
        let midway = config.step(rest, 0., 0.05);
        assert!(
            midway.position > 0.1 && midway.position < 0.9,
            "{}",
            midway.position
        );
        let next = config.step(midway, 1., 1. / 120.);
        assert!((next.position - midway.position).abs() < 0.1);
        let later = config.step(midway, 1., 0.1);
        assert!(later.position > midway.position);
        let end = config.step(midway, 1., BASE.as_secs_f32() * 2.);
        assert!((end.position - 1.).abs() < 0.02, "{}", end.position);
    }

    #[test]
    fn a_fold_is_at_its_end_before_its_mark_runs_out() {
        // Dropped at the mark's end, a pane on its way out must already be nothing (and one on
        // its way in all there): no step at the end.
        let end = BASE + Duration::from_millis(60);
        for (from, to) in [(1., 0.), (0., 1.)] {
            let config = spring(BASE, to == 1.);
            let at = config.step(
                gpui::SpringState {
                    position: from,
                    velocity: 0.,
                },
                to,
                end.as_secs_f32(),
            );
            assert_eq!(settle(at.position), to, "{}", at.position);
        }
        // Midway it still moves, and the cut makes no jump at the start.
        assert!(settle(0.5) > 0.49 && settle(0.5) < 0.51);
        assert_eq!(settle(0.), 0.);
    }

    #[test]
    fn a_fold_shut_before_is_not_shut_again() {
        let folds = Folds::default();
        // Shut from the start: never on its way shut.
        assert!(!folds.shutting("a", false));
        // Open, then shut: on its way for the motion's time, then not.
        assert!(!folds.shutting("b", true));
        assert!(folds.shutting("b", false));
        assert!(folds.shutting("b", false));
        folds.0.borrow_mut().get_mut("b").unwrap().1 = Some(Instant::now() - BASE * 2);
        assert!(!folds.shutting("b", false));
    }

    #[test]
    fn a_held_motion_starts_after_hold_and_stays_at_its_share() {
        let (on, off) = (
            Way::To { to: 1., from: None },
            Way::To { to: 0., from: None },
        );
        // First drawn, it is where it goes, held or not.
        let first = on.next(None, true, 0.25);
        assert_eq!(first.at(0.25), 1.);
        // Turned off before `hold`: at rest at once.
        assert_eq!(off.next(Some(first), false, 0.25).at(0.25), 0.);
        // After it: a quarter of the way from 1 to 0, and there frame after frame.
        let moving = off.next(Some(first), true, 0.25);
        assert_eq!(moving.at(0.25), 0.75);
        assert_eq!(off.next(Some(moving), true, 0.25).at(0.25), 0.75);
        // Turned back midway, it goes back from where it is.
        assert_eq!(on.next(Some(moving), true, 0.5).from, 0.5);
        // One entering comes from its other end; one appearing from nothing, unless it came before `hold`.
        let entering = Way::To {
            to: 1.,
            from: Some(0.),
        };
        assert_eq!(entering.next(None, true, 0.25).at(0.25), 0.25);
        assert_eq!(entering.next(None, false, 0.25).at(0.25), 1.);
        assert_eq!(Way::Once.next(None, true, 0.25).at(0.25), 0.25);
        assert_eq!(Way::Once.next(None, false, 0.25).at(0.25), 1.);
    }

    #[test]
    fn a_mark_lasts_its_motion() {
        let mut marks = Marks::default();
        assert!(!marks.recent("side"));
        marks.mark("side");
        assert!(marks.recent("side") && !marks.recent("tool"));
        marks.0.insert("side".into(), Instant::now() - BASE * 2);
        assert!(!marks.recent("side"));
    }

    #[test]
    fn the_springs_are_material_3s_and_settle_in_their_time() {
        let start = gpui::SpringState {
            position: 0.,
            velocity: 0.,
        };
        for (duration, opening, ratio) in [
            (BASE, true, 0.8),
            (BASE, false, 0.9),
            (FAST, true, 1.),
            (FAST, false, 1.),
        ] {
            let config = spring(duration, opening);
            let (_, zeta) = config.canonical();
            assert!((zeta - ratio).abs() < 1e-3, "{zeta}");
            // Within 2 % of its end, after its token's time (`--motion-*`).
            let end = config.step(start, 1., duration.as_secs_f32());
            assert!((end.position - 1.).abs() < 0.02, "{}", end.position);
        }
        assert_eq!(ease(0.), 0.);
        assert_eq!(ease(1.), 1.);
        assert!(ease(0.5) > 0.9);
    }
}
