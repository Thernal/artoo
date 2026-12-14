//! The page of the space on screen (#71), under its bar (`bar.rs`): the Inbox, Code's project or
//! a file, the list of branches or requests at their space's root (#72), a branch's or a
//! request's page — each its feature's pages (`render_pages`).
//! Code is the project's tree beside its folder page or a file's tabs (`code.rs`, #75).

use super::{Workspace, gap, px};
use artoo_shell_api::Slot;
use gpui::{AnyElement, Context, div, prelude::*};

impl Workspace {
    /// The page under its own header `bar`, `foot` over its bottom left (where a ⌘-marked link goes).
    pub(super) fn render_space(
        &self,
        bar: Option<AnyElement>,
        foot: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = match (self.nav.space, self.nav_page()) {
            // What the project lacks for the space, in its middle (#210).
            (space, _) if let Some(missing) = self.missing_page(space, cx) => missing,
            // A page a feature draws: the Inbox, Code's tree beside its folder page or a file's tabs
            // (#75), the lists of Branches and Merge requests.
            (space, page) if let Some(pages) = self.pages_drawing(space, page) => {
                self.render_pages(pages, cx)
            }
            // A space whose pages nobody draws in this tab (Code without the host it needs): nothing.
            _ => div().flex_1(),
        };
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            // Where the panel begins: the path in the window's header starts over it.
            .child({
                let left = self.page_left.clone();
                gpui::canvas(
                    move |bounds, window, _| {
                        let x = f32::from(bounds.origin.x);
                        if left.replace(x) != x {
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            })
            // The page's own header, its tabs and actions; zen has its own line instead.
            .children(bar.map(|bar| {
                self.zen_strip(
                    "bar-zen",
                    self.zen.is_none(),
                    44. + gap(),
                    div().flex().flex_col().child(bar).child(div().h(px(gap()))),
                    cx,
                )
            }))
            .children(
                self.shown_diff(cx)
                    .as_ref()
                    .filter(|_| self.zen.is_some() || self.motion.recent("zen"))
                    .map(|_| {
                        self.zen_strip(
                            "zen-head",
                            self.zen.is_some(),
                            36. + gap(),
                            div()
                                .flex()
                                .flex_col()
                                .child(self.rv().render_zen_head(
                                    self.header_title(cx),
                                    self.zen_one,
                                    cx,
                                ))
                                .child(div().h(px(gap()))),
                            cx,
                        )
                    }),
            )
            .children(self.list_menus(cx))
            .child(self.swipe_frame(body.into_any_element(), cx))
            // Customize bar's sheet, under the bar (Design round 67, D1).
            .children(self.render_bar_sheet(cx))
            .children(foot)
            .into_any_element()
    }

    /// The requests list's menus under its tabs (Design round 69 A4): State, Group and Sort, each saying what it sets.
    fn list_menus(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.nav.space == super::spaces::REQUESTS
            && self.nav_page().is_none()
            && self.requests_available(cx)
            && self.zen.is_none();
        let (_, menus) = self.request_filters(cx).filter(|_| list)?;
        Some(
            div()
                .flex_none()
                .pb(px(gap()))
                .child(menus)
                .into_any_element(),
        )
    }

    /// What the page is of, the parts' (a request being written, a request's line, a branch's, the
    /// head over a diff), while a diff is shown: zen folds it up as it does the bar (the most a
    /// commit's header is tall, its message open or not).
    pub(super) fn render_identity(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let identity = self
            .shown_diff(cx)
            .is_some()
            .then_some(())
            .filter(|_| self.zen.is_none() || self.motion.recent("zen"))
            .and_then(|_| self.piece(Slot::Identity, cx))?;
        Some(
            self.zen_strip(
                "identity-zen",
                self.zen.is_none(),
                if self.branches().is_some_and(|b| b.message_open(cx)) {
                    320.
                } else {
                    110.
                },
                div()
                    .flex()
                    .flex_col()
                    .child(identity)
                    .child(div().h(px(gap()))),
                cx,
            ),
        )
    }
}
