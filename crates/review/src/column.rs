//! The diff's column (#165 I5d): the file's pane with the diff's toolbar over it — which range is shown, a part's
//! piece, then how it is drawn (`render_options`) —, the find bar and the line typed after `c` over its rows, then
//! the parts' cards; zen's one file at a reading width (#55); while nothing is shown, lines shimmering as the diff is
//! read or what to pick. What the shell and the other features put on it comes drawn in a `ColumnLook`.

use crate::pane::PaneLook;
use crate::review::{Host, Review};
use crate::{find, goline, toolbar};
pub use artoo_review_api::ColumnLook;
use artoo_review_api::ToolbarFold;
use artoo_shell_api::input_box;
use artoo_ui_kit::{island, motion, px, theme};
use gpui::{AnyElement, Context, Div, div, prelude::*};
use std::rc::Rc;

/// The most a file shown alone in zen is wide: a reading width (#55).
const READING_WIDTH: f32 = 1100.;

impl Review {
    /// The diff's column with what `look` brings: a press in its fields gives them the keyboard through the tab's
    /// `Frame`; its rows' pins and its clicks are `host`'s.
    pub fn render_column(
        &self,
        look: ColumnLook,
        host: Rc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.diff.is_none() {
            // Loading: the pane as it will stand — its border, the parts' lines over it (a request's title) and the
            // toolbar —, a shimmer of lines where the files will be (#56, 18), so nothing moves as the diff comes.
            if self.diff_task.is_some() {
                let ColumnLook {
                    border,
                    top,
                    bar,
                    under,
                    menu_open,
                    side,
                    ..
                } = look;
                return island()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .border_2()
                    .border_color(border)
                    .children(top)
                    .child(self.render_toolbar(bar, side, menu_open, host))
                    .children(under)
                    .child(div().p(px(24.)).child(motion::shimmer("diff-loading", 9)))
                    .into_any_element();
            }
            return island()
                .flex_1()
                .items_center()
                .justify_center()
                .text_color(theme::muted())
                .child("Select a commit or a version.")
                .into_any_element();
        }
        let ColumnLook {
            border,
            mut top,
            bar,
            under,
            menu_open,
            cards,
            alone,
            zen_one,
            typing,
            side,
        } = look;
        top.push(
            self.render_toolbar(bar, side, menu_open, host.clone())
                .into_any_element(),
        );
        top.extend(under);
        let this = cx.entity().downgrade();
        let frame = self.frame.as_ref().and_then(std::rc::Weak::upgrade);
        let boxed = |field: Div, id: &'static str| match &frame {
            Some(frame) => input_box(field, id, frame),
            None => field,
        };
        let find = self
            .render_find_bar(typing == Some(find::INPUT), this.clone())
            .map(|bar| boxed(bar, find::INPUT).into_any_element());
        // Painted last, over the rows that come after it.
        let goline = self
            .render_goline(typing == Some(goline::INPUT), this)
            .map(|prompt| {
                gpui::deferred(boxed(prompt, goline::INPUT))
                    .with_priority(1)
                    .into_any_element()
            });
        let cards = cards
            .into_iter()
            .map(|card| gpui::deferred(card).with_priority(1).into_any_element());
        let look = PaneLook {
            border,
            top,
            over: find.into_iter().chain(goline).chain(cards).collect(),
            alone,
        };
        let file = self.render_pane(look, host, cx);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().relative().flex_1().min_h_0().flex().map(|s| {
                if zen_one {
                    // One file at a reading width, the next one sliding in as it comes.
                    s.justify_center().child(motion::appear(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(READING_WIDTH))
                            .flex()
                            .child(file),
                        ("zen-file", self.file),
                        motion::BASE,
                        |d, v| d.top(px(16. * (1. - v))).opacity(v),
                    ))
                } else {
                    s.child(file)
                }
            }))
            .into_any_element()
    }

    /// What of the toolbar is in View ▾ for want of room, as it was last measured (#187).
    pub fn toolbar_fold(&self) -> ToolbarFold {
        self.tools.fold(self.stack.is_some())
    }

    /// The diff's toolbar, read left to right: what is shown (`bar`), then how it is drawn. What has no room folds
    /// into View ▾ (`toolbar_fold`); narrower still it wraps, how it is drawn under what is shown, never out of view.
    fn render_toolbar(
        &self,
        bar: Option<AnyElement>,
        side: Option<bool>,
        menu_open: bool,
        host: Rc<dyn Host>,
    ) -> Div {
        let fold = self.toolbar_fold();
        // The side panel's toggle first, lit while it is shown (Design's diff bar, `sidet`; ⌘J).
        let toggle = side.map(|on| {
            let host = host.clone();
            artoo_ui_kit::components::button(
                "diff-side-panel",
                artoo_ui_kit::components::Kind::Quiet,
                artoo_ui_kit::components::Size::Bar,
            )
            .w(px(artoo_ui_kit::height::ROW))
            .px(px(0.))
            .child(
                artoo_ui_kit::icons::icon("sidebar")
                    .size(px(16.))
                    .text_color(if on { theme::text() } else { theme::muted() }),
            )
            .relative()
            .when(on, |s| s.bg(theme::overlay(6)))
            // Its key while ⌘ is held (The Design's 14).
            .children(artoo_ui_kit::keys::held_cap("⌘J"))
            .tooltip_show_delay(artoo_ui_kit::hover::LONG)
            .tooltip(|_, cx| {
                cx.new(|_| artoo_ui_kit::hover::Tip("Side panel  ⌘J"))
                    .into()
            })
            .on_click(move |_, _, cx| host.pane(artoo_review_api::PaneEvent::SidePanel, cx))
        });
        if bar.is_none() {
            self.tools.left.set(0.);
        }
        let (left, whole) = (self.tools.clone(), self.tools.clone());
        div()
            .relative()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            // No rule under it: the files stand under it on the same ground (The Design's `.dbar`).
            .px(px(crate::stack::CARD_MARGIN))
            .pt(px(8.))
            .pb(px(10.))
            .children(toggle.map(|toggle| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(toggle)
                    // A hairline between the panel's toggle and what is shown.
                    .when(bar.is_some(), |s| {
                        s.child(div().w(px(1.)).h(px(16.)).bg(theme::border()))
                    })
            }))
            .children(bar.map(|bar| {
                // Measured with its count: without it, the width it comes back at stays.
                div()
                    .relative()
                    .flex_none()
                    .child(bar)
                    .child(toolbar::measure(move |w| {
                        fold < ToolbarFold::Count && left.left.replace(w) != w
                    }))
            }))
            .child(div().flex_1())
            .child(self.render_options(menu_open, fold, host))
            .child(toolbar::measure(move |w| whole.width.replace(w) != w))
    }
}
