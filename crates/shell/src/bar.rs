//! The two headers drawn (Design round 66, A1): the path, where you are, in the window's header — ending in the item's
//! id, each part above it a way up, no ‹ before it (two fingers and ⌘[ go back) — and the page's
//! own 44 px header over the page, its view switch and its actions. What the path is and what a click does are the tab's (`artoo_shell_api::bar`, its contract).

use artoo_shell_api::bar::{BarAction, BarHost, BarPath, BarRenderer, BarRoom, PageBar};
use artoo_ui_kit::hover::{self, Hover, Tip};
use artoo_ui_kit::{ROW_RADIUS, icons, island, px, theme, words};
use gpui::{
    AnyElement, ClickEvent, MouseButton, MouseDownEvent, SharedString, canvas, div, prelude::*,
};
use std::rc::Rc;

/// `⋯`'s width, and the gap between actions.
const MORE: f32 = 28.;
const ACTIONS_GAP: f32 = 8.;

/// Whether `actions` are drawn short, and which fold into `⋯`, by the widths the bar was last drawn at: labels
/// shorten first (#187), then they fold by their `order`, the last first among the same (#186, #188), until what
/// stays fits beside the view. Nothing shortens or folds before the bar was measured.
fn folded(actions: &[BarAction], room: &BarRoom) -> (bool, Vec<bool>) {
    let mut folded = vec![false; actions.len()];
    let width = room.width.get();
    if width <= 0. {
        return (false, folded);
    }
    let (widths, shorts) = (room.actions.borrow(), room.shorts.borrow());
    let unknown = f32::from(px(100.));
    // The island's padding (8 + 8) and its gaps around the view, the spacer and the actions.
    let room_left = width - f32::from(px(28. + 10. * 2.)) - room.view.get();
    // A short form not measured yet is taken as wide as the whole.
    let wide = |a: &BarAction, short: bool| {
        let whole = widths.get(a.id).copied().unwrap_or(unknown);
        match (short, &a.short) {
            (true, Some(_)) => shorts.get(a.id).copied().unwrap_or(whole),
            _ => whole,
        }
    };
    let need = |short: bool, folded: &[bool]| {
        let kept: Vec<f32> = (0..actions.len())
            .filter(|&ix| !folded[ix])
            .map(|ix| wide(&actions[ix], short))
            .collect();
        let gaps = f32::from(px(ACTIONS_GAP)) * kept.len().saturating_sub(1) as f32;
        let more = if folded.contains(&true) {
            f32::from(px(MORE + ACTIONS_GAP))
        } else {
            0.
        };
        kept.iter().sum::<f32>() + gaps + more
    };
    if need(false, &folded) <= room_left {
        return (false, folded);
    }
    for at in fold_sequence(actions) {
        if need(true, &folded) <= room_left {
            break;
        }
        folded[at] = true;
    }
    (true, folded)
}

/// The actions that can fold, in the order they do: by their `order`, the last first among the same.
fn fold_sequence(actions: &[BarAction]) -> Vec<usize> {
    let mut sequence: Vec<usize> = (0..actions.len())
        .filter(|&ix| actions[ix].fold.is_some())
        .collect();
    sequence.sort_by_key(|&ix| (actions[ix].order, std::cmp::Reverse(ix)));
    sequence
}

/// A canvas over its parent that keeps the parent's width in `keep`, which says whether it changed: the bar is drawn
/// again on the next frame then (a refresh while drawing is dropped), as what folds was decided by the width before.
/// It draws nothing and takes no pointer.
fn measure(keep: impl Fn(f32) -> bool + 'static) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if keep(f32::from(bounds.size.width)) {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The path's separator, The Design's `.cs`: a 12 px chevron in the crumbs' ink, 4 px either side.
const SEP: f32 = 12.;
const SEP_GAP: f32 = 4.;

fn sep() -> impl IntoElement {
    icons::icon("chevron-right")
        .size(px(SEP))
        .flex_none()
        .text_color(theme::muted())
}

/// A crumb's words, to measure.
struct Sized {
    text: String,
    mono: bool,
}

/// A canvas over the path that sets whether its count gives way (`BarRoom::count_gone`), before the title is cut: when
/// the path, the title and the count have no room (`BarRoom::avail`, as last drawn). The bar is drawn again on the
/// next frame when it changed. It draws nothing and takes no pointer.
fn fit(
    room: Rc<BarRoom>,
    crumbs: Vec<Sized>,
    title: String,
    count: Option<String>,
) -> impl IntoElement {
    canvas(
        move |_, window, _| {
            let avail = room.avail.get();
            if count.is_none() || avail <= 0. {
                return;
            }
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let width = |text: &str, mono: bool, bold: bool, size: gpui::Pixels| -> f32 {
                let line = SharedString::from(text.to_owned());
                let mut run = style.to_run(line.len());
                if mono {
                    run.font.family = theme::code_font();
                }
                if bold {
                    run.font.weight = gpui::FontWeight::MEDIUM;
                }
                f32::from(
                    window
                        .text_system()
                        .shape_line(line, size, &[run], None)
                        .width,
                )
            };
            // Each crumb: its words, the gap, `›`, and the path's gap after it.
            let sep = SEP + 2. * SEP_GAP;
            let own = |c: &Sized| width(&c.text, c.mono, false, size) + sep;
            let count_width = (count.as_ref())
                .map_or(0., |count| 10. + width(count, false, false, gpui::px(12.)));
            let need = width(&title, false, true, size)
                + count_width
                + crumbs.iter().map(own).sum::<f32>();
            let gone = count_width > 0. && need > avail + 0.5;
            if room.count_gone.replace(gone) != gone {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The bar's renderer, installed by `install`.
pub(crate) struct Renderer;

impl BarRenderer for Renderer {
    fn render(&self, bar: PageBar, host: Rc<dyn BarHost>) -> AnyElement {
        page_bar(bar, host)
    }

    fn path(&self, path: BarPath, host: Rc<dyn BarHost>) -> AnyElement {
        page_path(path, host)
    }
}

/// The path, in the window's header: it takes the room it is given there, its words cut to it.
fn page_path(bar: BarPath, host: Rc<dyn BarHost>) -> AnyElement {
    let count_gone = bar.room.count_gone.get();
    let sized: Vec<Sized> = bar
        .crumbs
        .iter()
        .map(|c| Sized {
            text: words::say(&c.label).into_owned(),
            mono: c.mono,
        })
        .collect();
    let fit_room = bar.room.clone();
    let fit = fit(fit_room, sized, bar.title_text.clone(), bar.count.clone());
    let crumbs = bar.crumbs.into_iter().enumerate().map(|(n, crumb)| {
        let (link, menu) = (host.clone(), host.clone());
        // A crumb too long for the bar is cut, a branch or a path in its middle, never clipped (#184).
        let label = words::say(&crumb.label).into_owned();
        let label = hover::name(SharedString::from(format!("crumb-label-{n}")), label);
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(SEP_GAP))
            .child(
                div()
                    .id(SharedString::from(format!("crumb-{n}")))
                    .relative()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .when(crumb.mono, |s| s.font_family(theme::code_font()))
                    .child(label)
                    .when(crumb.link, |s| {
                        s.cursor_pointer()
                            .hover(|s| s.text_color(theme::accent_text()))
                            .on_click(move |_: &ClickEvent, window, cx| link.up_to(n, window, cx))
                            // A request's crumb: its menu; the host leaves any other.
                            .on_mouse_down(
                                MouseButton::Right,
                                move |e: &MouseDownEvent, window, cx| {
                                    menu.crumb_menu(n, e.position, window, cx)
                                },
                            )
                    }),
            )
            .child(sep())
    });
    let room = bar.room.clone();
    // clip: the header's room; its crumbs are cut with an ellipsis (#184), so nothing reaches
    // its edge.
    div()
        .id("page-path")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap(px(SEP_GAP))
        .overflow_hidden()
        .whitespace_nowrap()
        // A pinned page of another project shown where you are: its project, mark and name, starts the path.
        .children(bar.mark.map(|(mark, tip)| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(SEP_GAP))
                .text_color(theme::muted())
                .child(div().id("bar-mark").child(mark).tip(tip))
                .child(sep())
        }))
        .children(bar.project.map(|project| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(SEP_GAP))
                .text_color(theme::muted())
                .child(project)
                .child(sep())
        }))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(SEP_GAP))
                .overflow_hidden()
                .text_color(theme::muted())
                // The room it has: the count is fitted to it.
                .child(measure(move |w| room.avail.replace(w) != w))
                .child(fit)
                .children(crumbs)
                .child(bar.title)
                .children(bar.count.filter(|_| !count_gone).map(|n| {
                    div()
                        .flex_none()
                        .ml(px(4.))
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(n)
                })),
        )
        .into_any_element()
}

/// The page's own header: its tabs at the start, its actions at the end, what has no room folding into `⋯`.
fn page_bar(bar: PageBar, host: Rc<dyn BarHost>) -> AnyElement {
    let more = host;
    // What the bar has no room for folds into ⋯, the last first, never clipped (#186).
    let room = bar.room.clone();
    if bar.view.is_none() {
        room.view.set(0.);
    }
    let actions = bar.actions;
    let (short, folds) = folded(&actions, &room);
    // `⋯` lists what folded in the order it folds.
    let sequence = fold_sequence(&actions);
    let (mut items, mut shown, mut folded) = (Vec::new(), Vec::new(), Vec::new());
    for (ix, (action, fold)) in actions.into_iter().zip(folds).enumerate() {
        let id = action.id;
        let drawn = |element: AnyElement, short: bool| {
            let keep = room.clone();
            div()
                .relative()
                .flex_none()
                .child(element)
                .child(measure(move |w| {
                    let widths = if short { &keep.shorts } else { &keep.actions };
                    widths.borrow_mut().insert(id, w) != Some(w)
                }))
        };
        let whole = drawn(action.element, false);
        let narrow = action.short.map(|element| drawn(element, true));
        match (fold, action.fold) {
            // Still measured, out of sight, so it comes back when its width fits — narrow, an icon.
            (true, Some(item)) => {
                items.push((sequence.iter().position(|&at| at == ix), item));
                folded.push(whole);
                folded.extend(narrow);
            }
            // The form not shown measured out of sight too: the whole comes back when it fits.
            (_, _) => match narrow {
                Some(narrow) if short => {
                    shown.push(narrow);
                    folded.push(whole);
                }
                Some(narrow) => {
                    shown.push(whole);
                    folded.push(narrow);
                }
                None => shown.push(whole),
            },
        }
    }
    items.sort_by_key(|(at, _)| *at);
    let items: Vec<_> = items.into_iter().map(|(_, item)| item).collect();
    let shows_more = !items.is_empty() || bar.more_shown;
    let groups: Vec<_> = [items, bar.more]
        .into_iter()
        .filter(|g| !g.is_empty())
        .collect();
    more.holds(&groups);
    let more_button = shows_more.then(|| {
        // Where it stands, so its menu hangs under it, its right edge on the button's (The Design's 199).
        let placed: Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>> = Rc::default();
        let place = placed.clone();
        div()
            .id("bar-more")
            .relative()
            .flex_none()
            .size(px(MORE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ROW_RADIUS))
            // A ghost button, The Design's `.btn.ico.gh`: no frame until the pointer is on it.
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            // As the bar's other icon buttons (`bar_icon`): an svg takes no colour from its parent.
            .child(
                icons::icon("ellipsis")
                    .size(px(16.))
                    .text_color(theme::muted()),
            )
            .tooltip_show_delay(hover::LONG)
            .tooltip(|_, cx| cx.new(|_| Tip("More actions")).into())
            .child(
                canvas(move |bounds, _, _| place.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            // Its bottom right corner, 4 under it: the host opens the menu leftward from there.
            .on_click(move |e: &ClickEvent, window, cx| {
                let at = placed.get().map_or(e.position(), |b| {
                    gpui::point(b.right(), b.bottom() + px(4.))
                });
                more.menu(at, groups.clone(), window, cx)
            })
    });
    let (whole, view) = (room.clone(), room.clone());
    // clip: the bar's edge; its actions fold into ⋯ (#186), so nothing reaches it.
    let island = island()
        .relative()
        .overflow_hidden()
        .flex_none()
        .flex_row()
        // 44 with the rule under it, as Design's.
        .h(px(43.))
        .items_center()
        .gap(px(10.))
        .pl(px(if bar.list { 16. } else { 14. }))
        .pr(px(12.))
        .whitespace_nowrap()
        .children(bar.view.map(|v| {
            div()
                .relative()
                .flex_none()
                .child(v)
                .child(measure(move |w| view.view.replace(w) != w))
        }))
        .child(div().flex_1().min_w_0())
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(ACTIONS_GAP))
                // Being set: a ring of the accent 2 px around them, its glow beyond (Design's `.acts.editing`).
                // The glow a band outside it, not a shadow: gpui fills a shadow under the box, and the accent showed
                // through between the buttons with corners of its own (the owner, 2026-12-19).
                .when(bar.editing, |s| {
                    s.relative()
                        .m(px(-2.))
                        .p(px(1.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme::tint(theme::T::Accent, 75))
                        .child(
                            div()
                                .absolute()
                                .top(px(-4.))
                                .left(px(-4.))
                                .right(px(-4.))
                                .bottom(px(-4.))
                                .rounded(px(12.))
                                .border_4()
                                .border_color(theme::tint(theme::T::Accent, 18)),
                        )
                })
                .children(shown)
                .children(more_button),
        )
        .child(measure(move |w| whole.width.replace(w) != w))
        // The folded actions and the forms not shown, measured: nothing shows of them and they take no pointer,
        // clipped to nothing; apart by their own id, the same action's two forms never meet.
        .child(
            div()
                .id("bar-measured")
                .absolute()
                .top_0()
                .left_0()
                .size_0()
                .overflow_hidden()
                .flex()
                .children(folded),
        )
        // No public edge along a request's top: Design's Linear pages have none.
        .children(bar.hairline);
    island.into_any_element()
}
