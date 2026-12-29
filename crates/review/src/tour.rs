//! What folding comments is, tried by hand (Design round 104, `screen=folds&as=try`): fold them all with the key, open one
//! at its mark, show them all again. It comes once, the first time a diff with a comment to fold is on screen, and again
//! from ⌘K. What was folded before it is so again after it, however it ends.

use crate::review::Review;
use artoo_core::rows::Row;
use artoo_core::{platform, storage};
use artoo_review_api::Opt;
use artoo_shell_api::{Action, Frame, Overlay, Run, Snap};
use artoo_ui_kit::{motion, tour};
use gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, KeyDownEvent, Pixels, Render, Task,
    Window, div,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

gpui::actions!(
    artoo,
    [
        /// ⌘K: how comments fold, tried by hand.
        TryCommentFolds
    ]
);

/// Set once it was shown (`storage::PANEL`).
const SEEN: &str = "comments-tour";
/// Its steps.
const STEPS: usize = 3;
/// How long a step's tick stays, and the comment opened is there to be read.
const DONE: Duration = Duration::from_millis(1100);
const READ: Duration = Duration::from_millis(1800);
/// How often it looks where its place is and which keys are down.
const LOOK: Duration = Duration::from_millis(80);
/// How many times it looks for a mark to open before it gives up.
const TRIES: usize = 25;
/// The diff is on screen this long before it comes on its own.
const SETTLE: Duration = Duration::from_millis(900);

pub fn install(cx: &mut App) {
    artoo_shell_api::add_action(
        cx,
        Action::new("review.comments-tour", TryCommentFolds)
            .words("Try folding the comments")
            .icon("message"),
    );
}

struct Tour {
    review: Entity<Review>,
    frame: Rc<dyn Frame>,
    open: Rc<Cell<bool>>,
    step: usize,
    done: bool,
    leaving: bool,
    /// Comments folded before it.
    was: bool,
    /// How many comments had been opened as its second step came.
    opens: usize,
    /// The place of the step before, and of this one as last seen.
    from: Option<Bounds<Pixels>>,
    place: Option<Bounds<Pixels>>,
    /// How many times it looked for the second step's mark.
    tries: usize,
    /// C is down.
    pressed: bool,
    drawn: tour::Drawn,
    looks: Option<Task<()>>,
    next: Option<Task<()>>,
    /// It was asked whether it may come on its own.
    waits: Option<Task<()>>,
    /// The diff has been there long enough: the next frame nothing is up on, it comes.
    ready: bool,
    seen: bool,
}

/// The tour in a tab: the card over the window, its action and the gallery's views.
pub struct Made {
    pub overlay: Overlay,
    pub action: (Box<dyn gpui::Action>, Run),
    pub snapshot: (&'static str, Snap),
}

pub fn made(review: Entity<Review>, frame: Rc<dyn Frame>, cx: &mut App) -> Made {
    let open = Rc::new(Cell::new(false));
    // A snapshot shows it only when asked.
    let seen = std::env::var_os("ARTOO_SNAPSHOT").is_some()
        || storage::value(storage::PANEL, SEEN, storage::PANEL).is_some();
    let state = cx.new(|_| Tour {
        review,
        frame,
        open: open.clone(),
        step: 0,
        done: false,
        leaving: false,
        was: false,
        opens: 0,
        from: None,
        place: None,
        tries: 0,
        pressed: false,
        drawn: Default::default(),
        looks: None,
        next: None,
        waits: None,
        ready: false,
        seen,
    });
    let (key, close, poll) = (state.clone(), state.clone(), state.downgrade());
    let (run, shot) = (state.clone(), state.clone());
    Made {
        overlay: Overlay {
            view: state.into(),
            open,
            key: Rc::new(move |event, _, cx| key.update(cx, |t, cx| t.key(event, cx))),
            close: Rc::new(move |cx| close.update(cx, |t, cx| t.leave(cx))),
            poll: Some(Rc::new(move |cx| {
                poll.update(cx, |t, cx| t.may_come(cx)).ok();
            })),
        },
        action: (
            Box::new(TryCommentFolds),
            Rc::new(move |_, cx| run.update(cx, |t, cx| t.start(cx))),
        ),
        // `comments-tour:2` at its second step.
        snapshot: (
            "comments-tour:",
            Rc::new(move |at, cx| {
                let at = at.parse::<usize>().unwrap_or(1).clamp(1, STEPS) - 1;
                let shot = shot.downgrade();
                // Once the diff is there.
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor().timer(LOOK).await;
                        let up = shot.update(cx, |t, cx| {
                            t.start(cx);
                            if t.open.get() && t.step < at {
                                t.go_on(cx);
                            }
                            t.open.get() && t.step == at
                        });
                        if up.unwrap_or(true) {
                            break;
                        }
                    }
                })
                .detach();
            }),
        ),
    }
}

impl Tour {
    /// The review as it is told: comments folded or shown, never kept (`Workspace::set_option` keeps them).
    fn fold(&self, on: bool, cx: &mut Context<Self>) {
        self.review.update(cx, |rv, cx| {
            if rv.set_option(Opt::Comments, on) {
                rv.fold_all(on, cx);
            }
        });
    }

    fn folded(&self, cx: &App) -> bool {
        self.review.read(cx).option(Opt::Comments)
    }

    /// Asked on each frame nothing else is up: a diff with a comment to fold is on screen, and it was never shown.
    fn may_come(&mut self, cx: &mut Context<Self>) {
        self.review.read(cx).folds.next_frame();
        if self.seen || !self.review.read(cx).comment_to_fold() {
            return;
        }
        if std::mem::take(&mut self.ready) {
            // Asked inside the tab's own frame.
            let this = cx.entity().downgrade();
            return cx.defer(move |cx| {
                this.update(cx, |t, cx| {
                    if tour::may_come() {
                        tour::came();
                        t.start(cx);
                    }
                })
                .ok();
            });
        }
        if self.waits.is_some() {
            return;
        }
        self.waits = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            this.update(cx, |t, cx| {
                t.waits = None;
                t.ready = true;
                t.frame.redraw(cx);
            })
            .ok();
        }));
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if self.open.get() || !self.review.read(cx).comment_to_fold() {
            return;
        }
        if !self.seen {
            self.seen = true;
            storage::set_value(storage::PANEL, SEEN, "seen");
        }
        self.was = self.folded(cx);
        self.fold(false, cx);
        (self.step, self.done, self.leaving) = (0, false, false);
        (self.from, self.place) = (None, None);
        self.drawn = Default::default();
        (self.pressed, self.tries) = (false, 0);
        self.next = None;
        self.open.set(true);
        self.looks = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                let more = this.update(cx, |t, cx| {
                    t.look(cx);
                    t.open.get()
                });
                if !more.unwrap_or_default() {
                    break;
                }
            }
        }));
        self.look(cx);
        // An action runs inside the tab's update.
        let frame = self.frame.clone();
        cx.defer(move |cx| frame.redraw(cx));
    }

    /// Where the step's place is now, and whether what it waits for was done.
    fn look(&mut self, cx: &mut Context<Self>) {
        if self.leaving {
            return;
        }
        let review = self.review.read(cx);
        let place = match self.step {
            1 => review.folds.seen().map(|b| b.dilate(gpui::px(6.))),
            _ => tour::rows_of(&review.diff_list),
        };
        let done = match self.step {
            0 => review.option(Opt::Comments),
            1 => review.folds.opens != self.opens,
            _ => !review.option(Opt::Comments),
        };
        // Opened, its mark is where it was: the light stays though another is now the first.
        if !(self.done && self.step == 1) && place.is_some() && self.place != place {
            self.place = place;
            cx.notify();
        }
        if done && !self.done {
            self.done = true;
            let stay = if self.step == 1 { READ } else { DONE };
            self.next = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(stay).await;
                this.update(cx, |t, cx| t.go_on(cx)).ok();
            }));
        }
        cx.notify();
    }

    /// The next step, or the end after the last.
    fn go_on(&mut self, cx: &mut Context<Self>) {
        if self.step + 1 == STEPS {
            return self.leave(cx);
        }
        self.fold(true, cx);
        if self.step == 0 && self.review.read(cx).folds.seen().is_none() {
            // Where its mark is, is known once it was drawn; none in view, the file's first comes there.
            self.tries += 1;
            if self.tries > TRIES {
                return self.leave(cx);
            }
            self.review.update(cx, |rv, _| rv.show_first_run());
            self.next = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOOK).await;
                this.update(cx, |t, cx| t.go_on(cx)).ok();
            }));
            return;
        }
        // A look still waiting would go on once more.
        self.next = None;
        self.step += 1;
        self.done = false;
        self.pressed = false;
        self.from = self.place.take();
        self.opens = self.review.read(cx).folds.opens;
        self.look(cx);
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.key == "escape" {
            return self.leave(cx);
        }
        // ⌥C, whatever letter ⌥ makes of it.
        let c = k.key == "c" || k.key == "ç";
        if c && k.modifiers.alt && !k.modifiers.platform && !k.modifiers.control && !event.is_held {
            self.pressed = true;
            let on = !self.folded(cx);
            self.fold(on, cx);
            self.look(cx);
        }
    }

    /// It ends: the light grows back to the window, and what was folded before is again.
    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.leaving || !self.open.get() {
            return;
        }
        self.leaving = true;
        self.fold(self.was, cx);
        self.next = Some(cx.spawn(async move |this, cx| {
            let time = motion::BASE;
            cx.background_executor().timer(time).await;
            this.update(cx, |t, cx| {
                t.open.set(false);
                t.looks = None;
                t.frame.redraw(cx);
            })
            .ok();
        }));
        cx.notify();
    }
}

impl Render for Tour {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(place) = self.place.or(self.from) else {
            return div().into_any_element();
        };
        let alt = window.modifiers().alt;
        if !alt {
            self.pressed = false;
        }
        let key = if platform::MAC { "⌥" } else { "Alt" };
        let keys = vec![(key, alt), ("C", self.pressed)];
        let foot = tour::Side::In(self.review.read(cx).diff_list.viewport_bounds());
        let (title, text, keys, side) = match self.step {
            0 => ("Fold the comments", None, keys, foot),
            1 => (
                "Open one",
                Some("Click its number. Click again to fold it.".into()),
                Vec::new(),
                tour::Side::Beside,
            ),
            _ => ("Show them all again", None, keys, foot),
        };
        let step = tour::Step {
            at: self.step,
            of: STEPS,
            title: title.into(),
            text,
            keys,
            place: Some(place),
            side,
            done: self.done,
        };
        let this = cx.entity().downgrade();
        tour::view(
            step,
            &self.drawn,
            self.leaving,
            move |_, cx| {
                this.update(cx, |t, cx| t.leave(cx)).ok();
            },
            window,
        )
    }
}

impl Review {
    /// The diff was on screen at the last frame and one of its comments in it would fold: something the tour can show.
    pub fn comment_to_fold(&self) -> bool {
        if !self.folds.on_screen() || self.file_lines_shown() {
            return false;
        }
        let list = self.diff_list.logical_scroll_top().item_ix;
        // The rows about the window's height: a comment out of sight teaches nothing.
        (list..list + 40).any(|ix| {
            let (file, at) = match &self.stack {
                Some(stack) if ix < stack.total() => {
                    let (b, inside) = stack.locate(ix);
                    match inside.checked_sub(1) {
                        Some(at) => (stack.blocks[b].file, at),
                        // A file's head.
                        None => return false,
                    }
                }
                Some(_) => return false,
                None => (self.file, ix),
            };
            self.laid_out(file).is_some_and(|(data, rows)| {
                rows.get(at).is_some_and(|row| {
                    matches!(row, Row::Comments { .. }) || artoo_core::rows::comment_row(data, row)
                })
            })
        })
    }

    /// The open file's first folded comment comes into view, when none is.
    pub fn show_first_run(&mut self) {
        if self.folds.seen().is_some() {
            return;
        }
        let first = (self.rows.iter()).position(|r| matches!(r, Row::Comments { .. }));
        if let Some(at) = first {
            self.scroll_to_row(at);
        }
    }
}
