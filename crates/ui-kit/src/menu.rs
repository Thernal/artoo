//! A context menu at the pointer (right click on a commit, a file or a line; the diff's View menu): entries in
//! groups, each doing an act of the tab's kind `A`, handed to the runner the tab gave once the menu has let go.

use crate::hover::Hover;
use crate::{hover, keys, motion, px, row, theme, ui_zoom};
use gpui::{
    App, Context, MouseButton, Pixels, Point, Render, Rgba, SharedString, Window, div, prelude::*,
};
use std::rc::Rc;

/// One entry; `A` is what it does.
#[derive(Clone)]
pub struct Entry<A> {
    pub label: String,
    pub key: &'static str,
    /// `Some` for a choice: whether it is on.
    pub checked: Option<bool>,
    /// `Some` for a value picked from a list (The Design's filters: State, Group, Sort): the one set is ticked at the
    /// row's end on the selected fill, its glyph kept at the start.
    pub picked: Option<bool>,
    /// Its label drawn in this face (a face's menu, #24).
    pub face: Option<SharedString>,
    /// Said faint after the label: why a request cannot merge (#164).
    pub detail: Option<String>,
    /// `None`: shown dimmed, taking no click; its label says why (a branch only on this Mac, #162).
    pub act: Option<A>,
    /// Worn before its label: who it is (#200).
    pub lead: Option<Lead>,
    /// A second line under the label, faint, `true` in the code face (a chat's branch, #200). Its `detail` then
    /// stands at the row's right end instead of after the label.
    pub under: Option<(String, bool)>,
    /// The label is a name, cut in its middle when long, its whole in its hover (a project's, Design round 77 D1).
    pub name: bool,
    /// A project's row, The Design's `.wm-i`: 38 high, its name medium, the host under it in the caption's size.
    pub project: bool,
    /// What is on screen: the selected fill (The Design's `.wm-i.on`).
    pub on: bool,
    /// A glyph at the row's right end with its sentence as the tooltip, in place of `key` (Open in's
    /// `This project's editor before`).
    pub note: Option<(&'static str, String)>,
    /// A switch at the row's end: whether it is on (a plugin source). Clicking the row flips it.
    pub switch: Option<bool>,
    /// Said quiet before the end's glyphs (`@you`).
    pub quiet: Option<String>,
    /// A fact at the end: a glyph and a short word, the sentence its tooltip (Merge's list: `✓ 1/2`).
    pub value: Option<Value>,
    /// A chevron of its own at the very end with its own tooltip; `Some(None)` keeps its room, drawn empty.
    pub go: Option<Option<String>>,
    /// The whole row's tooltip: a title and, under it, a line.
    pub tip: Option<(String, Option<String>)>,
    /// A second menu, in groups, opened beside the row while the pointer is on it (Move to ▸).
    pub subs: Option<Vec<Vec<Entry<A>>>>,
    /// The heading over the second menu's first group (Move to's `Groups`).
    pub sub_head: Option<SharedString>,
}

/// A fact at a row's end.
#[derive(Clone)]
pub struct Value {
    pub icon: &'static str,
    pub text: String,
    /// What it says, on a long hover.
    pub tip: String,
    /// `Some`: drawn as a pill in this colour (what is wrong); `None`: quiet.
    pub tone: Option<Rgba>,
}

thread_local! {
    /// How many menus were opened, and how many had been as the mouse was last pressed.
    static OPENED: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// The mouse is pressed, before anything hears it: a window's root says so.
pub fn pressed() {
    OPENED.with(|o| o.set((o.get().0, o.get().0)));
}

fn opened() {
    OPENED.with(|o| o.set((o.get().0 + 1, o.get().1)));
}

/// A right click anywhere on it that nothing in it answered with a menu opens its own, the one its `⋯` opens (the
/// owner, 2026-12-29).
pub trait OwnMenu: gpui::InteractiveElement + Sized {
    fn own_menu(self, show: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static) -> Self {
        let show = std::rc::Rc::new(show);
        self.on_mouse_down(
            MouseButton::Right,
            move |e: &gpui::MouseDownEvent, window, cx| {
                let (at, show) = (e.position, show.clone());
                // After the menus asked by what is in it, which open once their tab is read.
                window.defer(cx, move |window, cx| {
                    let (now, then) = OPENED.with(std::cell::Cell::get);
                    if now == then {
                        show(at, window, cx);
                        opened();
                    }
                });
            },
        )
    }
}

impl<E: gpui::InteractiveElement> OwnMenu for E {}

/// What an entry wears before its label (#200, the `To:` list).
#[derive(Clone)]
pub enum Lead {
    /// A chat's letter on its hue.
    Letter(char, Rgba),
    /// A project's mark: its initials on its hue (the projects' menu, Design round 66 B2).
    Mark(SharedString, Rgba),
    /// An icon in a colour: the request's, everyone on it.
    Icon(&'static str, Rgba),
    /// A state's dot in its colour (Open, in the requests' State).
    Dot(Rgba),
}

impl<A> Entry<A> {
    pub fn new(label: impl Into<String>, act: A) -> Self {
        Self::blank(label.into(), Some(act))
    }

    /// What cannot be done here, and why: `Copy link — only on this Mac`.
    pub fn off(label: impl Into<String>) -> Self {
        Self::blank(label.into(), None)
    }

    fn blank(label: String, act: Option<A>) -> Self {
        Self {
            label,
            key: "",
            checked: None,
            picked: None,
            face: None,
            detail: None,
            act,
            lead: None,
            under: None,
            name: false,
            project: false,
            on: false,
            note: None,
            switch: None,
            quiet: None,
            value: None,
            go: None,
            tip: None,
            subs: None,
            sub_head: None,
        }
    }

    /// A switch at the end, `on` or off.
    pub fn switch(mut self, on: bool) -> Self {
        self.switch = Some(on);
        self
    }

    /// Quiet words before the end's glyphs.
    pub fn quiet(mut self, quiet: impl Into<String>) -> Self {
        self.quiet = Some(quiet.into());
        self
    }

    /// A fact at the end: `icon` and `text`, `tip` its sentence; `tone` makes it a pill.
    pub fn value(
        mut self,
        icon: &'static str,
        text: impl Into<String>,
        tip: impl Into<String>,
        tone: Option<Rgba>,
    ) -> Self {
        self.value = Some(Value {
            icon,
            text: text.into(),
            tip: tip.into(),
            tone,
        });
        self
    }

    /// A chevron at the very end, `tip` its own sentence.
    pub fn go(mut self, tip: impl Into<String>) -> Self {
        self.go = Some(Some(tip.into()));
        self
    }

    /// A chevron at the very end with no tooltip: the entry opens a menu of its own (Move to ▸).
    pub fn sub(mut self) -> Self {
        self.go = Some(Some(String::new()));
        self
    }

    /// A second menu of `groups`, opened beside the row on hover (or a click), with the chevron at the end.
    pub fn subs(mut self, groups: Vec<Vec<Entry<A>>>) -> Self {
        self.subs = Some(groups.into_iter().filter(|g| !g.is_empty()).collect());
        self.sub()
    }

    /// `head` over the second menu's first group, as a menu's headings are (The Design's Move to: `Groups`).
    pub fn sub_head(mut self, head: impl Into<SharedString>) -> Self {
        self.sub_head = Some(head.into());
        self
    }

    /// An icon before the label, in the muted colour (the design's menus: Rename's pencil, Move to's folder).
    pub fn icon(mut self, name: &'static str) -> Self {
        self.lead = Some(Lead::Icon(name, theme::muted()));
        self
    }

    /// A Delete: the trash before its words, both in the danger's colour (the owner, 2026-11-27: every Delete and
    /// trash is the danger's).
    pub fn danger(mut self) -> Self {
        self.lead = Some(Lead::Icon("trash", theme::removed()));
        self
    }

    /// The chevron's room without a chevron, so the rows' ends line up.
    pub fn go_blank(mut self) -> Self {
        self.go = Some(None);
        self
    }

    /// The row's tooltip: one line.
    pub fn tip(mut self, title: impl Into<String>) -> Self {
        self.tip = Some((title.into(), None));
        self
    }

    /// The row's tooltip: a title and a quieter line.
    pub fn tip_two(mut self, title: impl Into<String>, line: impl Into<String>) -> Self {
        self.tip = Some((title.into(), Some(line.into())));
        self
    }

    pub fn key(mut self, key: &'static str) -> Self {
        self.key = key;
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// A value of a list, whether it is the one set.
    pub fn picked(mut self, on: bool) -> Self {
        self.picked = Some(on);
        self
    }

    pub fn face(mut self, face: SharedString) -> Self {
        self.face = Some(face);
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// A glyph, `icon`, at the right end, saying `tip` on a long hover.
    pub fn note(mut self, icon: &'static str, tip: impl Into<String>) -> Self {
        self.note = Some((icon, tip.into()));
        self
    }

    pub fn lead(mut self, lead: Lead) -> Self {
        self.lead = Some(lead);
        self
    }

    pub fn under(mut self, under: impl Into<String>) -> Self {
        self.under = Some((under.into(), false));
        self
    }

    /// `under`, in the code face: a branch.
    pub fn under_code(mut self, under: impl Into<String>) -> Self {
        self.under = Some((under.into(), true));
        self
    }

    /// The label cut in its middle when long, as a name is: `payments-rec…batch-worker`.
    pub fn name(mut self) -> Self {
        self.name = true;
        self
    }

    /// A project's row (`project`), its label a name.
    pub fn project(mut self) -> Self {
        self.name = true;
        self.project = true;
        self
    }

    /// The row of what is on screen (`on`).
    pub fn on(mut self) -> Self {
        self.on = true;
        self
    }

    /// A choice, on or off, or a value of a list: what a menu that `stays` stays open for.
    fn is_choice(&self) -> bool {
        self.checked.is_some() || self.picked.is_some() || self.switch.is_some()
    }

    /// Its row's height.
    fn height(&self) -> f32 {
        match (self.project, self.under.is_some()) {
            (true, true) => 38.,
            // A project's row with its name alone: its 20 px mark 6 from each edge.
            (true, false) => 32.,
            (false, true) => TALL,
            (false, false) => ROW,
        }
    }
}

/// A row's end: quiet words, a fact, a switch, a note or its keys, a chevron.
fn end<A>(entry: &Entry<A>) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .children(entry.quiet.clone().map(|q| {
            match entry.picked {
                // A value's count (`.mq-n`).
                Some(_) => div()
                    .text_size(px(12.))
                    .text_color(theme::quiet_on_card())
                    .child(q),
                None => div().text_size(px(11.)).text_color(theme::faint()).child(q),
            }
        }))
        .children(entry.value.clone().map(|v| {
            let hue = v.tone.unwrap_or_else(theme::muted);
            div()
                .id("value")
                .flex()
                .items_center()
                .gap(px(3.))
                .text_size(px(12.))
                .text_color(hue)
                .when(v.tone.is_some(), |s| {
                    s.h(px(20.))
                        .px(px(6.))
                        .rounded_full()
                        .border_1()
                        .border_color(hue)
                })
                .child(crate::icons::icon(v.icon).size(px(14.)).text_color(hue))
                .child(v.text)
                .tip(v.tip)
        }))
        .children(
            entry
                .switch
                .map(|on| crate::controls::switch("menu-switch", on)),
        )
        // Nothing at all when there is neither a note nor a key showing: an empty child would take the row's gap and
        // push the tick before it off the others' end (the owner, 2026-12-22, on The Design's 191).
        .children(match entry.note.clone() {
            // A bin is red: the row removes what it names (a source, Design round 91 C2: "a red bin in the switch's place").
            Some((icon, tip)) => {
                Some(
                    div()
                        .id("note")
                        .flex_none()
                        .child(crate::icons::icon(icon).size(px(14.)).text_color(
                            if icon == "trash" {
                                theme::removed()
                            } else {
                                theme::faint()
                            },
                        ))
                        .tip(tip)
                        .into_any_element(),
                )
            }
            // No key on the resting screen, a menu's row neither (Design round 76, A1): its words while ⌘ is held.
            None if entry.key.is_empty() || !keys::showing() => None,
            None => Some(
                div()
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(keys::text(entry.key).into_owned())
                    .into_any_element(),
            ),
        })
        .children(entry.go.clone().map(|tip| {
            let chevron = div().id("go").flex_none().size(px(14.));
            match tip {
                Some(tip) => chevron
                    .child(
                        crate::icons::icon("chevron-right")
                            .size(px(14.))
                            .text_color(theme::faint()),
                    )
                    .when(!tip.is_empty(), |s| s.tip(tip)),
                None => chevron,
            }
        }))
}

/// The tick's column after all else a row says, every row's in a menu where something is picked (`ticks`), so what the
/// others say stays in line (the owner, 2027-01-02: never at the left, where it is a gap before every other row).
fn tick<A>(entry: &Entry<A>) -> gpui::Div {
    let ticked = entry.checked == Some(true) || entry.picked == Some(true);
    div().flex_none().size(px(14.)).children(ticked.then(|| {
        crate::icons::icon("check")
            .size(px(14.))
            .text_color(theme::muted())
    }))
}

/// Whether a menu of `groups` has the tick's column: something in it is picked from.
fn ticks<A>(groups: &[Vec<Entry<A>>]) -> bool {
    (groups.iter().flatten()).any(|e| e.checked.is_some() || e.picked.is_some())
}

/// Whether `entry` keeps the room of a glyph it has not: only beside others that have one.
fn blank_lead<A>(groups: &[Vec<Entry<A>>], entry: &Entry<A>) -> bool {
    entry.lead.is_none()
        && entry.under.is_none()
        && groups.iter().flatten().any(|e| e.lead.is_some())
}

/// Entries in groups; a rule is drawn between groups, a group may have a heading.
struct Panel<A> {
    at: Point<Pixels>,
    groups: Vec<Vec<Entry<A>>>,
    titles: Vec<Option<SharedString>>,
    /// The first heading as a project's menus have it (The Design's `.wm-h`): 26 high, small, the second ink, not bold.
    ws_head: bool,
    /// `Some`: headings in sentence case, the first with an info glyph whose tooltip is this (Merge's list).
    plain: Option<String>,
    /// `Some`: letters typed pick among its first group (`Menu::finds`).
    find: Option<Find>,
    /// `WIDTH`, or wider for entries with a detail (#164).
    width: f32,
    /// Its choices leave it open (`Menu::stays`).
    stays: bool,
}

/// What is typed over a menu that is picked from by its names, and the row the keyboard is on.
#[derive(Default)]
struct Find {
    typed: String,
    at: Option<(usize, usize)>,
}

/// Which of `names` what is `typed` means: one it begins, else one a word of which it begins, else one it is in.
fn meant<'a>(names: impl Iterator<Item = &'a str> + Clone, typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    let first = |fits: &dyn Fn(&str) -> bool| names.clone().position(|n| fits(&n.to_lowercase()));
    first(&|n| n.starts_with(&typed))
        .or_else(|| {
            first(&|n| {
                n.split(|c: char| !c.is_alphanumeric())
                    .any(|word| word.starts_with(&typed))
            })
        })
        .or_else(|| first(&|n| n.contains(&typed)))
}

const ROW: f32 = crate::height::ROW;
/// An entry with a line under its label (Design's `.om-i.two`).
const TALL: f32 = 40.;
/// A group's heading row (`.om-h`).
const HEAD: f32 = 24.;
/// A project's menu's heading (The Design's `.wm-h`).
const WS_HEAD: f32 = 26.;
/// The panel's padding (`.omenu`).
const PAD: f32 = 4.;
/// The room a menu keeps from the window's edges (#48: menus stay inside the window).
const EDGE: f32 = 8.;
pub const WIDTH: f32 = 260.;

/// What the tab does when an entry with act `A` is clicked.
pub type OnEntry<A> = Rc<dyn Fn(A, &mut Window, &mut App)>;

/// One tab's context menu.
pub struct Menu<A> {
    open: Option<Panel<A>>,
    /// Closed a moment ago: it fades out, taking no clicks (#56, 5).
    leaving: Option<Panel<A>>,
    marks: motion::Marks,
    /// An entry clicked.
    run: OnEntry<A>,
    /// The entries whose menus show beside them, one per level: in the open panel, then in each menu beside it — its
    /// group and its place in it (Move to ▸ a group ▸ its subgroups, the owner, 2026-12-03).
    sub: Vec<(usize, usize)>,
}

impl<A: Clone + 'static> Menu<A> {
    pub fn new(run: OnEntry<A>) -> Self {
        Self {
            open: None,
            leaving: None,
            marks: Default::default(),
            run,
            sub: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Where it was opened, while it is: the button whose menu it is can stay lit.
    pub fn opened_at(&self) -> Option<Point<Pixels>> {
        self.open.as_ref().map(|panel| panel.at)
    }

    /// Whether it draws: open, or on its way out.
    pub fn shows(&self) -> bool {
        self.open.is_some() || self.leaving.is_some() && self.marks.recent("menu")
    }

    /// A menu whose groups have headings (the View menu: Changes, Show, Files, Panels); `width` wider than
    /// `WIDTH` for entries with a detail.
    pub fn open(
        &mut self,
        at: Point<Pixels>,
        groups: Vec<(Option<&'static str>, Vec<Entry<A>>)>,
        width: f32,
        cx: &mut Context<Self>,
    ) {
        let (titles, groups): (Vec<_>, Vec<_>) = (groups.into_iter())
            .filter(|(_, g)| !g.is_empty())
            .map(|(t, g)| (t.map(SharedString::from), g))
            .unzip();
        if !groups.is_empty() {
            opened();
            self.open = Some(Panel {
                at,
                groups,
                titles,
                ws_head: false,
                plain: None,
                find: None,
                width,
                stays: false,
            });
            self.sub.clear();
            self.leaving = None;
            cx.notify();
        }
    }

    /// `open` headed as a project's menus are (The Design's `.wsmenu`): `head` over its first group, words made as it
    /// opens (`payments-service lives in`).
    pub fn open_headed(
        &mut self,
        at: Point<Pixels>,
        head: impl Into<SharedString>,
        groups: Vec<Vec<Entry<A>>>,
        width: f32,
        cx: &mut Context<Self>,
    ) {
        self.open(
            at,
            groups.into_iter().map(|g| (None, g)).collect(),
            width,
            cx,
        );
        if let Some(panel) = self.open.as_mut() {
            if let Some(first) = panel.titles.first_mut() {
                *first = Some(head.into());
            }
            panel.ws_head = true;
        }
    }

    /// The menu just opened stays while its choices are made — a filter's, a view's options: several are set in one
    /// opening (the owner, 2026-12-30). A press outside or esc closes it; an entry that is no choice does as ever. Who
    /// opened it hands it its entries again as they change (`refill`).
    pub fn stays(&mut self) {
        if let Some(panel) = self.open.as_mut() {
            panel.stays = true;
        }
    }

    /// Whether the menu open is one that `stays`.
    pub fn is_staying(&self) -> bool {
        self.open.as_ref().is_some_and(|panel| panel.stays)
    }

    /// The entries of a menu that `stays`, as they are now, in its place. Drawn with the frame under way: it asks for
    /// none.
    pub fn refill(&mut self, groups: Vec<(Option<&'static str>, Vec<Entry<A>>)>) {
        let Some(panel) = self.open.as_mut().filter(|panel| panel.stays) else {
            return;
        };
        let (titles, groups): (Vec<_>, Vec<_>) = (groups.into_iter())
            .filter(|(_, g)| !g.is_empty())
            .map(|(t, g)| (t.map(SharedString::from), g))
            .unzip();
        if !groups.is_empty() {
            (panel.titles, panel.groups) = (titles, groups);
        }
    }

    /// The menu just opened is picked from by typing: letters go to the first row of its first group they name, ↑ ↓
    /// step, ↵ opens it (the window's projects: the owner, 2026-12-29). The keyboard starts on the row lit.
    pub fn finds(&mut self) {
        if let Some(panel) = self.open.as_mut() {
            let lit = panel
                .groups
                .first()
                .and_then(|g| g.iter().position(|e| e.on));
            panel.find = Some(Find {
                typed: String::new(),
                at: lit.map(|i| (0, i)),
            });
        }
    }

    /// Key `key` for a menu picked from by typing; whether it took it.
    pub fn key(
        &mut self,
        key: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(panel) = self.open.as_mut() else {
            return false;
        };
        let m = &key.modifiers;
        let Some(find) = panel.find.as_mut().filter(|_| !m.platform && !m.control) else {
            return false;
        };
        match key.key.as_str() {
            "up" | "down" => {
                let rows: Vec<(usize, usize)> = (panel.groups.iter().enumerate())
                    .flat_map(|(g, entries)| {
                        let live = entries.iter().enumerate().filter(|(_, e)| e.act.is_some());
                        live.map(move |(i, _)| (g, i))
                    })
                    .collect();
                let down = key.key == "down";
                let to = match find.at.and_then(|at| rows.iter().position(|r| *r == at)) {
                    Some(ix) if down => (ix + 1).min(rows.len().saturating_sub(1)),
                    Some(ix) => ix.saturating_sub(1),
                    None => 0,
                };
                find.at = rows.get(to).copied();
            }
            "enter" => {
                let entry = find.at.and_then(|(g, i)| panel.groups.get(g)?.get(i));
                // A choice of a menu that stays leaves it open under ↵ too, the next one typed for anew.
                let act = entry.and_then(|e| Some((e.act.clone()?, e.is_choice())));
                if let Some((act, choice)) = act {
                    find.typed.clear();
                    self.press(act, choice, window, cx);
                }
                return true;
            }
            // What is typed goes first, then the menu.
            "escape" if find.typed.is_empty() => return false,
            "tab" => return true,
            other => {
                match other {
                    "escape" => find.typed.clear(),
                    "backspace" => {
                        find.typed.pop();
                    }
                    _ => match key.key_char.as_deref() {
                        Some(typed) if !(find.typed.is_empty() && typed.trim().is_empty()) => {
                            find.typed.push_str(typed)
                        }
                        _ => return true,
                    },
                }
                let first = panel.groups.first().map(Vec::as_slice).unwrap_or_default();
                let at = match find.typed.is_empty() {
                    true => first.iter().position(|e| e.on),
                    false => meant(
                        first.iter().map(|e| e.label.as_str()),
                        find.typed.trim_end(),
                    ),
                };
                find.at = at.map(|i| (0, i));
            }
        }
        cx.notify();
        true
    }

    /// `open` with headings in sentence case, the first one ending in an info glyph saying `info`.
    pub fn open_plain(
        &mut self,
        at: Point<Pixels>,
        groups: Vec<(Option<&'static str>, Vec<Entry<A>>)>,
        width: f32,
        info: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        self.open(at, groups, width, cx);
        if let Some(panel) = self.open.as_mut() {
            panel.plain = Some(info.into());
        }
    }

    /// It closes; it fades on its way out (#56, 5).
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.sub.clear();
        if let Some(menu) = self.open.take() {
            self.leaving = Some(menu);
            self.marks.mark("menu");
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(motion::BASE + std::time::Duration::from_millis(120))
                    .await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
            cx.notify();
        }
    }

    /// It is gone at once, with no fade.
    pub fn shut(&mut self, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            cx.notify();
        }
    }

    /// Entry `act` clicked: the menu lets go, then the tab runs it. A `choice` of a menu that `stays` leaves it open.
    fn press(&mut self, act: A, choice: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !(choice && self.is_staying()) {
            self.close(cx);
        }
        let run = self.run.clone();
        window.defer(cx, move |window, cx| run(act, window, cx));
    }

    /// The menu's panel at its place, and its top; `live`, its entries take clicks; `level`, how many menus it is
    /// beside (0 the menu itself), None one that opens none beside it.
    fn panel(
        menu: &Panel<A>,
        viewport: gpui::Size<Pixels>,
        live: bool,
        level: Option<usize>,
        cx: &mut Context<Self>,
    ) -> (gpui::Div, f32) {
        let height = Self::height(menu);
        // Inside the window: moved back from an edge it would cross, and scrolling when taller
        // than the window has room for.
        // The pointer and the window in the interface's own units: `px` scales by the interface
        // size, so at 110 % a menu placed in window pixels landed a tenth too far (#87).
        let zoom = ui_zoom();
        let viewport = gpui::size(viewport.width / zoom, viewport.height / zoom);
        let at = gpui::point(menu.at.x / zoom, menu.at.y / zoom);
        let room = f32::from(viewport.height) - 2. * EDGE;
        let scrolls = height > room;
        let height = height.min(room);
        let width = menu.width;
        let x = f32::from(at.x)
            .min(f32::from(viewport.width) - width - EDGE)
            .max(EDGE);
        let y = f32::from(at.y)
            .min(f32::from(viewport.height) - height - EDGE)
            .max(EDGE);
        let groups = menu.groups.iter().enumerate().map(|(g, entries)| {
            let title = menu.titles.get(g).cloned().flatten();
            let ws = g == 0 && menu.ws_head;
            div()
                .flex()
                .flex_col()
                .when(g > 0, |s| {
                    s.child(div().h(px(1.)).my(px(4.)).bg(theme::overlay(7)))
                })
                .children(title.map(|t| {
                    div()
                        .h(px(if ws { WS_HEAD } else { HEAD }))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(if ws {
                            12.
                        } else {
                            crate::tokens::FONT_SIZE_CAPTION
                        }))
                        .when(menu.plain.is_none() && !ws, |s| {
                            s.font_weight(gpui::FontWeight::SEMIBOLD)
                        })
                        .text_color(if ws {
                            theme::muted()
                        } else {
                            theme::quiet_on_card()
                        })
                        .child(
                            match menu.find.as_ref().filter(|f| g == 0 && !f.typed.is_empty()) {
                                // What is typed stands in the heading's place.
                                Some(find) => div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .gap(px(6.))
                                    .child(
                                        div().text_color(theme::text()).child(find.typed.clone()),
                                    )
                                    .when(find.at.is_none(), |s| s.child("· no match")),
                                None => div().flex_1().child(t),
                            },
                        )
                        .children((g == 0).then_some(()).and(menu.plain.clone()).map(|info| {
                            div()
                                .id("head-info")
                                .flex_none()
                                .child(crate::icons::icon("info").size(px(14.)))
                                .tip(info)
                        }))
                }))
                .children(entries.iter().enumerate().map(|(i, entry)| {
                    let act = entry.act.clone();
                    let choice = entry.is_choice();
                    let off = act.is_none();
                    // One that cannot be done takes no hover: `row` gives it none as "selected",
                    // and its fill is taken away.
                    let danger = matches!(entry.lead, Some(Lead::Icon("trash", _)));
                    // Picked from by typing, the row the keyboard is on alone.
                    let lit = match &menu.find {
                        Some(find) => find.at == Some((g, i)),
                        None => entry.on || entry.picked == Some(true),
                    };
                    row(("ctx-entry", (g * 100 + i) as u64), off)
                        .h(px(entry.height()))
                        .gap(px(if entry.project { 10. } else { 8. }))
                        .text_color(theme::body())
                        .when(lit, |s| s.bg(theme::overlay(6)).text_color(theme::text()))
                        .when(danger && !off, |s| s.text_color(theme::removed()))
                        .when(off, |s| {
                            s.bg(gpui::transparent_black())
                                .text_color(theme::faint())
                                .cursor_default()
                        })
                        .when(blank_lead(&menu.groups, entry), |s| {
                            s.child(div().flex_none().w(px(16.)))
                        })
                        // A gone one's lead is dimmed with its words.
                        .children(entry.lead.clone().map(|lead| {
                            let side = if matches!(lead, Lead::Mark(..)) {
                                20.
                            } else {
                                16.
                            };
                            div()
                                .flex_none()
                                .size(px(side))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(off, |s| s.opacity(0.55))
                                .child(match lead {
                                    Lead::Letter(letter, hue) => {
                                        crate::monogram::letter(letter, hue, 16.).into_any_element()
                                    }
                                    Lead::Mark(mark, hue) => {
                                        crate::monogram::monogram(&mark, hue, 20.)
                                            .into_any_element()
                                    }
                                    Lead::Dot(hue) => {
                                        div().size(px(7.)).rounded_full().bg(hue).into_any_element()
                                    }
                                    // A trash is the danger's in every menu.
                                    Lead::Icon(name, hue) => crate::icons::icon(name)
                                        .size(px(14.))
                                        .text_color(if name == "trash" {
                                            theme::removed()
                                        } else {
                                            hue
                                        })
                                        .into_any_element(),
                                })
                        }))
                        .child(match (entry.detail.clone(), entry.under.clone()) {
                            // Two lines, the design's `To:` list: the name over its branch, its state at the right.
                            (detail, Some((under, code))) => div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            if entry.name {
                                                hover::name("label", entry.label.clone())
                                            } else {
                                                hover::cut("label", entry.label.clone())
                                            }
                                            .font_weight(if entry.project {
                                                gpui::FontWeight::MEDIUM
                                            } else {
                                                gpui::FontWeight::SEMIBOLD
                                            })
                                            // The Design's `.wm-t`: lines at 1.25.
                                            .when(entry.project, |s| s.line_height(px(16.))),
                                        )
                                        .child(
                                            hover::cut("under", under)
                                                .text_size(px(11.))
                                                .when(code, |s| s.font_family(theme::code_font()))
                                                .text_color(if entry.project {
                                                    theme::muted()
                                                } else {
                                                    theme::faint()
                                                })
                                                .when(entry.project, |s| s.line_height(px(14.))),
                                        ),
                                )
                                .children(detail.map(|d| {
                                    div()
                                        .flex_none()
                                        .text_size(px(11.))
                                        .text_color(theme::faint())
                                        .child(d)
                                }))
                                .into_any_element(),
                            // A name (a project's, its host left out) is cut in its middle, its whole in its hover;
                            // a project's in the medium weight (The Design's `.wm-t b`).
                            (None, None) if entry.name => hover::name("label", entry.label.clone())
                                .flex_1()
                                .when(entry.project, |s| s.font_weight(gpui::FontWeight::MEDIUM))
                                .into_any_element(),
                            (None, None) => {
                                hover::cut("label", keys::text(&entry.label).into_owned())
                                    .when_some(entry.face.clone(), |s, face| s.font_family(face))
                                    .flex_1()
                                    .into_any_element()
                            }
                            (Some(detail), None) => div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex_none()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .child(entry.label.clone()),
                                )
                                .child(
                                    hover::cut("detail", detail)
                                        .flex_1()
                                        .text_color(theme::faint()),
                                )
                                .into_any_element(),
                        })
                        .child(end(entry))
                        .children(ticks(&menu.groups).then(|| tick(entry)))
                        .when_some(entry.tip.clone(), |s, (title, line)| match line {
                            Some(line) => s.tip_two(title, line),
                            None => s.tip(title),
                        })
                        // On the open panel a row's hover shows its second menu beside it, or takes another's away;
                        // a click on a row with one opens it too.
                        .when_some(level.filter(|_| live), |s, level| {
                            let at = entry.subs.is_some().then_some((g, i));
                            s.on_hover(cx.listener(move |this, on: &bool, _, cx| {
                                if *on && this.sub_at(level, at) {
                                    cx.notify();
                                }
                            }))
                        })
                        .when_some(act.filter(|_| live && entry.subs.is_none()), |s, act| {
                            s.on_click(cx.listener(move |this, _, window, cx| {
                                this.press(act.clone(), choice, window, cx)
                            }))
                        })
                        .when_some(
                            level.filter(|_| live && entry.subs.is_some()),
                            |s, level| {
                                s.on_click(cx.listener(move |this, _, _, cx| {
                                    this.sub_at(level, Some((g, i)));
                                    cx.notify();
                                }))
                            },
                        )
                }))
        });
        let panel = div()
            .absolute()
            // The panel takes the mouse: otherwise the backdrop behind it sees the press
            // first, closes the menu, and the click never reaches an entry.
            .occlude()
            .left(px(x))
            .top(px(y))
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .rounded(px(crate::tokens::RADIUS_MD))
            .border_1()
            .border_color(theme::float_ring())
            .bg(theme::floating())
            .shadow(theme::shadow(5))
            .text_size(px(crate::tokens::FONT_SIZE_BODY))
            .overflow_hidden()
            .child(
                div()
                    .id("ctx-scroll")
                    .flex_1()
                    .min_h_0()
                    .p(px(PAD))
                    .flex()
                    .flex_col()
                    .when(scrolls, |s| s.overflow_y_scroll())
                    .children(groups),
            );
        (panel, y)
    }

    /// The panel's height, before the window's room cuts it.
    fn height(menu: &Panel<A>) -> f32 {
        let rows: f32 = (menu.groups.iter().flatten()).map(Entry::height).sum();
        let heads = menu.titles.iter().flatten().count();
        let ws = if menu.ws_head { WS_HEAD - HEAD } else { 0. };
        // A rule between groups, not after the last: counted per group, every menu ended 7 too low (the owner,
        // 2026-12-19); the ring's two pixels are in the panel's height.
        let rules = menu.groups.len().saturating_sub(1);
        rows + heads as f32 * HEAD + ws + rules as f32 * 9. + PAD * 2. + 2.
    }

    /// How far below the panel's top entry `i` of group `g` begins.
    fn row_top(menu: &Panel<A>, g: usize, i: usize) -> f32 {
        let mut y = PAD;
        for (gi, entries) in menu.groups.iter().enumerate() {
            if gi > 0 {
                y += 9.;
            }
            if menu.titles.get(gi).is_some_and(Option::is_some) {
                y += if gi == 0 && menu.ws_head {
                    WS_HEAD
                } else {
                    HEAD
                };
            }
            for (ei, e) in entries.iter().enumerate() {
                if (gi, ei) == (g, i) {
                    return y;
                }
                y += e.height();
            }
        }
        y
    }

    /// The menus beside the open panel that a pointer resting on each of `labels` in turn would open (`Move to`,
    /// then a group's name): a snapshot draws them without a pointer. It stops at a label no menu of that level has.
    #[cfg(feature = "snapshot")]
    pub fn show_subs(&mut self, labels: &[&str], cx: &mut Context<Self>) {
        let Some(panel) = self.open.as_ref() else {
            return;
        };
        let mut groups = panel.groups.clone();
        self.sub.clear();
        for label in labels {
            let found = (groups.iter().enumerate()).find_map(|(g, entries)| {
                (entries.iter().enumerate())
                    .find(|(_, e)| e.label == *label && e.subs.is_some())
                    .map(|(i, e)| ((g, i), e.subs.clone().unwrap_or_default()))
            });
            let Some((at, subs)) = found else {
                break;
            };
            self.sub.push(at);
            groups = subs;
        }
        cx.notify();
    }

    /// Entry `at` of the menu `level` deep hovered or clicked: the menus beside deeper ones go, and its own opens
    /// (None: an entry with none). Whether anything changed.
    fn sub_at(&mut self, level: usize, at: Option<(usize, usize)>) -> bool {
        let was = self.sub.clone();
        self.sub.truncate(level);
        self.sub.extend(at);
        was != self.sub
    }

    /// The menus beside the open panel, each beside the row it is of: right of the one before, or left of it where
    /// the window has no room.
    fn beside(
        &self,
        menu: &Panel<A>,
        viewport: gpui::Size<Pixels>,
        y: f32,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::Div> {
        let zoom = ui_zoom();
        let room = f32::from(viewport.width / zoom);
        let (mut panels, mut out, mut top): (Vec<Panel<A>>, Vec<gpui::Div>, f32) =
            (Vec::new(), Vec::new(), y);
        for (level, &(g, i)) in self.sub.iter().enumerate() {
            let parent = panels.last().unwrap_or(menu);
            let entry = (parent.groups.get(g)).and_then(|e| e.get(i));
            let Some(groups) =
                (entry.and_then(|e| e.subs.clone())).filter(|groups| !groups.is_empty())
            else {
                break;
            };
            let head = entry.and_then(|e| e.sub_head.clone());
            let width = if groups.iter().flatten().any(|e| e.under.is_some()) {
                WIDTH + 40.
            } else {
                WIDTH
            };
            let x = (f32::from(parent.at.x / zoom))
                .min(room - parent.width - EDGE)
                .max(EDGE);
            let right = x + parent.width - 4.;
            let x = if right + width + EDGE <= room {
                right
            } else {
                (x - width + 4.).max(EDGE)
            };
            let next = Panel {
                at: gpui::point(
                    gpui::px(x * zoom),
                    gpui::px((top + Self::row_top(parent, g, i) - (PAD + 1.)) * zoom),
                ),
                titles: (0..groups.len())
                    .map(|g| head.clone().filter(|_| g == 0))
                    .collect(),
                groups,
                ws_head: false,
                find: None,
                plain: None,
                width,
                stays: false,
            };
            panels.push(next);
            let (panel, y) = Self::panel(
                panels.last().expect("pushed"),
                viewport,
                true,
                Some(level + 1),
                cx,
            );
            out.push(panel);
            top = y;
        }
        out
    }
}

impl<A: Clone + 'static> Render for Menu<A> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let Some(menu) = self.open.as_ref() else {
            // Closed a moment ago: it fades out, taking no clicks.
            let Some(menu) = self.leaving.as_ref().filter(|_| self.marks.recent("menu")) else {
                return div().into_any_element();
            };
            let (panel, _) = Self::panel(menu, viewport, false, None, cx);
            return motion::toward(
                panel,
                "menu-leaving",
                false,
                true,
                motion::FAST,
                |panel, v| panel.opacity(v),
            )
            .into_any_element();
        };
        let (panel, y) = Self::panel(menu, viewport, true, Some(0), cx);
        let second = self.beside(menu, viewport, y, cx);
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .id("ctx-backdrop")
                    .absolute()
                    .size_full()
                    // Modal: a press on the View button must only close the menu, not reach
                    // the button and open it again.
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.close(cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| this.close(cx)),
                    ),
            )
            // It drops 4 px into place as it fades in (#56, 5).
            .child(motion::appear(
                panel,
                "menu-coming",
                motion::FAST,
                move |panel, v| panel.top(px(y - 4. * (1. - v))).opacity(v),
            ))
            .children(second)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, blank_lead, meant, ticks};

    #[test]
    fn a_choice_is_what_is_ticked_or_switched_not_an_act() {
        assert!(Entry::new("Wrap long lines", ()).checked(false).is_choice());
        assert!(Entry::new("Updated", ()).picked(true).is_choice());
    }

    #[test]
    fn a_menu_keeps_a_column_only_for_what_some_row_of_it_has() {
        let plain = vec![vec![Entry::new("Copy", ()), Entry::new("Paste", ())]];
        assert!(!ticks(&plain) && !blank_lead(&plain, &plain[0][0]));
        // A choice, on or off, gives the end its column and the start none.
        let choice = vec![
            plain[0].clone(),
            vec![Entry::new("Wrap", ()).checked(false)],
        ];
        assert!(ticks(&choice) && !blank_lead(&choice, &choice[1][0]));
        let glyphs = vec![vec![
            Entry::new("Copy", ()).icon("copy"),
            Entry::new("Paste", ()),
        ]];
        assert!(blank_lead(&glyphs, &glyphs[0][1]) && !blank_lead(&glyphs, &glyphs[0][0]));
        assert!(Entry::new("A source", ()).switch(false).is_choice());
        assert!(!Entry::new("Swap the sides", ()).is_choice());
    }

    #[test]
    fn what_is_typed_means_the_name_it_begins_before_a_word_of_one_before_a_part() {
        let names = ["web-payments", "payments-api", "Mobile shell", "repay"];
        let of = |typed: &str| meant(names.into_iter(), typed);
        assert_eq!(of("pay"), Some(1));
        assert_eq!(of("SHE"), Some(2));
        assert_eq!(of("epa"), Some(3));
        assert_eq!(of("web"), Some(0));
        assert_eq!(of("zzz"), None);
    }
}
