//! The Discussions tool window (#76): the request's discussions and pending comments — public ones only, the
//! agent's are the Agents window's —, the outdated ones apart by the version they were written on (#46); a click
//! shows one in the diff. What a click asks goes to the tab (`Act`); what it is drawn with that the tab knows
//! comes from the tab's `DiscussionsHost`, the timeline's last version from the branches. It is the requests' tool
//! window, in a request's page.

use crate::cards;
use crate::pagefresh::Folding;
use crate::requests::{Act, Acts, Requests};
use crate::waiting::{FADED, is_temp};
use artoo_branches_api::Branches;
use artoo_hosts_api::{Draft, Thread};
use artoo_requests_api::{DISCUSSIONS, DiscussionsHost};
use artoo_shell_api::{Badge, Level, ListKey, Services, Tool};
use artoo_ui_kit::controls::{edge, skeleton, tool_foot};
use artoo_ui_kit::format::{self, one_line};
use artoo_ui_kit::hover::{self, Hover, Tip};
use artoo_ui_kit::{ROW_RADIUS, discussion, icons, motion, px, theme, tokens, words};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent,
    SharedString, Window, div, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::{Rc, Weak};

pub use artoo_requests_api::Listing;

/// The window's body (which scrolls itself) and its foot, the field that comments on the request.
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
    // Fold all in the head (Design round 88, A1): the groups fold; folded, it opens them again. Where there are groups:
    // on Open, and not while a discussion is open one level down.
    let fold_all = {
        let (folds, view, requests) = (folds.clone(), view.downgrade(), requests.clone());
        Rc::new(move |cx: &App| -> Vec<gpui::AnyElement> {
            use artoo_ui_kit::components::{Size, icon_button};
            let shut = {
                let f = folds.borrow();
                let requests = requests.read(cx);
                let none = requests.open_threads() + requests.drafts.len() == 0;
                if f.level.is_some() || f.tab != Tab::Open || none {
                    return Vec::new();
                }
                GROUPS.iter().all(|g| f.shut.contains(g))
            };
            let (glyph, tip) = match shut {
                true => ("unfold", "Unfold all"),
                false => ("fold", "Fold all"),
            };
            let (folds, view) = (folds.clone(), view.clone());
            vec![
                icon_button("discussions-fold-all", glyph, Size::Bar)
                    .tip(tip)
                    .on_click(move |_: &ClickEvent, _, cx| {
                        {
                            let mut f = folds.borrow_mut();
                            for group in GROUPS {
                                f.folding.marks.mark(group);
                            }
                            match shut {
                                true => f.shut.clear(),
                                false => f.shut.extend(GROUPS),
                            }
                        }
                        view.update(cx, |_, cx| {
                            motion::redraw_after(cx);
                            cx.notify()
                        })
                        .ok();
                    })
                    .into_any_element(),
            ]
        })
    };
    // A discussion opened one level down (Design round 88, A3, A6): where it is, in the head's path after Discussions.
    let level = {
        let (requests, view) = (requests.clone(), view.downgrade());
        Rc::new(move |cx: &App| {
            let id = folds.borrow().level.clone()?;
            let requests = requests.read(cx);
            let t = requests.threads.iter().find(|t| t.id == id)?;
            let (folds, view) = (folds.clone(), view.clone());
            Some(Level {
                name: where_of(t),
                icon: t.path.is_none().then_some("message"),
                place: true,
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

/// Open's groups, as their heads say them.
const GROUPS: [&str; 2] = ["Pending", "Open"];

/// Where discussion `t` is, as its card and the head's path say it: `LoginScreen.kt:31`, or General.
fn where_of(t: &Thread) -> String {
    match t.path.as_deref().zip(t.new_line.or(t.old_line)) {
        Some((p, n)) => format!("{}:{n}", p.rsplit('/').next().unwrap_or(p)),
        None => "General".to_owned(),
    }
}

/// A group's head (The Design's `.dz-gh`): its chevron, its word, how many.
fn heading(word: &'static str, count: usize, shut: bool) -> gpui::Stateful<Div> {
    div()
        .id(SharedString::from(format!("discussions-group-{word}")))
        .h(px(32.))
        .pt(px(2.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::text())
        .cursor_pointer()
        .child(
            icons::icon(if shut {
                "chevron-right"
            } else {
                "chevron-down"
            })
            .flex_none()
            .size(px(13.))
            .text_color(theme::muted()),
        )
        .child(word)
        .child(
            div()
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::muted())
                .child(count.to_string()),
        )
}

/// What a card in the window's list says.
struct Row {
    id: (&'static str, usize),
    /// `LoginScreen.kt:31`, or General.
    place: String,
    general: bool,
    /// At the place line's end, quiet: when it began, what became of its line, a resolved one's tick.
    end: Vec<AnyElement>,
    author: String,
    me: bool,
    /// Yours and not sent yet: its card edged as it is in the diff, and the words (the owner, 2026-12-20: not a ring
    /// round the face).
    pending: bool,
    /// How many notes it has.
    notes: usize,
    /// Its first words, and which of them are code.
    words: (String, Vec<Range<usize>>),
    /// A resolved one is quieter.
    quiet: bool,
    /// The diff is at it: lit.
    at: bool,
    /// What can be done with it, over its corner under the pointer.
    acts: Vec<AnyElement>,
}

/// A discussion in the window's list (The Design's `.tw-disc`): a card that says where it is and since when, who began
/// it and how many notes it has, and its first words on two lines at most.
fn card(row: Row) -> gpui::Stateful<Div> {
    let Row {
        id,
        place,
        general,
        end,
        author,
        me,
        pending,
        notes,
        words: (words, code),
        quiet,
        at,
        acts,
    } = row;
    const GROUP: &str = "discussion-card";
    let key = |part: &'static str| gpui::ElementId::from((gpui::ElementId::from(id), part));
    let glyph = match general {
        true => icons::icon("message")
            .flex_none()
            .size(px(13.))
            .text_color(theme::muted())
            .into_any_element(),
        // The file's own icon (its name before `:31`).
        false => icons::file_icon(
            place.rsplit_once(':').map_or(place.as_str(), |(f, _)| f),
            13.,
        ),
    };
    // Your picture is kept by your name; the letter without one is of the name shown.
    let named = match me && artoo_ui_kit::people::picture(&author).is_none() {
        true => "You",
        false => author.as_str(),
    };
    let face = discussion::avatar(named, me, 18.);
    let (rest, under) = match pending {
        true => (
            discussion::Source::Pending.edge(),
            gpui::Rgba {
                a: 0.55,
                ..discussion::Source::Pending.rail()
            },
        ),
        false => (theme::island_border(), theme::border()),
    };
    let ink = |on: gpui::Rgba| if quiet { theme::muted() } else { on };
    let text = crate::coded::coded(words.clone(), code, 2);
    div()
        .id(id)
        .group(GROUP)
        .relative()
        .overflow_hidden()
        .px(px(12.))
        .pt(px(9.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(tokens::RADIUS_MD))
        .border_1()
        .border_color(rest)
        .bg(if at {
            theme::tint(theme::T::Accent, 14)
        } else {
            theme::card()
        })
        .cursor_pointer()
        .when(!at, |s| {
            s.hover(move |s| s.bg(theme::overlay(5)).border_color(under))
        })
        .when(at, |s| {
            s.child(edge(theme::accent(), 2., tokens::RADIUS_MD))
        })
        .child(
            div()
                .h(px(16.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::muted())
                .child(glyph)
                .child(
                    hover::name(key("place"), place)
                        .flex_shrink(1.)
                        .min_w_0()
                        .font_family(theme::code_font()),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        // What can be done stands over it while the pointer is on the card.
                        .when(!acts.is_empty(), |s| {
                            s.group_hover(GROUP, |s| s.invisible())
                        })
                        .children(end),
                ),
        )
        .child(
            div()
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(tokens::FONT_SIZE_BODY))
                .child(face)
                .child(
                    hover::cut(key("who"), if me { "You".to_owned() } else { author })
                        .flex_shrink(1.)
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink(theme::text())),
                )
                .when(pending, |s| {
                    s.child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(theme::muted())
                            .child("Not sent"),
                    )
                })
                .child(div().flex_1())
                .children((notes > 0).then(|| {
                    div()
                        .id(key("count"))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .text_size(px(tokens::FONT_SIZE_SMALL))
                        .text_color(theme::faint())
                        .child(
                            icons::icon("message")
                                .size(px(12.))
                                .text_color(theme::faint()),
                        )
                        .child(notes.to_string())
                        .tip(format::plural(notes, "comment"))
                })),
        )
        .child(
            hover::cut_to_with(key("words"), words, text, 2)
                .pr(px(16.))
                .text_size(px(tokens::FONT_SIZE_BODY))
                .line_height(px(20.))
                .text_color(ink(theme::body())),
        )
        .children((!acts.is_empty()).then(|| {
            div()
                .absolute()
                .top(px(4.))
                .right(px(5.))
                .p(px(1.))
                .flex()
                .gap(px(1.))
                .rounded(px(7.))
                .bg(theme::floating())
                .border_1()
                .border_color(theme::float_ring())
                .shadow(theme::shadow(4))
                .invisible()
                .group_hover(GROUP, |s| s.visible())
                .children(acts)
        }))
}

/// A time at a line's end, faint.
fn when(ago: String) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::faint())
        .child(ago)
        .into_any_element()
}

/// A resolved discussion's tick, on a quiet disc (The Design's `.dz-res-g`).
fn tick() -> AnyElement {
    div()
        .flex_none()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::overlay(7))
        .child(
            icons::icon("check")
                .size(px(10.))
                .text_color(theme::muted()),
        )
        .into_any_element()
}

/// What became of the line a discussion was written on, as a chip (The Design's `.dz-chip`): `Changed` in the
/// attention's colour, `Line gone` quiet.
fn became(word: &'static str) -> Div {
    let gone = word == "Line gone";
    let (ink, ground) = match gone {
        true => (theme::muted(), theme::overlay(6)),
        false => (
            theme::attention_text(),
            theme::tint(theme::T::Attention, 12),
        ),
    };
    div()
        .flex_none()
        .h(px(16.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(tokens::RADIUS_XS))
        .bg(ground)
        .text_size(px(tokens::FONT_SIZE_CAPTION))
        .text_color(ink)
        .child(word)
}

/// One of a card's acts under the pointer: a glyph alone, `red` the one that deletes.
fn act(
    id: gpui::ElementId,
    glyph: &'static str,
    tip: &'static str,
    red: bool,
    run: impl Fn(&mut App) + 'static,
) -> AnyElement {
    use artoo_ui_kit::components::{Kind, Size, button};
    let ink = if red {
        theme::removed()
    } else {
        theme::muted()
    };
    button(id, Kind::Quiet, Size::Row)
        .w(px(24.))
        .px(px(0.))
        .child(icons::icon(glyph).size(px(14.)).text_color(ink))
        .tip(tip)
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            run(cx)
        })
        .into_any_element()
}

/// A comment's first words on one line, and which of them are code; as written unless `rich`.
fn said(body: &str, rich: bool) -> (String, Vec<Range<usize>>) {
    match rich {
        true => artoo_core::markdown::plain_coded(body),
        false => (one_line(body, false), Vec::new()),
    }
}

/// The window's tabs (the kit's): Open, Outdated, Resolved, each with how many it holds.
fn tabs(shown: Tab, counts: [usize; 3], on_fold: &OnFold) -> Div {
    use artoo_ui_kit::components;
    let tab = |id: &'static str, word: &'static str, tab: Tab, n: usize| {
        let on_fold = on_fold.clone();
        components::tab(id, shown == tab)
            .child(components::tab_words(word, Some(n)))
            .on_click(move |_: &ClickEvent, _, cx| on_fold(Fold::Tab(tab), cx))
    };
    components::tabs()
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
        ))
}

/// What the window draws: the list, and under it the field that comments on the request.
struct DiscussionsView {
    requests: Entity<Requests>,
    host: Rc<dyn DiscussionsHost>,
    /// The tab's, where the branches are.
    services: Weak<Services>,
    acts: Acts,
    /// What is folded in it, and the discussion open one level down.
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

/// What the window has folded and opened (#199).
#[derive(Default)]
pub struct Folds {
    /// The tab shown.
    pub tab: Tab,
    /// The long discussions whose middle is unfolded (Design round 88, A3).
    pub middles: HashSet<String>,
    /// The discussion opened one level down, the list under it (Design round 88, A3, A6).
    pub level: Option<String>,
    /// The groups folded by their heads: Pending, Open (Design round 88, A1).
    pub shut: HashSet<&'static str>,
    /// What lets a fold grow in and out.
    pub(crate) folding: Folding,
}

/// One fold of the window opened or closed; a tab picked.
pub enum Fold {
    Tab(Tab),
    /// A long discussion's folded middle clicked (Design round 88, A3).
    Middle(String),
    /// A discussion opened one level down (Design round 88, A3, A6).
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
                    Fold::Middle(id) => {
                        folds.folding.marks.mark(middle_key(&id));
                        if !folds.middles.remove(&id) {
                            folds.middles.insert(id);
                        }
                    }
                    Fold::Level(id) => folds.level = Some(id),
                    Fold::Group(word) => {
                        folds.folding.marks.mark(word);
                        if !folds.shut.remove(word) {
                            folds.shut.insert(word);
                        }
                    }
                }
            }
            view.update(cx, |_, cx| {
                motion::redraw_after(cx);
                cx.notify()
            })
            .ok();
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
            cx,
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
    pub composer: Option<(Option<usize>, artoo_ui_kit::thread::Writing)>,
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

    /// The Discussions tool window (Design round 88): Open — your pending comments, then the discussions still open,
    /// each group folding by its head —, Outdated with what became of each line, and Resolved, quieter; public ones
    /// only, the agent's are the Agents window's (#76). A click shows one in the diff, its card lit while the diff is
    /// at it; a general one and a resolved one open one level down.
    pub fn discussions_window(
        &self,
        look: Listing,
        latest: Option<usize>,
        acts: Acts,
        unfolded: Unfolded,
        cx: &App,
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
        // A request comment's composer goes in the foot; a discussion's under it, one level down.
        let (mut reply_box, mut comment_box) = (None, None);
        match composer {
            Some((Some(ix), element)) => reply_box = Some((ix, element)),
            Some((None, writing)) => comment_box = Some(writing.editor),
            None => {}
        }
        // One level down: the discussion alone, its notes and its foot (Design round 88, A3, A6).
        let leveled = (folds.level.as_ref())
            .and_then(|id| threads.iter().enumerate().find(|(_, t)| &t.id == id));
        if let Some((ix, t)) = leveled {
            let composer = reply_box.filter(|(r, _)| *r == ix).map(|(_, e)| e);
            let body = div()
                .id("comments-level")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(self.opened_meta(ix, t, &acts))
                .child(self.opened(ix, t, &look, folds, &on_fold, composer, &acts, cx));
            return DiscussionsWindow {
                body: body.into_any_element(),
                foot: None,
            };
        }
        let old: Vec<usize> = match look.showing {
            true => self.outdated_open(),
            false => Vec::new(),
        };
        let (resolved, open): (Vec<_>, Vec<_>) = (threads.iter().enumerate())
            .filter(|(ix, _)| !old.contains(ix))
            .partition(|(_, t)| t.resolved);
        let counts = [open.len(), old.len(), resolved.len()];
        let (pending, total) = (drafts.len(), threads.len() + drafts.len());
        let empty = |words: &'static str| {
            div()
                .px(px(12.))
                .py(px(8.))
                .text_size(px(tokens::FONT_SIZE_BODY))
                .text_color(theme::faint())
                .child(words)
                .into_any_element()
        };
        let cards = || div().flex().flex_col().gap(px(6.));
        let rows = |list: Vec<(usize, &Thread)>| {
            let rows = list.into_iter();
            rows.map(|(ix, t)| self.discussion_row(ix, t, &look, &acts, &on_fold))
                .collect::<Vec<_>>()
        };
        let body = div()
            .id("comments-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(12.))
            .flex()
            .flex_col()
            .children((total > 0).then(|| tabs(folds.tab, counts, &on_fold).mb(px(8.))));
        let body = match folds.tab {
            _ if total == 0 && self.reading => body.child(skeleton("discussions-loading", 3)),
            _ if total == 0 => body.child(empty("No comments yet")),
            // Each group folds by its head (Design round 88, A1).
            Tab::Open => {
                let group = |word: &'static str, count: usize, rows: Vec<AnyElement>| {
                    let (on_fold, shut) = (on_fold.clone(), folds.shut.contains(word));
                    let rows = cards().pt(px(6.)).pb(px(12.)).children(rows);
                    (count > 0).then(|| {
                        div()
                            .flex()
                            .flex_col()
                            .child(heading(word, count, shut).on_click(
                                move |_: &ClickEvent, _, cx| on_fold(Fold::Group(word), cx),
                            ))
                            .children(folds.folding.draw(word, !shut, rows))
                    })
                };
                let drafts = (drafts.iter().enumerate())
                    .map(|(ix, d)| self.draft_row(ix, d, &look, &acts))
                    .collect();
                body.children(group("Pending", pending, drafts))
                    .children(group("Open", open.len(), rows(open)))
                    .when(pending + counts[0] == 0, |s| s.child(empty("Nothing open")))
            }
            Tab::Outdated if old.is_empty() => body.child(empty("Nothing outdated")),
            Tab::Outdated => body.child(cards().children(
                (old.iter()).map(|&ix| self.outdated_row(ix, &look, latest, &acts, &on_fold)),
            )),
            Tab::Resolved if resolved.is_empty() => body.child(empty("Nothing resolved")),
            Tab::Resolved => body.child(cards().children(rows(resolved))),
        };
        DiscussionsWindow {
            body: body.into_any_element(),
            foot: match comment_box {
                Some(composer) => Some(composer),
                None => look.showing.then(|| self.comment_field(&acts)),
            },
        }
    }

    /// The window's foot (Design round 88): your face and a field that comments on the request as a whole (#199), which
    /// opens its composer. The review is submitted from the page's head, not from here.
    fn comment_field(&self, acts: &Acts) -> AnyElement {
        let acts = acts.clone();
        let says = self.current.map_or_else(
            || "Comment on the request".to_owned(),
            |iid| format!("Comment on {}", words::number(iid)),
        );
        let me = self.login.as_deref().unwrap_or("You");
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(discussion::avatar(me, true, 18.))
            .child(
                div()
                    .id("comment-on-request")
                    .flex_1()
                    .min_w_0()
                    .h(px(tokens::CONTROL_HEIGHT))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(tokens::RADIUS_SM))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::overlay(2))
                    .cursor_text()
                    .text_size(px(tokens::FONT_SIZE_SMALL))
                    .text_color(theme::muted())
                    .hover(|s| s.bg(theme::overlay(4)))
                    .child(hover::cut(
                        "comment-on-request-words",
                        words::say(&says).into_owned(),
                    ))
                    .on_click(move |_: &ClickEvent, _, cx| acts(Act::CommentOnRequest, cx)),
            )
            .into_any_element()
    }

    /// The discussions under Outdated: written on an earlier version and not resolved, listed apart (#46), the newest
    /// version's first. Resolved, one is with the resolved: left under Outdated, it read as if Resolve had done nothing.
    fn outdated_open(&self) -> Vec<usize> {
        (self.outdated_by_version().into_iter())
            .flat_map(|(_, list)| list)
            .filter(|&ix| !self.threads[ix].resolved)
            .collect()
    }

    /// Whether note `n` is yours.
    fn mine(&self, n: &artoo_hosts_api::Note) -> bool {
        self.login.as_deref() == Some(n.login.as_str())
    }

    /// What can be done with discussion `t` from its card, under the pointer (Design round 88, A1's note): Reply where it
    /// can be written, Resolve or Reopen, and Delete on your own.
    fn row_acts(
        &self,
        ix: usize,
        t: &Thread,
        reply: Option<OnAct>,
        acts: &Acts,
    ) -> Vec<AnyElement> {
        let id = |part: &'static str| {
            gpui::ElementId::from((gpui::ElementId::from(("comment-act", ix)), part))
        };
        let mut all = Vec::new();
        if let Some(reply) = reply {
            all.push(act(id("reply"), "reply", "Reply", false, move |cx| {
                reply(cx)
            }));
        }
        if t.resolvable {
            let (glyph, tip) = match t.resolved {
                true => ("undo", "Reopen"),
                false => ("check", "Resolve"),
            };
            let acts = acts.clone();
            all.push(act(id("resolve"), glyph, tip, false, move |cx| {
                acts(Act::ToggleResolved(ix), cx)
            }));
        }
        if let Some(note) = t.notes.first().filter(|n| self.mine(n) && !is_temp(n.id)) {
            let (acts, note) = (acts.clone(), note.id);
            all.push(act(id("delete"), "trash", "Delete…", true, move |cx| {
                acts(Act::DeleteNote { thread: ix, note }, cx)
            }));
        }
        all
    }

    /// Discussion `t` as a card that says `end` at its place's end.
    fn thread_card(
        &self,
        ix: usize,
        t: &Thread,
        look: &Listing,
        end: Vec<AnyElement>,
        row_acts: Vec<AnyElement>,
        acts: &Acts,
    ) -> gpui::Stateful<Div> {
        let first = &t.notes[0];
        // Faded while a change to it waits on the host (#139).
        let waits = self.thread_waits(&t.id).is_some()
            || t.notes.iter().any(|n| self.note_time(n.id, n.created).1);
        let drawn = card(Row {
            id: ("comment-mr", ix),
            place: where_of(t),
            general: t.path.is_none(),
            end,
            author: first.author.clone(),
            me: self.mine(first),
            pending: false,
            notes: t.notes.len(),
            words: said(&first.body, look.rich),
            quiet: t.resolved,
            at: look.at == Some(ix) && !t.resolved,
            acts: if waits { Vec::new() } else { row_acts },
        });
        let (acts, note) = (acts.clone(), first.id);
        drawn
            .when(waits, |s| s.opacity(FADED))
            // Its right click: its first note's menu, as in the diff.
            .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let at = e.position;
                acts(
                    Act::NoteMenu {
                        thread: ix,
                        note,
                        at,
                    },
                    cx,
                )
            })
    }

    /// A discussion under Open or Resolved. A click on one whose line is in the diff shows it there; a general one and a
    /// resolved one open one level down.
    fn discussion_row(
        &self,
        ix: usize,
        t: &Thread,
        look: &Listing,
        acts: &Acts,
        on_fold: &OnFold,
    ) -> AnyElement {
        let mut end = vec![when(format::short_ago(t.notes[0].created))];
        if t.resolved {
            end.insert(0, tick());
        }
        let in_diff = t.path.is_some() && !t.resolved;
        let open: OnAct = {
            let (acts, on_fold, id) = (acts.clone(), on_fold.clone(), t.id.clone());
            Rc::new(move |cx| match in_diff {
                true => acts(Act::ShowThread(ix), cx),
                false => {
                    acts(Act::PickThread(ix), cx);
                    on_fold(Fold::Level(id.clone()), cx)
                }
            })
        };
        let reply = (!t.resolved).then(|| -> OnAct {
            let (acts, open) = (acts.clone(), open.clone());
            Rc::new(move |cx| {
                open(cx);
                acts(Act::Reply(ix), cx)
            })
        });
        let row_acts = self.row_acts(ix, t, reply, acts);
        self.thread_card(ix, t, look, end, row_acts, acts)
            .on_click(move |_: &ClickEvent, _, cx| open(cx))
            .into_any_element()
    }

    /// An outdated discussion: what became of its line since — `Changed` or `Line gone`, nothing when unchanged — beside
    /// when it began, no version (Design round 88, A4). A click shows its line where it is now, else the versions
    /// compared since; one whose line is gone with nothing to compare opens one level down. Outdated is not done: it
    /// is answered and resolved here as an open one is (the owner, 2026-12-03, 2026-12-25), its reply written on its
    /// line where that still is, else one level down.
    fn outdated_row(
        &self,
        ix: usize,
        look: &Listing,
        latest: Option<usize>,
        acts: &Acts,
        on_fold: &OnFold,
    ) -> AnyElement {
        let t = &self.threads[ix];
        let history = self.histories.get(&t.id);
        let line_now = history.and_then(|h| h.line_now);
        let since = history.and_then(|h| match (h.changed(), h.line_now) {
            (_, None) => Some("Line gone"),
            (true, _) => Some("Changed"),
            (false, _) => None,
        });
        // What a click does: the line where it is now, or (gone) the versions compared.
        let shows = match (line_now, self.compare_label(ix, latest)) {
            (Some(_), _) => "Show its line now".to_owned(),
            (None, Some(compare)) => compare,
            (None, None) => String::new(),
        };
        let mut end = vec![when(format::short_ago(t.notes[0].created))];
        if let Some(word) = since {
            let chip = became(word)
                .id(("comment-old-line", ix))
                .tip(self.since_comment(ix).unwrap_or_default());
            end.insert(0, chip.into_any_element());
        }
        let reply: OnAct = {
            let (acts, on_fold, id) = (acts.clone(), on_fold.clone(), t.id.clone());
            Rc::new(move |cx| {
                match line_now {
                    Some(_) => acts(Act::ShowThread(ix), cx),
                    None => on_fold(Fold::Level(id.clone()), cx),
                }
                acts(Act::Reply(ix), cx)
            })
        };
        let row_acts = self.row_acts(ix, t, (!t.resolved).then_some(reply), acts);
        let (acts_, on_fold, id) = (acts.clone(), on_fold.clone(), t.id.clone());
        let written = history.is_some();
        self.thread_card(ix, t, look, end, row_acts, acts)
            .when(!shows.is_empty(), |s| s.tip(shows))
            .on_click(move |_: &ClickEvent, _, cx| match line_now {
                // Its line in the diff, the card lit while the diff is at it.
                Some(_) => acts_(Act::ShowThread(ix), cx),
                None if written => acts_(Act::CompareSince(ix), cx),
                None => on_fold(Fold::Level(id.clone()), cx),
            })
            .into_any_element()
    }

    /// A pending comment, yours and not sent yet. A click shows its line; its right click sends it alone or deletes it
    /// (#199), as its acts under the pointer do.
    fn draft_row(&self, ix: usize, d: &Draft, look: &Listing, acts: &Acts) -> AnyElement {
        let (place, target, old) = self.draft_where(d);
        let id = d.id;
        let waits = self.draft_waits(id).is_some();
        let agent = look.agents.get(&id);
        let (mut words, mut code) = said(&d.body, look.rich);
        // An agent's after its name (#150).
        if let Some(agent) = agent {
            let lead = format!("{agent}: ");
            for r in &mut code {
                *r = r.start + lead.len()..r.end + lead.len();
            }
            words.insert_str(0, &lead);
        }
        // Sent alone on GitLab; GitHub sends it with its review only (#138).
        let send = (!waits && !look.github && !is_temp(id)).then(|| {
            let acts = acts.clone();
            let key = gpui::ElementId::from(("comment-draft-send", ix));
            act(key, "send", "Send now, alone", false, move |cx| {
                acts(Act::SendNow(id), cx)
            })
        });
        let drawn = card(Row {
            id: ("comment-draft", ix),
            place,
            general: target.is_none(),
            end: Vec::new(),
            author: self.login.clone().unwrap_or_else(|| "You".to_owned()),
            me: true,
            pending: true,
            notes: 0,
            words: (words, code),
            quiet: false,
            at: false,
            acts: send.into_iter().collect(),
        });
        let (menu, show) = (acts.clone(), acts.clone());
        drawn
            .when(waits, |s| s.opacity(FADED))
            .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                menu(Act::PendingMenu { id, at: e.position }, cx)
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                if let Some((path, line)) = target.clone() {
                    show(Act::JumpToLine { path, line, old }, cx)
                }
            })
            .into_any_element()
    }

    /// Over an opened discussion: how many comments and whose turn (Design round 88, A3), or who resolved it and when,
    /// with the way to its line (A6).
    fn opened_meta(&self, ix: usize, t: &Thread, acts: &Acts) -> Div {
        use artoo_ui_kit::components::{Size, icon_button};
        let line = div()
            .min_h(px(20.))
            .px(px(2.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(tokens::FONT_SIZE_SMALL))
            .text_color(theme::faint());
        if t.resolved {
            let by = t.resolved_by.as_ref().map(|(name, login)| {
                match self.login.as_deref() == Some(login.as_str()) {
                    true => "you",
                    false => name.as_str(),
                }
            });
            let mut said = match by {
                Some(by) => format!("Resolved by {by}"),
                None => "Resolved".to_owned(),
            };
            if t.resolved_at != 0 {
                said = format!("{said} · {}", format::short_ago(t.resolved_at));
            }
            let to_line = t.path.is_some().then(|| {
                let acts = acts.clone();
                icon_button(("resolved-to-line", ix), "arrow-right", Size::Bar)
                    .my(px(-4.))
                    .tip("Show it on the page")
                    .on_click(move |_: &ClickEvent, _, cx| acts(Act::ShowThread(ix), cx))
            });
            return line
                .child(tick())
                .child(hover::cut("resolved-by", said).flex_1().min_w_0())
                .children(to_line);
        }
        let turn = waiting_on(t, self.login.as_deref()).map(|turn| {
            let yours = turn.ends_with("you");
            let (ink, ground) = match yours {
                true => (theme::accent_text(), theme::tint(theme::T::Accent, 24)),
                false => (theme::faint(), gpui::transparent_black().into()),
            };
            let disc = div()
                .flex_none()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(ground)
                .child(icons::icon("reply").size(px(12.)).text_color(ink));
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(disc)
                .child(turn.replacen('w', "W", 1))
        });
        let count = format::plural(t.notes.len(), "comment");
        line.child(count)
            .when(turn.is_some(), |s| s.child("·"))
            .children(turn)
    }

    /// Discussion `t` whole, as Overview's card without its head, which the window's says: its first two notes and its
    /// last two, a long one's middle behind a band (Design round 88, A3), then its foot, or nothing while a reply is
    /// written under it.
    #[allow(clippy::too_many_arguments)]
    fn opened(
        &self,
        ix: usize,
        t: &Thread,
        look: &Listing,
        folds: &Folds,
        on_fold: &OnFold,
        replying: Option<artoo_ui_kit::thread::Writing>,
        acts: &Acts,
        cx: &App,
    ) -> Div {
        let author = (self.current.and_then(|iid| self.find(iid))).map(|m| m.author.as_str());
        let note = |k: usize, room: (f32, f32)| {
            let n = &t.notes[k];
            let (_, going) = self.note_time(n.id, n.created);
            let mine = self.mine(n);
            let said: cards::Said = (
                if mine {
                    "You".to_owned()
                } else {
                    n.author.clone()
                },
                mine,
                (!going).then_some(n.created),
                n.body.clone(),
            );
            let more = (k == 0)
                .then(|| cards::note_more(("opened-more", ix), ix, n.id, acts).into_any_element());
            let drawn = cards::NoteDraw {
                key: format!("opened-{}-{k}", t.id),
                said: &said,
                author: author == Some(n.author.as_str()),
                room,
                folded: None,
                panel: true,
                more,
                base: look.base.as_deref(),
            };
            cards::note_menu(cards::note_row(drawn, cx), ix, n.id, acts)
        };
        // The first of a run, at the card's edge or a band's, and those after it.
        let after = |first: bool| (if first { cards::EDGE } else { cards::NEXT }, cards::EDGE);
        let n = t.notes.len();
        let hidden = n.saturating_sub(2 * KEPT);
        // One note alone is not worth a band.
        let (head, tail) = if hidden > 1 { (KEPT, n - KEPT) } else { (n, n) };
        let band = (hidden > 1).then(|| {
            let (open, key) = (folds.middles.contains(&t.id), middle_key(&t.id));
            let notes = div()
                .flex()
                .flex_col()
                .children((head..tail).map(|k| note(k, cards::between_room(k - head, hidden))));
            let (on_fold, id) = (on_fold.clone(), t.id.clone());
            div()
                .flex()
                .flex_col()
                .child(
                    cards::more_band(("comment-mr-middle", ix), hidden, open).on_click(
                        move |_: &ClickEvent, _, cx| on_fold(Fold::Middle(id.clone()), cx),
                    ),
                )
                .children(folds.folding.draw(&key, open, notes))
        });
        let me = self.login.as_deref().unwrap_or("You");
        let (reply, resolve) = (acts.clone(), acts.clone());
        let id = ("general-reply", ix);
        let resolve = move |cx: &mut App| resolve(Act::ToggleResolved(ix), cx);
        let foot = if t.resolved && replying.as_ref().is_none_or(|w| w.leaving) {
            cards::reopen_foot(id, resolve)
        } else {
            let line = cards::reply_line(
                id,
                t.resolvable.then_some(t.resolved),
                move |cx| reply(Act::Reply(ix), cx),
                resolve,
            );
            let key = format!("window-{}", t.id);
            cards::reply_foot(&folds.folding.heights, &key, me, line, replying)
        };
        div()
            .flex()
            .flex_col()
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::card())
            .children((0..head).map(|k| note(k, after(k == 0))))
            .children(band)
            .children((tail..n).map(|k| note(k, after(k == tail))))
            .child(foot)
    }
}

/// What a click on a card, or on one of its acts, does.
type OnAct = Rc<dyn Fn(&mut App)>;

/// The notes a long discussion opened keeps at each end, its middle folded (Design round 88, A3).
const KEPT: usize = 2;

/// The fold of discussion `id`'s middle, among the window's folds.
fn middle_key(id: &str) -> String {
    format!("{id}#middle")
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
            .bg(theme::card())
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
    fn an_outdated_discussion_resolved_leaves_outdated() {
        let old = |resolved| Thread {
            path: Some("a.rs".to_owned()),
            outdated: true,
            ..thread(vec![note("ann", "Ann")], true, resolved)
        };
        let rq = Requests {
            threads: vec![old(false), old(true)],
            ..Default::default()
        };
        assert_eq!(rq.outdated_open(), [0]);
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
