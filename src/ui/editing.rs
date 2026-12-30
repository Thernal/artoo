//! Editing a request that is there (Design round 46): its title where it stands (↵ saves, esc leaves it), its
//! description in place — kept on this Mac until saved or cancelled, ⌘↵ saves —, its state (`Draft ▾`), and an
//! agent's proposal (`edit_request`) shown over the description with Compare, Discard and Save: nothing is sent
//! to the host without the reviewer's press. Only where the host lets you edit.

use super::Workspace;
use super::composer::{Change, Compose, Target};
use super::input;
use super::lists::Field;
use super::menu::{Act, Entry};
use super::px;
use super::typing::Input;
use crate::textedit::TextEdit;
use artoo_core::mr::Edits;
use artoo_core::request_edits::{self, Mark, Proposal};
use artoo_requests_api::{Editable, OverviewComposer};
use artoo_ui_kit::{ROW_RADIUS, hover::Hover, icons, theme};
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, HighlightStyle, Pixels, Point,
    StrikethroughStyle, StyledText, WeakEntity, div, prelude::*,
};

impl Workspace {
    /// The open request when you may edit it.
    pub(super) fn editable(&self, cx: &App) -> Option<(u64, Editable)> {
        let iid = self.current_request(cx)?;
        let now = self.requests_api()?.editable(iid, cx)?;
        now.can.then_some((iid, now))
    }

    /// The description of request `iid` as its host has it, when it is the one open.
    pub(super) fn description_now(&self, iid: u64, cx: &App) -> Option<String> {
        self.editable(cx)
            .filter(|(open, _)| *open == iid)
            .map(|(_, now)| now.description)
    }

    /// The host as a button names it.
    fn host_name(&self) -> &'static str {
        match self.on_github() {
            true => "GitHub",
            false => "GitLab",
        }
    }

    /// Sends `edits` of request `iid`; `after` runs once the host took them. Refused, the error says why and what
    /// was typed stays.
    pub(super) fn send_edits(
        &mut self,
        iid: u64,
        edits: Edits,
        after: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        if self.saving_edit.is_some() {
            return;
        }
        let this = cx.weak_entity();
        let what = match (edits.reopen, edits.close) {
            (true, _) => "Not reopened",
            (_, true) => "Not closed",
            _ => "Not saved",
        };
        let done = Box::new(move |result: Result<(), Option<String>>, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.saving_edit = None;
                match result {
                    Ok(()) => {
                        // Touched: its open row stays (#194).
                        this.nav.touched(iid);
                        after(this, cx);
                    }
                    Err(Some(why)) => {
                        this.error = Some(format!("{what} — {why}").into());
                    }
                    Err(None) => {}
                }
                cx.notify();
            })
            .ok();
        });
        if requests.edit(iid, edits, done, cx) {
            self.saving_edit = Some(iid);
            cx.notify();
        }
    }

    // ---- the title

    /// The pencil or a double click: the title becomes a field.
    pub(super) fn start_title_edit(&mut self, cx: &mut Context<Self>) {
        let Some((iid, now)) = self.editable(cx) else {
            return;
        };
        self.renaming = None;
        self.renaming_group = None;
        self.label_name = now.title;
        self.title_editing = Some(iid);
        self.start_field(Field::Title, cx);
    }

    /// ↵: the title saved; unchanged or empty, the field goes with nothing sent.
    pub(super) fn save_title(&mut self, cx: &mut Context<Self>) {
        let title = self.label_name.trim().to_owned();
        let Some((iid, now)) = self.editable(cx) else {
            return self.cancel_title(cx);
        };
        if self.title_editing != Some(iid) || title.is_empty() || title == now.title {
            return self.cancel_title(cx);
        }
        // The host says a draft in the title on GitLab: what is typed says it.
        let edits = Edits {
            title: Some(title),
            ..Default::default()
        };
        self.send_edits(iid, edits, |this, cx| this.cancel_title(cx), cx);
    }

    /// Esc or a press elsewhere: the title as it was.
    pub(super) fn cancel_title(&mut self, cx: &mut Context<Self>) {
        self.title_editing = None;
        if self.field == Some(Field::Title) {
            self.field = None;
            self.label_name.clear();
        }
        cx.notify();
    }

    // ---- the state

    /// `Draft ▾`: Mark as ready, or back; and editing the title and the description.
    /// Your draft marked as ready (the bar's button in Merge's place, Design round 69 B3).
    pub(super) fn mark_ready(&mut self, cx: &mut Context<Self>) {
        let Some((iid, now)) = self.editable(cx) else {
            return;
        };
        if now.draft {
            let edits = Edits {
                draft: Some(false),
                ..Default::default()
            };
            self.send_edits(iid, edits, |_, _| {}, cx);
        }
    }

    /// Reopen on a closed request (Design round 95, R3): open again on the host, and read again with its list.
    pub(super) fn reopen_request(&mut self, cx: &mut Context<Self>) {
        if let Some(iid) = self.current_request(cx) {
            self.reopen(iid, cx);
        }
    }

    /// Request `iid` open again, when it is closed.
    pub(super) fn reopen(&mut self, iid: u64, cx: &mut Context<Self>) {
        if !self.is_closed(iid, cx) {
            return;
        }
        let edits = Edits {
            reopen: true,
            ..Default::default()
        };
        let read = move |this: &mut Self, cx: &mut Context<Self>| {
            this.load_requests(cx);
            if let Some(requests) = this.requests_api() {
                requests.read_open(iid, cx);
            }
        };
        self.send_edits(iid, edits, read, cx);
    }

    pub(super) fn state_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((iid, now)) = self.editable(cx) else {
            return;
        };
        let draft = now.draft;
        let (mark, is) = match draft {
            true => ("Mark as ready", "Draft  \u{b7}  now"),
            false => ("Mark as draft", "Open  \u{b7}  now"),
        };
        let turn = Entry::new(
            mark,
            Act::new(move |this, _, cx| {
                let edits = Edits {
                    draft: Some(!draft),
                    ..Default::default()
                };
                this.send_edits(iid, edits, |_, _| {}, cx);
            }),
        );
        // On your own draft's Overview ⇧⌘R does it too.
        let turn = match draft && self.page_section(cx) == Some(super::nav::Section::Overview) {
            true => turn.key("\u{21e7}\u{2318}R"),
            false => turn,
        };
        let edit = Entry::new(
            "Edit title and description\u{2026}",
            Act::new(|this, _, cx| this.start_description_edit(cx)),
        )
        .key("E");
        let target = Entry::new(
            "Change the target branch\u{2026}",
            Act::new(move |this, _, cx| {
                this.change_target(Some(super::request_facts::drop_at(at)), cx)
            }),
        );
        let close = Entry::new(
            super::words::say("Close merge request"),
            Act::new(|this, _, cx| this.close_request(cx)),
        );
        let groups = vec![vec![turn, Entry::off(is)], vec![edit, target], vec![close]];
        self.open_menu(at, groups, cx);
    }

    /// The head's `+N` (#256): every reviewer, where each stands at the row's end; a click copies their `@username`
    /// for a mention.
    pub(super) fn reviewers_menu(
        &mut self,
        at: Point<Pixels>,
        reviewers: Vec<artoo_requests_api::ReviewerSeen>,
        cx: &mut Context<Self>,
    ) {
        let rows = reviewers
            .into_iter()
            .map(|r| {
                let mention = format!("@{}", r.login.clone().unwrap_or_else(|| r.name.clone()));
                Entry::new(
                    r.name,
                    Act::new(move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(mention.clone()))
                    }),
                )
                .icon(r.icon)
                .key(r.said)
            })
            .collect();
        self.open_menu(at, vec![rows], cx);
    }

    /// ⇧⌘R on the Overview of your own request while it is a draft: marked ready (Design round 46, the owner's
    /// answer). Whether it was one; anywhere else the key is Search requests'.
    pub(super) fn mark_ready_here(&mut self, cx: &mut Context<Self>) -> bool {
        if self.page_section(cx) != Some(super::nav::Section::Overview) || self.compose.is_some() {
            return false;
        }
        let Some((iid, _)) = self.editable(cx).filter(|(_, now)| now.draft) else {
            return false;
        };
        let login = self.request_login(cx);
        let mine = (self.find_request(iid, cx))
            .is_some_and(|m| login.as_deref().is_some_and(|l| l == m.author_login));
        if !mine {
            return false;
        }
        let edits = Edits {
            draft: Some(false),
            ..Default::default()
        };
        self.send_edits(iid, edits, |_, _| {}, cx);
        true
    }

    // ---- the description

    /// A double click, E, or the state's menu: the description in the composer's editor, with what was left in it
    /// before.
    pub(super) fn start_description_edit(&mut self, cx: &mut Context<Self>) {
        let (Some((iid, now)), Some(root)) = (self.editable(cx), self.root.clone()) else {
            return;
        };
        let target = Target::Edit(Change::Description(iid));
        if self.compose.as_ref().is_some_and(|c| c.target == target) {
            self.take_keyboard(Input::Compose, cx);
            return cx.notify();
        }
        let text = (request_edits::load(&root, iid).editing).unwrap_or(now.description);
        let mut edit = TextEdit::new(text);
        edit.move_to(crate::textedit::Move::End, false);
        self.compose = Some(Compose {
            path: String::new(),
            old: false,
            first: None,
            line: 0,
            code: String::new(),
            edit,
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
        });
        self.take_keyboard(Input::Compose, cx);
        self.reset_field_edit();
        cx.notify();
    }

    /// The description being written, kept on this Mac as it changes.
    pub(super) fn keep_description_edit(&mut self) {
        if let Some(c) = &self.compose
            && let Target::Edit(Change::Description(iid)) = c.target
        {
            let text = c.edit.text().to_owned();
            self.keep_description(iid, Some(text));
        }
    }

    pub(super) fn keep_description(&mut self, iid: u64, text: Option<String>) {
        if let Some(root) = &self.root {
            let mut kept = request_edits::load(root, iid);
            kept.editing = text;
            request_edits::keep(kept);
        }
    }

    /// ⌘↵: the description saved to the host; the editor goes once it is taken.
    pub(super) fn save_description(&mut self, iid: u64, cx: &mut Context<Self>) {
        let Some(compose) = self.compose.as_ref() else {
            return;
        };
        let edits = Edits {
            description: Some(compose.edit.text().trim_end().to_owned()),
            ..Default::default()
        };
        let done = move |this: &mut Self, cx: &mut Context<Self>| {
            this.keep_description(iid, None);
            let target = Target::Edit(Change::Description(iid));
            if this.compose.as_ref().is_some_and(|c| c.target == target) {
                this.compose = None;
            }
            cx.notify();
        };
        self.send_edits(iid, edits, done, cx);
    }

    // ---- the proposal kept

    /// The proposal waiting on request `iid` of this project, read from disk once.
    pub(super) fn proposal(&self, iid: u64) -> Option<Proposal> {
        let root = self.root.clone()?;
        (self.proposals.borrow_mut())
            .entry((root, iid))
            .or_insert_with_key(|(root, iid)| request_edits::load(root, *iid).proposal)
            .clone()
    }

    /// Keeps `proposal` for request `iid`, in place of an earlier one; none drops it.
    pub(super) fn set_proposal(&mut self, iid: u64, proposal: Option<Proposal>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let mut kept = request_edits::load(&root, iid);
        kept.proposal = proposal.clone();
        request_edits::keep(kept);
        self.proposals.get_mut().insert((root, iid), proposal);
    }

    // ---- what Overview shows of it

    /// The title's field, the description's editor or the proposal in its place, and the proposal's bar.
    pub(super) fn overview_edits(
        &self,
        iid: u64,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> OverviewComposer {
        let field = (self.title_editing == Some(iid) && self.field == Some(Field::Title))
            .then(|| self.title_field(this.clone()));
        let editing = Target::Edit(Change::Description(iid));
        let editor = (self.compose.as_ref())
            .filter(|c| c.target == editing)
            .map(|c| self.description_editor(c, this.clone(), cx));
        let now = self.requests_api().and_then(|r| r.editable(iid, cx));
        let proposal = self.proposal(iid).zip(now);
        let (bar, proposed, title) = match &proposal {
            Some((p, now)) => (
                Some(self.proposal_bar(iid, p, now, this)),
                self.proposed_text(p, now, cx),
                self.proposed_title(p, now),
            ),
            None => (None, None, None),
        };
        OverviewComposer {
            title: field.or(title),
            description: editor.or(proposed),
            proposal: bar,
            ..Default::default()
        }
    }

    fn title_field(&self, this: WeakEntity<Self>) -> AnyElement {
        let out = this.clone();
        // The Design's `.ow-h1`: the words where they stood, a ring round them.
        div()
            .id("title-field")
            .ml(px(-8.))
            .max_w_full()
            .min_w(px(120.))
            .flex()
            .line_height(px(24.))
            .items_center()
            .h(px(34.))
            .my(px(-2.))
            .px(px(7.))
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(theme::tint(theme::T::Accent, 75))
            .cursor_text()
            .child(self.field_look(
                &self.label_name,
                true,
                "Title",
                input::Look::default(),
                this,
            ))
            .on_mouse_down_out(move |_, _, cx| {
                out.update(cx, |this, cx| this.cancel_title(cx)).ok();
            })
            .into_any_element()
    }

    /// The description's editor (`open_source`), with Cancel and Save. What is written is kept on this Mac.
    fn description_editor(
        &self,
        compose: &Compose,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let on = this.clone();
        let mut tail = compose.edit_foot(
            artoo_ui_kit::components::Size::Bar,
            std::rc::Rc::new(move |event, cx| {
                on.update(cx, |this, cx| this.foot_event(event, cx)).ok();
            }),
        );
        if self.saving_edit.is_some() {
            tail.insert(
                0,
                artoo_ui_kit::fresh::busy("edit-saving", "Saving\u{2026}").into_any_element(),
            );
        }
        self.open_source(compose, tail, this, cx).into_any_element()
    }

    /// `Claude proposes a new title and description · from edit_request · 2m`, with Compare, Discard and Save (The
    /// Design's `.ow-prop`).
    fn proposal_bar(
        &self,
        iid: u64,
        p: &Proposal,
        now: &Editable,
        this: WeakEntity<Self>,
    ) -> AnyElement {
        use artoo_ui_kit::components::{Kind, Size, button};
        let what = match (&p.description, &p.title) {
            (Some(_), Some(_)) => "a new title and description",
            (Some(_), None) => "a new description",
            _ => "a new title",
        };
        let (compare, discard, save) = (this.clone(), this.clone(), this);
        let plain = self.proposal_plain;
        // The words take the room there is and go on to the next line; the buttons keep theirs at the end, every one a
        // button, so a long name never runs into them (the owner, 2026-12-20).
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(52.))
            .py(px(8.))
            .pl(px(12.))
            .pr(px(10.))
            .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
            .border_1()
            .border_color(theme::tint(theme::T::Agent, 30))
            .bg(theme::tint(theme::T::Agent, 6))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(theme::body())
            .child(
                icons::icon("bot")
                    .flex_none()
                    .size(px(16.))
                    .text_color(theme::agent()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        gpui::StyledText::new(format!("{} proposes {what}", p.agent))
                            .with_highlights([(
                                0..p.agent.len(),
                                gpui::HighlightStyle {
                                    color: Some(theme::text().into()),
                                    font_weight: Some(FontWeight::MEDIUM),
                                    ..Default::default()
                                },
                            )]),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::quiet_on_card())
                            .child(format!(
                                "from edit_request \u{b7} {}",
                                artoo_ui_kit::format::short_ago(p.at)
                            )),
                    ),
            )
            .child(
                button("proposal-compare", Kind::Outlined, Size::Bar)
                    .child("Compare")
                    .tip(match plain {
                        true => "Mark what it changes",
                        false => "Show it as it would read",
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        compare
                            .update(cx, |this, cx| {
                                this.proposal_plain = !this.proposal_plain;
                                cx.notify();
                            })
                            .ok();
                    }),
            )
            .child(
                button("proposal-discard", Kind::Outlined, Size::Bar)
                    .child("Discard")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        discard
                            .update(cx, |this, cx| this.drop_proposal(iid, cx))
                            .ok();
                    }),
            )
            // Only where the host lets you edit.
            .children(now.can.then(|| {
                let label = match self.saving_edit {
                    Some(_) => "Saving\u{2026}".to_owned(),
                    None => format!("Save to {}", self.host_name()),
                };
                // Saved by its button alone (the owner's answer to round 46): no key sends it to the host.
                button("proposal-save", Kind::Primary, Size::Bar)
                    .child(label)
                    .on_click(move |_: &ClickEvent, _, cx| {
                        save.update(cx, |this, cx| this.save_proposal(iid, cx)).ok();
                    })
            }))
            .into_any_element()
    }

    /// The proposed title where the title stands: what goes struck out, what comes marked; with Compare off as it
    /// would read.
    fn proposed_title(&self, p: &Proposal, now: &Editable) -> Option<AnyElement> {
        let new = p.title.as_ref().filter(|t| **t != now.title)?;
        Some(match self.proposal_plain {
            true => div().child(new.clone()).into_any_element(),
            false => marked_words(request_edits::compared(&now.title, new)),
        })
    }

    /// The proposed description in the place of the one it would replace: a block it changes as written, what goes
    /// struck out and what comes marked, the others formatted; with Compare off, all of it as it would read.
    fn proposed_text(&self, p: &Proposal, now: &Editable, cx: &App) -> Option<AnyElement> {
        let new = p.description.as_ref()?;
        let body = |text: &str, key: String| {
            artoo_ui_kit::markdown::body(text, true, key, self.link_base(), None, cx)
                .into_any_element()
        };
        if self.proposal_plain {
            return Some(body(new, "proposal".to_owned()));
        }
        let blocks = proposal_blocks(request_edits::compared(&now.description, new));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(
                    blocks
                        .into_iter()
                        .enumerate()
                        .map(|(n, block)| match block {
                            Block::Same(text) => body(&text, format!("proposal-{n}")),
                            Block::Marked(runs) => marked_words(runs),
                        }),
                )
                .into_any_element(),
        )
    }

    /// The agent's proposal on request `iid` goes.
    pub(super) fn drop_proposal(&mut self, iid: u64, cx: &mut Context<Self>) {
        self.set_proposal(iid, None);
        self.proposal_plain = false;
        cx.notify();
    }

    /// Save to GitLab: the proposal sent as the reviewer's own edit.
    pub(super) fn save_proposal(&mut self, iid: u64, cx: &mut Context<Self>) {
        if self.editable(cx).map(|(n, _)| n) != Some(iid) {
            return;
        }
        let Some(p) = self.proposal(iid) else {
            return;
        };
        let edits = Edits {
            title: p.title,
            description: p.description,
            ..Default::default()
        };
        self.send_edits(iid, edits, move |this, cx| this.drop_proposal(iid, cx), cx);
    }
}

/// A block of a proposed description: one it leaves as it is, or one it changes, its runs marked.
enum Block {
    Same(String),
    Marked(Vec<(Mark, String)>),
}

/// What `request_edits::compared` found, by the blocks (split at empty lines) it is in.
fn proposal_blocks(runs: Vec<(Mark, String)>) -> Vec<Block> {
    let mut blocks: Vec<Vec<(Mark, String)>> = vec![Vec::new()];
    for (mark, run) in runs {
        for (n, part) in run.split("\n\n").enumerate() {
            if n > 0 {
                blocks.push(Vec::new());
            }
            if let (false, Some(block)) = (part.is_empty(), blocks.last_mut()) {
                block.push((mark, part.to_owned()));
            }
        }
    }
    (blocks.into_iter())
        .filter(|runs| runs.iter().any(|(_, t)| !t.trim().is_empty()))
        .map(|runs| {
            let marked = (runs.iter()).any(|(m, t)| *m != Mark::Same && !t.trim().is_empty());
            match marked {
                true => Block::Marked(runs),
                false => Block::Same(runs.into_iter().map(|(_, t)| t).collect()),
            }
        })
        .collect()
}

/// Compared words as The Design's `del` and `ins`: what goes struck out in the danger's text, what comes in the
/// success's, each on its tint.
fn marked_words(runs: Vec<(Mark, String)>) -> AnyElement {
    let mut text = String::new();
    let mut marks = Vec::new();
    let last = runs.len().saturating_sub(1);
    for (n, (mark, run)) in runs.into_iter().enumerate() {
        let from = text.len();
        text.push_str(match (n, n == last) {
            (0, true) => run.trim_matches('\n'),
            (0, _) => run.trim_start_matches('\n'),
            (_, true) => run.trim_end_matches('\n'),
            _ => &run,
        });
        let style = match mark {
            Mark::Same => continue,
            Mark::Out => HighlightStyle {
                color: Some(theme::danger_text().into()),
                background_color: Some(theme::tint(theme::T::Danger, 8).into()),
                strikethrough: Some(StrikethroughStyle {
                    thickness: gpui::px(1.),
                    ..Default::default()
                }),
                ..Default::default()
            },
            Mark::In => HighlightStyle {
                color: Some(theme::success_text().into()),
                background_color: Some(theme::tint(theme::T::Success, 8).into()),
                ..Default::default()
            },
        };
        marks.push((from..text.len(), style));
    }
    div()
        .child(StyledText::new(text).with_highlights(marks))
        .into_any_element()
}
