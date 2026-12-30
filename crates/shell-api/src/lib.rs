//! The shell's contract (#165 stage 4): what a feature adds to the window and asks of it, so a feature knows
//! this contract and never the shell, and the shell knows no feature.
//!
//! - **Actions** (`add_action`): a command's GPUI action, its words for ⌘K, the keys it ships with and where they
//!   apply, its item in the menu bar. ⌘K, the menu bar and Settings → Keyboard list what was offered, nothing
//!   else; the tab that has the keys runs one, or a feature through its parts (`Parts::actions`).
//! - **Parts** (`add_parts`): what a feature draws in every tab — an item in the title bar, a card over the
//!   window, a tool window on the right, rows in Settings, the views a snapshot run opens, a space's pages, the
//!   fields it types in (`Input`), its pieces of the item page on screen (`Piece`), its ways into the welcome with
//!   their cards (`welcome::Way`), its parts of Set up (`setup::Part`; the page the shell's, `setup::SetUp`) —,
//!   made for each tab with its `Frame`.
//! - **Settings' sections** (`add_settings_section`): a section's id, title and place in the left column; the window
//!   root draws its own, a feature's holds its parts' rows (`Parts::settings`), any owner's in their places.
//! - **Spaces** (`spaces::add`): a space's id, its row in the menu, its place there and the action that goes to it;
//!   the menu, its order in `layout.txt` and the keys that go to a space read what was offered.
//! - **Openers** (`openers::add`): what opens a kind of file in Code's file page in place of its text — a plugin's
//!   viewer of a Lottie animation, a font —, the first that claims a file by its path or its first bytes.
//! - **Editors** (`add_editor`): an editor Open in opens a file in at a line (`artoo_core::editor::Editor`), by
//!   its key, which Settings keeps; Artoo's three the frame's.
//! - **Pages**: the routes of some kinds and a space's own page, drawn by the feature that owns them. The shell
//!   keeps which is on screen — its history, esc's way up, the items open under a space, `nav.txt` — and says so
//!   (`Pages::show`); what a route's page one up is and what it belongs to the pages say (`parent`, `item`), and
//!   what the page bar says of it (`path`), and what the tab frames it as — a page of its own, a list, an item's
//!   screen, its islands with the keyboard (`screen`) —, its row in the menu while it is open (`row`), and what it is
//!   on the host — its link, or why none, and its words in ⌘K's Copy link to… (`link`, `called`). A feature opens one
//!   of its own through the `Frame` like any other.
//! - **Searches** (`Parts::searches`, `search`): a scope of search everywhere a feature offers in a tab — ⌘K's tab,
//!   its words, the action that opens it, what it finds for a text and the route each find opens (or, for what is
//!   no place, the owner's doing, run once ⌘K has closed); the All tab takes a few of each, or its own alone after
//!   its character (`#`, `@`). A list the same window shows alone (`Parts::lists`), opened by its own action
//!   (`Frame::search`): the themes to try, a comparison's refs. The window is the shell's in each tab
//!   (`search::SearchWindow`), handed what the parts offer; the keys it writes are the app's keymap's (`keys`).
//! - **`Frame`**: what a part asks of its tab: a toast, the error line, a redraw, the text selection, the places
//!   it has open, its tool window opened or closed, a menu at the pointer, the narrow tab's drawer closed, a
//!   route opened (or a space's own page, or a folder: `open_project`), a route kept among the places opened
//!   lately, a command's words as the tab says them, the tab's services.
//! - **`Services`**: what the features of a tab offer one another — a contract's handle (`Rc<dyn Code>`), by its
//!   type —, set by the feature that makes it as its parts are made, read by the others when they use it.
//!
//! What a `Frame` changes waits until the update under way is over, so a part asks for it from anywhere. What it
//! reads needs the tab free: the shell calls a part's hooks (`key`, `close`, `poll`, `opened`, the snapshot views)
//! from inside its own update, where reading the tab would panic, so a hook defers what reads it (`cx.defer`).
//! The part's views, listeners and tasks read it as they like.
//!
//! - **Render contracts** (`render`): the pieces of the frame the tab draws — the page bar (`bar`), the title bar (`title`), the window's tabs (`tabs`), the body's row, zen's strips and the splitters (`frame`), the stripe and a tool window (`tools`), the spaces' menu (`spaces`), search everywhere's window (`palette`), Settings' and the welcome's frames (`settings`, `welcome`), the keyboard card (`shortcuts`) — through a
//!   renderer the frame installs, so the tab knows this contract and never the frame's drawing.

pub mod bar;
pub mod frame;
pub mod issues;
pub mod keys;
pub mod links;
pub mod marks;
pub mod notices;
pub mod openers;
pub mod palette;
pub mod render;
pub mod search;
pub mod settings;
pub mod setup;
pub mod shortcuts;
pub mod spaces;
pub mod tabs;
pub mod title;
pub mod tools;
pub mod welcome;

use artoo_core::editor::Editor;
use artoo_core::git::WebRemote;
use artoo_core::route::Route;
use artoo_ui_kit::markdown::Selecting;
use gpui::{
    AnyElement, AnyView, App, Global, InteractiveElement, KeyDownEvent, MouseButton, Pixels, Point,
    Rgba, SharedString, Window,
};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// A command: the GPUI action that runs it, and where the developer finds it — in ⌘K by its words, on the keys it
/// ships with, in a menu of the menu bar. ⌘K, the menu bar and Settings → Keyboard list only what was offered.
/// Made with `Action::new` and its builders.
pub struct Action {
    /// A stable id (`updates.check`), its subject's (`review.wrap`): a setting may keep it. A second action of the
    /// same id is refused.
    pub id: &'static str,
    /// What runs it: the tab answers it, or the feature in each tab (`Parts::actions`). `keymap.txt` keeps it by
    /// its GPUI name's last part (`CheckForUpdates`), so a second action of that name is refused too.
    pub act: Box<dyn gpui::Action>,
    /// What ⌘K lists ("Check for updates"); none, it is not there.
    pub words: Option<&'static str>,
    /// What ⌘K's `Here` says on the page it acts on, when shorter than `words` ("Merge…", #192).
    pub here: Option<&'static str>,
    /// The icon its row in ⌘K wears, by the kit's name (`check`).
    pub icon: Option<&'static str>,
    /// Where ⌘K lists it, the lowest first; those of one order as they were offered.
    pub order: u16,
    /// The keys it ships with, each where it applies; Settings → Keyboard changes them.
    pub keys: Vec<Key>,
    /// Its item in the menu bar.
    pub menu: Option<InMenu>,
    /// The heading Settings → Keyboard lists it under (#193); the app's, `App`, unless it says.
    pub heading: Heading,
}

/// Settings → Keyboard's headings (#193), in their order: what moves, what comments, what finds, what shows, a
/// request's acts, and the app's — what fits none of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Heading {
    Move,
    Comment,
    Find,
    View,
    Requests,
    #[default]
    App,
}

impl Heading {
    /// Its words, as the page heads its rows.
    pub fn words(self) -> &'static str {
        match self {
            Heading::Move => "Move",
            Heading::Comment => "Comment",
            Heading::Find => "Find",
            Heading::View => "View",
            Heading::Requests => "Requests",
            Heading::App => "App",
        }
    }
}

/// Where ⌘K lists an action that does not say (`Action::order`): after Artoo's own.
pub const LATER: u16 = 1000;

impl Action {
    /// `act` under `id`, found nowhere yet: give it words, keys or a menu.
    pub fn new(id: &'static str, act: impl gpui::Action) -> Self {
        Self {
            id,
            act: Box::new(act),
            words: None,
            here: None,
            icon: None,
            order: LATER,
            keys: Vec::new(),
            menu: None,
            heading: Heading::App,
        }
    }

    /// Listed under `heading` in Settings → Keyboard (#193).
    pub fn heading(self, heading: Heading) -> Self {
        Self { heading, ..self }
    }

    /// In ⌘K by `words`.
    pub fn words(self, words: &'static str) -> Self {
        Self {
            words: Some(words),
            ..self
        }
    }

    /// Said `words` in ⌘K's `Here`, on the page it acts on.
    pub fn here(self, words: &'static str) -> Self {
        Self {
            here: Some(words),
            ..self
        }
    }

    /// Its row in ⌘K wears icon `name` (the kit's).
    pub fn icon(self, name: &'static str) -> Self {
        Self {
            icon: Some(name),
            ..self
        }
    }

    /// Where ⌘K lists it (`Action::order`).
    pub fn order(self, order: u16) -> Self {
        Self { order, ..self }
    }

    /// Shipped on `keys` (macOS's way, `cmd-alt-/`; the app puts them in this OS's terms) where `when` applies
    /// (`when::TAB`, …).
    pub fn key(mut self, keys: &'static str, when: &'static str) -> Self {
        self.keys.push(Key { keys, when });
        self
    }

    /// In `menu` by `words` ("Check for Updates…"), in its first group, after the items that say where.
    pub fn menu(self, menu: Menu, words: &'static str) -> Self {
        Self {
            menu: Some(InMenu {
                menu,
                words,
                group: 0,
                order: LATER,
                checked: None,
            }),
            ..self
        }
    }

    /// Its menu item's place: in group `group` (a rule between groups, the lowest first), at `order` in it.
    pub fn at(mut self, group: u16, order: u16) -> Self {
        if let Some(item) = &mut self.menu {
            item.group = group;
            item.order = order;
        }
        self
    }

    /// Its menu item a choice, checked while `on` says so (asked as the menus are set).
    pub fn checked(mut self, on: impl Fn(&App) -> bool + 'static) -> Self {
        if let Some(item) = &mut self.menu {
            item.checked = Some(Rc::new(on));
        }
        self
    }
}

/// A key an action ships with (`Action::key`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    /// macOS's way: `cmd-alt-/`, `shift-n`, `cmd-k cmd-s`.
    pub keys: &'static str,
    /// The key context it applies in (`when`).
    pub when: &'static str,
}

/// Where a key applies (`Action::key`): a key context's predicate.
pub mod when {
    /// Anywhere in the app, with a window or not.
    pub const APP: &str = "";
    /// In a tab, typing or not.
    pub const TAB: &str = "Workspace";
    /// In a tab while nothing types: bare letters and arrows.
    pub const NOT_TYPING: &str = "Workspace && !Typing";
    /// In a tab while no field has a caret of its own (↑ ↓ move it there).
    pub const NO_CARET: &str = "Workspace && !Caret";
    /// In a tab while neither ⌘K nor a field with a caret is up.
    pub const LISTS: &str = "Workspace && !Palette && !Caret";
    /// In ⌘K.
    pub const PALETTE: &str = "Palette";
    // A space's own keys: the tab's context says the space on screen (`space == tasks`), so a plugin binds its bare
    // letters to its space alone — `"Workspace && !Typing && space == tasks"` —, where they win over the app's.
}

/// An action's item in the menu bar (`Action::menu`).
pub struct InMenu {
    pub menu: Menu,
    /// Its words there ("Check for Updates…").
    pub words: &'static str,
    /// Its group: a rule between groups, the lowest first.
    pub group: u16,
    /// Where it stands in its group, the lowest first; those of one order as they were offered.
    pub order: u16,
    /// A choice: whether it is on, asked as the menus are set.
    pub checked: Option<Checked>,
}

/// Whether a menu item that is a choice is on (`InMenu::checked`).
pub type Checked = Rc<dyn Fn(&App) -> bool>;

/// A menu of the menu bar, in its order there. A feature adds items to them; the menus themselves are the
/// frame's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    /// Artoo's own menu: Settings… and Quit among it.
    App,
    File,
    Go,
    View,
    Help,
}

impl Menu {
    pub const ALL: [Menu; 5] = [Menu::App, Menu::File, Menu::Go, Menu::View, Menu::Help];

    /// Its title in the menu bar.
    pub fn title(self) -> &'static str {
        match self {
            Menu::App => "Artoo",
            Menu::File => "File",
            Menu::Go => "Go",
            Menu::View => "View",
            Menu::Help => "Help",
        }
    }
}

/// What a part asks of the tab it was made for. A change is made once the update under way is over; a read is
/// never made from a hook (see the crate's doc).
pub trait Frame {
    /// A toast at the foot of the window: news alone, or with a button (`Toast`).
    fn toast(&self, toast: Toast, cx: &mut App);

    /// The toasts whose button runs an action `over` picks go now: news another has taken in.
    fn drop_toasts(&self, over: Pick, cx: &mut App);

    /// The error line under the title bar.
    fn error(&self, text: SharedString, cx: &mut App);

    /// The tab drawn again: a part's card opened or closed by the part itself.
    fn redraw(&self, cx: &mut App);

    /// The tab's text selection, for text a part draws with the kit's markdown, so it is selected and copied
    /// as a comment's is; `None` once the tab is gone.
    fn selecting(&self, cx: &App) -> Option<Selecting>;

    /// What the tab has open, and had.
    fn places(&self, cx: &App) -> Places;

    /// Whether the side panel is on screen, beside the page or as the drawer over it, as the tab was last drawn.
    /// Read from anywhere: a key's handler, the tab's own drawing.
    fn side_shown(&self, cx: &App) -> bool;

    /// The side panel brought on screen, as a key into one of its lists asks: back beside the page when ⌘J hid it,
    /// as the drawer when the window has no room for it; nothing while it is on screen.
    fn show_side(&self, cx: &mut App);

    /// Opens a part's tool window by its id, or gives the open one the keyboard; `None` closes the one open.
    fn show_tool(&self, id: Option<&'static str>, cx: &mut App);

    /// Opens a part's tool window by its id, or closes it when it is the one open: the key that shows or hides it.
    fn toggle_tool(&self, id: &'static str, cx: &mut App);

    /// Whether tool window `id` has the keyboard: open, its zone the focused one, nothing over it, typing.
    fn tool_typing(&self, id: &str, cx: &App) -> bool;

    /// A part's input given the keyboard by its id (`Input::id`): a press in its field.
    fn take_keyboard(&self, id: &'static str, cx: &mut App);

    /// A part's input lets the keyboard go while it has it: a press outside its field.
    fn leave_keyboard(&self, id: &'static str, cx: &mut App);

    /// A menu at `at`, a rule between its groups; an item picked runs once the menu has closed.
    fn menu(&self, at: Point<Pixels>, groups: Vec<Vec<MenuItem>>, cx: &mut App) {
        self.titled_menu(at, groups.into_iter().map(|g| (None, g)).collect(), cx);
    }

    /// `menu` whose groups may have headings (a theme's Extends ▾: Extends, Your themes).
    fn titled_menu(
        &self,
        at: Point<Pixels>,
        groups: Vec<(Option<&'static str>, Vec<MenuItem>)>,
        cx: &mut App,
    );

    /// A menu of choices that stays open as they are made — a filter's, a list's Group or Display (the owner,
    /// 2026-12-30) —, until a press outside it or esc; an item that is no choice (`MenuItem::checked`, `switch`) closes
    /// it as ever. `items` is asked once the update under way is over, and again with each frame: it reads what is in
    /// force then.
    fn live_menu(&self, at: Point<Pixels>, items: LiveItems, cx: &mut App);

    /// The side panel's drawer closed, when the tab is narrow and it is open.
    fn close_drawer(&self, cx: &mut App);

    /// Route `route` opened: on screen in its space, kept in the history, shown by the pages of its kind, as the tab
    /// opens one itself (the item's place in it put back, the request on a branch read). One no pages draw says so in
    /// a toast.
    fn open(&self, route: Route, cx: &mut App);

    /// Closes open item `item` without asking its part first (`Parts::closing`): the part asked, and the answer was
    /// yes (#260).
    fn close_item(&self, item: Route, cx: &mut App);

    /// Open item `item`'s row in the menu becomes a field with its name, as Rename… or a double click on it does: a
    /// page's own Rename… in its bar's `⋯` (#260).
    fn rename_item(&self, item: Route, cx: &mut App);

    /// Folder `path` opened in this tab (a repository, or a folder Code reads), or the tab that has it already
    /// brought on screen: a clone that landed, the welcome's.
    fn open_project(&self, path: std::path::PathBuf, cx: &mut App);

    /// Space `space`'s own page opened (`code`: the project's).
    fn open_space(&self, space: &'static str, cx: &mut App);

    /// Settings opened at section `id`, one offered with `add_settings_section` (an empty list's `Set up…`, #185).
    fn open_settings(&self, id: &'static str, cx: &mut App);

    /// Space `space` gone to, as its row in the menu goes: the page it was left on, its own page when it is on
    /// screen already; what the project lacks for it said instead, when it lacks something.
    fn go_space(&self, space: &'static str, cx: &mut App);

    /// Search everywhere opened on scope `id` (`Search`), or the window on list `id` alone (`List`), as their
    /// actions open them.
    fn search(&self, id: &'static str, cx: &mut App);

    /// List `id` (`List`) dropped from `under`, the button that opens it, in the window (a theme row's, #204).
    fn search_under(&self, id: &'static str, under: gpui::Bounds<gpui::Pixels>, cx: &mut App);

    /// The words command `id` (an `Action`'s) says in ⌘K as the tab stands, when they are not its own: Copy link
    /// naming what is on screen, Pin tab saying Unpin on a pinned one.
    fn command_words(&self, id: &'static str, cx: &App) -> Option<String>;

    /// The commands of the page on screen by their ids (`Action::id`), its acts first: what ⌘K lists as `Here`
    /// before anything is typed (#192). Empty: ⌘K's first commands.
    fn here(&self, cx: &App) -> Vec<&'static str>;

    /// Route `route` kept first among the places opened lately (⌘K lists them).
    fn remember(&self, route: Route, cx: &mut App);

    /// What the tab's features offer one another.
    fn services(&self) -> Rc<Services>;

    /// A space's own page as a list beside a preview, in the tab's frame: the list at the width the developer
    /// gave it, bordered while it has the keyboard, its handle, the preview beside; narrow, the list alone. Asked
    /// from a page's own drawing, never from inside the tab's update.
    fn list_page(&self, list: AnyElement, preview: AnyElement, cx: &mut App) -> AnyElement;

    /// What is typed in the page bar's filter of a space's list (⌘F).
    fn filter(&self, cx: &App) -> String;

    /// The width of a space's list, as the developer gave it (`list_page`), for a page drawn as one while it
    /// waits.
    fn list_width(&self, cx: &App) -> f32;

    /// The handle beside a space's list (`list_page`), for a page that draws its list itself: it widens or
    /// narrows the list, a double click setting it back. Asked from a page's own drawing.
    fn list_handle(&self, cx: &mut App) -> AnyElement;

    /// The page's header as the head of a list a page draws itself (`list_page` puts it there for its own): its
    /// tabs and actions over the list, the preview's own head on its line (Design round 72 A2). None when the
    /// header is over the page; asked once, from a page's own drawing.
    fn list_head(&self, cx: &mut App) -> Option<AnyElement>;

    /// What the route on screen is of, a part's piece (`Slot::Identity`), folding away in zen; none while no diff
    /// is shown. Asked from a page's own drawing.
    fn identity(&self, cx: &mut App) -> Option<AnyElement>;

    /// The parts' pieces in `slot` for the route on screen, in their order. Asked from a page's own drawing.
    fn pieces(&self, slot: Slot, cx: &mut App) -> Vec<AnyElement>;

    /// The first part's piece in `slot` for the route on screen. Asked from a page's own drawing.
    fn piece(&self, slot: Slot, cx: &mut App) -> Option<AnyElement>;

    /// A page of its own stands in the diff's place (a new merge request being written), so what sits over the diff
    /// should keep small. Cheap: no piece is built.
    fn instead_shown(&self, _cx: &App) -> bool {
        false
    }

    /// What the shell puts on the diff's column. Asked from a page's own drawing.
    fn chrome(&self, cx: &mut App) -> Chrome;

    /// The side panel's list with the keyboard, if one has it, and the mark its title wears then (` · ⌃2`). Asked
    /// from a view's own drawing.
    fn list_zone(&self, cx: &mut App) -> Option<(ListZone, SharedString)>;

    /// The part's input with the keyboard, by its id (`Input::id`). Asked from a view's own drawing.
    fn typing(&self, cx: &mut App) -> Option<&'static str>;

    /// The route on screen; `None` on a space's own page. Asked from a view's own drawing.
    fn route(&self, cx: &App) -> Option<Route>;

    /// The item page's section on screen when it is a page of its own; `None` on its changes. Asked from a view's
    /// own drawing.
    fn item_tab(&self, cx: &App) -> Option<ItemTab>;
}

/// An item page's section that is a page of its own (#73, #74); its changes are the review's item page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemTab {
    /// A request's Overview.
    Overview,
    /// A request's or a branch's Commits.
    Commits,
    /// A branch's commit's Overview: its message as a page, the side panel kept beside it.
    CommitOverview,
}

/// A list of the side panel the keyboard can be in, each with its keys (⌃2, ⌃3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListZone {
    /// The commits: a branch's, or a comparison's own.
    Commits,
    /// The changed files.
    Files,
}

/// What the shell puts on an item page's diff column (`Frame::chrome`).
pub struct Chrome {
    /// The column's border: whether the keyboard works in the diff.
    pub border: Rgba,
    /// A menu is open (View ▾'s among them).
    pub menu_open: bool,
    /// The file as a page, where the review shows it so, with the tab's pins on it.
    pub alone: Option<AnyElement>,
    /// Zen shows one file at a time.
    pub zen_one: bool,
    /// The part's input with the keyboard, by its id (`Input::id`).
    pub typing: Option<&'static str>,
    /// The page has a side panel: whether it is shown (⌘J), for the diff toolbar's toggle.
    pub side: Option<bool>,
}

/// What the features of one tab offer one another, by type: a contract's handle, `Rc<dyn …>`.
#[derive(Default)]
pub struct Services(RefCell<HashMap<TypeId, Box<dyn Any>>>);

impl Services {
    /// `handle` offered, in place of the one of its type there was.
    pub fn set<T: Clone + 'static>(&self, handle: T) {
        self.0
            .borrow_mut()
            .insert(TypeId::of::<T>(), Box::new(handle));
    }

    /// The handle of type `T`, when a feature offers one.
    pub fn get<T: Clone + 'static>(&self) -> Option<T> {
        self.0
            .borrow()
            .get(&TypeId::of::<T>())?
            .downcast_ref()
            .cloned()
    }
}

/// News at the foot of the window, raised through the `Frame` by the feature it is about, which says what it
/// reads and when it gives way; the tab only shows it. Its button runs an action — its id and its fields, as a
/// route is a kind and its fields — that the tab answers: the tab's own, or a part's (`Parts::actions`; one
/// without fields, as `Run` is not handed the action).
pub struct Toast {
    /// What it says of `count` things.
    pub say: Rc<dyn Fn(usize) -> String>,
    /// How many things it tells of: a toast whose button runs the same action, still showing, goes, its count
    /// added to this one's.
    pub count: usize,
    /// Its button: its words ("Review") and the action it runs.
    pub button: Option<(&'static str, Box<dyn gpui::Action>)>,
    /// A second button after the first (Show, then Stop listening); only with a first.
    pub second: Option<(&'static str, Box<dyn gpui::Action>)>,
    /// With a button, the tag it also goes to the system's notifications under while no window of Artoo's is in
    /// front, the newer replacing the older; a click there runs the button.
    pub system: Option<String>,
    /// A notice's kind (`notices`, #196): its switches say whether it shows as a toast and goes to the system, and
    /// it says its source's name first (#198). None: feedback, shown as it is.
    pub kind: Option<&'static str>,
    /// What it is about, under what happened (#198): `PAY-412 Refund rounds down on partial captures`.
    pub about: Option<String>,
    /// Drawn as one flat line (a chat that began listening): no source, no ⋯, no ✕.
    pub flat: Option<artoo_ui_kit::toast::Flat>,
    /// The tone its mark's glyph says (`Success`, `Warning`); none: news is `Info`.
    pub tone: Option<artoo_ui_kit::toast::Tone>,
    /// Who raised it, said first and bold, for a toast of no kind (`GitLab · Connected as @you`).
    pub source: Option<String>,
    /// Facts in the body's place (`Connected as`: the way in, its scope, its days).
    pub facts: Vec<artoo_ui_kit::toast::Fact>,
}

/// Which toasts go (`Frame::drop_toasts`): those whose button runs an action it picks.
pub type Pick = Box<dyn Fn(&dyn gpui::Action) -> bool>;

impl Toast {
    /// News alone.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            say: Rc::new(move |_| text.clone()),
            count: 1,
            button: None,
            second: None,
            system: None,
            kind: None,
            about: None,
            flat: None,
            tone: None,
            source: None,
            facts: Vec::new(),
        }
    }

    /// Said by `source` (`GitLab`), first and bold.
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Said with `tone`'s glyph on its mark.
    pub fn tone(mut self, tone: artoo_ui_kit::toast::Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// A good thing done: the success glyph.
    pub fn success(self) -> Self {
        self.tone(artoo_ui_kit::toast::Tone::Success)
    }

    /// Facts under what happened, in the body's place.
    pub fn facts(mut self, facts: Vec<artoo_ui_kit::toast::Fact>) -> Self {
        self.facts = facts;
        self
    }

    /// Drawn as one flat line, its face, words, branch and buttons side by side.
    pub fn flat(mut self, flat: artoo_ui_kit::toast::Flat) -> Self {
        self.flat = Some(flat);
        self
    }

    /// With a second button after the first, saying `words`, running `act`; without a first it shows nothing.
    pub fn second_button(mut self, words: &'static str, act: impl gpui::Action) -> Self {
        self.second = Some((words, Box::new(act)));
        self
    }

    /// With a button saying `words`, running `act`.
    pub fn button(mut self, words: &'static str, act: impl gpui::Action) -> Self {
        self.button = Some((words, Box::new(act)));
        self
    }

    /// About `count` things, `say` wording however many it ends up telling of.
    pub fn counted(mut self, count: usize, say: impl Fn(usize) -> String + 'static) -> Self {
        self.count = count;
        self.say = Rc::new(say);
        self
    }

    /// To the system's notifications as well, under `tag`.
    pub fn system(mut self, tag: impl Into<String>) -> Self {
        self.system = Some(tag.into());
        self
    }

    /// A notice of kind `id` (`notices::Kind::id`): shown and sent as its switches say.
    pub fn kind(mut self, id: &'static str) -> Self {
        self.kind = Some(id);
        self
    }

    /// About `item`, said under what happened.
    pub fn about(mut self, item: impl Into<String>) -> Self {
        self.about = Some(item.into());
        self
    }
}

impl From<&str> for Toast {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Toast {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

/// What a menu that stays open lists (`Frame::live_menu`).
pub type LiveItems = Rc<dyn Fn(&App) -> Vec<Vec<MenuItem>>>;

/// An item of a menu a part opens (`Frame::menu`).
#[derive(Clone)]
pub struct MenuItem {
    pub label: String,
    /// Its keys, said at its end (`⌘W`).
    pub key: &'static str,
    /// `Some` for a choice: whether it is on.
    pub checked: Option<bool>,
    /// What it does; `None` for one shown dimmed, its label saying why.
    pub run: Option<Run>,
    /// A glyph before the label (Lucide, by name).
    pub icon: Option<&'static str>,
    /// A quieter line under the label.
    pub under: Option<String>,
    /// Quiet words before the end's glyphs (`@you`).
    pub quiet: Option<String>,
    /// A switch at the end: whether it is on.
    pub switch: Option<bool>,
    /// A glyph at the end with its sentence as the tooltip (a check on what is always on).
    pub note: Option<(&'static str, String)>,
    /// The row's tooltip: a title and a line.
    pub tip: Option<(String, String)>,
    /// A second menu in groups, opened beside the row on hover (Move to ▸); empty for none.
    pub subs: Vec<Vec<MenuItem>>,
}

impl MenuItem {
    pub fn new(label: impl Into<String>, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            label: label.into(),
            key: "",
            checked: None,
            run: Some(Rc::new(run)),
            icon: None,
            under: None,
            quiet: None,
            switch: None,
            note: None,
            tip: None,
            subs: Vec::new(),
        }
    }

    /// One that cannot be picked here, its label saying why (`Close — pinned`).
    pub fn off(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            key: "",
            checked: None,
            run: None,
            icon: None,
            under: None,
            quiet: None,
            switch: None,
            note: None,
            tip: None,
            subs: Vec::new(),
        }
    }

    pub fn icon(self, icon: &'static str) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    pub fn under(self, under: impl Into<String>) -> Self {
        Self {
            under: Some(under.into()),
            ..self
        }
    }

    pub fn quiet(self, quiet: impl Into<String>) -> Self {
        Self {
            quiet: Some(quiet.into()),
            ..self
        }
    }

    pub fn switch(self, on: bool) -> Self {
        Self {
            switch: Some(on),
            ..self
        }
    }

    pub fn note(self, icon: &'static str, tip: impl Into<String>) -> Self {
        Self {
            note: Some((icon, tip.into())),
            ..self
        }
    }

    pub fn tip_two(self, title: impl Into<String>, line: impl Into<String>) -> Self {
        Self {
            tip: Some((title.into(), line.into())),
            ..self
        }
    }

    pub fn key(self, key: &'static str) -> Self {
        Self { key, ..self }
    }

    /// A second menu of `groups`, opened beside the row while the pointer is on it.
    pub fn subs(self, groups: Vec<Vec<MenuItem>>) -> Self {
        Self {
            subs: groups,
            ..self
        }
    }

    pub fn checked(self, on: bool) -> Self {
        Self {
            checked: Some(on),
            ..self
        }
    }
}

/// What a tab has open, and had: what a part names it by, or leaves out of what it sends.
#[derive(Clone, Default)]
pub struct Places {
    /// The repository open in it.
    pub root: Option<PathBuf>,
    /// The project's main working tree, whatever worktree of it is open.
    pub project: Option<PathBuf>,
    /// The repositories opened before.
    pub recent: Vec<PathBuf>,
    /// The repository's address on the web.
    pub web: Option<WebRemote>,
    /// The host `web` is on, without the scheme.
    pub host: Option<String>,
}

/// What a part does when the shell asks it (a card closed, polled, a snapshot view opened).
pub type Hook = Rc<dyn Fn(&mut App)>;

/// A key an open card takes.
pub type OnKey = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

/// An item in the title bar, beside the fetch and the status.
pub struct TitleItem {
    /// A stable id (`updates`): what its right click's Hide keeps (#205).
    pub id: &'static str,
    /// Its name in Settings → Appearance's list of what is hidden.
    pub name: &'static str,
    pub view: AnyView,
    /// Whether it is shown now: one that is not takes no room.
    pub shown: Rc<dyn Fn(&App) -> bool>,
}

/// A card over the window. While it is open it is drawn above the tab and has the keys.
pub struct Overlay {
    pub view: AnyView,
    /// Whether it is open; the part sets it, the shell reads it.
    pub open: Rc<Cell<bool>>,
    /// A key while it is open (Escape included, should it close itself).
    pub key: OnKey,
    /// Closes it: Escape, when the card did not take it.
    pub close: Hook,
    /// Asked on each frame of a tab that is not busy (nothing being written, no card up): a card that opens on
    /// its own (a newer version found) opens here.
    pub poll: Option<Hook>,
}

/// A tool window on the right: its icon in the stripe of the spaces it is in, its window beside the page once
/// opened. Typed keys go to it while it has the keyboard and says it is typing.
pub struct Tool {
    /// A stable id (`report`): the layout keeps the window open by it.
    pub id: &'static str,
    /// The stripe's icon (`flag`).
    pub icon: &'static str,
    /// The icon's long hover ("Report a problem  ⌥⌘/").
    pub tip: &'static str,
    /// The window's title; the shell draws it with the close button.
    pub title: &'static str,
    /// The title when it names more than `title`, asked as the window and its icon are drawn: the repository's
    /// search says which repository (`Search in payments-service`), and so does its icon's tip, before its key.
    pub heading: Option<OnHeading>,
    /// The spaces it is in, by their names (`code`, `branches`, `requests`, `inbox`); none, every one.
    pub spaces: &'static [&'static str],
    /// The spaces it is not in, of those `spaces` lets in: none for a window in every space but one.
    pub not_in: &'static [&'static str],
    /// Only while a page is on screen, not on its space's own page (a request's Discussions).
    pub on_pages: bool,
    /// Its icon in the stripe: a window you work in (Discussions, Agents). Off, it opens by its action alone (Help →
    /// Report a Problem…, ⌘K, #195).
    pub stripe: bool,
    /// Where its icon stands in the stripe: the lowest first, those of one order as their features were
    /// installed. What is about the page (Outline, Discussions) comes before what is in every space.
    pub order: u16,
    /// What its icon in the stripe says, asked as the stripe is drawn.
    pub badge: Option<OnBadge>,
    /// What is said after the title, asked as the window is drawn; none, its badge's words while it counts.
    pub count: Option<OnCount>,
    /// What is under the title: a body that scrolls itself and its foot, if it has one (the kit's
    /// `controls::tool_foot`).
    pub view: AnyView,
    /// As it opens, before its window is drawn: a picture of the window taken now does not show it.
    pub opened: Hook,
    /// As it closes, or another window takes its place: what it keeps only while open goes (the search's reads).
    pub closed: Hook,
    /// Whether it takes typed keys while it has the keyboard; the part sets it, the shell reads it.
    pub typing: Rc<Cell<bool>>,
    /// A typed key while it has the keyboard.
    pub key: OnKey,
    /// A window that lists: ↑ ↓ ↵ while it has the keyboard, ⌫ while it is open, as the shell's lists take them.
    pub list_key: Option<OnListKey>,
    /// The level open under its list, asked as the window is drawn (Design round 68, A1): its head holds it.
    pub level: Option<OnLevel>,
    /// What its head holds before the close button, asked as the window is drawn (Design round 68, A1: New report).
    pub actions: Option<OnActions>,
    /// Its own head in place of the title, the count and a level, asked as the window is drawn: the Agents window's
    /// open chat — its agent, its title and ▾, its ⋯ (Design round 75 D1). None, the title.
    pub head: Option<OnHead>,
}

/// A tool window's own head (`Tool::head`), asked as it is drawn: it reads its own state, never the tab.
pub type OnHead = Rc<dyn Fn(&App) -> Option<AnyElement>>;

/// A tool window's head's actions (`Tool::actions`), asked as it is drawn: it reads its own state, never the tab.
pub type OnActions = Rc<dyn Fn(&App) -> Vec<AnyElement>>;

/// A level of a tool window open under its list (Design round 68, A1): the head reads the window's title, then its name,
/// as the page bar's path does (no ‹ anywhere: the owner, 2026-12-20); a click on the title, two fingers swiped right
/// over the window, or ⌘[ while it has the keyboard, goes back.
pub struct Level {
    pub name: String,
    /// A glyph before its name (`message` for a general discussion).
    pub icon: Option<&'static str>,
    /// Its name is a place, `LoginScreen.kt:31`: in the code face, cut in its middle, its file's icon before it where
    /// `icon` is none.
    pub place: bool,
    pub back: Rc<dyn Fn(&mut App)>,
}

/// The level a tool window has open (`Tool::level`), asked as it is drawn: it reads its own state, never the tab.
pub type OnLevel = Rc<dyn Fn(&App) -> Option<Level>>;

/// What a tool window's icon says, asked as the stripe is drawn: while the tab draws, so it reads its own state and
/// never the tab (through a host or otherwise).
pub type OnBadge = Rc<dyn Fn(&App) -> Badge>;

/// A tool window's title when it names more (`Tool::heading`), asked as the window and the stripe are drawn: it
/// reads its own state and never the tab.
pub type OnHeading = Rc<dyn Fn(&App) -> Option<String>>;

/// What a tool window says after its title (`Tool::count`), asked as the window is drawn: while the tab draws, so
/// it reads its own state and never the tab.
pub type OnCount = Rc<dyn Fn(&App) -> Option<String>>;

/// What a tool window's icon in the stripe says (`Tool::badge`).
pub struct Badge {
    /// A count on the icon, in `color`; none at 0.
    pub count: usize,
    pub color: Rgba,
    /// What it counts, in the icon's long hover ("3 drafts").
    pub what: String,
    /// Drawn under the icon (the agents': a dot for each chat listening).
    pub under: Option<AnyElement>,
}

/// A key the shell's lists answer, given to a tool window that lists (`Tool::list_key`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListKey {
    Up,
    Down,
    /// ↵: the row picked acted on.
    Enter,
    /// ⌫: the row picked deleted.
    Delete,
    /// E, while the tool window has the keyboard: what it shows as done marked so (the Agents window's "Done  E",
    /// Design round 75 D3). Elsewhere E is the page's.
    Done,
}

/// A key a tool window that lists takes; whether it took it.
pub type OnListKey = Rc<dyn Fn(ListKey, &mut App) -> bool>;

/// A field a part draws that takes typed keys (#168). One input at a time has the keyboard, a part's as the tab's
/// own: one opened since the last look takes it, and so does a press in its box; a press outside it, another page
/// or esc lets it go, its text kept.
pub struct Input {
    /// A stable id (`branches.search`).
    pub id: &'static str,
    /// Whether it is open, with the keyboard or not.
    pub open: Rc<dyn Fn(&App) -> bool>,
    /// A key while it has the keyboard, and what came of it. The shell calls it from inside its own update.
    pub key: OnType,
    /// It let the keyboard go: one left empty closes.
    pub left: Hook,
    /// The text selected in it, for Copy.
    pub selected: Selected,
    /// ↑ ↓ are its own while it has the keyboard: they move its caret or what it points at.
    pub caret: Rc<dyn Fn(&App) -> bool>,
}

/// `el` as the box of a part's input `id` (`Input::id`): a press in it gives the input the keyboard, one outside
/// takes it away.
pub fn input_box<E: InteractiveElement>(el: E, id: &'static str, frame: &Rc<dyn Frame>) -> E {
    let (take, leave) = (frame.clone(), frame.clone());
    el.on_mouse_down(MouseButton::Left, move |_, _, cx| {
        take.take_keyboard(id, cx)
    })
    .on_mouse_down_out(move |_, _, cx| leave.leave_keyboard(id, cx))
}

/// A snapshot view a part opens (`Parts::snapshots`), given what followed its name's `:` (`""` for none).
pub type Snap = Rc<dyn Fn(&str, &mut App)>;

/// A key typed in a part's input (`Input::key`).
pub type OnType = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App) -> Typed>;

/// The text selected in a part's input (`Input::selected`).
pub type Selected = Rc<dyn Fn(&App) -> Option<String>>;

/// What a key typed in a part's input came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Typed {
    /// Taken, or not one it takes: it keeps the keyboard.
    Kept,
    /// Esc: it lets the keyboard go.
    Leave,
}

/// Where a part's piece of an item page goes (`Piece`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    /// Over the page, saying what it is of: the first part's that has one for the route.
    Identity,
    /// At the top of the diff's column (the file's pane, or what stands in the diff's place), over what the shell
    /// puts there: every part's that has one, in their order.
    DiffTop,
    /// On the left of the diff's toolbar, saying which range is shown: the first part's that has one.
    DiffBar,
    /// Under the diff's toolbar, over the files: every part's that has one, in their order (a request's Changes since
    /// the version you viewed, Design round 87, D1).
    UnderBar,
    /// Over the diff's column, under the identity: every part's that has one, in their order.
    OverDiff,
    /// Over the diff's rows, painted last: every part's that has one, in their order.
    OverRows,
    /// In the diff's place, instead of the file's pane: the first part's that has one.
    Instead,
}

/// A piece of the item page on screen a part draws in a slot (#165 I5c): for the route on screen, or nothing. The
/// shell calls it from inside its own update, as it does a hook, so what it would ask the `Frame` it is handed.
pub struct Piece {
    /// A stable id (`branches.line`).
    pub id: &'static str,
    pub slot: Slot,
    pub draw: Draw,
}

/// What a piece draws for a route (`Piece::draw`).
pub type Draw = Rc<dyn Fn(&Route, &Drawing, &mut App) -> Option<AnyElement>>;

/// What the shell hands a piece as it draws it: what the piece cannot ask the `Frame` while it is drawn.
pub struct Drawing {
    /// The tab's text selection (`Frame::selecting`).
    pub selecting: Selecting,
    /// The repository's address on the web (`Places::web`).
    pub web: Option<WebRemote>,
    /// The filter of the list on screen (`Frame::filter`).
    pub filter: String,
    /// The part's input with the keyboard, by its id (`Input::id`).
    pub typing: Option<&'static str>,
}

/// What runs an action in a tab.
pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// A space's pages a feature draws in one tab: the routes of its kinds, and the space's own page when none of
/// them is on screen.
pub struct Pages {
    /// The space they are in, by its id (`code`).
    pub space: &'static str,
    /// The kinds of route they draw (`code.file`).
    pub kinds: &'static [&'static str],
    /// The page one up from a route of theirs, where esc goes and the bar's path leads; none when that is the
    /// space's own page.
    pub parent: fn(&Route) -> Option<Route>,
    /// What a route of theirs belongs to, which stays open under the space in the menu once it was seen: a
    /// request, a branch. A route as well — the item's own page, or a key no page draws (two refs compared, either
    /// way round), whose page is the one it was left on. None: nothing stays open (a file read in Code).
    pub item: fn(&Route) -> Option<Route>,
    /// What the page bar says of a route of theirs: the path above it, its name and its long hover (`PagePath`).
    pub path: PathOf,
    /// What the tab frames a route of theirs as, or the space's own page (`None`): its islands with the keyboard,
    /// what goes beside it and over it (`Screen`).
    pub screen: fn(Option<&Route>) -> Screen,
    /// The menu's row of what is open of theirs under the space (`ItemRow`).
    pub row: RowOf,
    /// What a route of theirs is, or the space's own page (`None`), in ⌘K's Copy link to… (`this merge request`).
    pub called: fn(Option<&Route>) -> &'static str,
    /// A route of theirs, or the space's own page, on the host (`LinkOf`).
    pub link: LinkOf,
    /// The page on screen.
    pub view: AnyView,
    /// The panel beside it (Code's tree, an item's side panel) for the route on screen, at the width given; the
    /// shell puts it where the side panel goes, over the page in a drawer when the tab is narrow. None beside an
    /// item's section that is a page of its own (`ItemTab`).
    pub side: Option<Side>,
    /// What is on screen now: a route of theirs, or the space's own page (`None`); `true` when it was just opened
    /// (a click, a link), so what it shows is read anew, `false` when it was gone back to or kept from before.
    /// The shell says it from inside its own update (see the crate's doc).
    pub show: Show,
    /// ↑ ↓ and ↵ on the space's own page when it is a list the tab does not step itself (a plugin's): none where
    /// the page takes no keys.
    pub keys: Option<ListKeys>,
    /// The commands ⌘K lists as `Here` on a route of theirs or the space's own page (`None`), by their ids
    /// (`Action::id`), before anything is typed (#192); none where the app's own Here stands.
    pub here: Option<HereOf>,
    /// What the page bar holds besides the path on a route of theirs or the space's own page (`None`), where the tab
    /// has nothing of its own to put there (a plugin's space): its view switch, its filter, its actions.
    pub bar: Option<BarOf>,
}

/// A space's pages' commands for ⌘K's Here (`Pages::here`). Called as ⌘K opens: it reads the feature's own state.
pub type HereOf = Rc<dyn Fn(Option<&Route>, &App) -> Vec<&'static str>>;

/// What a space's pages put in the page bar (`Pages::bar`), called as the tab draws its bar: it reads the feature's
/// own state, never the tab, and a click on what it draws goes to the feature's own entities or through the `Frame`.
pub type BarOf = Rc<dyn Fn(Option<&Route>, &mut App) -> Option<BarParts>>;

/// What a space's pages put in the page bar (`BarOf`): each part the tab draws where its own go.
#[derive(Default)]
pub struct BarParts {
    /// The space's own page's path and name (`Tasks › Payments`), where its root would say the space's name alone.
    pub path: Option<PagePath>,
    /// The view switch after the title: `Mine 4 · All 14` and the people beside.
    pub view: Option<AnyElement>,
    /// The list's filter, by its placeholder (`Filter`): the tab draws it and takes ⌘F for it, its words read with
    /// `Frame::filter`; its page says `Screen::List`.
    pub filter: Option<&'static str>,
    /// The filter's field drawn only while ⌘F has it or it holds words: ⌘F is the way to it (the owner, 2026-11-26,
    /// of Tasks' `Filter issues`).
    pub filter_on_keys: bool,
    /// The actions, the primary one last, each folding into `⋯` as the tab's own do.
    pub actions: Vec<bar::BarAction>,
    /// Rows only `⋯` holds, after the actions folded into it; with any, `⋯` shows though nothing folds.
    pub more: Vec<MenuItem>,
}

/// ↑ (`false`) or ↓ on a list (`ListKeys::step`).
pub type Step = Rc<dyn Fn(bool, &mut App)>;

/// The keys of a space's own page that is a list (`Pages::keys`), called inside the tab's update: they move and open
/// the feature's own pick, never reading the tab; what they open goes through the `Frame`.
#[derive(Clone)]
pub struct ListKeys {
    /// ↑ (`false`) or ↓: the row picked moves, the first picked when none is.
    pub step: Step,
    /// ↵: the row picked opens, the first when none is.
    pub open: Rc<dyn Fn(&mut App)>,
}

/// The menu's row of a route under a space (`Pages::row`), given the page it was left on: an item open there (a
/// request, a branch; the page one of its pages), or the page the space keeps when it belongs to no item (Code's file,
/// itself). None when they say nothing of it: its kind names it. Called while the tab draws: it reads the feature's
/// own state, never the tab.
pub type RowOf = Rc<dyn Fn(&Route, &Route, &App) -> Option<ItemRow>>;

/// A route of theirs, or the space's own page (`None`), as a link on host `web` (`Pages::link`): its page's — or with
/// `diff`, where the host shows its diff, which anchors its files (a request's Changes) —, or why there is none, in a
/// sentence (a branch only on this Mac, what is not committed). A route's link a menu or a diff's file asks is asked
/// inside the tab's update, so it reads the feature's own state, never the tab; the page on screen's (⌘K, ⌥⇧⌘C) once
/// the update is over, so it may read what the tab answers in its services (the Inbox's notes an agent answered).
pub type LinkOf = Rc<dyn Fn(Option<&Route>, &WebRemote, bool, &App) -> Result<Link, String>>;

/// A link to something on the host, and what it is in a toast's words (`!398`, `branch feat/x`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    pub what: String,
}

impl Link {
    /// The same page at `anchor`, file `name` of its diff.
    pub fn at(self, anchor: &str, name: &str) -> Link {
        Link {
            url: format!("{}#{anchor}", self.url),
            what: format!("{name} in {}", self.what),
        }
    }
}

/// A page's glyph in the menu, as its place's (the owner, 2026-12-30).
pub const PAGE_GLYPH: f32 = 20.;

/// What a row under a space says of what is open there: its icon, its words (in code's font when `mono`), its long
/// hover and whether something of it is not read yet. Whether it is on screen, the agents' marks on it and the
/// comments waiting in it the tab adds.
pub struct ItemRow {
    /// `PAGE_GLYPH` px.
    pub icon: AnyElement,
    pub label: String,
    pub mono: bool,
    pub tip: String,
    pub news: bool,
}

/// Whether an item of a space's pages may close now (`Parts::closing`).
pub type Closing = Rc<dyn Fn(&Route, &mut App) -> bool>;

/// What the menu's row of an item says beyond its `ItemRow` (`Parts::row_mark`).
pub type RowMarkOf = Rc<dyn Fn(&Route, &App) -> Option<RowMark>>;

/// The marks on an item's row in the menu a part adds (`Parts::row_mark`).
#[derive(Clone, Default)]
pub struct RowMark {
    /// A program there asks for you: the call's dot, its tooltip's title and line (`claude asks for you`, `Claude
    /// needs your permission to use Bash · 10:48`). The dot goes once the page is on screen.
    pub call: Option<(String, String)>,
    /// A glyph at the row's end (Lucide, by name), in its colour, its tooltip's title and line: a command that ended
    /// while its page was not on screen (`circle-x`, `./gradlew test failed`, `exit 1 after 2 min 14 s · 10:47`).
    pub end: Option<(&'static str, Rgba, String, String)>,
    /// How many things the page holds, faint at the row's end: a page of four terminals (Design round 82, A4b).
    pub count: Option<usize>,
}

/// What the tab frames a page as (`Pages::screen`): which of its islands take the keyboard (Tab and ⇧Tab between
/// them, ↑ ↓ ← → ↵ in the one that has it, ⌃1…4 to each), and what goes beside the page and in its bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    /// A page of its own (a file in Code, the Inbox): the tool window the only island beside it.
    #[default]
    Own,
    /// A list of the tab's (the branches', the requests'): ↑ ↓ pick a row, ↵ opens it, ⌃1 gives it the keyboard,
    /// its filter in the bar.
    List,
    /// An item's screen (a branch, a request, a commit of either): the side panel's versions and commits, the
    /// review's files and diff, the item's sections in the bar (Overview · Commits · Changes), zen's keys under its
    /// changes.
    Item,
}

/// What the page bar says of a route a space's pages draw, as the tab draws its bar (`Pages::path`); none when they
/// name nothing of it. Called while the tab draws: it reads the feature's own state and what `Drawing` hands it,
/// never the tab.
pub type PathOf = Rc<dyn Fn(&Route, &Drawing, &App) -> Option<PagePath>>;

/// The page bar's words for a route (#71): the parts of the path above it, each a way up; its own name, the last;
/// what a long hover on the name shows; the faint count after it; its title, after its id.
pub struct PagePath {
    pub up: Vec<PathUp>,
    /// A glyph before its name: an issue's kind on Tasks' issue page (Design round 75, A3).
    pub lead: Option<AnyElement>,
    pub name: String,
    pub mono: bool,
    pub hover: Option<NameHover>,
    pub count: Option<String>,
    /// Its title after its name, its id: a request's after `!398` (#188).
    pub title: Option<String>,
}

/// A part of the path above a page: its words, and where a click on it goes up to — a page (`Some`), or the space's
/// own page.
pub struct PathUp {
    pub label: String,
    pub mono: bool,
    pub to: Option<Route>,
}

impl PathUp {
    pub fn new(label: impl Into<String>, to: Option<Route>) -> Self {
        Self {
            label: label.into(),
            mono: false,
            to,
        }
    }
}

/// What a long hover on a page's name shows: its whole words (a file's path, a request's identity), or a card (a
/// commit's, a branch's).
pub enum NameHover {
    Tip(String),
    Card(HoverCard),
}

/// A card a long hover builds, each time it shows.
pub type HoverCard = Rc<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// A panel beside a space's pages for the route on screen (`None`: the space's own page), drawn at a width; none
/// where the space has none there.
pub type Side = Rc<dyn Fn(Option<&Route>, f32, &mut App) -> Option<AnyElement>>;

/// What a space's pages are told is on screen (`Pages::show`).
pub type Show = Rc<dyn Fn(Option<&Route>, bool, &mut App)>;

/// What a feature draws in one tab. Every field is optional.
#[derive(Default)]
pub struct Parts {
    pub title: Option<TitleItem>,
    pub overlay: Option<Overlay>,
    pub tool: Option<Tool>,
    /// More of them, for a part with several (Code: Outline and History).
    pub tools: Vec<Tool>,
    /// Its rows under sections of Settings, each in its place.
    pub settings: Vec<settings::Rows>,
    /// The feature's actions as this tab runs them.
    pub actions: Vec<(Box<dyn gpui::Action>, Run)>,
    /// What `ARTOO_SNAPSHOT_VIEW=<name>` opens in this tab; a name ending in `:` takes what follows it
    /// (`theme-edit:night`).
    pub snapshots: Vec<(&'static str, Snap)>,
    /// A space's pages.
    pub pages: Option<Pages>,
    /// The fields it types in.
    pub inputs: Vec<Input>,
    /// Those of its fields (`Input::id`) that take every key but the app's ⌘ keys while they have the keyboard — esc,
    /// ⇥ and ⌃ letters too, ⌃⇥ and ⌃ with a digit left to the app (Design round 33, K1): a terminal's. Esc does not let
    /// such a field go; a click outside it, another page, ⌘K or ⌘[ do.
    pub every_key: Vec<&'static str>,
    /// Asked before an item of its space's pages closes — its row's ×, ⌘W, a group's Close pages (#260): `true`, it
    /// closes now and the part lets go of what it held; `false`, the part asks first (a terminal that still runs
    /// something) and closes it itself with `Frame::close_item`. Called inside the tab's update: it reads the part's
    /// own state, never the tab.
    pub closing: Option<Closing>,
    /// What the menu's row of an item of its space's pages says beyond `ItemRow` (#260): a program there asks for you,
    /// a command ended while it was not on screen. Called while the tab draws: it reads the part's own state.
    pub row_mark: Option<RowMarkOf>,
    /// Its pieces of the item page on screen.
    pub pieces: Vec<Piece>,
    /// The kinds of link it finds in the tab's texts (`links`).
    pub links: Vec<links::Pattern>,
    /// The kinds of link it claims in this tab: their menus, their clicks (`links::Kind`).
    pub link_kinds: Vec<Rc<dyn links::Kind>>,
    /// Its scopes of search everywhere (`search`): ⌘K's tabs it offers.
    pub searches: Vec<search::Search>,
    /// Its lists the same window shows alone (`search::List`), each opened by its own action.
    pub lists: Vec<search::List>,
    /// Its ways into the welcome (`welcome::Way`), each with its card.
    pub ways: Vec<welcome::Way>,
    /// Its parts of Set up (`setup::Part`).
    pub setup: Vec<setup::Part>,
}

type Maker = Rc<dyn Fn(Rc<dyn Frame>, &mut Window, &mut App) -> Parts>;

#[derive(Default)]
struct Registry {
    actions: Vec<Action>,
    makers: Vec<Maker>,
    editors: Vec<Editor>,
    sections: Vec<settings::Section>,
    named: Vec<settings::Named>,
    spaces: Vec<spaces::SpaceInfo>,
    feet: Vec<spaces::Foot>,
    open_in: Vec<OpenIn>,
    /// What was offered a second time and refused: `action review.wrap (its id)`.
    refused: Vec<String>,
}

impl Global for Registry {}

/// Offers an editor to open files in (a feature's `install`). A key already offered is refused, and the log
/// says so: the first to offer it keeps it.
pub fn add_editor(cx: &mut App, editor: Editor) {
    let registry = cx.default_global::<Registry>();
    if registry.editors.iter().any(|e| e.key == editor.key) {
        refuse(registry, format!("editor {}", editor.key));
        return;
    }
    registry.editors.push(editor);
}

/// The editors offered, in the order they were.
pub fn editors(cx: &App) -> &[Editor] {
    cx.try_global::<Registry>()
        .map(|r| r.editors.as_slice())
        .unwrap_or(&[])
}

/// A row a feature adds to Open in's ▾, under Reveal in Finder (Design round 34, X2): the Terminal plugin's `New
/// terminal here ⌥⌘T`.
#[derive(Clone)]
pub struct OpenIn {
    /// Its words in the menu: `New terminal here`.
    pub words: &'static str,
    /// The kit's icon before them (`terminal`).
    pub icon: &'static str,
    /// The command it also is (`Action::id`), whose key the row shows; "" for none.
    pub action: &'static str,
    /// What it does with the folder Open in is about: the folder on screen, or the folder of the file.
    pub run: OpenInRun,
}

/// What an Open in row does with its folder.
pub type OpenInRun = Rc<dyn Fn(&std::path::Path, &mut Window, &mut App)>;

/// Offers a row of Open in's ▾ (a feature's `install`), after those offered before it.
pub fn add_open_in(cx: &mut App, row: OpenIn) {
    cx.default_global::<Registry>().open_in.push(row);
}

/// The rows features added to Open in's ▾, in the order they were offered.
pub fn open_in(cx: &App) -> Vec<OpenIn> {
    (cx.try_global::<Registry>())
        .map(|r| r.open_in.clone())
        .unwrap_or_default()
}

/// Offers a section of Settings (a feature's `install`). An id offered already is refused, and the log says so.
pub fn add_settings_section(cx: &mut App, section: settings::Section) {
    let registry = cx.default_global::<Registry>();
    if registry.sections.iter().any(|s| s.id == section.id) {
        refuse(registry, format!("settings section {}", section.id));
        return;
    }
    registry.sections.push(section);
}

/// Offers a setting by its words (a feature's `install`): Settings' search and ⌘K find it (#203). One its section
/// offered already under the same label is refused, and the log says so.
pub fn add_setting(cx: &mut App, named: settings::Named) {
    let registry = cx.default_global::<Registry>();
    if (registry.named.iter()).any(|n| n.section == named.section && n.label == named.label) {
        refuse(
            registry,
            format!("setting {} / {}", named.section, named.label),
        );
        return;
    }
    registry.named.push(named);
}

/// The settings offered by their words, as they were offered.
pub fn settings_named(cx: &App) -> Vec<settings::Named> {
    cx.try_global::<Registry>()
        .map(|r| r.named.clone())
        .unwrap_or_default()
}

/// The sections of Settings offered, in their order.
pub fn settings_sections(cx: &App) -> Vec<settings::Section> {
    let mut sections = cx
        .try_global::<Registry>()
        .map(|r| r.sections.clone())
        .unwrap_or_default();
    sections.sort_by_key(|s| s.order);
    sections
}

/// Offers a command (a feature's `install`). One whose id, or whose GPUI name's last part (what `keymap.txt` keeps),
/// was offered already is refused, and the log says so: the first to offer it keeps it.
pub fn add_action(cx: &mut App, action: Action) {
    let registry = cx.default_global::<Registry>();
    if let Some(taken) = taken(&registry.actions, &action) {
        refuse(registry, format!("action {} ({taken})", action.id));
        return;
    }
    registry.actions.push(action);
}

/// `what` refused, kept and logged.
fn refuse(registry: &mut Registry, what: String) {
    artoo_core::applog::line(&format!("{what} offered twice: the second refused"));
    registry.refused.push(what);
}

/// `what`, refused by a registry of its own (`notices`), listed with the rest.
pub(crate) fn note_refused(cx: &mut App, what: String) {
    cx.default_global::<Registry>().refused.push(what);
}

/// What was offered a second time and refused (the contributions check: none).
pub fn refused(cx: &App) -> Vec<String> {
    cx.try_global::<Registry>()
        .map(|r| r.refused.clone())
        .unwrap_or_default()
}

/// What of `action`'s a command offered before has: its id or its GPUI name's last part.
fn taken(actions: &[Action], action: &Action) -> Option<&'static str> {
    let name = short(action.act.name());
    actions.iter().find_map(|a| {
        if a.id == action.id {
            Some("its id")
        } else if short(a.act.name()) == name {
            Some("its name")
        } else {
            None
        }
    })
}

/// `artoo::NextFile` → `NextFile`: what `keymap.txt` names an action by.
pub fn short(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// The commands offered, in the order they were.
pub fn actions(cx: &App) -> &[Action] {
    cx.try_global::<Registry>()
        .map(|r| r.actions.as_slice())
        .unwrap_or(&[])
}

/// Adds what a feature draws in every tab (a feature's `install`): `make` runs for each tab, with its frame.
pub fn add_parts(
    cx: &mut App,
    make: impl Fn(Rc<dyn Frame>, &mut Window, &mut App) -> Parts + 'static,
) {
    cx.default_global::<Registry>().makers.push(Rc::new(make));
}

/// Every feature's parts for a new tab (the shell's).
pub fn make_parts(frame: Rc<dyn Frame>, window: &mut Window, cx: &mut App) -> Vec<Parts> {
    let makers = cx
        .try_global::<Registry>()
        .map(|r| r.makers.clone())
        .unwrap_or_default();
    makers
        .iter()
        .map(|make| make(frame.clone(), window, cx))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    trait Greeting {
        fn hello(&self) -> &'static str;
    }

    struct En;

    impl Greeting for En {
        fn hello(&self) -> &'static str {
            "hello"
        }
    }

    gpui::actions!(test, [Wrap, Unwrap]);
    mod other {
        gpui::actions!(elsewhere, [Wrap]);
    }

    #[test]
    fn an_action_offered_twice_is_refused() {
        let wrap = Action::new("review.wrap", Wrap);
        let actions = vec![wrap];
        // Its id again, under another action.
        assert_eq!(
            taken(&actions, &Action::new("review.wrap", Unwrap)),
            Some("its id")
        );
        // Its name in another namespace: `keymap.txt` could not tell them apart.
        assert_eq!(
            taken(&actions, &Action::new("other.wrap", other::Wrap)),
            Some("its name")
        );
        assert_eq!(taken(&actions, &Action::new("review.unwrap", Unwrap)), None);
    }

    #[test]
    fn a_menu_place_is_set_on_its_item() {
        let action = Action::new("review.wrap", Wrap)
            .menu(Menu::View, "Wrap Long Lines")
            .at(3, 1)
            .checked(|_| true);
        let item = action.menu.unwrap();
        assert_eq!((item.menu, item.group, item.order), (Menu::View, 3, 1));
        assert!(item.checked.is_some());
        // Without a menu, a place has nowhere to go.
        assert!(Action::new("review.wrap", Wrap).at(3, 1).menu.is_none());
    }

    #[test]
    fn a_service_is_found_by_its_handles_type() {
        let services = Services::default();
        assert!(services.get::<Rc<dyn Greeting>>().is_none());
        services.set::<Rc<dyn Greeting>>(Rc::new(En));
        let greeting = services.get::<Rc<dyn Greeting>>().unwrap();
        assert_eq!(greeting.hello(), "hello");
        assert!(services.get::<Rc<En>>().is_none());
    }
}
