//! Artoo's design system (#165): the theme and its tokens, the interface size, icons, keys drawn as
//! keycaps, motion, how a row gives way as its list narrows, a monogram, a context menu and toasts, and the words
//! and formats the window uses.
//! A module draws with this and GPUI alone.

pub mod complete;
pub mod components;
pub mod composer;
pub mod controls;
pub mod discussion;
pub mod done;
pub mod emoji_picker;
pub mod excerpt;
pub mod file_icons;
pub mod focus;
pub mod format;
pub mod fresh;
pub mod hover;
pub mod icons;
pub mod input;
pub mod keys;
pub mod markdown;
pub mod marked;
pub mod menu;
pub mod monogram;
pub mod motion;
pub mod panel;
pub mod people;
pub mod pictures;
pub mod room;
pub mod swipe;
pub mod theme;
pub mod toast;
pub mod tokens;
pub mod words;

use artoo_core::{highlight, platform, storage, textedit, themes};

/// The corner of a row, a control, a field, a tooltip. `--radius-sm`
pub const ROW_RADIUS: f32 = tokens::RADIUS_SM;

/// The corner of an island: the page on the ground. `--radius-xl`
pub const ISLAND_RADIUS: f32 = tokens::RADIUS_XL;

/// A row's height, one per kind (Design's sizes on the scale, #276): 28 a bar's control, a head, a menu's row, a list
/// row, a settings row; 24 a row's own tools and a tab; 22 an icon button inside a row or a group's head; 32 a form's
/// field. No 26, no 30.
pub mod height {
    use crate::tokens;
    /// A bar's control, a head, a card's foot, a settings row, a menu's row, a list row.
    pub const ROW: f32 = tokens::CONTROL_HEIGHT;
    /// A row's own tools; a tab.
    pub const TOOL: f32 = tokens::CONTROL_HEIGHT_SM;
    /// An icon button inside a row or a group's head; a toast's close.
    pub const INNER: f32 = tokens::CONTROL_HEIGHT_XS;
    /// A form's field.
    pub const FIELD: f32 = tokens::CONTROL_HEIGHT_LG;
}

/// A length in logical pixels at the interface size the reader chose (⌘+ ⌘−): every size in the
/// window goes through here, so the whole of it grows and shrinks together.
pub fn px(value: f32) -> gpui::Pixels {
    gpui::px(value * f32::from(UI_ZOOM.load(std::sync::atomic::Ordering::Relaxed)) / 100.)
}

/// The interface size as a factor (1.1 at 110 %): what turns window pixels into `px` units.
pub fn ui_zoom() -> f32 {
    f32::from(UI_ZOOM.load(std::sync::atomic::Ordering::Relaxed)) / 100.
}

/// Makes `percent` the interface size: `px` and the window's rem (what `px_2`, `gap_3` … use).
pub fn apply_ui_zoom(percent: u16, window: &mut gpui::Window) {
    UI_ZOOM.store(percent, std::sync::atomic::Ordering::Relaxed);
    window.set_rem_size(gpui::px(16. * f32::from(percent) / 100.));
}

/// Flat panes (Settings → Appearance): hairlines, no gaps, square corners. Window-wide, like the interface
/// size: every tab and window reads it.
pub fn flat() -> bool {
    FLAT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Makes panes flat or islands, for every tab and window; set when settings load or change.
pub fn set_flat(on: bool) {
    FLAT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Space between panels on the window's background (the page's, the tool window's); the outer handles live in it.
/// Flat panels have none (`gap`). Panes inside a panel have a rule instead (`pane_rule`). `--space-8`
pub const GAP: f32 = tokens::SPACE_8;

/// The space between panels: `GAP` for islands, none when flat.
pub fn gap() -> f32 {
    if flat() { 0. } else { GAP }
}

/// A pane inside a panel (Design's one panel, round 67): clear on the panel's colour, with no edge: which pane has the
/// keyboard its row's ring says (Design round 94). Between two panes is a rule (`pane_rule`, a handle), not a gap.
/// Clear because the panel's round corners are no clip: a pane's own colour would square them.
pub fn island() -> gpui::Div {
    use gpui::{Styled, div};
    div().flex().flex_col().overflow_hidden()
}

/// A panel's hairline drawn over what it holds (Design's `.main`: an inset ring), the last child of a `relative`
/// frame with no border of its own: what is inside begins at the frame's edge.
pub fn island_ring() -> gpui::Div {
    use gpui::{Styled, div};
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded(px(if flat() { 0. } else { ISLAND_RADIUS }))
        .border_1()
        .border_color(theme::island_border())
}

/// A panel on the window's background (Design's `.main`): the page with its header and panes, the tool window,
/// Settings. Rounded and lifted; square and flush when panes are flat.
pub fn island_frame() -> gpui::Div {
    use gpui::{Styled, div, prelude::FluentBuilder};
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(if flat() { 0. } else { ISLAND_RADIUS }))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::panel())
        .when(!flat(), |d| d.shadow(theme::shadow(2)))
}

/// The rule between two panes of a panel: across (under a header) or, `upright`, down between two side by side.
pub fn pane_rule(upright: bool) -> gpui::Div {
    use gpui::{Styled, div};
    let rule = div().flex_none().bg(theme::island_border());
    if upright {
        rule.w(px(1.)).h_full()
    } else {
        rule.h(px(1.)).w_full()
    }
}

/// A section's name, small and in capitals.
pub fn section_label(text: impl Into<gpui::SharedString>) -> gpui::Div {
    use gpui::Styled;
    components::section_head(text).flex_none().pb_1()
}

/// The name at the top of an island, in the words of the app (`words::say`).
pub fn island_label(text: impl Into<gpui::SharedString>) -> gpui::Div {
    use gpui::Styled;
    let text: gpui::SharedString = text.into();
    section_label(gpui::SharedString::from(words::say(&text).into_owned()))
        .px(px(14.))
        .pt(px(10.))
        .pb(px(6.))
}

/// A clickable list row: a rounded pill, filled when selected.
pub fn row(id: impl Into<gpui::ElementId>, selected: bool) -> gpui::Stateful<gpui::Div> {
    use gpui::{InteractiveElement, Styled, div, prelude::FluentBuilder};
    div()
        .id(id)
        .w_full()
        .flex()
        .items_center()
        .px(px(tokens::SPACE_8))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .when(selected, |s| s.bg(theme::selected()))
        .when(!selected, |s| s.hover(|s| s.bg(theme::hover())))
}

static FLAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The interface size, in percent; read by `px`.
static UI_ZOOM: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(100);
