//! Picking rows in a list as other Mac apps do (the owner, 2026-12-23): a click picks one, ⌘-click (Ctrl elsewhere)
//! adds or takes away one, shift-click picks the run from where the picking began, ⇧↑ ⇧↓ grow or shrink that run,
//! ⌘A picks every row, esc lets them go. A run made with shift keeps what ⌘ picked before it; another shift-click
//! or shift-step replaces only the run. Rows are named by a key that outlives a redraw (an index, an id).

/// What is picked in one list, and where its run began.
#[derive(Clone, Debug, PartialEq)]
pub struct Picks<K> {
    /// The rows picked, in the order they were.
    set: Vec<K>,
    /// Where a run with shift begins: the last row clicked without shift.
    anchor: Option<K>,
    /// The run's other end, which ⇧↑ ⇧↓ move.
    head: Option<K>,
    /// What was picked before the run: a run made again replaces only itself.
    base: Vec<K>,
}

impl<K> Default for Picks<K> {
    fn default() -> Self {
        Self {
            set: Vec::new(),
            anchor: None,
            head: None,
            base: Vec::new(),
        }
    }
}

/// How a row was clicked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Click {
    /// Shift held: the run from the anchor.
    pub range: bool,
    /// ⌘ held (Ctrl off a Mac): this row added or taken away.
    pub toggle: bool,
}

impl Click {
    /// From a click's modifiers.
    pub fn of(m: &gpui::Modifiers) -> Self {
        Self {
            range: m.shift,
            toggle: m.secondary(),
        }
    }

    /// Neither held: the row alone.
    pub fn plain(self) -> bool {
        !self.range && !self.toggle
    }
}

impl<K: Clone + PartialEq> Picks<K> {
    /// The rows picked.
    pub fn set(&self) -> &[K] {
        &self.set
    }

    pub fn contains(&self, k: &K) -> bool {
        self.set.contains(k)
    }

    /// More than one picked: what acts on the row the keys are on acts on them all.
    pub fn many(&self) -> bool {
        self.set.len() > 1
    }

    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// The end of the run the keys are on: the last clicked or stepped to.
    pub fn head(&self) -> Option<&K> {
        self.head.as_ref()
    }

    /// Row `k` alone, the run beginning there.
    pub fn only(&mut self, k: K) {
        self.set = vec![k.clone()];
        self.base.clear();
        self.anchor = Some(k.clone());
        self.head = Some(k);
    }

    /// Nothing picked.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Row `k` of `items` clicked as `how` says.
    pub fn click(&mut self, items: &[K], k: K, how: Click) {
        if how.range {
            let anchor = (self.anchor.clone())
                .filter(|a| items.contains(a))
                .unwrap_or_else(|| k.clone());
            self.anchor = Some(anchor.clone());
            // With ⌘ too, the run adds to all that was picked (Finder's).
            if how.toggle {
                self.base = self.set.clone();
            }
            return self.run_to(items, k);
        }
        if how.toggle {
            match self.set.iter().position(|p| *p == k) {
                Some(at) => {
                    self.set.remove(at);
                }
                None => self.set.push(k.clone()),
            }
            self.base = self.set.clone();
            self.anchor = Some(k.clone());
            self.head = Some(k);
            return;
        }
        self.only(k);
    }

    /// ⇧↑ ⇧↓: the run's moving end one row on through `items` (listed top to bottom), from `current` when nothing
    /// is picked yet. The row it is on now, to bring into view.
    pub fn step(&mut self, items: &[K], current: Option<&K>, down: bool) -> Option<K> {
        let head = (self.head.clone())
            .filter(|h| items.contains(h))
            .or_else(|| current.cloned())?;
        if self.anchor.as_ref().is_none_or(|a| !items.contains(a)) {
            self.anchor = Some(head.clone());
            self.base = self.set.iter().filter(|p| **p != head).cloned().collect();
        }
        let at = items.iter().position(|i| *i == head)?;
        let to = if down {
            (at + 1).min(items.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        let k = items[to].clone();
        self.run_to(items, k.clone());
        Some(k)
    }

    /// ⌘A: every row of `items`, the run from the first to the last.
    pub fn all(&mut self, items: &[K]) {
        self.set = items.to_vec();
        self.base.clear();
        self.anchor = items.first().cloned();
        self.head = items.last().cloned();
    }

    /// Rows gone from the list (done, closed, filtered out) no longer picked.
    pub fn keep(&mut self, items: &[K]) {
        self.retain(|p| items.contains(p));
    }

    /// Only the rows `f` keeps stay picked.
    pub fn retain(&mut self, f: impl Fn(&K) -> bool) {
        self.set.retain(&f);
        self.base.retain(&f);
        if self.anchor.as_ref().is_some_and(|a| !f(a)) {
            self.anchor = None;
        }
        if self.head.as_ref().is_some_and(|h| !f(h)) {
            self.head = None;
        }
    }

    /// The rows picked, taken out: nothing is picked after.
    pub fn take(&mut self) -> Vec<K> {
        std::mem::take(self).set
    }

    /// What was picked before the run, then the run from the anchor to `k`, in the list's order.
    fn run_to(&mut self, items: &[K], k: K) {
        let anchor = self.anchor.clone().unwrap_or_else(|| k.clone());
        let (Some(a), Some(b)) = (
            items.iter().position(|i| *i == anchor),
            items.iter().position(|i| *i == k),
        ) else {
            return self.only(k);
        };
        let mut set = self.base.clone();
        for i in &items[a.min(b)..=a.max(b)] {
            if !set.contains(i) {
                set.push(i.clone());
            }
        }
        self.set = set;
        self.head = Some(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: [u32; 6] = [1, 2, 3, 4, 5, 6];
    const PLAIN: Click = Click {
        range: false,
        toggle: false,
    };
    const SHIFT: Click = Click {
        range: true,
        toggle: false,
    };
    const CMD: Click = Click {
        range: false,
        toggle: true,
    };

    fn sorted(p: &Picks<u32>) -> Vec<u32> {
        let mut s = p.set().to_vec();
        s.sort();
        s
    }

    #[test]
    fn a_click_picks_one_and_shift_the_run_from_it() {
        let mut p = Picks::default();
        p.click(&ITEMS, 2, PLAIN);
        assert_eq!(sorted(&p), [2]);
        p.click(&ITEMS, 5, SHIFT);
        assert_eq!(sorted(&p), [2, 3, 4, 5]);
        // Another shift-click replaces the run, from the same anchor.
        p.click(&ITEMS, 1, SHIFT);
        assert_eq!(sorted(&p), [1, 2]);
        p.click(&ITEMS, 4, PLAIN);
        assert_eq!(sorted(&p), [4]);
    }

    #[test]
    fn cmd_adds_and_takes_away_and_a_run_keeps_it() {
        let mut p = Picks::default();
        p.click(&ITEMS, 1, PLAIN);
        p.click(&ITEMS, 3, CMD);
        assert_eq!(sorted(&p), [1, 3]);
        p.click(&ITEMS, 1, CMD);
        assert_eq!(sorted(&p), [3]);
        // The run begins at the last ⌘-clicked and keeps what was picked.
        p.click(&ITEMS, 5, CMD);
        p.click(&ITEMS, 6, SHIFT);
        assert_eq!(sorted(&p), [3, 5, 6]);
        p.click(&ITEMS, 4, SHIFT);
        assert_eq!(sorted(&p), [3, 4, 5]);
    }

    #[test]
    fn shift_steps_grow_and_shrink_the_run() {
        let mut p = Picks::default();
        p.click(&ITEMS, 3, PLAIN);
        assert_eq!(p.step(&ITEMS, None, true), Some(4));
        assert_eq!(p.step(&ITEMS, None, true), Some(5));
        assert_eq!(sorted(&p), [3, 4, 5]);
        p.step(&ITEMS, None, false);
        p.step(&ITEMS, None, false);
        p.step(&ITEMS, None, false);
        assert_eq!(sorted(&p), [2, 3]);
        // At the top it stays.
        p.step(&ITEMS, None, false);
        p.step(&ITEMS, None, false);
        assert_eq!(sorted(&p), [1, 2, 3]);
    }

    #[test]
    fn a_step_with_nothing_picked_begins_at_the_current_row() {
        let mut p = Picks::default();
        assert_eq!(p.step(&ITEMS, Some(&4), true), Some(5));
        assert_eq!(sorted(&p), [4, 5]);
        assert_eq!(p.step(&ITEMS, None, true), Some(6));
    }

    #[test]
    fn all_then_rows_gone() {
        let mut p = Picks::default();
        p.all(&ITEMS);
        assert_eq!(sorted(&p), ITEMS);
        assert!(p.many());
        p.keep(&[2, 4]);
        assert_eq!(sorted(&p), [2, 4]);
        p.clear();
        assert!(p.is_empty());
    }
}
