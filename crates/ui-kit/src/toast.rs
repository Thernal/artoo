//! Toasts stacked at the window's top right (the owner, 2026-12-31), 56 from the right and under the page bar, whose
//! actions they leave free; the newest on top, the older under and behind it (#198): who raised it and what happened
//! (`Jira · Assigned to you`), the item it is about under it, then its actions on a row of their own, always the last
//! (the owner, 2026-12-31) — the main one first, filled beside a second (Design round 68, C2), `⌥↵` on the newest one
//! with a button, and at the row's end `⋯` where its maker gives a menu, which no toast of Artoo's does —; ✕ alone in the corner. Its time runs unseen, as Linear's, held while the pointer is on
//! the toast. Errors, news, and news with a button; and work under way — a spinner and Cancel, its end then said in
//! the same toast (`show_working`, `settle`; Design round 68, C4). What a button does is the tab's: an act of its own
//! kind `A` (what an agent left offers to go and see it, #150), handed back to the runner the tab gave, or a closure
//! (Undo of a deleted draft, #76).

use crate::hover::{LONG, TipOwned};
use crate::{hover, icons, keys, motion, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, Context, Pixels, Point, Render, Rgba, SharedString, Task, Window,
    div, prelude::*,
};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long a toast stays while the pointer is not on it.
const SHOWN: Duration = Duration::from_secs(6);
/// The most toasts on screen; an older one goes when another comes.
const MOST: usize = 4;
/// Every toast's width, and its mark's slot.
const WIDTH: f32 = 360.;
const MARK: f32 = 20.;
/// The stack's top: under the title bar and the page bar, 8 from it.
const TOP: f32 = 92.;
/// A line of a toast, its words' and its body's.
const LINE: f32 = 20.;

/// Not used since a toast's actions have their own row (the owner, 2026-12-31). Kept, with `placed`, because `sdk.lock`
/// counts both: gone, every plugin would have to be built again. To go with the SDK's next major.
#[allow(dead_code)]
const SHORT: usize = 12;

/// What a toast's mark says: the tone is the glyph, never a stripe (round 40).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl Tone {
    fn glyph(self) -> &'static str {
        match self {
            Tone::Info => "info",
            Tone::Success => "check",
            Tone::Warning => "alert",
            Tone::Error => "circle-x",
        }
    }
}

/// What `⋯` on a toast opens, at the click: the tab's menu of what the toast's kind offers.
pub type More = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

/// A live region saying `said` to a screen reader once, as it appears; it draws nothing. Toast `id` has its own,
/// so the same words are said again for the next.
fn announced(id: u64, said: SharedString) -> impl IntoElement {
    div()
        .id(("toast-said", id as usize))
        .absolute()
        .size_0()
        .role(gpui::Role::Status)
        .a11y_synthetic_children(move |tree| {
            let node_id = tree.synthetic_node_id("said");
            let mut node = gpui::accesskit::Node::new(gpui::Role::Label);
            node.set_live(gpui::accesskit::Live::Polite);
            node.set_value(said.to_string());
            tree.push_child(node_id, node);
        })
}

/// What a toast says, top to bottom (#198).
#[derive(Clone, Default)]
pub struct Words {
    /// Who raised it (`Jira`, `GitLab`, `Agents`), first and bold; none for what you just did, or an error.
    pub source: Option<SharedString>,
    /// What happened: `Assigned to you`.
    pub text: SharedString,
    /// What it is about, under it: `PAY-412 Refund rounds down on partial captures`.
    pub about: Option<SharedString>,
    /// `⋯`: what its kind offers — its toasts turned off, Settings.
    pub more: Option<More>,
    /// A chat's toast (a chat began listening): its face with a live dot as the mark, what happened with its
    /// first letters bold as the title, the branch as the body.
    pub flat: Option<Flat>,
    /// The tone's glyph in the mark; none: news is `Info`, an error `Error` (what `show` was told).
    pub tone: Option<Tone>,
    /// A source's monogram in the mark, its letter on a hue of its own; none: the source's first letter, or the
    /// tone's glyph when there is no source.
    pub mark: Option<(char, Rgba)>,
    /// A glyph in a badge on the mark's corner: a person is the cause (`user`).
    pub badge: Option<&'static str>,
    /// A live dot on the mark: a chat that is listening.
    pub live: bool,
    /// Facts in the body's place, side by side: the way a host was connected, its scope, its days (`Connected as`).
    pub facts: Vec<Fact>,
    /// What a screen reader says as the toast shows (`Link copied`): a live region, the toast its picture.
    pub announce: Option<SharedString>,
    /// What the ⋯'s tooltip says: the kind's sentence (`Turn off banners for Jira · Assigned to you`).
    pub more_tip: Option<SharedString>,
    /// Work under way (`Reverting !412…`): a spinner in the mark, its time not running until it is settled.
    pub working: bool,
    /// The part of the text that names what it is about, in bold (The Design's `<b>!412</b> moved to Release 2.5`,
    /// `Pushing <b>feature/login-state</b>…`).
    pub bold: std::ops::Range<usize>,
}

/// One fact of a toast's body: a glyph before it, or drawn as a pill.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub text: SharedString,
    pub glyph: Option<&'static str>,
    pub pill: bool,
}

impl Fact {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            glyph: None,
            pill: false,
        }
    }

    pub fn glyph(self, glyph: &'static str) -> Self {
        Self {
            glyph: Some(glyph),
            ..self
        }
    }

    pub fn pill(self) -> Self {
        Self { pill: true, ..self }
    }
}

/// What a flat toast adds to its words.
#[derive(Clone)]
pub struct Flat {
    /// The chat's face: its agent's letter on a hue of its own.
    pub mark: (char, Rgba),
    /// How many bytes of the text, from its start, are the chat's name, in bold.
    pub bold: usize,
    /// The branch the chat works on, after the words.
    pub branch: SharedString,
}

impl Words {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// The first `bytes` of the text in bold: what it is about (`!412` moved to Release 2.5).
    pub fn lead(self, bytes: usize) -> Self {
        Self {
            bold: 0..bytes,
            ..self
        }
    }

    /// `name`, where the text says it, in bold.
    pub fn naming(self, name: &str) -> Self {
        let at = self.text.find(name).unwrap_or(self.text.len());
        Self {
            bold: at..(at + name.len()).min(self.text.len()),
            ..self
        }
    }

    pub fn source(self, source: impl Into<SharedString>) -> Self {
        Self {
            source: Some(source.into()),
            ..self
        }
    }

    pub fn about(self, about: impl Into<SharedString>) -> Self {
        Self {
            about: Some(about.into()),
            ..self
        }
    }

    pub fn flat(self, flat: Flat) -> Self {
        Self {
            flat: Some(flat),
            ..self
        }
    }

    pub fn announce(self, said: impl Into<SharedString>) -> Self {
        Self {
            announce: Some(said.into()),
            ..self
        }
    }

    pub fn tone(self, tone: Tone) -> Self {
        Self {
            tone: Some(tone),
            ..self
        }
    }

    pub fn mark(self, letter: char, hue: Rgba) -> Self {
        Self {
            mark: Some((letter, hue)),
            ..self
        }
    }

    pub fn badge(self, glyph: &'static str) -> Self {
        Self {
            badge: Some(glyph),
            ..self
        }
    }

    pub fn live(self) -> Self {
        Self { live: true, ..self }
    }
    pub fn working(self) -> Self {
        Self {
            working: true,
            ..self
        }
    }

    pub fn facts(self, facts: Vec<Fact>) -> Self {
        Self { facts, ..self }
    }

    pub fn more_tip(self, tip: impl Into<SharedString>) -> Self {
        Self {
            more_tip: Some(tip.into()),
            ..self
        }
    }

    pub fn more(self, more: More) -> Self {
        Self {
            more: Some(more),
            ..self
        }
    }

    /// The same news: the same source saying the same.
    fn same(&self, other: &Words) -> bool {
        self.source == other.source && self.text == other.text && self.about == other.about
    }
}

impl From<SharedString> for Words {
    fn from(text: SharedString) -> Self {
        Self::new(text)
    }
}

impl From<String> for Words {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&'static str> for Words {
    fn from(text: &'static str) -> Self {
        Self::new(text)
    }
}

/// A toast's button.
enum Button<A> {
    /// An act of the tab's, and what it adds up: news of the same act still showing joins this (#150).
    Act(A, usize),
    /// Its label and what it does.
    Run(&'static str, Rc<dyn Fn(&mut App)>),
}

struct Toast<A> {
    id: u64,
    words: Words,
    button: Option<Button<A>>,
    /// A second button after the first (Show, then Stop listening): an act of the tab's.
    second: Option<A>,
    /// The mark's glyph.
    tone: Tone,
    /// Dismissed: drawn on its way out until it is removed (#56, 8).
    leaving: bool,
    /// The time it has left, counted from `since`; held (the pointer on it), `since` is none.
    left: Duration,
    since: Option<Instant>,
    /// Dismisses it when its time is up; dropping it (held, ✕, the same news again) cancels that.
    _timer: Task<()>,
}

impl<A> Toast<A> {
    /// The time it has left now.
    fn left_now(&self) -> Duration {
        match self.since {
            // A snapshot's bar does not move between its draws.
            Some(_) if artoo_core::storage::snapshot_run() => self.left,
            Some(since) => self.left.saturating_sub(since.elapsed()),
            None => self.left,
        }
    }
}

/// Whether button `b` undoes: its words, or its act's (`label`), start with Undo.
fn undoes<A>(b: &Button<A>, label: fn(&A) -> &'static str) -> bool {
    match b {
        Button::Run(words, _) => words.starts_with("Undo"),
        Button::Act(act, _) => label(act).starts_with("Undo"),
    }
}

/// What a button of words does (Undo, Cancel).
pub type OnPress = Rc<dyn Fn(&mut App)>;

/// What the tab does when a button with act `A` is pressed.
pub type OnAct<A> = Rc<dyn Fn(A, &mut App)>;

/// One tab's toasts; `A` is what their buttons do, run by the tab.
pub struct Toasts<A> {
    list: Vec<Toast<A>>,
    next: u64,
    /// An act's button's label.
    label: fn(&A) -> &'static str,
    /// An act's button pressed.
    run: OnAct<A>,
    /// The pointer is on the stack: the deck spreads, and no toast's time runs.
    spread: bool,
}

impl<A: Clone + PartialEq + 'static> Toasts<A> {
    pub fn new(label: fn(&A) -> &'static str, run: OnAct<A>) -> Self {
        Self {
            list: Vec::new(),
            next: 0,
            label,
            run,
            spread: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Shows `words` (`info`: news, else an error); the same news already showing starts over on top instead.
    pub fn show(&mut self, words: impl Into<Words>, info: bool, cx: &mut Context<Self>) {
        self.push(words.into(), None, info, cx);
    }

    /// News with a button `label` doing `run`.
    pub fn show_with(
        &mut self,
        words: impl Into<Words>,
        label: &'static str,
        run: Rc<dyn Fn(&mut App)>,
        cx: &mut Context<Self>,
    ) {
        self.push(words.into(), Some(Button::Run(label, run)), true, cx);
    }

    /// Work under way (Design round 68, C4): `words` with a spinner, `Cancel` doing `cancel` where the work can be
    /// stopped, staying until `settle` says its end in the same toast. Its id, for that.
    pub fn show_working(
        &mut self,
        words: impl Into<Words>,
        cancel: Option<OnPress>,
        cx: &mut Context<Self>,
    ) -> u64 {
        let words = words.into().working();
        let cancel = cancel.map(|run| Button::Run("Cancel", run));
        self.push(words, cancel, true, cx)
    }

    /// The work of toast `id` ended: `words` in its place (`info`: it went well, else an error), with a button
    /// `label` doing `run`, its time running from now. Closed meanwhile (✕), the end comes as a toast of its own.
    pub fn settle(
        &mut self,
        id: u64,
        words: impl Into<Words>,
        info: bool,
        button: Option<(&'static str, OnPress)>,
        cx: &mut Context<Self>,
    ) {
        let words: Words = words.into();
        let button = button.map(|(label, run)| Button::Run(label, run));
        let Some(toast) = (self.list.iter_mut()).find(|t| t.id == id && !t.leaving) else {
            self.push(words, button, info, cx);
            return;
        };
        if !info {
            artoo_core::applog::line(&words.text);
        }
        toast.tone = words
            .tone
            .unwrap_or(if info { Tone::Success } else { Tone::Error });
        toast.words = Words {
            working: false,
            ..words
        };
        toast.button = button;
        toast.second = None;
        (toast.left, toast.since, toast._timer) = (SHOWN, None, Task::ready(()));
        self.run_front(cx);
        cx.notify();
    }

    /// The count of the toasts doing `act` still showing, taken: they go, a toast of `act` about `count` more
    /// coming in their place (`show_act`).
    pub fn take_count(&mut self, act: &A) -> usize {
        let before = self
            .list
            .iter()
            .filter(|t| !t.leaving)
            .filter_map(|t| match &t.button {
                Some(Button::Act(a, n)) if a == act => Some(n),
                _ => None,
            })
            .sum();
        self.list
            .retain(|t| !matches!(&t.button, Some(Button::Act(a, _)) if a == act));
        before
    }

    /// News with a button doing `act`, about `count` things.
    pub fn show_act(
        &mut self,
        words: impl Into<Words>,
        act: A,
        count: usize,
        cx: &mut Context<Self>,
    ) {
        self.push(words.into(), Some(Button::Act(act, count)), true, cx);
    }

    /// News with a button doing `act` and a second one doing `second`, about `count` things.
    pub fn show_acts(
        &mut self,
        words: impl Into<Words>,
        act: A,
        second: A,
        count: usize,
        cx: &mut Context<Self>,
    ) {
        self.push(words.into(), Some(Button::Act(act, count)), true, cx);
        if let Some(t) = self.list.last_mut() {
            t.second = Some(second);
        }
    }

    /// The toasts whose button does what `over` picks go now: news another has taken in.
    pub fn drop_acts(&mut self, over: impl Fn(&A) -> bool, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self
            .list
            .iter()
            .filter(|t| matches!(&t.button, Some(Button::Act(a, _)) if over(a)))
            .map(|t| t.id)
            .collect();
        for id in ids {
            self.dismiss(id, cx);
        }
    }

    /// The news of `text` is over: its toast goes now.
    pub fn drop_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self
            .list
            .iter()
            .filter(|t| t.words.text.as_ref() == text)
            .map(|t| t.id)
            .collect();
        for id in ids {
            self.dismiss(id, cx);
        }
    }

    fn push(
        &mut self,
        words: Words,
        button: Option<Button<A>>,
        info: bool,
        cx: &mut Context<Self>,
    ) -> u64 {
        // Errors go in the app's log, for a report to carry (#118).
        if !info {
            artoo_core::applog::line(&words.text);
        }
        self.list.retain(|t| !t.words.same(&words));
        let tone = words
            .tone
            .unwrap_or(if info { Tone::Info } else { Tone::Error });
        let words = match &words.flat {
            // A chat that is listening: its face and a live dot.
            Some(flat) => Words {
                mark: Some(flat.mark),
                live: true,
                ..words
            },
            None => words,
        };
        let id = self.next;
        self.next += 1;
        self.list.push(Toast {
            id,
            words,
            button,
            second: None,
            tone,
            leaving: false,
            left: SHOWN,
            since: None,
            _timer: Task::ready(()),
        });
        let over = self.list.len().saturating_sub(MOST);
        self.list.drain(..over);
        self.run_front(cx);
        cx.notify();
        id
    }

    /// The toast in front of the deck: the newest still showing (round 68 C3).
    fn front(&self) -> Option<u64> {
        self.list.iter().rev().find(|t| !t.leaving).map(|t| t.id)
    }

    /// Only the front's time runs, and not while the pointer is on the stack: toasts leave one at a time, the front
    /// first, and those behind keep their time until each comes to the front (round 68, C5's rule on C3's deck).
    fn run_front(&mut self, cx: &mut Context<Self>) {
        let front = self.front().filter(|_| !self.spread);
        for toast in self.list.iter_mut().filter(|t| !t.leaving) {
            // Work under way stays until it is settled.
            match (Some(toast.id) == front && !toast.words.working, toast.since) {
                (true, None) => {
                    toast.since = Some(Instant::now());
                    toast._timer = Self::timer(toast.id, toast.left, cx);
                }
                (false, Some(_)) => {
                    toast.left = toast.left_now();
                    toast.since = None;
                    toast._timer = Task::ready(());
                }
                _ => {}
            }
        }
    }

    /// Dismisses toast `id` once `left` is up.
    fn timer(id: u64, left: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left).await;
            this.update(cx, |this, cx| this.dismiss(id, cx)).ok();
        })
    }

    /// The pointer came onto the stack (`held`) or left it: the deck spreads and the front's time stops, or it folds
    /// and the time goes on from where it stopped.
    fn hold(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.spread != held {
            self.spread = held;
            self.run_front(cx);
            cx.notify();
        }
    }

    /// The button of toast `id`: what it says to do, done, and the toast goes.
    fn press(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(toast) = self.list.iter_mut().find(|t| t.id == id) else {
            return;
        };
        let run: Box<dyn FnOnce(&mut App)> = match &toast.button {
            Some(Button::Act(act, _)) => {
                let (act, run) = (act.clone(), self.run.clone());
                Box::new(move |cx| run(act, cx))
            }
            Some(Button::Run(_, run)) => {
                let run = run.clone();
                Box::new(move |cx| run(cx))
            }
            None => return,
        };
        // A closure's button does it once.
        if matches!(toast.button, Some(Button::Run(..))) {
            toast.button = None;
        }
        self.dismiss(id, cx);
        // What it does may reach the tab, whose update may be under way.
        cx.defer(run);
    }

    /// The second button of toast `id`: its act done, and the toast goes.
    fn press_second(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(act) = self
            .list
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.second.clone())
        else {
            return;
        };
        let run = self.run.clone();
        self.dismiss(id, cx);
        cx.defer(move |cx| run(act, cx));
    }

    /// The newest toast with a button still showing: what `⌥↵` presses.
    fn newest_button(&self) -> Option<u64> {
        // Not a working toast's Cancel: ⌥↵ never stops work.
        (self.list.iter().rev())
            .find(|t| !t.leaving && !t.words.working && t.button.is_some())
            .map(|t| t.id)
    }

    /// The newest toast with an Undo button still showing: what `⌘Z` presses (#191) — the app's own, or one whose
    /// button is an action named Undo (a plugin's toast, raised through the frame).
    fn newest_undo(&self) -> Option<u64> {
        let label = self.label;
        (self.list.iter().rev())
            .find(|t| !t.leaving && t.button.as_ref().is_some_and(|b| undoes(b, label)))
            .map(|t| t.id)
    }

    /// `⌥↵`: the newest toast's button, pressed; false when no toast has one.
    pub fn press_newest(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.newest_button() else {
            return false;
        };
        self.press(id, cx);
        true
    }

    /// `⌘Z`: the newest toast whose button undoes (`Undo …`), pressed; false when none shows (#191).
    pub fn press_undo(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.newest_undo() else {
            return false;
        };
        self.press(id, cx);
        true
    }

    /// `esc`: the newest toast still showing goes; false when none shows.
    pub fn dismiss_newest(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.list.iter().rev().find(|t| !t.leaving).map(|t| t.id) else {
            return false;
        };
        self.dismiss(id, cx);
        true
    }

    /// It slides out, then it is gone.
    fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(toast) = self.list.iter_mut().find(|t| t.id == id && !t.leaving) else {
            return;
        };
        toast.leaving = true;
        toast._timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::BASE).await;
            this.update(cx, |this, cx| {
                this.list.retain(|t| t.id != id);
                // The stack gone from under the pointer says nothing of it: the next one's time must run.
                if this.list.is_empty() {
                    this.spread = false;
                }
                cx.notify();
            })
            .ok();
        });
        // The next comes to the front, its time going on.
        self.run_front(cx);
        cx.notify();
    }
}

/// In from the right as it fades in, and out the same way (#56, 8).
fn arriving(toast: gpui::Stateful<gpui::Div>, id: u64, leaving: bool) -> AnyElement {
    motion::toward(
        toast,
        ("toast-motion", id as usize),
        !leaving,
        true,
        motion::BASE,
        |toast, v| toast.relative().left(px(24. * (1. - v))).opacity(v),
    )
    .into_any_element()
}

/// The mark's ink for a tone: the glyph's colour, never a stripe at the edge.
/// A body of facts: each as its glyph and words, a scope as a pill, 12 px apart.
fn facts_row(facts: &[Fact]) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .text_size(px(crate::tokens::FONT_SIZE_SMALL))
        .line_height(px(17.))
        .text_color(theme::secondary())
        .children(facts.iter().map(|f| {
            let text = match f.pill {
                true => div()
                    .px(px(6.))
                    .rounded_full()
                    .border_1()
                    .border_color(theme::float_ring())
                    .child(f.text.clone()),
                false => div().child(f.text.clone()),
            };
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .children(
                    f.glyph
                        .map(|g| icons::icon(g).size(px(12.)).text_color(theme::secondary())),
                )
                .child(text)
        }))
}

fn tone_ink(tone: Tone) -> Rgba {
    match tone {
        Tone::Info => theme::info(),
        Tone::Success => theme::added(),
        Tone::Warning => theme::warning(),
        Tone::Error => theme::removed(),
    }
}

/// The 20 px slot every toast has at its left: a source's monogram (with a badge when a person is the cause, or a
/// live dot for a chat that is listening), or the tone's glyph.
fn mark_slot(words: &Words, tone: Tone, id: u64, still: bool) -> gpui::Div {
    let (ink, inside) = match (&words.mark, &words.source) {
        (Some((letter, hue)), _) => (*hue, Some(letter.to_string())),
        // A source's news that went well wears the tone's glyph, not the source's letter (`GitLab · Connected`).
        (None, Some(_)) if tone != Tone::Info => (tone_ink(tone), None),
        // A source's letter wears its name's hue, as every mark does.
        (None, Some(source)) => (
            theme::identity(source).0,
            Some(
                source
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
            ),
        ),
        (None, None) => (tone_ink(tone), None),
    };
    let slot = div()
        .relative()
        .flex_none()
        .size(px(MARK))
        .flex()
        .items_center()
        .justify_center()
        .text_color(ink)
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::SEMIBOLD);
    // A source's letter sits on its mark; a chat is the agent's round face (Design round 68, C2; the owner, 2026-12-15);
    // a tone is its glyph alone, 16 (`.tg`).
    let slot = match inside {
        Some(_) if words.flat.is_some() => {
            // The agent's round face, as everywhere (the owner, 2026-12-15).
            slot.child(crate::discussion::agent_face_in(ink, MARK))
        }
        Some(letter) => slot.child(crate::monogram::monogram(&letter, ink, MARK)),
        // Work under way: a ring turning, a second a turn; still where motion is reduced.
        None if words.working => {
            let ring = icons::icon("loader")
                .size(px(crate::tokens::ICON_SIZE_LG))
                .text_color(theme::muted());
            match still {
                true => slot.child(ring),
                false => slot.child(gpui::AnimationExt::with_animation(
                    ring,
                    ("toast-spin", id as usize),
                    gpui::Animation::new(std::time::Duration::from_secs(1)).repeat(),
                    |ring, t| {
                        ring.with_transformation(gpui::Transformation::rotate(gpui::radians(
                            t * std::f32::consts::TAU,
                        )))
                    },
                )),
            }
        }
        None => slot.child(
            icons::icon(tone.glyph())
                .size(px(crate::tokens::ICON_SIZE_LG))
                .text_color(ink),
        ),
    };
    slot.children(words.badge.map(|glyph| {
        div()
            .absolute()
            .right(px(-5.))
            .bottom(px(-5.))
            .size(px(13.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::floating())
            .border_1()
            .border_color(theme::float_ring())
            .child(
                icons::icon(glyph)
                    .size(px(9.))
                    .text_color(theme::secondary()),
            )
    }))
    .children(words.live.then(|| {
        div()
            .absolute()
            .right(px(-4.))
            .bottom(px(-4.))
            .size(px(11.))
            .rounded_full()
            .border_2()
            .border_color(theme::floating())
            .bg(theme::added())
    }))
}

/// A branch the toast is about, a chip (round 68, C2; The Design's `.bd`): its glyph and its name in the code face, quiet,
/// in a hairline; a long one cut in its middle.
fn branch_chip(id: (&'static str, usize), name: SharedString) -> gpui::Div {
    div().flex().child(
        div()
            .min_w_0()
            .h(px(LINE))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(crate::tokens::RADIUS_XS))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::overlay(5))
            .text_size(px(11.5))
            .text_color(theme::muted())
            .child(
                icons::icon("branch")
                    .flex_none()
                    .size(px(11.))
                    .text_color(theme::muted()),
            )
            .child(hover::name(id, name).font_family(theme::code_font())),
    )
}

/// Not used, kept as `SHORT` is: to go with the SDK's next major.
#[allow(dead_code)]
fn placed<T>(primary: Option<T>, secondary: Option<T>, long: bool) -> (Option<T>, Vec<T>) {
    match (primary, secondary) {
        (Some(main), Some(other)) => (None, vec![main, other]),
        (main, other) if long => (None, main.or(other).into_iter().collect()),
        (main, other) => (main.or(other), Vec::new()),
    }
}

/// A toast's button, a bar's 28: filled for the main one of two, outlined otherwise (words alone are no button: the
/// owner, 2026-12-20); its key in its tooltip.
fn action_button(
    id: gpui::ElementId,
    label: &'static str,
    key: Option<&'static str>,
    filled: bool,
) -> gpui::Stateful<gpui::Div> {
    use crate::components::{Kind, Size, button};
    let kind = if filled {
        Kind::Primary
    } else {
        Kind::Outlined
    };
    let tip: SharedString = match key {
        Some(key) => format!("{label}  {}", keys::text(key)).into(),
        None => label.into(),
    };
    button(id, kind, Size::Bar)
        .flex_none()
        .child(label)
        .tooltip_show_delay(LONG)
        .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
}

/// A 22 px square control (⋯, ✕), its glyph 14 and faint until the pointer is on it, with its tooltip.
fn control(
    id: gpui::ElementId,
    glyph: &'static str,
    tip: SharedString,
) -> gpui::Stateful<gpui::Div> {
    use crate::components::{Kind, Size, button};
    button(id, Kind::Quiet, Size::Inner)
        .w(px(22.))
        .px(px(0.))
        .flex_none()
        .child(icons::icon(glyph).size(px(14.)).text_color(theme::faint()))
        .tooltip_show_delay(LONG)
        .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
}

impl<A: Clone + PartialEq + 'static> Render for Toasts<A> {
    /// The stack, over everything else, under the page bar's right end, clear of the right stripe (#198).
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.label;
        let (newest, undo) = (self.newest_button(), self.newest_undo());
        let still = cx.reduce_motion();
        let toasts = self.list.iter().map(|t| {
            let (id, leaving) = (t.id, t.leaving);
            let button = match &t.button {
                Some(Button::Act(act, _)) => Some(label(act)),
                Some(Button::Run(label, _)) => Some(*label),
                None => None,
            };
            let second = t.second.as_ref().map(label);
            let words = &t.words;
            let more = words.more.clone();
            // A flat chat toast is the one layout too: its words, the branch as its body, a chip (round 68, C2).
            let branch = words
                .flat
                .as_ref()
                .is_some_and(|flat| !flat.branch.is_empty());
            let (title, body) = match &words.flat {
                Some(flat) => (
                    keys::text(&words.text).into_owned(),
                    (!flat.branch.is_empty()).then(|| flat.branch.clone()),
                ),
                None => (keys::text(&words.text).into_owned(), words.about.clone()),
            };
            // `Jira · Assigned to you`, its source bold; a chat's name is bold too.
            let (said, named) = match (&words.source, &words.flat) {
                (Some(source), _) => (format!("{source} · {title}"), 0..source.len()),
                (None, Some(flat)) => {
                    let bold = flat.bold.min(title.len());
                    (title, 0..bold)
                }
                (None, None) => {
                    let (from, to) = (words.bold.start, words.bold.end.min(title.len()));
                    (title, from.min(to)..to)
                }
            };
            let bold = gpui::HighlightStyle {
                font_weight: Some(gpui::FontWeight::SEMIBOLD),
                ..Default::default()
            };
            // The whole of it, on as many lines as it takes (the owner, 2026-12-30): a toast goes, and nothing else
            // says what was cut.
            let title = div()
                .child(
                    gpui::StyledText::new(said)
                        .with_highlights((!named.is_empty()).then_some((named, bold))),
                )
                .flex_1()
                .min_w_0()
                .line_height(px(LINE))
                .text_color(theme::text());
            // Its key: ⌘Z on the newest Undo (#191), else ⌥↵ on the newest button.
            let key = if undo == Some(id) {
                Some("⌘Z")
            } else {
                (newest == Some(id)).then_some("⌥↵")
            };
            // Every action is on the last row, one or two, short words or long: one place to look for them, and the words
            // have the width (the owner, 2026-12-31). The main one first, filled beside a second (Design round 68, C2).
            let two = button.is_some() && second.is_some();
            let primary = button.map(|label| {
                action_button(("toast-button", id as usize).into(), label, key, two)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.press(id, cx)))
            });
            let secondary = second.map(|label| {
                action_button(("toast-second", id as usize).into(), label, None, false).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.press_second(id, cx)),
                )
            });
            let acts = primary.is_some() || secondary.is_some() || more.is_some();
            let more_tip = words.more_tip.clone().unwrap_or_else(|| "More".into());
            // The words' first line, 20 high, has ✕ alone: it stands over the room around it, so a toast of one line is 42.
            let head = div()
                .flex()
                .items_start()
                .gap(px(8.))
                .min_h(px(LINE))
                .child(title)
                .child(
                    div().flex_none().h(px(LINE)).flex().items_center().child(
                        control(
                            ("toast-close", id as usize).into(),
                            "x",
                            "Dismiss  esc".into(),
                        )
                        .on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| this.dismiss(id, cx)),
                        ),
                    ),
                );
            let toast = crate::components::floating_card()
                .id(("toast", id as usize))
                .occlude()
                .relative()
                .overflow_hidden()
                .w(px(WIDTH))
                .min_h(px(42.))
                .flex()
                .items_start()
                .gap(px(10.))
                .pl(px(12.))
                .pr(px(8.))
                .py(px(10.))
                .text_size(px(crate::tokens::FONT_SIZE_BODY))
                .line_height(px(crate::tokens::LINE_HEIGHT_BODY))
                .children(words.announce.clone().map(|said| announced(id, said)))
                .child(mark_slot(words, t.tone, id, still))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(head)
                        .children(
                            (!words.facts.is_empty()).then(|| facts_row(&words.facts).mt(px(1.))),
                        )
                        .children(body.filter(|_| words.facts.is_empty()).map(|body| {
                            if branch {
                                return branch_chip(("toast-body", id as usize), body)
                                    .mt(px(4.))
                                    .into_any_element();
                            }
                            // A path or a key alone is cut in its middle, so its end stays; prose is whole.
                            match body.split_whitespace().count() {
                                1 => hover::name(("toast-body", id as usize), body),
                                _ => div().id(("toast-body", id as usize)).child(body),
                            }
                            .mt(px(1.))
                            .text_size(px(crate::tokens::FONT_SIZE_SMALL))
                            .line_height(px(LINE))
                            .text_color(theme::muted())
                            .into_any_element()
                        }))
                        .when(acts, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .mt(px(8.))
                                    .children(primary)
                                    .children(secondary)
                                    // Under ✕, at the row's end.
                                    .children(more.map(|more| {
                                        control(
                                            ("toast-more", id as usize).into(),
                                            "ellipsis",
                                            more_tip,
                                        )
                                        .ml_auto()
                                        .on_click(
                                            move |event: &ClickEvent, window, cx| {
                                                more(event.position(), window, cx)
                                            },
                                        )
                                    })),
                            )
                        }),
                );
            (leaving, arriving(toast, id, t.leaving))
        });
        let mut toasts: Vec<(bool, AnyElement)> = toasts.collect();
        let showing = toasts.iter().filter(|(leaving, _)| !leaving).count();
        // The newest first: the deck has it in front, the column on top.
        toasts.reverse();
        let stack = div()
            .id("toasts")
            .absolute()
            .top(px(TOP))
            .right(px(56.))
            .on_hover(cx.listener(|this, held: &bool, _, cx| this.hold(*held, cx)));
        let stack = if self.spread || showing < 2 {
            // Spread under the pointer (or one alone): each in a column, the newest on top.
            stack
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(toasts.into_iter().map(|(_, toast)| toast))
        } else {
            // A deck (The Design's `.deck`): the newest in front, two more behind it, blank, a step down and narrower
            // each.
            let (leaving, mut showing_now): (Vec<_>, Vec<_>) =
                toasts.into_iter().partition(|(leaving, _)| *leaving);
            let front = showing_now.remove(0).1;
            let backs = (1..=showing_now.len().min(2)).rev().map(|k| {
                let k = k as f32;
                let card = crate::components::floating_card();
                // Faded over a fill of its own: the page under the deck never shows through it.
                card.absolute()
                    .top(px(13. * k))
                    .bottom(px(-11. * k))
                    .left(px(WIDTH * 0.025 * k))
                    .right(px(WIDTH * 0.025 * k))
                    .bg(
                        theme::editor().blend(theme::hover_card().opacity(match k < 2. {
                            true => 0.85,
                            false => 0.55,
                        })),
                    )
            });
            // Absolute already: what is absolute in it stands from it.
            stack
                .w(px(WIDTH))
                .children(backs)
                .child(front)
                // One leaving goes over the one coming to the front.
                .children(
                    leaving
                        .into_iter()
                        .map(|(_, toast)| div().absolute().top_0().left_0().child(toast)),
                )
                .child(
                    div()
                        .absolute()
                        // At the deck's lower corner, over its blank ones (The Design's `.deck-n`).
                        .right(px(-8.))
                        .bottom(px(-32.))
                        .min_w(px(22.))
                        .h(px(22.))
                        .px(px(4.))
                        .rounded_full()
                        .bg(theme::chip())
                        .border_2()
                        .border_color(theme::base())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child(showing.to_string()),
                )
        };
        gpui::deferred(stack).with_priority(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toasts(cx: &mut App) -> gpui::Entity<Toasts<u8>> {
        cx.new(|_| Toasts::new(|_| "Open", Rc::new(|_, _| {})))
    }

    #[test]
    fn every_toast_is_one_width_and_names_what_it_is_about() {
        assert_eq!(WIDTH, 360.);
        let words = Words::new("Pushing feature/login…").naming("feature/login");
        assert_eq!(&words.text[words.bold], "feature/login");
    }

    #[test]
    fn the_tone_is_told_by_the_call_and_esc_dismisses_the_newest() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                t.show("Saved", true, cx);
                t.show("Disk is full", false, cx);
                t.show(Words::new("Resolved").tone(Tone::Success), true, cx);
                let tones: Vec<_> = t.list.iter().map(|t| t.tone).collect();
                assert_eq!(tones, [Tone::Info, Tone::Error, Tone::Success]);
                assert!(t.dismiss_newest(cx));
                assert!(t.list[2].leaving && !t.list[1].leaving);
                assert!(t.dismiss_newest(cx));
                assert!(t.list[1].leaving);
            });
        });
    }

    #[test]
    fn a_chat_that_is_listening_has_its_face_and_a_live_dot() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                let flat = Flat {
                    mark: ('X', theme::accent()),
                    bold: 5,
                    branch: "feature/ledger-cache".into(),
                };
                t.show(Words::new("Codex started listening").flat(flat), true, cx);
                assert!(t.list[0].words.live && t.list[0].words.mark.is_some());
            });
        });
    }

    #[test]
    fn a_toast_pointed_at_keeps_the_time_it_had() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                t.show("Assigned to you", true, cx);
                t.hold(true, cx);
                let held = t.list[0].left;
                assert!(t.list[0].since.is_none());
                assert!(held <= SHOWN);
                // Held, its time does not run.
                assert_eq!(t.list[0].left_now(), held);
                t.hold(false, cx);
                assert!(t.list[0].since.is_some());
                assert_eq!(t.list[0].left, held);
            });
        });
    }

    #[test]
    fn only_the_front_of_the_deck_runs_out_and_the_next_keeps_its_time() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                t.show("Copied", true, cx);
                t.show("Pushed", true, cx);
                // The newest is in front, its time running; the one behind stands still.
                assert_eq!(t.front(), Some(t.list[1].id));
                assert!(t.list[1].since.is_some() && t.list[0].since.is_none());
                let kept = t.list[0].left;
                t.dismiss_newest(cx);
                // The front gone, the next runs on from the time it kept.
                assert_eq!(t.front(), Some(t.list[0].id));
                assert!(t.list[0].since.is_some());
                assert_eq!(t.list[0].left, kept);
            });
        });
    }

    #[test]
    fn work_stays_until_settled_then_says_its_end_in_the_same_toast() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                let id = t.show_working("Reverting !412…", None, cx);
                // In front, but its time does not run; ⌥↵ has nothing to press.
                assert_eq!(t.front(), Some(id));
                assert!(t.list[0].since.is_none() && t.list[0].words.working);
                assert!(t.newest_button().is_none());
                t.settle(
                    id,
                    Words::new("Reverted !412").about("revert-412"),
                    true,
                    None,
                    cx,
                );
                // The same toast, its end said, its time running now.
                assert_eq!((t.list.len(), t.list[0].id), (1, id));
                assert!(!t.list[0].words.working && t.list[0].since.is_some());
                assert_eq!(t.list[0].tone, Tone::Success);
                assert_eq!(t.list[0].words.text.as_ref(), "Reverted !412");
                // Closed while it worked, its end comes as a toast of its own.
                let gone = t.show_working("Cherry-picking !412…", None, cx);
                t.dismiss(gone, cx);
                t.settle(gone, "Not reached", false, None, cx);
                let last = t.list.last().map(|t| (t.id != gone, t.tone));
                assert_eq!(last, Some((true, Tone::Error)));
            });
        });
    }

    #[test]
    fn cmd_z_presses_an_undo_that_is_an_act_too() {
        gpui::TestAppContext::single().update(|cx| {
            // A plugin's toast reaches the stack as an act whose label is its button's words.
            let toasts = cx.new(|_| {
                Toasts::new(
                    |a: &u8| if *a == 1 { "Undo" } else { "Open" },
                    Rc::new(|_, _| {}),
                )
            });
            toasts.update(cx, |t, cx| {
                t.show_act("Assigned to Ember", 2, 1, cx);
                assert!(t.newest_undo().is_none());
                t.show_act("Reassigned to Ember", 1, 1, cx);
                let undo = t.newest_undo();
                assert_eq!(undo, Some(t.list[1].id));
                assert!(t.press_undo(cx));
            });
        });
    }

    #[test]
    fn alt_enter_presses_the_newest_toast_with_a_button() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                assert!(!t.press_newest(cx));
                t.show_act(
                    Words::new("Claude points at Money.kt").source("Agents"),
                    1,
                    1,
                    cx,
                );
                t.show_act("Ember Lind mentioned you", 2, 1, cx);
                t.show("Copied", true, cx);
                assert_eq!(t.newest_button(), Some(t.list[1].id));
                assert!(t.press_newest(cx));
                // Pressed, it goes: the one before it is the newest now.
                assert_eq!(t.newest_button(), Some(t.list[0].id));
            });
        });
    }

    #[test]
    fn the_same_news_again_replaces_the_one_showing() {
        gpui::TestAppContext::single().update(|cx| {
            let toasts = toasts(cx);
            toasts.update(cx, |t, cx| {
                t.show(Words::new("Assigned to you").source("Jira"), true, cx);
                t.show(Words::new("Assigned to you").source("Linear"), true, cx);
                t.show(Words::new("Assigned to you").source("Jira"), true, cx);
                let sources: Vec<_> = t.list.iter().map(|t| t.words.source.clone()).collect();
                assert_eq!(sources, [Some("Linear".into()), Some("Jira".into())]);
            });
        });
    }
}
