//! The page bar's contract (#71): one 44 px line over every page — the path ending in the item's id, each part above
//! it a way up; "‹ Inbox" while a page reached from another space is on screen; the page's view switch; its actions;
//! a request's public edge. The tab says what it shows and answers its clicks; the frame draws it.

use crate::{MenuItem, render};
use gpui::{AnyElement, App, Pixels, Point, Window, div, prelude::*};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// An action on the bar (#186): what it draws, its shorter form, and its row in the bar's `⋯` when the bar has no
/// room for it. Labels shorten first, then actions fold (#187).
pub struct BarAction {
    /// Its name among the page's actions: the width it was drawn at is kept by it.
    pub id: &'static str,
    pub element: AnyElement,
    /// Narrower, what it says in its tooltip: `Submit review` its icon, `Approve 1/2` without its key.
    pub short: Option<AnyElement>,
    /// Its row in `⋯`; `None` for one that never folds.
    pub fold: Option<MenuItem>,
    /// When it folds among the others: lower first, the last first among the same (#188).
    pub order: u8,
}

impl BarAction {
    /// One that never folds.
    pub fn new(id: &'static str, element: impl IntoElement) -> Self {
        Self {
            id,
            element: element.into_any_element(),
            short: None,
            fold: None,
            order: 0,
        }
    }

    /// Its shorter form, drawn before anything folds when the bar has no room for every label.
    pub fn short(self, element: impl IntoElement) -> Self {
        Self {
            short: Some(element.into_any_element()),
            ..self
        }
    }

    /// Its row in `⋯` when there is no room for it.
    pub fn folds(self, item: MenuItem) -> Self {
        Self {
            fold: Some(item),
            ..self
        }
    }

    /// When it folds among the others (`order`): a request's Merge first, then its Description, then its pipeline.
    pub fn fold_order(self, order: u8) -> Self {
        Self { order, ..self }
    }
}

/// The bar's widths as last drawn, in pixels (#186): kept by the tab, measured by the frame. What they leave the
/// actions decides which fold into `⋯`, the last first.
#[derive(Default)]
pub struct BarRoom {
    /// The whole bar.
    pub width: Cell<f32>,
    /// The page's view switch.
    pub view: Cell<f32>,
    /// Each action by its id, as last drawn on the bar; and its shorter form.
    pub actions: RefCell<HashMap<&'static str, f32>>,
    pub shorts: RefCell<HashMap<&'static str, f32>>,
    /// The room the path has in the window's header, as last drawn.
    pub avail: Cell<f32>,
    /// How many of the path's middle folders are folded into `…` (#16).
    pub folded: Cell<usize>,
    /// The faint count after a root's name gave way, the path having no room for both: the name is never cut for it
    /// (the owner, 2026-12-05: the Inbox clipped for "Nothing new").
    pub count_gone: Cell<bool>,
    /// The page the path was fitted for: another fits it again.
    page: RefCell<String>,
}

impl BarRoom {
    /// The bar is drawn for `page` (its space and title): the count comes back when it is another.
    pub fn page(&self, page: String) {
        if *self.page.borrow() != page {
            self.page.replace(page);
            self.count_gone.set(false);
        }
    }
}

/// A part of the path above the page.
pub struct Crumb {
    pub label: String,
    pub mono: bool,
    /// It goes up to its page.
    pub link: bool,
    /// A folder of Code: a click lists what is beside it, a right click its menu (#132, B).
    pub folder: bool,
    /// Its list is open.
    pub open: bool,
    /// A note for the agent waits on it: its dot.
    pub noted: bool,
    /// What is beside it, listed under it.
    pub list: Option<AnyElement>,
}

/// A page's own way back in the back button's slot (`BarParts::back`): `‹`, its tooltip's title and keys, what a click
/// does.
#[derive(Clone)]
pub struct BarBack {
    pub tip: &'static str,
    pub keys: &'static str,
    pub run: crate::Run,
}

/// Where you are: the path of the page on screen, in the window's header (Design round 66, A1: the window's header
/// says where you are, the page's holds its tabs and actions).
pub struct BarPath {
    /// What a page was reached from, in another space: "Back to !398", "Back to Inbox".
    pub from: Option<String>,
    /// The page's own way back, at the path's start (`BarParts::back`).
    pub back: Option<BarBack>,
    /// Its project's mark before the path, with its tooltip: a pinned page of another project shown where you are
    /// (Design round 49), which has no way back of its own.
    pub mark: Option<(AnyElement, String)>,
    /// The project heading the path, after the way back (Design's `payments-service › Merge requests › !398`, the
    /// project at the menu's head).
    pub project: Option<AnyElement>,
    /// Narrow: the path is ‹, one level up (#80).
    pub up: bool,
    pub crumbs: Vec<Crumb>,
    /// The page's title, with what its long hover says.
    pub title: AnyElement,
    /// The words of `title`, measured to see how many folders of the path fold into `…`.
    pub title_text: String,
    pub count: Option<String>,
    /// Its widths as last drawn: the room it has, how many folders folded.
    pub room: Rc<BarRoom>,
}

/// The page's own header, on the page: its tabs and its actions.
pub struct PageBar {
    /// Actions at its start, before the view, folding into `⋯` as the others do: a request's Description ▾ (#188).
    pub lead: Vec<BarAction>,
    pub view: Option<AnyElement>,
    pub actions: Vec<BarAction>,
    /// Rows only `⋯` holds, after the actions folded into it: Open in GitLab, Copy link. `⋯` shows only when an action
    /// folds, unless `more_shown`.
    pub more: Vec<MenuItem>,
    /// `⋯` shows though nothing folds: a plugin page's own rows (`BarParts::more`) are reached only there.
    pub more_shown: bool,
    /// Its widths as last drawn.
    pub room: Rc<BarRoom>,
    /// The hairline along the bar's foot while a read takes long (round 41), drawn over it.
    pub hairline: Option<AnyElement>,
    /// It heads a list's pane beside its preview (Design's `.lbar`): its tabs 16 in, 14 on a page.
    pub list: bool,
    /// Its actions are being set (Customize bar…, Design round 67 D1): framed in the accent, `⋯` with them.
    pub editing: bool,
}

/// What a click on the bar does.
pub trait BarHost {
    /// ‹ Inbox: back where the page was reached from.
    fn back(&self, window: &mut Window, cx: &mut App);
    /// ‹: one level up.
    fn up(&self, window: &mut Window, cx: &mut App);
    /// Crumb `n` clicked: up to its page.
    fn up_to(&self, n: usize, window: &mut Window, cx: &mut App);
    /// Folder crumb `n` clicked: what is beside it.
    fn folder(&self, n: usize, window: &mut Window, cx: &mut App);
    /// Crumb `n`'s right click, at `at`: a folder's menu, a request's; any other crumb has none.
    fn folder_menu(&self, n: usize, at: Point<Pixels>, window: &mut Window, cx: &mut App);
    /// `⋯` clicked: what folded into it, then `more`, a rule between, at `at`.
    fn menu(
        &self,
        at: Point<Pixels>,
        groups: Vec<Vec<MenuItem>>,
        window: &mut Window,
        cx: &mut App,
    );
}

/// Draws the bar and the path: the frame's.
pub trait BarRenderer {
    fn render(&self, bar: PageBar, host: Rc<dyn BarHost>) -> AnyElement;
    /// The path, for the window's header: it takes the room it is given there.
    fn path(&self, path: BarPath, host: Rc<dyn BarHost>) -> AnyElement;
}

/// The bar, drawn by the frame installed.
pub fn page_bar(bar: PageBar, host: Rc<dyn BarHost>, cx: &App) -> AnyElement {
    match render::renderer::<dyn BarRenderer>(cx) {
        Some(renderer) => renderer.render(bar, host),
        None => div().into_any_element(),
    }
}

/// The path, drawn by the frame installed.
pub fn page_path(path: BarPath, host: Rc<dyn BarHost>, cx: &App) -> AnyElement {
    match render::renderer::<dyn BarRenderer>(cx) {
        Some(renderer) => renderer.path(path, host),
        None => div().into_any_element(),
    }
}
