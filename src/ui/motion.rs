//! Motion that reads the workspace's state (#110): a tree's rows fading in under a folder just opened,
//! and what folds open and shut. The curves, springs and marks are the kit's (`artoo_ui_kit::motion`).

pub(super) use artoo_ui_kit::motion::*;
use gpui::IntoElement;

impl super::Workspace {
    /// Folder `dir` of a tree turned, `open` or shut: the rows it shows fade in, unless it is turned back and forth in
    /// a hurry. A tree's rows keep one height (a uniform list), so only their alpha moves (#110).
    pub(super) fn tree_turned(&mut self, dir: &str, open: bool, cx: &mut gpui::Context<Self>) {
        if self.tree_turns.turned(dir, open) {
            self.mark_motion("tree-open", cx);
        }
    }

    /// Row `path` of a tree, fading in when a folder just opened above it.
    pub(super) fn tree_row(&self, path: &str, row: gpui::AnyElement) -> gpui::AnyElement {
        use gpui::{div, prelude::*};
        let Some(fade) = self.tree_turns.fade(path) else {
            return row;
        };
        appear(
            div().child(row),
            gpui::SharedString::from(format!("tree-in-{fade}-{path}")),
            BASE,
            |row, v| row.opacity(v),
        )
    }

    /// Something that folds open and shut (the kit's `folding`): `moving` names the mark its toggle set
    /// (`mark_motion`).
    pub(super) fn folding(
        &self,
        key: impl Into<String>,
        moving: &str,
        open: bool,
        content: impl IntoElement + 'static,
    ) -> Option<gpui::AnyElement> {
        folding(
            &self.folds,
            &self.heights,
            self.motion.recent(moving),
            key,
            open,
            content,
        )
    }
}
