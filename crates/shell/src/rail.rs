//! A project's colour over the project heading the menu: what the head (`title::project_head`) and the menu's rows of
//! other projects use. The projects show only there, the project's name heading the menu (the owner, 2026-12-22: no
//! rail, no tabs).

use gpui::Rgba;

/// Project `root`'s colour: the hue it was given (the developer, 2026-10-23), else one of its own
/// by its folder's name, so naming it does not change it.
pub(crate) fn project_hue(root: Option<&std::path::Path>, name: &str) -> Rgba {
    artoo_shell_api::marks::hue_of(root, name)
}
