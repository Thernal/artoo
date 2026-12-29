//! The page of the space on screen (#71), under its bar (`bar.rs`): the Inbox, Code's project or
//! a file, the list of branches or requests at their space's root (#72), a branch's or a
//! request's page — each its feature's pages (`render_pages`).
//! Code is the project's tree beside its folder page or a file's tabs (`code.rs`, #75).

use super::Workspace;
use artoo_shell_api::Slot;
use artoo_ui_kit::menu::OwnMenu;
use artoo_ui_kit::{island_frame, island_ring, pane_rule};
use gpui::{AnyElement, Context, div, prelude::*};

impl Workspace {
    /// The page's panel and the tool window beside it (Design round 67: the tool window a panel of its own, from the
    /// top), measured as drawn: the diff's room is what it leaves (#195). It does not change as the side panel folds
    /// or the tool window floats, so the room it gives settles.
    pub(super) fn render_page_row(
        &self,
        bar: Option<AnyElement>,
        foot: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let measured = self.pages_width.clone();
        let measure = gpui::canvas(
            move |bounds, window, _| {
                let width = f32::from(bounds.size.width) / super::ui_zoom();
                if (measured.replace(width) - width).abs() > 0.5 {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .child(measure)
            .child(self.render_space(bar, foot, cx))
            .children(self.render_tool(cx))
            .into_any_element()
    }

    /// The page in one panel (Design's `.main`, round 67): its own header `bar` and, under a rule, its panes; `foot`
    /// over its bottom left (where a ⌘-marked link goes).
    fn render_space(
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
        // The lists take the header as their pane's (`list_page`, `Frame::list_head`). One left untaken once the
        // frame is drawn (a page of the space that draws no list) is drawn over the page from the next frame, until a
        // list takes one again.
        let menus = self.list_menus(cx);
        let (bar, menus) = if self.head_in_list() {
            let head = div()
                .flex_none()
                .flex()
                .flex_col()
                .children(bar.map(|bar| div().flex().flex_col().child(bar).child(pane_rule(false))))
                .children(menus);
            *self.list_head.borrow_mut() = Some(head.into_any_element());
            let tab = cx.weak_entity();
            cx.defer(move |cx| {
                tab.update(cx, |this, cx| {
                    if this.list_head.borrow_mut().take().is_some() {
                        this.list_head_untaken.set(true);
                        cx.notify();
                    }
                })
                .ok();
            });
            (None, None)
        } else {
            (bar, menus)
        };
        let (more, tab) = (self.page_more.clone(), self.frame.clone());
        island_frame()
            .border_0()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            // Where nothing has a menu of its own, the page's.
            .own_menu(move |at, _, cx| {
                let groups = more.borrow().clone();
                if !groups.is_empty() {
                    tab.menu(at, groups, cx);
                }
            })
            // Where the panel begins: the path in the window's header starts over it.
            .child({
                let left = self.page_left.clone();
                gpui::canvas(
                    move |bounds, window, _| {
                        let x = f32::from(bounds.origin.x) / super::ui_zoom();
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
                    44.,
                    div().flex().flex_col().child(bar).child(pane_rule(false)),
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
                            36. + 1.,
                            div()
                                .flex()
                                .flex_col()
                                .child(self.rv().render_zen_head(
                                    self.header_title(cx),
                                    self.zen_one,
                                    cx,
                                ))
                                .child(pane_rule(false)),
                            cx,
                        )
                    }),
            )
            .children(menus)
            .child(self.swipe_frame(super::swipe::Over::Page, body.into_any_element(), cx))
            // Customize bar's sheet, under the bar (Design round 67, D1).
            .children(self.render_bar_sheet(cx))
            .children(foot)
            .child(island_ring())
            .into_any_element()
    }

    /// A list beside its preview (the Inbox's, Branches', Merge requests', Plugins'): the page's header is the list
    /// pane's head, the preview's own head on its line (Design round 72 A2; Plugins' round 74 B1).
    pub(super) fn head_in_list(&self) -> bool {
        self.zen.is_none()
            && !self.compact()
            && (self.at_root_list() || self.at_inbox())
            && !self.list_head_untaken.get()
    }

    /// The page's header for the list drawn now (`head_in_list`), taken once; a list drawing again after its header
    /// was drawn over the page asks for it back from the next frame.
    pub(super) fn take_list_head(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.list_head_untaken.replace(false) {
            cx.notify();
        }
        self.list_head.borrow_mut().take()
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
                .flex()
                .flex_col()
                .child(menus)
                .child(pane_rule(false))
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
                    .child(pane_rule(false)),
                cx,
            ),
        )
    }
}
