//! The keyboard helpers (#193), always on: ⌘ held a moment, alone or with ⌃, shows every key of what is on screen over
//! its control, whether it has ⌘ or not — the repositories' ⌘1…, the title bar's ⌘B ⌘[ ⌘] and ⌘,, Open ⌘T, the
//! spaces' ⌃⌘1… and Plugins' ⌃⌘0, the pages ⌥⌘→ ⌥⌘← step to, a request's sections' ⌥1…, the tool windows'. The state
//! is the kit's (`artoo_ui_kit::keys::held`), read as things are drawn.

use super::Workspace;
use gpui::Context;

impl Workspace {
    /// ⌘ (or ⌃⌘) held alone for a moment: the keys of what is on screen show over it, until it is let go (#193).
    pub(super) fn modifiers_changed(
        &mut self,
        event: &gpui::ModifiersChangedEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        use artoo_ui_kit::keys::{self, Held};
        let m = event.modifiers;
        // ⌃ alone over the project's mark: the projects ⌃ + scroll steps to (Design round 66 B1).
        if keys::set_control(m.control && !(m.platform || m.alt || m.shift || m.function)) {
            window.refresh();
        }
        // The link under the pointer is marked while ⌘ (Ctrl elsewhere) is held (Design round 46).
        artoo_ui_kit::marked::held(m.secondary(), window);
        // A name under the pointer in Code's file is underlined while ⌘ is held (#207).
        self.rv().cmd_held(m.platform, cx);
        let want = match (m.platform, m.control, m.alt || m.shift || m.function) {
            (true, false, false) => Some(Held::Cmd),
            (true, true, false) => Some(Held::CtrlCmd),
            _ => None,
        };
        self.held_gen += 1;
        let Some(held) = want else {
            if keys::set_held(None) {
                window.refresh();
            }
            return;
        };
        let generation = self.held_gen;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(350))
                .await;
            this.update_in(cx, |this, window, _| {
                if this.held_gen == generation && keys::set_held(Some(held)) {
                    window.refresh();
                }
            })
            .ok();
        })
        .detach();
    }
}
