//! Focus from the keyboard (Design's system, Focus): what the keys moved to is ringed in `--focus-ring`, and only
//! while the keys are driving — a list's keys stepping set it, the pointer moving clears it, as a browser's
//! `:focus-visible`. A list is one stop of ⇥ with the arrows inside it (the tab's zones); the zone that has the
//! keyboard says so as the window is drawn (`set_zone`), and a list's rows ask whether theirs is ringed (`ringed`).

use crate::theme;
use gpui::{BoxShadow, MouseButton, StatefulInteractiveElement, Styled, point, px};
use std::cell::Cell;

/// The tab's zones, by the names its lists ask with.
pub const LIST: &str = "list";
pub const COMMITS: &str = "commits";
pub const FILES: &str = "files";
pub const TOOL: &str = "tool";

thread_local! {
    static BY_KEYS: Cell<bool> = const { Cell::new(false) };
    static ZONE: Cell<Option<&'static str>> = const { Cell::new(None) };
    static FULL: Cell<bool> = const { Cell::new(false) };
}

/// The key context a control that has the keyboard adds: ↵ and Space press it, not the page's bindings.
pub const CONTROL: &str = "Control";

/// Whether ⇥ reaches buttons and switches too: macOS's Keyboard navigation (System Settings → Keyboard) is on, as
/// the window last came to the front read it (`read_full_keyboard`). Off, ⇥ walks the lists alone (the owner,
/// 2026-12-14).
pub fn full_keyboard() -> bool {
    FULL.with(Cell::get)
}

/// Sets it; whether it changed, so the window is drawn again.
pub fn set_full_keyboard(on: bool) -> bool {
    FULL.with(|f| f.replace(on)) != on
}

/// macOS's Keyboard navigation: `AppleKeyboardUIMode` in the global domain (a process, so off the main thread);
/// elsewhere off.
pub fn read_full_keyboard() -> bool {
    if cfg!(target_os = "macos") {
        std::process::Command::new("defaults")
            .args(["read", "-g", "AppleKeyboardUIMode"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .parse::<i64>()
                    .ok()
            })
            .is_some_and(keyboard_navigation)
    } else {
        false
    }
}

/// The mode's Keyboard navigation bit: 2 (and the older 3) on; 0, or none written, off.
fn keyboard_navigation(mode: i64) -> bool {
    mode & 2 != 0
}

/// A control ⇥ reaches while `full_keyboard` (Design's system, Focus): a stop of the window's Tab order after the
/// lists, ↵ and Space pressing it (GPUI's keyboard click), ringed 2 px outside with its corner while the keys put it
/// there. A click leaves the keyboard where it was, as on macOS. Off, the control is as it was.
pub fn stop<E: StatefulInteractiveElement + Styled>(control: E) -> E {
    if !full_keyboard() {
        return control;
    }
    control
        .tab_index(0)
        .key_context(CONTROL)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .focus_visible(|s| s.shadow(ring()))
}

/// A control's focus ring: `--focus-ring` 2 px wide, 2 px out from its edge, the page's ground between.
pub fn ring() -> Vec<BoxShadow> {
    let around = |color: gpui::Rgba, spread: f32| BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    };
    vec![around(theme::focus(), 4.), around(theme::panel(), 2.)]
}

/// The keys moved what has the keyboard: its row is ringed until the pointer moves.
pub fn keys_moved() {
    BY_KEYS.with(|k| k.set(true));
}

/// The pointer moved: no ring; whether there was one, so the window is drawn again.
pub fn pointer_moved() -> bool {
    BY_KEYS.with(|k| k.replace(false))
}

/// The zone that has the keyboard, as the window is drawn; None when no list has it.
pub fn set_zone(zone: Option<&'static str>) {
    ZONE.with(|z| z.set(zone));
}

/// Whether the row the keys are on in `zone` is ringed: the keys moved it and its zone has the keyboard.
pub fn ringed(zone: &'static str) -> bool {
    BY_KEYS.with(Cell::get) && ZONE.with(Cell::get) == Some(zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_navigation_is_the_modes_second_bit() {
        assert!(keyboard_navigation(2) && keyboard_navigation(3));
        assert!(!keyboard_navigation(0) && !keyboard_navigation(1));
    }

    #[test]
    fn a_row_is_ringed_while_the_keys_drive_in_its_zone() {
        set_zone(Some(LIST));
        assert!(!ringed(LIST));
        keys_moved();
        assert!(ringed(LIST) && !ringed(FILES));
        assert!(pointer_moved());
        assert!(!ringed(LIST) && !pointer_moved());
    }
}
