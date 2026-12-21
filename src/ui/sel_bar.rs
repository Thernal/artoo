//! The toolbar under lines selected in a diff (Design's 57, round 70 D2): what a reviewer does with a range — ask the
//! agent about it, suggest a change to it, copy it, and in ⋯ a link to the lines, their place and the editor at
//! them —, then Comment, its FAB (the owner, 2026-12-21: Comment alone said nothing + did not). It comes when the mouse
//! goes up on a selection of lines, or of one line whole — a word picked shows none —, pinned under the last line as
//! the composer is, and goes with the selection or when the composer opens.

use super::Workspace;
use super::composer::Target;
use super::hover::Hover;
use super::menu::{Act, Entry};
use super::rows::{Pin, Row};
use artoo_ui_kit::components::{self, Kind, Size};
use artoo_ui_kit::{icons, px, theme};
use gpui::{AnyElement, App, ClickEvent, Context, SharedString, WeakEntity, div, prelude::*};

/// The row the toolbar is pinned as: apart from every decorator's, which are hashes of a path.
pub(super) const ROW: u64 = u64::MAX;

/// The lines the toolbar is under: file `path`, a side, the first and the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SelBar {
    path: String,
    old: bool,
    first: u32,
    last: u32,
    /// The lines' text, for Copy.
    text: String,
    /// Whether Suggest is offered: a comment for everyone on a request, on its new side.
    suggest: bool,
    /// The lines on the forge (`…/blob/<sha>/<path>#L3-5`), when the remote is one.
    link: Option<(String, &'static str)>,
    /// The editor that opens the file at the first line, by its name.
    editor: Option<String>,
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
        let (first, last) = (first.min(last), last);
        let text = self.rv().selected_text(cx).unwrap_or_default();
        let suggest = !old && self.request_target(cx).is_some();
        let link = match (&self.web, self.rv().viewed_rev(cx)) {
            (Some(web), Some(rev)) if !old => {
                let one = web.blob(&rev.to_string(), &path, first);
                let link = match (last > first, web.name()) {
                    (false, _) => one,
                    (true, "GitHub") => format!("{one}-L{last}"),
                    (true, _) => format!("{one}-{last}"),
                };
                Some((link, web.name()))
            }
            _ => None,
        };
        let editor = (!old)
            .then(|| self.editor(cx).map(|e| e.label.to_string()))
            .flatten();
        Some(SelBar {
            path,
            old,
            first,
            last,
            text,
            suggest,
            link,
            editor,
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

    /// Ask the agent: the composer on the lines, a note for the branch's chat.
    fn sel_ask(&mut self, cx: &mut Context<Self>) {
        self.sel_comment(cx);
        if let Some(c) = self.compose.as_mut() {
            c.target = Target::Agent;
        }
        cx.notify();
    }

    /// Suggest: the composer on the lines, the lines in it as a suggested change.
    fn sel_suggest(&mut self, cx: &mut Context<Self>) {
        self.sel_comment(cx);
        self.suggest_lines(cx);
    }

    /// The rest, in a menu at `at`: a link to the lines, their place, the editor at them.
    fn sel_more(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let Some(bar) = self.sel_bar.clone() else {
            return;
        };
        let place = if bar.last > bar.first {
            format!("{}:{}-{}", bar.path, bar.first, bar.last)
        } else {
            format!("{}:{}", bar.path, bar.first)
        };
        let mut share = Vec::new();
        if let Some((link, forge)) = bar.link.clone() {
            share.push(Entry::new(
                format!("Copy link to the lines · {forge}"),
                Act::copy_said(link, "Link to the lines".into()),
            ));
        }
        share.push(Entry::new("Copy path:lines", Act::copy(place)));
        let mut open = Vec::new();
        if let Some(editor) = bar.editor.clone() {
            let (path, line) = (bar.path.clone(), bar.first);
            open.push(Entry::new(
                format!("Open in {editor} at line {line}"),
                Act::new(move |this, _, cx| this.open_in_editor(&path, line, cx)),
            ));
        }
        self.open_menu(at, vec![share, open], cx);
    }

    /// The toolbar under the lines (`ROW`).
    pub(super) fn render_sel_bar(&self, indent: f32, this: WeakEntity<Self>) -> AnyElement {
        let Some(bar) = self.sel_bar.as_ref() else {
            return div().into_any_element();
        };
        let comment = this.clone();
        // A tool of the bar: its glyph and words, quiet inside the bar's ring (Design's 57).
        let tool =
            |id: &'static str, icon: &'static str, words: &'static str, tip: &'static str| {
                components::button(id, Kind::Quiet, Size::Inner)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icons::icon(icon).size(px(13.)).text_color(theme::muted()))
                    .child(words)
                    .tip(SharedString::from(tip))
            };
        let (ask, suggest, copy, more) =
            (this.clone(), this.clone(), bar.text.clone(), this.clone());
        let tools = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(36.))
            .px(px(4.))
            .rounded(px(10.))
            .bg(theme::floating())
            .border_1()
            .border_color(theme::float_ring())
            .shadow(theme::shadow(4))
            .text_size(px(12.5))
            .text_color(theme::body())
            .child(
                tool(
                    "sel-bar-ask",
                    "bot",
                    "Ask the agent",
                    "A note on these lines for your agent",
                )
                .on_click(move |_: &ClickEvent, _, cx| {
                    ask.update(cx, |w, cx| w.sel_ask(cx)).ok();
                }),
            )
            .when(bar.suggest, |d| {
                d.child(
                    tool(
                        "sel-bar-suggest",
                        "pencil",
                        "Suggest",
                        "Suggest a change to these lines",
                    )
                    .on_click(move |_: &ClickEvent, _, cx| {
                        suggest.update(cx, |w, cx| w.sel_suggest(cx)).ok();
                    }),
                )
            })
            .child(
                tool("sel-bar-copy", "copy", "Copy", "Copy the lines  ⌘C").on_click(
                    move |_: &ClickEvent, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
                    },
                ),
            )
            .child(
                components::icon_button("sel-bar-more", "ellipsis", Size::Inner)
                    .tip("More")
                    .on_click(move |e: &ClickEvent, _, cx| {
                        let at = e.position();
                        more.update(cx, |w, cx| w.sel_more(at, cx)).ok();
                    }),
            );
        // Comment, the filled FAB after the tools, floating over the code; not how many lines, the selection shows
        // them (the owner, 2026-12-20).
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
            .items_center()
            .gap(px(8.))
            .child(tools)
            .child(toolbar)
            .into_any_element()
    }
}
