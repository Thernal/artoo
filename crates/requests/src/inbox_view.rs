//! The Inbox drawn (#49, Design L4): its filters — its tabs, and Filter's menu of sources and kinds (#197; Design round
//! 90, A3) —, the rows loading before the
//! first read or one message when nothing is listed, a notice's row and the notice selected previewed — its request,
//! the code its discussion is on, the whole discussion, the reply. What the tab keeps comes in a look; a click asks
//! it an `InboxEvent`.

use crate::inbox::{
    Counts, InboxFilter, InboxRow, InboxView, SourcePick, SourceRow, picked_sources,
};
use crate::notices::Notice;
use crate::waiting::{FADED, Waiting};
use artoo_core::markdown::plain;
use artoo_hosts_api::{Mr, Thread};
use artoo_shell_api::notices::Why;
use artoo_ui_kit::controls::{self, chip};
use artoo_ui_kit::discussion::{self, Source};
use artoo_ui_kit::excerpt::excerpt_view;
use artoo_ui_kit::hover::{self, CutInTip, Hover, RowTip, Tip, WasCut};
use artoo_ui_kit::keys::{self, On};
use artoo_ui_kit::markdown::{self, Selecting};
use artoo_ui_kit::marked::{self, Marked};
use artoo_ui_kit::motion;
use artoo_ui_kit::room::Heights;
use artoo_ui_kit::{
    ROW_RADIUS, components, format, fresh, icons, island, monogram, px, theme, tokens, words,
};
use format::plural;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Div, Entity, FontWeight, MouseButton, MouseDownEvent,
    Pixels, SharedString, Stateful, canvas, div, prelude::*,
};
use std::cell::Cell;
use std::rc::Rc;

pub use artoo_requests_api::{InboxEvent, OnInbox, RowLook};

/// A filter's name with what is new under it: `Failures 3`, `Mentions` when nothing is.
fn counted(name: &str, new: usize) -> String {
    if new > 0 {
        format!("{name} {new}")
    } else {
        name.to_owned()
    }
}

/// The Inbox's filters in its page bar (#71, #197; Design round 90, A3): its tabs, All · Mentions · Reviews, each with
/// what is new under it — in a narrow window one menu —, then Filter, its menu the sources and the other kinds, lit
/// while one is picked. `at` keeps where Filter was drawn, for its menu to open under it.
pub fn filters(
    view: &Entity<InboxView>,
    shown: InboxFilter,
    counts: &Counts,
    // `reading`: the first read, when each count is a tint (round 41); `done`, Done listed.
    (compact, reading, done): (bool, bool, bool),
    on: &OnInbox,
) -> Div {
    let whys: Vec<(Option<Why>, &'static str, usize)> = std::iter::once((None, "All", counts.all))
        .chain(Why::TABS.iter().map(|w| (Some(*w), w.tab(), counts.of(*w))))
        .collect();
    // A kind of Filter's menu picked is All's tab narrowed: All stays lit.
    let tab = shown.why.filter(|w| w.is_tab());
    let what = if compact {
        let (name, new) = (whys.iter())
            .find(|(why, ..)| *why == tab)
            .map_or(("All", 0), |(_, name, new)| (*name, *new));
        let (view, on) = (view.clone(), on.clone());
        chip("inbox-why", counted(name, new), tab.is_some())
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                icons::icon("chevron")
                    .size(px(12.))
                    .text_color(theme::muted()),
            )
            .on_click(move |e: &ClickEvent, _, cx| {
                let items = (whys.iter())
                    .map(|&(why, name, new)| {
                        let on = on.clone();
                        artoo_shell_api::MenuItem::new(counted(name, new), move |_, cx| {
                            on(InboxEvent::Filter(InboxFilter { why, ..shown }), cx)
                        })
                        .checked(why == tab)
                    })
                    .collect();
                if let Some(frame) = view.read(cx).frame.as_ref().and_then(|f| f.upgrade()) {
                    frame.menu(e.position(), vec![items], cx);
                }
            })
            .into_any_element()
    } else {
        controls::group()
            .children(whys.into_iter().map(|(why, name, new)| {
                let on = on.clone();
                let id = match why {
                    None => "inbox-all",
                    Some(Why::Mentions) => "inbox-mentions",
                    Some(Why::Reviews) => "inbox-reviews",
                    Some(Why::Asks) => "inbox-asks",
                    Some(Why::Failures) => "inbox-failures",
                };
                chip(id, counted(name, new), tab == why && !done)
                    .when(reading, |s| {
                        s.flex()
                            .items_center()
                            .gap(px(5.))
                            .child(fresh::tint(px(10.).into(), 10.))
                    })
                    .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                    .tooltip(|_, cx| cx.new(|_| Tip("Next tab ⌃⇥ · back ⌃⇧⇥")).into())
                    .on_click(move |_: &ClickEvent, _, cx| {
                        on(InboxEvent::Filter(InboxFilter { why, ..shown }), cx)
                    })
            }))
            .into_any_element()
    };
    div().flex().items_center().gap_2().child(what)
}

/// Filter, its menu the sources and the other kinds, lit while one is picked, and Display (Design round 73 A1): the
/// Inbox's actions at its head's right end. `at` keeps where Filter was drawn, for its menu to open under it.
pub fn tools(
    view: &Entity<InboxView>,
    at: Rc<Cell<Option<Bounds<Pixels>>>>,
    shown: InboxFilter,
    sources: &[SourceRow],
    (all, done): (bool, bool),
) -> Div {
    // What Filter narrows the list to, said in its tooltip: `Filter: GitLab · Asks you`.
    let picked: Vec<&str> = (sources.iter())
        .find(|s| Some(s.id) == shown.source)
        .map(|s| s.name.as_str())
        .into_iter()
        .chain(shown.why.filter(|w| !w.is_tab()).map(Why::name))
        .collect();
    let tip: SharedString = match picked.is_empty() {
        true => "Filter by source or kind".into(),
        false => format!("Filter: {}", picked.join(" · ")).into(),
    };
    let (view, layers) = (view.clone(), view.clone());
    let source = components::icon_button("inbox-source", "list-filter", components::Size::Bar)
        .when(!picked.is_empty(), |s| s.bg(theme::selected()))
        .tooltip_show_delay(artoo_ui_kit::hover::LONG)
        .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
        .relative()
        .child(
            canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
        .on_click(move |_: &ClickEvent, _, cx| open_sources(&view, cx));
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(source)
        .child(display(&layers, all, done))
}

/// Display, beside Filter (Design round 73 A1): a menu of how the list stands — every project's rows, each naming
/// its project, or this project's alone; the notices marked done in place of the Inbox's. Lit while either is on.
fn display(view: &Entity<InboxView>, all: bool, done: bool) -> Stateful<Div> {
    let view = view.clone();
    let tip: SharedString = match (all, done) {
        (false, false) => "Display".into(),
        (true, false) => "Display: All projects".into(),
        (false, true) => "Display: Done".into(),
        (true, true) => "Display: All projects · Done".into(),
    };
    components::icon_button("inbox-display", "sliders", components::Size::Bar)
        .when(all || done, |s| s.bg(theme::selected()))
        .tooltip_show_delay(artoo_ui_kit::hover::LONG)
        .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
        .on_click(move |e: &ClickEvent, _, cx| {
            let flip = |all: bool| {
                let view = view.clone();
                move |_: &mut gpui::Window, cx: &mut App| {
                    view.update(cx, |v, cx| {
                        if all {
                            v.all = !v.all;
                        } else {
                            v.done = !v.done;
                        }
                        cx.notify();
                    })
                }
            };
            let items = vec![
                artoo_shell_api::MenuItem::new("All projects", flip(true))
                    .icon("layers")
                    .checked(all),
                artoo_shell_api::MenuItem::new("Done", flip(false))
                    .icon("archive")
                    .checked(done),
            ];
            if let Some(frame) = view.read(cx).frame.as_ref().and_then(|f| f.upgrade()) {
                frame.menu(e.position(), vec![items], cx);
            }
        })
}

/// Filter's menu opened, its field with the keyboard; again, it closes.
fn open_sources(view: &Entity<InboxView>, cx: &mut App) {
    let open = view.read(cx).sources.is_none();
    let frame = view.update(cx, |v, cx| {
        v.sources = open.then(SourcePick::default);
        cx.notify();
        v.frame.as_ref().and_then(|f| f.upgrade())
    });
    if let Some(frame) = frame {
        if open {
            frame.take_keyboard(crate::inbox::SOURCES, cx);
        } else {
            frame.leave_keyboard(crate::inbox::SOURCES, cx);
        }
    }
}

/// Filter's menu closed: a press outside it, a source picked.
pub fn close_sources(view: &Entity<InboxView>, cx: &mut App) {
    let frame = view.update(cx, |v, cx| {
        v.sources = None;
        cx.notify();
        v.frame.as_ref().and_then(|f| f.upgrade())
    });
    if let Some(frame) = frame {
        frame.leave_keyboard(crate::inbox::SOURCES, cx);
    }
}

/// Filter's menu open (#197; Design round 90, A3): its field, then under Source `All sources` with what is new in all,
/// the sources with something new, the rest dimmed under `Nothing new`, the source chosen lit and ticked at its end;
/// the row the keys point at lit. A click picks one as ↵ does. Last, `Kind:` the kinds that are not tabs, its own menu.
pub fn source_picker(
    view: &Entity<InboxView>,
    pick: &SourcePick,
    sources: &[SourceRow],
    shown: InboxFilter,
    counts: &Counts,
    on: &OnInbox,
) -> AnyElement {
    let everywhere = counts.everywhere;
    let rows = picked_sources(sources, &pick.text);
    pick.rows.replace(rows.clone());
    let row = |n: usize, id: Option<&'static str>| {
        let (name, new, mark, icon) = match id {
            None => ("All sources".to_owned(), everywhere, String::new(), None),
            Some(id) => (sources.iter())
                .find(|s| s.id == id)
                .map_or((String::new(), 0, String::new(), None), |s| {
                    (s.name.clone(), s.new, s.mark.clone(), s.icon)
                }),
        };
        let (view, on) = (view.clone(), on.clone());
        div()
            .id(("inbox-source-row", n))
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .when(n == pick.at, |s| s.bg(theme::hover()))
            .hover(|s| s.bg(theme::hover()))
            // The source chosen is lit, not checked: no column of marks before the rows (the design).
            .when(shown.source == id, |s| s.bg(theme::selected()))
            .when(id.is_some() && new == 0, |s| s.text_color(theme::muted()))
            .child(match id {
                Some(_) => lead(Face::Mark(mark, name.clone(), icon), None, 16.).into_any_element(),
                None => div()
                    .flex_none()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icons::icon("layers")
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .into_any_element(),
            })
            .child(div().flex_1().min_w_0().cut_in_tip().child(name))
            // Its count; the one chosen has its tick alone, the tab bar's count saying it (the owner, 2026-12-22).
            .children((new > 0 && shown.source != id).then(|| {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(new.to_string())
            }))
            // The one chosen ticked at its end, as a menu's (Design round 90, A3).
            .children((shown.source == id).then(|| {
                icons::icon("check")
                    .flex_none()
                    .size(px(14.))
                    .text_color(theme::text())
            }))
            .on_click(move |_: &ClickEvent, _, cx| {
                close_sources(&view, cx);
                on(
                    InboxEvent::Filter(InboxFilter {
                        source: id,
                        ..shown
                    }),
                    cx,
                )
            })
            .into_any_element()
    };
    let heading = |text: &'static str| {
        div()
            .px(px(8.))
            .pt(px(6.))
            .pb(px(2.))
            .text_size(px(11.))
            .text_color(theme::faint())
            .child(text)
            .into_any_element()
    };
    let mut list: Vec<AnyElement> = vec![heading("Source")];
    let quiet = |id: &Option<&'static str>| {
        id.is_some_and(|id| sources.iter().any(|s| s.id == id && s.new == 0))
    };
    let mut said_quiet = false;
    for (n, id) in rows.iter().enumerate() {
        if quiet(id) && !said_quiet {
            said_quiet = true;
            list.push(heading("Nothing new"));
        }
        list.push(row(n, *id));
    }
    if rows.is_empty() {
        list.push(heading("No source matches"));
    }
    let field = pick.area.field_of(
        &pick.text,
        true,
        "Filter sources",
        false,
        |v: &mut InboxView| v.sources.as_mut().map(|p| &mut p.area),
        view.downgrade(),
    );
    div()
        .w(px(260.))
        .p(px(6.))
        .rounded(px(10.))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(2.))
        .text_size(px(13.))
        .child(
            div()
                .h(px(artoo_ui_kit::height::ROW))
                .mb(px(4.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ROW_RADIUS))
                .border_2()
                .border_color(theme::focus())
                .bg(theme::base())
                .cursor_text()
                .child(
                    icons::icon("search")
                        .size(px(14.))
                        .text_color(theme::faint()),
                )
                .child(field),
        )
        .child(
            div()
                .id("inbox-sources")
                .max_h(px(360.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(list),
        )
        .child(
            div()
                .mx(px(8.))
                .my(px(4.))
                .h(px(1.))
                .bg(theme::island_border()),
        )
        .child(kind_row(view, shown, counts, on))
        .into_any_element()
}

/// Filter's last row (Design round 90, A3): the kinds that are not tabs, `Kind: Asks you, Failures`, or the one picked,
/// lit; a click closes Filter's menu for the kinds' own, each with what is new under it, `Any kind` first.
fn kind_row(
    view: &Entity<InboxView>,
    shown: InboxFilter,
    counts: &Counts,
    on: &OnInbox,
) -> Stateful<Div> {
    let kinds: Vec<(Why, usize)> = (Why::ALL.into_iter())
        .filter(|w| !w.is_tab())
        .map(|w| (w, counts.of(w)))
        .collect();
    let picked = shown.why.filter(|w| !w.is_tab());
    let words = match picked {
        Some(why) => format!("Kind: {}", why.name()),
        None => {
            let names: Vec<&str> = kinds.iter().map(|(w, _)| w.name()).collect();
            format!("Kind: {}", names.join(", "))
        }
    };
    let (view, on) = (view.clone(), on.clone());
    div()
        .id("inbox-kind")
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .when(picked.is_some(), |s| s.bg(theme::selected()))
        .child(
            div()
                .flex_none()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icons::icon("list-filter")
                        .size(px(14.))
                        .text_color(theme::muted()),
                ),
        )
        .child(hover::cut("inbox-kind-words", words).flex_1().min_w_0())
        .child(
            icons::icon("chevron-right")
                .flex_none()
                .size(px(12.))
                .text_color(theme::muted()),
        )
        .on_click(move |e: &ClickEvent, _, cx| {
            close_sources(&view, cx);
            let item = |name: String, why: Option<Why>| {
                let on = on.clone();
                artoo_shell_api::MenuItem::new(name, move |_, cx| {
                    on(InboxEvent::Filter(InboxFilter { why, ..shown }), cx)
                })
                .checked(picked == why)
            };
            let items = std::iter::once(item("Any kind".into(), None))
                .chain((kinds.iter()).map(|&(why, new)| item(counted(why.name(), new), Some(why))))
                .collect();
            if let Some(frame) = view.read(cx).frame.as_ref().and_then(|f| f.upgrade()) {
                frame.menu(e.position(), vec![items], cx);
            }
        })
}

/// The first read's tints (round 41), in a list `width` wide: the real rows' and preview's boxes, each text a still
/// tint of about its width.
pub fn loading(width: f32) -> AnyElement {
    let rows: [(f32, f32); 7] = [
        (214., 160.),
        (176., 196.),
        (232., 128.),
        (150., 182.),
        (196., 144.),
        (168., 172.),
        (204., 120.),
    ];
    div()
        .size_full()
        .flex()
        .child(
            island()
                .w(px(width))
                .flex_none()
                .child(head_box().child(tint(34., 8., 16.)))
                .children(rows.map(|(title, gist)| skeleton_row(title, gist))),
        )
        .child(artoo_ui_kit::pane_rule(true))
        .child(island().flex_1().min_w_0().child(skeleton_preview()))
        .into_any_element()
}

/// A tint `width` by `height`, centred in a line `line` tall.
fn tint(width: f32, height: f32, line: f32) -> Div {
    div()
        .h(px(line))
        .flex_none()
        .flex()
        .items_center()
        .child(fresh::tint(px(width).into(), height))
}

/// A row as tints, in `draw_row`'s boxes: the dot's room, the face, the title and time, what was written.
fn skeleton_row(title: f32, gist: f32) -> Div {
    div()
        .mx(px(6.))
        .px(px(10.))
        .py(px(10.))
        .flex()
        .items_start()
        .gap(px(10.))
        .child(div().flex_none().size(px(7.)))
        .child(fresh::tint(px(20.).into(), 20.).flex_none().rounded_full())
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
                        .justify_between()
                        .gap_2()
                        .child(tint(title, 8., 20.).flex_1())
                        .child(fresh::tint(px(14.).into(), 14.).mt(px(3.)).flex_none())
                        .child(tint(20., 8., 20.)),
                )
                .child(tint(gist, 8., 16.)),
        )
}

/// A notice's preview as tints: its head, title, the discussion and the answers.
fn skeleton_preview() -> Div {
    let button = |w: f32| fresh::tint(px(w).into(), 28.).rounded(px(ROW_RADIUS));
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(28.))
        .py(px(22.))
        .max_w(px(820.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(tint(28., 8., 18.))
                .child(fresh::tint(px(16.).into(), 16.).rounded_full())
                .child(tint(72., 8., 18.))
                .child(tint(20., 8., 18.)),
        )
        .child(tint(300., 12., 26.))
        .child(
            div()
                .flex()
                .flex_col()
                .child(tint(390., 8., 20.))
                .child(tint(340., 8., 20.))
                .child(tint(210., 8., 20.)),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(button(104.))
                .child(button(64.)),
        )
}

/// Nothing listed because the host could not be read (#185): why, and Try again.
pub fn failed(why: &str, on: &OnInbox) -> AnyElement {
    let on = on.clone();
    island()
        .flex_1()
        .child(crate::reach::not_read("the Inbox", why, move |cx| {
            on(InboxEvent::Retry, cx)
        }))
        .into_any_element()
}

/// Several rows picked, in place of one's preview: how many, and what is done to them all (Design round 95).
pub fn picked(count: usize, on: &OnInbox) -> AnyElement {
    let (done, snooze, read) = (on.clone(), on.clone(), on.clone());
    let button = |id, kind, icon, words| {
        components::button_with(id, kind, components::Size::Row, icon, words)
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(12.))
        .items_center()
        .justify_center()
        .child(
            div()
                .text_color(theme::muted())
                .child(format!("{count} notifications picked")),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    button(
                        "picked-done",
                        components::Kind::Primary,
                        Some("check"),
                        "Done",
                    )
                    .tip("Done  E")
                    .on_click(move |_: &ClickEvent, _, cx| done(InboxEvent::DonePicked, cx)),
                )
                .child(
                    components::button(
                        "picked-snooze",
                        components::Kind::Outlined,
                        components::Size::Row,
                    )
                    .w(px(components::Size::Row.height()))
                    .px(px(0.))
                    .child(icons::icon("clock").size(px(14.)).text_color(theme::text()))
                    .tip("Snooze  H")
                    .on_click(move |e: &ClickEvent, _, cx| {
                        snooze(InboxEvent::Snooze(e.position()), cx)
                    }),
                )
                .child(
                    button("picked-read", components::Kind::Outlined, None, "Mark read")
                        .on_click(move |_: &ClickEvent, _, cx| read(InboxEvent::ReadPicked, cx)),
                ),
        )
        .into_any_element()
}

/// Nothing listed under `filter`, a state word (#185); `others`: something is under another, and Show all goes there.
pub fn empty(
    filter: InboxFilter,
    source: Option<&str>,
    query: &str,
    others: bool,
    on: &OnInbox,
) -> AnyElement {
    let query = query.trim();
    let filtered = filter != InboxFilter::default() || !query.is_empty();
    let title = if !query.is_empty() {
        format!("Nothing matches “{query}”")
    } else {
        let what = match filter.why {
            None if filter.source.is_none() => "Nothing needs you",
            None => "Nothing new",
            Some(Why::Mentions) => "No mentions",
            Some(Why::Reviews) => "No review requests",
            Some(Why::Asks) => "Nothing asks you",
            Some(Why::Failures) => "No failures",
        };
        match source {
            Some(source) => format!("{what} from {source}"),
            None => what.to_owned(),
        }
    };
    // Where Filter looks, the one line that changes what you do next (#185).
    let reach = if query.is_empty() {
        String::new()
    } else {
        "Looks in what happened, what it is about and what was written.".to_owned()
    };
    let all = (filtered && others).then(|| {
        let on = on.clone();
        div()
            .id("inbox-show-all")
            .child(controls::outline_button(if query.is_empty() {
                "Show all"
            } else {
                "Clear the filter"
            }))
            .on_click(move |_: &ClickEvent, _, cx| on(InboxEvent::ShowAll, cx))
            .into_any_element()
    });
    island()
        .flex_1()
        // Its button's room kept when there is none, so switching the filter moves nothing.
        .child(controls::empty_state(
            "inbox",
            title,
            reach,
            Some(all.unwrap_or_else(|| div().h(px(28.)).into_any_element())),
        ))
        .into_any_element()
}

/// A row's face (Design round 12, I1): a person's, a glyph of what happened, or its source's mark, with a badge at
/// its corner while the kind has one.
pub enum Face {
    /// A person by name, as the discussions draw them.
    Person(String),
    /// What happened, a glyph in a colour: `circle-x` for a pipeline that failed.
    Glyph(&'static str, gpui::Rgba),
    /// The source's mark and its name, which tints it; its icon in the letters' place when it has one (a plugin's
    /// tab's).
    Mark(String, String, Option<&'static str>),
}

/// Source marks for the requests' host: `GitLab` is `GL`, `GitHub` `GH`.
pub fn source_mark(name: &str, mark: Option<&str>) -> String {
    match (mark, name) {
        (Some(mark), _) => mark.to_owned(),
        (None, "GitLab") => "GL".to_owned(),
        (None, "GitHub") => "GH".to_owned(),
        (None, name) => {
            // One letter for one word (`Jira` is `J`), the first of each of two (`Merge requests`).
            let letters = monogram::initials(name);
            letters
                .chars()
                .take(if name.contains([' ', '-', '_']) { 2 } else { 1 })
                .collect()
        }
    }
}

/// The face and its badge at the start of a row.
pub fn lead(face: Face, badge: Option<&'static str>, size: f32) -> Div {
    let size_px = size;
    let body = match face {
        Face::Person(name) => discussion::avatar(&name, false, size_px),
        Face::Glyph(name, color) => div()
            .size(px(size_px))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(monogram::tint(color))
            .child(
                icons::icon(name)
                    .size(px((size_px * 0.5).round()))
                    .text_color(color),
            ),
        // A source's face is the kit's one mark, square (Design's `h.pmark`; the components review, 2026-12-10).
        Face::Mark(_, name, Some(icon)) => {
            monogram::monogram_glyph(icon, monogram::hue(&name), size_px)
        }
        Face::Mark(mark, name, None) => monogram::monogram(&mark, monogram::hue(&name), size_px),
    };
    div()
        .relative()
        .flex_none()
        .size(px(size_px))
        .child(body)
        // What they did, at the face's corner: big enough to be read at a glance (the owner, 2026-11-27).
        .children(badge.map(|icon| {
            div()
                .absolute()
                .right(px(-3.))
                .bottom(px(-3.))
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::base())
                .child(icons::icon(icon).size(px(10.)).text_color(theme::text()))
        }))
}

/// The list's first row over the new ones (Design round 73 A1, from round 56): `2 unread`, and Read all while any
/// is. A row read stays in its group until the Inbox is left.
pub fn unread_row(unread: usize, on: &OnInbox) -> AnyElement {
    let on = on.clone();
    div()
        .flex_none()
        .h(px(34.))
        .pl(px(16.))
        .pr(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(theme::faint())
        .child(if unread > 0 {
            format!("{unread} unread")
        } else {
            "All read".to_owned()
        })
        .child(div().flex_1())
        // A double check, named in its tooltip (Design round 76 B2).
        .children((unread > 0).then(|| {
            components::icon_button("inbox-read-all", "check-check", components::Size::Row)
                .tip("Read all")
                .on_click(move |_: &ClickEvent, _, cx| on(InboxEvent::ReadAll, cx))
        }))
        .into_any_element()
}

/// The head over the rows read before the Inbox was opened: `Earlier 2`, as the lists' groups are (no fill, its name
/// in body type, its count faint), its chevron folding them (Design round 73, A1).
pub fn earlier_band(count: usize, shut: bool, fold: Rc<dyn Fn(&mut App)>) -> AnyElement {
    div()
        .flex_none()
        .px(px(10.))
        .pt(px(6.))
        .child(
            div()
                .id("inbox-earlier")
                .h(px(34.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(ROW_RADIUS))
                .hover(|s| s.bg(theme::hover()))
                .cursor_pointer()
                .child(
                    icons::icon(if shut {
                        "chevron-right"
                    } else {
                        "chevron-down"
                    })
                    .flex_none()
                    .size(px(12.))
                    .text_color(theme::faint()),
                )
                .child(
                    div()
                        .text_size(px(tokens::FONT_SIZE_BODY))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme::body())
                        .child("Earlier"),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(tokens::FONT_SIZE_SMALL))
                        .text_color(theme::faint())
                        .child(count.to_string()),
                )
                .tip(if shut { "Unfold" } else { "Fold" })
                .on_click(move |_: &ClickEvent, _, cx| fold(cx)),
        )
        .into_any_element()
}

fn head_box() -> Div {
    div()
        .flex_none()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(6.))
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(theme::faint())
}

/// What a row says besides its title: the tooltip (#202) names what happened, unless the row says it under its title
/// (nothing was written), its source and exactly when, and, while the list is narrow, what was written, which the row
/// then leaves out.
fn tip_words(says: &str, source: &str, at: i64, text: &str, wide: bool) -> String {
    let mut tip = Vec::new();
    if !wide || !text.is_empty() {
        tip.push(says.to_owned());
    }
    tip.push(format!("{source} · {}", hover::full_date(at)));
    if !wide && !text.is_empty() {
        tip.push(text.to_owned());
    }
    tip.join("\n")
}

/// The face at a row's start, as wide as its two lines are tall (the owner, 2026-11-27: the small marks were not
/// read).
pub const ROW_FACE: f32 = 32.;

/// A row's second line: who did what (`Juniper Hale mentioned you`), as Design's Linear rows say it (round 73 A1);
/// what was written is the preview's and the tooltip's. With nothing said of it, the first line written.
fn second_line<'a>(text: &'a str, says: &'a str) -> &'a str {
    if !says.trim().is_empty() {
        return says.trim();
    }
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
}

/// One row of the Inbox, two lines: its face at the start, the title and the short time at the end, what was written
/// (or what happened) under it; unread is a dot and a heavier title, read the same row with neither, in its place
/// (Design round 10, U4). Its source is the tooltip's and the preview's: no mark at the row's end (the owner,
/// 2026-11-27: a row clean of small marks).
struct RowDraw<'a> {
    id: gpui::ElementId,
    /// The notice's key: what its motion to read is known by.
    key: &'a str,
    lead: Div,
    /// What it is about; what happened when it is about nothing.
    title: String,
    at: i64,
    gist: &'a str,
    /// What the tooltip says: what happened, the source, the text.
    tip: String,
    /// The project it is of, when the Inbox lists every project's.
    project: &'a str,
    /// Its source's mark before its time, when it is not the project's host (Design round 90, A3).
    source: Option<AnyElement>,
    look: RowLook,
}

fn draw_row(row: RowDraw) -> Stateful<Div> {
    let RowDraw {
        id,
        key,
        lead,
        title,
        at,
        gist,
        tip,
        project,
        source,
        look,
    } = row;
    let RowLook {
        fresh,
        on,
        picked,
        wide,
    } = look;
    let [title_cut, gist_cut, project_cut] = [(); 3].map(|_| WasCut::default());
    let mut cut: Vec<(Option<WasCut>, SharedString)> =
        vec![(Some(title_cut.clone()), title.clone().into())];
    // Every row of a wide list two lines tall, the second empty when nothing was written: one height for all (the
    // owner, 2026-11-26).
    let gist = wide.then(|| gist.to_owned());
    if let Some(gist) = gist.as_ref().filter(|g| !g.is_empty()) {
        cut.push((Some(gist_cut.clone()), gist.clone().into()));
    }
    cut.push((None, tip.into()));
    // An item of its own, apart from the next, as the lists' rows are (Design round 73, the Inbox's items apart).
    components::list_item(
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer(),
        on,
    )
    .mx(px(components::LIST_SIDE))
    .mb(px(components::LIST_ITEM_GAP))
    // The keys on it: Design's focus ring inside its edge, until the pointer moves.
    .when(
        on && !picked && artoo_ui_kit::focus::ringed(artoo_ui_kit::focus::LIST),
        artoo_ui_kit::components::focus_ring,
    )
    .when(picked, components::many_picked)
    // Read where it is: the dot fades and the title's weight goes regular (round 41).
    .child(motion::toward(
        div()
            .flex_none()
            .size(px(7.))
            .rounded_full()
            .bg(theme::accent()),
        SharedString::from(format!("inbox-dot-{key}")),
        fresh,
        false,
        motion::FAST,
        |dot, v| dot.opacity(v),
    ))
    .child(lead)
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
                    .gap_2()
                    .line_height(px(20.))
                    .child(motion::toward(
                        hover::cut_in_row(title.clone(), title, &title_cut).flex_1(),
                        SharedString::from(format!("inbox-title-{key}")),
                        fresh,
                        false,
                        motion::FAST,
                        discussion::unread_title,
                    ))
                    .children((!project.is_empty()).then(|| {
                        hover::cut_in_row(project.to_owned(), project.to_owned(), &project_cut)
                            .flex_none()
                            .max_w(px(110.))
                            .text_size(px(11.))
                            .text_color(theme::muted())
                    }))
                    .children(source)
                    .child(
                        format::time_cell(at)
                            .text_size(px(11.))
                            .text_color(theme::time_on(on)),
                    ),
            )
            .children(gist.map(|gist| {
                hover::cut_in_row(gist.clone(), gist, &gist_cut)
                    .h(px(16.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(theme::muted())
            })),
    )
    .row_tip_cut(on, cut)
}

/// The face of notice `n`: who it came from, or what happened when nobody is named.
fn notice_face(n: &Notice) -> (Face, Option<&'static str>) {
    use crate::notices::Kind;
    let glyph = |icon, color| (Face::Glyph(icon, color), None);
    match n.kind {
        Kind::Failed => glyph("circle-x", theme::removed()),
        Kind::Unmergeable => glyph("merge", theme::warning()),
        // Who asked, with the eye on their face (Design's Inbox: `kind: 'eye'`); the eye alone when nobody is named.
        Kind::Review if n.who.trim().is_empty() => glyph("eye", theme::code(8).into()),
        kind => {
            let badge = match kind {
                Kind::Review => "eye",
                Kind::Mention => "at-sign",
                Kind::Reply | Kind::OnYours => "message",
                Kind::Resolved | Kind::Approval => "circle-check",
                _ => "user",
            };
            if n.who.trim().is_empty() {
                glyph("user", theme::muted())
            } else {
                (Face::Person(n.who.clone()), Some(badge))
            }
        }
    }
}

/// Notice `ix`: its face, the request's number and title with the short time, the start of what was written under
/// it while the list is `wide`; the tooltip says what happened, from `source` (`GitLab`) and exactly when (#202).
pub fn notice_row(
    n: &Notice,
    ix: usize,
    source: &str,
    look: RowLook,
    on: &OnInbox,
) -> Stateful<Div> {
    let text = plain(&n.text);
    let says = n.says();
    let gist = second_line(&text, &says);
    let (face, badge) = notice_face(n);
    let tip = tip_words(&says, source, n.created, text.trim(), look.wide);
    let iid = n.iid;
    let (menu, pick) = (on.clone(), on.clone());
    draw_row(RowDraw {
        id: ("inbox-row", ix).into(),
        key: &n.key,
        lead: lead(face, badge, ROW_FACE),
        title: format!(
            "{} {}",
            words::number(n.iid),
            artoo_core::emoji::shown(&n.title)
        ),
        at: n.created,
        gist,
        tip,
        project: "",
        source: None,
        look,
    })
    .link_row(format!("inbox-row-{ix}"), marked::request(iid))
    .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
        menu(
            InboxEvent::Menu {
                iid,
                at: e.position,
            },
            cx,
        )
    })
    .on_click(move |e: &ClickEvent, _, cx| {
        // Shift or ⌘ (Ctrl elsewhere): picked along with others, as in any list (the owner, 2026-12-23); the browser
        // is in its menu and its head's number.
        let how = artoo_ui_kit::picks::Click::of(&e.modifiers());
        if how.plain() {
            pick(InboxEvent::Pick(ix), cx)
        } else {
            pick(InboxEvent::PickMore(InboxRow::Notice(ix), how), cx)
        }
    })
}

/// Notice `n` just done, where it was: its content fades, then the gap closes (round 41). It answers nothing.
pub fn gone_row(n: &Notice, source: &str, wide: bool, heights: &Heights) -> AnyElement {
    let look = RowLook {
        fresh: false,
        on: false,
        picked: false,
        wide,
    };
    let still: OnInbox = Rc::new(|_, _| {});
    let row = notice_row(n, 0, source, look, &still);
    let height = format!("inbox-gone-{}", n.key);
    let heights = heights.clone();
    let total = motion::DONE_FADE + motion::DONE_CLOSE;
    let gone = div()
        // Its own ids: the row now at its place has the same ones.
        .id(SharedString::from(height.clone()))
        .flex_none()
        .overflow_hidden()
        .child(
            div()
                .relative()
                .flex_none()
                .child(row)
                .child(heights.measure(height.clone())),
        );
    motion::play(
        gone,
        SharedString::from(format!("{height}-going")),
        total,
        move |gone, t| {
            let at = total.mul_f32(t);
            let fade = at.div_duration_f32(motion::DONE_FADE).min(1.);
            let close = (at.saturating_sub(motion::DONE_FADE))
                .div_duration_f32(motion::DONE_CLOSE)
                .min(1.);
            let tall = heights.get(&height);
            gone.opacity(1. - motion::ease(fade)).when(close > 0., |g| {
                g.max_h(gpui::px(tall * (1. - motion::ease(close))))
            })
        },
    )
}

/// A part's row (a plugin's, #196), drawn as a notice's is: its source's letter in its colour as its face (Design round
/// 90, A3 and A4: Sentry's, Jira's `J`; the owner, 2026-12-15 — who did it is the line under, `Juniper Hale assigned it
/// to you`), with the badge its kind or it names; what it is about, or what happened when it is about nothing.
pub fn part_row(
    r: &artoo_shell_api::notices::Listed,
    source: &str,
    mark: &str,
    badge: Option<&'static str>,
    look: RowLook,
    on: &OnInbox,
) -> Stateful<Div> {
    let id = artoo_shell_api::notices::row_id(&r.key);
    let gist = second_line(&r.text, &r.says);
    let tip = tip_words(&r.says, source, r.at, r.text.trim(), look.wide);
    let face = Face::Mark(mark.to_owned(), source.to_owned(), None);
    let pick = on.clone();
    draw_row(RowDraw {
        id: ("inbox-part", id).into(),
        key: &r.key,
        lead: lead(face, r.badge.or(badge), ROW_FACE),
        title: if r.about.is_empty() {
            r.says.clone()
        } else {
            r.about.clone()
        },
        at: r.at,
        gist,
        tip,
        project: &r.project,
        // Where it came from, small at the line's end: `From Sentry` (Design round 90, A3), its letter in its colour
        // as every source's mark is (A4: Jira's `J`), not its glyph.
        source: Some(
            div()
                .id(("inbox-part-source", id))
                .flex_none()
                .child(lead(
                    Face::Mark(mark.to_owned(), source.to_owned(), None),
                    None,
                    14.,
                ))
                .tip(format!("From {source}"))
                .into_any_element(),
        ),
        look,
    })
    .on_click(move |e: &ClickEvent, _, cx| {
        let how = artoo_ui_kit::picks::Click::of(&e.modifiers());
        if how.plain() {
            pick(InboxEvent::PickPart(id), cx)
        } else {
            pick(InboxEvent::PickMore(InboxRow::Part(id), how), cx)
        }
    })
}

/// The about line without the id the header says already (`PAY-412 Refund…` → `Refund…`).
fn part_title(r: &artoo_shell_api::notices::Listed) -> String {
    (r.about.strip_prefix(r.tag.as_str()))
        .filter(|_| !r.tag.is_empty())
        .map_or(r.about.as_str(), str::trim_start)
        .to_owned()
}

/// A part's row selected, the head over its pane as a notice's (Design round 90, A4): its source's letter, the id it
/// gives (`PAY-412`), what it is about, when — its date in its tooltip —, Done and the way to it.
pub fn part_head(
    r: &artoo_shell_api::notices::Listed,
    source: &str,
    mark: &str,
    tight: bool,
    on: &OnInbox,
) -> AnyElement {
    let id = artoo_shell_api::notices::row_id(&r.key);
    let (open, done, snooze) = (on.clone(), on.clone(), on.clone());
    let open_words = if r.open.is_empty() {
        "Open".to_owned()
    } else {
        r.open.clone()
    };
    div()
        .flex_none()
        .h(px(48.))
        .pl(px(20.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(theme::island_border())
        .text_size(px(13.))
        .child(
            div()
                .id(("inbox-part-mark", id))
                .flex_none()
                .child(lead(
                    Face::Mark(mark.to_owned(), source.to_owned(), None),
                    None,
                    22.,
                ))
                .tip(format!("From {source}")),
        )
        .when(!r.tag.is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .text_color(theme::faint())
                    .child(r.tag.clone()),
            )
        })
        .child(
            hover::cut("inbox-part-title", part_title(r))
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text()),
        )
        .child(
            div()
                .id(("inbox-part-when", id))
                .flex_none()
                .text_color(theme::faint())
                .child(format::short_ago(r.at))
                .tip(hover::full_date(r.at)),
        )
        .child(
            components::icon_button("inbox-part-snooze", "clock", components::Size::Row)
                .tip("Snooze  H")
                .on_click(move |e: &ClickEvent, _, cx| {
                    snooze(InboxEvent::Snooze(e.position()), cx)
                }),
        )
        .child(
            components::done_button("inbox-part-done", tight)
                .tip("Done  E")
                .on_click(move |_: &ClickEvent, _, cx| done(InboxEvent::DonePart(id), cx)),
        )
        .child(
            components::button_with(
                "inbox-part-open",
                components::Kind::Primary,
                components::Size::Row,
                None,
                if tight { "Open" } else { &open_words },
            )
            .tip(format!("{open_words}  ↵"))
            .on_click(move |_: &ClickEvent, _, cx| open(InboxEvent::OpenPart(id), cx)),
        )
        .into_any_element()
}

/// A part's row selected, under its head (Design round 90, A4): what happened in one line — who, what they did,
/// when —, what was written, and its facts as a labelled row each under `The issue` (the noun its Open words give).
pub fn part_preview(
    r: &artoo_shell_api::notices::Listed,
    source: &str,
    (mark, icon): (&str, Option<&'static str>),
) -> AnyElement {
    let id = artoo_shell_api::notices::row_id(&r.key);
    // The face says what it is in its tooltip: its source, where, and what happened.
    let whence = [
        source,
        r.project.as_str(),
        r.place.as_str(),
        r.says.as_str(),
    ]
    .iter()
    .filter(|w| !w.is_empty())
    .map(|w| (*w).to_owned())
    .collect::<Vec<_>>()
    .join(" · ");
    let named = !r.who.trim().is_empty();
    let face = if named {
        Face::Person(r.who.clone())
    } else {
        Face::Mark(mark.to_owned(), source.to_owned(), icon)
    };
    // Who, bold, then what they did: `Kestrel Okafor assigned it to you`.
    let did = (r.says.strip_prefix(r.who.as_str()))
        .filter(|_| named)
        .map(str::trim_start);
    let happened = div()
        .id(("inbox-part-source", id))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(13.))
        .text_color(theme::muted())
        .child(lead(face, None, 18.))
        .map(|d| match did {
            Some(did) => d
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text())
                        .child(r.who.clone()),
                )
                .child(div().min_w_0().child(did.to_owned())),
            None => d.child(
                div()
                    .min_w_0()
                    .text_color(theme::text())
                    .child(r.says.clone()),
            ),
        })
        .child(
            div()
                .flex_none()
                .text_color(theme::faint())
                .child(format!("· {}", format::short_ago(r.at))),
        )
        .tip(whence);
    // `Open issue` → `The issue`; an Open of other words, no heading.
    let noun = (r.open.strip_prefix("Open "))
        .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_lowercase() || c == ' '));
    div()
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(happened)
        .children((!r.text.trim().is_empty()).then(|| {
            div()
                .text_size(px(13.))
                .text_color(theme::body())
                .child(r.text.trim().to_owned())
        }))
        .when(!r.facts.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .pt(px(6.))
                    .children(noun.map(|noun| {
                        div()
                            .pb(px(10.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::muted())
                            .child(format!("The {noun}"))
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .border_t_1()
                            .border_color(theme::island_border())
                            .children((r.facts.iter()).map(|(label, value)| {
                                fact_row(label.clone(), div().child(value.clone()))
                            })),
                    ),
            )
        })
        .into_any_element()
}

/// What the notice selected shows besides itself.
pub struct NoticeLook<'a> {
    pub request: Option<&'a Mr>,
    /// The request's pipeline, approvals and size, once read.
    pub facts: Option<&'a crate::list::Facts>,
    /// Its discussion, when it has one and it was read.
    pub thread: Option<&'a Thread>,
    /// The code read for it, or being read.
    pub view: &'a InboxView,
    /// The changes sent and not yet read back (#139).
    pub waiting: &'a Waiting,
    /// Who you are, by login.
    pub me: &'a str,
    /// Comments drawn as markdown.
    pub rich: bool,
    pub selecting: Selecting,
    /// A reply being written to it: the composer, in Reply…'s place.
    pub writing: Option<artoo_ui_kit::thread::Writing>,
    /// How tall Reply… and the composer are, for the one growing into the other.
    pub heights: &'a artoo_ui_kit::room::Heights,
}

/// The notice selected: its request, the code, the discussion, the reply.
pub fn notice_preview(n: &Notice, look: NoticeLook, on: &OnInbox, cx: &App) -> Div {
    let NoticeLook {
        request,
        facts,
        thread,
        view,
        waiting,
        me,
        rich,
        selecting,
        mut writing,
        heights,
    } = look;
    let what = what_happened(n, thread, on);
    let code = thread.and_then(|t| {
        let path = t.path.clone()?;
        let line = t.new_line.or(t.old_line)?;
        match view.excerpts.get(&t.id) {
            Some(ex) => Some(excerpt_view(&path, line, Some(ex.as_ref()))),
            None if view.reading.as_ref() == Some(&t.id) => Some(excerpt_view(&path, line, None)),
            None => None,
        }
    });
    // The discussion, or what the notice says when there is none (a mention in a description).
    let answerable = n.kind.answerable();
    let mut line = answerable.then(|| {
        let placeholder = if thread.is_some() {
            // As in every discussion's card: the field it opens says the same.
            "Reply…".to_owned()
        } else {
            format!("Comment on {}…", words::number(n.iid))
        };
        let on = on.clone();
        // On a thread's card, a quiet line (Design round 73 A2); alone, a field of its own.
        let quiet = thread.is_some();
        div()
            .id("inbox-reply")
            .max_w(px(720.))
            .h(px(if quiet { 28. } else { 36. }))
            .px(px(if quiet { 2. } else { 12. }))
            .flex()
            .items_center()
            .gap_2()
            .when(!quiet, |s| {
                s.rounded(px(8.))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::panel())
            })
            .cursor_text()
            .text_color(theme::faint())
            .child(div().flex_1().child(placeholder))
            .child(keys::caps("R", On::Plain))
            .on_click(move |_: &ClickEvent, _, cx| on(InboxEvent::Reply, cx))
            .into_any_element()
    });
    let talk =
        match thread {
            Some(t) => {
                // The request's author, tagged where they wrote (Design round 73 A2, as the Overview's cards).
                let author = request.map(|m| m.author.as_str());
                let notes = t.notes.iter().enumerate().map(|(i, note)| {
                    let (menu, note_id, key) = (on.clone(), note.id, n.key.clone());
                    // The first note holds the discussion's ⋯ (Design's note): the menu its right click opens.
                    let more = (i == 0).then(|| {
                        let (more, key) = (on.clone(), n.key.clone());
                        artoo_ui_kit::components::icon_button(
                            ("inbox-note-more", note_id as usize),
                            "ellipsis",
                            artoo_ui_kit::components::Size::Inner,
                        )
                        .tip("More")
                        .on_click(move |e: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            more(
                                InboxEvent::NoteMenu {
                                    key: key.clone(),
                                    note: note_id,
                                    at: e.position(),
                                },
                                cx,
                            )
                        })
                    });
                    // Sent from here or the diff: faded until the host answers; the read after it is the Inbox's
                    // next look (#139).
                    let waits = waiting.note(n.iid, u64::MAX, note.id);
                    // One the host did not take says so under its words (Design round 96, R1).
                    let unsent = waiting.unsent(note.id).map(|why| {
                        let (bin, again, iid, note) = (on.clone(), on.clone(), n.iid, note.id);
                        crate::unsent::band(
                            note,
                            why,
                            None,
                            Rc::new(move |cx| bin(InboxEvent::DropUnsent { iid, note }, cx)),
                            Rc::new(move |cx| again(InboxEvent::SendAgain { iid, note }, cx)),
                        )
                    });
                    // The note it is about lit, its edge in the accent (Design round 73 A2).
                    let lit = n.note == Some(note.id);
                    let when = waits.or(unsent.as_ref().map(|_| "")).map_or_else(
                        // Changed after it was written (#199).
                        || match note.edited {
                            true => format!("{} · edited", format::short_ago(note.created)),
                            false => format::short_ago(note.created),
                        },
                        str::to_owned,
                    );
                    let role = (author == Some(note.author.as_str())).then(|| {
                        div()
                            .flex_none()
                            .px(px(6.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(theme::selected())
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(theme::muted())
                            .child("Author")
                    });
                    div()
                        .flex()
                        .gap(px(10.))
                        .pt(px(12.))
                        .px(px(14.))
                        .pb(px(12.))
                        // Its right click: the comment's menu, as in the diff.
                        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            menu(
                                InboxEvent::NoteMenu {
                                    key: key.clone(),
                                    note: note_id,
                                    at: e.position,
                                },
                                cx,
                            )
                        })
                        .child(discussion::avatar(&note.author, note.login == me, 20.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                // As every card's note has it (`discussion::note`).
                                .gap(px(6.))
                                .text_size(px(13.))
                                .child(
                                    div()
                                        .h(px(20.))
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .child(note.author.clone()),
                                        )
                                        .children(role)
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_size(px(12.))
                                                .text_color(theme::faint())
                                                .child(when),
                                        )
                                        .children(more.map(|more| {
                                            div().flex_1().flex().justify_end().child(more)
                                        })),
                                )
                                .child(
                                    div().text_color(theme::body()).child(
                                        artoo_ui_kit::long::long(
                                            format!("inbox-{}", note.id),
                                            &note.body,
                                            markdown::body(
                                                &note.body,
                                                rich,
                                                format!("md-inbox-{}", note.id),
                                                None,
                                                Some(selecting.clone()),
                                                cx,
                                            )
                                            .into_any_element(),
                                        ),
                                    ),
                                )
                                .children(unsent),
                        )
                        .when(waits.is_some(), |s| s.opacity(FADED))
                        .when(lit, |s| {
                            s.bg(theme::hover())
                                .border_l_2()
                                .border_color(theme::accent())
                        })
                });
                let (iid, id, resolved) = (n.iid, t.id.clone(), t.resolved);
                let resolving = waiting.thread(iid, u64::MAX, &id).filter(|_| t.resolvable);
                let on = on.clone();
                let reply = line.take();
                let resolve = || {
                    t.resolvable.then(|| {
                        let (on, id) = (on.clone(), id.clone());
                        artoo_ui_kit::components::button_with(
                            "inbox-resolve",
                            artoo_ui_kit::components::Kind::Outlined,
                            artoo_ui_kit::components::Size::Row,
                            (!resolved && resolving.is_none()).then_some("check"),
                            match resolving {
                                Some(word) => word,
                                None if resolved => "Reopen",
                                None => "Resolve",
                            },
                        )
                        .when(resolving.is_some(), |s| s.opacity(FADED))
                        .on_click(move |_: &ClickEvent, _, cx| {
                            on(
                                InboxEvent::Resolve {
                                    iid,
                                    id: id.clone(),
                                    resolved: !resolved,
                                },
                                cx,
                            )
                        })
                    })
                };
                // Its place heads it, a band (Design round 73 A2): the file and line; a discussion on the request, none.
                let place =
                    t.path.as_ref().map(|path| {
                        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                        let line = t.new_line.or(t.old_line);
                        div()
                            .id("inbox-place")
                            .h(px(34.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(14.))
                            .bg(theme::overlay(4))
                            .rounded_t(px(artoo_ui_kit::tokens::RADIUS_MD))
                            .text_size(px(12.))
                            .text_color(theme::body())
                            .child(icons::file_icon(path, 13.))
                            .child(div().min_w_0().font_family(theme::code_font()).child(
                                match line {
                                    Some(l) => format!("{name}:{l}"),
                                    None => name,
                                },
                            ))
                            .cursor_pointer()
                            .hover(|s| s.text_color(theme::text()))
                            .tip(format!("{path} \u{b7} open it in the diff"))
                            .on_click({
                                let on = on.clone();
                                move |_: &ClickEvent, _, cx| on(InboxEvent::OpenPlace, cx)
                            })
                    });
                // The reply on the card's last line, Resolve at its end (Design round 73 A2), which grows into the composer
                // as in every discussion's card.
                let foot = match reply {
                    Some(reply) => {
                        let line = div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(div().flex_1().min_w_0().child(reply))
                            .children(resolve())
                            .into_any_element();
                        // Its composer has no Reply and resolve: Resolve stays, under it.
                        let within = |editor: AnyElement| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(editor)
                                .children(resolve().map(|r| div().flex().justify_end().child(r)))
                                .into_any_element()
                        };
                        let writing = writing.take().map(|w| w.map(within));
                        let key = format!("inbox-{}", t.id);
                        let foot = crate::cards::reply_foot(heights, &key, me, line, writing);
                        Some(foot)
                    }
                    None => resolve().map(|resolve| {
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .border_t_1()
                            .border_color(theme::island_border())
                            .px(px(8.))
                            .py(px(6.))
                            .child(resolve)
                    }),
                };
                div()
                    .max_w(px(720.))
                    .flex()
                    .flex_col()
                    .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::card())
                    .children(place)
                    .children(notes)
                    .children(foot)
                    .into_any_element()
            }
            None if !n.text.trim().is_empty() => discussion::frame(Source::GitLab, false)
                .child(discussion::note(
                    &n.who,
                    false,
                    None,
                    format::ago(n.created),
                    markdown::body(
                        &n.text,
                        rich,
                        format!("md-inbox-{}", n.key),
                        None,
                        Some(selecting),
                        cx,
                    ),
                    None,
                    None,
                ))
                .into_any_element(),
            None => div().into_any_element(),
        };
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(28.))
        .py(px(22.))
        .max_w(px(820.))
        .child(what)
        .children(code)
        .child(talk)
        // On its own, no card round it: the field grows in its place.
        .children(line.map(|line| {
            let (on, now, was) = match writing {
                // No card holds it: a box of its own, as the quiet line's.
                Some(w) => {
                    let boxed = div()
                        .max_w(px(720.))
                        .px(px(12.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme::island_border())
                        .bg(theme::panel())
                        .child(w.editor)
                        .into_any_element();
                    match w.leaving {
                        true => (false, line, Some(boxed)),
                        false => (true, boxed, Some(line)),
                    }
                }
                None => (false, line, None),
            };
            motion::swap(heights, format!("inbox-{}", n.key), on, now, was)
        }))
        .children(request.map(|m| request_facts(m, facts)))
}

/// The notice's pane's header (Design round 73 A2): the request, by its glyph, number and title; Snooze (B1), Done,
/// Open request and the request's menu; where the pane has no room (`tight`), Done is its tick and Open says no more.
pub fn notice_head(n: &Notice, ix: usize, tight: bool, on: &OnInbox) -> AnyElement {
    let (iid, web, menu, more) = (n.iid, on.clone(), on.clone(), on.clone());
    let (open, done, snooze) = (on.clone(), on.clone(), on.clone());
    div()
        .flex_none()
        // As tall as the list's head, on its line (Design round 73, the Inbox's bars lined up).
        .h(px(44.))
        .pl(px(24.))
        .pr(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(theme::island_border())
        .text_size(px(13.))
        .child(
            div()
                .flex_none()
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_SM))
                .bg(theme::tint(theme::T::AreaRequests, 16))
                .child(
                    icons::icon("pull-request")
                        .size(px(13.))
                        .text_color(theme::area(theme::Area::Requests)),
                ),
        )
        .child(
            div()
                .id("inbox-number")
                .flex_none()
                .text_color(theme::faint())
                .child(words::number(n.iid))
                .link_mark("inbox-number", marked::request(n.iid))
                // ⌘/Ctrl-click: the browser; right-click: the request's menu.
                .on_click(move |e: &ClickEvent, _, cx| {
                    if e.modifiers().secondary() {
                        web(InboxEvent::OnWeb(iid), cx)
                    }
                })
                .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
                    menu(
                        InboxEvent::Menu {
                            iid,
                            at: e.position,
                        },
                        cx,
                    )
                }),
        )
        .child(
            hover::cut("inbox-head-title", artoo_core::emoji::shown(&n.title))
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text()),
        )
        .child(
            components::icon_button("inbox-snooze", "clock", components::Size::Row)
                .tip("Snooze  H")
                .on_click(move |e: &ClickEvent, _, cx| {
                    snooze(InboxEvent::Snooze(e.position()), cx)
                }),
        )
        .child(
            components::done_button("inbox-done", tight)
                .tip("Done  E")
                .on_click(move |_: &ClickEvent, _, cx| done(InboxEvent::Done(ix), cx)),
        )
        .child(
            components::button_with(
                "inbox-open",
                components::Kind::Primary,
                components::Size::Row,
                None,
                if tight { "Open" } else { "Open request" },
            )
            .tip("Open request  ↵")
            .on_click(move |_: &ClickEvent, _, cx| open(InboxEvent::Open(ix), cx)),
        )
        .child(
            components::icon_button("inbox-more", "ellipsis", components::Size::Row)
                .tip("More")
                .on_click(move |e: &ClickEvent, _, cx| more(InboxEvent::More(e.position()), cx)),
        )
        .into_any_element()
}

/// What happened, in one line: who, what they did and where, and when — `Juniper Hale mentioned you in a discussion
/// on LoginViewModel.kt:12 · 3h`.
fn what_happened(n: &Notice, thread: Option<&Thread>, on: &OnInbox) -> Div {
    let on = on.clone();
    let place = thread.and_then(|t| {
        let path = t.path.clone()?;
        let line = t.new_line.or(t.old_line)?;
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        Some(
            div()
                .id("inbox-where")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.))
                .font_family(theme::code_font())
                .text_size(px(12.))
                .text_color(theme::body())
                .child(icons::file_icon(&path, 13.))
                .child(format!("{name}:{line}"))
                .cursor_pointer()
                .hover(|s| s.text_color(theme::text()))
                .tip(format!("{path}:{line} \u{b7} open it in the diff"))
                .on_click(move |_: &ClickEvent, _, cx| on(InboxEvent::OpenPlace, cx)),
        )
    });
    let named = !n.who.trim().is_empty()
        && !matches!(
            n.kind,
            crate::notices::Kind::Failed | crate::notices::Kind::Unmergeable
        );
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .text_size(px(13.))
        .text_color(theme::muted())
        .when(named, |s| {
            s.child(discussion::avatar(&n.who, false, 20.)).child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text())
                    .child(n.who.clone()),
            )
        })
        .child({
            let did = if named { n.kind.verb() } else { n.kind.alone() };
            match place {
                Some(_) => format!("{did} in a discussion on"),
                None => did.to_owned(),
            }
        })
        .children(place)
        .child(div().text_color(theme::faint()).child("·"))
        .child(
            div()
                .id("inbox-when")
                .text_color(theme::faint())
                .child(format::short_ago(n.created))
                .tip(hover::full_date(n.created)),
        )
}

/// A labelled row of facts under a notice or a part (`The request`, `The issue`): the label faint in its column, the
/// value after it.
fn fact_row(label: impl Into<SharedString>, value: Div) -> Div {
    // A notice's facts (Design `.ip-facts`): the kit's fact, 38 high with a rule under it, a 130 key.
    artoo_ui_kit::components::fact(label, 130., value.flex().items_center().gap(px(6.)))
        .min_h(px(38.))
        .border_b_1()
        .border_color(theme::island_border())
}

/// The request's facts under the notice, a labelled row each: its state and author, then the pipeline, the approvals
/// and the changes once read.
fn request_facts(m: &Mr, facts: Option<&crate::list::Facts>) -> Div {
    let row = |label: &'static str, value: Div| fact_row(label, value);
    let state = crate::state::look(m);
    let mut rows = vec![row(
        "State",
        div()
            .child(artoo_ui_kit::components::dot_in(state.hue))
            .child(state.word),
    )];
    if let Some(p) = facts.and_then(|f| f.pipeline.as_ref()) {
        let (name, color) = crate::bar::pipeline_icon(p);
        let (_, said, _) = crate::bar::pipeline_word(p);
        // A failed one as the page's pill says it, `Failed at lint` (Design's Inbox).
        let said = match p.status.as_str() {
            "failed" => crate::page::pipeline_pill_word(p),
            _ => crate::list::capital(&said),
        };
        rows.push(row(
            "Pipeline",
            div()
                .child(icons::icon(name).size(px(13.)).text_color(color))
                .child(div().text_color(color).child(said)),
        ));
    }
    if let Some(said) = facts
        .and_then(|f| f.approvals.as_ref())
        .and_then(crate::list::approvals_words)
    {
        rows.push(row("Approvals", div().child(said)));
    }
    if let Some((files, added, removed, _)) = facts.and_then(|f| f.size) {
        rows.push(row(
            "Changes",
            div()
                .child(plural(files, "file"))
                .child(div().text_color(theme::added()).child(format!("+{added}")))
                .child(
                    div()
                        .text_color(theme::removed())
                        .child(format!("\u{2212}{removed}")),
                ),
        ));
    }
    div()
        .flex()
        .flex_col()
        .pt(px(6.))
        .child(
            div()
                .pb(px(10.))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted())
                .child("The request"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(theme::island_border())
                .children(rows),
        )
}
