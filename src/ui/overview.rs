//! What Overview's composers are the tab's to do (#241): the one at the end of its discussions — drawn empty
//! until it is written in —, + on a paragraph of the description for a note to the agent, and that note kept as a
//! draft on its place (`requests.description`).

use super::Workspace;
use super::composer::{Compose, Target};
use super::typing::Input;
use super::{discussion, px};
use crate::textedit::TextEdit;
use artoo_agents_api::places;
use artoo_requests_api::{OverviewComposer, OverviewComposers};
use artoo_ui_kit::{icons, theme};
use gpui::{AnyElement, App, Context, MouseButton, SharedString, WeakEntity, div, prelude::*};
use std::rc::Rc;

/// A composer of Overview, empty: at its discussions' end, or on a paragraph.
fn blank(target: Target) -> Compose {
    Compose {
        path: String::new(),
        old: false,
        first: None,
        line: 0,
        code: String::new(),
        edit: TextEdit::default(),
        at: String::new(),
        target,
        error: None,
        preview: false,
        pick: 0,
        closed: None,
        page: None,
        file: None,
        attachments: Vec::new(),
        emoji: None,
    }
}

/// The tab `this`'s composers on a request's Overview.
pub(super) fn overview_composers(this: WeakEntity<Workspace>) -> OverviewComposers {
    OverviewComposers(Rc::new(move |iid, cx| {
        let Some(tab) = this.upgrade() else {
            return OverviewComposer::default();
        };
        tab.read(cx).overview_composer(iid, this.clone(), cx)
    }))
}

impl Workspace {
    /// What a comment at Overview's end says while empty, with or without discussions (Design round 86, A2).
    pub(super) fn first_words(&self, _: &App) -> SharedString {
        "Start a discussion…".into()
    }

    fn overview_composer(&self, iid: u64, this: WeakEntity<Self>, cx: &App) -> OverviewComposer {
        // Nothing to post to: no host, or its token refused.
        if !self.host.as_ref().is_some_and(|h| h.available()) {
            return OverviewComposer::default();
        }
        let compose = self.compose.as_ref();
        let paragraph = match compose.map(|c| c.target) {
            Some(Target::Overview(i, k)) if i == iid && k > 0 => self
                .compose_box(this.clone(), cx)
                .map(|boxed| (k, boxed.into_any_element())),
            _ => None,
        };
        let end = match compose.and_then(Compose::overview) {
            Some(i) if i == iid => self
                .compose_box(this.clone(), cx)
                .map(|boxed| (true, boxed.into_any_element())),
            _ => Some((false, self.idle_composer(iid, this.clone(), cx))),
        };
        // The quiet line grows into the field and back.
        let end = end.map(|(open, now)| {
            let was = match open {
                true => Some(self.idle_composer(iid, this.clone(), cx)),
                // Just let go: it fades as its box closes.
                false => (self.compose.is_none())
                    .then(|| self.compose_shown().and_then(Compose::overview))
                    .flatten()
                    .filter(|&i| i == iid)
                    .and_then(|_| self.compose_box(this.clone(), cx))
                    .map(IntoElement::into_any_element),
            };
            super::motion::swap(&self.heights, "overview-composer", open, now, was)
        });
        let reply = match (self.compose_shown().map(|c| c.target), self.overview_reply) {
            // The same as in the diff and the Discussions window, a note for your agent (⇥) too.
            (Some(Target::Reply(ix) | Target::ThreadNote(ix)), Some(here)) if ix == here => self
                .reply_editor(this.clone(), cx)
                .map(|writing| (ix, writing)),
            _ => None,
        };
        let edits = self.overview_edits(iid, this, cx);
        OverviewComposer {
            end,
            paragraph,
            reply,
            ..edits
        }
    }

    /// The composer at the section's end before it is clicked: one quiet line (Design round 70 B1), its words and who
    /// it goes to. A click, or files dropped on it, opens the detailed composer in its place; Esc with nothing typed
    /// folds it back.
    fn idle_composer(&self, iid: u64, this: WeakEntity<Self>, cx: &App) -> AnyElement {
        let dropped = this.clone();
        div()
            .id("overview-composer-idle")
            .w_full()
            .h(px(44.))
            .px(px(11.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(artoo_ui_kit::tokens::RADIUS_LG))
            .border_1()
            .border_color(theme::border())
            .bg(theme::overlay(2))
            .cursor_text()
            .hover(|s| s.bg(theme::overlay(4)))
            .text_size(px(13.))
            .text_color(theme::quiet())
            .child(discussion::avatar(&self.me, true, 18.))
            .child(div().flex_1().min_w_0().child(self.first_words(cx)))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .child(
                        icons::icon("users")
                            .size(px(13.))
                            .text_color(theme::quiet()),
                    )
                    .child(format!("Everyone on {}", super::words::number(iid))),
            )
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                this.update(cx, |this, cx| this.start_overview_comment(iid, cx))
                    .ok();
            })
            .on_drop(move |paths: &gpui::ExternalPaths, _, cx| {
                let paths = paths.paths().to_vec();
                dropped
                    .update(cx, |this, cx| {
                        this.start_overview_comment(iid, cx);
                        this.attach_files(paths, cx);
                    })
                    .ok();
            })
            .into_any_element()
    }

    /// A comment at the end of request `iid`'s Overview, for everyone on it until ⇥; the one already open stays.
    pub(super) fn start_overview_comment(&mut self, iid: u64, cx: &mut Context<Self>) {
        if self.compose.as_ref().and_then(Compose::overview) != Some(iid) {
            self.open_overview(blank(Target::Request(iid)), cx);
            if let Some(requests) = self.requests_api() {
                requests.overview_end(cx);
            }
        }
    }

    /// `start_overview_comment` on the request open, `text` written in it: a reminder's names.
    pub(super) fn start_overview_comment_with(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(iid) = self.current_request(cx) else {
            return;
        };
        self.start_overview_comment(iid, cx);
        if let Some(compose) = self.compose.as_mut()
            && compose.edit.text().trim().is_empty()
        {
            compose.edit = crate::textedit::TextEdit::new(text.to_owned());
            compose.edit.move_to(crate::textedit::Move::End, false);
        }
        cx.notify();
    }

    /// + on paragraph `k` of the description on screen.
    pub(super) fn start_paragraph_note(&mut self, k: u32, cx: &mut Context<Self>) {
        let Some(iid) = self.current_request(cx) else {
            return;
        };
        let target = Target::Overview(iid, k);
        if self.compose.as_ref().map(|c| c.target) != Some(target) {
            self.open_overview(blank(target), cx);
        }
    }

    fn open_overview(&mut self, compose: Compose, cx: &mut Context<Self>) {
        self.compose = Some(compose);
        self.take_keyboard(Input::Compose, cx);
        self.reset_field_edit();
        self.set_inbox_reply(None, cx);
        self.refresh_rows(cx);
        self.rv().remeasure_pages(cx);
        cx.notify();
    }

    /// ⇧⌘↵ on a note on request `iid`'s Overview: kept as a draft on its place, paragraph `k` of the description
    /// or with 0 the request. Whether it was.
    pub(super) fn add_overview_note(&mut self, iid: u64, k: u32, cx: &mut Context<Self>) -> bool {
        let Some(compose) = self.compose.as_ref() else {
            return false;
        };
        let body = compose.edit.text().trim().to_owned();
        if body.is_empty() || compose.waiting() {
            return false;
        }
        let data = (self.requests_api()).and_then(|r| r.description_place(iid, k, cx));
        let Some(on) =
            data.and_then(|data| places::on(cx, artoo_requests_api::DESCRIPTION_PLACE, &data))
        else {
            return false;
        };
        let mut note = places::note(on, body);
        note.branch = self.page_branch(cx);
        let note = self.aimed(note, cx);
        self.agents.add_comment(note, cx);
        self.compose = None;
        self.copied = false;
        self.refresh_rows(cx);
        cx.notify();
        true
    }
}
