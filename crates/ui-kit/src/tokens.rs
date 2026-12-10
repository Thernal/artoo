//! Linear's tokens for the interface: type, space, corners, heights, icons, edges, motion, springs and
//! the states' numbers.
//!
//! Generated from Design's `design/system/linear/tokens.css` by `design/system/linear/tools/export.py`.
//! Not edited by hand: change the token in Design and export again (`--check` says when this is stale).
//! The colours are the themes' (`assets/themes/linear-dark.json`, `linear-light.json`).

// ── Edges
pub const BORDER_WIDTH_HAIRLINE: f32 = 1.0;
pub const BORDER_WIDTH_FOCUS: f32 = 2.0;

// ── Type
pub const FONT_FAMILY_BASE: &str = "Inter";
pub const FONT_FAMILY_CODE: &str = "JetBrains Mono";
/// a count in a badge, a keycap
pub const FONT_SIZE_CAPTION: f32 = 11.0;
/// meta, labels, a bar's controls
pub const FONT_SIZE_SMALL: f32 = 12.0;
/// a row, a page's text
pub const FONT_SIZE_BODY: f32 = 13.0;
/// a section's or a card's title
pub const FONT_SIZE_LEAD: f32 = 15.0;
/// a dialog's title
pub const FONT_SIZE_TITLE: f32 = 20.0;
/// a page's title
pub const FONT_SIZE_DISPLAY: f32 = 24.0;
pub const FONT_SIZE_CODE: f32 = 12.0;
pub const LINE_HEIGHT_SMALL: f32 = 16.0;
pub const LINE_HEIGHT_BODY: f32 = 20.0;
pub const LINE_HEIGHT_CODE: f32 = 20.0;
pub const FONT_WEIGHT_REGULAR: f32 = 400.0;
pub const FONT_WEIGHT_MEDIUM: f32 = 500.0;
pub const FONT_WEIGHT_SEMIBOLD: f32 = 600.0;

// ── Space
pub const SPACE_2: f32 = 2.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_6: f32 = 6.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_10: f32 = 10.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_14: f32 = 14.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_20: f32 = 20.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;

// ── Corners
/// a keycap, a tag, a type mark
pub const RADIUS_XS: f32 = 4.0;
/// a control, a row
pub const RADIUS_SM: f32 = 6.0;
/// a menu, a card
pub const RADIUS_MD: f32 = 8.0;
/// a dialog, the peek
pub const RADIUS_LG: f32 = 10.0;
/// the page on the ground
pub const RADIUS_XL: f32 = 12.0;
pub const RADIUS_PILL: f32 = 999.0;

// ── Heights
/// an icon button in a group's head
pub const CONTROL_HEIGHT_XS: f32 = 22.0;
/// a tab, a control inside a row
pub const CONTROL_HEIGHT_SM: f32 = 24.0;
/// a bar's controls, a menu's row, a list row; a small button (.sm) too: 26 was no step
pub const CONTROL_HEIGHT: f32 = 28.0;
/// a form's field (a dialog's, Settings' editors), the first run's URL
pub const CONTROL_HEIGHT_LG: f32 = 32.0;
/// the window's header, on the ground
pub const HEADER_HEIGHT: f32 = 40.0;
/// a page's bar
pub const PAGE_BAR_HEIGHT: f32 = 44.0;
/// the menu
pub const SIDE_WIDTH: f32 = 228.0;
/// a glyph in a line of small text
pub const ICON_SIZE_SM: f32 = 12.0;
/// a glyph in a menu row or a control
pub const ICON_SIZE: f32 = 14.0;
/// a glyph alone, a state ring
pub const ICON_SIZE_LG: f32 = 16.0;

// ── States
/// a filled button under the pointer: its brightness
pub const STATE_FILL_HOVER: f32 = 1.1;
/// a filled button pressed
pub const STATE_FILL_PRESS: f32 = 0.94;
/// a switch under the pointer
pub const STATE_SWITCH_HOVER: f32 = 1.15;
/// a control that cannot be used now
pub const STATE_OFF_OPACITY: f32 = 0.45;
/// the focus ring outside a control
pub const FOCUS_RING_OFFSET: f32 = 2.0;

// ── Motion
/// a panel arriving, the menu coming back: expressive spatial (380, 0.8)
pub const MOTION_OPEN_MS: u64 = 440;
/// a panel leaving, the menu folding: standard spatial (700, 0.9)
pub const MOTION_SHUT_MS: u64 = 320;
/// contents appearing, rows leaving: effects (1600, 1)
pub const MOTION_FADE_IN_MS: u64 = 230;
/// a leaving panel's contents: effects fast (3800, 1)
pub const MOTION_FADE_OUT_MS: u64 = 150;
/// expressive spatial: stiffness, damping ratio
pub const SPRING_OPEN: (f32, f32) = (380.0, 0.8);
/// standard spatial
pub const SPRING_SHUT: (f32, f32) = (700.0, 0.9);
/// effects
pub const SPRING_FADE_IN: (f32, f32) = (1600.0, 1.0);
/// effects fast
pub const SPRING_FADE_OUT: (f32, f32) = (3800.0, 1.0);
