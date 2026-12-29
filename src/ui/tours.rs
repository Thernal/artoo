//! Tours of what a new person would not find, each done by them (Design round 105): the keys of what is on screen, a
//! review file by file, a comment written to the agent, the project changed by ⌃ + scroll. Each comes on its own once,
//! where it belongs, one a day at most (`artoo_ui_kit::tour`), and again from ⌘K.
//!
//! Nothing here acts: the keys are the app's own and do what they always do — a comment sent is sent —, the tour looks
//! at what came of them. It is the window's, not a tab's: changing the project goes from one tab to another.

use super::Workspace;
use super::composer::Target;
use artoo_core::{platform, storage};
use artoo_ui_kit::{keys, motion, tour};
use gpui::{AnyElement, App, Bounds, Context, Pixels, Window, WindowId, canvas, point, prelude::*};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// How long a step's tick stays.
const DONE: Duration = Duration::from_millis(1100);
/// How often it looks at what came of the keys.
const LOOK: Duration = Duration::from_millis(80);
/// Its place is on screen this long before it comes on its own.
const SETTLE: Duration = Duration::from_millis(900);
/// The day Artoo was first opened (`storage::PANEL`), in days.
const FIRST: &str = "first-day";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// ⌥ tapped twice shows every key: from the second day on.
    Keys,
    /// N to the next change, V viewed and on: a request's changes, of more than one file.
    Review,
    /// A comment on a line written to the agent: a diff on screen while an agent works here.
    Agent,
    /// ⌃ + scroll over the project's name: once there is a second project.
    Projects,
    /// ⌥↓ to the next request: the first one viewed to its last file (the owner, 2026-12-29).
    Next,
    /// ⌘V with a screenshot copied: the first comment begun while one is (the owner, 2026-12-29).
    Paste,
    /// ⌘K, then ⇥ through what it found (the owner, 2026-12-29): from the second day on.
    Search,
}

/// What a person did that nothing on screen would tell of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Did {
    Change,
    Viewed,
}

impl Kind {
    /// Those that come by themselves where their place is; the others are asked for as it happens (`tour_due`).
    const ALL: [Kind; 5] = [
        Kind::Projects,
        Kind::Review,
        Kind::Agent,
        Kind::Keys,
        Kind::Search,
    ];

    /// What keeps that it was shown.
    fn seen_key(self) -> &'static str {
        match self {
            Kind::Keys => "keys-tour",
            Kind::Review => "review-tour",
            Kind::Agent => "agent-tour",
            Kind::Projects => "projects-tour",
            Kind::Next => "next-tour",
            Kind::Paste => "paste-tour",
            Kind::Search => "search-tour",
        }
    }

    fn steps(self) -> usize {
        match self {
            Kind::Keys | Kind::Projects | Kind::Next | Kind::Paste => 1,
            Kind::Review | Kind::Search => 2,
            Kind::Agent => 4,
        }
    }

    /// Step `at` as it is said: its title, its words, its keys (with the modifier each is), where its card stands.
    fn says(self, at: usize) -> Says {
        let (alt, cmd, ctrl, enter) = match platform::MAC {
            true => ("⌥", "⌘", "⌃", "↵"),
            false => ("Alt", "Ctrl", "Ctrl", "Enter"),
        };
        let (title, text, keys, side) = match (self, at) {
            (Kind::Keys, _) => (
                "See every key",
                Some("Tap it twice."),
                vec![(alt, Hold::Alt), (alt, Hold::Alt)],
                Side::In,
            ),
            (Kind::Review, 0) => (
                "Go to the next change",
                None,
                vec![("N", Hold::None)],
                Side::In,
            ),
            (Kind::Review, _) => (
                "Done with this file",
                Some("It is marked viewed, and the next one opens."),
                vec![("V", Hold::None)],
                Side::In,
            ),
            (Kind::Agent, 0) => (
                "Comment on a line",
                Some("The arrows move it, ⇧ takes several."),
                vec![("C", Hold::None), (enter, Hold::None)],
                Side::In,
            ),
            (Kind::Agent, 1) => (
                "Ask your agent instead",
                Some("It switches who reads the comment."),
                vec![("Tab", Hold::None)],
                Side::Beside,
            ),
            (Kind::Agent, 2) => (
                "Say what to do, and send it",
                None,
                vec![(cmd, Hold::Secondary), (enter, Hold::None)],
                Side::Beside,
            ),
            (Kind::Agent, _) => (
                "It answers under your line",
                Some("And in the Inbox, when you are elsewhere."),
                Vec::new(),
                Side::Beside,
            ),
            (Kind::Projects, _) => (
                "Change project",
                Some("With the pointer on its name."),
                vec![(ctrl, Hold::Control), ("scroll", Hold::None)],
                Side::Beside,
            ),
            (Kind::Next, _) => (
                "On to the next request",
                Some("The next one waiting for you opens."),
                vec![(alt, Hold::Alt), ("\u{2193}", Hold::None)],
                Side::In,
            ),
            (Kind::Search, 0) => (
                "Find anything",
                Some("Files, commits, requests, and every command."),
                vec![(cmd, Hold::Secondary), ("K", Hold::None)],
                Side::Beside,
            ),
            (Kind::Search, _) => (
                "Move through its tabs",
                Some("With something typed, it goes to the next one that found it."),
                vec![("Tab", Hold::None)],
                Side::In,
            ),
            (Kind::Paste, _) => (
                "Paste your screenshot",
                Some("The image you copied goes with the comment."),
                vec![(cmd, Hold::Secondary), ("V", Hold::None)],
                Side::Beside,
            ),
        };
        Says {
            title,
            text,
            keys,
            side,
        }
    }
}

struct Says {
    title: &'static str,
    text: Option<&'static str>,
    keys: Vec<(&'static str, Hold)>,
    side: Side,
}

/// Where a step's card stands: at what it lights, or at the foot of its place's room (`tour::Side`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Beside,
    In,
}

/// What a step lights, None where it is about no one place, and the room its card stands in.
#[derive(Clone, Copy)]
struct Place {
    lit: Option<Bounds<Pixels>>,
    room: Bounds<Pixels>,
}

/// The modifier a key on the card is: it goes down with the hand's.
#[derive(Clone, Copy)]
enum Hold {
    None,
    Alt,
    Control,
    Secondary,
}

/// What was so as a step came.
#[derive(Default)]
struct Was {
    project: Option<u64>,
    request: Option<u64>,
    attached: usize,
    notes: usize,
    /// The tab ⌘K was on.
    tab: Option<&'static str>,
    did: Option<Did>,
}

struct Running {
    kind: Kind,
    window: WindowId,
    step: usize,
    done: Option<Instant>,
    leaving: Option<Instant>,
    /// The project on screen, and since when: scrolled on, the tour waits.
    on: (Option<u64>, Instant),
    was: Was,
    from: Option<Place>,
    place: Option<Place>,
    drawn: tour::Drawn,
    /// A snapshot's: it stays at its step.
    still: bool,
}

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
    /// The one that may come, and since when its place is there.
    static WAITS: Cell<Option<(Kind, Instant)>> = const { Cell::new(None) };
    /// The comment's box, as last drawn; sent, its card.
    static BOX: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
    /// The comment the tour had sent.
    static SENT: Cell<Option<u64>> = const { Cell::new(None) };
}

/// The person did `what` (`Did`).
pub(super) fn did(what: Did) {
    RUNNING.with_borrow_mut(|r| {
        if let Some(r) = r {
            r.was.did = Some(what);
        }
    });
}

/// The tour on screen ends; whether one was.
pub(super) fn leave() -> bool {
    RUNNING.with_borrow_mut(|r| match r {
        Some(r) if r.leaving.is_none() => {
            r.leaving = Some(Instant::now());
            true
        }
        _ => false,
    })
}

/// Keeps where the comment's box is drawn.
pub(super) fn box_here() -> impl IntoElement {
    canvas(|b, _, _| BOX.set(Some(b)), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

/// Comment `id` is the one the tour had sent: its card keeps where it is drawn (`box_here`).
pub(super) fn sent(id: u64) -> bool {
    SENT.get() == Some(id)
}

fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400)
}

/// Artoo was opened on an earlier day than this one; the first time it is asked it keeps the day.
fn second_day() -> bool {
    let first = storage::value(storage::PANEL, FIRST, storage::PANEL);
    match first.and_then(|d| d.parse::<u64>().ok()) {
        Some(day) => today() > day,
        None => {
            storage::set_value(storage::PANEL, FIRST, &today().to_string());
            false
        }
    }
}

fn seen(kind: Kind) -> bool {
    storage::value(storage::PANEL, kind.seen_key(), storage::PANEL).is_some()
}

/// `kind` was never shown.
pub(super) fn never(kind: Kind) -> bool {
    !seen(kind)
}

impl Workspace {
    /// The window's project on screen, by its tab.
    fn project_on(&self) -> Option<u64> {
        self.tabs.borrow().iter().find(|t| t.active).map(|t| t.id)
    }

    fn agent_works_here(&self, cx: &App) -> bool {
        let listening = self.agents.listening(cx);
        (self.agents.chats(cx).iter()).any(|c| listening.contains(&c.session))
    }

    /// `kind`'s place is on screen: it can be done now.
    pub(super) fn tour_fits(&self, kind: Kind, cx: &App) -> bool {
        let files = || self.shown_diff(cx).as_ref().map_or(0, |d| d.files.len());
        let on_diff = || self.diff_on_screen(cx) && self.compose.is_none();
        match kind {
            Kind::Keys | Kind::Search => true,
            Kind::Review => on_diff() && self.showing_request(cx) && files() > 1,
            Kind::Agent => on_diff() && files() > 0 && self.agent_works_here(cx),
            Kind::Projects => self.tabs.borrow().len() > 1 && shell_head().is_some(),
            // ⌥↓ works on any page: asked for from ⌘K, it needs only a request to go to (the owner, 2026-12-29: it
            // said to open a request's Changes with them open, as no other one waited).
            Kind::Next => self.compose.is_none() && self.next_request(cx).is_some(),
            Kind::Paste => self.compose.is_some() && self.compose_takes_files(),
        }
    }

    /// Asked on each frame nothing else is up: the first tour not shown yet whose place is here comes, once it was
    /// there a moment, a day at least after the one before.
    pub(super) fn tour_may_come(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let quiet = !self.settings_open
            && !self.setup_open(cx)
            && !self.overlay_open()
            && !self.ctx_menu.read(cx).is_open()
            && self.root.is_some();
        if !quiet
            || RUNNING.with_borrow(Option::is_some)
            || std::env::var_os("ARTOO_SNAPSHOT").is_some()
            || cfg!(test)
        {
            return;
        }
        let kind = (Kind::ALL.into_iter()).find(|&k| {
            self.tour_fits(k, cx)
                && !seen(k)
                && (!matches!(k, Kind::Keys | Kind::Search) || second_day())
        });
        let Some(kind) = kind.filter(|_| tour::may_come()) else {
            return WAITS.set(None);
        };
        match WAITS.get() {
            Some((of, since)) if of == kind => {
                if since.elapsed() >= SETTLE {
                    WAITS.set(None);
                    tour::came();
                    self.start_tour(kind, 0, false, window, cx);
                }
            }
            _ => {
                WAITS.set(Some((kind, Instant::now())));
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(SETTLE + Duration::from_millis(30))
                        .await;
                    this.update(cx, |_, cx| cx.notify()).ok();
                })
                .detach();
            }
        }
    }

    fn attached(&self) -> usize {
        self.compose.as_ref().map_or(0, |c| c.attachments.len())
    }

    /// `kind` comes at the next frame, when it was never shown and no other is on; whether it does.
    pub(super) fn tour_due(&mut self, kind: Kind) -> bool {
        let due = !seen(kind)
            && RUNNING.with_borrow(Option::is_none)
            && !storage::snapshot_run()
            && !cfg!(test);
        if due {
            self.tour_due = Some(kind);
        }
        due
    }

    /// The one due begins.
    pub(super) fn tour_begins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(kind) = self.tour_due.take()
            && self.tour_fits(kind, cx)
        {
            tour::came();
            self.start_tour(kind, 0, false, window, cx);
        }
    }

    /// The last file of the diff on screen was marked: the first time ⌥↓ is shown on it, from then on a notification
    /// says the review is done (the owner, 2026-12-29: no card with buttons over the diff). What waits to be sent
    /// keeps its button.
    pub(super) fn say_done(&mut self, cx: &mut Context<Self>) {
        let Some(files) = self.rv().done(cx) else {
            return;
        };
        self.rv().close_done(cx);
        let files = super::plural(files, "file");
        let request = self
            .current_request(cx)
            .filter(|_| self.showing_request(cx));
        let Some(iid) = request else {
            let toast = artoo_shell_api::Toast::new(format!("All {files} viewed")).success();
            return self.show_toast(toast, cx);
        };
        let (pending, next) = (self.request_drafts(cx).len(), self.next_request(cx));
        if pending == 0 && next.is_some() && self.tour_due(Kind::Next) {
            return cx.notify();
        }
        let toast = artoo_shell_api::Toast::new(format!(
            "All {files} of {} viewed",
            super::words::number(iid)
        ))
        .success();
        let toast = match (pending, next) {
            (0, Some(_)) => toast.about(match platform::MAC {
                true => "⌥↓ opens the next one",
                false => "Alt+↓ opens the next one",
            }),
            (0, None) => toast.about("Nothing left to review"),
            (n, _) => toast
                .about(format!("{} not sent yet", super::plural(n, "comment")))
                .button("Submit review", super::SubmitReview),
        };
        self.show_toast(toast, cx);
    }

    /// `kind` from ⌘K: where it cannot be done, it says what it is for.
    pub(super) fn try_tour(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        if self.tour_fits(kind, cx) {
            return self.start_tour(kind, 0, false, window, cx);
        }
        let why = match kind {
            Kind::Keys | Kind::Search => return,
            Kind::Review => "Open a merge request's Changes with more than one file first",
            Kind::Agent => "Open a diff in a project an agent works in first",
            Kind::Projects => "Open a second project first",
            Kind::Next if self.compose.is_some() => "Finish the comment you are writing first",
            Kind::Next => "No other merge request in the list waits for you now",
            Kind::Paste => "Start a comment first",
        };
        self.toast_info(why.into(), cx);
    }

    /// `kind` begins at `step`; `still`, a snapshot's, stays there.
    pub(super) fn start_tour(
        &mut self,
        kind: Kind,
        step: usize,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !still && !seen(kind) {
            storage::set_value(storage::PANEL, kind.seen_key(), "seen");
        }
        let running = Running {
            kind,
            window: window.window_handle().window_id(),
            step: step.min(kind.steps() - 1),
            done: None,
            leaving: None,
            on: (self.project_on(), Instant::now()),
            was: self.tour_was(cx),
            from: None,
            place: None,
            drawn: Default::default(),
            still,
        };
        RUNNING.set(Some(running));
        SENT.set(None);
        cx.spawn(async move |_, cx| {
            while RUNNING.with_borrow(Option::is_some) {
                cx.background_executor().timer(LOOK).await;
                cx.update(|cx| cx.refresh_windows());
            }
        })
        .detach();
        cx.notify();
    }

    fn tour_was(&self, cx: &App) -> Was {
        Was {
            project: self.project_on(),
            request: self.current_request(cx),
            attached: self.attached(),
            notes: self.comments(cx).len(),
            tab: self.palette_tab(cx),
            did: None,
        }
    }

    /// Where the step's place is now. A light is on what the step is about and never on an empty part of the window:
    /// what is about no one place (every key, the next request) dims all of it (the owner, 2026-12-29).
    fn tour_place(&self, r: &Running, window: &Window, cx: &App) -> Option<Place> {
        let room = Bounds::new(point(gpui::px(0.), gpui::px(0.)), window.viewport_size());
        let at = |b: Bounds<Pixels>, out: f32| Place {
            lit: Some(b.dilate(gpui::px(out))),
            room,
        };
        match (r.kind, r.step) {
            (Kind::Keys | Kind::Next, _) => Some(Place { lit: None, room }),
            (Kind::Search, 0) => Some(Place {
                lit: artoo_shell::search_bounds().map(|b| b.dilate(gpui::px(4.))),
                room,
            }),
            (Kind::Search, _) => artoo_shell::palette_bounds().map(|b| at(b, 0.)),
            (Kind::Projects, _) => shell_head().map(|b| at(b, 0.)),
            (Kind::Agent, 1..) if BOX.get().is_some() => BOX.get().map(|b| at(b, 6.)),
            (Kind::Paste, _) => BOX.get().map(|b| at(b, 6.)),
            (Kind::Agent, 1 | 2) => None,
            _ => {
                let list = self.diff_list(cx);
                Some(Place {
                    lit: tour::rows_of(&list),
                    room: list.viewport_bounds(),
                })
            }
        }
    }

    /// What the step waits for was done.
    fn tour_done(&self, r: &Running, cx: &App) -> bool {
        let compose = self.compose.as_ref();
        match (r.kind, r.step) {
            (Kind::Keys, _) => keys::held().is_some(),
            (Kind::Review, 0) => r.was.did == Some(Did::Change),
            (Kind::Review, _) => r.was.did == Some(Did::Viewed),
            (Kind::Agent, 0) => compose.is_some(),
            (Kind::Agent, 1) => {
                compose.is_some_and(|c| matches!(c.target, Target::Agent | Target::ThreadNote(_)))
            }
            (Kind::Agent, 2) => compose.is_none() && self.comments(cx).len() > r.was.notes,
            // It only says something: Done ends it.
            (Kind::Agent, _) => false,
            (Kind::Projects, _) => self.project_on() != r.was.project,
            (Kind::Next, _) => self.current_request(cx) != r.was.request,
            (Kind::Paste, _) => self.attached() > r.was.attached,
            (Kind::Search, 0) => self.palette_open(cx),
            (Kind::Search, _) => {
                let tab = self.palette_tab(cx);
                tab.is_some() && tab != r.was.tab
            }
        }
    }

    /// The step can be done no more: its comment was let go, its diff left.
    fn tour_lost(&self, r: &Running, cx: &App) -> bool {
        match (r.kind, r.step) {
            (Kind::Agent, 1 | 2) | (Kind::Paste, _) => self.compose.is_none(),
            (Kind::Next, _) => self.next_request(cx).is_none(),
            (Kind::Search, 1) => !self.palette_open(cx),
            (Kind::Agent | Kind::Review, _) => !self.diff_on_screen(cx),
            _ => false,
        }
    }

    /// Looks at what came of the keys, and goes on.
    fn tour_look(&self, r: &mut Running, window: &Window, cx: &App) {
        if r.on.0 != self.project_on() {
            r.on = (self.project_on(), Instant::now());
        }
        let place = self.tour_place(r, window, cx);
        if place.is_some() && (r.done.is_none() || r.kind == Kind::Projects) {
            r.place = place;
        }
        if r.still {
            return;
        }
        let Some(at) = r.done else {
            if self.tour_done(r, cx) {
                r.done = Some(Instant::now());
            } else if self.tour_lost(r, cx) {
                r.leaving = Some(Instant::now());
            }
            return;
        };
        if at.elapsed() < DONE || r.kind == Kind::Projects && r.on.1.elapsed() < DONE {
            return;
        }
        if r.step + 1 == r.kind.steps() {
            r.leaving = Some(Instant::now());
            return;
        }
        r.step += 1;
        r.done = None;
        r.was = self.tour_was(cx);
        r.from = r.place.take();
        if (r.kind, r.step) == (Kind::Agent, 3) {
            SENT.set(self.comments(cx).iter().map(|c| c.id).max());
            BOX.set(None);
        }
        // The comment goes to the agent already: nothing to switch.
        if (r.kind, r.step) == (Kind::Agent, 1) && self.tour_done(r, cx) {
            r.step += 1;
        }
        r.place = self.tour_place(r, window, cx);
    }

    /// The tour over the window, when one is on.
    pub(super) fn tour_layer(&mut self, window: &mut Window, cx: &App) -> Option<AnyElement> {
        let here = window.window_handle().window_id();
        let mut r = RUNNING.with_borrow_mut(|r| r.take_if(|r| r.window == here))?;
        match r.leaving {
            Some(at) if motion::gone(at) => return None,
            Some(_) => {}
            None => self.tour_look(&mut r, window, cx),
        }
        let view = r.place.or(r.from).map(|place| {
            let says = r.kind.says(r.step);
            let m = window.modifiers();
            let down = |hold: Hold| match hold {
                Hold::None => r.done.is_some(),
                Hold::Alt => m.alt,
                Hold::Control => m.control,
                Hold::Secondary => m.secondary(),
            };
            let step = tour::Step {
                at: r.step,
                of: r.kind.steps(),
                title: says.title.into(),
                text: says.text.map(Into::into),
                keys: (says.keys.into_iter())
                    .map(|(key, hold)| (key, down(hold)))
                    .collect(),
                place: place.lit,
                side: match says.side {
                    Side::Beside if place.lit.is_some() => tour::Side::Beside,
                    _ => tour::Side::In(place.room),
                },
                done: r.done.is_some(),
            };
            let skip = |_: &mut Window, cx: &mut App| {
                leave();
                cx.refresh_windows();
            };
            tour::view(step, &r.drawn, r.leaving.is_some(), skip, window)
        });
        RUNNING.set(Some(r));
        view
    }
}

fn shell_head() -> Option<Bounds<Pixels>> {
    artoo_shell::head_bounds()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_says_what_to_do_and_only_the_last_may_have_no_key() {
        for kind in Kind::ALL.into_iter().chain([Kind::Next, Kind::Paste]) {
            for at in 0..kind.steps() {
                let says = kind.says(at);
                assert!(!says.title.is_empty());
                assert!(
                    !says.keys.is_empty() || at + 1 == kind.steps(),
                    "{kind:?} {at}: nothing to press, and nothing ends it"
                );
            }
        }
    }

    #[test]
    fn a_tour_left_is_left_once() {
        assert!(!leave());
        did(Did::Change);
        assert!(RUNNING.with_borrow(Option::is_none));
    }
}
