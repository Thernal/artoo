//! Submit review (`artoo_requests::submit` keeps and draws its card): the tab opens it, gives it
//! the keyboard, sends what it submits and puts it in the tool window.

use super::Workspace;
use super::tools::ToolView;
use super::typing::{self, Input};
use artoo_requests_api::SubmitLook;
use gpui::{App, Context, KeyDownEvent, prelude::*};

impl Workspace {
    /// ⇧⌘↵ or "Submit review": the card, on Comment.
    pub(super) fn open_submit(&mut self, cx: &mut Context<Self>) {
        self.open_submit_on(false, cx);
    }

    /// Submit review's card, on Approve when `approve`: `a` with comments pending, the done card's Submit review
    /// (#188).
    pub(super) fn open_submit_on(&mut self, approve: bool, cx: &mut Context<Self>) {
        let merged = (self.current_request(cx))
            .and_then(|iid| self.find_request(iid, cx))
            .is_some_and(|m| m.state == crate::mr::MrState::Merged);
        if merged
            || !self.on_request_changes(cx)
            || !self
                .requests_api()
                .is_some_and(|r| r.open_submit(approve, cx))
        {
            return;
        }
        self.take_keyboard(Input::Submit, cx);
        cx.notify();
    }

    pub(super) fn close_submit(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.close_submit(cx);
        }
    }

    /// Submit review's card is open.
    pub(super) fn submitting(&self, cx: &App) -> bool {
        self.requests_api().is_some_and(|r| r.submitting(cx))
    }

    /// The card's keys (`Requests::submit_key`); ⌘↵ submits.
    pub(super) fn submit_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.requests_api().is_some_and(|r| r.submit_key(event, cx)) {
            self.run_submit(cx);
        }
    }

    /// Sends what the card submits (`Requests::submit`). Refused, the card comes back saying why.
    pub(super) fn run_submit(&mut self, cx: &mut Context<Self>) {
        let (Some(requests), Some(iid)) = (self.requests_api(), self.current_request(cx)) else {
            return;
        };
        if requests.submit(self.answered(iid, Self::say_refused, cx), cx) {
            self.show_waiting(iid, cx);
            cx.notify();
        }
    }

    /// Submit review, in the tool window while it is open (`Requests::submit_card`).
    pub(super) fn submit_tool(&self, cx: &mut Context<Self>) -> Option<ToolView> {
        let look = SubmitLook {
            active: self.has_keyboard(Input::Submit, cx),
            rich: self.settings.rich_comments,
            github: self.on_github(),
            agents: self.draft_agents(cx),
        };
        let (body, foot) = self.requests_api()?.submit_card(look, cx)?;
        Some(ToolView {
            title: "Submit review".into(),
            count: None,
            level: None,
            head: None,
            actions: Vec::new(),
            // A press anywhere in the window gives it the keyboard (#168).
            body: typing::input_box(body, Input::Submit, cx).into_any_element(),
            foot: Some(typing::input_box(foot, Input::Submit, cx).into_any_element()),
        })
    }
}
