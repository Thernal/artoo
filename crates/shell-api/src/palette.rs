//! Search everywhere's window's contract (#52): its tabs, each named with what it found, the field, the rows grouped,
//! the foot with the tab's key; the same window picks a comparison's refs, a theme, a recent place, a bookmark, a face.
//! What it lists, what the field holds and what a row does are the tab's; the frame draws it.

use crate::render;
use gpui::{AnyElement, App, Rgba, SharedString, Window, div, prelude::*};
use std::rc::Rc;

/// A row of the list.
pub struct Row {
    /// The group it is listed under: a heading where it changes.
    pub group: SharedString,
    pub label: String,
    pub detail: String,
    /// Its key as it is now, none empty.
    pub key: String,
    /// A file's path: its icon before it (#95).
    pub icon: Option<String>,
    /// An icon by the kit's name before it, a command's or a place's (#192).
    pub glyph: Option<&'static str>,
    /// The dots after its words (#194).
    pub dots: Vec<Dot>,
    /// A file or a repository: its name, then its folder right after it, cut first.
    pub file: bool,
    /// A face, drawn in itself (#24).
    pub face: Option<SharedString>,
    /// A swatch before it: a ground and two lines, 0xRRGGBBAA (#204).
    pub swatch: Option<[u32; 3]>,
    /// The one in force: a check at its end (#204).
    pub checked: bool,
    /// An icon button on it while it is picked, with its sentence as tooltip; a click on it the host's `aside` (a
    /// theme's Edit, #204).
    pub aside: Option<(&'static str, SharedString)>,
    /// A state as a glyph before the end, its number beside it, its sentence as tooltip (a theme is light, its
    /// colours under 4.5:1).
    pub badge: Option<Badge>,
    pub wear: Wear,
}

/// What a row wears beyond its words: a monogram before them, a value at its end, the verb its ↵ does.
#[derive(Clone, Default)]
pub struct Wear {
    /// A monogram in place of a glyph: its letters and its hue (a plugin's).
    pub mark: Option<(String, Rgba)>,
    /// A setting's value in force, quiet at the row's end (`SF Pro`); empty for none.
    pub value: String,
    /// The row's tooltip, on a long hover (a plugin's name and owner); empty for none.
    pub tip: String,
    /// What ↵ does on it, as the foot says it (`install`); empty: `open`.
    pub verb: &'static str,
    /// Its detail says what it does: right after its name, in the text's face, cut first (a plugin's, Design round 91
    /// C1).
    pub about: bool,
    /// A person's face at the row's end, by their name (a request's author, Design round 91 D1); empty for none.
    pub author: String,
    /// Its detail in the code's font (a commit's id, Design round 91 D1).
    pub code: bool,
    /// The icon of the file at this path, its words not a file's name and folder (a file read in a request, its
    /// request at the row's end: Design round 91 D1).
    pub file_icon: Option<String>,
}

/// A row's state: a glyph by the kit's name, an optional number, and the sentence that says it.
#[derive(Clone)]
pub struct Badge {
    pub glyph: &'static str,
    pub number: Option<usize>,
    /// A word beside the glyph (`3/8`, `1.2k`), after its number.
    pub text: Option<SharedString>,
    pub tip: SharedString,
}

/// A dot after a row's words, as the menu's open rows wear them (#194).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dot {
    /// Comments not sent yet, in the agents' colour.
    Drafts,
    /// Something happened since it was last seen, in the accent.
    News,
}

/// A tab of search everywhere.
pub struct Tab {
    pub label: &'static str,
    /// What it found for the text.
    pub count: Option<usize>,
    pub lit: bool,
}

/// The window as the tab sees it.
pub struct PaletteView {
    pub title: Option<String>,
    /// Search everywhere's tabs.
    pub tabs: Option<Vec<Tab>>,
    /// `>` moved it to Actions: its mark before the field.
    pub actions: bool,
    pub field: AnyElement,
    /// What was typed: its words are marked in each row's label (the design's search, `Interface font`).
    pub query: String,
    pub rows: Vec<Row>,
    /// The row picked.
    pub at: usize,
    /// What it says when nothing is listed.
    pub empty: &'static str,
    /// The tab on with its key: "Files · ⌘P".
    pub foot: Option<String>,
    /// Dropped from a button rather than over the window's middle (#204): the button, in the window, and how tall
    /// the list may grow under it. It is narrow, its rows short, its groups counted, the field's keys at its right.
    pub under: Option<(gpui::Bounds<gpui::Pixels>, gpui::Pixels)>,
    /// The field's keys at its right, when dropped (`↑↓ preview ↵ esc`), and the sentence that is their tooltip.
    pub hint: Option<(&'static str, &'static str)>,
    /// The list's scroll, and whether it goes to the row picked (the keys moved it, or it opened).
    pub scroll: (gpui::ScrollHandle, bool),
    /// The tabs' sideways scroll, and whether it goes to the tab on (it changed): tabs that grow with plugins
    /// scroll when they do not fit (task management T8).
    pub tabs_scroll: (gpui::ScrollHandle, bool),
}

/// What a click on the window does.
pub trait PaletteHost {
    /// Row `ix`: what it does.
    fn run(&self, ix: usize, window: &mut Window, cx: &mut App);
    /// Outside it: it closes.
    fn close(&self, window: &mut Window, cx: &mut App);
    /// Tab `ix` of search everywhere.
    fn scope(&self, ix: usize, window: &mut Window, cx: &mut App);
    /// The word on row `ix` (`Row::aside`).
    fn aside(&self, ix: usize, window: &mut Window, cx: &mut App);
}

/// Draws the window: the frame's.
pub trait PaletteRenderer {
    fn palette(&self, view: PaletteView, host: Rc<dyn PaletteHost>) -> AnyElement;
}

/// The window, over everything, drawn by the frame installed.
pub fn palette(view: PaletteView, host: Rc<dyn PaletteHost>, cx: &App) -> AnyElement {
    match render::renderer::<dyn PaletteRenderer>(cx) {
        Some(renderer) => renderer.palette(view, host),
        None => div().into_any_element(),
    }
}
