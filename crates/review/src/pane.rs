//! The file's pane (#11, #22, #78): the island the diff's rows are drawn in — over them the file's line (its path,
//! the working tree's word, its note, its changes with ↑ ↓, how its rows were built), a notice the reviewer did not
//! ask for, and the rows or what stands in their place (nothing changed, a generated file folded, a document's page,
//! an image). What other features put on it comes drawn in a `PaneLook`; a click on it goes to the host
//! (`PaneEvent`).

use crate::diff_view::{file_tag, kind_letter};
use crate::review::{Host, PaneEvent, Review};
use crate::reviewed::State;
use crate::toolbar::ToolRoom;
use artoo_review_api::viewers::Drawing;
use artoo_review_api::{SinceRead, ToolbarFold};
use artoo_ui_kit::components;
use artoo_ui_kit::format::plural;
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{ISLAND_RADIUS, ROW_RADIUS, hover, island, keys, px, theme};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, MouseButton, Rgba, Stateful, canvas, div,
    prelude::*,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What other features put on the file's pane, drawn by them.
pub struct PaneLook {
    /// The pane's border: whether the keyboard works in it.
    pub border: Rgba,
    /// Over the file's line, in order: a new request's switch, the since bar, the toolbar.
    pub top: Vec<AnyElement>,
    /// On the file's line after its changes: the app it opens in.
    pub open_in: Option<AnyElement>,
    /// Over the rows, in order: the find bar, the go-to-line prompt, the done card.
    pub over: Vec<AnyElement>,
    /// The file as a page, when it is shown so (`shows_page`).
    pub alone: Option<AnyElement>,
}

/// What stands in the place of a diff with no file: `No changes`, and in what changed since the version you viewed
/// why there is none, with how many files are as they were (the words of its list's foot, which an empty diff has
/// not).
fn no_changes(since: Option<SinceRead>) -> (String, Option<String>) {
    let Some(since) = since else {
        return ("No changes".to_owned(), None);
    };
    (
        format!(
            "No changes since v{}, the version you viewed",
            since.version
        ),
        since
            .unchanged
            .filter(|&n| n > 0)
            .map(|n| format!("{n} unchanged")),
    )
}

impl Review {
    /// The file's pane, with what `look` brings; its rows' pins and its clicks are `host`'s.
    pub fn render_pane(
        &self,
        look: PaneLook,
        host: Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(diff) = self.diff.clone() else {
            return div().into_any_element();
        };
        let PaneLook {
            border,
            top,
            open_in,
            over,
            alone,
        } = look;
        let file = diff.files.get(self.file);
        // With every file in one scroll, Open in is the stuck header's: the tab drew it before the review is
        // updated, and asking it now would read the review again (#188).
        let (open_in, stuck_open_in) = match self.stack {
            Some(_) => (None, open_in),
            None => (open_in, None),
        };
        let event = |event: fn() -> PaneEvent| {
            let host = host.clone();
            move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| host.pane(event(), cx)
        };
        let body = match (file, &self.data) {
            _ if self.stack.is_some() => self.render_rows(host.clone(), cx).into_any_element(),
            (Some(f), _) if self.generated_folded(f) => {
                let path = f.path().to_owned();
                let unfold = host.clone();
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_color(theme::muted())
                    .child(format!(
                        "{} is generated: {} changed lines are folded.",
                        path.rsplit('/').next().unwrap_or(&path),
                        f.added + f.removed
                    ))
                    .child(
                        div()
                            .id("unfold-generated")
                            .px_3()
                            .h(px(artoo_ui_kit::height::ROW))
                            .flex()
                            .items_center()
                            .rounded(px(ROW_RADIUS))
                            .bg(theme::hover())
                            .text_color(theme::text())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::selected()))
                            .child("Show it anyway")
                            // Its key only while ⌘ is held (Design round 76 A1).
                            .child(artoo_ui_kit::keys::caps("↵", artoo_ui_kit::keys::On::Plain))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                unfold.pane(PaneEvent::Unfold(path.clone()), cx)
                            }),
                    )
                    .into_any_element()
            }
            (None, _) => {
                let (said, rest) = no_changes(self.since);
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .text_color(theme::muted())
                    .child(said)
                    .children(rest.map(|rest| {
                        div()
                            .text_size(px(11.))
                            .text_color(theme::faint())
                            .child(rest)
                    }))
                    .into_any_element()
            }
            (Some(file), _) if let Some(viewer) = self.viewer_of(file) => (viewer.draw)(
                &Drawing {
                    file,
                    ix: self.file,
                    alone: true,
                    host: &host,
                    review: self,
                    ready: RefCell::new(alone),
                },
                cx,
            ),
            (Some(file), _) if file.hunks.is_empty() => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme::muted())
                .child(
                    file.note
                        .clone()
                        .unwrap_or_else(|| "No content changes".to_owned()),
                )
                .into_any_element(),
            (Some(_), None) => div().flex_1().into_any_element(),
            (Some(_), Some(_)) => self.render_rows(host.clone(), cx).into_any_element(),
        };
        let mode_note = self.data.as_ref().and_then(|d| d.mode_note.clone());
        let pressed = host.clone();
        island()
            .relative()
            .flex_1()
            .min_w_0()
            // Never taller than the window: a page scrolls inside it (#11).
            .min_h_0()
            .bg(theme::editor())
            .border_2()
            .border_color(border)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                pressed.pane(PaneEvent::Pressed, cx)
            })
            .children(top)
            // With every file in one scroll the file's line is gone: the card's own header has what it said, and
            // sticks (#188, Design A3).
            .children(file.filter(|_| self.stack.is_none()).map(|f| {
                let path = match (&f.old_path, &f.new_path) {
                    (Some(old), Some(new)) if old != new => format!("{old} → {new}"),
                    _ => f.path().to_owned(),
                };
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(36.))
                    .px_4()
                    .border_b_1()
                    .border_color(theme::island_border())
                    .child(kind_letter(f, false))
                    .map(|s| {
                        let path = hover::path_named("file-path", path);
                        // Changed since it was ticked: said beside the path (#209).
                        match self.ticked_chip(self.file) {
                            Some(chip) => s
                                .child(path.flex_shrink(1.).min_w_0())
                                .child(chip)
                                .child(div().flex_1()),
                            None => s.child(path.flex_1()),
                        }
                    })
                    // The working tree's part it is (#22): staged, not staged, untracked; with
                    // every file in one scroll the card's own header has it.
                    .children(
                        self.stack
                            .is_none()
                            .then(|| file_tag(diff.tags.word(self.file)))
                            .flatten(),
                    )
                    // What the decorators say of it (its owners).
                    .children(self.badges(f, cx))
                    // An SVG read as its source can go back to the picture.
                    .children(
                        (self.page.is_source(f.path()) && crate::image_view::is_svg(f)).then(
                            || {
                                // Image · Source as glyphs, each named in its tooltip.
                                components::segments()
                                    .child(
                                        components::segment_glyph("svg-image", "image", false)
                                            .tip("Image")
                                            .on_click(event(|| PaneEvent::SvgSource(false))),
                                    )
                                    .child(
                                        components::segment_glyph("svg-source", "code", true)
                                            .tip("Source")
                                            .on_click(event(|| PaneEvent::SvgSource(true))),
                                    )
                            },
                        ),
                    )
                    // With every file in one scroll the card's own header has the document's switch.
                    .children(
                        self.stack
                            .is_none()
                            .then(|| self.switch_of(self.file, cx.entity().downgrade()))
                            .flatten(),
                    )
                    // Changed since the version you viewed: its steps (Design round 87, D1).
                    .children(self.since_step(self.file))
                    .children(
                        self.review_chip(self.file, &host, cx)
                            .map(|chip| chip.on_click(event(|| PaneEvent::Review))),
                    )
                    .children(
                        (!f.hunks.is_empty())
                            .then_some(f.note.clone())
                            .flatten()
                            .map(|n| div().text_color(theme::warning()).child(n)),
                    )
                    .children(self.change_nav(&host))
                    // The file in the app it belongs to, at the change (#78); ▾ the others.
                    .children(open_in)
                    .children(mode_note.clone().map(|n| {
                        let unavailable = n.starts_with("Structural diff");
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(if unavailable {
                                theme::warning()
                            } else {
                                theme::faint()
                            })
                            .child(n)
                    }))
            }))
            .children(over)
            .children(self.notice.as_ref().map(|notice| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_3()
                    .mx(px(8.))
                    .mt(px(6.))
                    .px_3()
                    .py(px(6.))
                    .rounded(px(ROW_RADIUS))
                    .bg(theme::warning_bg())
                    .text_size(px(12.))
                    .text_color(theme::warning())
                    .child(div().flex_1().child(notice.text.clone()))
                    .child(
                        div()
                            .id("notice-undo")
                            .px_2()
                            .rounded(px(ROW_RADIUS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover()))
                            .child("Undo")
                            .on_click(event(|| PaneEvent::UndoNotice)),
                    )
                    .child(
                        div()
                            .id("notice-dismiss")
                            .px_2()
                            .rounded(px(ROW_RADIUS))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover()))
                            .child("✕")
                            .on_click(event(|| PaneEvent::DismissNotice)),
                    )
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when(self.stack.is_none(), |s| s.px(px(4.)).pt(px(4.)).pb(px(6.)))
                    // Under the toolbar, the files' cards stand on its colour, the diff's own: no darker ground
                    // (the owner, 2026-11-27, the third time asked).
                    .when(self.stack.is_some(), |s| {
                        s.bg(theme::editor()).rounded_b(px(ISLAND_RADIUS))
                    })
                    .child(body)
                    .children(self.stuck_header(stuck_open_in, &host, cx)),
            )
            .into_any_element()
    }

    /// How the diff is drawn, the toolbar's right: Split · Unified, Expand all or Collapse all with every file in
    /// one scroll, View ▾ (`menu_open` while its menu is); the same toggles live in the View menu, and what `fold`
    /// folds is only there (#187). Each is measured as drawn.
    pub fn render_options(&self, menu_open: bool, fold: ToolbarFold, host: Rc<dyn Host>) -> Div {
        let event = |event: PaneEvent| {
            let host = host.clone();
            move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                host.pane(event.clone(), cx)
            }
        };
        let o = self.options;
        let (bounds, menu) = (self.view_button.clone(), host.clone());
        // What is on screen is marked (#186): a diff too narrow to split is drawn unified, and says so; Split
        // chosen there still splits once the diff has the room.
        let unified = o.unified || self.narrow;
        let tools = self.tools.clone();
        let measured = move |part: fn(&ToolRoom) -> &std::cell::Cell<f32>, el: AnyElement| {
            let tools = tools.clone();
            div()
                .relative()
                .flex_none()
                .child(el)
                .child(crate::toolbar::measure(move |w| {
                    part(&tools).replace(w) != w
                }))
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .when(fold < ToolbarFold::Layout, |s| {
                s.child(measured(
                    |t| &t.layout,
                    crate::toolbar::layout(
                        unified,
                        self.narrow,
                        event(PaneEvent::Unified(false)),
                        event(PaneEvent::Unified(true)),
                    ),
                ))
            })
            .children(
                (self.stack.is_some() && fold < ToolbarFold::Collapse).then(|| {
                    let folded = self.any_folded();
                    measured(
                        |t| &t.collapse,
                        crate::toolbar::expand_all(folded, event(PaneEvent::ExpandAll { folded })),
                    )
                }),
            )
            // View ▾ on its own, as the requests' list draws Display ▾ (the owner, 2026-11-26).
            .child(measured(
                |t| &t.view,
                crate::toolbar::view_button(menu_open)
                    .relative()
                    .child({
                        let bounds = bounds.clone();
                        canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                            .absolute()
                            .size_full()
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        // The menu hangs from the button.
                        if let Some(under) = bounds.get() {
                            menu.pane(PaneEvent::ViewMenu { under }, cx)
                        }
                    })
                    .into_any_element(),
            ))
    }

    /// The file's changes and the way between them: `± 1` (`± 2/3` once stepped), ↑ and ↓ (n and p step too); all
    /// of it goes in a diff under 600 px (#80). On the file's line, or on the active card's header (#188).
    pub(crate) fn change_nav(&self, host: &Rc<dyn Host>) -> Option<Div> {
        (!self.changes.is_empty()).then(|| {
            let total = self.changes.len();
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(2.))
                // The header's own click folds the card.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .when(!self.tight, |s| {
                    let (words, tip) = match self.change_at {
                        Some(at) => (
                            format!("± {}/{total}", at + 1),
                            format!("Change {} of {total} in this file", at + 1),
                        ),
                        None => (
                            format!("± {total}"),
                            format!("{} in this file", plural(total, "change")),
                        ),
                    };
                    // No ↑ ↓ beside it (the owner, 2026-11-26: not in the design, and n p step already); a click
                    // steps to the next change.
                    let host = host.clone();
                    s.child(
                        div()
                            .id("change-at")
                            .mr(px(4.))
                            .px(px(4.))
                            .rounded(px(ROW_RADIUS))
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
                            .child(words)
                            .tip_two(tip, keys::text("Next  n · Previous  p").into_owned())
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                host.pane(PaneEvent::Step { forward: true }, cx)
                            }),
                    )
                })
        })
    }

    /// The header of the card at the top of the rows, kept there while its rows scroll under it (#188, Design A3):
    /// once its own has scrolled past, unless it is folded.
    fn stuck_header(
        &self,
        open_in: Option<AnyElement>,
        host: &Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let stack = self.stack.as_ref()?;
        let top = self.diff_list.logical_scroll_top();
        let (b, inside) = stack.locate(top.item_ix);
        let file = stack.blocks.get(b)?.file;
        if inside == 0 || self.folded(file) {
            return None;
        }
        let this = cx.entity().downgrade();
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bg(theme::editor())
                .child(self.render_header(file, true, open_in, this, host, cx))
                .into_any_element(),
        )
    }

    /// The chip on the file's line: mark file `ix` read, and the key; none where nothing is marked.
    fn review_chip(&self, ix: usize, host: &Rc<dyn Host>, cx: &gpui::App) -> Option<Stateful<Div>> {
        let state = self.review_state(ix)?;
        // Branches' files: a `☐ Viewed` box (#209).
        if self.viewing() {
            return Some(crate::reviewed::viewed_box(
                "review-chip",
                "Viewed",
                state == State::Done,
                false,
            ));
        }
        Some(
            div()
                .id("review-chip")
                .flex_none()
                .h(px(24.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(ROW_RADIUS))
                .text_size(px(12.))
                .text_color(if state == State::Done {
                    theme::added()
                } else {
                    theme::muted()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
                .child(match state {
                    State::Done => "✓ Reviewed".to_owned(),
                    State::Stale => self.stale_chip(ix, host, cx),
                    State::Open => "Mark reviewed".to_owned(),
                })
                .child(keys::caps(
                    if state == State::Done { "⇧V" } else { "V" },
                    keys::On::Plain,
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_since_the_version_read_is_never_empty_without_saying_why() {
        assert_eq!(no_changes(None), ("No changes".to_owned(), None));
        let since = |unchanged| {
            no_changes(Some(SinceRead {
                version: 2,
                unchanged,
            }))
        };
        let said = "No changes since v2, the version you viewed".to_owned();
        assert_eq!(
            since(Some(8)),
            (said.clone(), Some("8 unchanged".to_owned()))
        );
        assert_eq!(since(None), (said, None));
    }
}
