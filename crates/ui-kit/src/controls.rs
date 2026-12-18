//! Controls a feature's view shares with the frame: a bar's button, a tool window's foot and its list's pieces (a
//! group's heading, a comment as an entry), rows breathing while a list loads, what follows the pointer while
//! something is dragged, the words for showing a file where it lies; a root list's row pieces (its unread dot, how
//! far its review is), its preview's pills and buttons, a page's message when it has nothing to show, an on/off
//! switch, a row of a list to choose from.

use super::components::{self, Kind, Size};
use super::hover::Hover as _;
use super::{ROW_RADIUS, hover, icons, keys, motion, px, theme, words};
use artoo_core::platform;
use gpui::{
    AnyElement, Context, Div, FontWeight, Rgba, SharedString, div, prelude::FluentBuilder,
    prelude::*,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Finder with it selected, as the rail's project menu words it off macOS.
pub const REVEAL: &str = if platform::MAC {
    "Reveal in Finder"
} else {
    "Show in its folder"
};

/// What follows the pointer while a space or a tab is dragged: its name.
pub struct DragLabel(pub String);

impl Render for DragLabel {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(ROW_RADIUS))
            .bg(theme::selected())
            .border_1()
            .border_color(theme::island_border())
            .text_size(px(13.))
            .text_color(theme::text())
            .child(self.0.clone())
    }
}

/// A button of the bar: its label and its key as caps; the primary one filled.
pub fn bar_button(
    id: &'static str,
    label: &str,
    key: &'static str,
    primary: bool,
) -> gpui::Stateful<gpui::Div> {
    // No words, no empty child: a glyph put in it stays in the middle (the owner, 2026-11-26).
    components::button(id, kind_of(primary), Size::Bar)
        .when(!label.is_empty(), |s| {
            s.child(words::say(label).into_owned())
        })
        .when(!key.is_empty(), |s| {
            s.child(keys::caps(
                key,
                if primary {
                    keys::On::Filled
                } else {
                    keys::On::Plain
                },
            ))
        })
}

/// A bar's button kind: the primary one filled, the rest outlined (#277).
fn kind_of(primary: bool) -> Kind {
    if primary {
        Kind::Primary
    } else {
        Kind::Outlined
    }
}

/// `bar_button` with its glyph before the words, in the button's ink.
pub fn glyph_button(
    id: &'static str,
    glyph: &'static str,
    label: &str,
    primary: bool,
) -> gpui::Stateful<gpui::Div> {
    components::button_with(id, kind_of(primary), Size::Bar, Some(glyph), label)
}

/// A split button's ▾ (Design `cn-split`): a chevron alone in the button's ink, its corners at the left square, set
/// beside a `bar_button` or `glyph_button` whose corners at the right are.
pub fn drop_button(id: &'static str, primary: bool) -> gpui::Stateful<gpui::Div> {
    components::split_end(id, kind_of(primary), Size::Bar)
}

/// `bar_button`'s box, quiet: no hover and no pointer, for what stands in a button's place and is not one (who
/// approved, where you may not approve). A hover is set once: GPUI refuses a second.
pub fn bar_box(id: &'static str) -> gpui::Stateful<gpui::Div> {
    frame(id).border_1().border_color(theme::island_border())
}

fn frame(id: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(crate::height::ROW))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ROW_RADIUS))
        .text_size(px(crate::tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
}

/// A group of Settings (Design's `.sgrp`, rounds 66 and 92): its head, what its rows share, then the rows in one
/// framed card (`settings_card`). No head: the card alone.
pub fn settings_group(
    head: Option<SharedString>,
    rows: impl IntoIterator<Item = gpui::AnyElement>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .children(head.map(settings_head))
        .child(settings_card(rows))
}

/// A Settings group's head over its card (`settings_group`): body type at medium weight, 10 px above the card; what
/// else it says (a plugin's plug) is the caller's children.
pub fn settings_head(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .pb(px(10.))
        .text_size(px(crate::tokens::FONT_SIZE_BODY))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::text())
        .child(text.into())
}

/// Settings' card (Design's `.sbox`): its rows on the raised surface in a hairline frame, a hairline between them
/// and none after the last. A row brings its own 16 px sides (`setting_row`); one drawn whole (a preview) is padded
/// by its owner.
pub fn settings_card(rows: impl IntoIterator<Item = gpui::AnyElement>) -> Div {
    settings_rows(rows)
        .rounded(px(crate::tokens::RADIUS_MD))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::panel())
}

/// A card's rows without its frame, a hairline between them: what a card holds when it is itself a row of another
/// (Settings' search finding a feature's group).
pub fn settings_rows(rows: impl IntoIterator<Item = gpui::AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .children(rows.into_iter().enumerate().map(|(i, row)| {
            div()
                .when(i > 0, |d| {
                    d.border_t_1().border_color(theme::island_border())
                })
                .child(row)
        }))
}

/// A labelled row of Settings: the name on the left, the control (24 px) on the right, one line; what the name does
/// not say is the row's tooltip. 44 px, 16 px sides, in a group's card (`settings_group`) with its hairlines (#203).
pub fn setting(
    title: &'static str,
    detail: impl Into<SharedString>,
    control: impl IntoElement,
) -> impl IntoElement {
    setting_row(title, title, detail, control, None)
}

/// What a click on a row's Reset does (`setting_row`).
pub type Reset = Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>;

/// A row of Settings (`setting`) with its words as given; one off its default carries a dot before its name and
/// an undo arrow (`Back to default`) on hover, `reset` what that does (#203). While Settings searches, what was typed is marked in its words and
/// a word it answers to beyond them is said under them; a row a door led to is lit, the keyboard's has a ring
/// (`settings_look`).
pub fn setting_row(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    control: impl IntoElement,
    reset: Option<Reset>,
) -> gpui::Stateful<Div> {
    setting_row_to(id, title, detail, control, reset, None)
}

/// `setting_row` that names its default: Reset's tooltip says `Back to <default>` (`Back to Words`), `Back to default`
/// without a name.
pub fn setting_row_to(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    control: impl IntoElement,
    reset: Option<Reset>,
    default: Option<SharedString>,
) -> gpui::Stateful<Div> {
    let id: SharedString = id.into();
    let group: SharedString = format!("setting-{id}").into();
    let (title, detail): (SharedString, SharedString) = (title.into(), detail.into());
    let (shown, line) = (
        keys::text(&title).into_owned(),
        keys::text(&detail).into_owned(),
    );
    let why = found_by(&title, &format!("{shown} {line}"));
    // The Design's `.srow`: 52 high at least, its name medium, what it says of itself under it, small and muted.
    setting_frame(&title, div().id(gpui::ElementId::Name(group.clone())))
        .group(group.clone())
        // In its card the row is lit or ringed to the card's edges, not past them (`setting_frame`).
        .mx(px(0.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap_3()
        .min_h(px(52.))
        .py(px(8.))
        .children(reset.is_some().then(|| {
            div()
                .flex_none()
                .size(px(6.))
                .rounded_full()
                .bg(theme::accent())
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(found_marked(shown)),
                )
                .children((!line.is_empty()).then(|| {
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(found_marked(line.clone()))
                }))
                .children(why.map(|word| {
                    div()
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child(found_marked(word))
                })),
        )
        .children(reset.map(|reset| {
            div()
                .id(gpui::ElementId::Name(format!("{group}-reset").into()))
                .flex_none()
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ROW_RADIUS))
                // Its box, as the text button beside it has: an edge and a fill.
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::hover())
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|s| s.text_color(theme::text()))
                .invisible()
                .group_hover(group.clone(), |s| s.visible())
                .child(
                    icons::icon("rotate-ccw")
                        .size(px(13.))
                        .text_color(theme::muted()),
                )
                .tip(match default {
                    Some(name) => format!("Back to {name}").into(),
                    None => SharedString::from("Back to default"),
                })
                .on_click(reset)
        }))
        .child(div().flex_none().child(control))
}

/// How Settings' rows are drawn this time (#203), set by the window root as it draws Settings (`settings_look`).
#[derive(Clone, Default)]
pub struct SettingsLook {
    /// The search's words, as typed; none while it is empty.
    pub query: Vec<String>,
    /// What each setting answers to beyond its name and line, and its section's title, by its name: a row found by
    /// one of these says it (`In Notifications` for the section's).
    pub words: Rc<HashMap<SharedString, (&'static str, &'static str)>>,
    /// The row a door led to (⌘K's pick), by its name: lit until another section, the search or a click.
    pub lit: Option<SharedString>,
    /// The row the keyboard is on (⇥), by its name.
    pub focus: Option<SharedString>,
}

/// What a key does on the keyboard's row (`setting_keys`): space flips it, ← → step its choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingKey {
    Space,
    Left,
    Right,
}

/// A row's answer to a key (`setting_keys`); true when it did something.
pub type SettingAct = Rc<dyn Fn(SettingKey, &mut gpui::Window, &mut gpui::App) -> bool>;

thread_local! {
    static LOOK: RefCell<SettingsLook> = RefCell::new(SettingsLook::default());
    /// The rows of Settings drawn this time, by name, in the order they are on screen.
    static DRAWN: RefCell<Vec<SharedString>> = const { RefCell::new(Vec::new()) };
    /// What each row does with a key, by name, as last built.
    static ACTS: RefCell<HashMap<SharedString, SettingAct>> = RefCell::new(HashMap::new());
}

/// Settings is drawn with `look` (the window root, each time it draws Settings); the rows drawn are counted anew.
pub fn settings_look(look: SettingsLook) {
    LOOK.with(|l| *l.borrow_mut() = look);
    DRAWN.with(|d| d.borrow_mut().clear());
}

/// Settings is not drawn: a setting's row elsewhere (Set up's) marks nothing and is lit by nothing. The rows ⇥ walks
/// stay those Settings drew last.
pub fn settings_look_off() {
    LOOK.with(|l| *l.borrow_mut() = SettingsLook::default());
}

/// The rows of Settings drawn last, by name, in the order they are on screen: what ⇥ walks.
pub fn settings_drawn() -> Vec<SharedString> {
    DRAWN.with(|d| d.borrow().clone())
}

/// What row `name` does with keys on the keyboard's row; set as it is built.
pub fn setting_keys(name: impl Into<SharedString>, act: SettingAct) {
    ACTS.with(|a| a.borrow_mut().insert(name.into(), act));
}

/// Row `name`'s answer to `key`, if it has one.
pub fn setting_act(name: &str) -> Option<SettingAct> {
    ACTS.with(|a| a.borrow().get(name).cloned())
}

/// A row of Settings drawn its own way (an agent's, a host's) framed as `setting_row` frames its own: lit when a door
/// led to it, ringed when the keyboard is on it, and counted among the rows ⇥ walks.
/// A picker's button in a setting's row, The Design's `.sel`: 28 high, its edge on the faintest fill, small medium
/// words, a 14 px chevron at its end (`select_chevron`).
pub fn select_frame(id: impl Into<gpui::ElementId>) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(28.))
        .pl(px(10.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(ROW_RADIUS))
        .border_1()
        .border_color(theme::border())
        .bg(theme::overlay(3))
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme::text())
        .cursor_pointer()
        .hover(|s| s.bg(theme::overlay(6)))
}

/// A picker's chevron (`select_frame`).
pub fn select_chevron() -> gpui::Svg {
    crate::icons::icon("chevron")
        .size(px(14.))
        .text_color(theme::muted())
}

pub fn setting_frame<E: Styled + ParentElement + FluentBuilder>(name: &SharedString, row: E) -> E {
    let (lit, focus) = LOOK.with(|l| {
        let l = l.borrow();
        (l.lit.as_ref() == Some(name), l.focus.as_ref() == Some(name))
    });
    let counted = name.clone();
    // Lit or ringed, the row reaches 8 px past its column on each side, its words where they were; the bar and the
    // ring are drawn over it, so the row's own borders stay.
    row.relative()
        .when(lit || focus, |r| r.mx(px(-8.)).px(px(8.)))
        .when(lit, |r| {
            r.bg(theme::info_bg()).child(rail(theme::accent(), 2., 2.))
        })
        // The keyboard on it: the hover's fill (a lit row keeps its own) and the focus ring 1 px inside its edge
        // (Design's system, Focus: a row).
        .when(focus && !lit, |r| r.bg(theme::hover()))
        .when(focus, |r| {
            r.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(ROW_RADIUS))
                    .border_1()
                    .border_color(theme::focus()),
            )
        })
        .child(
            gpui::canvas(
                move |_, _, _| {
                    DRAWN.with(|d| {
                        let mut d = d.borrow_mut();
                        if !d.contains(&counted) {
                            d.push(counted);
                        }
                    })
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0(),
        )
}

/// `text` with the search's words marked (#203), as the lists' filters mark theirs.
pub fn found_marked(text: impl Into<SharedString>) -> gpui::StyledText {
    let query = LOOK.with(|l| l.borrow().query.clone());
    words_marked(text, &query)
}

/// `text` with each of `query`'s words marked where it occurs, ignoring case (the search's rows, ⌘K's).
pub fn words_marked(text: impl Into<SharedString>, query: &[String]) -> gpui::StyledText {
    let text: SharedString = text.into();
    let low = text.to_ascii_lowercase();
    let mut spans: Vec<std::ops::Range<usize>> = (query.iter())
        .filter(|w| !w.is_empty())
        .flat_map(|w| {
            let w = w.to_ascii_lowercase();
            (low.match_indices(w.as_str()))
                .map(|(at, m)| at..at + m.len())
                .collect::<Vec<_>>()
        })
        .collect();
    spans.sort_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for r in spans {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    let mark = gpui::HighlightStyle {
        color: Some(theme::text().into()),
        background_color: Some(theme::warning_bg().into()),
        ..Default::default()
    };
    gpui::StyledText::new(text).with_highlights(merged.into_iter().map(|r| (r, mark)))
}

/// The word setting `name` was found by when what was typed is not in `seen` (its name and line): the first of its
/// words holding it (`dark` finds Theme by `dark`).
pub fn found_by(name: &str, seen: &str) -> Option<String> {
    LOOK.with(|l| {
        let l = l.borrow();
        let seen = seen.to_lowercase();
        let missing: Vec<String> = (l.query.iter())
            .map(|w| w.to_lowercase())
            .filter(|w| !w.is_empty() && !seen.contains(w.as_str()))
            .collect();
        let (words, section) = l.words.get(name)?;
        let answers = |text: &str| {
            missing
                .iter()
                .any(|w| text.to_lowercase().contains(w.as_str()))
        };
        (words.split_whitespace())
            .find(|word| answers(word))
            .map(str::to_owned)
            .or_else(|| answers(section).then(|| format!("In {section}")))
    })
}

/// A theme's swatch (#204): its ground, a short line and a long one in two of its code colours, 0xRRGGBBAA; 26 × 16
/// on a row's button, 22 × 14 in a list.
pub fn swatch([ground, short, long]: [u32; 3], small: bool) -> Div {
    div()
        .flex_none()
        .w(px(if small { 22. } else { 26. }))
        .h(px(if small { 14. } else { 16. }))
        .px(px(4.))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(1.))
        .rounded(px(2.))
        .border_1()
        .border_color(theme::island_border())
        .bg(gpui::rgba(ground))
        .child(
            div()
                .w(gpui::relative(0.7))
                .h(px(2.))
                .rounded(px(1.))
                .bg(gpui::rgba(short)),
        )
        .child(
            div()
                .w_full()
                .h(px(2.))
                .rounded(px(1.))
                .bg(gpui::rgba(long)),
        )
}

/// A part's title over its rows, with a line under it if there is one (Settings → Appearance's Window, Fonts and
/// size).
pub fn subhead(title: &'static str, sub: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children((!sub.is_empty()).then(|| {
            div()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(sub)
        }))
}

/// A group's heading among a Settings section's rows, its words in capitals: a plugin's
/// `Trackers` under them.
pub fn rows_heading(text: &str) -> Div {
    components::section_head(text.to_string()).pb(px(6.))
}

/// The foot of a tool window, under its body that scrolls: where its buttons are.
pub fn tool_foot() -> Div {
    div()
        .flex_none()
        .px(px(14.))
        .py(px(10.))
        .border_t_1()
        .border_color(theme::island_border())
}

/// A group's heading in a tool window's list; `keys` says how to walk it.
pub fn group_heading(text: String, keys: Option<&'static str>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px(px(14.))
        .pt(px(10.))
        .pb(px(4.))
        .child(components::group_head(text).flex_1())
        .children(keys.map(|k| keys::caps(k, keys::On::Plain)))
}

/// A comment as one entry of a tool window's list, with nothing but its place and two lines of it.
pub fn comment_item(
    id: (&'static str, usize),
    where_: String,
    body: String,
) -> gpui::Stateful<gpui::Div> {
    comment_item_glyph(id, theme::faint(), None, where_, body, Vec::new(), false)
}

/// A comment as one entry of a tool window's list: a glyph before where it is (a file's for a comment on a line,
/// a speech bubble for a general one, Design D2), glyphs at the first line's end (a count, whose turn it is), two
/// lines of it; `bar`, a bar of `tone` at its edge (a pending comment's, Design C1).
pub fn comment_item_glyph(
    id: (&'static str, usize),
    tone: gpui::Rgba,
    glyph: Option<&'static str>,
    where_: String,
    body: String,
    end: Vec<gpui::AnyElement>,
    bar: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .relative()
        .when(bar, |s| {
            s.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(4.))
                    .bottom(px(4.))
                    .w(px(2.))
                    .rounded_full()
                    .bg(tone),
            )
        })
        .id(id)
        .mx(px(6.))
        .px(px(8.))
        .py(px(4.))
        .overflow_hidden()
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(glyph.map(|name| {
                    icons::icon(name)
                        .flex_none()
                        .size(px(12.))
                        .text_color(theme::faint())
                }))
                .child(
                    hover::cut("where", where_)
                        .flex_1()
                        .font_family(theme::code_font())
                        .text_size(px(11.))
                        .text_color(theme::faint()),
                )
                .children(end),
        )
        .child(
            div().child(
                hover::cut_to("body", body, 2)
                    .text_size(px(12.))
                    .text_color(theme::muted()),
            ),
        )
}

/// Rows still loading: two grey bars each, standing still (never a pulse).
pub fn skeleton(id: &'static str, rows: usize) -> gpui::AnyElement {
    const LONG: [f32; 6] = [62., 48., 70., 55., 66., 44.];
    const SHORT: [f32; 6] = [40., 52., 34., 46., 38., 50.];
    motion::breathe(
        id,
        div()
            .flex()
            .flex_col()
            .gap(px(22.))
            .children((0..rows).map(|n| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .child(bar(LONG[n % 6], 10.))
                    .child(bar(SHORT[n % 6], 7.))
            })),
    )
}

fn bar(percent: f32, height: f32) -> Div {
    div()
        .w(gpui::relative(percent / 100.))
        .h(px(height))
        .rounded_full()
        .bg(theme::hover())
}

/// `chip` with `icon` before its words, when there is one (the Inbox's Source: with its source's icon).
pub fn chip_lead(
    id: impl Into<gpui::ElementId>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    let Some(icon) = icon else {
        return chip(id, label, active);
    };
    chip_frame(id, active)
        .flex()
        .items_center()
        .gap(px(5.))
        .child(
            crate::icons::icon(icon)
                .size(px(13.))
                .text_color(theme::muted()),
        )
        .child(label.into())
}

/// A small toggle in the diff toolbar.
pub fn chip(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    chip_frame(id, active).child(label.into())
}

/// A chip is Design's segment (#277): its look, its height the caller's.
fn chip_frame(id: impl Into<gpui::ElementId>, active: bool) -> gpui::Stateful<gpui::Div> {
    components::segment_look(active).py(px(2.)).id(id)
}

/// A line on one side of a row or a card, its ends round as the top bar's line is (the owner, 2026-11-26: a line on
/// one border is never cut square): drawn over the left edge of a `relative` parent, `inset` in from its top and
/// bottom.
pub fn rail(color: impl Into<gpui::Hsla>, width: f32, inset: f32) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .top(px(inset))
        .bottom(px(inset))
        .w(px(width))
        .rounded_full()
        .bg(color.into())
}

/// A card's left border in `color`, `width` wide, running its whole height and bending with its corners (`radius`,
/// the card's): a pending discussion's line (the owner, 2026-11-27: start to end, never cut short). Drawn over a
/// `relative` card, its other borders left as they are.
pub fn edge(color: impl Into<gpui::Hsla>, width: f32, radius: f32) -> gpui::Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .rounded(px(radius))
        .border_l(px(width))
        .border_color(color.into())
}

/// Chips that belong together: Design's segmented switch, an edge on the faintest fill (#277).
pub fn group() -> gpui::Div {
    components::segments()
}

/// The blue dot of a row not seen yet: a request you have never opened, or one of yours a thread
/// waits on; a blank of its width otherwise.
pub fn unread_dot(on: bool) -> Div {
    div()
        .flex_none()
        .mt(px(6.))
        .size(px(7.))
        .rounded_full()
        .when(on, |s| s.bg(theme::accent()))
}

/// One message centred in the content: an icon, what is the case, and the way on; `text` only where it changes what
/// you do next (a filter's reach, what failed), none when empty (#185).
pub fn empty_state(
    icon: &'static str,
    title: String,
    text: String,
    action: Option<AnyElement>,
) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(24.))
        .child(empty_tile(icon))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .child(title),
        )
        // Room for three lines, so the box stays put as its words change (the developer,
        // 2026-10-23).
        .when(!text.is_empty(), |s| {
            s.child(
                div()
                    .max_w(px(400.))
                    .min_h(px(19. * 3.))
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_center()
                    .text_color(theme::muted())
                    .child(text),
            )
        })
        .children(action.map(|a| div().pt(px(6.)).child(a)))
}

/// What a `band` says: a fact to act on (the accent), or something left undone (amber).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Info,
    Warning,
}

/// A band over a list, about the whole of it (Design's `pz-band` and `pz-miss`, round 91: Restart Artoo, a host not
/// searched): its glyph in its tone at the start, centred on its words, the words, and the way on at its end; the
/// tone's 08 tint inside a ring of its 22–24, a card's corner, 12 px in from the list's sides.
pub fn band(
    id: impl Into<gpui::ElementId>,
    tone: Tone,
    icon: &'static str,
    words: impl IntoElement,
    end: Option<AnyElement>,
) -> gpui::Stateful<Div> {
    let (hue, ring, glyph, ink) = match tone {
        Tone::Info => (
            theme::tint(theme::T::Accent, 8),
            theme::tint(theme::T::Accent, 24),
            theme::link(),
            theme::text(),
        ),
        Tone::Warning => (
            theme::tint(theme::T::Warning, 8),
            theme::tint(theme::T::Warning, 22),
            theme::attention_text(),
            theme::attention_text(),
        ),
    };
    div()
        .id(id)
        .flex_none()
        .mx(px(12.))
        .mb(px(8.))
        .pl(px(10.))
        .pr(px(8.))
        .py(px(7.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(crate::tokens::RADIUS_MD))
        .bg(hue)
        .border_1()
        .border_color(ring)
        .text_size(px(12.5))
        .text_color(ink)
        .child(
            icons::icon(icon)
                .flex_none()
                .size(px(14.))
                .text_color(glyph),
        )
        .child(div().flex_1().min_w_0().child(words))
        .children(end)
}

/// A band's way on: a link (`Accounts`).
pub fn band_link(id: impl Into<gpui::ElementId>, label: &'static str) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .cursor_pointer()
        .text_color(theme::link())
        .hover(|s| s.underline())
        .child(label)
}

/// The glyph on a tile of its own, as Linear's empty states have it (Design rounds 80 C1 and 82 A2).
fn empty_tile(icon: &'static str) -> Div {
    div()
        .size(px(44.))
        .mb(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(crate::tokens::RADIUS_XL))
        .bg(theme::overlay(4))
        .border_1()
        .border_color(theme::border())
        .child(icons::icon(icon).size(px(20.)).text_color(theme::muted()))
}

/// A tool window's empty state (Design round 68, B3: Pipelines with none run): `empty_state`'s tile, its title a step
/// smaller, then what the case needs under it — the branch, a line, the way on (`empty_line`) —, all a little over the
/// middle.
pub fn tool_empty(
    icon: &'static str,
    title: impl Into<SharedString>,
    under: impl IntoIterator<Item = AnyElement>,
) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(24.))
        .pb(px(60.))
        .text_center()
        .child(empty_tile(icon))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .child(title.into()),
        )
        .children(under)
}

/// A line in `tool_empty`: how the case changes, quiet.
pub fn empty_line(text: impl Into<SharedString>) -> Div {
    div()
        .mb(px(6.))
        .text_size(px(12.5))
        .text_color(theme::faint())
        .child(text.into())
}

/// An account's row look (Design's `ac2`, drawn in five places, one look now): its lead (`account_tile`, or an agent's
/// round face), its name with who after it quiet, then its state and buttons at the end; at least 48 high, 16 in, 10
/// between. A Settings row's frame takes it as well (`account_look(setting_frame(…))`).
pub fn account_look<E: Styled>(row: E) -> E {
    row.flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(48.))
        .px(px(16.))
}

/// An account's tile (Design's `ac-g`): its glyph, 14, on the faint fill, 26 square with a 7 corner (a host, a
/// tracker's site).
pub fn account_tile(icon: &'static str) -> Div {
    div()
        .flex_none()
        .size(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(theme::hover())
        .child(
            crate::icons::icon(icon)
                .size(px(crate::tokens::ICON_SIZE))
                .text_color(theme::muted()),
        )
}

/// A badge on a head (Design's `bdg`: `To your agent`, a line `Changed`): its words in `color` on the colour's faint
/// ground inside a ring of it, or, with no colour, quiet inside the edge (`Draft`, `Line gone`); 18 high, a badge's
/// corner.
pub fn badge(
    id: impl Into<gpui::ElementId>,
    words: impl Into<SharedString>,
    color: Option<Rgba>,
) -> gpui::Stateful<Div> {
    badge_look(words, color).id(id)
}

/// `badge`'s look, with no id: a word on a row or a head that nothing hovers (`latest`, `new`, `dev`).
pub fn badge_look(words: impl Into<SharedString>, color: Option<Rgba>) -> Div {
    div()
        .flex_none()
        .h(px(18.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(px(crate::tokens::RADIUS_XS))
        .border_1()
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .map(|s| match color {
            Some(color) => s
                .bg(Rgba { a: 0.10, ..color })
                .border_color(Rgba { a: 0.30, ..color })
                .text_color(color),
            None => s.border_color(theme::border()).text_color(theme::muted()),
        })
        .child(words.into())
}

/// A small rounded label in a preview's head: the pipeline, the approvals.
/// A small label in a thin ring of `color`, beside a row's title: a version's role, a commit's ref, a state.
/// A status word in `color` (`latest`, `you viewed`, `dev`): the badge's look (`badge_look`), one drawing for every
/// word on a row or a head.
pub fn tag(text: impl Into<SharedString>, color: Rgba) -> Div {
    badge_look(text, Some(color))
}

pub fn pill(text: String, color: Rgba) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .h(px(22.))
        .flex()
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(color)
        .text_size(px(12.))
        .text_color(color)
        .child(text)
}

/// The filled button of a preview, with its key.
pub fn primary_button(id: &'static str, label: &str, key: &'static str) -> gpui::Stateful<Div> {
    components::button_with(id, Kind::Primary, Size::Bar, None, label)
        .child(keys::caps(key, keys::On::Filled))
}

/// A button at a Settings row's end (Change, Sign in): outlined, a row's 24 (#277).
pub fn row_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> gpui::Stateful<Div> {
    components::button(id, Kind::Outlined, Size::Row).child(label.into())
}

/// `row_button` with one glyph in a square: Test beside Change.
pub fn row_icon_button(id: impl Into<gpui::ElementId>, icon: &'static str) -> gpui::Stateful<Div> {
    components::button(id, Kind::Outlined, Size::Row)
        .w(px(crate::height::TOOL))
        .px(px(0.))
        .child(components::glyph(icon, Kind::Outlined))
}

/// A plain outlined button.
pub fn outline_button(label: &str) -> Div {
    components::button_plain(Kind::Outlined, Size::Bar).child(words::say(label).into_owned())
}

/// A button for what cannot be undone (Delete the draft, Remove): the danger's fill (the owner, 2026-11-27: every
/// Delete is the danger's; Design's `.btn.bad`).
pub fn danger_button(label: &str) -> Div {
    components::button_plain(Kind::Destroys, Size::Bar).child(words::say(label).into_owned())
}

/// "3/7" beside a branch or request whose review started: files reviewed of the whole diff, as a count.
pub fn progress_badge(done: u32, total: u32) -> gpui::Div {
    components::count(format!("{done}/{total}"))
}

/// A small pill on a section's header (the side panel's Commits: the working tree, the search), lit while `on`.
pub fn section_chip(id: &'static str, on: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(ROW_RADIUS))
        .text_size(px(12.))
        .text_color(if on { theme::text() } else { theme::muted() })
        .cursor_pointer()
        .when(on, |s| s.bg(theme::selected()))
        .hover(|s| s.bg(theme::hover()))
}

/// An on/off switch (`components::switch`).
pub fn switch(id: &'static str, on: bool) -> gpui::Stateful<gpui::Div> {
    components::switch(id, on)
}

/// A row of a list to choose from (the ways to connect a host, Set up's): a pick mark (`picked`), its icon, the name
/// with whose it is, what it does; the caller adds what goes on its right.
#[allow(clippy::too_many_arguments)]
pub fn choice_row(
    id: impl Into<gpui::ElementId>,
    picked: Option<bool>,
    icon: &'static str,
    name: String,
    who: Option<String>,
    what: String,
    on: bool,
    dim: bool,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .py(px(10.))
        .when(on, |r| r.bg(theme::hover()))
        .when(dim, |r| r.opacity(0.6))
        .children(picked.map(components::radio))
        .child(
            icons::icon(icon)
                .flex_none()
                .size(px(18.))
                .text_color(theme::muted()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .child(
                            hover::cut("name", name)
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .children(who.map(|w| {
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(w)
                        })),
                )
                .child(
                    hover::cut("what", what)
                        .text_size(px(12.))
                        .text_color(theme::muted()),
                ),
        )
}
