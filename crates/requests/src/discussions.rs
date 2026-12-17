//! The Discussions tool window (#76): the request's discussions and pending comments — public ones only, the
//! agent's are the Agents window's —, the outdated ones apart by the version they were written on (#46); a click
//! shows one in the diff. What a click asks goes to the tab (`Act`); what it is drawn with that the tab knows
//! comes from the tab's `DiscussionsHost`, the timeline's last version from the branches. It is the requests' tool
//! window, in a request's page.

use crate::requests::{Act, Acts, Requests};
use crate::waiting::{FADED, is_temp};
use artoo_branches_api::Branches;
use artoo_hosts_api::{Draft, Thread};
use artoo_requests_api::{DISCUSSIONS, DiscussionsHost};
use artoo_shell_api::{Badge, Level, ListKey, Services, Tool};
use artoo_ui_kit::controls::{edge, skeleton, tool_foot};
use artoo_ui_kit::format::one_line;
use artoo_ui_kit::hover::{self, Hover, Tip};
use artoo_ui_kit::{ROW_RADIUS, icons, keys, px, theme, words};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, MouseButton, MouseDownEvent, Window,
    div, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

pub use artoo_requests_api::Listing;

/// The window's body (which scrolls itself) and its foot, Submit review.
pub struct DiscussionsWindow {
    pub body: AnyElement,
    pub foot: Option<AnyElement>,
}

/// The Discussions tool window in a tab: in Merge requests while a page is on screen, its icon counting the
/// request's discussions and pending comments; ↑ ↓ walk them in the diff.
pub(crate) fn tool(
    requests: Entity<Requests>,
    host: Rc<dyn DiscussionsHost>,
    services: Weak<Services>,
    acts: Acts,
    cx: &mut App,
) -> Tool {
    let folds = Rc::new(RefCell::new(Folds::default()));
    let view = cx.new(|_| DiscussionsView {
        requests: requests.clone(),
        host: host.clone(),
        services,
        acts: acts.clone(),
        folds: folds.clone(),
    });
    // Fold all in the head (Design round 88, A1): the groups and every discussion read whole fold; folded, it opens
    // the groups again. Not while one is open one level down.
    let fold_all = {
        let (folds, view, requests) = (folds.clone(), view.downgrade(), requests.clone());
        Rc::new(move |cx: &App| -> Vec<gpui::AnyElement> {
            use artoo_ui_kit::components::{Size, icon_button};
            let shut = {
                let f = folds.borrow();
                if f.level.is_some() || requests.read(cx).threads.is_empty() {
                    return Vec::new();
                }
                f.general.is_empty() && ["Pending", "Open"].iter().all(|g| f.shut.contains(g))
            };
            let (glyph, tip) = match shut {
                true => ("chevrons-up-down", "Unfold all"),
                false => ("chevrons-down-up", "Fold all"),
            };
            let (folds, view) = (folds.clone(), view.clone());
            vec![
                icon_button("discussions-fold-all", glyph, Size::Inner)
                    .tip(tip)
                    .on_click(move |_: &ClickEvent, _, cx| {
                        {
                            let mut f = folds.borrow_mut();
                            if shut {
                                f.shut.clear();
                            } else {
                                f.shut.extend(["Pending", "Open"]);
                                f.general.clear();
                                f.middles.clear();
                            }
                        }
                        view.update(cx, |_, cx| cx.notify()).ok();
                    })
                    .into_any_element(),
            ]
        })
    };
    // A general discussion opened one level down (Design round 88, A3): its head says General, back to the list.
    let level = {
        let (requests, view) = (requests.clone(), view.downgrade());
        Rc::new(move |cx: &App| {
            let id = folds.borrow().level.clone()?;
            requests.read(cx).threads.iter().find(|t| t.id == id)?;
            let (folds, view) = (folds.clone(), view.clone());
            Some(Level {
                name: "General".to_owned(),
                icon: Some("message"),
                back: Rc::new(move |cx| {
                    folds.borrow_mut().level = None;
                    view.update(cx, |_, cx| cx.notify()).ok();
                }),
            })
        })
    };
    // Asked while the tab draws its stripe and the window's title: the tab is not read. The work left: the open
    // discussions and the pending comments (#199).
    let total = Rc::new(move |cx: &App| {
        let requests = requests.read(cx);
        if host.showing(cx) {
            (requests.open_threads(), requests.drafts.len())
        } else {
            (0, 0)
        }
    });
    let counted = total.clone();
    Tool {
        id: DISCUSSIONS,
        icon: "message",
        tip: "Discussions  ⌘⇧D",
        title: "Discussions",
        heading: None,
        spaces: &[artoo_requests_api::SPACE],
        not_in: &[],
        on_pages: true,
        stripe: true,
        // About the page: before the windows that are in every space.
        order: 10,
        badge: Some(Rc::new(move |cx| {
            let (open, pending) = total(cx);
            Badge {
                count: open + pending,
                color: theme::accent(),
                what: work_left(open, pending),
                under: None,
            }
        })),
        count: Some(Rc::new(move |cx| {
            let (open, _) = counted(cx);
            (open > 0).then(|| open.to_string())
        })),
        view: view.into(),
        opened: Rc::new(|_| {}),
        closed: Rc::new(|_| {}),
        typing: Rc::new(Cell::new(false)),
        key: Rc::new(|_, _, _| {}),
        // The tab walks them once its update is over: it shows each in the diff.
        list_key: Some(Rc::new(move |key, cx| {
            let down = match key {
                ListKey::Down => true,
                ListKey::Up => false,
                ListKey::Enter | ListKey::Delete | ListKey::Done => return false,
            };
            let acts = acts.clone();
            cx.defer(move |cx| acts(Act::StepThread { down }, cx));
            true
        })),
        level: Some(level),
        actions: Some(fold_all),
        head: None,
    }
}

/// A group's heading as the design draws it (`Pending 2`): the word, then its count apart and quieter, the count's
/// tip saying both; a fold's chevron before the word.
fn heading(word: &'static str, count: usize, chevron: Option<&'static str>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(14.))
        .pt(px(10.))
        .pb(px(4.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .children(chevron.map(|c| icons::icon(c).size(px(12.)).text_color(theme::faint())))
        .child(word)
        .child(
            div()
                .id(gpui::SharedString::from(format!(
                    "discussions-count-{word}"
                )))
                .flex_1()
                .text_color(theme::faint())
                .child(count.to_string())
                .tip(format!("{word} · {count}")),
        )
}

/// One note on a discussion's card: the avatar, who and `aside` on a line (its time, or on a card the notes counted),
/// the words under it, cut to `lines`; `quiet` (a resolved one) all of it muted (Design round 88, A5).
fn card_note(
    id: (&'static str, usize),
    author: &str,
    me: bool,
    aside: Option<AnyElement>,
    body: String,
    lines: usize,
    quiet: bool,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(artoo_ui_kit::discussion::avatar(author, me, 18.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if quiet { theme::muted() } else { theme::text() })
                        .child(if me {
                            "You".to_owned()
                        } else {
                            author.to_owned()
                        }),
                )
                .children(aside),
        )
        .child(
            hover::cut_to(id, body, lines)
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(if quiet {
                    theme::faint()
                } else {
                    theme::muted()
                }),
        )
}

/// A discussion as the design's card (the owner, 2026-11-26): its notes (`card_note`), framed, on a colour of its own
/// over the window's (the owner, 2026-11-27); a pending one with the warning's line down its whole left edge, bending
/// with its corners. `foot` is where it is and its count, drawn at its head (Design round 88, A1).
fn card(
    id: (&'static str, usize),
    pending: bool,
    notes: Vec<gpui::Div>,
    foot: gpui::Div,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .mx(px(8.))
        .mb(px(8.))
        .px(px(10.))
        .py(px(8.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::editor())
        .overflow_hidden()
        .relative()
        .when(pending, |s| s.child(edge(theme::warning(), 2., 8.)))
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .child(foot)
        .children(notes)
}

/// A time at a line's end, faint.
fn when(ago: String) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(11.))
        .text_color(theme::faint())
        .child(ago)
        .into_any_element()
}

/// A card's foot: the file's glyph and `LoginScreen.kt:31` (or General), then `end` at the right.
fn card_foot(general: bool, where_: String, end: Vec<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        // The file's own icon (its name before `:31`), the message glyph for General.
        .child(match general {
            true => icons::icon("message")
                .flex_none()
                .size(px(12.))
                .text_color(theme::faint())
                .into_any_element(),
            false => div()
                .flex_none()
                .child(icons::file_icon(
                    where_.rsplit_once(':').map_or(where_.as_str(), |(f, _)| f),
                    12.,
                ))
                .into_any_element(),
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme::code_font())
                .text_size(px(11.))
                .text_color(theme::faint())
                .child(where_),
        )
        .children(end)
}

/// The window's tabs: `Open 5`, `Outdated 3`, `Resolved 4` in one group, the one shown lit.
fn tabs(shown: Tab, counts: [usize; 3], on_fold: &OnFold) -> gpui::Div {
    let tab = |id: &'static str, word: &'static str, tab: Tab, n: usize| {
        let on_fold = on_fold.clone();
        artoo_ui_kit::controls::chip(id, format!("{word} {n}"), shown == tab)
            .on_click(move |_: &ClickEvent, _, cx| on_fold(Fold::Tab(tab), cx))
    };
    div().flex().px(px(8.)).pt(px(4.)).pb(px(6.)).child(
        // At the left, each its own width (Design round 88).
        artoo_ui_kit::controls::group()
            .child(tab("discussions-open", "Open", Tab::Open, counts[0]))
            .child(tab(
                "discussions-outdated",
                "Outdated",
                Tab::Outdated,
                counts[1],
            ))
            .child(tab(
                "discussions-resolved",
                "Resolved",
                Tab::Resolved,
                counts[2],
            )),
    )
}

/// What the window draws: the list, and Submit review under it while comments are pending.
struct DiscussionsView {
    requests: Entity<Requests>,
    host: Rc<dyn DiscussionsHost>,
    /// The tab's, where the branches are.
    services: Weak<Services>,
    acts: Acts,
    /// What is unfolded in it: the resolved ones, the general discussions read whole (#199).
    folds: Rc<RefCell<Folds>>,
}

/// The window's tabs, as the design has them (the owner, 2026-11-26): Open (the pending with it), Outdated, Resolved.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Open,
    Outdated,
    Resolved,
}

/// What the window has unfolded (#199).
#[derive(Default)]
pub struct Folds {
    /// The tab shown.
    pub tab: Tab,
    /// The general discussions read whole, by their ids.
    pub general: HashSet<String>,
    /// The long ones read whole whose middle is unfolded too (Design round 88, A3).
    pub middles: HashSet<String>,
    /// The general discussion opened one level down, the list under it (Design round 88, A3).
    pub level: Option<String>,
    /// The groups folded by their heads: Pending, Open (Design round 88, A1).
    pub shut: HashSet<&'static str>,
}

/// One fold of the window opened or closed; a tab picked.
pub enum Fold {
    Tab(Tab),
    General(String),
    /// A long discussion's folded middle clicked (Design round 88, A3).
    Middle(String),
    /// A general discussion opened one level down (Design round 88, A3).
    Level(String),
    /// A group's head clicked: Pending or Open.
    Group(&'static str),
}

/// Opens or closes a fold, the window drawn again.
pub type OnFold = Rc<dyn Fn(Fold, &mut App)>;

impl Render for DiscussionsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.host.listing(cx);
        let latest = (self.services.upgrade())
            .and_then(|s| s.get::<Rc<dyn Branches>>())
            .and_then(|b| b.latest_version(cx))
            .map(|v| v.number);
        let composer = self.host.composer(cx);
        let (folds, view) = (self.folds.clone(), cx.entity().downgrade());
        let on_fold: OnFold = Rc::new(move |fold, cx| {
            {
                let mut folds = folds.borrow_mut();
                match fold {
                    Fold::Tab(tab) => folds.tab = tab,
                    Fold::General(id) => {
                        if !folds.general.remove(&id) {
                            folds.general.insert(id);
                        }
                    }
                    Fold::Middle(id) => {
                        if !folds.middles.remove(&id) {
                            folds.middles.insert(id);
                        }
                    }
                    Fold::Level(id) => folds.level = Some(id),
                    Fold::Group(word) => {
                        if !folds.shut.remove(word) {
                            folds.shut.insert(word);
                        }
                    }
                }
            }
            view.update(cx, |_, cx| cx.notify()).ok();
        });
        let folds = self.folds.borrow();
        let window = (self.requests.read(cx)).discussions_window(
            look,
            latest,
            self.acts.clone(),
            Unfolded {
                folds: &folds,
                on_fold,
                composer,
            },
        );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(window.body)
            .children(window.foot.map(|foot| tool_foot().child(foot)))
    }
}

/// What the window is drawn with besides the request's comments: what is unfolded, and the composer writing in it.
pub struct Unfolded<'a> {
    pub folds: &'a Folds,
    pub on_fold: OnFold,
    pub composer: Option<(Option<usize>, AnyElement)>,
}

/// The stripe's tip: `3 open · 2 pending`.
fn work_left(open: usize, pending: usize) -> String {
    match (open, pending) {
        (0, 0) => "Nothing open".to_owned(),
        (open, 0) => format!("{open} open"),
        (0, pending) => format!("{pending} pending"),
        (open, pending) => format!("{open} open · {pending} pending"),
    }
}

/// Who moves next in discussion `t`: `waiting on you` when the last word is someone else's, else `waiting on` the
/// one you answered; none once resolved, or without knowing who you are (#199).
pub fn waiting_on(t: &Thread, me: Option<&str>) -> Option<String> {
    let me = me?;
    // A plain comment is no work: nothing waits on it.
    if t.resolved || !t.resolvable {
        return None;
    }
    let last = t.notes.last()?;
    if last.login != me {
        return Some("waiting on you".to_owned());
    }
    let other = (t.notes.iter().rev()).find(|n| n.login != me)?;
    let first = other
        .author
        .split_whitespace()
        .next()
        .unwrap_or(&other.author);
    Some(format!("waiting on {first}"))
}

impl Requests {
    /// The discussions still open: resolvable and not resolved — the work left (#199).
    pub fn open_threads(&self) -> usize {
        (self.threads.iter())
            .filter(|t| t.resolvable && !t.resolved)
            .count()
    }

    /// The Discussions tool window: the request's pending notes, then its discussions — `3 open`, each saying who
    /// moves —, the resolved ones folded under `Resolved · N` (#199), the outdated ones apart; public ones only, the
    /// agent's are the Agents window's (#76). A click shows one in the diff; a general one opens whole, with Reply…
    /// and Resolve under it.
    pub fn discussions_window(
        &self,
        look: Listing,
        latest: Option<usize>,
        acts: Acts,
        unfolded: Unfolded,
    ) -> DiscussionsWindow {
        let Unfolded {
            folds,
            on_fold,
            composer,
        } = unfolded;
        let (threads, drafts): (&[Thread], &[Draft]) = if look.showing {
            (&self.threads, &self.drafts)
        } else {
            (&[], &[])
        };
        let pending = drafts.len();
        // Written on an earlier version: listed apart, grouped by that version (#46).
        let outdated = if look.showing {
            self.outdated_by_version()
        } else {
            Vec::new()
        };
        let old: Vec<usize> = outdated.iter().flat_map(|(_, l)| l.clone()).collect();
        let current: Vec<(usize, &Thread)> = (threads.iter().enumerate())
            .filter(|(ix, _)| !old.contains(ix))
            .collect();
        let (resolved, open): (Vec<_>, Vec<_>) = current.into_iter().partition(|(_, t)| t.resolved);
        let total = threads.len() + pending;
        // A request comment's composer goes in the foot; a general discussion's under it.
        let (mut reply_box, mut comment_box) = (None, None);
        match composer {
            Some((Some(ix), element)) => reply_box = Some((ix, element)),
            Some((None, element)) => comment_box = Some(element),
            None => {}
        }
        let me = self.login.as_deref();
        // Each a card as Open's (the owner, 2026-11-27), the newest version first; the version it was written on is
        // the card's chip, so no heading per version.
        let outdated_items: Vec<AnyElement> = (old.iter())
            .map(|&ix| self.outdated_item(ix, &look, latest, &acts))
            .collect();
        let mut row = |ix: usize, t: &Thread| -> AnyElement {
            let target = t.path.clone().zip(t.new_line.or(t.old_line));
            let general = target.is_none();
            // A resolved one opens whole in its card (Design round 88, A6), a general one one level down (A3).
            let level = folds.level.as_deref() == Some(t.id.as_str());
            let whole = level || (t.resolved && folds.general.contains(&t.id));
            let where_ = match &target {
                Some((p, n)) => format!("{}:{n}", p.rsplit('/').next().unwrap_or(p)),
                None => "General".to_owned(),
            };
            // Faded while a change to it waits on the host (#139).
            let waits = self.thread_waits(&t.id).is_some()
                || t.notes.iter().any(|n| self.note_time(n.id, n.created).1);
            let id = t.id.clone();
            // At the head's end: how many notes. Whose turn is no glyph here: Reply is on the card's hover (Design
            // round 88, A1's note).
            // The place's line: a resolved one's neutral tick, then when it began (Design round 88, A1, A5).
            let mut end: Vec<AnyElement> = Vec::new();
            if t.resolved && !whole {
                end.push(
                    icons::icon("circle-check")
                        .flex_none()
                        .size(px(12.))
                        .text_color(theme::faint())
                        .into_any_element(),
                );
            }
            if !whole {
                end.push(when(artoo_ui_kit::format::short_ago(t.notes[0].created)));
            }
            let mut shown = card_notes(ix, t, me, look.rich, whole, &acts);
            // A long one read whole keeps its first two notes and its last two, its middle folded to a line that
            // unfolds it (Design round 88, A3).
            let folded = shown.len().saturating_sub(2 * KEPT);
            if whole && folded > 1 && !folds.middles.contains(&t.id) {
                let on_fold = on_fold.clone();
                let id = t.id.clone();
                shown.drain(KEPT..KEPT + folded);
                shown.insert(
                    KEPT,
                    div().child(
                        div()
                            .id(("comment-mr-middle", ix))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(artoo_ui_kit::height::ROW))
                            .px(px(12.))
                            .border_y_1()
                            .border_color(theme::island_border())
                            .cursor_pointer()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .hover(|s| s.bg(theme::hover()))
                            .child(
                                icons::icon("chevrons-up-down")
                                    .flex_none()
                                    .size(px(13.))
                                    .text_color(theme::faint()),
                            )
                            .child(format!("{folded} more comments"))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                on_fold(Fold::Middle(id.clone()), cx)
                            }),
                    ),
                );
            }
            // Opened, a resolved one says first who resolved it and when, and → goes to its line (A6).
            if whole && t.resolved {
                let to_line = target.is_some().then(|| {
                    let acts = acts.clone();
                    artoo_ui_kit::components::icon_button(
                        ("resolved-to-line", ix),
                        "arrow-right",
                        artoo_ui_kit::components::Size::Inner,
                    )
                    .tip("Show its line")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        acts(Act::ShowThread(ix), cx)
                    })
                });
                let by = (t.resolved_by.as_ref()).map(|(name, _)| name.clone());
                let at =
                    (t.resolved_at != 0).then(|| artoo_ui_kit::format::short_ago(t.resolved_at));
                let words = match (by, at) {
                    (Some(by), Some(at)) => format!("Resolved by {by} · {at}"),
                    (Some(by), None) => format!("Resolved by {by}"),
                    (None, Some(at)) => format!("Resolved · {at}"),
                    (None, None) => "Resolved".to_owned(),
                };
                shown.insert(
                    0,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(
                            icons::icon("circle-check")
                                .flex_none()
                                .size(px(13.))
                                .text_color(theme::faint()),
                        )
                        .child(div().flex_1().min_w_0().child(words))
                        .children(to_line),
                );
            }
            // One level down, the head says where it is: no place line on its card.
            let foot = match level {
                true => div(),
                false => card_foot(general, where_, end),
            };
            let item = card(("comment-mr", ix), false, shown, foot)
                .when(whole, |s| s.border_color(theme::focus()))
                .when(waits, |s| s.opacity(FADED))
                .on_click({
                    let (acts, on_fold) = (acts.clone(), on_fold.clone());
                    let resolved = t.resolved;
                    move |_: &ClickEvent, _, cx| match target.clone() {
                        _ if level => {}
                        Some(_) if !resolved => acts(Act::ShowThread(ix), cx),
                        None if !resolved => {
                            acts(Act::PickThread(ix), cx);
                            on_fold(Fold::Level(id.clone()), cx)
                        }
                        _ => {
                            acts(Act::PickThread(ix), cx);
                            on_fold(Fold::General(id.clone()), cx)
                        }
                    }
                });
            if !whole {
                return item.into_any_element();
            }
            // A general discussion read whole: its card holds every note, a Reply field with Resolve under it, or its
            // composer (#199, Design D2).
            let replying = reply_box.as_ref().is_some_and(|(r, _)| *r == ix);
            let composer = replying.then(|| reply_box.take().map(|(_, e)| e)).flatten();
            let buttons = (!replying).then(|| {
                let (reply, resolve) = (acts.clone(), acts.clone());
                div()
                    .px(px(14.))
                    .py(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    // A resolved one offers Reopen alone (Design round 88, A6).
                    .when(!t.resolved, |s| {
                        s.child(
                            div()
                                .id(("general-reply", ix))
                                .flex_1()
                                .min_w_0()
                                .h(px(28.))
                                .px(px(8.))
                                .flex()
                                .items_center()
                                .rounded(px(ROW_RADIUS))
                                .border_1()
                                .border_color(theme::island_border())
                                .bg(theme::editor())
                                .cursor_text()
                                .text_size(px(12.))
                                .text_color(theme::faint())
                                .child("Reply…")
                                .on_click(move |_: &ClickEvent, _, cx| reply(Act::Reply(ix), cx)),
                        )
                    })
                    .children(t.resolvable.then(|| {
                        small_button(
                            ("general-resolve", ix),
                            if t.resolved { "Reopen" } else { "Resolve" },
                        )
                        .h(px(28.))
                        .gap(px(6.))
                        .child(keys::caps("x", keys::On::Plain))
                        .on_click(move |_: &ClickEvent, _, cx| resolve(Act::ToggleResolved(ix), cx))
                    }))
            });
            div()
                .flex()
                .flex_col()
                .pb(px(4.))
                .child(item)
                .children(buttons)
                .children(composer.map(|c| div().px(px(8.)).py(px(4.)).child(c)))
                .into_any_element()
        };
        let open_items: Vec<AnyElement> = open.iter().map(|(ix, t)| row(*ix, t)).collect();
        let resolved_items: Vec<AnyElement> = resolved.iter().map(|(ix, t)| row(*ix, t)).collect();
        let draft_items = drafts.iter().enumerate().map(|(ix, d)| {
            let (where_, target, old) = self.draft_where(d);
            let id = d.id;
            let words = draft_line(d, look.rich, look.agents.get(&d.id).map(String::as_str));
            let general = target.is_none();
            card(
                ("comment-draft", ix),
                true,
                vec![card_note(
                    ("comment-draft-note", ix),
                    me.unwrap_or("You"),
                    true,
                    Some(when("Draft".to_owned())),
                    words,
                    2,
                    false,
                )],
                card_foot(general, where_, Vec::new()),
            )
            .relative()
            .group("pending-row")
            .when(self.draft_waits(d.id).is_some(), |s| s.opacity(FADED))
            .children(
                send_now_chip(d.id, "pending-row", look.github, acts.clone())
                    .filter(|_| self.draft_waits(d.id).is_none() && !is_temp(d.id))
                    .map(|chip| chip.absolute().top(px(3.)).right(px(6.))),
            )
            // Its right click: Send now, Delete (#199).
            .on_mouse_down(MouseButton::Right, {
                let acts = acts.clone();
                move |e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    acts(Act::PendingMenu { id, at: e.position }, cx)
                }
            })
            .on_click({
                let acts = acts.clone();
                move |_: &ClickEvent, _, cx| {
                    if let Some((path, line)) = target.clone() {
                        acts(Act::JumpToLine { path, line, old }, cx)
                    }
                }
            })
        });
        let submit = (pending > 0).then(|| {
            div()
                .id("submit-review")
                .px_2()
                .h(px(24.))
                .flex()
                .items_center()
                .rounded(px(ROW_RADIUS))
                .bg(theme::warning())
                .text_color(theme::base())
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .child(format!("Submit review · {pending}"))
                .on_click({
                    let acts = acts.clone();
                    move |_: &ClickEvent, _, cx| acts(Act::OpenSubmit { approve: false }, cx)
                })
        });
        // A comment on the request as a whole, from the foot (#199): a field saying `Comment on !398`, its key ⌘↵.
        let comment = (look.showing && comment_box.is_none()).then(|| {
            let acts = acts.clone();
            let says = self.current.map_or_else(
                || "Comment on the request".to_owned(),
                |iid| format!("Comment on {}", words::number(iid)),
            );
            let field = div()
                .id("comment-on-request")
                .flex_1()
                .min_w_0()
                .h(px(artoo_ui_kit::height::ROW))
                .px(px(10.))
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ROW_RADIUS))
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::editor())
                .cursor_text()
                .text_size(px(12.))
                .text_color(theme::faint())
                .child(
                    hover::cut("comment-on-request-words", words::say(&says).into_owned()).flex_1(),
                )
                .child(keys::caps("⌘↵", keys::On::Plain))
                .on_click(move |_: &ClickEvent, _, cx| acts(Act::CommentOnRequest, cx));
            // Your face before it, as Design's window foot.
            let me = self.login.clone().unwrap_or_else(|| "you".to_owned());
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(artoo_ui_kit::discussion::avatar(&me, true, 20.))
                .child(field)
        });
        let foot = match (comment_box, submit, comment) {
            (Some(composer), submit, _) => Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(composer)
                    .children(submit)
                    .into_any_element(),
            ),
            (None, None, None) => None,
            // The field the whole width, as the design's foot is; Submit review under it at the right.
            (None, submit, comment) => Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(comment.map(|c| div().flex().child(c)))
                    .children(submit.map(|s| div().flex().justify_end().child(s)))
                    .into_any_element(),
            ),
        };
        // A general discussion one level down: it alone, under how many notes and whose turn (Design round 88, A3).
        let leveled = (folds.level.as_ref())
            .and_then(|id| threads.iter().enumerate().find(|(_, t)| &t.id == id));
        if let Some((ix, t)) = leveled {
            let n = t.notes.len();
            let mut said = format!("{n} comment{}", if n == 1 { "" } else { "s" });
            if let Some(turn) = waiting_on(t, me) {
                let mut turn = turn.chars();
                let first = turn.next().map(|c| c.to_uppercase().collect::<String>());
                said = format!("{said} · {}{}", first.unwrap_or_default(), turn.as_str());
            }
            return DiscussionsWindow {
                body: div()
                    .id("comments-level")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .py(px(6.))
                    .child(
                        div()
                            .px(px(14.))
                            .pt(px(4.))
                            .pb(px(6.))
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(said),
                    )
                    .child(row(ix, t))
                    .into_any_element(),
                foot: None,
            };
        }
        let (resolved_count, open_count) = (resolved.len(), open.len());
        let empty = |words: &'static str| {
            div()
                .px(px(14.))
                .py(px(10.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(words)
        };
        DiscussionsWindow {
            body: div()
                .id("comments-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .py(px(6.))
                // Open · Outdated · Resolved, as the design has them (the owner, 2026-11-26): the pending and the open
                // under Open.
                .children(
                    (total > 0).then(|| {
                        tabs(folds.tab, [open_count, old.len(), resolved_count], &on_fold)
                    }),
                )
                // Each group folds by its head (Design round 88, A1).
                .when(total > 0 && folds.tab == Tab::Open, |s| {
                    let shut = |word: &'static str| folds.shut.contains(word);
                    let head = |word: &'static str, count: usize| {
                        let on_fold = on_fold.clone();
                        heading(
                            word,
                            count,
                            Some(if shut(word) {
                                "chevron-right"
                            } else {
                                "chevron-down"
                            }),
                        )
                        .id(gpui::SharedString::from(format!(
                            "discussions-group-{word}"
                        )))
                        .cursor_pointer()
                        .on_click(move |_: &ClickEvent, _, cx| on_fold(Fold::Group(word), cx))
                    };
                    s.children((pending > 0).then(|| head("Pending", pending)))
                        .children(
                            (!shut("Pending"))
                                .then_some(draft_items)
                                .into_iter()
                                .flatten(),
                        )
                        .children((open_count > 0).then(|| head("Open", open_count)))
                        .children((!shut("Open")).then_some(open_items).into_iter().flatten())
                        .children((pending == 0 && open_count == 0).then(|| empty("Nothing open")))
                })
                .when(total > 0 && folds.tab == Tab::Outdated, |s| {
                    s.children(outdated_items)
                        .children(old.is_empty().then(|| empty("Nothing outdated")))
                })
                .when(total > 0 && folds.tab == Tab::Resolved, |s| {
                    s.children(resolved_items)
                        .children((resolved_count == 0).then(|| empty("Nothing resolved")))
                })
                .children((total == 0 && self.reading).then(|| {
                    div()
                        .px(px(14.))
                        .py(px(12.))
                        .child(skeleton("discussions-loading", 3))
                }))
                .children((total == 0 && !self.reading).then(|| {
                    div()
                        .px(px(14.))
                        .py(px(10.))
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child("No comments yet")
                }))
                .into_any_element(),
            foot,
        }
    }

    /// An outdated discussion in the Discussions window, as the open ones' card (the owner, 2026-11-27): its notes,
    /// and at its foot where it is, the version it was written on as a chip and what became of its line since —
    /// `Changed` or `Line gone` as the design's chips, nothing when unchanged —, its count. A click shows it — its
    /// line where it is now, else the versions compared since —, and it is resolved or reopened there, where it is
    /// read (the developer, 2026-10-23: no Show or Reopen on the card).
    fn outdated_item(
        &self,
        ix: usize,
        look: &Listing,
        latest: Option<usize>,
        acts: &Acts,
    ) -> AnyElement {
        let t = &self.threads[ix];
        let history = self.histories.get(&t.id);
        let line_now = history.and_then(|h| h.line_now);
        let path = t.path.clone().unwrap_or_default();
        let place = format!(
            "{}:{}",
            path.rsplit('/').next().unwrap_or(&path),
            t.new_line.or(t.old_line).unwrap_or(0)
        );
        let written = history.map(|h| h.written);
        // What a click does: the line where it is now, or (gone) the versions compared.
        let shows = match (line_now, self.compare_label(ix, latest)) {
            (Some(_), _) => "Show its line now".to_owned(),
            (None, Some(compare)) => compare,
            (None, None) => String::new(),
        };
        // The place's line: what became of the line as a chip, no version (Design round 88, A4), then when it began.
        let mut end: Vec<AnyElement> = Vec::new();
        let became = history.and_then(|h| match (h.changed(), h.line_now) {
            (_, None) => Some(("Line gone", None)),
            (true, _) => Some(("Changed", Some(theme::warning()))),
            (false, _) => None,
        });
        if let Some((word, dot)) = became {
            end.push(
                artoo_ui_kit::controls::badge(("comment-old-line", ix), word.to_owned(), dot)
                    .tip(self.since_comment(ix).unwrap_or_default())
                    .into_any_element(),
            );
        }
        end.push(when(artoo_ui_kit::format::short_ago(t.notes[0].created)));
        // Outdated is not done: it is resolved here as an open one is (the owner, 2026-12-03), from the card's hover.
        let resolve = t.resolvable.then(|| {
            let resolve = acts.clone();
            small_button(
                ("outdated-resolve", ix),
                if t.resolved { "Reopen" } else { "Resolve" },
            )
            .absolute()
            .bottom(px(6.))
            .right(px(8.))
            .invisible()
            .group_hover("outdated-card", |s| s.visible())
            .on_click(move |_: &ClickEvent, _, cx| {
                cx.stop_propagation();
                resolve(Act::ToggleResolved(ix), cx)
            })
        });
        let me = self.login.as_deref();
        card(
            ("comment-old", ix),
            false,
            card_notes(ix, t, me, look.rich, false, acts),
            card_foot(false, place, end),
        )
        .group("outdated-card")
        .children(resolve)
        .when(!shows.is_empty(), |s| s.tip(shows))
        .on_click({
            let acts = acts.clone();
            move |_: &ClickEvent, _, cx| match line_now {
                Some(line) => acts(
                    Act::JumpToLine {
                        path: path.clone(),
                        line,
                        old: false,
                    },
                    cx,
                ),
                None if written.is_some() => acts(Act::CompareSince(ix), cx),
                None => {}
            }
        })
        .into_any_element()
    }
}

/// The notes a long discussion read whole keeps at each end, its middle folded (Design round 88, A3).
const KEPT: usize = 2;

/// A card's notes: who began it, the notes counted at its line's end, and their words cut to two lines (Design round
/// 88, A1); read `whole` (a general one opened), every note with its time.
fn card_notes(
    ix: usize,
    t: &Thread,
    me: Option<&str>,
    rich: bool,
    whole: bool,
    acts: &Acts,
) -> Vec<gpui::Div> {
    let note = |k: usize, n: &artoo_hosts_api::Note, aside: Option<AnyElement>, lines: usize| {
        let (acts, note) = (acts.clone(), n.id);
        card_note(
            ("comment-mr-note", ix * 1000 + k),
            &n.author,
            me.is_some_and(|m| m == n.login),
            aside,
            one_line(&n.body, rich),
            lines,
            t.resolved && !whole,
        )
        // Its right click: the note's menu, as in the diff.
        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            acts(
                Act::NoteMenu {
                    thread: ix,
                    note,
                    at: e.position,
                },
                cx,
            )
        })
    };
    if whole {
        return (t.notes.iter().enumerate())
            .map(|(k, n)| {
                note(
                    k,
                    n,
                    Some(when(artoo_ui_kit::format::short_ago(n.created))),
                    40,
                )
            })
            .collect();
    }
    vec![note(0, &t.notes[0], note_count(ix, t.notes.len()), 2)]
}

/// At a card's foot: how many notes, when more than one, its words the tooltip.
fn note_count(ix: usize, n: usize) -> Option<AnyElement> {
    (n > 1).then(|| {
        div()
            .id(("comment-mr-count", ix))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(3.))
            .text_size(px(11.))
            .text_color(theme::muted())
            .child(
                icons::icon("message")
                    .size(px(13.))
                    .text_color(theme::muted()),
            )
            .child(n.to_string())
            .tip(format!("{n} notes"))
            .into_any_element()
    })
}

/// A small bordered button in the window: Reply…, Resolve, Comment on the request.
pub(crate) fn small_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
) -> gpui::Stateful<gpui::Div> {
    use artoo_ui_kit::components::{self, Kind, Size};
    components::button_with(id, Kind::Outlined, Size::Inner, None, label)
}

/// A pending comment in one line, an agent's after its name (#150).
pub fn draft_line(d: &Draft, rich: bool, agent: Option<&str>) -> String {
    match agent {
        Some(agent) => format!("{agent}: {}", one_line(&d.body, rich)),
        None => one_line(&d.body, rich),
    }
}

/// Send now on a pending comment's row in a list (the Discussions window, Submit review),
/// shown while the row is under the pointer; none on GitHub (#138).
pub fn send_now_chip(
    id: u64,
    group: &'static str,
    github: bool,
    acts: Acts,
) -> Option<gpui::Stateful<gpui::Div>> {
    (!github).then(|| {
        div()
            .id(("send-now", id as usize))
            .flex_none()
            .px(px(6.))
            .h(px(20.))
            .flex()
            .items_center()
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::panel())
            .text_size(px(11.))
            .text_color(theme::text())
            .cursor_pointer()
            .hover(|s| s.bg(theme::selected()))
            .invisible()
            .group_hover(group, |s| s.visible())
            .child("Send now")
            .tooltip_show_delay(hover::LONG)
            .tooltip(|_, cx| {
                cx.new(|_| Tip("Publishes this comment alone; the others stay pending"))
                    .into()
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                cx.stop_propagation();
                acts(Act::SendNow(id), cx);
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_core::mr::Note;

    fn note(login: &str, author: &str) -> Note {
        Note {
            id: 1,
            author: author.to_owned(),
            login: login.to_owned(),
            body: String::new(),
            created: 0,
            edited: false,
        }
    }

    fn thread(notes: Vec<Note>, resolvable: bool, resolved: bool) -> Thread {
        Thread {
            id: "d".to_owned(),
            notes,
            path: None,
            new_line: None,
            old_line: None,
            resolved,
            resolvable,
            resolved_by: None,
            resolved_at: 0,
            commit: None,
            outdated: false,
        }
    }

    #[test]
    fn a_discussion_says_who_moves_next() {
        let theirs = thread(vec![note("ember", "Ember Lind")], true, false);
        assert_eq!(
            waiting_on(&theirs, Some("you")).as_deref(),
            Some("waiting on you")
        );
        let answered = thread(
            vec![note("ember", "Ember Lind"), note("you", "You")],
            true,
            false,
        );
        assert_eq!(
            waiting_on(&answered, Some("you")).as_deref(),
            Some("waiting on Ember")
        );
        // Resolved, a plain comment, or not knowing who you are: no word.
        assert_eq!(
            waiting_on(&thread(vec![note("ember", "E")], true, true), Some("you")),
            None
        );
        assert_eq!(
            waiting_on(&thread(vec![note("ember", "E")], false, false), Some("you")),
            None
        );
        assert_eq!(waiting_on(&theirs, None), None);
        assert_eq!(work_left(3, 2), "3 open · 2 pending");
    }
}
