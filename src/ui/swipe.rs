//! Back as a gesture (Design round 67, C1 with C1d, approved 2026-12-09; DESKTOP-GAP 17): no back button and no ‹ ›.
//! Two fingers swipe right on a page to go back, left to go forward, and right over a tool window to leave its level; ⌘[ and ⌘] and a mouse's side buttons too. The
//! frame, its header and the menu stay; only the page's content follows the fingers, with resistance, `MOST` at most,
//! and a light grows along the page's edge with the pull, bright at the point of no return. Let go there (or flick):
//! the content fades out where it stands in 50 ms and the page gone to settles in from 8 px in 180 ms; short of it,
//! it springs back. Code scrolled sideways takes the swipe first, and the page goes only from its edge on a new swipe
//! (`artoo_ui_kit::swipe::claim`). Reduce motion makes it a cut. The trackpad ticks at the point of no return, or on
//! a flick that goes from short of it. Not drawn: the scale to 99 % (GPUI scales no element).

use super::Workspace;
use artoo_ui_kit::{motion, px, theme};
use gpui::{
    AnyElement, App, Context, DispatchPhase, HitboxBehavior, MouseButton, NavigationDirection,
    Rgba, ScrollWheelEvent, TouchPhase, WeakEntity, Window, canvas, div, linear_color_stop as stop,
    linear_gradient, prelude::*, relative,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How far the content follows the fingers, at most.
const MOST: f32 = 20.;
/// The fingers' travel to the point of no return.
const POINT: f32 = 120.;
/// The travel that decides a swipe's way: sideways, or a scroll.
const DECIDE: f32 = 6.;
/// A flick: a last step this long goes from half the way.
const FLICK: f32 = 18.;
/// The content fading out where it stands, let go past the point.
const OUT: Duration = Duration::from_millis(50);
/// The page gone to, settling in.
const IN: Duration = Duration::from_millis(180);
/// How far it settles in from.
const FROM: f32 = 8.;
/// Short of the point: the way back.
const BACK: Duration = Duration::from_millis(200);
/// The edge's light keeps this far from the content's top and bottom: past an island's round corner.
const EDGE_INSET: f32 = artoo_ui_kit::ISLAND_RADIUS + 4.;

/// What the fingers are over: the page, or the tool window beside it, where back goes from the level open to its list
/// (the owner, 2026-12-20: no ‹ in its head).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Over {
    Page,
    Tool,
}

/// One swipe and what it leaves moving.
#[derive(Default)]
pub(super) struct Swipe {
    /// Between a swipe's start and its end.
    live: bool,
    /// This swipe went to something else (a scroll, code sideways): the next one may go.
    spent: bool,
    /// The travel before its way is decided.
    sum: (f32, f32),
    /// Pulling: 1 back, −1 forward.
    dir: Option<f32>,
    /// How far the fingers have pulled, in `dir`'s way.
    travel: f32,
    /// The last step, in `dir`'s way.
    last: f32,
    /// Let go short of the point: springing back from (when, travel, dir).
    back: Option<(Instant, f32, f32)>,
    /// Let go past it: fading out from (when, travel, dir).
    out: Option<(Instant, f32, f32)>,
    /// The page gone to, settling in: (when, dir).
    settle: Option<(Instant, f32)>,
    /// The pull reached the point of no return, or a flick goes: the trackpad's tick, once.
    tick: bool,
}

/// How the content is drawn now.
struct Look {
    /// Its offset, right positive.
    dx: f32,
    opacity: f32,
    /// The edge's light, 0…1, and its side: 1 the left.
    light: f32,
    side: f32,
    /// Something still moves: draw the next frame.
    moving: bool,
}

/// The content's offset for `travel`: it follows with resistance, `MOST` at most.
fn follow(travel: f32) -> f32 {
    MOST * (1. - (-travel / (POINT * 0.75)).exp())
}

/// The share of `of` gone since `at`, 0…1.
fn share(at: Instant, of: Duration) -> f32 {
    (at.elapsed().as_secs_f32() / of.as_secs_f32()).clamp(0., 1.)
}

impl Swipe {
    fn look(&mut self) -> Look {
        let still = Look {
            dx: 0.,
            opacity: 1.,
            light: 0.,
            side: 1.,
            moving: false,
        };
        if let Some((at, travel, dir)) = self.out {
            return Look {
                dx: dir * follow(travel),
                opacity: 1. - share(at, OUT),
                light: 1. - share(at, OUT),
                side: dir,
                moving: true,
            };
        }
        if let Some(dir) = self.dir {
            return Look {
                dx: dir * follow(self.travel),
                light: (self.travel / POINT).min(1.),
                side: dir,
                ..still
            };
        }
        if let Some((at, travel, dir)) = self.back {
            let t = share(at, BACK);
            if t >= 1. {
                self.back = None;
            } else {
                let left = 1. - motion::ease_curve(t);
                return Look {
                    dx: dir * follow(travel) * left,
                    light: (travel / POINT).min(1.) * left,
                    side: dir,
                    moving: true,
                    ..still
                };
            }
        }
        if let Some((at, dir)) = self.settle {
            let t = share(at, IN);
            if t >= 1. {
                self.settle = None;
            } else {
                let v = motion::decelerate(t);
                // The page gone to comes on in the fingers' way.
                return Look {
                    dx: -dir * FROM * (1. - v),
                    opacity: v,
                    moving: true,
                    ..still
                };
            }
        }
        still
    }
}

impl Workspace {
    /// Whether there is somewhere to go: back (`true`) or forward. A pinned page shown for another tab goes back to it.
    fn can_go(&self, over: Over, back: bool, cx: &App) -> bool {
        match (over, back) {
            (Over::Tool, back) => back && self.tool_back(cx).is_some(),
            (Over::Page, true) => self.host().is_some() || self.nav.can_back(),
            (Over::Page, false) => self.nav.can_forward(),
        }
    }

    /// The fingers let go past the point, or a mouse's side button pressed, over the page or a tool window: one with no
    /// level open leaves it to the page.
    fn swiped(&mut self, over: Over, back: bool, cx: &mut Context<Self>) {
        match self.tool_back(cx).filter(|_| over == Over::Tool && back) {
            Some(up) => {
                up(cx);
                cx.notify()
            }
            None => self.swipe_go(back, cx),
        }
    }

    /// Back (`true`) or forward, as ⌘[ and ⌘] go.
    pub(super) fn swipe_go(&mut self, back: bool, cx: &mut Context<Self>) {
        match (back, self.host()) {
            (true, Some(host)) => host.update(cx, |host, cx| host.end_visit(cx)),
            (true, None) => self.go_back(cx),
            (false, _) => self.go_forward(cx),
        }
    }

    /// The content of the page or a tool window, `body`, under the gesture: it follows a sideways swipe, its edge lit
    /// with the pull; a mouse's side buttons go back and forward.
    pub(super) fn swipe_frame(
        &self,
        over: Over,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let swipe = match over {
            Over::Page => self.swipe.clone(),
            Over::Tool => self.tool_swipe.clone(),
        };
        let look = swipe.borrow_mut().look();
        let this = cx.weak_entity();
        let moving = look.moving;
        // Under the content, so its listener runs first as a scroll comes in and last as it goes out.
        let hook = canvas(
            move |bounds, window, _| {
                if moving {
                    window.request_animation_frame();
                }
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                    if hitbox.should_handle_scroll(window) {
                        on_wheel(over, &swipe, &this, e, phase, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();
        let light = (look.light > 0.).then(|| {
            let bright = look.light >= 1.;
            let accent = theme::accent();
            // Gone at both ends, brightest in its middle: the line is not cut anywhere (the owner, 2026-12-29).
            let line = |width: f32, alpha: f32| {
                let full = Rgba { a: alpha, ..accent };
                let none = Rgba { a: 0., ..accent };
                let half = |from: Rgba, to: Rgba| {
                    div()
                        .flex_1()
                        .w_full()
                        .bg(linear_gradient(180., stop(from, 0.), stop(to, 1.)))
                };
                div()
                    .absolute()
                    .left(px((3. - width) / 2.))
                    .top(relative((1. - look.light) / 2.))
                    .h(relative(look.light.max(0.05)))
                    .w(px(width))
                    .flex()
                    .flex_col()
                    .child(half(none, full))
                    .child(half(full, none))
            };
            // Past the point of no return, a glow round it.
            let edge = div()
                .size_full()
                .relative()
                .when(bright, |s| s.child(line(9., 0.25)))
                .child(line(3., 0.25 + 0.75 * look.light));
            // Its track keeps inside the content's border: off the island's round corners, a pixel in from its side
            // (the owner, 2026-12-23: the line ran past the border; a clip is square, the corners are not).
            let track = div()
                .absolute()
                .top(px(EDGE_INSET))
                .bottom(px(EDGE_INSET))
                .w(px(3.))
                .child(edge);
            match look.side > 0. {
                true => track.left(px(2.)),
                false => track.right(px(2.)),
            }
        });
        div()
            .id(match over {
                Over::Page => "swipe",
                Over::Tool => "swipe-tool",
            })
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(move |this, _, _, cx| this.swiped(over, true, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(move |this, _, _, cx| this.swiped(over, false, cx)),
            )
            .child(hook)
            .child(
                div()
                    .relative()
                    .left(px(look.dx))
                    .opacity(look.opacity)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body),
            )
            .children(light)
            .into_any_element()
    }
}

/// What a step coming in asks for.
#[derive(Debug, PartialEq)]
enum Step {
    /// Not a pull's: what is under the page has it.
    Pass,
    /// A pull's step, the page's alone.
    Took,
    /// Let go short of the point: the page springs back.
    Back,
    /// Let go past it (or flicked): going, back if positive.
    Go(f32),
}

impl Swipe {
    /// A step coming in (capture): a swipe's start, and a pull's steps and its end.
    fn coming(&mut self, dx: f32, phase: TouchPhase) -> Step {
        if phase == TouchPhase::Started {
            *self = Swipe {
                live: true,
                settle: self.settle,
                ..Swipe::default()
            };
        }
        let ended = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let Some(dir) = self.dir else {
            if ended {
                self.live = false;
            }
            return Step::Pass;
        };
        if !ended {
            let before = self.travel;
            self.last = dx * dir;
            self.travel = (self.travel + dx * dir).max(0.);
            self.tick |= before < POINT && self.travel >= POINT;
            return Step::Took;
        }
        let flick = self.last >= FLICK && self.travel >= POINT / 2.;
        let go = phase == TouchPhase::Ended && (self.travel >= POINT || flick);
        self.tick |= go && self.travel < POINT;
        self.dir = None;
        self.live = false;
        match go {
            true => Step::Go(dir),
            false => {
                self.back = Some((Instant::now(), self.travel, dir));
                Step::Back
            }
        }
    }

    /// A step going out (bubble), that nothing under the page took: it decides the swipe's way. `claimed`: code took
    /// a step of it sideways; `can`: whether there is somewhere to go, back if positive. Whether a pull starts.
    fn going(&mut self, dx: f32, dy: f32, claimed: bool, can: impl FnOnce(f32) -> bool) -> bool {
        if !self.live || self.spent || self.dir.is_some() {
            return false;
        }
        // Code took a step of this swipe sideways: the page waits for a new one.
        if claimed {
            self.spent = true;
            return false;
        }
        self.sum.0 += dx;
        self.sum.1 += dy;
        if self.sum.0.abs().max(self.sum.1.abs()) < DECIDE {
            return false;
        }
        let dir = self.sum.0.signum();
        if self.sum.1.abs() >= self.sum.0.abs() || !can(dir) {
            self.spent = true;
            return false;
        }
        self.dir = Some(dir);
        self.travel = self.sum.0.abs();
        self.back = None;
        true
    }
}

/// A trackpad's scroll over the page. Coming in (capture): a swipe's start, and a pull's steps and its end, which
/// nothing under it scrolls. Going out (bubble): what nothing under it took decides the swipe's way.
fn on_wheel(
    over: Over,
    swipe: &Rc<RefCell<Swipe>>,
    this: &WeakEntity<Workspace>,
    e: &ScrollWheelEvent,
    phase: DispatchPhase,
    window: &mut Window,
    cx: &mut App,
) {
    // A wheel's lines never go back: a trackpad's swipe alone.
    if !e.delta.precise() {
        return;
    }
    let step = e.delta.pixel_delta(px(16.));
    let (dx, dy) = (f32::from(step.x), f32::from(step.y));
    if phase == DispatchPhase::Bubble {
        let claimed = artoo_ui_kit::swipe::take();
        let can = |dir: f32| {
            this.read_with(cx, |this, cx| this.can_go(over, dir > 0., cx))
                .unwrap_or(false)
        };
        if swipe.borrow_mut().going(dx, dy, claimed, can) {
            window.refresh();
        }
        return;
    }
    if e.touch_phase == TouchPhase::Started {
        artoo_ui_kit::swipe::take();
    }
    let step = swipe.borrow_mut().coming(dx, e.touch_phase);
    if std::mem::take(&mut swipe.borrow_mut().tick) {
        tick();
    }
    match step {
        Step::Pass => return,
        Step::Took | Step::Back => {}
        Step::Go(dir) if cx.reduce_motion() => {
            this.update(cx, |this, cx| this.swiped(over, dir > 0., cx))
                .ok();
        }
        Step::Go(dir) => {
            let travel = swipe.borrow().travel;
            swipe.borrow_mut().out = Some((Instant::now(), travel, dir));
            let (swipe, this) = (swipe.clone(), this.clone());
            cx.spawn(async move |cx| {
                cx.background_executor().timer(OUT).await;
                this.update(cx, |this, cx| {
                    {
                        let mut s = swipe.borrow_mut();
                        s.out = None;
                        s.settle = Some((Instant::now(), dir));
                    }
                    this.swiped(over, dir > 0., cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }
    cx.stop_propagation();
    window.refresh();
}

/// The trackpad's tick (Design: "a haptic tick"): a Force Touch trackpad's alignment feedback; nothing elsewhere.
#[cfg(target_os = "macos")]
fn tick() {
    use objc2_app_kit::{
        NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
        NSHapticFeedbackPerformer,
    };
    NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(
        NSHapticFeedbackPattern::Alignment,
        NSHapticFeedbackPerformanceTime::Now,
    );
}

#[cfg(not(target_os = "macos"))]
fn tick() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_follows_with_resistance_and_never_past_its_most() {
        assert_eq!(follow(0.), 0.);
        assert!(follow(POINT / 4.) > follow(POINT / 8.));
        assert!(follow(POINT) < MOST && follow(POINT) > MOST * 0.7);
        assert!(follow(10_000.) <= MOST);
    }

    /// A swipe: its start, then `steps` sideways (and down), each going out untaken.
    fn swiped(steps: &[(f32, f32)], can: bool) -> Swipe {
        let mut s = Swipe::default();
        s.coming(0., TouchPhase::Started);
        for &(dx, dy) in steps {
            if s.coming(dx, TouchPhase::Moved) == Step::Pass {
                s.going(dx, dy, false, |_| can);
            }
        }
        s
    }

    #[test]
    fn the_trackpad_ticks_once_at_the_point_or_on_a_flick() {
        let mut s = swiped(&[(10., 0.), (60., 0.)], true);
        assert!(!s.tick);
        s.coming(60., TouchPhase::Moved);
        assert!(std::mem::take(&mut s.tick));
        s.coming(40., TouchPhase::Moved);
        assert!(!s.tick);
        // A flick from short of the point ticks as it goes; a spring back never.
        let mut s = swiped(&[(10., 0.), (40., 0.), (25., 0.)], true);
        s.coming(0., TouchPhase::Ended);
        assert!(s.tick);
        let mut s = swiped(&[(10., 0.), (20., 0.)], true);
        s.coming(0., TouchPhase::Ended);
        assert!(!s.tick);
    }

    #[test]
    fn a_swipe_right_pulls_back_and_one_down_is_a_scroll() {
        let s = swiped(&[(4., 0.5), (4., 0.5), (30., 0.)], true);
        assert_eq!(s.dir, Some(1.));
        assert!(s.travel > 30.);
        let s = swiped(&[(-5., 0.), (-5., 0.)], true);
        assert_eq!(s.dir, Some(-1.));
        let s = swiped(&[(1., 6.), (30., 0.)], true);
        assert!(s.dir.is_none() && s.spent);
        // Nowhere to go: the swipe is not the page's.
        let s = swiped(&[(10., 0.)], false);
        assert!(s.dir.is_none() && s.spent);
    }

    #[test]
    fn code_that_took_the_swipe_keeps_it_to_its_end() {
        let mut s = Swipe::default();
        s.coming(0., TouchPhase::Started);
        assert!(!s.going(10., 0., true, |_| true));
        assert!(!s.going(40., 0., false, |_| true));
        assert!(s.dir.is_none());
        // A new swipe may go.
        s.coming(0., TouchPhase::Started);
        assert!(s.going(10., 0., false, |_| true));
    }

    #[test]
    fn let_go_past_the_point_it_goes_and_short_of_it_springs_back() {
        let mut s = swiped(&[(10., 0.), (60., 0.), (60., 0.)], true);
        assert_eq!(s.coming(0., TouchPhase::Ended), Step::Go(1.));
        let mut s = swiped(&[(10., 0.), (20., 0.)], true);
        assert_eq!(s.coming(0., TouchPhase::Ended), Step::Back);
        assert!(s.back.is_some() && !s.live);
        // A flick from half the way goes.
        let mut s = swiped(&[(10., 0.), (40., 0.), (25., 0.)], true);
        assert_eq!(s.coming(0., TouchPhase::Ended), Step::Go(1.));
        // The system took the touch: never a go.
        let mut s = swiped(&[(10., 0.), (200., 0.)], true);
        assert_eq!(s.coming(0., TouchPhase::Cancelled), Step::Back);
        // What scrolls on after the fingers lift is not the page's.
        assert_eq!(s.coming(30., TouchPhase::Moved), Step::Pass);
        assert!(!s.going(30., 0., false, |_| true));
    }

    #[test]
    fn a_pull_lights_the_edge_by_the_way_to_the_point() {
        let mut s = Swipe {
            dir: Some(1.),
            travel: POINT / 2.,
            ..Swipe::default()
        };
        let look = s.look();
        assert!((look.light - 0.5).abs() < 1e-6 && look.dx > 0. && !look.moving);
        s.travel = POINT * 2.;
        assert_eq!(s.look().light, 1.);
        s.dir = Some(-1.);
        assert!(s.look().dx < 0. && s.look().side < 0.);
    }
}
