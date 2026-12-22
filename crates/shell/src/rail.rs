//! A project's colour and ⌃ + scroll's steps over the project heading the menu (Design round 66 B1): what the head
//! (`title::project_head`) and the menu's rows of other projects use. The projects show only there, the project's
//! name heading the menu (the owner, 2026-12-22: no rail, no tabs).

use gpui::Rgba;

thread_local! {
    /// ⌃ + scroll over the project's head, what it has scrolled toward the next step.
    static SCROLLED: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) };
}

/// How far ⌃ + scroll goes for one project.
const SCROLL_STEP: f32 = 24.;

/// ⌃ + scroll's `dy` (a line 16 px) taken toward a step: one project down (1) or up (−1) once it has gone `SCROLL_STEP`.
pub(crate) fn scroll_step(dy: f32) -> Option<isize> {
    SCROLLED.with(|s| {
        let v = s.get() + dy;
        if v.abs() < SCROLL_STEP {
            s.set(v);
            return None;
        }
        s.set(0.);
        // Fingers up scroll down: the next project.
        Some(if v < 0. { 1 } else { -1 })
    })
}

/// Project `root`'s colour: the hue it was given (the developer, 2026-10-23), else one of its own
/// by its folder's name, so naming it does not change it.
pub(crate) fn project_hue(root: Option<&std::path::Path>, name: &str) -> Rgba {
    artoo_shell_api::marks::hue_of(root, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_scroll_steps_one_project_a_step() {
        assert_eq!(scroll_step(-10.), None);
        assert_eq!(scroll_step(-16.), Some(1));
        assert_eq!(scroll_step(30.), Some(-1));
        assert_eq!(scroll_step(5.), None);
        assert_eq!(scroll_step(-5.), None);
    }
}
