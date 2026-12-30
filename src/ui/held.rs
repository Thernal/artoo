//! The keyboard helpers (#193): ⌥ tapped twice shows every key of what is on screen over its control — the
//! repositories' ⌘1…, the title bar's ⌘[ ⌘] and ⌘,, Open ⌘T, the spaces' ⌃⌘1… and Plugins' ⌃⌘0, the pages ⌥⌘→ ⌥⌘←
//! step to, a request's sections' ⌥1…, the tool windows' — until the next key, or ⌥ tapped twice again. Not a held ⌘
//! any more: ⌘ starts most keys, and ⌘B held a moment long showed them (the owner, 2026-12-22). The state is the kit's
//! (`artoo_ui_kit::keys::held`), read as things are drawn.

use super::Workspace;
use gpui::Context;
use std::time::{Duration, Instant};

/// A tap of ⌥: pressed and let go within this, no key between.
const TAP: Duration = Duration::from_millis(300);
/// The second tap within this of the first.
const TWICE: Duration = Duration::from_millis(450);

/// Where ⌥ tapped twice stands: when ⌥ alone went down, and when the last tap ended.
#[derive(Default)]
pub(super) struct Taps {
    down: Option<Instant>,
    tapped: Option<Instant>,
}

impl Taps {
    /// How many of the two taps are made at `now`, the one under way with them: the tour's keys go down one by one.
    pub(super) fn made(&self, now: Instant) -> usize {
        let first = self.tapped.is_some_and(|at| now - at < TWICE);
        usize::from(first) + usize::from(self.down.is_some())
    }

    /// The modifiers changed at `now`: ⌥ is down with no other (`alone`), or none is (`none`). Whether that ended the
    /// second of two taps.
    fn change(&mut self, alone: bool, none: bool, now: Instant) -> bool {
        match (alone, self.down.take()) {
            (true, _) => self.down = Some(now),
            // Let go soon enough: a tap; the second one soon after the first is what is waited for.
            (false, Some(down)) if none && now - down < TAP => match self.tapped.take() {
                Some(first) if now - first < TWICE => return true,
                _ => self.tapped = Some(now),
            },
            _ => self.tapped = None,
        }
        false
    }
}

/// GPUI tells a modifier pressed and let go alone as a keystroke of its own (`alt`), before the change of modifiers
/// itself: a tap, not a key that ends one.
pub(super) fn is_modifier(key: &gpui::Keystroke) -> bool {
    matches!(
        key.key.as_str(),
        "shift" | "control" | "alt" | "platform" | "function"
    )
}

impl Workspace {
    /// The modifiers changed: ⌘ over a link or a name, and ⌥ tapped twice showing or
    /// hiding the keys of what is on screen (#193).
    pub(super) fn modifiers_changed(
        &mut self,
        event: &gpui::ModifiersChangedEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        use artoo_ui_kit::keys::{self, Held};
        let m = event.modifiers;
        // The link under the pointer is marked while ⌘ (Ctrl elsewhere) is held (Design round 46).
        artoo_ui_kit::marked::held(m.secondary(), window);
        // A name under the pointer in Code's file is underlined while ⌘ is held (#207).
        self.rv().cmd_held(m.platform, cx);
        let alt_alone = m.alt && !(m.platform || m.control || m.shift || m.function);
        if self
            .taps
            .change(alt_alone, m.number_of_modifiers() == 0, Instant::now())
        {
            // Shows the keys, or hides them.
            let shown = keys::held().is_some();
            if keys::set_held((!shown).then_some(Held::Cmd)) {
                window.refresh();
            }
        }
    }

    /// A key pressed: no tap of ⌥ goes on across it, and the keys shown go (#193).
    pub(super) fn key_ends_taps(&mut self, window: &mut gpui::Window) {
        self.taps = Taps::default();
        if artoo_ui_kit::keys::set_held(None) {
            window.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TWICE, Taps, is_modifier};
    use std::time::{Duration, Instant};

    #[test]
    fn a_hand_tapping_twice_has_one_key_down_until_the_second_press() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut taps = Taps::default();
        // Pressed, let go, pressed again, let go: what is down after each, and whether the keys come.
        for (ms, alone, down, shows) in [
            (0, true, 1, false),
            (90, false, 1, false),
            (260, true, 2, false),
            (340, false, 0, true),
        ] {
            assert_eq!(taps.change(alone, !alone, at(ms)), shows, "{ms}");
            assert_eq!(taps.made(at(ms)), down, "{ms}");
        }
        // One tap alone: its key is up again once a second would come too late.
        taps.change(true, false, at(2000));
        taps.change(false, true, at(2090));
        assert_eq!(taps.made(at(2100)), 1);
        assert_eq!(taps.made(at(2600)), 0);
        // Held long: no tap.
        taps.change(true, false, at(4000));
        assert!(!taps.change(false, true, at(4500)));
        assert_eq!(taps.made(at(4510)), 0);
    }

    #[test]
    fn the_taps_are_counted_one_by_one_and_a_late_second_starts_again() {
        let now = Instant::now();
        let taps = |down: bool, tapped: bool| Taps {
            down: down.then_some(now),
            tapped: tapped.then_some(now),
        };
        assert_eq!(taps(false, false).made(now), 0);
        assert_eq!(taps(true, false).made(now), 1);
        assert_eq!(taps(false, true).made(now), 1);
        assert_eq!(taps(true, true).made(now), 2);
        assert_eq!(taps(true, true).made(now + TWICE), 1);
    }

    #[test]
    fn a_modifier_let_go_alone_ends_no_tap_and_a_key_does() {
        let key = |key: &str| gpui::Keystroke {
            key: key.to_owned(),
            ..Default::default()
        };
        // As GPUI names ⌥ pressed and let go with no key between.
        assert!(is_modifier(&key("alt")));
        assert!(!is_modifier(&key("a")));
        assert!(!is_modifier(&key("escape")));
    }
}
