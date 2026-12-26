//! The diagrams the kit's Markdown draws from their source (Mermaid) as a port, as `pictures` is: the kit names what
//! its drawing needs, the images feature provides it (its `install`). Without one provided, a diagram is its source.

use artoo_core::markdown::Mark;
use gpui::{App, Global, SharedString, Window};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A diagram to draw: its source and, in a changed document, the version beside it — what only this one has is marked
/// as the `Mark` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub source: String,
    pub against: Option<(String, Mark)>,
}

impl Ask {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            against: None,
        }
    }

    pub fn against(mut self, other: impl Into<String>, mark: Mark) -> Self {
        self.against = Some((other.into(), mark));
        self
    }
}

impl Hash for Ask {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.source.hash(state);
        if let Some((other, mark)) = &self.against {
            other.hash(state);
            (*mark == Mark::Added).hash(state);
        }
    }
}

#[derive(Clone)]
pub enum Drawn {
    /// Being laid out: the window is drawn again once it is in.
    Going,
    /// Ready, and the size it is drawn at.
    Picture(Arc<gpui::RenderImage>, (f32, f32)),
    /// It cannot be drawn: the line of its source at fault (0-based), when that is known, and why.
    Not { line: Option<usize>, why: String },
}

pub trait Diagrams {
    /// The diagram in the colours of the theme in force.
    fn draw(&self, ask: &Ask, cx: &App) -> Drawn;

    /// The diagram opened over the window; `place` says where it is.
    fn open(&self, ask: &Ask, place: SharedString, window: &mut Window, cx: &mut App);

    /// The diagram copied as a picture.
    fn copy(&self, ask: &Ask, window: &mut Window, cx: &mut App);
}

struct Installed(Arc<dyn Diagrams>);

impl Global for Installed {}

/// Sets what draws every window's diagrams (the images' `install`).
pub fn provide(cx: &mut App, diagrams: Arc<dyn Diagrams>) {
    cx.set_global(Installed(diagrams));
}

/// What draws them, as provided; `None` before (a test, the kit alone).
pub fn get(cx: &App) -> Option<Arc<dyn Diagrams>> {
    cx.try_global::<Installed>().map(|i| i.0.clone())
}

/// Whether a code block of this language is a diagram.
pub fn is_diagram(lang: &str) -> bool {
    matches!(lang.to_ascii_lowercase().as_str(), "mermaid" | "mmd")
}

/// The diagrams shown as their source, by the text they stand in and their place in it: Markdown is drawn without a
/// state of its own.
#[derive(Default)]
struct Sources(HashSet<SharedString>);

impl Global for Sources {}

pub(crate) fn shows_source(key: &SharedString, cx: &App) -> bool {
    cx.try_global::<Sources>()
        .is_some_and(|s| s.0.contains(key))
}

pub(crate) fn toggle_source(key: SharedString, cx: &mut App) {
    let shown = &mut cx.default_global::<Sources>().0;
    if !shown.remove(&key) {
        shown.insert(key);
    }
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mermaid_is_a_diagram() {
        assert!(is_diagram("mermaid") && is_diagram("Mermaid"));
        assert!(!is_diagram("rust") && !is_diagram(""));
    }
}
