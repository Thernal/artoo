//! Search everywhere's window drawn (#52): its tabs, each named with what it found, the field, the rows grouped, and
//! the foot with the tab's key. The same window picks the refs of a comparison, a theme, a recent place, a bookmark, a
//! face. What it lists, what the field holds and what a row does are the tab's.

use artoo_shell_api::palette::{Dot, PaletteHost, PaletteRenderer, PaletteView, Row, Tab};
use artoo_ui_kit::controls;
use artoo_ui_kit::hover::Hover as _;
use artoo_ui_kit::{
    ISLAND_RADIUS, ROW_RADIUS, hover, icons, island_label, keys, motion, px, row, theme, words,
};
use gpui::{AnyElement, MouseButton, SharedString, anchored, deferred, div, point, prelude::*};
use std::rc::Rc;

thread_local! {
    /// Where the window over the page is drawn.
    static AT: std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>> = const { std::cell::Cell::new(None) };
}

/// The window over the page as last drawn.
pub(crate) fn bounds() -> Option<gpui::Bounds<gpui::Pixels>> {
    AT.get()
}

/// The renderer, installed by `install`.
pub(crate) struct Renderer;

impl PaletteRenderer for Renderer {
    fn palette(&self, view: PaletteView, host: Rc<dyn PaletteHost>) -> AnyElement {
        self::palette(view, host)
    }
}

/// A dot after a row's words, as the menu's open rows draw theirs: drafts in the agents' colour, news in the accent.
fn dot(n: usize, dot: Dot) -> impl IntoElement {
    let (color, tip) = match dot {
        Dot::Drafts => (theme::agent(), "Unsent drafts"),
        Dot::News => (theme::accent(), "New activity"),
    };
    artoo_ui_kit::components::dot_in(color)
        .id(("palette-dot", n))
        .tooltip_show_delay(hover::LONG)
        .tooltip(move |_, cx| cx.new(|_| hover::Tip(tip)).into())
}

/// The list's rows under their groups' headings, and which of them is the row picked: a dropped list's are short,
/// its headings counted (#204).
fn rows(
    items: Vec<Row>,
    at: usize,
    dropped: bool,
    words: &[String],
    host: &Rc<dyn PaletteHost>,
) -> (Vec<AnyElement>, Option<usize>) {
    // Each group's size, counted once: thousands of rows must not be compared with each other at every frame (#247).
    let counts: Vec<usize> = {
        let mut sizes: std::collections::HashMap<&SharedString, usize> = Default::default();
        for r in &items {
            *sizes.entry(&r.group).or_default() += 1;
        }
        items.iter().map(|r| sizes[&r.group]).collect()
    };
    // The tick's column is every row's where one may have it: what the others say at their end stays in line.
    let ticks = items.iter().any(|r| r.checked || r.swatch.is_some());
    let mut last = SharedString::default();
    let mut rows = Vec::new();
    let mut picked = None;
    for (ix, item) in items.into_iter().enumerate() {
        if item.group != last {
            last = item.group.clone();
            let heading = div()
                .px(px(if dropped { 8. } else { 10. }))
                .text_size(px(artoo_ui_kit::tokens::FONT_SIZE_CAPTION))
                .text_color(theme::quiet_on_card())
                .child(words::say(&item.group).into_owned());
            rows.push(match dropped {
                true => heading
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::NORMAL)
                            .child(counts[ix].to_string()),
                    )
                    .into_any_element(),
                // A group's head as Design's ⌘K has it, 28 high (`ui.css` `.cmdk .om-h`).
                false => heading
                    .h(px(artoo_ui_kit::height::ROW))
                    .flex()
                    .items_center()
                    .into_any_element(),
            });
        }
        let selected = ix == at;
        if selected {
            picked = Some(rows.len());
        }
        let (run, aside) = (host.clone(), host.clone());
        let (number, title) = request_number(&item.label);
        // A file read before, at its line: the line fainter after its name (Design's `.pz-ln`, round 91 D1).
        let (title, line) = match item.icon.is_some() && !item.file {
            true => file_line(title),
            false => (title, None),
        };
        // What it does after its name (a plugin's): the name bold, its words in the text's face (Design round 91, C1).
        let about = item.wear.about;
        rows.push(
            row(("palette-item", ix), selected)
                .when(!item.wear.tip.is_empty(), |s| s.tip(item.wear.tip.clone()))
                .h(px(if dropped { 22. } else { 40. }))
                .when(dropped, |s| s.px(px(6.)).gap(px(8.)).text_size(px(13.)))
                // Over the window, Design's large rows (`ui.css` `.om-i.lg`): 40 high, 10 in and apart, rounder.
                .when(!dropped, |s| {
                    s.px(px(10.))
                        .gap(px(10.))
                        .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
                })
                .children(item.swatch.map(|c| controls::swatch(c, true)))
                .children(item.icon.map(|p| icons::file_icon(&p, 16.)))
                .children(
                    (item.wear.mark.clone())
                        .map(|(mark, hue)| artoo_ui_kit::monogram::monogram(&mark, hue, 18.)),
                )
                .children(
                    (item.glyph)
                        .filter(|_| item.wear.mark.is_none())
                        .map(|name| icons::icon(name).size(px(16.)).text_color(theme::muted())),
                )
                // A request's number, its first word, in bold before its title (Design round 91, D2).
                .children(number.map(|n| {
                    div()
                        .flex_none()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(n.to_owned())
                }))
                .child(
                    hover::cut_with(
                        "label",
                        keys::text(title).into_owned(),
                        controls::words_marked(keys::text(title).into_owned(), words),
                    )
                    // A face is drawn in itself (#24).
                    .when_some(item.face, |s, face| s.font_family(face))
                    .when(!item.file && !about, |s| s.flex_1())
                    .when(item.file || about, |s| s.flex_none().max_w(px(320.)))
                    .when(about, |s| s.font_weight(gpui::FontWeight::SEMIBOLD))
                    .when(line.is_some(), |s| s.flex_initial().min_w_0()),
                )
                .children(line.map(|line| {
                    // Right after the name (the row's gap taken back), the room up to the detail its own.
                    div()
                        .flex_none()
                        .flex_grow(1.)
                        .ml(px(-10.))
                        .text_color(theme::faint())
                        .child(line.to_owned())
                }))
                .child(
                    // A file's folder gives way first, cut in its middle so its last folders stay, in the code's font
                    // (Design round 93, A3); a command's key never does.
                    if item.file {
                        hover::name("detail", item.detail)
                            .flex_1()
                            .font_family(theme::code_font())
                            .text_size(px(12.))
                    } else if about {
                        hover::cut("detail", item.detail).flex_1()
                    } else {
                        div()
                            .id("detail")
                            .flex_none()
                            .text_size(px(11.))
                            .when(item.wear.code, |s| s.font_family(theme::code_font()))
                            .child(item.detail)
                    }
                    .text_color(theme::muted()),
                )
                // Who wrote it, their face (Design's `av(…, 'sm')`: 20 round).
                .children(
                    (!item.wear.author.is_empty())
                        .then(|| artoo_ui_kit::discussion::avatar(&item.wear.author, false, 20.)),
                )
                .children((!item.wear.value.is_empty()).then(|| {
                    div()
                        .id(("palette-value", ix))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(item.wear.value.clone())
                }))
                // Its state as a glyph, its number beside it, its sentence the tooltip (a theme's light, contrast).
                .children(item.badge.map(|b| {
                    div()
                        .id(("palette-badge", ix))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .text_size(px(11.))
                        .text_color(theme::muted())
                        .child(
                            icons::icon(b.glyph)
                                .size(px(13.))
                                .text_color(theme::muted()),
                        )
                        .children(b.number.map(|n| n.to_string()))
                        .children(b.text)
                        .tip(b.tip)
                }))
                // Its dots at the end: drafts, news (#194).
                .children(
                    item.dots
                        .iter()
                        .enumerate()
                        .map(|(k, &d)| dot(ix * 2 + k, d)),
                )
                // Its icon button while it is picked: a theme's Edit (#204).
                .children((item.aside.filter(|_| selected)).map(|(glyph, tip)| {
                    div()
                        .id(("palette-aside", ix))
                        .flex_none()
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(theme::muted())
                        .cursor_pointer()
                        .hover(|s| s.text_color(theme::text()))
                        .child(icons::icon(glyph).size(px(13.)).text_color(theme::muted()))
                        .tip(tip)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            aside.aside(ix, window, cx)
                        })
                }))
                // No key on the resting screen (Design round 76, A1); while ⌘ is held, its glyphs plain and faint
                // as a menu's (round 91, D1).
                .children((!item.key.is_empty() && keys::showing()).then(|| {
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child(keys::text(&capital(&item.key)).into_owned())
                }))
                // The one in force, checked (#204).
                .children(ticks.then(|| {
                    div()
                        .flex_none()
                        .w(px(14.))
                        .flex()
                        .justify_center()
                        .children(item.checked.then(|| {
                            icons::icon("check")
                                .size(px(12.))
                                .text_color(theme::accent_text())
                        }))
                }))
                .on_click(move |_, window, cx| run.run(ix, window, cx))
                .into_any_element(),
        );
    }
    (rows, picked)
}

/// The window, over everything; or a list dropped from its button (`PaletteView::under`).
fn palette(view: PaletteView, host: Rc<dyn PaletteHost>) -> AnyElement {
    let dropped = view.under.is_some();
    // What ↵ does on the row picked, as the foot says it.
    let verb = (view.rows.get(view.at))
        .map(|r| r.wear.verb)
        .filter(|v| !v.is_empty())
        .unwrap_or("open");
    let words: Vec<String> = view.query.split_whitespace().map(str::to_owned).collect();
    // A list whose rows are tried on the window as the keys move over them (the themes): the window stays undimmed.
    let tried = view.rows.iter().any(|r| r.swatch.is_some());
    let (rows, picked) = rows(view.rows, view.at, dropped, &words, &host);
    let (scroll, follow) = view.scroll;
    if follow && let Some(picked) = picked {
        scroll.scroll_to_item(picked);
    }
    let empty = rows.is_empty().then(|| {
        div()
            .px(px(14.))
            .py(px(12.))
            .text_color(theme::muted())
            .child(view.empty)
    });
    let close = host.clone();
    let backdrop = div()
        .id("palette-backdrop")
        .absolute()
        .size_full()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            close.close(window, cx)
        });
    if let Some((under, room)) = view.under {
        // Dropped from its button, as wide as the design's 320 (#204): the field boxed, its keys at its right.
        let field = div()
            .flex_none()
            .h(px(32.))
            .m(px(4.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(theme::focus())
            .bg(theme::base())
            .child(
                icons::icon("search")
                    .size(px(13.))
                    .text_color(theme::faint()),
            )
            .child(view.field)
            .children(view.hint.map(|(hint, tip)| {
                div()
                    .id("palette-hint")
                    .flex_none()
                    .flex()
                    .gap(px(10.))
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .children(hint.split("  ").map(|key| div().child(key)))
                    .tip(tip)
            }));
        let list = div()
            .occlude()
            .w(px(320.))
            .max_h(room)
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(theme::float_ring())
            .bg(theme::floating())
            .shadow_lg()
            .overflow_hidden()
            .child(field)
            .child(
                div()
                    .id("palette-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .px(px(4.))
                    .pb(px(4.))
                    .children(rows)
                    .children(empty),
            );
        return backdrop
            .child(deferred(
                // Its right edge under the button's, inside the page's column.
                anchored()
                    .anchor(gpui::Anchor::TopRight)
                    .position(point(under.right(), under.bottom() + px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(motion::appear(
                        list,
                        "palette-dropping",
                        motion::FAST,
                        |list, v| list.opacity(v),
                    )),
            ))
            .into_any_element();
    }
    // Over the window: the window dimmed under it, the dialog 96 from the top (Design round 91, D1: `.cmdk`).
    backdrop
        .when(!tried, |s| s.bg(theme::scrim()))
        .flex()
        .justify_center()
        .items_start()
        .pt(px(96.))
        // It fades in as it grows from 98 % (#56, 6).
        .child(motion::appear(
            div()
                .occlude()
                .flex()
                .flex_col()
                .rounded(px(ISLAND_RADIUS))
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::floating())
                .shadow_lg()
                .overflow_hidden()
                .relative()
                .child(
                    gpui::canvas(|b, _, _| AT.set(Some(b)), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .children(view.title.map(island_label))
                // The field on top, as Design's ⌘K (round 91, D1), its scope tabs under it (the owner, 2026-12-13).
                .child(
                    div()
                        .h(px(52.))
                        .px(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(artoo_ui_kit::tokens::FONT_SIZE_LEAD))
                        // The search's glyph before its words, as the design draws ⌘K (the owner, 2026-11-26).
                        .when(!view.actions, |d| {
                            d.child(
                                icons::icon("search")
                                    .size(px(16.))
                                    .text_color(theme::faint()),
                            )
                        })
                        .children(view.actions.then(|| {
                            div()
                                .flex_none()
                                .px(px(8.))
                                .h(px(22.))
                                .flex()
                                .items_center()
                                .rounded(px(ROW_RADIUS))
                                .bg(theme::info_bg())
                                .text_size(px(12.))
                                .text_color(theme::accent_text())
                                .child("> Actions")
                        }))
                        .child(view.field),
                )
                .child(match view.tabs {
                    Some(tabs) => scopes(tabs, view.tabs_scroll, host.clone()),
                    None => div()
                        .h(px(1.))
                        .bg(theme::island_border())
                        .into_any_element(),
                })
                .child(
                    div()
                        .id("palette-list")
                        .max_h(px(480.))
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .pb(px(6.))
                        .px(px(6.))
                        .children(rows)
                        .children(empty),
                )
                .child(foot(view.foot, verb)),
            "palette-coming",
            motion::FAST,
            |panel, v| panel.w(px(motion::mix(627., 640., v))).opacity(v),
        ))
        .into_any_element()
}

/// The tabs of search everywhere: names, and what each found in a badge; one that found
/// nothing fades. Past the window's width they scroll sideways (task management T8), the tab come to in sight,
/// an edge with tabs beyond it fading out.
fn scopes(
    tabs: Vec<Tab>,
    (scroll, to_tab): (gpui::ScrollHandle, bool),
    host: Rc<dyn PaletteHost>,
) -> AnyElement {
    if to_tab && let Some(on) = tabs.iter().position(|t| t.lit) {
        scroll.scroll_to_item(on);
    }
    // As last drawn: what lies beyond each edge.
    let (at, most) = (scroll.offset().x, scroll.max_offset().x);
    let (before, after) = (at < px(-1.), at > -most + px(1.));
    // The window's own colour, solid at the edge and gone 40 px in, in one gradient (the owner, 2026-12-22: the panel's
    // darker colour in ten steps matched nothing on the window's ground).
    let fade = |left: bool| {
        use gpui::{linear_color_stop as stop, linear_gradient};
        let ground = theme::floating();
        let gone = gpui::Rgba { a: 0., ..ground };
        div()
            .absolute()
            .top_0()
            .bottom(px(1.))
            .w(px(40.))
            .when(left, |d| d.left_0())
            .when(!left, |d| d.right_0())
            .bg(linear_gradient(
                if left { 90. } else { 270. },
                stop(ground, 0.),
                stop(gone, 1.),
            ))
    };
    let row = div()
        .id("search-scopes")
        .flex()
        .gap(px(2.))
        .px(px(10.))
        .overflow_x_scroll()
        .track_scroll(&scroll)
        .children(tabs.into_iter().enumerate().map(|(i, tab)| {
            let (count, lit) = (tab.count.filter(|n| *n > 0), tab.lit);
            let none = tab.count == Some(0);
            let pick = host.clone();
            let tab = div()
                .id(("search-scope", i))
                .flex_none()
                .flex()
                .items_center()
                .whitespace_nowrap()
                .gap(px(6.))
                .px(px(10.))
                .pt(px(6.))
                .pb(px(8.))
                .border_b_2()
                .text_size(px(13.))
                .text_color(if lit { theme::text() } else { theme::muted() })
                .when(lit, |s| s.font_weight(gpui::FontWeight::SEMIBOLD))
                .when(none && !lit, |s| s.opacity(0.6))
                .cursor_pointer()
                .child(words::say(tab.label).into_owned())
                .children(count.map(|n| {
                    div()
                        .min_w(px(18.))
                        .px(px(5.))
                        .rounded_full()
                        .flex()
                        .justify_center()
                        .text_size(px(11.))
                        .bg(if lit {
                            theme::info_bg()
                        } else {
                            theme::hover()
                        })
                        .text_color(if lit { theme::accent() } else { theme::faint() })
                        .child(n.to_string())
                }))
                .on_click(move |_, window, cx| pick.scope(i, window, cx));
            // The underline goes from the tab left to the tab come to (#56, 6).
            motion::toward(
                tab,
                ("search-scope-line", i),
                lit,
                false,
                motion::FAST,
                |tab, v| {
                    tab.border_color(gpui::Rgba {
                        a: v,
                        ..theme::accent()
                    })
                },
            )
        }));
    div()
        .relative()
        .border_b_1()
        .border_color(theme::island_border())
        .child(row)
        .children(before.then(|| fade(true)))
        .children(after.then(|| fade(false)))
        .into_any_element()
}

/// A file's label split at its line (`Money.kt:23` → `Money.kt`, `:23`); any other, whole.
fn file_line(label: &str) -> (&str, Option<&str>) {
    match label.rfind(':') {
        Some(at) if at + 1 < label.len() && label[at + 1..].bytes().all(|b| b.is_ascii_digit()) => {
            (&label[..at], Some(&label[at..]))
        }
        _ => (label, None),
    }
}

/// A request's label split at its number (`!398 Refactor…` → `!398`, `Refactor…`); any other, whole.
fn request_number(label: &str) -> (Option<&str>, &str) {
    match label.split_once(' ') {
        Some((n, rest))
            if n.len() > 1 && n.starts_with('!') && n[1..].bytes().all(|b| b.is_ascii_digit()) =>
        {
            (Some(n), rest)
        }
        _ => (None, label),
    }
}

/// A key's letter in capitals, as The Design writes keys (`⇧⌘C`, `A`): the keymap writes it small (`⇧⌘c`); a word
/// (`esc`) or a sign (`⌘[`) stays.
fn capital(key: &str) -> String {
    let letter_at = key.char_indices().find(|(_, c)| !"⌃⌥⇧⌘".contains(*c));
    match letter_at {
        Some((at, c)) if c.is_ascii_lowercase() && at + 1 == key.len() => {
            format!("{}{}", &key[..at], c.to_ascii_uppercase())
        }
        _ => key.to_owned(),
    }
}

/// The foot, The Design's `.pz-foot` (round 91, D1 and D2): each key after its words, in a cap — open first, the tab
/// on with its key and how to move (a search), close at the far end. A list without tabs says open and close.
fn foot(on: Option<String>, verb: &str) -> AnyElement {
    // Only while ⌘ is held (the owner, 2026-11-26: no keyboard hints in sight): the list ends at its last row.
    if !keys::showing() {
        return div().into_any_element();
    }
    let bare = on.as_ref().is_some_and(|o| !o.contains(" · "));
    let hint = |say: &str, key: &str| {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(say.to_owned())
            .children((!key.is_empty()).then(|| keys::caps_shown(key, keys::On::Plain)))
    };
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .h(px(36.))
        .px(px(14.))
        .border_t_1()
        .border_color(theme::island_border())
        .text_size(px(artoo_ui_kit::tokens::FONT_SIZE_SMALL))
        .text_color(theme::muted())
        .child(hint(verb, "↵"))
        .children(on.map(|on| {
            let (label, key) = on.split_once(" · ").unwrap_or((on.as_str(), ""));
            // A tab with a key of its own says it first and can run an action (`>`); one without is a place
            // ⇥ moves through and ⇧⇥ back from.
            let keyed = !key.is_empty();
            let mut hints = div().flex().items_center().gap(px(14.));
            if keyed {
                hints = hints.child(hint(label, key));
            }
            hints = hints.child(hint("next tab", "⇥"));
            match keyed {
                true => hints.child(hint("actions", ">")),
                false => hints.child(hint("back", "⇧⇥")),
            }
        }))
        .child(div().flex_1())
        .child(match bare {
            true => hint("", "esc"),
            false => hint("close", "esc"),
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::request_number;

    #[test]
    fn a_files_label_gives_its_line_and_any_other_stays_whole() {
        use super::file_line;
        assert_eq!(file_line("Money.kt:23"), ("Money.kt", Some(":23")));
        assert_eq!(file_line("Money.kt"), ("Money.kt", None));
        assert_eq!(file_line("a:b"), ("a:b", None));
    }

    #[test]
    fn a_keys_letter_is_written_in_capitals_and_a_word_or_a_sign_stays() {
        use super::capital;
        assert_eq!(capital("a"), "A");
        assert_eq!(capital("⌥⇧⌘c"), "⌥⇧⌘C");
        assert_eq!(capital("⇧⌘↵"), "⇧⌘↵");
        assert_eq!(capital("esc"), "esc");
        assert_eq!(capital("⌘["), "⌘[");
    }

    #[test]
    fn a_request_label_gives_its_number_and_any_other_stays_whole() {
        assert_eq!(
            request_number("!398 Refactor the login"),
            (Some("!398"), "Refactor the login")
        );
        assert_eq!(request_number("main"), (None, "main"));
        assert_eq!(request_number("! not a number"), (None, "! not a number"));
        assert_eq!(request_number("!x9 Title"), (None, "!x9 Title"));
    }
}
