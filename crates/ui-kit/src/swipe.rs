//! A sideways swipe taken by what scrolls sideways (code with long lines): the page's back gesture leaves the rest of
//! that swipe alone and goes only on a new one (Design round 67, C1; the app's `ui::swipe`).

use std::cell::Cell;

thread_local! {
    static CLAIMED: Cell<bool> = const { Cell::new(false) };
}

/// What scrolls sideways took a step of the swipe under way.
pub fn claim() {
    CLAIMED.with(|c| c.set(true));
}

/// Whether a step of the swipe under way was taken, forgetting it.
pub fn take() -> bool {
    CLAIMED.with(|c| c.replace(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claim_is_read_once() {
        assert!(!take());
        claim();
        assert!(take());
        assert!(!take());
    }
}
