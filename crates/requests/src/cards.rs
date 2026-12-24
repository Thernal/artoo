//! Overview's discussions (#241, Design rounds 45 and 46): a section after the description — a card per open
//! discussion and per pending comment, the line's composer at its end; with none, the section stays. A card: who
//! and when on top, its chevron folding it to two lines; the first note and the last with `N more` between; the
//! place last, with `Changed` or `Line gone` when the line moved on, and whose turn.

use crate::pagefresh::mark;
use crate::requests::{Act, Acts, Requests};
use crate::waiting::FADED;
use artoo_hosts_api::{Draft, Note, Thread};
use artoo_ui_kit::format;
use artoo_ui_kit::hover::{self, Hover};
use artoo_ui_kit::markdown;
use artoo_ui_kit::{discussion, icons, motion, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, MouseButton, MouseDownEvent, div, prelude::*,
};
use std::rc::Rc;

/// What a click on a card does.
type Opener = Rc<dyn Fn(&mut App)>;

/// A card's words about where it is.
struct Place {
    /// `LoginViewModel.kt` and `:46`; none on the request as a whole.
    file: Option<(String, Option<u32>)>,
    /// `Changed`, `Line gone`: the line since it was written.
    since: Option<&'static str>,
}

/// A note as a card says it: who, whether it is yours, when, and its words.
pub(crate) type Said = (String, bool, Option<i64>, String);

/// What `Act::FoldCard` is given to show the notes between a discussion's first and last, or fold them again.
fn between_key(id: &str) -> String {
    format!("{id}#between")
}

/// The band between a discussion's first comment and its last (The Design's `.tfold`): how many stand between them,
/// hairlines above and below; `open`, the same band folds them again.
pub(crate) fn more_band(
    id: impl Into<gpui::ElementId>,
    count: usize,
    open: bool,
) -> gpui::Stateful<Div> {
    let (glyph, said) = match open {
        true => ("fold", format!("Fold {}", format::plural(count, "comment"))),
        false => ("unfold", format::plural(count, "more comment")),
    };
    div()
        .id(id)
        .h(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(9.))
        .pl(px(17.))
        .pr(px(14.))
        .border_y_1()
        .border_color(theme::island_border())
        .bg(theme::overlay(2))
        .text_size(px(12.5))
        .text_color(theme::muted())
        .cursor_pointer()
        .hover(|s| s.bg(theme::overlay(4)).text_color(theme::text()))
        .child(
            icons::icon(glyph)
                .size(px(14.))
                .flex_none()
                .text_color(theme::faint()),
        )
        .child(said)
}

/// The room over a card's first note, or one after a band, and under its last: as much over the words as under them.
pub(crate) const EDGE: f32 = 12.;
/// The room over a note that follows another, whose own room under it is `EDGE`.
pub(crate) const NEXT: f32 = 4.;
/// A line of a note's words.
const LINE: f32 = 21.;

/// How a part of a card folds: its key, the mark its toggle set, whether it is open, and what it holds.
pub(crate) type DrawFold<'a> = &'a dyn Fn(String, &str, bool, AnyElement) -> Option<AnyElement>;

/// A discussion folding (the owner, 2026-12-24): its first note stays where it is, face, name and time; its words
/// close to one line and the rest of the card folds under them.
#[derive(Clone, Copy)]
pub(crate) struct Folded<'a> {
    pub open: bool,
    /// Folded or opened a moment ago.
    pub moving: bool,
    /// The mark its toggle sets.
    pub mark: &'a str,
    pub draw: DrawFold<'a>,
    /// How tall what grows is.
    pub heights: &'a artoo_ui_kit::room::Heights,
}

impl Folded<'_> {
    /// The first note's words: folded, their first line; opened, they grow from it, the same words in the same place.
    /// Those that begin with something other than a line of text (a heading, a list, a picture) are `line` when
    /// folded, one gone before the other comes.
    pub(crate) fn words(self, key: &str, body: &str, line: Div, full: AnyElement) -> Div {
        let key = format!("{key}-words");
        let same = starts_as_a_line(body);
        let height = self.heights.get(&key).max(LINE);
        let inner = div()
            .relative()
            .flex_none()
            .child(full)
            .child(self.heights.measure(key.clone()));
        let full = motion::toward(
            div().min_h(px(LINE)).overflow_hidden().child(inner),
            gpui::SharedString::from(key.clone()),
            self.open,
            self.moving,
            motion::BASE,
            move |el, v| {
                let el = el.when(!same, |el| el.opacity((2. * v - 1.).clamp(0., 1.)));
                match v >= 0.999 {
                    true => el,
                    false => el.max_h(gpui::px(motion::mix(f32::from(px(LINE)), height, v))),
                }
            },
        );
        let line = (!same && (!self.open || self.moving)).then(|| {
            motion::toward(
                div().absolute().top_0().left_0().right_0().child(line),
                gpui::SharedString::from(format!("{key}-line")),
                !self.open,
                self.moving,
                motion::BASE,
                |el, v| el.opacity((2. * v - 1.).clamp(0., 1.)),
            )
        });
        div().relative().child(full).children(line)
    }

    /// What only the folded card shows, fading as it opens.
    pub(crate) fn shut(self, key: String, el: Div) -> Option<AnyElement> {
        (!self.open || self.moving).then(|| {
            motion::toward(
                el,
                gpui::SharedString::from(key),
                !self.open,
                self.moving,
                motion::BASE,
                |el, v| el.opacity(v),
            )
        })
    }

    /// The rest of the card, under the first note.
    pub(crate) fn rest(self, key: &str, rest: impl FnOnce() -> AnyElement) -> Option<AnyElement> {
        (self.open || self.moving)
            .then(|| (self.draw)(format!("{key}-rest"), self.mark, self.open, rest()))
            .flatten()
    }
}

/// Whether `body`'s markdown begins with a plain line of text, which reads the same alone.
fn starts_as_a_line(body: &str) -> bool {
    let line = body.trim_start().lines().next().unwrap_or_default();
    let marked = line.starts_with(['#', '>', '-', '*', '+', '|', '!', '<', '~'])
        || line.starts_with("```")
        || line.starts_with(|c: char| c.is_ascii_digit());
    !line.is_empty() && !marked
}

/// How many answers a folded discussion holds, before its chevron.
pub(crate) fn replies(count: usize) -> Option<Div> {
    (count > 0).then(|| {
        div()
            .flex_none()
            .text_size(px(12.))
            .text_color(theme::faint())
            .child(format::plural(count, "reply"))
    })
}

/// The chevron that folds a discussion and opens it, in one place in both (the owner, 2026-12-24).
pub(crate) fn fold_button(
    id: impl Into<gpui::ElementId>,
    open: bool,
    key: Option<&'static str>,
) -> gpui::Stateful<Div> {
    let said = if open { "Fold" } else { "Expand" };
    div()
        .id(id)
        .flex_none()
        .cursor_pointer()
        .child(discussion::fold_chevron(open))
        .tip(match key {
            Some(key) => format!("{said}  {key}"),
            None => said.to_owned(),
        })
}

/// A note as a discussion's card draws it, on Overview and in the Discussions window.
pub(crate) struct NoteDraw<'a> {
    /// Its key among the window's elements.
    pub key: String,
    pub said: &'a Said,
    /// The request's author wrote it: tagged.
    pub author: bool,
    /// The room over it and under it.
    pub room: (f32, f32),
    /// The card's first note, which folds to a line of it.
    pub folded: Option<Folded<'a>>,
    /// The ⋯ at its line's end.
    pub more: Option<AnyElement>,
    /// Where its links start from.
    pub base: Option<&'a str>,
}

/// A note as Design round 86 draws it: the face at the left, the name, its role and when on a line, what was said
/// under the name.
pub(crate) fn note_row(n: NoteDraw, cx: &App) -> Div {
    let (name, mine, when, body) = n.said;
    let key = gpui::SharedString::from(n.key);
    let part = |part: &'static str| gpui::ElementId::from((key.clone().into(), part));
    let full = || {
        div()
            .child(markdown::body(body, true, key.clone(), n.base, None, cx))
            .into_any_element()
    };
    let said = match n.folded {
        Some(folded) => {
            let line = hover::cut(part("folded"), format::one_line(body, true));
            folded.words(&key, body, div().child(line), full())
        }
        None => div().child(full()),
    }
    .text_color(theme::body());
    div()
        .flex()
        .gap(px(10.))
        .pt(px(n.room.0))
        .px(px(14.))
        .pb(px(n.room.1))
        .child(discussion::avatar(name, *mine, 20.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                // As the diff's note has it (`discussion::note`).
                .gap(px(6.))
                .text_size(px(13.))
                .child(
                    div()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            hover::cut(part("who"), name.clone())
                                .min_w_0()
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .children(n.author.then(|| discussion::role("Author")))
                        .children(when.map(|at| {
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(theme::faint())
                                .child(format::short_ago(at))
                        }))
                        .children(
                            (n.more).map(|more| div().flex_1().flex().justify_end().child(more)),
                        ),
                )
                .child(said),
        )
}

/// `el`, note `note` of discussion `thread`, with its right click: its menu, as in the diff.
pub(crate) fn note_menu(el: Div, thread: usize, note: u64, acts: &Acts) -> Div {
    let acts = acts.clone();
    el.on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
        cx.stop_propagation();
        let at = e.position;
        acts(Act::NoteMenu { thread, note, at }, cx)
    })
}

/// The discussion's ⋯, on its first note (Design's note): the menu that note's right click opens.
pub(crate) fn note_more(
    id: impl Into<gpui::ElementId>,
    thread: usize,
    note: u64,
    acts: &Acts,
) -> gpui::Stateful<Div> {
    use artoo_ui_kit::components::{Size, icon_button};
    let acts = acts.clone();
    icon_button(id, "ellipsis", Size::Inner)
        .tip("More")
        .on_click(move |e: &ClickEvent, _, cx| {
            cx.stop_propagation();
            let at = e.position();
            acts(Act::NoteMenu { thread, note, at }, cx)
        })
}

/// A discussion's foot, on Overview, in the diff, in the Discussions window and the Inbox alike: your face, which stays
/// where it is, and `line` (a quiet Reply…, Resolve beside it), which grows into the reply being written (`writing`)
/// and back (the owner, 2026-12-24). The card is the only box.
pub(crate) fn reply_foot(
    heights: &artoo_ui_kit::room::Heights,
    key: &str,
    me: &str,
    line: AnyElement,
    writing: Option<AnyElement>,
) -> Div {
    let on = writing.is_some();
    let (now, was) = match writing {
        Some(editor) => {
            let editor = div()
                .id("reply-open")
                .flex()
                .cursor_default()
                .child(editor)
                // A press in it is not the card's, which goes to its line.
                .on_click(|_: &ClickEvent, _, cx| cx.stop_propagation());
            (editor.into_any_element(), Some(line))
        }
        None => (line, None),
    };
    let swap = artoo_ui_kit::motion::swap(heights, format!("reply-{key}"), on, now, was);
    div()
        .py(px(6.))
        .pl(px(14.))
        .pr(px(8.))
        .border_t_1()
        .border_color(theme::island_border())
        .flex()
        .items_start()
        .gap(px(10.))
        // In line with the first line of words.
        .child(div().pt(px(5.)).child(discussion::avatar(me, true, 18.)))
        .child(div().flex_1().min_w_0().child(swap))
}

/// `reply_foot`'s line on Overview and in the Discussions window: Reply…, and Resolve at its end (`resolved`: whether it
/// is, none where it cannot be).
pub(crate) fn reply_line(
    id: (&'static str, usize),
    resolved: Option<bool>,
    reply: impl Fn(&mut App) + 'static,
    resolve: impl Fn(&mut App) + 'static,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .id(id)
                .flex_1()
                .min_w_0()
                .h(px(28.))
                // Where the field's own words stand, after its caret.
                .pl(px(1.))
                .flex()
                .items_center()
                .cursor_text()
                .text_size(px(13.))
                .text_color(theme::faint())
                .hover(|s| s.text_color(theme::muted()))
                .child("Reply\u{2026}")
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    reply(cx)
                }),
        )
        .children(resolved.map(|done| resolve_button(id, done, resolve)))
        .into_any_element()
}

/// Resolve, or Reopen, at the end of a discussion's foot.
fn resolve_button(
    id: (&'static str, usize),
    done: bool,
    resolve: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    use artoo_ui_kit::components::{Kind, Size, button_with};
    let (glyph, said) = match done {
        true => ("undo", "Reopen"),
        false => ("check", "Resolve"),
    };
    let id = gpui::ElementId::from((gpui::ElementId::from(id), "resolve"));
    button_with(id, Kind::Outlined, Size::Bar, Some(glyph), said).on_click(
        move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            resolve(cx)
        },
    )
}

/// A resolved discussion's foot: Reopen alone (Design round 88, A6).
pub(crate) fn reopen_foot(id: (&'static str, usize), resolve: impl Fn(&mut App) + 'static) -> Div {
    div()
        .py(px(6.))
        .px(px(14.))
        .border_t_1()
        .border_color(theme::island_border())
        .flex()
        .items_center()
        .child(resolve_button(id, true, resolve))
}

/// A card to draw.
struct Card {
    id: String,
    /// The first note, and the last when there are more.
    first: Said,
    last: Option<Said>,
    /// The ids of those two notes, for their right click's menu; none for a pending comment.
    ids: [Option<u64>; 2],
    /// The notes between the two with their ids, behind a band that says how many until `whole`.
    between: Vec<(u64, Said)>,
    whole: bool,
    place: Place,
    pending: bool,
    waits: bool,
    folded: bool,
    open: Opener,
    /// The discussion's place among the request's, for Reply (#255); none for a pending comment or one on its way.
    thread: Option<usize>,
    /// It waits on you (`Requests::on_you`).
    on_you: bool,
    /// It may be resolved, and is.
    resolvable: bool,
    resolved: bool,
    /// The reply being written to it, in the place of its Reply… line (#255).
    writing: Option<AnyElement>,
}

impl Requests {
    /// The section: its head with the count of cards, the cards, the resolved ones as a line that opens the
    /// window, `composer` last.
    pub(crate) fn overview_discussions(
        &self,
        window: Opener,
        show: Acts,
        composer: Option<AnyElement>,
        mut reply: Option<(usize, AnyElement)>,
        base: Option<&str>,
        cx: &App,
    ) -> AnyElement {
        let resolved = self.threads.iter().filter(|t| t.resolved).count();
        let pending: Vec<&Draft> = (self.drafts.iter())
            .filter(|d| d.reply_to.is_none())
            .collect();
        let me = self.login.as_deref();
        let (open_shown, new) = crate::page::card_order(&self.threads, &self.page.new_notes);
        let mut cards = Vec::new();
        let mut new_cards = Vec::new();
        for (ix, t) in open_shown.iter().chain(&new).enumerate() {
            let Some(first) = t.notes.first() else {
                continue;
            };
            let at = self.threads.iter().position(|x| x.id == t.id);
            // A discussion on a line opens the diff at it; a general one opens the window (#242).
            let open: Opener = match at.filter(|_| t.path.is_some()) {
                Some(at) => {
                    let show = show.clone();
                    Rc::new(move |cx: &mut App| show(Act::ShowThread(at), cx))
                }
                None => window.clone(),
            };
            let said = |n: &Note| {
                let mine = me == Some(n.login.as_str());
                let (_, going) = self.note_time(n.id, n.created);
                (
                    if mine {
                        "You".to_owned()
                    } else {
                        n.author.clone()
                    },
                    mine,
                    (!going).then_some(n.created),
                    n.body.clone(),
                )
            };
            let card = Card {
                id: t.id.clone(),
                first: said(first),
                last: t.notes.last().filter(|_| t.notes.len() > 1).map(said),
                ids: [
                    Some(first.id),
                    t.notes.last().filter(|_| t.notes.len() > 1).map(|n| n.id),
                ],
                between: match t.notes.as_slice() {
                    [_, between @ .., _] => between.iter().map(|n| (n.id, said(n))).collect(),
                    _ => Vec::new(),
                },
                whole: self.page.folded.contains(&between_key(&t.id)),
                place: Place {
                    file: t.path.as_ref().map(|p| {
                        let name = p.rsplit('/').next().unwrap_or(p);
                        (name.to_owned(), t.new_line.or(t.old_line))
                    }),
                    since: self.line_since(t),
                },
                pending: (self.drafts.iter()).any(|d| d.reply_to.as_deref() == Some(t.id.as_str())),
                waits: self.thread_waits(&t.id).is_some()
                    || t.notes.iter().any(|n| self.note_time(n.id, n.created).1),
                folded: self.page.folded.contains(&t.id),
                open,
                thread: at.filter(|_| !crate::waiting::is_temp_thread(&t.id)),
                on_you: self.on_you(t),
                resolvable: t.resolvable,
                resolved: t.resolved,
                writing: reply.take_if(|(r, _)| Some(*r) == at).map(|(_, e)| e),
            };
            let el = self
                .draw_card(("overview-thread", ix), card, &show, base, cx)
                .relative()
                .child(mark(t.id.clone(), &self.page))
                .into_any_element();
            if ix < open_shown.len() {
                cards.push(el);
            } else {
                new_cards.push(el);
            }
        }
        for (ix, d) in pending.iter().enumerate() {
            let (_, target, old) = self.draft_where(d);
            let open: Opener = match target.clone() {
                Some((path, line)) => {
                    let show = show.clone();
                    Rc::new(move |cx: &mut App| {
                        let path = path.clone();
                        show(Act::JumpToLine { path, line, old }, cx)
                    })
                }
                None => window.clone(),
            };
            let key = format!("draft-{}", d.id);
            let card = Card {
                first: ("You".to_owned(), true, None, d.body.clone()),
                last: None,
                ids: [None, None],
                between: Vec::new(),
                whole: false,
                place: Place {
                    file: self.draft_place(d).map(|(p, new, old)| {
                        let name = p.rsplit('/').next().unwrap_or(&p).to_owned();
                        (name, new.or(old))
                    }),
                    since: None,
                },
                pending: true,
                waits: self.draft_waits(d.id).is_some(),
                folded: self.page.folded.contains(&key),
                id: key,
                open,
                thread: None,
                on_you: false,
                resolvable: false,
                resolved: false,
                writing: None,
            };
            cards.push(
                self.draw_card(("overview-pending", ix), card, &show, base, cx)
                    .into_any_element(),
            );
        }
        // What came in under the page stands at the section's end, until it is gone to.
        cards.append(&mut new_cards);
        let count = cards.len();
        // 12 between its threads (Design round 86).
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Discussions")
                    // Its count, 0 too (Design round 86, A2).
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::faint())
                            .child(count.to_string()),
                    ),
            )
            .when(count == 0 && resolved == 0, |s| {
                s.child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(34.))
                        .pt(px(6.))
                        .pl(px(2.))
                        .gap(px(8.))
                        .text_size(px(13.))
                        .text_color(theme::quiet_on_card())
                        .child(
                            icons::icon("message")
                                .size(px(14.))
                                .flex_none()
                                .text_color(theme::quiet_on_card()),
                        )
                        .child("No discussions yet"),
                )
            })
            .children(cards)
            .children((resolved > 0).then(|| {
                div()
                    .id("overview-resolved")
                    .flex()
                    .items_center()
                    .py(px(2.))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::accent_text()))
                    .child(format!("{resolved} resolved"))
                    .child(div().flex_1())
                    .child("→")
                    .on_click(move |_: &ClickEvent, _, cx| window(cx))
            }))
            .children(composer.map(|c| div().pt(px(4.)).child(c)))
            .into_any_element()
    }

    /// Whether discussion `t` waits on you: still open, its last word someone else's, and you are in it — it is on your
    /// own request, you wrote in it, or a note since your last names you.
    pub(crate) fn on_you(&self, t: &Thread) -> bool {
        let Some(me) = self.login.as_deref().filter(|me| !me.is_empty()) else {
            return false;
        };
        if t.resolved || !t.resolvable || t.notes.last().is_none_or(|n| n.login == me) {
            return false;
        }
        let mine =
            (self.current.and_then(|iid| self.find(iid))).is_some_and(|m| m.author_login == me);
        let named = |body: &str| {
            artoo_core::markdown::mentions(body)
                .into_iter()
                .any(|r| body[r.start + 1..r.end].eq_ignore_ascii_case(me))
        };
        mine || t.notes.iter().any(|n| n.login == me || named(&n.body))
    }

    /// `Changed` or `Line gone` for a discussion whose line is not as it was when written; nothing when it is, or
    /// before that is known.
    fn line_since(&self, t: &Thread) -> Option<&'static str> {
        t.path.as_ref()?;
        let h = self.histories.get(&t.id)?;
        match (h.changed(), h.line_now) {
            (_, None) => Some("Line gone"),
            (true, _) => Some("Changed"),
            (false, _) => None,
        }
    }

    fn draw_card(
        &self,
        id: (&'static str, usize),
        card: Card,
        acts: &Acts,
        base: Option<&str>,
        cx: &App,
    ) -> gpui::Stateful<Div> {
        let Card {
            id: key,
            first,
            last,
            ids,
            between,
            whole,
            place,
            pending,
            waits,
            folded,
            open,
            thread,
            on_you,
            resolvable,
            resolved,
            writing,
        } = card;
        // A reply being written keeps its card open.
        let shown = !folded || writing.is_some();
        let draw = |part: String, mark: &str, open: bool, content: AnyElement| {
            self.page.folding.draw_with(&part, mark, open, content)
        };
        let folded = Folded {
            open: shown,
            moving: self.page.folding.marks.recent(&key),
            mark: &key,
            draw: &draw,
            heights: &self.page.folding.heights,
        };
        let count = between.len() + usize::from(last.is_some());
        // A click on the head folds the card or unfolds it, its chevron saying so.
        let fold = {
            let (acts, key) = (acts.clone(), key.clone());
            move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut App| {
                cx.stop_propagation();
                acts(Act::FoldCard(key.clone()), cx)
            }
        };
        // The request's author, tagged where they wrote (Design round 86).
        let author = self
            .current
            .and_then(|iid| self.find(iid))
            .map(|m| m.author.clone());
        let mut more = thread.zip(ids[0]).map(|(thread, note)| {
            note_more((id.0, id.1 * 2 + 1), thread, note, acts).into_any_element()
        });
        let menu_on = |el: Div, note: Option<u64>| match thread.zip(note) {
            Some((thread, note)) => note_menu(el, thread, note, acts),
            None => el,
        };
        let mut note = |n: usize, said: &Said, room: (f32, f32)| {
            let drawn = NoteDraw {
                key: format!("overview-card-{key}-{n}"),
                said,
                author: author.as_deref() == Some(said.0.as_str()),
                room,
                folded: (n == 0).then_some(folded),
                more: if n == 0 { more.take() } else { None },
                base,
            };
            note_row(drawn, cx)
        };
        let at = match &place.file {
            Some((name, line)) => div()
                .flex()
                .min_w_0()
                .font_family(theme::code_font())
                .child(hover::cut(("overview-place", id.1), name.clone()).min_w_0())
                .children(line.map(|n| div().child(format!(":{n}")))),
            None => div().font_family(theme::code_font()).child("General"),
        };
        // Its place heads it, a band (Design round 86): the file and line, or General; Changed; pending. A click on
        // it folds the card.
        let mut head = div()
            .h(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .bg(theme::overlay(4))
            .rounded_t(px(artoo_ui_kit::tokens::RADIUS_MD))
            .text_size(px(12.))
            .text_color(theme::body())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    // The file's own icon (Kotlin's K, Design's discussion head), the message glyph on the whole.
                    .child(match &place.file {
                        Some((name, _)) => icons::file_icon(name, 13.),
                        None => icons::icon("message")
                            .size(px(13.))
                            .text_color(theme::muted())
                            .into_any_element(),
                    })
                    .child(at),
            )
            .children(place.since.map(|word| {
                discussion::badge()
                    .px(px(6.))
                    .bg(theme::tint(theme::T::Attention, 14))
                    .text_color(theme::body())
                    .child(word)
            }))
            .child(div().flex_1())
            // Whose move it is, where it is yours (Design round 70 A).
            .when(on_you, |s| {
                s.child(discussion::waiting_on_you().mr(px(-2.)))
            });
        if pending {
            head = head.child(
                div()
                    .id(("overview-pending-mark", id.1))
                    .flex_none()
                    .child(
                        icons::icon("circle-dashed")
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .tip("Pending: only you see it until the review is submitted"),
            );
        }
        let head = head
            .children(replies(count).and_then(|n| folded.shut(format!("{key}-replies"), n)))
            .child(fold_button(("overview-fold", id.1), shown, None))
            .id(("overview-head", id.1))
            .on_click(fold.clone())
            .border_b_1()
            .border_color(theme::island_border());
        let el = div()
            .id(id)
            .flex()
            .flex_col()
            .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::card())
            .cursor_pointer()
            .when(waits, |s| s.opacity(FADED))
            .child(head)
            .child(menu_on(note(0, &first, (EDGE, EDGE)), ids[0]));
        // The rest folds away under the first note: the other notes, and the foot.
        let rest = || {
            let mut rest = div().flex().flex_col();
            // Those between the two stand behind a band that says how many they are; a click grows them in here, in
            // their place, and folds them again (the owner, 2026-12-20; The Design's `.tfold`).
            if !between.is_empty() {
                let (acts, between_id) = (acts.clone(), between_key(&key));
                let notes = div()
                    .flex()
                    .flex_col()
                    .children(between.iter().enumerate().map(|(at, (id, said))| {
                        menu_on(
                            note(2 + at, said, between_room(at, between.len())),
                            Some(*id),
                        )
                    }));
                let notes = self.page.folding.draw(&between_id, whole, notes);
                rest = rest
                    .child(
                        more_band(("overview-between", id.1), between.len(), whole).on_click(
                            move |_: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                acts(Act::FoldCard(between_id.clone()), cx)
                            },
                        ),
                    )
                    .children(notes);
            }
            if let Some(last) = &last {
                let over = if between.is_empty() { NEXT } else { EDGE };
                rest = rest.child(menu_on(note(1, last, (over, EDGE)), ids[1]));
            }
            // As a general discussion is in the Discussions window (the owner, 2026-12-03): your face, a quiet Reply…
            // line, which becomes the words being written (#255), and Resolve beside it (Design round 86). Whether it
            // waits on you is the head's tag.
            rest.children(thread.map(|ix| {
                let (reply, resolve) = (acts.clone(), acts.clone());
                let me = self.login.as_deref().unwrap_or("You");
                let foot = ("overview-reply", id.1);
                let resolve = move |cx: &mut App| resolve(Act::ToggleResolved(ix), cx);
                if resolved && writing.is_none() {
                    return reopen_foot(foot, resolve).into_any_element();
                }
                let line = reply_line(
                    foot,
                    resolvable.then_some(resolved),
                    move |cx| reply(Act::OverviewReply(ix), cx),
                    resolve,
                );
                reply_foot(
                    &self.page.folding.heights,
                    &format!("overview-{key}"),
                    me,
                    line,
                    writing,
                )
                .into_any_element()
            }))
            .into_any_element()
        };
        el.children(folded.rest(&key, rest))
            // Folded, a click anywhere opens it; open, it goes to its place.
            .on_click(move |e: &ClickEvent, window, cx| match shown {
                true => open(cx),
                false => fold(e, window, cx),
            })
    }
}

/// The room over and under note `at` of the `count` a band opens: the first after the band, the last before a note
/// that keeps its own room over it.
pub(crate) fn between_room(at: usize, count: usize) -> (f32, f32) {
    let over = if at == 0 { EDGE } else { NEXT };
    let under = if at + 1 == count { NEXT } else { EDGE };
    (over, under)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_notes_first_line_is_its_own_words_where_they_are_a_line() {
        assert!(starts_as_a_line("If `message` is null\n\nmore"));
        assert!(starts_as_a_line("@ember moved it"));
        for body in [
            "# Head",
            "- one",
            "> said",
            "![shot](a.png)",
            "```rs\nx",
            "1. first",
            "",
        ] {
            assert!(!starts_as_a_line(body), "{body}");
        }
    }

    #[test]
    fn notes_keep_one_gap_between_them_and_one_edge() {
        // Two notes in a row: the room under the one and over the next.
        let gap = |a: (f32, f32), b: (f32, f32)| a.1 + b.0;
        let rooms: Vec<_> = (0..3).map(|at| between_room(at, 3)).collect();
        assert_eq!(rooms[0].0, EDGE);
        assert_eq!(gap(rooms[0], rooms[1]), EDGE + NEXT);
        assert_eq!(gap(rooms[1], rooms[2]), EDGE + NEXT);
        // The note after the band's last keeps the edge's room over it, folded or not.
        assert_eq!(gap(rooms[2], (EDGE, EDGE)), EDGE + NEXT);
    }
}
