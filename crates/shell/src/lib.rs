//! The window's frame (#165 stage 4): what surrounds the pages features draw — the keyboard card, the
//! repository tabs and the rail, the title bar, the stripe and its tool windows, the page bar and
//! the spaces' menu, the body's row and its splitters, search everywhere's window and what it lists and does
//! (`search_window.rs`), Settings' frame, Set up and which parts it offers when (`setup.rs`), the welcome and its way
//! of cloning from a URL (`clone.rs`), so far.
//! The tab (the app's) composes: it makes the features' entities and their hosts, and hands the frame what it draws
//! and what a click on it does.

mod bar;
mod clone;
mod frame;
mod palette;
mod rail;
mod search_window;
mod settings;
mod setup;
mod shortcuts;
mod spaces;
mod title;
mod tools;
mod welcome;

/// The project heading the menu of spaces (Design's `.ws`), its mark alone while the menu is folded: the app puts it
/// over the menu when neither a rail nor tabs show the projects.
pub fn project_head(
    repo: String,
    projects: Vec<artoo_shell_api::tabs::TabInfo>,
    host: std::rc::Rc<dyn artoo_shell_api::title::TitleHost>,
    folded: bool,
    moving: bool,
    lit: bool,
) -> gpui::AnyElement {
    title::project_head(repo, projects, host, folded, moving, lit)
}

/// Where the project's head opens its menus (under its edge): while the window's menu was opened there, the head is
/// lit (The Design's `.ws.hot`).
pub fn head_menu_at() -> Option<gpui::Point<gpui::Pixels>> {
    title::head_menu_at()
}

/// The project's head as last drawn, or its neighbours' list while ⌃ is held: what the tour of changing projects
/// lights.
pub fn head_bounds() -> Option<gpui::Bounds<gpui::Pixels>> {
    title::head_bounds()
}

/// ⌘K's field in the title bar as last drawn: what the tour of it lights first.
pub fn search_bounds() -> Option<gpui::Bounds<gpui::Pixels>> {
    title::search_bounds()
}

/// ⌘K's window as last drawn, while it is open: what the tour of it lights then.
pub fn palette_bounds() -> Option<gpui::Bounds<gpui::Pixels>> {
    palette::bounds()
}

/// The frame's renderers, for every window (the kits' wiring: `LocalX provides XImpl`), and the editors Artoo
/// ships, which Open in opens files in.
pub fn install(cx: &mut gpui::App) {
    use artoo_shell_api::render::provide;
    use std::rc::Rc;
    for editor in artoo_core::editor::BUILT_IN {
        artoo_shell_api::add_editor(cx, editor);
    }
    provide::<dyn artoo_shell_api::bar::BarRenderer>(Rc::new(bar::Renderer), cx);
    provide::<dyn artoo_shell_api::title::TitleRenderer>(Rc::new(title::Renderer), cx);
    provide::<dyn artoo_shell_api::tools::ToolsRenderer>(Rc::new(tools::Renderer), cx);
    provide::<dyn artoo_shell_api::spaces::SpacesRenderer>(Rc::new(spaces::Renderer), cx);
    provide::<dyn artoo_shell_api::palette::PaletteRenderer>(Rc::new(palette::Renderer), cx);
    provide::<dyn artoo_shell_api::settings::SettingsRenderer>(Rc::new(settings::Renderer), cx);
    provide::<dyn artoo_shell_api::welcome::WelcomeRenderer>(Rc::new(welcome::Renderer), cx);
    provide::<dyn artoo_shell_api::frame::FrameRenderer>(Rc::new(frame::Renderer), cx);
    provide::<dyn artoo_shell_api::shortcuts::ShortcutsRenderer>(Rc::new(shortcuts::Renderer), cx);
    // ⌘K's window in every tab, its handle in the tab's services.
    artoo_shell_api::add_parts(cx, search_window::parts);
    // Clone from a URL, a way into the welcome in every tab.
    artoo_shell_api::add_parts(cx, clone::parts);
    // Set up in every tab, its handle in the tab's services; whether Artoo was used before, read before a tab writes.
    setup::note_start();
    artoo_shell_api::add_parts(cx, setup::parts);
}
