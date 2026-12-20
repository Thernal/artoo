//! The button under lines selected in a diff (Design round 70, D2: Comment its FAB): Comment, alone. Your agent is the
//! composer's other tab, ⌘C copies, Suggest is the composer's first tool and a right click has the lines' menu (the
//! owner, 2026-12-20 and 21: a bar of three was no good). It comes when the mouse goes up on a selection of lines, or of
//! one line whole — a word picked shows none —, pinned under the last line as the composer is, and goes with the
//! selection or when the composer opens.

use super::Workspace;
use super::rows::{Pin, Row};
use artoo_ui_kit::components::{self, Kind, Size};
use artoo_ui_kit::{px, theme};
use gpui::{AnyElement, App, ClickEvent, Context, WeakEntity, div, prelude::*};

/// The row the toolbar is pinned as: apart from every decorator's, which are hashes of a path.
pub(super) const ROW: u64 = u64::MAX;

/// The lines the toolbar is under: file `path`, a side, the first and the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SelBar {
    path: String,
    old: bool,
    first: u32,
    last: u32,
}

impl Workspace {
    /// The mouse went up, anywhere: the toolbar comes under the lines selected now, moves, or goes.
    pub(super) fn settle_selection(&mut self, cx: &mut Context<Self>) {
        let bar = self.selection_bar(cx);
        if bar != self.sel_bar {
            self.sel_bar = bar;
            self.refresh_rows(cx);
            cx.notify();
        }
    }

    /// The lines selected in the diff on screen, when they are lines: more than one, or one whole.
    fn selection_bar(&self, cx: &App) -> Option<SelBar> {
        if self.compose.is_some()
            || self.settings_open
            || self.diff_data(cx).is_none()
            || !self.diff_on_screen(cx)
        {
            return None;
        }
        let (old, first, last) = self.rv().selected_lines(cx)?;
        let whole = (self.rv().selected_text(cx)).is_some_and(|text| text.contains('\n'));
        if last <= first && !whole {
            return None;
        }
        let path = self.current_path(cx)?;
        Some(SelBar {
            path,
            old,
            first: first.min(last),
            last,
        })
    }

    /// The toolbar's pin on file `path`, under its last line.
    pub(super) fn sel_bar_pin(&self, path: &str) -> Option<Pin> {
        let bar = self.sel_bar.as_ref().filter(|b| b.path == path)?;
        Some(Pin {
            old: bar.old,
            line: bar.last,
            row: Row::Decoration(ROW),
        })
    }

    /// Comment: the composer on the lines, for whom its tabs say.
    fn sel_comment(&mut self, cx: &mut Context<Self>) {
        if let Some(bar) = self.sel_bar.take() {
            self.zone = super::zones::Zone::Diff;
            self.start_comment_on(bar.old, Some(bar.first), bar.last, cx);
        }
    }

    /// The toolbar under the lines (`ROW`).
    pub(super) fn render_sel_bar(&self, indent: f32, this: WeakEntity<Self>) -> AnyElement {
        if self.sel_bar.is_none() {
            return div().into_any_element();
        }
        let comment = this.clone();
        // The filled button on its own, floating over the code (Design: the toolbar's FAB); not how many lines, the
        // selection shows them (the owner, 2026-12-20).
        let toolbar = components::button_with(
            "sel-bar-comment",
            Kind::Primary,
            Size::Bar,
            Some("message"),
            "Comment",
        )
        .shadow(theme::shadow(4))
        .on_click(move |_: &ClickEvent, _, cx| {
            comment.update(cx, |w, cx| w.sel_comment(cx)).ok();
        });
        div()
            .w_full()
            // Under a line of code, in the interface's face.
            .font_family(theme::ui_font())
            .pl(px(indent))
            .pr(px(14.))
            .py(px(8.))
            .flex()
            .justify_end()
            .child(toolbar)
            .into_any_element()
    }
}
