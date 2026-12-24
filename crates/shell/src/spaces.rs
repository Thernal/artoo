//! The menu on the left drawn (#70): the four spaces of the shell — Inbox, Code, Branches and Merge requests — with
//! what waits in each, and what is open under each; a space the project cannot have is greyed, with the line that says
//! what it needs. In Menu mode the spaces nest under the active project's row (X13); folded, the menu is icons (D2).
//! What is open, what waits and what a click does are the tab's (the contract `artoo_shell_api::spaces`).

use crate::rail::project_hue;
use artoo_shell_api::spaces::{
    DropAt, Drops, Head, Open, Places, Space, SpaceRow, SpacesHost, SpacesMenu, SpacesRenderer,
};
use artoo_ui_kit::controls::DragLabel;
use artoo_ui_kit::hover::{self, CutInTip, Hover, Tip, TipOwned, TipTwo};
use artoo_ui_kit::monogram::{initials, monogram};
use artoo_ui_kit::motion::{self};
use artoo_ui_kit::{ROW_RADIUS, icons, px, theme, words};
use gpui::{
    AnimationExt as _, AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent,
    Render, SharedString, Window, canvas, div, point, prelude::*,
};
use std::rc::Rc;

/// The menu's width folded to icons; open, it is the reader's, its edge dragged (#186). The window keeps `gap()` (8)
/// before it, so the page starts at 52 folded, as The Design's.
const ICONS: f32 = 44.;
/// The menu's padding at its start, after the window's 8: The Design's rows start 10 from the window's edge.
const EDGE: f32 = 2.;
/// Its padding at the end: The Design's rows end 8 before the page.
const EDGE_END: f32 = 8.;
/// A folded row's width, The Design's 32: its glyph centred in it, folded and open.
const FOLDED_ROW: f32 = 32.;
/// A row's height and the gap under it, folded and open: The Design's open pitch, 29 (28 + 1), so ⌘B moves no row up or
/// down (the owner, 2026-12-22: the folded gap open too) and the peek is as tight as The Design's.
const ROW_H: f32 = 28.;
const ROW_GAP: f32 = 1.;
/// A folded row's glyph (The Design's `.ri > .icon`: 16 px); the slot an open row's sits in.
const GLYPH: f32 = 16.;
/// An open row's glyph, a place's or a page's, 10 before its words: the folded row's, so ⌘B sizes nothing again (the
/// owner, 2026-12-22; The Design's open one is 15).
const ROW_GLYPH: f32 = GLYPH;
/// A space's icon from its row's start: centred in the folded row, as far in open — ⌘B moves no icon sideways (the
/// owner, 2026-12-05: a pixel's shift was felt) —, and further under a project.
const CENTRED: f32 = (FOLDED_ROW - GLYPH) / 2.;
const INSET: f32 = CENTRED;
const NESTED: f32 = 28.;
/// What is open under a space, its tree's line, from where the space's icon starts.
const UNDER: f32 = 7.;
/// A section's title row, open.
const SECTION_H: f32 = 28.;
/// The same row folded: its rule, 8 over it and under it.
const FOLDED_RULE: f32 = 17.;
/// A place's head under Open, open; folded it takes no room.
const PLACE_HEAD: f32 = 24.;

thread_local! {
    /// Where Open's ⋯ was drawn, for its menu to open beside it.
    static MORE_AT: std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>> = const { std::cell::Cell::new(None) };
    /// The row right-clicked last and where its menu opened: lit while that menu is open (The Design's `.ni.hot`).
    static MENU_ROW: std::cell::RefCell<Option<(SharedString, gpui::Point<gpui::Pixels>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Row `row` right-clicked at `at`: its menu opens there.
fn menu_opened(row: &SharedString, at: gpui::Point<gpui::Pixels>) {
    MENU_ROW.with(|m| *m.borrow_mut() = Some((row.clone(), at)));
}

/// Whether row `row`'s menu is the one open (`menu` forgets one closed before the rows are drawn).
fn menu_open_on(row: &SharedString) -> bool {
    MENU_ROW.with(|m| m.borrow().as_ref().is_some_and(|(r, _)| r == row))
}

/// A space being dragged in the menu.
#[derive(Clone, Copy)]
pub struct DragSpace(pub Space);

/// What follows the pointer while a row is dragged: its glyph and its words, under the pointer, so the row it is over
/// shows what a drop would do.
struct Ghost(
    SharedString,
    Option<(&'static str, gpui::Rgba, f32)>,
    Option<usize>,
);

/// The Design's `.ghost` turn, `rotate(-1.5deg)`: its right end a little up.
const TILT: f32 = -1.5;

impl Render for Ghost {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The Design's `.ghost`: a row's size and type, its glyph 15 and 10 before its words, at most 250 wide, lifted
        // off the menu and turned 1.5° (td-023). gpui turns no box and no words, so the canvas draws them: the card and
        // its ring as a turned outline, the glyph turned, each letter where the turn puts it. Its shadow, 24 soft,
        // stays square.
        let size = px(13.);
        let font = gpui::Font {
            weight: FontWeight::MEDIUM,
            ..gpui::font(theme::ui_font())
        };
        let run = |len| gpui::TextRun {
            len,
            font: font.clone(),
            color: theme::text().into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let lead = self.1.map_or(0., |(_, _, side)| side + 10.);
        let shaper = window.text_system();
        let shape =
            |text: String| shaper.shape_line(text.clone().into(), size, &[run(text.len())], None);
        // A group's count after its name, 10 apart, small and quiet (`.cnt`).
        let count = self.2.map(|n| {
            let text = n.to_string();
            let run = gpui::TextRun {
                len: text.len(),
                font: gpui::font(theme::ui_font()),
                color: theme::faint().into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            shaper.shape_line(text.into(), px(12.), &[run], None)
        });
        let tail = count.as_ref().map_or(0., |c| 10. + f32::from(c.width));
        let room = px(250. - 16. - lead - tail);
        let mut line = shape(self.0.to_string());
        // Too long: cut at its end, as a row's words are.
        let chars: Vec<char> = self.0.chars().collect();
        let mut keep = chars.len();
        while line.width > room && keep > 0 {
            keep -= 1;
            line = shape(format!(
                "{}\u{2026}",
                chars[..keep].iter().collect::<String>().trim_end()
            ));
        }
        let glyph = self.1;
        div().pt(px(30.)).pl(px(24.)).child(
            div()
                .w(px(16. + lead + tail) + line.width)
                .h(px(28.))
                .rounded(px(6.))
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::Rgba {
                        r: 0.,
                        g: 0.,
                        b: 0.,
                        a: 0.5,
                    }
                    .into(),
                    offset: gpui::point(px(0.), px(10.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, cx| {
                            turned(bounds, glyph, lead, &line, count.as_ref(), window, cx)
                        },
                    )
                    .size_full(),
                ),
        )
    }
}

/// The ghost in `bounds`, turned by `TILT` round its middle: its card, its ring outside it, its glyph, its words, a
/// group's count.
fn turned(
    bounds: gpui::Bounds<gpui::Pixels>,
    glyph: Option<(&'static str, gpui::Rgba, f32)>,
    lead: f32,
    line: &gpui::ShapedLine,
    count: Option<&gpui::ShapedLine>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let angle = TILT.to_radians();
    let (sin, cos) = angle.sin_cos();
    let middle = bounds.center();
    let turn = |x: f32, y: f32| {
        let (dx, dy) = (x - f32::from(middle.x), y - f32::from(middle.y));
        point(
            middle.x + px(dx * cos - dy * sin),
            middle.y + px(dx * sin + dy * cos),
        )
    };
    // The card's outline, its corners 6 round, `grow` outside its edge.
    let outline = |grow: f32| {
        let r = 6. + grow;
        let (left, top) = (
            f32::from(bounds.left()) - grow,
            f32::from(bounds.top()) - grow,
        );
        let (right, bottom) = (
            f32::from(bounds.right()) + grow,
            f32::from(bounds.bottom()) + grow,
        );
        let corners = [
            (right - r, top + r, -90f32),
            (right - r, bottom - r, 0.),
            (left + r, bottom - r, 90.),
            (left + r, top + r, 180.),
        ];
        (corners.iter())
            .flat_map(|&(x, y, from)| {
                (0..=6).map(move |i| {
                    let a = (from + 15. * i as f32).to_radians();
                    (x + r * a.cos(), y + r * a.sin())
                })
            })
            .map(|(x, y)| turn(x, y))
            .collect::<Vec<_>>()
    };
    let mut card = gpui::PathBuilder::fill();
    card.add_polygon(&outline(0.), true);
    if let Ok(path) = card.build() {
        window.paint_path(path, theme::hover_card());
    }
    let mut ring = gpui::PathBuilder::stroke(px(1.));
    ring.add_polygon(&outline(0.5), true);
    if let Ok(path) = ring.build() {
        window.paint_path(path, theme::float_ring());
    }
    if let Some((name, hue, side)) = glyph {
        let at = gpui::Bounds::new(
            point(bounds.left() + px(8.), bounds.top() + px((28. - side) / 2.)),
            gpui::size(px(side), px(side)),
        );
        let scale = window.scale_factor();
        let matrix = gpui::TransformationMatrix::unit()
            .translate(middle.scale(scale))
            .rotate(gpui::radians(angle))
            .translate(middle.scale(-scale));
        let path = SharedString::from(format!("icons/{name}.svg"));
        window
            .paint_svg(at, path, None, matrix, hue.into(), cx)
            .ok();
    }
    // Each letter where the turn puts it, on its line's baseline, the line's middle the card's.
    let mut words = |line: &gpui::ShapedLine, x: f32, color: gpui::Hsla| {
        let baseline = f32::from(
            bounds.top() + (bounds.size.height - line.ascent - line.descent) / 2. + line.ascent,
        );
        for run in &line.runs {
            for g in &run.glyphs {
                let at = turn(
                    x + f32::from(g.position.x),
                    baseline + f32::from(g.position.y),
                );
                window
                    .paint_glyph(at, run.font_id, g.id, line.font_size, color)
                    .ok();
            }
        }
    };
    let x = f32::from(bounds.left()) + 8. + lead;
    words(line, x, theme::text().into());
    if let Some(count) = count {
        words(
            count,
            x + f32::from(line.width) + 10.,
            theme::faint().into(),
        );
    }
}

/// A page's or a group's row being dragged in the menu (#246): what the drop names, and the words that follow the
/// pointer. Where it may go the tab says (`Drops`), as it draws the menu during the drag.
#[derive(Clone)]
struct DragRow {
    key: SharedString,
    label: SharedString,
    /// A group's: how many pages it holds, after its name in the ghost.
    count: Option<usize>,
}

/// The row a drop would take in: the accent, faint, over its words.
fn tint() -> gpui::Rgba {
    gpui::Rgba {
        a: 0.16,
        ..theme::accent()
    }
}

/// A step in for each group a row stands in, three at most (Design round 48: the name stays readable).
fn indent(depth: usize) -> f32 {
    // The Design's `.lv1`, `.lv2`, `.lv3`: 14 further each.
    14. * depth.min(3) as f32
}

/// How tall a row's Before and After strips are, where a drop puts it above or below the row.
const EDGE_ZONE: f32 = 6.;

/// A row's own name among the menu's elements: what it holds (its key, else its long hover — Code's file), never its
/// place in the list, which a drop or a close shifts under the pointer (AGENTS.md: element ids; artoo-reports #23).
fn row_id(id: &str, open: &Open) -> SharedString {
    let own = if open.key.is_empty() {
        open.tip.as_str()
    } else {
        open.key.as_ref()
    };
    format!("{id}-open-{own}").into()
}

/// Row `row`'s places to drop on, over it, as the tab says (`drops`): before it and after it at its edges, onto it
/// between them, lit while the drag is over it — no words (#253). Onto is drawn round the whole row, its box rather
/// than its words (artoo-reports #30).
fn zones(
    host: &Rc<dyn SpacesHost>,
    space: Space,
    row: &SharedString,
    key: SharedString,
    drops: Drops,
) -> Vec<AnyElement> {
    let zone = |at: DropAt, takes: bool| {
        let (host, to) = (host.clone(), key.clone());
        let name: SharedString = format!("{row}-drop-{}", at as u8).into();
        div()
            .absolute()
            .left_0()
            .right_0()
            .group(name)
            .can_drop(move |dragged, _, _| {
                takes
                    && dragged
                        .downcast_ref::<DragRow>()
                        .is_some_and(|d| d.key != to)
            })
            .on_drop({
                let to = key.clone();
                move |dragged: &DragRow, window, cx| {
                    host.dropped(space, dragged.key.clone(), to.clone(), at, window, cx)
                }
            })
    };
    let line = |s: gpui::StyleRefinement| s.border_color(theme::accent_mark());
    let mut out = Vec::new();
    if drops.before {
        out.push(
            zone(DropAt::Before, true)
                .top_0()
                .h(px(EDGE_ZONE))
                .drag_over::<DragRow>(move |s, _, _, _| line(s).border_t_2())
                .into_any_element(),
        );
    }
    if drops.after {
        out.push(
            zone(DropAt::After, true)
                .bottom_0()
                .h(px(EDGE_ZONE))
                .drag_over::<DragRow>(move |s, _, _, _| line(s).border_b_2())
                .into_any_element(),
        );
    }
    if drops.onto {
        let name: SharedString = format!("{row}-drop-{}", DropAt::Onto as u8).into();
        let top = if drops.before { EDGE_ZONE } else { 0. };
        let bottom = if drops.after { EDGE_ZONE } else { 0. };
        // The ring and the tint go round the row's whole box, out over the edges' strips, while the drag is onto it:
        // drawn on the zone between them, they hugged the words.
        let ring = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(-top))
            .bottom(px(-bottom))
            // A cursor gives it the hitbox its style under a drag is read by.
            .cursor_pointer()
            .invisible()
            .rounded(px(ROW_RADIUS))
            .border_2()
            .border_color(theme::accent_mark())
            .bg(tint())
            .group_drag_over::<DragRow>(name, |s| s.visible());
        out.push(
            zone(DropAt::Onto, true)
                .top(px(top))
                .bottom(px(bottom))
                .child(ring)
                .into_any_element(),
        );
    }
    out
}

/// The row's drag: its words follow the pointer, and the tab learns which row it is (`spaces::set_dragging`).
fn drag_of(key: SharedString, label: SharedString) -> DragRow {
    DragRow {
        key,
        label,
        count: None,
    }
}

fn ghost(drag: &DragRow, cx: &mut gpui::App) -> gpui::Entity<Ghost> {
    artoo_shell_api::spaces::set_dragging(cx, drag.key.clone());
    cx.new(|_| Ghost(drag.label.clone(), key_glyph(&drag.key), drag.count))
}

/// The glyph of the row a key names, in its place's colour, as its row draws it: a request's, a branch's, a file's
/// (a pinned page's by the page it names); a group's folder.
fn key_glyph(key: &str) -> Option<(&'static str, gpui::Rgba, f32)> {
    // A group's folder, as its head draws it (the owner, 2026-12-23: a folder, not a chevron).
    if key.starts_with("group=") {
        return Some(("folder", theme::muted(), ROW_GLYPH));
    }
    // A pinned page's key holds its page's route: `pin{"project":…,"item":"requests.request{…}"}`.
    let route = key.split_once("\"item\":\"").map_or(key, |(_, item)| item);
    let (place, glyph) = match route.split_once('.')?.0 {
        "requests" => ("requests", "pull-request"),
        "branches" => ("branches", "branch"),
        "code" => ("code", "file"),
        _ => return None,
    };
    Some((glyph, space_hue(place), ROW_GLYPH))
}

/// How the menu stands while a row is drawn: folded to icons, and folding or unfolding now (`moving`; `narrowing`,
/// folding).
#[derive(Clone, Copy)]
struct Folding {
    folded: bool,
    moving: bool,
    narrowing: bool,
}

/// A group's head (#246, Design round 48): its folder (open while the group is), its name — or the field it is typed
/// in — and how many pages it holds; a click folds it, a double click renames it, a right click is its menu, a row
/// dropped on it goes in. Folded, the menu keeps its folder alone, where a page's glyph stands, as it keeps a page's:
/// no step in, no words (the owner, 2026-12-23: chevrons stacked inside each other folded).
#[allow(clippy::too_many_arguments)]
fn group_head(
    host: &Rc<dyn SpacesHost>,
    space: Space,
    id: &SharedString,
    n: usize,
    nested: bool,
    head: Head,
    open: Open,
    fold: Folding,
) -> AnyElement {
    let Folding {
        folded,
        moving,
        narrowing,
    } = fold;
    let named = !folded || moving;
    // A step in under Open, as its pages (never flat there: a group has no place in the order opened); none in Pinned
    // and Groups.
    let section = [
        artoo_shell_api::spaces::PINNED,
        artoo_shell_api::spaces::GROUPS,
    ]
    .contains(&space);
    let step = if section { 0. } else { 6. };
    let (click, menu_row) = (host.clone(), host.clone());
    let key = open.key.clone();
    let row = row_id(id, &open);
    let drag = DragRow {
        count: Some(head.count),
        ..drag_of(key.clone(), open.label.clone().into())
    };
    let drops = zones(host, space, &row, key, open.drops);
    let (hot, menu_of) = (menu_open_on(&row), row.clone());
    let open_at = CENTRED - 1. + step + indent(open.depth);
    let head_row = div()
        .id(row.clone())
        .relative()
        .flex_none()
        .h(px(28.))
        // Being dragged, faint where it stands (`.dragging`); its menu open, lit (`.hot`).
        .when(open.dragging, |s| s.opacity(0.35))
        .when(hot && !open.on, |s| s.bg(theme::hover()))
        // The Design's `.ni.grp`: its glyph where a row's glyph is (`step` further under Open, as its pages), its
        // name as a row's, no tree's line; its start set below, with the menu's fold.
        .when(nested, |s| s.ml(px(UNDER + NESTED)))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_l_1()
        .border_color(gpui::transparent_black())
        .rounded(px(ROW_RADIUS))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::body())
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
        .when(open.on, |s| {
            s.bg(theme::selected())
                .text_color(theme::text())
                .child(artoo_ui_kit::controls::rail(theme::accent(), 2., 0.).left(px(-1.)))
        })
        // Renamed in place: the whole row is the field, ringed.
        .when(open.editing.is_some(), |s| {
            s.border_1()
                .border_color(theme::accent_mark())
                .bg(gpui::transparent_black())
                .text_color(theme::text())
        })
        .child(
            icons::icon(if head.shut { "folder" } else { "folder-open" })
                .size(px(ROW_GLYPH))
                .flex_none()
                .text_color(theme::muted()),
        )
        .children(match open.editing {
            Some(field) => Some(field),
            None => named.then(|| {
                motion::toward(
                    div()
                        .flex_1()
                        .min_w_0()
                        .map(|d| match narrowing {
                            true => d.overflow_hidden().whitespace_nowrap(), // clip: the moving edge
                            false => d.cut_in_tip(),
                        })
                        .child(open.label),
                    (row.clone(), 22usize),
                    !folded,
                    moving,
                    motion::FAST,
                    |label, v| label.opacity(v),
                )
            }),
        })
        .when(named, |s| {
            s.child(motion::toward(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::quiet())
                    .child(head.count.to_string()),
                (row.clone(), 23usize),
                !folded,
                moving,
                motion::FAST,
                |count, v| count.opacity(v),
            ))
        })
        .tooltip_show_delay(hover::LONG)
        .tooltip({
            let tip: SharedString = open.tip.into();
            move |_, cx| cx.new(|_| TipOwned(tip.clone())).into()
        })
        .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
            menu_opened(&menu_of, e.position);
            menu_row.row_menu(space, n, e.position, window, cx)
        })
        .on_click(move |e: &ClickEvent, window, cx| match e.click_count() {
            1 => click.open(space, n, Default::default(), window, cx),
            2 => click.rename(space, n, window, cx),
            _ => {}
        })
        .on_drag(drag, |drag: &DragRow, _, _, cx| ghost(drag, cx))
        .children(drops);
    // Its folder under the places' folded (its border's pixel in), a step in open: it moves with the menu, as a page's.
    motion::toward(
        head_row,
        (row, 24usize),
        !folded,
        moving,
        motion::BASE,
        move |head, v| head.pl(px(motion::mix(CENTRED - 1., open_at, v))),
    )
}

/// The row on screen, `key`, in the menu: when it is not the one last brought into view, the
/// next frame scrolls the menu the least that shows it whole (#146). Drawn inside the row.
fn reveal(places: &Places, key: String) -> impl IntoElement + use<> {
    if *places.revealed.borrow() != key {
        places.revealed.replace(key);
        places.reveal.set(true);
    }
    let (scroll, reveal) = (places.scroll.clone(), places.reveal.clone());
    canvas(
        move |row, window, _| {
            if !reveal.replace(false) {
                return;
            }
            let view = scroll.bounds();
            let by = if row.top() < view.top() {
                view.top() - row.top()
            } else if row.bottom() > view.bottom() {
                view.bottom() - row.bottom()
            } else {
                return;
            };
            let (y, max) = (scroll.offset().y + by, scroll.max_offset().y);
            scroll.set_offset(point(scroll.offset().x, y.clamp(-max, gpui::px(0.))));
            window.request_animation_frame();
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A space's hue in the menu: the app's own by their colour roles, a plugin's by its name.
fn space_hue(name: &str) -> gpui::Rgba {
    match name {
        "inbox" => theme::area(theme::Area::Inbox),
        "code" => theme::area(theme::Area::Code),
        "requests" => theme::area(theme::Area::Requests),
        "branches" => theme::area(theme::Area::Branches),
        "groups" => theme::muted(),
        other => artoo_ui_kit::monogram::hue(other),
    }
}

/// The menu's renderer, installed by `install`.
pub(crate) struct Renderer;

impl SpacesRenderer for Renderer {
    fn menu(&self, menu: SpacesMenu<'_>, host: Rc<dyn SpacesHost>) -> AnyElement {
        self::menu(menu, host)
    }
}

/// The menu.
/// A space of the menu drawn: its row, what is open in it, and what its head under Open says.
struct Drawn {
    head: AnyElement,
    opens: Option<AnyElement>,
    space: artoo_shell_api::spaces::Space,
    label: &'static str,
    icon: &'static str,
    /// Its pages open, those in folded groups too.
    pages: usize,
    shut: bool,
    /// Open in the order opened: each of its pages with its place in that order (`SpacesMenu::flat`).
    flat: Vec<(usize, AnyElement)>,
}

/// Where Open's ⋯ opens its menu: beside it, its first row level with it (The Design's).
fn more_menu_at(b: gpui::Bounds<gpui::Pixels>) -> gpui::Point<gpui::Pixels> {
    point(b.right() + px(8.), b.top() - px(1.))
}

thread_local! {
    /// A group dragged over the list's end, where a drop puts it last in Groups: Groups lights (The Design's 33).
    static END_LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The menu in its sections (Design round 77): the places, each a row; Pinned after them, before Open, while it holds a
/// page; Open, what is open in each place under a head of its own — its glyph in its hue, its name, its count — which
/// folds it; Groups last, while it holds a group, lit with the line at its end while `groups_lit`. Folded to its icons,
/// the same rows where they stand, their words gone (`named` while they show or fade) and a rule in Open's title's
/// place: ⌘B moves nothing up or down (the owner, 2026-12-22: the folded and the open menu one list).
#[allow(clippy::too_many_arguments)]
fn sections(
    drawn: Vec<Drawn>,
    named: bool,
    folded: bool,
    moving: bool,
    flat: bool,
    menu_at: Option<gpui::Point<gpui::Pixels>>,
    groups_lit: bool,
    host: &Rc<dyn SpacesHost>,
) -> Vec<AnyElement> {
    let (pinned, grouped) = (
        artoo_shell_api::spaces::PINNED,
        artoo_shell_api::spaces::GROUPS,
    );
    // A section's title: its words fade as the menu folds, a rule in their place folded (The Design's rail).
    let section =
        |id: &'static str,
         title: &'static str,
         shut: Option<(bool, Rc<dyn SpacesHost>, artoo_shell_api::spaces::Space)>| {
            let words = named.then(|| {
                motion::toward(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .whitespace_nowrap()
                        .child(title)
                        .when_some(shut.as_ref(), |s, (shut, _, _)| {
                            // Its chevron while it is folded, or under the pointer.
                            s.child(
                                icons::icon(if *shut {
                                    "chevron-right"
                                } else {
                                    "chevron-down"
                                })
                                .size(px(12.))
                                .text_color(theme::faint())
                                .when(!shut, |s| s.opacity(0.).group_hover(id, |s| s.opacity(1.))),
                            )
                        }),
                    (id, 1usize),
                    !folded,
                    moving,
                    motion::FAST,
                    |words, v| words.opacity(v),
                )
            });
            let rule = (folded || moving).then(|| {
                motion::toward(
                    div()
                        .absolute()
                        .left(px(8.))
                        .w(px(FOLDED_ROW - 16.))
                        .h(px(1.))
                        // Alone in the column, it has to read: a step over the panels' own rules.
                        .bg(theme::overlay(20)),
                    (id, 2usize),
                    folded,
                    moving,
                    motion::BASE,
                    // In the middle of its row, whatever the row's height on the way.
                    |rule, v| {
                        rule.top(px((motion::mix(SECTION_H, FOLDED_RULE, v) - 1.) / 2.))
                            .opacity(v)
                    },
                )
            });
            div()
                .id(id)
                .relative()
                .flex_none()
                .pl(px(INSET))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(ROW_RADIUS))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted())
                .children(words)
                .children(rule)
                .when_some(shut.filter(|_| !folded), |s, (_, host, space)| {
                    s.cursor_pointer()
                        .group(id)
                        .hover(|s| s.text_color(theme::muted()))
                        .on_click(move |_: &ClickEvent, window, cx| host.toggle(space, window, cx))
                })
        };
    // The room over a section and its title's row, open; folded, the rule alone with as much over it as under it (the
    // owner, 2026-12-24). Both move with the menu.
    let settled = |title: gpui::Stateful<gpui::Div>, id: &'static str, over: f32| {
        motion::toward(
            title,
            (id, 3usize),
            !folded,
            moving,
            motion::BASE,
            move |title, v| {
                title
                    .h(px(motion::mix(FOLDED_RULE, SECTION_H, v)))
                    .mt(px(motion::mix(0., over, v)))
            },
        )
    };
    let boxed = |part: gpui::Div, id: &'static str| {
        motion::toward(
            part,
            (id, 4usize),
            !folded,
            moving,
            motion::BASE,
            |part, v| part.mt(px(motion::mix(0., 12., v))),
        )
    };
    let mut places = Vec::new();
    let mut pinned_part = Vec::new();
    let mut open_part = Vec::new();
    let mut groups_part = Vec::new();
    let mut flat_rows = Vec::new();
    for d in drawn {
        // Pinned and Groups are sections of the menu, their titles folding them.
        if d.space == pinned || d.space == grouped {
            let (part, id, title) = match d.space == pinned {
                true => (&mut pinned_part, "menu-section-pinned", "Pinned"),
                false => (&mut groups_part, "menu-section-groups", "Groups"),
            };
            // Each head at its box's top, the room above it the box's own (it lights on a drag): Open's 13 for both,
            // its border's pixel in (the owner, 2026-12-24: The Design's 10 more over Groups read as a hole, folded
            // worse).
            let head = section(id, title, Some((d.shut, host.clone(), d.space)));
            part.push(settled(head, id, 0.));
            part.extend(d.opens);
            continue;
        }
        places.push(d.head);
        // In the order opened: no place's head, its pages among the others (Design round 67, A2).
        if flat {
            flat_rows.extend(d.flat);
            continue;
        }
        if d.opens.is_none() && d.pages == 0 {
            continue;
        }
        let (toggle, space) = (host.clone(), d.space);
        let id = space.id();
        // The Design's `.og`: its `.ogh` with its pages right under it, 6 under the place before it (`.og + .og`).
        let first = open_part.is_empty();
        // Folded, its words go and so does its room, as The Design's folded menu has none: its pages one under another,
        // with no gap where the head was (the owner, 2026-12-22). The room grows and goes with the menu's own motion.
        let words = named.then(|| {
            motion::toward(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .whitespace_nowrap()
                    .overflow_hidden() // clip: the menu's edge, while it folds; it fits open
                    .child(
                        icons::icon(d.icon)
                            .flex_none()
                            .size(px(13.))
                            .text_color(space_hue(space.name())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(words::say(d.label).into_owned()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(d.pages.to_string()),
                    ),
                (id.clone(), 41usize),
                !folded,
                moving,
                motion::FAST,
                |words, v| words.opacity(v),
            )
        });
        let head = div()
            .id((id.clone(), 40usize))
            .flex_none()
            // The Design: the place's glyph in its colour and its name, quiet, over its pages.
            .overflow_hidden()
            .pl(px(INSET))
            .pr(px(8.))
            .flex()
            .items_center()
            .rounded(px(ROW_RADIUS))
            .text_size(px(12.))
            .text_color(theme::quiet())
            .children(words)
            .when(!folded, |s| {
                s.cursor_pointer()
                    .hover(|s| s.bg(theme::hover()).text_color(theme::muted()))
                    .tooltip_show_delay(hover::LONG)
                    .tooltip(move |_, cx| cx.new(|_| Tip("Show or hide what is open here")).into())
                    .on_click(move |_: &ClickEvent, window, cx| toggle.toggle(space, window, cx))
            });
        let head = motion::toward(
            head,
            (id.clone(), 42usize),
            !folded,
            moving,
            motion::BASE,
            // Its words show once their room is nearly there, not cut in half by it.
            |head, v| {
                head.h(px(motion::mix(0., PLACE_HEAD, v)))
                    .opacity(((v - 0.6) / 0.4).clamp(0., 1.))
            },
        );
        open_part.push(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .when(!first, |s| s.mt(px(6.)))
                .child(head)
                .children(d.opens)
                .into_any_element(),
        );
    }
    let mut out = places;
    // A page from elsewhere over Pinned lights the whole section (The Design's 17, `.pinsec.drop`): the accent faint,
    // ringed. Its own rows reordered light none.
    if !pinned_part.is_empty() {
        out.push(boxed(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .mx(px(-1.))
                .mb(px(-1.))
                .border_1()
                .border_color(gpui::transparent_black())
                .rounded(px(7.))
                .drag_over::<DragRow>(|s, drag, _, _| {
                    if drag.key.starts_with("pin{") {
                        s
                    } else {
                        s.bg(theme::tint(theme::T::Accent, 8))
                            .border_color(theme::tint(theme::T::Accent, 45))
                    }
                })
                .children(pinned_part),
            "menu-section-pinned",
        ));
    }
    if flat {
        flat_rows.sort_by_key(|(order, _)| *order);
        open_part.extend(flat_rows.into_iter().map(|(_, row)| row));
    }
    if !open_part.is_empty() {
        // Its ⋯ under the pointer: by place or in the order opened, the others closed, all closed (Design round 67,
        // A2).
        let more = host.clone();
        let its_menu = menu_at
            .is_some_and(|at| MORE_AT.with(std::cell::Cell::get).map(more_menu_at) == Some(at));
        out.push(settled(
            section("menu-section-open", "Open", None)
                .group("menu-section-open")
                .child(div().flex_1())
                .when(!folded, |s| {
                    s.child(
                        artoo_ui_kit::components::icon_button(
                            "menu-open-more",
                            "ellipsis",
                            artoo_ui_kit::components::Size::Inner,
                        )
                        // On the pointer's hover, and while its menu is open (the owner, 2026-12-19).
                        .opacity(if its_menu { 1. } else { 0. })
                        .group_hover("menu-section-open", |s| s.opacity(1.))
                        .tooltip_show_delay(hover::LONG)
                        .tooltip(|_, cx| cx.new(|_| Tip("Open pages: grouping, closing")).into())
                        .child(
                            canvas(
                                |bounds, _, _| MORE_AT.with(|a| a.set(Some(bounds))),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full(),
                        )
                        // The Design's: its menu beside it, its first row level with it.
                        .on_click(move |e: &ClickEvent, window, cx| {
                            let at = MORE_AT
                                .with(std::cell::Cell::get)
                                .map_or(e.position(), more_menu_at);
                            more.opens_menu(at, window, cx)
                        }),
                    )
                }),
            "menu-section-open",
            13.,
        ));
        out.extend(open_part);
    }
    // A group dragged to the list's end lights the whole section, the line at its end where it would go (The Design's
    // 33, `.gsec.lz-drop` and `.lz-line`).
    if !groups_part.is_empty() {
        out.push(boxed(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .mx(px(-1.))
                .mb(px(-1.))
                .border_1()
                .border_color(gpui::transparent_black())
                .rounded(px(7.))
                .children(groups_part)
                .when(groups_lit, |s| {
                    s.bg(theme::tint(theme::T::Accent, 8))
                        .border_color(theme::tint(theme::T::Accent, 45))
                        .child(
                            div()
                                .flex_none()
                                .h(px(2.))
                                .mt(px(1.))
                                .mb(px(4.))
                                .mx(px(8.))
                                .rounded(px(1.))
                                .bg(theme::accent_mark()),
                        )
                }),
            "menu-section-groups",
        ));
    }
    out
}

fn menu(menu: SpacesMenu, host: Rc<dyn SpacesHost>) -> AnyElement {
    // A row's menu closed, or another menu open: no row is lit for it.
    MENU_ROW.with(|m| {
        let mut m = m.borrow_mut();
        if m.as_ref().is_some_and(|(_, at)| Some(*at) != menu.menu_at) {
            *m = None;
        }
    });
    let folded = menu.folded;
    let (open, edge) = (menu.width, menu.edge);
    // Folding or unfolding: the names fade while the menu narrows or widens, and every row stays where it is, the
    // same row folded and open (#56, 2; the owner, 2026-12-22). `named`: the words drawn, open or on their way.
    let (moving, narrowing) = (menu.moving, menu.narrowing);
    let named = !folded || moving;
    let here = menu.here;
    let nested = !menu.projects.is_empty();
    // The sections holding the page on screen as a row of theirs (Pinned, Groups, a place's own).
    let lit_in: Vec<Space> = (menu.rows.iter())
        .filter(|r| r.opens.iter().any(|o| o.on))
        .map(|r| r.space)
        .collect();
    // The pages picked with shift, across the tabs: dragged, one of them takes the others along.
    let picked = (menu.rows.iter())
        .flat_map(|r| r.opens.iter())
        .filter(|o| o.picked)
        .count();
    // A foot's row (Plugins) is drawn as a space's, but is never dragged nor dropped on, and its scroll is not
    // the list's.
    let draw = |row: SpaceRow, foot: bool| {
        let space = row.space;
        let id = space.id();
        let label = row.label;
        let key = row.key.clone();
        let (missing, opens, shut) = (row.missing, row.opens, row.shut);
        let any = !opens.is_empty();
        let (toggle, go, moved) = (host.clone(), host.clone(), host.clone());
        let (row_drops, dropped_on, space_menu) = (row.drops, host.clone(), host.clone());
        let call = opens
            .iter()
            .filter(|_| shut)
            .find_map(|o| o.call.as_ref().map(|what| format!("{}: {what}", o.label)));
        // The space's row is marked when none of what is open under it is the page — at its
        // root, or with them folded away. Folded too: the page's own glyph under the places is lit then, not its
        // place's (The Design's 5).
        // Nor while the page is a row of Pinned or Groups (The Design's 15–20: !398 lit in Pinned, Merge requests not);
        // folded, with no such section drawn, its place stays lit.
        let within = here == Some(space);
        let elsewhere = named && lit_in.iter().any(|s| *s != space);
        let on = within && !elsewhere && ((shut && !folded) || !opens.iter().any(|o| o.on));
        let n = Some(row.waiting).filter(|&n| n > 0 && missing.is_none());
        let tip: gpui::SharedString = match missing {
            Some(line) => format!("{label} — {line}"),
            None if row.key.is_empty() => label.to_owned(),
            None => format!("{label}  {}", row.key),
        }
        .into();
        // What is open in a place is under Open now, its fold on its head there (Design round 77): no chevron here.
        let disclose = (!folded && !opens.is_empty() && foot).then(|| {
            div()
                .id((id.clone(), 5usize))
                .flex_none()
                .size(px(18.))
                .mr(px(-4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .hover(|s| s.bg(theme::hover()))
                // Folded it points right, open down (#56).
                .child(motion::toward(
                    icons::icon("chevron")
                        .size(px(13.))
                        .text_color(theme::faint()),
                    (id.clone(), 6usize),
                    !shut,
                    false,
                    motion::FAST,
                    |chevron, v| {
                        chevron.with_transformation(gpui::Transformation::rotate(gpui::radians(
                            -std::f32::consts::FRAC_PI_2 * (1. - v),
                        )))
                    },
                ))
                .tooltip_show_delay(hover::LONG)
                .tooltip(|_, cx| cx.new(|_| Tip("Show or hide what is open here")).into())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |e: &ClickEvent, window, cx| {
                    if e.click_count() < 2 {
                        toggle.toggle(space, window, cx)
                    }
                })
        });
        let line = div()
            .id(id.clone())
            .relative()
            .h(px(ROW_H))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .pr(px(8.))
            .rounded(px(ROW_RADIUS))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if within { theme::text() } else { theme::body() })
            .when(on, |s| {
                s.bg(theme::selected())
                    .when(!foot, |s| s.child(reveal(menu.places, id.to_string())))
            })
            .when(missing.is_some(), |s| s.opacity(0.5))
            .when(!row.inert, |s| {
                s.cursor_pointer()
                    .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
            })
            // ⌘ held: its key over it (#193).
            .children(
                (!row.key.is_empty())
                    .then(|| artoo_ui_kit::keys::held_cap(&row.key))
                    .flatten()
                    .map(|cap| cap.right(px(30.)).bottom(px(8.))),
            )
            .group(id.clone())
            // Each place's glyph in its colour, its pages' too (The Design: "the menu: each space in its colour");
            // the foot's (Plugins, Settings) plain.
            .child({
                let hue = (!foot).then(|| space_hue(space.name()));
                icons::icon(row.icon)
                    .size(px(GLYPH))
                    .text_color(match hue {
                        Some(hue) => hue,
                        None if within => theme::text(),
                        None => theme::muted(),
                    })
                    .when(!row.inert && hue.is_none(), |s| {
                        s.group_hover(id.clone(), |s| s.text_color(theme::text()))
                    })
            })
            .when(named, |s| {
                // The names fade in as the menu widens, and out as it narrows (#56, 2).
                // Moving, the name is clipped by the menu's edge, not cut again with `…` at every frame (the owner,
                // 2026-12-03: the fold shook).
                s.child(motion::toward(
                    div()
                        .flex_1()
                        .min_w_0()
                        .map(|d| match narrowing {
                            // Only while the menu's width moves, its edge closing over the name; else cut with `…`.
                            true => d.overflow_hidden().whitespace_nowrap(), // clip: the moving edge
                            false => d.cut_in_tip(),
                        })
                        .child(words::say(label).into_owned()),
                    (id.clone(), 1usize),
                    !folded,
                    moving,
                    motion::FAST,
                    |label, v| label.opacity(v),
                ))
                // What an agent put under it, folded away: the dot on the space (#160). Both fade with the words.
                .children(call.map(|what| {
                    motion::toward(
                        artoo_ui_kit::components::dot_in(theme::warning())
                            .id((id.clone(), 11usize))
                            .tip(what),
                        (id.clone(), 12usize),
                        !folded,
                        moving,
                        motion::FAST,
                        |dot, v| dot.opacity(v),
                    )
                }))
                // The count is the badge's once the menu folds.
                .children(n.map(|n| {
                    motion::toward(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(n.to_string()),
                        (id.clone(), 13usize),
                        !folded,
                        moving,
                        motion::FAST,
                        |count, v| count.opacity(v),
                    )
                }))
                .children(disclose)
            })
            // Folded, a badge on the icon's corner says something waits for you; it fades in
            // as the menu narrows.
            .when(folded, |s| {
                s.children(n.map(|n| {
                    let badge = div()
                        // The Design's `.rb`: a 14 px chip on the glyph's corner, white on the chip's grey.
                        .absolute()
                        .top(px(3.))
                        .left(px(CENTRED + 8.))
                        .min_w(px(14.))
                        .h(px(14.))
                        .px(px(3.))
                        .rounded_full()
                        .bg(theme::chip())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child(n.min(99).to_string());
                    motion::toward(
                        badge,
                        (id.clone(), 8usize),
                        true,
                        moving,
                        motion::FAST,
                        |badge, v| badge.opacity(v),
                    )
                }))
            })
            .tooltip_show_delay(hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
            // Dragged onto another space, it takes that place in the menu (kept). A page or a group dropped on it
            // goes to the bottom of its list, where the tab says it may (Design round 48).
            .when(!foot, |s| {
                s.drag_over::<DragSpace>(|s, _, _, _| s.bg(theme::selected()))
                    .on_drag(DragSpace(space), move |_, _, _, cx| {
                        cx.new(|_| DragLabel(words::say(label).into_owned()))
                    })
                    .on_drop(move |dragged: &DragSpace, window, cx| {
                        moved.moved(dragged.0, space, window, cx)
                    })
                    .can_drop(move |dragged, _, _| {
                        dragged.is::<DragSpace>() || (row_drops.onto && dragged.is::<DragRow>())
                    })
                    .drag_over::<DragRow>(|s, _, _, _| {
                        s.bg(tint()).border_1().border_color(theme::accent_mark())
                    })
                    .on_drop(move |dragged: &DragRow, window, cx| {
                        dropped_on.dropped_on(dragged.key.clone(), space, window, cx)
                    })
            })
            // Its menu: New group (#253).
            .when(!foot, |s| {
                s.on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
                    space_menu.space_menu(space, e.position, window, cx)
                })
            })
            // A double click folds or opens what is open under it, as its chevron does.
            .on_click(move |e: &ClickEvent, window, cx| {
                if e.click_count() == 2 && any {
                    go.toggle(space, window, cx)
                } else {
                    go.go(space, window, cx);
                    // Its key, once, after the mouse went there (#193).
                    if !key.is_empty() {
                        artoo_ui_kit::keys::teach(&words::say(label), &key, window, cx)
                    }
                }
            });
        // The icon's place: centred in the folded menu, after the indent open; it moves only
        // with the menu's own motion.
        let line = motion::toward(
            line,
            (id.clone(), 7usize),
            !folded,
            moving,
            motion::BASE,
            move |line, v| {
                let open = if nested { NESTED } else { INSET };
                line.pl(px(motion::mix(CENTRED, open, v)))
            },
        );
        let why = missing.filter(|_| !folded).map(|m| {
            div()
                .flex_none()
                .pt(px(2.))
                .pl(px(if nested { 55. } else { 37. }))
                .pr(px(8.))
                .pb(px(6.))
                .text_size(px(11.))
                .text_color(theme::faint())
                .child(words::say(m).into_owned())
        });
        // Folded, its pages stay rows where they stood, their glyphs alone (the owner, 2026-12-22).
        let shows = !shut && !opens.is_empty();
        let pages = row.pages;
        // Open in the order opened (Design round 67, A2): its pages alone, out of their groups, to be put in that
        // order among every place's.
        // Pinned and Groups keep their rows, and Groups its groups: only Open is one list.
        let section = [
            artoo_shell_api::spaces::PINNED,
            artoo_shell_api::spaces::GROUPS,
        ]
        .contains(&space);
        let flat = menu.flat && !foot && !section;
        // A page or a group a step in under its place's head in Open (`.og .ni.pg`), none in Pinned and Groups.
        let step = if flat || section { 0. } else { 6. };
        let mut flat_rows = Vec::new();
        let opens = opens
            .into_iter()
            .enumerate()
            .filter(|(_, open)| !flat || open.head.is_none())
            .map(|(n, open)| {
                if let Some(head) = open.head {
                    let fold = Folding {
                        folded,
                        moving,
                        narrowing,
                    };
                    return group_head(&host, space, &id, n, nested, head, open, fold);
                }
                let order = open.order;
                let row = row_id(&id, &open);
                let key = open.key.clone();
                let depth = if flat { 0 } else { open.depth };
                // Several picked go together (artoo-reports #30): the words under the pointer say how many.
                let label: SharedString = if open.picked && picked > 1 {
                    format!("{picked} pages").into()
                } else {
                    open.label.clone().into()
                };
                let drag = drag_of(key.clone(), label);
                let drops = (!key.is_empty()).then(|| zones(&host, space, &row, key, open.drops));
                let (on, picked, editing) = (open.on, open.picked, open.editing.is_some());
                // Its × shows while it is on screen or under the pointer, decided here and not by a hover style
                // (`Places::hovered`).
                let hovered = menu.places.hovered.clone();
                let pointed = hovered.borrow().as_ref() == Some(&row);
                // A pinned page's × takes its mark's slot under the pointer alone (Design round 49, the owner's
                // note): on screen, it shows its mark as the others do.
                let marked = open.mark.is_some();
                // On a pinned page its news is a dot on its mark's corner, not one of its own (The Design's `.pj.d-new`,
                // `.pj.d-warn`): what needs you first, else news.
                let badge = (marked && !editing)
                    .then(|| match (&open.call, open.news) {
                        (Some(_), _) => Some(theme::warning()),
                        (None, true) => Some(theme::accent()),
                        _ => None,
                    })
                    .flatten();
                // The Design draws no × at rest, the page on screen's neither: it shows under the pointer.
                let closes = pointed;
                let (pick, close, menu_row, rename) =
                    (host.clone(), host.clone(), host.clone(), host.clone());
                let dot = |color: gpui::Rgba, tip: &'static str| {
                    artoo_ui_kit::components::dot_in(color)
                        .id(SharedString::from(format!("{row}-dot-{tip}")))
                        .tooltip_show_delay(hover::LONG)
                        .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
                };
                let (hot, menu_of) = (menu_open_on(&row), row.clone());
                let drawn = div()
                    .id(row.clone())
                    // Being dragged, faint where it stands (`.dragging`); its menu open, lit (`.hot`).
                    .when(open.dragging, |s| s.opacity(0.35))
                    .when(hot && !on && !picked, |s| s.bg(theme::hover()))
                    .on_hover({
                        let row = row.clone();
                        move |&over, window, _| {
                            let mut now = hovered.borrow_mut();
                            if over && now.as_ref() != Some(&row) {
                                *now = Some(row.clone());
                            } else if !over && now.as_ref() == Some(&row) {
                                *now = None;
                            } else {
                                return;
                            }
                            drop(now);
                            window.refresh();
                        }
                    })
                    .flex_none()
                    .min_h(px(ROW_H))
                    // The Design: a page as a place's row, its glyph where the places' are; under its place's head
                    // (by space) a step in (`step`), folded under the places' (`at`, below).
                    .when(nested, |s| s.ml(px(UNDER + NESTED)))
                    .pr(px(6.))
                    .relative()
                    .flex()
                    .items_center()
                    // Its page's glyph `ROW_GLYPH`, 10 before its words (`.s-d .ni`).
                    .gap(px(10.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .rounded(px(ROW_RADIUS))
                    .when(on, |s| {
                        s.bg(theme::selected())
                            .text_color(theme::text())
                            .child(reveal(menu.places, format!("{id}:{}", open.tip)))
                    })
                    .when(!on, |s| {
                        s.text_color(theme::body())
                            .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
                    })
                    // Picked with shift, for ⌘W.
                    .when(picked && !on, |s| {
                        s.rounded_r(px(ROW_RADIUS))
                            .bg(theme::selected())
                            .text_color(theme::text())
                    })
                    // Renamed in place: the whole row is the field, ringed, its close and dots away.
                    .when(editing, |s| {
                        s.border_1()
                            .border_color(theme::accent_mark())
                            .rounded(px(ROW_RADIUS))
                            .bg(gpui::transparent_black())
                            .text_color(theme::text())
                    })
                    // ⌘ held: the key that steps to it, where the space's row has its own (#193).
                    .children(
                        (open.held)
                            .and_then(artoo_ui_kit::keys::held_cap)
                            .map(|cap| cap.right(px(30.)).bottom(px(6.))),
                    )
                    // Just pinned, or just moved into a group: the accent's tint a moment, then a fade (The Design's
                    // `.ni.just`).
                    .when(open.lit, |s| {
                        let (lit, fade) = (
                            artoo_shell_api::spaces::LIT.as_secs_f32(),
                            artoo_shell_api::spaces::LIT_FADE.as_secs_f32(),
                        );
                        s.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .rounded(px(ROW_RADIUS))
                                .bg(theme::tint(theme::T::Accent, 14))
                                .with_animation(
                                    SharedString::from(format!("{row}-lit")),
                                    gpui::Animation::new(std::time::Duration::from_secs_f32(
                                        lit + fade,
                                    )),
                                    move |ring, t| {
                                        let at = t * (lit + fade);
                                        ring.opacity(if at < lit {
                                            1.
                                        } else {
                                            1. - (at - lit) / fade
                                        })
                                    },
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .size(px(GLYPH))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(open.icon),
                    )
                    // Folded, what is new on it is a dot on its glyph's corner, cut out of it by a ring of the menu's
                    // ground (The Design's `.ri .rb`).
                    .when((folded || moving) && open.news && !marked, |s| {
                        s.child(motion::toward(
                            div()
                                .absolute()
                                .top(px(6.))
                                .left(px(CENTRED + 11.))
                                .size(px(10.))
                                .rounded_full()
                                .border_2()
                                .border_color(theme::base())
                                .bg(theme::accent()),
                            (row.clone(), 21usize),
                            folded,
                            moving,
                            motion::FAST,
                            |dot, v| dot.opacity(v),
                        ))
                    })
                    // The row's long hover holds the whole of it; renamed, the field takes its place. Folded, its
                    // words go; on their way they are clipped, not cut again at every frame.
                    .children(match open.editing {
                        Some(field) => Some(field),
                        None => named.then(|| {
                            motion::toward(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .map(|d| match narrowing {
                                        true => d.overflow_hidden().whitespace_nowrap(), // clip: the moving edge
                                        false => d.cut_in_tip(),
                                    })
                                    .when(open.mono, |s| s.font_family(theme::code_font()))
                                    .when(open.preview, |s| s.italic())
                                    .child(open.label),
                                (row.clone(), 22usize),
                                !folded,
                                moving,
                                motion::FAST,
                                |label, v| label.opacity(v),
                            )
                        }),
                    })
                    // What the row says at its end: an agent, a call, a command that ended, a count, its dots, a
                    // pinned page's mark. Under the pointer its × comes over them in their place, and they hide where
                    // they stand: nothing moves (td-027); a row with nothing there cuts its words for the ×.
                    .when(!editing && named, |s| {
                        // A command that ended away keeps its colour and its words under the pointer: the × takes
                        // them (The Design's 192).
                        let ended =
                            (open.end.as_ref()).map(|(_, c, t, l)| (*c, t.clone(), l.clone()));
                        let mut ends: Vec<AnyElement> = Vec::new();
                        if let Some((badge, waiting)) = open.agent {
                            ends.push(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(badge)
                                    .when(waiting > 0, |s| {
                                        s.child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme::faint())
                                                .child(waiting.to_string()),
                                        )
                                    })
                                    .into_any_element(),
                            );
                        }
                        if let Some(what) = open.call.filter(|_| !marked) {
                            let dot = artoo_ui_kit::components::dot_in(theme::warning())
                                .id(SharedString::from(format!("{row}-call")));
                            ends.push(match open.call_line {
                                Some(line) => dot.tip_two(what, line).into_any_element(),
                                None => dot.tip(what).into_any_element(),
                            });
                        }
                        // A part's glyph at the end: a command that ended while the page was away (#260).
                        if let Some((glyph, color, title, line)) = open.end {
                            ends.push(
                                div()
                                    .id(SharedString::from(format!("{row}-end")))
                                    .flex_none()
                                    .child(icons::icon(glyph).size(px(12.)).text_color(color))
                                    .tip_two(title, line)
                                    .into_any_element(),
                            );
                        }
                        if let Some(n) = open.count {
                            ends.push(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .text_color(theme::faint())
                                    .child(n.to_string())
                                    .into_any_element(),
                            );
                        }
                        if open.drafts {
                            ends.push(dot(theme::agent(), "Unsent drafts").into_any_element());
                        }
                        if open.news && !marked {
                            ends.push(dot(theme::accent(), "New activity").into_any_element());
                        }
                        // A pinned page's mark, in the slot its × takes under the pointer.
                        if let Some((mark, project)) = open.mark {
                            // The Design's `.pj`: a 16 slot, the mark 14 at 85 %, the dot 6 on its corner ringed in
                            // the menu's ground.
                            ends.push(
                                div()
                                    .id(SharedString::from(format!("{row}-mark")))
                                    .relative()
                                    .flex_none()
                                    .size(px(16.))
                                    .ml(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(div().opacity(0.85).child(mark))
                                    .children(badge.map(|color| {
                                        div()
                                            .absolute()
                                            .top(px(-5.))
                                            .right(px(-5.))
                                            .size(px(10.))
                                            .rounded_full()
                                            .border_2()
                                            .border_color(theme::panel())
                                            .bg(color)
                                    }))
                                    .tip(project)
                                    .into_any_element(),
                            );
                        }
                        if ends.is_empty() && !closes {
                            return s;
                        }
                        let side = if marked { 16. } else { 18. };
                        s.child(motion::toward(
                            div()
                                .relative()
                                .flex_none()
                                .min_h(px(18.))
                                .flex()
                                .items_center()
                                .when(closes, |s| s.min_w(px(side)))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .when(closes, |s| s.opacity(0.))
                                        .children(ends),
                                )
                                .when(closes, |s| {
                                    s.child(
                                        div()
                                            .absolute()
                                            .right_0()
                                            .top_0()
                                            .bottom_0()
                                            .flex()
                                            .items_center()
                                            .child({
                                                let button = div()
                                                    .id(SharedString::from(format!("{row}-close")))
                                                    .size(px(side))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(px(4.));
                                                let button = match ended {
                                                    Some((color, title, line)) => button
                                                        .bg(gpui::Rgba { a: 0.16, ..color })
                                                        .child(
                                                            icons::icon("x")
                                                                .size(px(12.))
                                                                .text_color(color),
                                                        )
                                                        .tip_two(title, line),
                                                    None => button
                                                        .hover(|s| s.bg(theme::hover()))
                                                        .child(
                                                            icons::icon("x")
                                                                .size(px(12.))
                                                                .text_color(theme::faint()),
                                                        )
                                                        .tooltip_show_delay(hover::LONG)
                                                        .tooltip(move |_, cx| {
                                                            let tip = if marked {
                                                                "Close in every project  ⌘W"
                                                            } else {
                                                                "Close  ⌘W"
                                                            };
                                                            cx.new(|_| Tip(tip)).into()
                                                        }),
                                                };
                                                button
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation()
                                                    })
                                                    .on_click(move |_: &ClickEvent, window, cx| {
                                                        close.close(space, n, window, cx)
                                                    })
                                            }),
                                    )
                                }),
                            (row.clone(), 23usize),
                            !folded,
                            moving,
                            motion::FAST,
                            |ends, v| ends.opacity(v),
                        ))
                    })
                    .tooltip_show_delay(hover::LONG)
                    .tooltip({
                        let tip: SharedString = open.tip.into();
                        // Its title, and under it what more it says (`Named by you · Rename…`), muted.
                        move |_, cx| match tip.split_once('\n') {
                            Some((title, line)) => {
                                let (title, line) =
                                    (title.to_owned().into(), line.to_owned().into());
                                cx.new(|_| TipTwo(title, line)).into()
                            }
                            None => cx.new(|_| TipOwned(tip.clone())).into(),
                        }
                    })
                    // Its link, and a request's number (#162).
                    .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
                        menu_opened(&menu_of, e.position);
                        menu_row.row_menu(space, n, e.position, window, cx)
                    })
                    // Shift picks a run of them, ⌘ one more or one less, to close together with ⌘W or drag.
                    .on_click(move |e: &ClickEvent, window, cx| {
                        if e.click_count() >= 2 {
                            return rename.rename(space, n, window, cx);
                        }
                        let how = artoo_ui_kit::picks::Click::of(&e.modifiers());
                        pick.open(space, n, how, window, cx)
                    })
                    // Dragged among the pages and groups of its space (#246).
                    .when(drops.is_some(), |s| {
                        s.on_drag(drag, |drag: &DragRow, _, _, cx| ghost(drag, cx))
                    })
                    .children(drops.into_iter().flatten());
                // Its glyph under the places' folded, a step in open: it moves with the menu alone.
                let open_at = CENTRED + step + indent(depth);
                let drawn = motion::toward(
                    drawn,
                    (row.clone(), 24usize),
                    !folded,
                    moving,
                    motion::BASE,
                    move |row, v| row.pl(px(motion::mix(CENTRED, open_at, v))),
                );
                if flat {
                    flat_rows.push((order, drawn));
                    return div().into_any_element();
                }
                drawn
            })
            .collect::<Vec<_>>();
        let opens = if flat { Vec::new() } else { opens };
        // What is open under it folds away and back in size and alpha (#110), the space
        // above it inside, so none is left at the end.
        // Only its own fold moves them: folded, the menu keeps them as glyphs where they stood, so ⌘B and a peek leave
        // them be (the owner, 2026-12-22: they went and grew back in, cut, as the menu opened).
        let opens = motion::folding(
            menu.folds,
            menu.heights,
            row.opens_moving,
            format!("{id}-opens"),
            shows,
            // The Design's: a section's rows 1 apart (`.sg`), 1 under its head as the menu's rows are; a place's pages
            // none, right under its `.ogh` (`.og`).
            div()
                .flex()
                .flex_col()
                .gap(px(if section { 1. } else { 0. }))
                .children(opens),
        );
        Drawn {
            head: div()
                .flex_none()
                .flex()
                .flex_col()
                .child(line)
                .children(why)
                .into_any_element(),
            opens,
            space,
            label,
            icon: row.icon,
            pages,
            shut,
            flat: flat_rows,
        }
    };
    let drawn: Vec<Drawn> = (menu.rows.into_iter())
        .map(|row| draw(row, false))
        .collect();
    let foot = (menu.foot.into_iter())
        .map(|row| draw(row, true))
        .map(|d| {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(d.head)
                .children(d.opens)
                .into_any_element()
        })
        .collect::<Vec<_>>();
    // Groups lit only while the list's end takes a group under the pointer.
    if !menu.end.onto {
        END_LIT.with(|l| l.set(false));
    }
    let groups_lit = menu.end.onto && END_LIT.with(std::cell::Cell::get);
    let under = Some(sections(
        drawn,
        named,
        folded,
        moving,
        menu.flat,
        menu.menu_at,
        groups_lit,
        &host,
    ));
    let mut drawn: Option<Vec<AnyElement>> = None;
    // After the last space, while a group dragged there would go to the Groups tab (Design round 48, M3).
    let end = menu.end.onto.then(|| {
        let host = host.clone();
        div()
            .id("menu-end-drop")
            .group("menu-end-drop")
            .flex_none()
            .h(px(28.))
            .mx(px(8.))
            // Groups' line takes 7 under its rows while lit: the zone stays where the pointer is.
            .when(groups_lit, |s| s.mt(px(-7.)))
            .can_drop(|dragged, _, _| dragged.is::<DragRow>())
            .on_drag_move::<DragRow>(|e, window, _| {
                let over = e.bounds.contains(&e.event.position);
                if END_LIT.with(|l| l.replace(over)) != over {
                    window.refresh();
                }
            })
            .on_drop(move |dragged: &DragRow, window, cx| {
                END_LIT.with(|l| l.set(false));
                host.dropped_on(
                    dragged.key.clone(),
                    artoo_shell_api::spaces::GROUPS,
                    window,
                    cx,
                )
            })
    });
    // Over the first row, while nothing is pinned and the row dragged would be: the line a reorder draws (Design
    // round 49). Over the rows, it moves none of them.
    let top = menu.top.onto.then(|| {
        let host = host.clone();
        div()
            .id("menu-top-drop")
            .absolute()
            .top(px(4.))
            .left(px(EDGE))
            .right(px(EDGE_END))
            .h(px(EDGE_ZONE))
            .border_t_2()
            .border_color(gpui::transparent_black())
            .can_drop(|dragged, _, _| dragged.is::<DragRow>())
            .drag_over::<DragRow>(|s, _, _, _| s.border_color(theme::accent_mark()))
            .on_drop(move |dragged: &DragRow, window, cx| {
                host.dropped_on(
                    dragged.key.clone(),
                    artoo_shell_api::spaces::PINNED,
                    window,
                    cx,
                )
            })
    });
    let tabs = menu.tabs;
    let list = div()
        .id("places")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        // One pitch folded and open: rows stand where they stood (the owner, 2026-12-22).
        .gap(px(ROW_GAP))
        .pl(px(EDGE))
        .pt(px(4.))
        .pb(px(4.))
        // Taller than the window, it scrolls (#146).
        .overflow_y_scroll()
        .track_scroll(&menu.places.scroll)
        .when(nested, |s| {
            s.child(if folded {
                div()
                    .flex_none()
                    .h(px(1.))
                    .mx(px(8.))
                    .my(px(10.))
                    .bg(theme::island_border())
            } else {
                div()
                    .flex_none()
                    .px(px(8.))
                    .pt(px(10.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child("Projects")
            })
        })
        .children(menu.projects.into_iter().flat_map(move |(ix, tab)| {
            let mark = initials(&tab.title);
            let tint = project_hue(tab.root.as_deref(), &tab.title);
            let active = tab.active;
            let (select, project_menu) = (tabs.clone(), tabs.clone());
            let project = div()
                .id(("menu-project", ix))
                // The rail's right click: name and colour, move, show, a window, close.
                .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, window, cx| {
                    project_menu.menu(ix, e.position, window, cx)
                })
                .h(px(32.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(10.))
                .pr(px(6.))
                .rounded(px(ROW_RADIUS))
                .cursor_pointer()
                .when(tab.active, |s| s.bg(theme::hover()))
                .hover(|s| s.bg(theme::hover()))
                .child(monogram(&mark, tint, 22.))
                .when(named, |s| {
                    s.child(motion::toward(
                        hover::cut(("menu-project-title", ix), tab.title.clone())
                            .flex_1()
                            .font_weight(FontWeight::MEDIUM),
                        ("menu-project-name", ix),
                        !folded,
                        moving,
                        motion::FAST,
                        |name, v| name.opacity(v),
                    ))
                    .children((!tab.active && tab.unread > 0).then(|| {
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme::accent_text())
                            .child(tab.unread.to_string())
                    }))
                    // Open (its spaces under it) or another one to switch to.
                    .child(
                        icons::icon(if tab.active {
                            "chevron"
                        } else {
                            "chevron-right"
                        })
                        .size(px(14.))
                        .text_color(theme::faint()),
                    )
                })
                .on_click(move |_: &ClickEvent, window, cx| select.select(ix, window, cx));
            // Its mark (22 px) centred folded, near the edge open; it moves with the menu.
            let project = motion::toward(
                project,
                ("menu-project-place", ix),
                !folded,
                moving,
                motion::BASE,
                |project, v| {
                    let centred = (FOLDED_ROW - 22.) / 2.;
                    project.pl(px(motion::mix(centred, 6., v)))
                },
            )
            .into_any_element();
            let mut rows = vec![project];
            if active {
                rows.extend(drawn.take().into_iter().flatten());
            }
            rows
        }))
        .children(under.into_iter().flatten())
        .children(end)
        .children(top)
        // A narrow window's side panel, folded into this column (#80).
        .children(menu.panel_icons);
    // Its end: a folded row's square left beside the rows folded, The Design's 8 open; it moves with the menu.
    let end_room = move |d: gpui::Stateful<gpui::Div>, v: f32| {
        d.pr(px(motion::mix(ICONS - EDGE - FOLDED_ROW, EDGE_END, v)))
    };
    let list = motion::toward(list, "places-end", !folded, moving, motion::BASE, end_room);
    // The foot's rows, under the list and apart from it: they stay when the list scrolls (#176).
    let foot = (!foot.is_empty()).then(|| {
        motion::toward(
            div()
                .id("places-foot")
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(ROW_GAP))
                .pl(px(EDGE))
                .py(px(4.))
                .border_t_1()
                .border_color(theme::island_border())
                .children(foot),
            "places-foot-end",
            !folded,
            moving,
            motion::BASE,
            end_room,
        )
    });
    // While it folds or unfolds its rows narrow with it, their words clipped by their own edge rather than cut again
    // at every frame (the owner, 2026-12-03: the fold shook).
    let list = div()
        .flex_none()
        .flex()
        .flex_col()
        .w_full()
        .child(list)
        .children(foot);
    // Folding to icons narrows it (#56, 2); zen slides it away (16).
    let list = motion::toward(
        div().flex_none().flex().overflow_hidden().child(list),
        "places-fold",
        !folded,
        // A peek open is another element: ⌘B from it still opens the column from its glyphs, not at once.
        narrowing,
        motion::BASE,
        move |menu, v| menu.w(px(motion::mix(ICONS, open, v))),
    );
    motion::toward(
        div()
            .relative()
            .flex_none()
            .flex()
            .overflow_hidden()
            .child(list)
            // Its edge drags it, from 216 to 360 px, over its own right side (#186).
            .children(edge.map(|edge| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .flex()
                    .child(edge)
            })),
        "places-zen",
        !menu.zen,
        menu.zen_moving,
        motion::BASE,
        move |menu, v| menu.max_w(px(open * v)).opacity(v),
    )
    .into_any_element()
}
