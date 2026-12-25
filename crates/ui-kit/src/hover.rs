//! What hover shows (#53, Design `docs/specs/hover.md`): tooltips on a long hover (`LONG`, never on a
//! pointer passing over) — the whole of cut text, the date behind a relative time, what a short form
//! stands for. A card (a commit, a person, a branch) is its feature's, shown with `Hover::card`.

use super::{format, keys, motion, px, theme};
use gpui::{
    AnyView, App, Bounds, Context, ElementId, Global, IntoElement, Pixels, Render, SharedString,
    StatefulInteractiveElement, Window, WindowId, canvas, div, prelude::*,
};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// How long the pointer rests before a tooltip or a card shows.
pub const LONG: Duration = Duration::from_millis(800);

/// A tooltip or a card on a long hover.
pub trait Hover: StatefulInteractiveElement + Sized {
    /// One line of text.
    fn tip(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.tooltip_show_delay(LONG)
            .tooltip(move |_, cx| cx.new(|_| TipOwned(text.clone())).into())
    }

    /// A title and, under it, a quieter line saying more (a layout switch: `Unified`, `One column`).
    fn tip_two(self, title: impl Into<SharedString>, line: impl Into<SharedString>) -> Self {
        let (title, line) = (title.into(), line.into());
        self.tooltip_show_delay(LONG)
            .tooltip(move |_, cx| cx.new(|_| TipTwo(title.clone(), line.clone())).into())
    }

    /// Words, what they are about by its name, and the key that does it: `Back to !398  ⌘[`.
    fn tip_named(
        self,
        words: impl Into<SharedString>,
        name: impl Into<SharedString>,
        keys: &'static str,
    ) -> Self {
        let (words, name) = (words.into(), name.into());
        self.tooltip_show_delay(LONG).tooltip(move |_, cx| {
            cx.new(|_| TipNamed(words.clone(), name.clone(), keys))
                .into()
        })
    }

    /// A card that stays while the pointer is on it.
    fn card(self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.tooltip_show_delay(LONG).hoverable_tooltip(build)
    }
}

impl<E: StatefulInteractiveElement> Hover for E {}

/// A row's tooltip that F1 also opens, at the row, while the row is picked (#184): "Show the whole text".
pub trait RowTip: Hover + ParentElement {
    /// The tooltip `text`; while `picked`, the row says where it is drawn, so F1 finds it.
    fn row_tip(self, picked: bool, text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        self.tip(text.clone()).row_whole(picked, text)
    }

    /// What F1 opens while the row is `picked`, for a row whose long hover is a card (a commit's).
    fn row_whole(self, picked: bool, text: impl Into<SharedString>) -> Self {
        if !picked {
            return self;
        }
        let text: SharedString = text.into();
        // Over the row and the row's size; it draws nothing and takes no pointer.
        self.child(
            canvas(
                move |bounds, window, cx| picked_drawn(text, bounds, window, cx),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }

    /// A row's tooltip that says only what the row does not (#202): `lines` in order, one measured as the row drew it
    /// (`cut_in_row`) said only when it was cut this time. F1 opens every line.
    fn row_tip_cut(self, picked: bool, lines: Vec<(Option<WasCut>, SharedString)>) -> Self {
        let said = move |all: bool| {
            lines
                .iter()
                .filter(|(was, t)| !t.is_empty() && (all || was.as_ref().is_none_or(WasCut::get)))
                .map(|(_, t)| t.as_ref())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let whole = said(true);
        self.tooltip_show_delay(LONG)
            .tooltip(move |_, cx| {
                let now = said(false);
                if now.is_empty() {
                    cx.new(|_| NoTip).into()
                } else {
                    cx.new(|_| TipOwned(now.into())).into()
                }
            })
            .row_whole(picked, whole)
    }
}

impl<E: Hover + ParentElement> RowTip for E {}

/// Whether a text a row drew was cut this time (#202), measured as it is drawn (`cut_in_row`): the row's tooltip
/// (`RowTip::row_tip_cut`) gives the text whole only then.
#[derive(Clone, Default)]
pub struct WasCut(Rc<Cell<bool>>);

impl WasCut {
    pub fn get(&self) -> bool {
        self.0.get()
    }
}

/// `shown`, a text in a row whose tooltip says only what the row does not, cut at its end to its room and
/// measured as `text` into `was` (#202).
pub fn cut_in_row(
    text: impl Into<SharedString>,
    shown: impl IntoElement,
    was: &WasCut,
) -> gpui::Div {
    div()
        .relative()
        .min_w_0()
        .overflow_hidden()
        .child(div().truncate().child(shown))
        .child(measured(text.into(), 1, was.0.clone(), false))
}

/// The rows drawn picked, by window (#184): each list has its own, and the one picked last is the one
/// the keyboard or a click is on.
#[derive(Default)]
struct Picked(HashMap<WindowId, Drawn>);

impl Global for Picked {}

#[derive(Default)]
struct Drawn {
    /// The window's drawings, counted (`drawing`).
    draw: u64,
    rows: Vec<PickedRow>,
}

struct PickedRow {
    text: SharedString,
    bounds: Bounds<Pixels>,
    /// The drawing it was first picked in, and the last it was drawn in.
    since: u64,
    seen: u64,
}

/// A new drawing of `window` begins: its root calls this first, so the rows picked are counted per
/// drawing.
pub fn drawing(window: &Window, cx: &mut App) {
    let drawn = cx
        .default_global::<Picked>()
        .0
        .entry(window.window_handle().window_id())
        .or_default();
    drawn.draw += 1;
    let draw = drawn.draw;
    drawn.rows.retain(|r| r.seen + 1 >= draw);
}

fn picked_drawn(text: SharedString, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    let drawn = cx
        .default_global::<Picked>()
        .0
        .entry(window.window_handle().window_id())
        .or_default();
    let draw = drawn.draw;
    match drawn.rows.iter_mut().find(|r| r.text == text) {
        Some(row) => {
            // Not drawn picked last time: picked again now.
            if row.seen + 1 < draw {
                row.since = draw;
            }
            row.seen = draw;
            row.bounds = bounds;
        }
        None => drawn.rows.push(PickedRow {
            text,
            bounds,
            since: draw,
            seen: draw,
        }),
    }
}

/// The whole text of the row picked last of those on screen, and where it is: what F1 opens.
pub fn picked_row(window: &Window, cx: &App) -> Option<(SharedString, Bounds<Pixels>)> {
    let drawn = cx
        .try_global::<Picked>()?
        .0
        .get(&window.window_handle().window_id())?;
    drawn
        .rows
        .iter()
        .filter(|r| r.seen == drawn.draw)
        .max_by_key(|r| r.since)
        .map(|r| (r.text.clone(), r.bounds))
}

/// The whole text F1 opens at a row (#184): wrapped, every line of it, `⌘C` copies it and `esc` closes.
pub fn whole_card(text: &str) -> gpui::Div {
    card_frame()
        .mt(px(2.))
        .w(px(440.))
        .gap(px(4.))
        .children(
            text.lines()
                .map(|line| div().child(SharedString::from(line.to_owned()))),
        )
        .child(keys::hint_row(
            div()
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(11.))
                .text_color(theme::faint())
                .child(keys::caps_shown("⌘C", keys::On::Plain))
                .child("copy")
                .child(div().flex_1())
                .child(keys::caps_shown("esc", keys::On::Plain)),
        ))
}

/// A tooltip with nothing to say draws nothing.
pub struct NoTip;

impl Render for NoTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Where a text one line long loses its characters when the room is short (#184): prose at its end, a
/// name (a branch, a file alone) in its middle, a path at its front so its file name stays.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CutAt {
    End,
    Middle,
    /// The text cuts itself: `shown` is laid out in parts, each with its own cut (`path`).
    Parts,
}

/// Text cut to its room with an ellipsis, whose long hover gives the whole of it — only when it is
/// cut this time (X60): a canvas over it measures the text against the room it has.
pub fn cut(id: impl Into<ElementId>, text: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    cut_to(id, text, 1)
}

/// The same for text clamped to `lines` lines, its last line ending in an ellipsis.
pub fn cut_to(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    lines: usize,
) -> gpui::Stateful<gpui::Div> {
    let text: SharedString = text.into();
    cut_shown(id, text.clone(), text.clone(), text, lines, CutAt::End)
}

/// `shown` — text drawn its own way, such as selectable — cut to its room, measured as `text`.
pub fn cut_with(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    shown: impl IntoElement,
) -> gpui::Stateful<gpui::Div> {
    let text: SharedString = text.into();
    cut_shown(id, shown, text.clone(), text, 1, CutAt::End)
}

/// `cut_with` clamped to `lines` lines.
pub fn cut_to_with(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    shown: impl IntoElement,
    lines: usize,
) -> gpui::Stateful<gpui::Div> {
    let text: SharedString = text.into();
    cut_shown(id, shown, text.clone(), text, lines, CutAt::End)
}

/// A name — a branch, a file without its folders — cut in its middle to its room, so names that start
/// alike keep the endings they differ by: `feature/AND-2041-log…ogin-state` (#184).
pub fn name(id: impl Into<ElementId>, text: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    let text: SharedString = text.into();
    cut_shown(id, text.clone(), text.clone(), text, 1, CutAt::Middle)
}

/// `name` drawn as `shown` has it, such as with the letters a filter found marked.
pub fn name_with(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    shown: impl IntoElement,
) -> gpui::Stateful<gpui::Div> {
    let text: SharedString = text.into();
    cut_shown(id, shown, text.clone(), text, 1, CutAt::Middle)
}

/// A branch or a ref in a chip (Design's `h.bch`): the code font, a ref chip's corner, 22 high; `filled` on the
/// overlay (a request's source), else inside the edge (its target); `icon` before it; the name cut in its middle.
pub fn ref_chip(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    name: impl Into<SharedString>,
    filled: bool,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .min_w_0()
        .h(px(22.))
        .px(px(7.))
        .rounded(px(crate::tokens::RADIUS_XS))
        .border_1()
        .map(|s| match filled {
            true => s
                .bg(theme::overlay(7))
                .border_color(gpui::transparent_black()),
            false => s.border_color(theme::border()),
        })
        .text_size(px(crate::tokens::FONT_SIZE_SMALL))
        .text_color(theme::body())
        .children(icon.map(|g| {
            crate::icons::icon(g)
                .flex_none()
                .size(px(12.))
                .text_color(theme::muted())
        }))
        .child(
            self::name(id, name.into())
                .min_w_0()
                .font_family(theme::code_font()),
        )
}

/// A request's branches as Design's chips (round 69, A1): the source filled with the branch glyph, an arrow, the
/// target outlined; the source cut first.
pub fn ref_pair(id: &'static str, source: &str, target: &str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .child(ref_chip(
            (id, 0usize),
            Some("branch"),
            source.to_owned(),
            true,
        ))
        .child(
            crate::icons::icon("arrow-right")
                .flex_none()
                .size(px(13.))
                .text_color(theme::muted()),
        )
        .child(ref_chip((id, 1usize), None, target.to_owned(), false).flex_none())
}

/// A file's path cut to its room at its front, so its file name stays:
/// `…/presentation/viewmodel/impl/LoginViewModelImpl.kt`; a file name longer than the room alone is cut
/// in its middle, its extension kept: `LoginStateViewMo…grationTest.kt` (#184).
pub fn path(id: impl Into<ElementId>, path: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    path_parts(id.into(), path.into(), false)
}

/// `path` with its file name the point: the folder quiet and regular, the name semibold in the colour it is given.
pub fn path_named(
    id: impl Into<ElementId>,
    path: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    path_parts(id.into(), path.into(), true)
}

fn path_parts(id: ElementId, path: SharedString, named: bool) -> gpui::Stateful<gpui::Div> {
    let whole: SharedString = path;
    // A folder (`core/network/`) is all front; a file's name follows its last slash.
    let (folder, file) = match whole.rfind('/') {
        Some(at) => (&whole[..=at], &whole[at + 1..]),
        None => ("", &whole[..]),
    };
    let parts = div()
        .flex()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(!folder.is_empty(), |d| {
            d.child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .overflow_hidden()
                    .when(named, |d| {
                        d.text_color(theme::muted())
                            .font_weight(gpui::FontWeight::NORMAL)
                    })
                    // Cut at its front, what is left of the room goes before the ellipsis, never
                    // between the folder and the name.
                    .text_right()
                    .text_ellipsis_start()
                    .child(SharedString::from(folder.to_owned())),
            )
        })
        .when(!file.is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .max_w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .when(named, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                    .child(SharedString::from(file.to_owned())),
            )
        });
    cut_shown(id, parts, whole.clone(), whole, 1, CutAt::Parts)
}

/// A path cut in its middle to its room, as a name is (`name`): its first folders and its last words kept, the file
/// name whole while the room allows — `money/src/…/payments/Money.kt` —, then cut in its middle itself, its extension
/// kept. Its whole path in its long hover (#16).
pub fn path_middle(
    id: impl Into<ElementId>,
    path: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    let whole: SharedString = path.into();
    let (folder, file) = match whole.rfind('/') {
        Some(at) => (&whole[..=at], &whole[at + 1..]),
        None => ("", &whole[..]),
    };
    let parts = div()
        .flex()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(!folder.is_empty(), |d| {
            d.child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .child(SharedString::from(folder.to_owned())),
            )
        })
        .when(!file.is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .max_w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .child(SharedString::from(file.to_owned())),
            )
        });
    cut_shown(id, parts, whole.clone(), whole, 1, CutAt::Parts)
}

/// `shown` cut to its room, measured as `text`; `whole` in its long hover when the room cut it or
/// `text` is already shorter than `whole`.
fn cut_shown(
    id: impl Into<ElementId>,
    shown: impl IntoElement,
    text: SharedString,
    whole: SharedString,
    lines: usize,
    from: CutAt,
) -> gpui::Stateful<gpui::Div> {
    let shortened = text != whole;
    let is_cut = Rc::new(Cell::new(shortened));
    let shown = div().child(shown);
    div()
        .id(id)
        .relative()
        .min_w_0()
        .overflow_hidden()
        .child(if lines > 1 {
            shown.line_clamp(lines).text_ellipsis()
        } else {
            match from {
                CutAt::End => shown.truncate(),
                CutAt::Middle => shown
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle(),
                CutAt::Parts => shown.min_w_0().overflow_hidden(),
            }
        })
        .child(measured(text, lines, is_cut.clone(), shortened))
        .tooltip_show_delay(LONG)
        .tooltip(move |_, cx| {
            if is_cut.get() {
                cx.new(|_| TipOwned(whole.clone())).into()
            } else {
                cx.new(|_| NoTip).into()
            }
        })
}

/// Over a text and its room, it draws nothing: it measures `text` against the room, `lines` lines of it, and
/// sets `is_cut` (always, when `shortened` by hand).
fn measured(
    text: SharedString,
    lines: usize,
    is_cut: Rc<Cell<bool>>,
    shortened: bool,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let room = bounds.size.width + gpui::px(0.5);
            let cut = if lines > 1 {
                let run = style.to_run(text.len());
                window
                    .text_system()
                    .shape_text(text, size, &[run], Some(room), None)
                    .map(|l| l.iter().map(|l| l.wrap_boundaries.len() + 1).sum::<usize>())
                    .is_ok_and(|n| n > lines)
            } else {
                let line = SharedString::from(text.replace('\n', " "));
                let run = style.to_run(line.len());
                window
                    .text_system()
                    .shape_line(line, size, &[run], None)
                    .width
                    > room
            };
            is_cut.set(shortened || cut);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// `shown`, a shortened `whole` (a name cut by hand within a line), cut to its room: its
/// long hover gives `whole` when they differ or the room cut it.
pub fn shortened(
    id: impl Into<ElementId>,
    shown: impl Into<SharedString>,
    whole: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    let shown: SharedString = shown.into();
    cut_shown(id, shown.clone(), shown, whole.into(), 1, CutAt::End)
}

/// Text cut to its room inside an element whose own long hover already gives the whole of it (a
/// row's tooltip): a tooltip of its own, even an empty one, would hide that one. Everything else
/// is cut with `cut`, `cut_to`, `name`, `path`, `cut_with` or `shortened` (#161, #184).
pub trait CutInTip: Styled + Sized {
    fn cut_in_tip(self) -> Self {
        self.truncate()
    }

    /// A name (a branch, a file alone) cut in its middle (`name`).
    fn name_in_tip(self) -> Self {
        self.overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_middle()
    }

    /// A folder or a path cut at its front, its end kept (`path`).
    fn path_in_tip(self) -> Self {
        self.overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_start()
    }

    /// The same for text clamped to `lines` lines, its last line ending in an ellipsis.
    fn clamp_in_tip(self, lines: usize) -> Self {
        self.overflow_hidden().line_clamp(lines).text_ellipsis()
    }
}

impl<E: Styled> CutInTip for E {}

/// "Thu 16 Oct 2026, 11:24": the date behind a relative time, in local time (X61).
pub fn full_date(time: i64) -> String {
    full_date_at(time + format::local_offset(time))
}

/// "Thu 16 Oct, 11:24": `full_date` without this year's number.
pub fn day_date(time: i64) -> String {
    let full = full_date(time);
    let year = &format::date(format::now())[..4];
    full.replacen(&format!(" {year},"), ",", 1)
}

/// The date of `time` as it is, written out.
fn full_date_at(time: i64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = time.div_euclid(86400);
    let secs = time.rem_euclid(86400);
    let date = format::date_at(time);
    let (y, m, d) = (&date[..4], &date[5..7], &date[8..10]);
    let month = m.parse::<usize>().unwrap_or(1).clamp(1, 12);
    format!(
        "{} {} {} {y}, {:02}:{:02}",
        DAYS[(days + 4).rem_euclid(7) as usize],
        d.trim_start_matches('0'),
        MONTHS[month - 1],
        secs / 3600,
        secs % 3600 / 60
    )
}

/// The frame every card is drawn in (The Design's `.hc-card`).
pub fn card_frame() -> gpui::Div {
    div()
        .mt(px(6.))
        .w(px(340.))
        .p(px(12.))
        .rounded(px(crate::tokens::RADIUS_LG))
        .border_1()
        .border_color(theme::border())
        .bg(theme::floating())
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(8.))
        .text_size(px(12.5))
        .line_height(px(20.))
        .text_color(theme::body())
}

/// A card's head: what it is of, then its actions at the end (`card_action`).
pub fn card_head() -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .min_h(px(22.))
        .min_w_0()
}

/// The glyph a card's head begins with, on its square.
pub fn card_glyph(icon: &'static str) -> gpui::Div {
    div()
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(crate::tokens::RADIUS_XS))
        .bg(theme::overlay(6))
        .child(
            crate::icons::icon(icon)
                .size(px(12.))
                .text_color(theme::quiet_on_card()),
        )
}

/// A card's title, cut at two lines.
pub fn card_title(id: impl Into<ElementId>, title: impl Into<SharedString>) -> impl IntoElement {
    cut_to(id, title, 2)
        .text_size(px(13.5))
        .line_height(px(19.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme::text())
}

/// An issue a tracker names by its key (`PAY-412`), as its card shows it (`issue_card`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IssueCard {
    pub key: String,
    /// The glyph of its kind (`bug`), by its Lucide name, drawn on a small square of `kind_tint`.
    pub icon: &'static str,
    /// The colour of its kind's square (a bug's red); none draws the glyph alone.
    pub kind_tint: Option<gpui::Rgba>,
    pub title: String,
    /// Where it is kept: `Jira`, and its host under it as the tooltip of the source's mark.
    pub source: String,
    pub host: String,
    /// The glyph of the tab its issues open in (Tasks' `list-checks`). No longer drawn: the source's mark is its
    /// letter, Design's (the owner, 2026-12-14, over 2026-11-26's tab icon); kept for plugins built on an earlier SDK.
    pub space_icon: Option<&'static str>,
    /// Its state in the tracker's words, and whether it is a done one (drawn in the added colour).
    pub state: Option<(String, bool)>,
    /// The tracker's colour of the state; none takes the added colour for a done one, else the accent.
    pub state_tint: Option<gpui::Rgba>,
    /// Its epic, with the tracker's colour of it: a tinted pill in a row of its own.
    pub epic: Option<(String, gpui::Rgba)>,
    /// Its other facts, label then value: `Assignee` `You`.
    pub fields: Vec<(String, String)>,
    /// The start of its description.
    pub excerpt: String,
    /// The tracker was not reached: the time of what is shown (`14:32`), as it was read then.
    pub stale: Option<String>,
    /// Its address on the web, when it has one.
    pub url: Option<String>,
}

/// An issue's card (K1) as The Design has it: the source's mark, its key and its kind, `actions` at the head's end; the
/// title; its state, whose it is and its other facts in one row; its epic's tag. No foot (H1). When the tracker was not
/// reached the facts are faint and a line under them says since when (K5).
pub fn issue_card(card: &IssueCard, actions: Option<gpui::Div>) -> gpui::Div {
    // The source's first letter on its hue, 14 px, as a key's mark in a line of text (Design's `pmark('J', 'Jira')`,
    // rounds 85, 89; the owner, 2026-12-14).
    let letter: String = (card.source.chars().next())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let mark = crate::monogram::monogram(&letter, crate::monogram::hue(&card.source), 14.)
        .text_size(px(9.));
    let kind = (card.fields.iter()).find(|(label, _)| label == "Type");
    let fact = || div().flex_none().flex().items_center().gap(px(5.));
    let state = card.state.as_ref().map(|(state, done)| {
        let tint = card.state_tint.unwrap_or(match done {
            true => theme::added(),
            false => theme::warning(),
        });
        let glyph = match done {
            true => "circle-check",
            false if tint == theme::muted() => "circle",
            false => "circle-started",
        };
        fact()
            .child(crate::icons::icon(glyph).size(px(14.)).text_color(tint))
            .child(state.clone())
    });
    let facts = (card.fields.iter())
        .filter(|(label, _)| label != "Type")
        .map(|(label, value)| match label.as_str() {
            "Assignee" => fact()
                .min_w_0()
                .child(crate::discussion::avatar(value, value == "You", 18.))
                .child(value.clone()),
            "Sub-tasks" => fact()
                .child(
                    crate::icons::icon("check-square")
                        .size(px(12.))
                        .text_color(theme::quiet_on_card()),
                )
                .child(value.clone()),
            _ => fact()
                .child(
                    div()
                        .text_color(theme::quiet_on_card())
                        .child(label.clone()),
                )
                .child(value.clone()),
        });
    let epic = card.epic.as_ref().map(|(epic, tint)| {
        div().flex().child(
            div()
                .max_w(px(300.))
                .h(px(20.))
                .px(px(7.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded_full()
                .border_1()
                .border_color(theme::border())
                .text_size(px(12.))
                .child(div().flex_none().size(px(7.)).rounded_full().bg(*tint))
                .child(cut_to("issue-epic", epic.clone(), 1).min_w_0()),
        )
    });
    let stale = card.stale.is_some();
    card_frame()
        .child(
            card_head()
                .child(
                    div()
                        .id("issue-source")
                        .flex_none()
                        .size(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(mark)
                        .tip_two(card.source.clone(), card.host.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child(card.key.clone()),
                )
                .children(kind.map(|(_, kind)| {
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(theme::quiet_on_card())
                        .child(kind.clone())
                }))
                .child(div().flex_1())
                .children(actions),
        )
        .child(
            div()
                .when(stale, |s| s.opacity(0.7))
                .child(card_title("issue-title", card.title.clone())),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .when(stale, |s| s.opacity(0.7))
                .children(state)
                .children(facts),
        )
        .children(epic.map(|e| e.when(stale, |s| s.opacity(0.7))))
        .children(card.stale.as_ref().map(|at| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(crate::tokens::RADIUS_SM))
                .bg(theme::tint(theme::T::Warning, 8))
                .text_color(theme::attention_text())
                .text_size(px(12.))
                .child(
                    crate::icons::icon("triangle-alert")
                        .size(px(12.))
                        .flex_none()
                        .text_color(theme::attention_text()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(format!("Can't reach {}", card.host)),
                )
                // When it was read, a clock and the time (the owner, 2026-12-22: a glyph for "as read at").
                .child(
                    div()
                        .id("card-read-at")
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            crate::icons::icon("clock")
                                .size(px(12.))
                                .text_color(theme::attention_text()),
                        )
                        .child(at.clone())
                        .tip(format!("As read at {at}")),
                )
        }))
}

/// One of a card's actions, an icon at the head's end with its words as the tooltip: Copy, Open, Mention.
pub fn card_action(
    id: &'static str,
    icon: &'static str,
    tip: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    crate::components::icon_button(id, icon, crate::components::Size::Row)
        .size(px(22.))
        .tip(tip)
}

/// A tooltip: a small panel with a line of text.
pub struct Tip(pub &'static str);

/// A tooltip whose text is made when it is shown (blame's: the commit's title, hash and age).
pub struct TipOwned(pub SharedString);

impl Render for TipOwned {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tip = crate::components::tooltip_box()
            .mt(px(6.))
            // Long text wraps rather than leaving the window.
            .max_w(px(440.))
            .child(words_and_key(&self.0));
        // It fades in after the long rest (#56, 7).
        motion::appear(tip, "tip-in", motion::FAST, |tip, v| tip.opacity(v))
    }
}

/// A tooltip's text: one line with a key after two spaces (`Mention someone  @`) has it as a cap (The Design's
/// `.tipbox kbd`), any other is as written.
fn words_and_key(text: &str) -> gpui::AnyElement {
    let keyed = text
        .split_once("  ")
        .map(|(words, key)| (words, key.trim()))
        .filter(|(_, key)| !key.is_empty() && !key.contains(char::is_whitespace));
    match keyed {
        Some((words, key)) if !text.contains('\n') => {
            tip_line(keys::text(words).into_owned().into(), None, key).into_any_element()
        }
        _ => SharedString::from(keys::text(text).into_owned()).into_any_element(),
    }
}

/// Words, a name in them and a key's cap, in one line.
fn tip_line(words: SharedString, name: Option<SharedString>, key: &str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .gap(px(4.))
                .child(words)
                .children(name.map(|name| {
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme::text())
                        .child(name)
                })),
        )
        .child(
            div()
                .flex_none()
                .h(px(16.))
                .min_w(px(16.))
                .px(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .bg(theme::overlay(6))
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::secondary())
                .child(SharedString::from(keys::text(key).into_owned())),
        )
}

/// A tooltip that names what it is about, with its key (`Hover::tip_named`).
pub struct TipNamed(pub SharedString, pub SharedString, pub &'static str);

impl Render for TipNamed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tip = crate::components::tooltip_box()
            .mt(px(6.))
            .max_w(px(440.))
            .child(tip_line(self.0.clone(), Some(self.1.clone()), self.2));
        motion::appear(tip, "tip-in", motion::FAST, |tip, v| tip.opacity(v))
    }
}

/// A tooltip of two lines: a title, then a line in the muted text.
pub struct TipTwo(pub SharedString, pub SharedString);

impl Render for TipTwo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The Design's `.tipbox.side-tip`: the title, 2 over its line in the caption's size.
        let tip = crate::components::tooltip_box()
            .mt(px(6.))
            .max_w(px(440.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(SharedString::from(keys::text(&self.0).into_owned()))
            .child(
                div()
                    .text_size(px(11.))
                    .child(SharedString::from(keys::text(&self.1).into_owned())),
            );
        motion::appear(tip, "tip-in", motion::FAST, |tip, v| tip.opacity(v))
    }
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tip = crate::components::tooltip_box()
            .mt(px(6.))
            .child(words_and_key(self.0));
        motion::appear(tip, "tip-in", motion::FAST, |tip, v| tip.opacity(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_reads_as_a_date() {
        // 2026-10-16 11:24 UTC was a Friday; four hours on, 15:24.
        assert_eq!(full_date_at(1_792_149_840), "Fri 16 Oct 2026, 11:24");
        assert_eq!(
            full_date_at(1_792_149_840 + 4 * 3600),
            "Fri 16 Oct 2026, 15:24"
        );
    }
}
