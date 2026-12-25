//! The welcome's contract (#54): the window with no repository open, in the app's own frame (The Design's 224) — the
//! repositories opened lately in the menu, the page an empty state with the ways in, a way's card in their place. Open a repository is the tab's (the folder picker), the other ways their owners'
//! (`Parts::ways`: connecting a host the hosts', cloning the shell's), each with its card; the frame draws the page
//! and the cards' frames, their fields' insides the owners'.

use crate::{Frame, render};
use gpui::{AnyElement, App, Window, div, prelude::*};
use std::path::PathBuf;
use std::rc::Rc;

/// What a press does.
pub type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// A way in besides opening a folder (`Parts::ways`): connect a host, clone from a URL. The ways are buttons after
/// Open in their `order`, each saying its title's first word (Clone, Connect); a click opens the way's card, drawn in
/// place of the buttons while it is open.
#[derive(Clone)]
pub struct Way {
    /// The element's id (`welcome-connect`).
    pub id: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    /// A word on it, under its title.
    pub text: &'static str,
    pub order: u32,
    /// A click on it: its card opened, its first field given the keyboard.
    pub go: Press,
    /// Its card while it is open.
    pub card: CardOf,
}

/// A way's card while it is open (`Way::card`), given the part's input that has the tab's keyboard; none while it
/// is closed.
pub type CardOf = Rc<dyn Fn(Option<&'static str>, &mut App) -> Option<Shown>>;

/// A way's card: its title and a word on it, its fields, what the last try said, Back and its button.
pub struct Card {
    pub title: &'static str,
    pub text: &'static str,
    pub fields: Vec<Field>,
    pub said: Option<(String, Tone)>,
    /// What stands at the start of its last line, before Back: Clone's `Into ~/Code` (Design round 73 B2).
    pub foot: Option<AnyElement>,
    /// Back, and esc in a field: the ways again.
    pub back: Press,
    /// Its button, with ↵: the element's id, its words, what it does.
    pub go: (&'static str, &'static str, Press),
}

/// What an open way shows in the buttons' place.
pub enum Shown {
    /// A card the frame draws.
    Card(Card),
    /// The owner's own, its buttons with it (signing in: Design round 98).
    Own(AnyElement),
}

/// How what a card says reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Under way, or what is being done.
    Muted,
    /// It worked.
    Good,
    /// It did not, and why.
    Bad,
}

/// A field of a card, under its label: one of the tab's inputs (`Input`), its box given the keyboard by a press.
pub struct Field {
    /// Its label over it; none for a card's one field (Clone's URL).
    pub label: &'static str,
    /// The glyph at the start of its box (Clone's `link`).
    pub glyph: Option<&'static str>,
    /// A link beside its label: the element's id, its words, what a click does (Create one ↗).
    pub link: Option<(&'static str, &'static str, Press)>,
    /// The element's id.
    pub id: &'static str,
    /// The part's input it is (`Input::id`).
    pub input: &'static str,
    /// Whether it has the keyboard.
    pub active: bool,
    /// What is inside its box: the kit's field.
    pub inside: AnyElement,
}

/// The page as the tab sees it.
pub struct Page {
    /// The ways its parts offer, in their order.
    pub ways: Vec<Way>,
    /// The way's card that is open, in place of the buttons, with its way's glyph.
    pub card: Option<(&'static str, Shown)>,
    /// The repositories opened lately, each with when it was last (Unix seconds; none when not known): the menu's.
    pub recent: Vec<(PathBuf, Option<i64>)>,
    /// What heads the menu, the tab's: Artoo with its menu, as a project heads it.
    pub head: Option<AnyElement>,
    /// The menu's width, as the window keeps it.
    pub menu: f32,
    /// The menu's foot, as the menu's: Plugins, its page beside the menu with no repository open, then Settings.
    pub feet: Vec<Foot>,
}

/// A row of the welcome's menu's foot (`Page::feet`).
pub struct Foot {
    /// The element's id.
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    /// Its page is the one beside the menu: lit (a click on it again: the welcome).
    pub on: bool,
    pub go: Press,
}

/// What a click on it does that is the tab's.
pub trait WelcomeHost {
    /// Open a repository: the folder picker.
    fn open(&self, window: &mut Window, cx: &mut App);
    /// A repository opened lately.
    fn recent(&self, path: PathBuf, window: &mut Window, cx: &mut App);
}

/// Draws the page: the frame's.
pub trait WelcomeRenderer {
    fn page(&self, page: Page, host: Rc<dyn WelcomeHost>, frame: Rc<dyn Frame>) -> AnyElement;
    /// The menu alone, beside a foot's page (Plugins) the tab draws.
    fn menu(&self, page: Page, host: Rc<dyn WelcomeHost>) -> AnyElement;
}

/// The page, drawn by the frame installed.
pub fn page(page: Page, host: Rc<dyn WelcomeHost>, frame: Rc<dyn Frame>, cx: &App) -> AnyElement {
    match render::renderer::<dyn WelcomeRenderer>(cx) {
        Some(renderer) => renderer.page(page, host, frame),
        None => div().into_any_element(),
    }
}

/// The welcome's menu alone, beside a foot's page, drawn by the frame installed.
pub fn menu(page: Page, host: Rc<dyn WelcomeHost>, cx: &App) -> AnyElement {
    match render::renderer::<dyn WelcomeRenderer>(cx) {
        Some(renderer) => renderer.menu(page, host),
        None => div().into_any_element(),
    }
}
