//! Focus from the keyboard (Design's system, Focus): what the keys moved to is ringed in `--focus-ring`, and only
//! while the keys are driving — a list's keys stepping set it, the pointer moving clears it, as a browser's
//! `:focus-visible`. A list is one stop of ⇥ with the arrows inside it (the tab's zones); the zone that has the
//! keyboard says so as the window is drawn (`set_zone`), and a list's rows ask whether theirs is ringed (`ringed`).

use std::cell::Cell;

/// The tab's zones, by the names its lists ask with.
pub const LIST: &str = "list";
pub const COMMITS: &str = "commits";
pub const FILES: &str = "files";
pub const TOOL: &str = "tool";

thread_local! {
    static BY_KEYS: Cell<bool> = const { Cell::new(false) };
    static ZONE: Cell<Option<&'static str>> = const { Cell::new(None) };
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
    fn a_row_is_ringed_while_the_keys_drive_in_its_zone() {
        set_zone(Some(LIST));
        assert!(!ringed(LIST));
        keys_moved();
        assert!(ringed(LIST) && !ringed(FILES));
        assert!(pointer_moved());
        assert!(!ringed(LIST) && !pointer_moved());
    }
}
