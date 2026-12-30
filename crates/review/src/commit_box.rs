//! The working tree's git writes, the review's side (the owner, 2026-12-13; Design's worktree screen): a file's box in
//! Changes stages it or takes it out of the index, and the panel's foot holds the commit — what to say of it, Commit,
//! how many of the files are staged. An agent's draft (`draft_commit`) fills the field and names the files it picked,
//! with Stage them; nothing is written until the user presses. The writes themselves are the tab's
//! (`ChangesEvent::Stage`, `ChangesEvent::Commit`), which reads the working tree again after each.

use crate::changes::Group;
use crate::review::Review;
use artoo_review_api::diff::Header;
use artoo_review_api::{ChangesEvent, Host};
use artoo_shell_api::{Input, Typed, input_box};
use artoo_ui_kit::components::{self, Kind, Size};
use artoo_ui_kit::hover::{LONG, Tip, TipOwned};
use artoo_ui_kit::input::{self, Area};
use artoo_ui_kit::{ROW_RADIUS, icons, px, theme};
use gpui::{AnyElement, ClickEvent, Context, Entity, MouseButton, SharedString, div, prelude::*};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// What the commit at the foot keeps: the message and its field, and the agent's draft it came from.
#[derive(Default)]
pub struct CommitBox {
    pub message: String,
    pub area: Area,
    /// Pressed into: it takes the keyboard.
    pub open: bool,
    /// Commit pressed and not answered yet.
    pub going: bool,
    /// The agent that drafted the message and the files it picked.
    pub draft: Option<Drafted>,
    /// The last commit is made again: Commit says Amend.
    pub amends: Option<Amends>,
    /// What the panel was drawn with, for ⌘↵ in the field.
    pub host: RefCell<Option<Rc<dyn Host>>>,
}

/// The commit being amended.
pub struct Amends {
    pub id: git2::Oid,
    /// Its message, as it is.
    message: String,
    /// What the field held before, back with Cancel.
    before: String,
}

/// An agent's draft of the commit.
pub struct Drafted {
    pub by: String,
    pub paths: Vec<String>,
}

impl Review {
    /// Whether the open diff is the working tree's own, where a file's box stages it: not a branch's whole work.
    pub fn staging(&self) -> bool {
        matches!(
            self.diff.as_ref().map(|d| &d.header),
            Some(Header::WorkingTree { since: None, .. })
        )
    }

    /// File `ix` is in the Staged group.
    pub(crate) fn staged(&self, ix: usize) -> bool {
        let unstaged = self.diff.as_ref().and_then(|d| d.tags.unstaged);
        Group::of(unstaged, ix) == Some(Group::Staged)
    }

    /// File `ix`'s box in the working tree: ticked when staged; a click stages it, or takes it out of the index.
    pub(crate) fn stage_box(&self, ix: usize, host: &Rc<dyn Host>) -> Option<AnyElement> {
        let path = self.diff.as_ref()?.files.get(ix)?.path().to_owned();
        let on = self.staged(ix);
        let host = host.clone();
        Some(
            div()
                .id(("stage-box", ix))
                .flex_none()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(components::checkbox(on))
                .tooltip_show_delay(LONG)
                .tooltip(move |_, cx| cx.new(|_| Tip(if on { "Unstage" } else { "Stage" })).into())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let paths = vec![path.clone()];
                    host.changes(ChangesEvent::Stage { paths, on: !on }, cx)
                })
                .into_any_element(),
        )
    }

    /// The files staged and all the working tree's, a file partly staged counted once: `None` where nothing is
    /// grouped (Not staged only, a branch's whole work).
    pub fn staged_count(&self) -> Option<(usize, usize)> {
        let diff = self.diff.as_ref()?;
        let n = diff.tags.unstaged.filter(|_| self.staging())?;
        let staged = (diff.files.iter().skip(n))
            .map(|f| f.path())
            .collect::<HashSet<_>>()
            .len();
        Some((staged, diff.file_count()))
    }

    /// The panel's foot in the working tree (Design's commitbox): an agent's draft said over the field, the field,
    /// Commit and how many files are staged. `writing`: the field has the keyboard.
    pub(crate) fn render_commit_box(
        &self,
        writing: bool,
        host: &Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (staged, all) = self.staged_count()?;
        let c = &self.commit;
        c.host.replace(Some(host.clone()));
        let field = div()
            .id("commit-field")
            .h(px(64.))
            .px_2()
            .py(px(6.))
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(if writing {
                theme::focus()
            } else {
                theme::island_border()
            })
            // A card's shade over the panel, as Design's field (screen 9), not the window's ground.
            .bg(theme::card())
            .cursor_text()
            .overflow_hidden()
            .text_size(px(12.))
            .child(c.area.field(
                &c.message,
                writing,
                "Say what changed…",
                true,
                |rv: &mut Review| Some(&mut rv.commit.area),
                cx,
            ));
        let this = cx.entity().downgrade();
        let field = match self.frame.as_ref().and_then(std::rc::Weak::upgrade) {
            Some(frame) => {
                input_box(field, INPUT, &frame).on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    this.update(cx, |rv, cx| {
                        rv.commit.open = true;
                        cx.notify()
                    })
                    .ok();
                })
            }
            None => field,
        };
        let why_not = c.why_not(staged);
        let label = if c.amends.is_some() {
            "Amend"
        } else {
            "Commit"
        };
        let commit = match why_not {
            Some(why) => components::button_off("commit", Kind::Primary, Size::Row)
                .child(label)
                .tooltip_show_delay(LONG)
                .tooltip(move |_, cx| cx.new(|_| Tip(why)).into())
                .into_any_element(),
            None => {
                let (host, message) = (host.clone(), c.message.trim().to_owned());
                let this = cx.entity().downgrade();
                let amends = c.amends.as_ref().map(|a| a.id);
                let tip = match amends {
                    Some(_) => "Make the last commit again with what is staged  ⌘↵",
                    None => "Commit what is staged  ⌘↵",
                };
                components::button("commit", Kind::Primary, Size::Row)
                    .child(label)
                    .tooltip_show_delay(LONG)
                    .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
                    .on_click(move |_: &ClickEvent, _, cx| {
                        this.update(cx, |rv, cx| {
                            rv.commit.going = true;
                            cx.notify()
                        })
                        .ok();
                        let message = message.clone();
                        host.changes(ChangesEvent::Commit { message, amends }, cx)
                    })
                    .into_any_element()
            }
        };
        Some(
            div()
                .flex_none()
                .mx(px(6.))
                .mt(px(4.))
                .pt(px(10.))
                .pb(px(8.))
                .border_t_1()
                .border_color(theme::border())
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(self.render_drafted(host))
                .children(self.render_amending(cx))
                .child(field)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(commit)
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme::faint())
                                .child(format!("{staged} of {all} staged")),
                        )
                        .child(div().flex_1())
                        .child({
                            let host = host.clone();
                            components::icon_button("commit-last", "ellipsis", Size::Row)
                                .tooltip_show_delay(LONG)
                                .tooltip(|_, cx| {
                                    cx.new(|_| Tip("Amend or undo the last commit")).into()
                                })
                                .on_click(move |e: &ClickEvent, _, cx| {
                                    host.changes(ChangesEvent::LastCommit { at: e.position() }, cx)
                                })
                        }),
                )
                .into_any_element(),
        )
    }

    /// Over the field while the last commit is amended: which one, and Cancel.
    fn render_amending(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let amends = self.commit.amends.as_ref()?;
        let short = artoo_ui_kit::format::short(amends.id);
        Some(
            div()
                .id("commit-amends")
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .text_size(px(11.))
                .text_color(theme::muted())
                .child(
                    artoo_ui_kit::hover::cut("commit-amends-said", format!("Amending {short}"))
                        .flex_1(),
                )
                .child(
                    components::button("commit-amends-cancel", Kind::Quiet, Size::Inner)
                        .child("Cancel")
                        .on_click(cx.listener(|rv, _: &ClickEvent, _, cx| {
                            if let Some(amends) = rv.commit.amends.take() {
                                rv.set_commit_message(amends.before, None, cx);
                            }
                        })),
                )
                .into_any_element(),
        )
    }

    /// Over the field, an agent's draft: who wrote it and the files it picked — each marked on its row
    /// (`pick_mark`) —, with Stage them while any of those is not staged.
    fn render_drafted(&self, host: &Rc<dyn Host>) -> Option<AnyElement> {
        let drafted = self.commit.draft.as_ref()?;
        let diff = self.diff.as_ref()?;
        let unstaged = diff.tags.unstaged.unwrap_or(diff.files.len());
        // Picked and still to stage: in the Not staged group.
        let left: Vec<String> = (drafted.paths.iter())
            .filter(|p| {
                diff.files
                    .iter()
                    .take(unstaged)
                    .any(|f| f.path() == p.as_str())
            })
            .cloned()
            .collect();
        let picked = drafted.paths.len();
        let said = match picked {
            0 => format!("{} drafted this", drafted.by),
            1 => format!("{} picked {}", drafted.by, name(&drafted.paths[0])),
            n => format!("{} picked {n} files", drafted.by),
        };
        let host = host.clone();
        Some(
            div()
                .id("commit-drafted")
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .text_size(px(11.))
                .text_color(theme::muted())
                .child(
                    icons::icon("bot")
                        .flex_none()
                        .size(px(13.))
                        .text_color(theme::agent()),
                )
                .child(artoo_ui_kit::hover::cut("commit-drafted-said", said).flex_1())
                .when(!left.is_empty(), |d| {
                    d.child(
                        components::button("commit-stage-picked", Kind::Quiet, Size::Inner)
                            .child("Stage them")
                            .on_click(move |_: &ClickEvent, _, cx| {
                                let paths = left.clone();
                                host.changes(ChangesEvent::Stage { paths, on: true }, cx)
                            }),
                    )
                })
                .into_any_element(),
        )
    }

    /// The agent's mark on a file it picked for its commit draft: its glyph in the agent's colour.
    pub(crate) fn pick_mark(&self, path: &str) -> Option<AnyElement> {
        let drafted = self.commit.draft.as_ref().filter(|_| self.staging())?;
        let tip: SharedString = format!("{} picked it for the commit", drafted.by).into();
        drafted.paths.iter().any(|p| p == path).then(|| {
            div()
                .id("pick-mark")
                .flex_none()
                .child(icons::icon("bot").size(px(13.)).text_color(theme::agent()))
                .tooltip_show_delay(LONG)
                .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
                .into_any_element()
        })
    }

    /// An agent's commit drafted: its message in the field, its files said over it.
    pub fn draft_commit(
        &mut self,
        message: String,
        paths: Vec<String>,
        by: String,
        cx: &mut Context<Self>,
    ) {
        self.commit.area = Area::new(message.clone());
        self.commit.message = message;
        self.commit.draft = Some(Drafted { by, paths });
        cx.notify();
    }

    /// `message` in the field; `amends`, Commit makes that commit again.
    pub fn set_commit_message(
        &mut self,
        message: String,
        amends: Option<git2::Oid>,
        cx: &mut Context<Self>,
    ) {
        let c = &mut self.commit;
        c.area = Area::new(message.clone());
        let was = std::mem::replace(&mut c.message, message.clone());
        // Amend pressed again keeps what was in the field before the first.
        let before = c.amends.take().map_or(was, |a| a.before);
        c.amends = amends.map(|id| Amends {
            id,
            message,
            before,
        });
        cx.notify();
    }

    /// The commit answered: gone, the field empties and the draft with it; else what was written stays.
    pub fn committed(&mut self, done: bool, cx: &mut Context<Self>) {
        self.commit.going = false;
        if done {
            self.commit.message.clear();
            self.commit.area = Area::default();
            self.commit.draft = None;
            if let Some(amends) = self.commit.amends.take() {
                self.commit.area = Area::new(amends.before.clone());
                self.commit.message = amends.before;
            }
        }
        cx.notify();
    }

    /// ⌘↵ in the field: Commit, when it can.
    fn commit_key(&mut self, host: Option<Rc<dyn Host>>, cx: &mut Context<Self>) {
        let ready =
            (self.staged_count()).is_some_and(|(staged, _)| self.commit.why_not(staged).is_none());
        if let (true, Some(host)) = (ready, host) {
            self.commit.going = true;
            let message = self.commit.message.trim().to_owned();
            let amends = self.commit.amends.as_ref().map(|a| a.id);
            cx.defer(move |cx| host.changes(ChangesEvent::Commit { message, amends }, cx));
        }
        cx.notify();
    }
}

impl CommitBox {
    /// Why Commit cannot be pressed with `staged` files staged; `None` when it can. An amend needs none staged when its
    /// words change.
    fn why_not(&self, staged: usize) -> Option<&'static str> {
        let message = self.message.trim();
        match &self.amends {
            _ if self.going => Some("Committing…"),
            None if staged == 0 => Some("Stage a file first"),
            _ if message.is_empty() => Some("Say what changed first"),
            Some(a) if staged == 0 && a.message.trim() == message => {
                Some("Stage a file or change the message first")
            }
            _ => None,
        }
    }
}

/// A path's file name.
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The commit message's field among the tab's inputs.
pub const INPUT: &str = artoo_review_api::COMMIT_INPUT;

/// The commit message's field as one of the tab's inputs: ↵ a new line, ⌘↵ Commit, esc lets it go.
pub fn input(review: Entity<Review>) -> Input {
    let (open, key, left, selected) = (
        review.downgrade(),
        review.downgrade(),
        review.downgrade(),
        review.downgrade(),
    );
    Input {
        id: INPUT,
        open: Rc::new(move |cx| open.upgrade().is_some_and(|rv| rv.read(cx).commit.open)),
        key: Rc::new(move |event, _, cx| {
            key.update(cx, |rv, cx| {
                let k = &event.keystroke;
                if k.key == "enter" && k.modifiers.platform {
                    let host = rv.commit.host.borrow().clone();
                    rv.commit_key(host, cx);
                    return Typed::Kept;
                }
                if k.key == "enter" && !k.modifiers.modified() {
                    let c = &mut rv.commit;
                    input::sync(&c.message, &mut c.area.edit);
                    c.area.edit.insert("\n");
                    c.message = c.area.edit.text().to_owned();
                    cx.notify();
                    return Typed::Kept;
                }
                let c = &mut rv.commit;
                let edit = input::edit_area(&mut c.message, &mut c.area.edit, k, cx);
                cx.notify();
                match edit {
                    input::Edit::Escape => Typed::Leave,
                    _ => Typed::Kept,
                }
            })
            .unwrap_or(Typed::Kept)
        }),
        left: Rc::new(move |cx| {
            left.update(cx, |rv, cx| {
                rv.commit.open = false;
                cx.notify();
            })
            .ok();
        }),
        selected: Rc::new(move |cx| {
            let rv = selected.upgrade()?;
            rv.read(cx)
                .commit
                .area
                .edit
                .selected_text()
                .map(str::to_owned)
        }),
        caret: Rc::new(|_| true),
    }
}
