//! The floating toolbar under lines selected in a diff (Design round 70, D2, Material 3 Expressive's): Ask the agent,
//! Suggest, Copy and ⋯ in a pill, Comment its filled button beside it, how many lines under them. It comes when the
//! mouse goes up on a selection of lines, or of one line whole — a word picked shows none —, pinned under the last
//! line as the composer is, and goes with the selection or when what it does opens.

use super::Workspace;
use super::rows::{Pin, Row};
use artoo_ui_kit::components::{self, Kind, Size};
use artoo_ui_kit::{icons, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, Context, SharedString, WeakEntity, div, prelude::*,
};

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

impl SelBar {
    fn count(&self) -> u32 {
        self.last - self.first + 1
    }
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

    /// Comment, or Ask the agent: the composer on the lines, for everyone on the request or for your agent.
    fn sel_comment(&mut self, agent: bool, cx: &mut Context<Self>) -> Option<SelBar> {
        let bar = self.sel_bar.take()?;
        self.zone = super::zones::Zone::Diff;
        self.start_comment_on(bar.old, Some(bar.first), bar.last, cx);
        if agent && self.request_target(cx).is_some() {
            self.set_audience(None, cx);
        }
        Some(bar)
    }

    /// Suggest: a comment on the lines that holds them as a suggested change, to be edited into what they should be.
    fn sel_suggest(&mut self, cx: &mut Context<Self>) {
        let Some(data) = self.diff_data(cx) else {
            return;
        };
        let github = self.web.as_ref().is_some_and(|w| w.github);
        let Some(bar) = self.sel_comment(false, cx) else {
            return;
        };
        let lines: Vec<&str> = (bar.first..=bar.last)
            .map(|n| data.side(bar.old).line(n).0)
            .collect();
        // GitLab counts the lines it replaces from the one the comment is on; GitHub takes the comment's range.
        let fence = match github || bar.count() == 1 {
            true => "```suggestion".to_owned(),
            false => format!("```suggestion:-{}+0", bar.count() - 1),
        };
        if let Some(compose) = self.compose.as_mut() {
            let mut edit =
                crate::textedit::TextEdit::new(format!("{fence}\n{}\n```", lines.join("\n")));
            // The caret on the last line suggested, where the change is typed.
            edit.move_to(crate::textedit::Move::End, false);
            edit.move_to(crate::textedit::Move::Up, false);
            edit.move_to(crate::textedit::Move::LineEnd, false);
            compose.edit = edit;
        }
        cx.notify();
    }

    /// Copy: the text selected, as ⌘C copies it.
    fn sel_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.rv().selected_text(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// The toolbar under the lines (`ROW`): the pill, Comment, and how many lines.
    pub(super) fn render_sel_bar(
        &self,
        indent: f32,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let Some(bar) = self.sel_bar.clone() else {
            return div().into_any_element();
        };
        let suggests = !bar.old && self.request_target(cx).is_some();
        let act = |f: fn(&mut Workspace, &ClickEvent, &mut Context<Workspace>)| {
            let this = this.clone();
            move |event: &ClickEvent, _: &mut gpui::Window, cx: &mut App| {
                this.update(cx, |w, cx| f(w, event, cx)).ok();
            }
        };
        let quiet = |id: &'static str, icon: &'static str, label: &'static str| {
            div()
                .id(id)
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(14.))
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
                .active(|s| s.bg(theme::selected()))
                .child(icons::icon(icon).size(px(16.)).text_color(theme::muted()))
                .when(!label.is_empty(), |d| d.child(label))
        };
        let pill = div()
            .flex_none()
            .h(px(36.))
            .px(px(3.))
            .flex()
            .items_center()
            .gap(px(2.))
            .rounded(px(18.))
            .bg(theme::hover_card())
            .border_1()
            .border_color(theme::float_ring())
            .shadow_lg()
            .child(
                quiet("sel-bar-agent", "bot", "Ask the agent").on_click(act(|w, _, cx| {
                    w.sel_comment(true, cx);
                })),
            )
            .children(suggests.then(|| {
                quiet("sel-bar-suggest", "pencil", "Suggest")
                    .on_click(act(|w, _, cx| w.sel_suggest(cx)))
            }))
            .child(quiet("sel-bar-copy", "copy", "Copy").on_click(act(|w, _, cx| w.sel_copy(cx))))
            .child(
                quiet("sel-bar-more", "ellipsis", "")
                    .w(px(28.))
                    .justify_center()
                    .px_0()
                    .on_click(act(|w, event, cx| {
                        if let Some(bar) = w.sel_bar.clone() {
                            w.line_context(bar.old, bar.last, event.position(), cx);
                        }
                    })),
            );
        let comment = components::button("sel-bar-comment", Kind::Primary, Size::Bar)
            .h(px(40.))
            .px(px(16.))
            .rounded(px(14.))
            .gap(px(8.))
            .shadow_lg()
            .child(
                icons::icon("message")
                    .size(px(16.))
                    .text_color(theme::on_accent()),
            )
            .child("Comment")
            .on_click(act(|w, _, cx| {
                w.sel_comment(false, cx);
            }));
        let count = bar.count();
        let lines = SharedString::from(match count {
            1 => "1 line".to_owned(),
            n => format!("{n} lines"),
        });
        div()
            .w_full()
            // Under a line of code, in the interface's face.
            .font_family(theme::ui_font())
            .pl(px(indent))
            .pr(px(14.))
            .pt(px(8.))
            .pb(px(10.))
            .flex()
            .flex_col()
            .items_end()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(pill)
                    .child(comment),
            )
            .child(
                div()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .text_color(theme::quiet())
                    .child(lines),
            )
            .into_any_element()
    }
}
