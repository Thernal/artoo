//! The title bar's contract, the window's and never the page's (#70): the menu's fold, the project (or the tabs, in
//! Tabs mode), search, the items features put there, then Settings. Back and forward are a gesture on the page, ⌘[
//! and ⌘], and a mouse's side buttons: no ‹ › (Design round 67, C1). The tab says what it shows and
//! answers its clicks; the frame draws it.

use crate::render;
use gpui::{AnyElement, App, Pixels, Point, Window, div, prelude::*};
use std::rc::Rc;

/// What the title bar shows.
pub struct TitleBar {
    /// A repository is open: the menu's fold and search are drawn.
    pub open: bool,
    /// The project's name, after its mark; None in Tabs mode, where the tabs take its place (D21).
    pub project: Option<String>,
    /// The window's projects in the rail's order, the one on screen `active`: ⌃ + scroll over the mark steps through
    /// them, ⌃ held shows its neighbours, a click lists them (Design round 66 B1, B2). Empty in Tabs mode.
    pub projects: Vec<crate::tabs::TabInfo>,
    pub tabs: Option<AnyElement>,
    /// The menu of spaces is folded to icons.
    pub folded: bool,
    /// Narrow: search is its icon (#80).
    pub compact: bool,
    /// What features and the tab put before search: their items, the fetch, the refresh status.
    pub items: Vec<AnyElement>,
    /// Where you are: the page's path (`bar::page_path`), after the project (Design round 66, A1).
    pub path: Option<AnyElement>,
    /// Where the page's panel begins, from the window's left edge: the path starts above it when there is room.
    pub path_at: f32,
    /// Settings is open: the header says where you are and nothing else (Design round 66, A4).
    pub settings: bool,
    /// The tool stripe is at the window's right: the header ends over the page's end, the stripe's column empty
    /// above it (The Design's search field ends 4 inside the page).
    pub stripe: bool,
}

/// What a click on the title bar does.
pub trait TitleHost {
    fn fold(&self, window: &mut Window, cx: &mut App);
    /// The project's right click, the rail's menu, at `at`.
    fn project_menu(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App);
    /// A repository to open: the projects filtered as you type, a path, Browse (the menu's Add a project…, ⌘T).
    fn projects(&self, window: &mut Window, cx: &mut App);
    /// The project clicked: the window's projects, under it from `at` (Design round 66 B2).
    fn project_list(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let _ = at;
        self.projects(window, cx);
    }
    /// ⌃ + scroll over the project's mark: project `ix` of `projects` on screen (Design round 66 B1).
    fn switch_project(&self, ix: usize, window: &mut Window, cx: &mut App) {
        let _ = (ix, window, cx);
    }
    /// The project ⌘-clicked, at `at` (Design round 67, D2): the folders it lives in, each opening in Finder.
    fn folders(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let _ = (at, window, cx);
    }
    fn search(&self, window: &mut Window, cx: &mut App);
}

/// Draws the title bar: the frame's.
pub trait TitleRenderer {
    fn render(&self, bar: TitleBar, host: Rc<dyn TitleHost>) -> AnyElement;
}

/// The title bar, drawn by the frame installed.
pub fn title_bar(bar: TitleBar, host: Rc<dyn TitleHost>, cx: &App) -> AnyElement {
    match render::renderer::<dyn TitleRenderer>(cx) {
        Some(renderer) => renderer.render(bar, host),
        None => div().into_any_element(),
    }
}
