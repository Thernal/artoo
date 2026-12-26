//! One viewer for any image in the app (#211, Design task management round 8, F2): an image opened whole is the
//! app's, never a page's own. A page hands the tab's viewer its images and the one to show
//! (`artoo_images_api::Viewer`); the viewer draws it over the window — its name, which of the page's images it is,
//! its size, who added it and when —, steps through the page's images with ← →, saves it to Downloads (⌘S), opens it
//! where it lives (⌥⌘J), and goes with esc.
//!
//! The diagrams Markdown draws from Mermaid are pictures made here too (Design round 100): laid out in the theme's
//! colours (`diagrams`), opened in the same viewer (`whole`).

use gpui::App;
use std::rc::Rc;
use std::sync::Arc;

mod diagrams;
mod mermaid;
mod viewer;
mod whole;

/// The viewer in every tab: its card over the window, offered in the tab's services; and what draws the kit's
/// diagrams.
#[allow(clippy::arc_with_non_send_sync)]
pub fn install(cx: &mut App) {
    let mermaid = Arc::new(diagrams::Mermaid::default());
    artoo_ui_kit::diagrams::provide(cx, mermaid.clone());
    artoo_shell_api::add_parts(cx, move |frame: Rc<dyn artoo_shell_api::Frame>, _, cx| {
        viewer::parts(frame, mermaid.clone(), cx)
    });
}
