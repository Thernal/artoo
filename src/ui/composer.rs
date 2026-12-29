//! The composer (#9, #51, #129, #168): a + in the gutter opens it under the line — on a page, a file or a folder
//! in Code too —, for the agent, a merge request, a reply or an edit; its keys routed, the completion's choices,
//! who it goes to and what its foot's buttons do. The comment itself, its editing and its drawing, the foot's
//! too, are the review's (`artoo_ui_kit::composer`). What it writes
//! goes to its owner: the agents' comments (`agent_comments.rs`), a
//! request (`replies.rs`). Comments for an agent are kept on this Mac (`crate::review`), never in the reviewed
//! repository. Designed in `../Design/mockups/line-comments/a-agent-comments.html`.

use super::discussion;
use super::input;
use super::markdown;
use super::px;
use super::typing::{self, Input};
use super::{Selection, Workspace, format};
use crate::comment::{Comment, State};
use crate::markdown::Helper;
use crate::textedit::TextEdit;
use artoo_agents_api::aim::Aim;
pub(super) use artoo_ui_kit::composer::{
    Audience, Change, Compose, ComposeAct, ComposeActs, FootEvent, FootLook, Look, Room, Short,
    Target, Typed, room_for,
};
use artoo_ui_kit::emoji_picker::PickerKey;
use artoo_ui_kit::motion;
use artoo_ui_kit::thread::Writing;
use gpui::{App, Context, KeyDownEvent, WeakEntity, div, prelude::*};

/// Whether what is written at `target` is a note the agent is sent, ⌘↵, or kept with the drafts, ⇧⌘↵.
fn for_agent(target: Target) -> bool {
    matches!(
        target,
        Target::Agent | Target::Overview(..) | Target::ThreadNote(_)
    )
}

impl Workspace {
    /// The lines selected in the file read in Code, first and last (1-based); a selection that
    /// ends at the start of a line does not take that line (#104).
    pub(super) fn file_selected_lines(&self, cx: &App) -> Option<(u32, u32)> {
        let view = self.rv().file_read(cx)?;
        let sel = self
            .note_sel
            .as_ref()
            .filter(|s| s.note.as_ref() == format!("file-lines-{}", view.path))?;
        if sel.anchor == sel.head {
            return None;
        }
        let ((first, _), (last, at)) = sel.ends();
        let last = if at == 0 && last > first {
            last - 1
        } else {
            last
        };
        Some((first as u32 + 1, last as u32 + 1))
    }

    pub(super) fn start_comment(&mut self, old: bool, line: u32, cx: &mut Context<Self>) {
        self.start_comment_on(old, None, line, cx);
    }

    /// Where a comment is written, for the reader of the export: a commit or a version range.
    fn comment_at(&self, cx: &App) -> String {
        match self.selection(cx) {
            Selection::Commit(ix) => self
                .commit_info(ix, cx)
                .map(|c| format::short(c.id))
                .unwrap_or_default(),
            Selection::Commits { newest, oldest } => {
                match (self.commit_info(oldest, cx), self.commit_info(newest, cx)) {
                    (Some(a), Some(b)) => {
                        format!("{}..{}", format::short(a.id), format::short(b.id))
                    }
                    _ => String::new(),
                }
            }
            Selection::Versions { from, to } => {
                match (self.version_at(from, cx), self.version_at(to, cx)) {
                    (Some(a), Some(b)) => format!("v{}→v{}", a.number, b.number),
                    _ => String::new(),
                }
            }
            Selection::WorkingTree => "working tree".to_owned(),
            Selection::None => String::new(),
        }
    }

    /// Who a new comment is for: on a merge request's diff it opens public, for everyone on it (#200); ⇥ or its
    /// `To:` chip makes it a note for an agent's chat.
    fn comment_target(&mut self, cx: &App) -> Target {
        match self.request_target(cx) {
            Some(iid) => Target::Request(iid),
            None => Target::Agent,
        }
    }

    /// A comment on a block of the document file `ix` read as a page: on the source line `line`
    /// the block starts on, written under the block (#11).
    pub(super) fn start_page_comment(
        &mut self,
        ix: usize,
        old: bool,
        line: u32,
        cx: &mut Context<Self>,
    ) {
        let diff = self.shown_diff(cx);

        let Some(file) = diff.as_ref().and_then(|d| d.files.get(ix)) else {
            return;
        };
        let text = if old { &file.old_text } else { &file.new_text };
        let code = text
            .as_deref()
            .and_then(|t| t.lines().nth(line as usize - 1))
            .unwrap_or_default()
            .to_owned();
        let path = file.path().to_owned();
        self.compose = Some(Compose {
            path,
            old,
            first: None,
            line,
            code,
            edit: TextEdit::default(),
            at: self.comment_at(cx),
            target: self.comment_target(cx),
            error: None,
            preview: false,
            pick: 0,
            closed: None,
            page: Some(ix),
            file: None,
            attachments: Vec::new(),
            emoji: None,
        });
        self.take_keyboard(Input::Compose, cx);
        self.reset_field_edit();
        self.rv().remeasure_pages(cx);
        cx.notify();
    }

    /// A note on line `line` of the file read in Code: for the agent, kept on the path, the line
    /// and its text, written under the line (#75).
    pub(super) fn start_file_comment(&mut self, line: u32, cx: &mut Context<Self>) {
        self.start_file_comment_on(None, line, cx)
    }

    /// A note on lines `first`…`line` of the file read in Code (#104), under the last.
    pub(super) fn start_file_comment_on(
        &mut self,
        first: Option<u32>,
        line: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.rv().file_read(cx) else {
            return;
        };
        let Some(code) = self.rv().file_view_line(line, cx) else {
            return;
        };
        self.compose = Some(Compose {
            path: view.path.clone(),
            old: false,
            first: first.filter(|&f| f < line),
            line,
            code: code.to_owned(),
            edit: TextEdit::default(),
            at: view.at,
            target: Target::Agent,
            error: None,
            preview: false,
            pick: 0,
            closed: None,
            page: None,
            file: Some(view.rev),
            attachments: Vec::new(),
            emoji: None,
        });
        self.take_keyboard(Input::Compose, cx);
        self.reset_field_edit();
        cx.notify();
    }

    /// How much of its foot the field being written has room for (`room_for`). Its own width
    /// decides, wherever it is — the diff, a file in Code, a folder's page —, or the narrow diff's.
    pub(super) fn compose_room(&self, cx: &App) -> Room {
        room_for(self.widths.width("composer"), self.tight(cx))
    }

    /// A note for the agent on folder `path` of Code (#97): kept on the path with a slash and no
    /// line, written on the folder's page.
    pub(super) fn start_folder_comment(&mut self, path: &str, cx: &mut Context<Self>) {
        let rev = self.code().and_then(|c| c.revision(cx));
        let at = match &rev {
            Some((_, id)) => super::format::short(*id),
            None => "working tree".to_owned(),
        };
        self.compose = Some(Compose {
            path: format!("{path}/"),
            old: false,
            first: None,
            line: 0,
            code: String::new(),
            edit: TextEdit::default(),
            at,
            target: Target::Agent,
            error: None,
            preview: false,
            pick: 0,
            closed: None,
            page: None,
            file: Some(rev.map(|(_, id)| id)),
            attachments: Vec::new(),
            emoji: None,
        });
        self.take_keyboard(Input::Compose, cx);
        self.reset_field_edit();
        cx.notify();
    }

    /// The folder a note for the agent is being written on (#97).
    pub(super) fn folder_compose(&self) -> Option<&str> {
        let c = self.compose_shown().filter(|c| c.file.is_some())?;
        c.path.strip_suffix('/')
    }

    /// The composer written on Code's file: its path and line.
    pub(super) fn file_compose(&self) -> Option<(&str, u32)> {
        let c = self.compose_shown().filter(|c| c.file.is_some())?;
        Some((&c.path, c.line))
    }

    /// The composer written on a page: its file, side and line.
    pub(super) fn page_compose(&self) -> Option<(usize, bool, u32)> {
        let c = self.compose.as_ref()?;
        Some((c.page?, c.old, c.line))
    }

    /// A comment on line `line`, or on `first`..=`line`.
    pub(super) fn start_comment_on(
        &mut self,
        old: bool,
        first: Option<u32>,
        line: u32,
        cx: &mut Context<Self>,
    ) {
        let (Some(data), Some(path)) = (&self.diff_data(cx), self.current_path(cx)) else {
            return;
        };
        let code = data.side(old).line(line).0.to_owned();
        self.switched_from = None;
        let (at, target) = (self.comment_at(cx), self.comment_target(cx));
        self.compose = Some(Compose {
            path,
            old,
            first: first.filter(|&f| f < line),
            line,
            code,
            edit: TextEdit::default(),
            at,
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
        self.refresh_rows(cx);
        self.offer_paste(cx);
        cx.notify();
    }

    /// Edit: the composer in place of one's own comment, its text in it.
    pub(super) fn start_edit(&mut self, change: Change, cx: &mut Context<Self>) {
        let (path, old, line, text) = match change {
            // Its own start (`start_description_edit`): the text is the request's.
            Change::Description(_) => return,
            Change::Agent(id) => {
                let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
                    return;
                };
                if !self.toggled_agent.contains(&id) && c.state == State::Resolved {
                    self.toggled_agent.insert(id);
                }
                (c.path.clone(), c.old, c.line, c.body.clone())
            }
            Change::AgentReply { id, ix } => {
                let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
                    return;
                };
                let Some(y) = c.yours.get(ix) else {
                    return;
                };
                (c.path.clone(), c.old, c.line, y.body.clone())
            }
            // One's pending comment, before the review is sent (#200).
            Change::Draft(id) => {
                let Some(d) = (self.request_drafts(cx).iter())
                    .find(|d| d.id == id && (!self.is_temp(id) || self.is_unsent(id, cx)))
                    .cloned()
                else {
                    return;
                };
                (
                    d.path.clone().unwrap_or_default(),
                    d.new_line.is_none(),
                    d.new_line.or(d.old_line).unwrap_or(0),
                    d.body.clone(),
                )
            }
            Change::Note { thread, note } => {
                let Some(t) = self.request_thread(thread, cx) else {
                    return;
                };
                let Some(n) = (t.notes.iter())
                    .find(|n| n.id == note && (!self.is_temp(n.id) || self.is_unsent(note, cx)))
                else {
                    return;
                };
                self.thread_at = Some(thread);
                if !self.mr_open(thread, cx) {
                    self.toggled_mr.insert(thread);
                }
                let old = t.new_line.is_none();
                let line = t.new_line.or(t.old_line).unwrap_or(0);
                (
                    t.path.clone().unwrap_or_default(),
                    old,
                    line,
                    n.body.clone(),
                )
            }
        };
        let mut edit = TextEdit::new(text);
        edit.move_to(crate::textedit::Move::End, false);
        self.compose = Some(Compose {
            path,
            old,
            first: None,
            line,
            code: String::new(),
            edit,
            at: String::new(),
            target: Target::Edit(change),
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
        self.refresh_rows(cx);
        cx.notify();
    }

    /// `e`: edit one's own last note in the discussion with the keyboard.
    pub(super) fn edit_focused(&mut self, cx: &mut Context<Self>) {
        if self.compose.is_some() {
            return;
        }
        // On a request's Overview, where no discussion is picked, E edits your description.
        if self.page_section(cx) == Some(super::nav::Section::Overview) && self.showing_request(cx)
        {
            return self.start_description_edit(cx);
        }
        let Some(thread) = self.acting_thread(cx) else {
            return;
        };
        match self.my_note_in(thread, cx) {
            Some(note) => self.start_edit(Change::Note { thread, note }, cx),
            None => {
                self.error = Some("Nothing of yours to edit in this discussion".into());
                cx.notify();
            }
        }
    }

    /// Saves an edit: an agent's comment here, a note on GitLab or GitHub.
    fn save_edit(&mut self, change: Change, cx: &mut Context<Self>) {
        if self.compose_waits() {
            return;
        }
        let Some(compose) = self.compose.as_ref() else {
            return;
        };
        let body = compose.edit.text().trim().to_owned();
        // A description may be saved empty.
        if body.is_empty() && !matches!(change, Change::Description(_)) {
            return;
        }
        match change {
            Change::Description(iid) => self.save_description(iid, cx),
            Change::Agent(_) | Change::AgentReply { .. } => {
                match change {
                    Change::AgentReply { id, ix } => self.agents.say_again(id, ix, &body, cx),
                    Change::Agent(id) => self.agents.edit_comment(id, body, cx),
                    _ => {}
                }
                self.compose = None;
                self.copied = false;
                self.refresh_rows(cx);
                cx.notify();
            }
            Change::Note { thread, note } => {
                let (Some(t), Some(iid)) =
                    (self.request_thread(thread, cx), self.current_request(cx))
                else {
                    return;
                };
                let thread = t.id.clone();
                let change = artoo_requests_api::Change::Edit { thread, note, body };
                self.submit_compose(iid, change, cx);
            }
            Change::Draft(id) => {
                if let Some(iid) = self.current_request(cx) {
                    let change = artoo_requests_api::Change::EditDraft { id, body };
                    self.submit_compose(iid, change, cx);
                }
            }
        }
    }

    /// The editor of an edit, when `change` is being edited.
    pub(super) fn edit_box(
        &self,
        change: Change,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> Option<gpui::Div> {
        let compose = self
            .compose
            .as_ref()
            .filter(|c| c.target == Target::Edit(change))?;
        let on = this.clone();
        let tail = compose.edit_foot(
            artoo_ui_kit::components::Size::Row,
            std::rc::Rc::new(move |event, cx| {
                on.update(cx, |this, cx| this.foot_event(event, cx)).ok();
            }),
        );
        Some(self.open_input(
            compose,
            compose.tone(),
            "The comment…".into(),
            None,
            None,
            // Design's composer tools: Bold, Code, Link, List, Mention (the clip after them).
            &[
                Helper::Bold,
                Helper::Code,
                Helper::Link,
                Helper::Bullet,
                Helper::Mention,
            ],
            tail,
            this,
            cx,
        ))
    }

    /// The merge request whose diff is open, when a comment can be posted to it.
    pub(super) fn request_target(&self, cx: &App) -> Option<u64> {
        match self.shown_diff(cx).as_ref()?.header {
            super::Header::Compare {
                request: Some(iid),
                since_merge_base: true,
                ..
            } if self.host.as_ref().is_some_and(|h| h.available()) => Some(iid),
            _ => None,
        }
    }

    /// The request the open composer can post to: none for a note on a file or folder in Code,
    /// which is the agent's only, whatever request's diff is loaded behind it (#130); Overview's is its own
    /// request's, no diff needed (#241).
    fn compose_request(&self, cx: &App) -> Option<u64> {
        self.request_of(self.compose.as_ref()?, cx)
    }

    /// `compose_request` for `compose`, open or drawn before it is (Overview's, empty).
    fn request_of(&self, compose: &Compose, cx: &App) -> Option<u64> {
        if let Some(iid) = compose.overview() {
            return (self.host.as_ref())
                .is_some_and(|h| h.available())
                .then_some(iid);
        }
        self.request_target(cx).filter(|_| compose.file.is_none())
    }

    pub(super) fn toggle_target(&mut self, cx: &mut Context<Self>) {
        let request = self.compose_request(cx);
        if let Some(compose) = self.compose.as_mut() {
            // At Overview's end the note for the agent is on the request, and ⇥ goes back (#241).
            let overview = compose.overview();
            // Discussions draws only the reply itself, not a note on it (#239).
            if !offers_audience(compose.target, &compose.path) {
                return;
            }
            // A reply in an agent's card on the diff: a comment for everyone on the same line instead, and back (the
            // owner, 2026-12-29).
            let line = (compose.path.clone(), compose.old, compose.line);
            let answers = (self.switched_from.as_ref())
                .filter(|(_, on)| *on == line)
                .map(|(id, _)| *id);
            let mut moved = false;
            compose.target = match (compose.target, request) {
                (Target::Answer(id), Some(iid))
                    if self.answer_in == super::agent_comments::Shown::Diff =>
                {
                    self.switched_from = Some((id, line));
                    moved = true;
                    Target::Request(iid)
                }
                (Target::Request(_), _) if answers.is_some() => {
                    moved = true;
                    Target::Answer(answers.unwrap_or_default())
                }
                (Target::Request(_), _) if overview.is_some() => {
                    Target::Overview(overview.unwrap_or_default(), 0)
                }
                (Target::Overview(iid, 0), _) => Target::Request(iid),
                (Target::Overview(iid, k), _) => Target::Overview(iid, k),
                // ⇥ in a discussion's reply: a note for the agent instead, and back (#50 G).
                (Target::Reply(ix), _) => Target::ThreadNote(ix),
                (Target::ThreadNote(ix), _) => Target::Reply(ix),
                (Target::Answer(id), _) => Target::Answer(id),
                (Target::AnswerValue(id), _) => Target::AnswerValue(id),
                (Target::Edit(change), _) => Target::Edit(change),
                (Target::InboxReply, _) => Target::InboxReply,
                (Target::Agent, Some(iid)) => Target::Request(iid),
                _ => Target::Agent,
            };
            compose.error = None;
            // From the card to a row of its own, or back.
            if moved {
                self.refresh_rows(cx);
            }
            // ⇥ goes to the branch's own chat, and back to everyone (#200).
            cx.notify();
        }
    }

    /// What `change` edits says now, before the edit.
    fn edited_text(&self, change: Change, cx: &App) -> Option<String> {
        match change {
            Change::Description(iid) => self.description_now(iid, cx),
            Change::Agent(id) => {
                (self.comments(cx).iter().find(|c| c.id == id)).map(|c| c.body.clone())
            }
            Change::AgentReply { id, ix } => (self.comments(cx).iter().find(|c| c.id == id))
                .and_then(|c| c.yours.get(ix))
                .map(|y| y.body.clone()),
            Change::Draft(id) => {
                (self.request_drafts(cx).iter().find(|d| d.id == id)).map(|d| d.body.clone())
            }
            Change::Note { thread, note } => (self.request_thread(thread, cx)?.notes.iter())
                .find(|n| n.id == note)
                .map(|n| n.body.clone()),
        }
    }

    /// Esc in the composer with something written.
    fn leave_edit(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.compose.as_ref() else {
            return;
        };
        let Target::Edit(change) = c.target else {
            return self.leave_input(cx);
        };
        let text = c.edit.text().to_owned();
        if self.saving_edit.is_none() && self.edited_text(change, cx).as_deref() == Some(&text) {
            return self.cancel_comment(cx);
        }
        self.leave_input(cx);
        if let Change::Description(iid) = change
            && self.saving_edit.is_none()
        {
            self.cancel_comment(cx);
            self.keep_description(iid, Some(text));
        }
    }

    pub(super) fn cancel_comment(&mut self, cx: &mut Context<Self>) {
        if let Some(gone) = self.compose.take() {
            // Cancelled, a description's edit is not kept.
            if let Target::Edit(Change::Description(iid)) = gone.target {
                self.keep_description(iid, None);
            }
            // It closes the way it opened (the owner, 2026-12-29). An edit gives its place back to the words at once.
            if !matches!(gone.target, Target::Edit(_)) && !motion::still() {
                self.let_go(gone, cx);
            }
            self.refresh_rows(cx);
            self.rv().remeasure_pages(cx);
            cx.notify();
        }
    }

    /// The composer on screen: the one written in, or the one just let go, on its way out.
    pub(super) fn compose_shown(&self) -> Option<&Compose> {
        (self.compose.as_ref()).or_else(|| self.compose_left.as_ref().map(|(c, _)| c))
    }

    fn let_go(&mut self, gone: Compose, cx: &mut Context<Self>) {
        let at = std::time::Instant::now();
        self.compose_left = Some((gone, at));
        self.motion.mark("composer");
        cx.spawn(async move |this, cx| {
            while !motion::gone(at) {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(40))
                    .await;
            }
            this.update(cx, |this, cx| {
                if this.compose_left.take_if(|(_, of)| *of == at).is_some() {
                    this.refresh_rows(cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn add_comment(&mut self, cx: &mut Context<Self>) {
        if self.compose_waits() {
            return;
        }
        match self.compose.as_ref().map(|c| c.target) {
            Some(Target::Request(iid)) => return self.post_comment(iid, false, cx),
            Some(Target::Overview(iid, k)) => {
                self.add_overview_note(iid, k, cx);
                return;
            }
            Some(Target::Reply(ix)) => return self.post_reply(ix, cx),
            Some(Target::Edit(change)) => return self.save_edit(change, cx),
            Some(Target::Answer(id)) => return self.save_answer_note(id, false, cx),
            Some(Target::AnswerValue(id)) => return self.save_answer_value(id, cx),
            Some(Target::ThreadNote(ix)) => return self.add_thread_note(ix, cx),
            Some(Target::InboxReply) => return self.post_inbox_reply(cx),
            _ => {}
        }
        let aim = self.compose_aim(cx);
        let Some(compose) = self.compose.take() else {
            return;
        };
        if compose.edit.text().trim().is_empty() {
            self.compose = Some(compose);
            return;
        }
        let above = match (compose.first, &self.diff_data(cx), self.rv().file_read(cx)) {
            // On a file read in Code: its own lines, whatever diff is loaded (#104).
            (Some(first), _, Some(_)) if compose.file.is_some() => (first..compose.line)
                .filter_map(|n| self.rv().file_view_line(n, cx))
                .collect(),
            (Some(first), Some(data), _) if compose.file.is_none() => (first..compose.line)
                .map(|n| data.side(compose.old).line(n).0.to_owned())
                .collect(),
            _ => Vec::new(),
        };
        let comment = Comment {
            path: compose.path,
            old: compose.old,
            line: compose.line,
            code: compose.code,
            above,
            body: compose.edit.text().trim().to_owned(),
            at: compose.at,
            commit: match compose.file {
                Some(rev) => rev.map(|id| id.to_string()),
                None => self.rv().shown_head(cx).map(|id| id.to_string()),
            },
            branch: self.page_branch(cx),
            // Drawn in the section it is written in alone (#252).
            page: Some(match compose.file {
                Some(_) => crate::comment::IN_CODE.to_owned(),
                None => self.diff_section(cx),
            }),
            // And the page itself: a click on the comment comes back to it.
            route: (compose.file.is_none())
                .then(|| self.nav_page().map(|page| page.text()))
                .flatten(),
            // For the chat its `To:` chip named, whichever listen when it is sent.
            sent: aim.bound(),
            ..Default::default()
        };
        self.agents.add_comment(comment, cx);
        self.copied = false;
        self.refresh_rows(cx);
        self.rv().remeasure_pages(cx);
        cx.notify();
    }

    /// ⌘↵ on a note for the agent: sent to the chat its pill names (Design round 100, A1 A2). No chat to take it: it
    /// waits with the drafts, and the card asks which.
    fn send_comment(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.add_agent_comment(cx) {
            self.send_agent(vec![id], cx);
        }
    }

    /// Typing into the composer: a real text field (caret, selection, ⌥ words, ⌘ lines, undo),
    /// return carries a list on, ⇧↵ a plain new line; ⌘B ⌘I ⌘⇧X ⌘⇧E ⌘⇧K for markdown, ⌘⇧P to
    /// preview it, Tab for who sees it, ⌘↵ to send, ⇧⌘↵ to add it to the review, esc to cancel —
    /// or, written in, to leave it.
    pub(super) fn compose_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let m = key.modifiers;
        if self.compose.is_none() {
            return;
        }
        if key.key == "enter" && m.secondary() {
            // An upload still going: nothing posts it yet (#214).
            if self.compose_waits() {
                return;
            }
            let target = self.compose.as_ref().map(|c| c.target);
            if m.shift
                && let Some(Target::Request(iid)) = target
            {
                return self.post_comment(iid, true, cx);
            }
            // ⇧⌘↵ in a reply keeps it pending with the review, as on a line (#200).
            if m.shift
                && let Some(Target::Reply(ix)) = target
            {
                return self.reply_to_review(ix, cx);
            }
            // One for the agent waits with the drafts.
            if m.shift
                && let Some(Target::Answer(id)) = target
            {
                return self.save_answer_note(id, true, cx);
            }
            // Any other for the agent: ⌘↵ sends it, ⇧⌘↵ keeps it with the drafts (Design round 100, A1 A2).
            if target.is_some_and(for_agent) {
                return match m.shift {
                    true => self.add_comment(cx),
                    false => self.send_comment(cx),
                };
            }
            // A reply: ⌥⌘↵ sends it and resolves its discussion, or opens it again when resolved (#199).
            if m.alt
                && let Some(Target::Reply(ix)) = target
            {
                return self.reply_and_resolve(ix, cx);
            }
            return self.add_comment(cx);
        }
        if let Some((at, choices)) = self.compose_completion(cx)
            && let Some(changed) = self
                .compose
                .as_mut()
                .and_then(|c| c.completion_key(key, at, &choices))
        {
            if changed {
                self.keep_description_edit();
                self.diff_list(cx).remeasure();
            }
            return cx.notify();
        }
        if key.key == "tab" {
            // Nobody else to write it for: ⇥ goes through the chats.
            let agent = (self.compose.as_ref()).map(|c| c.target);
            if matches!(agent, Some(Target::Agent | Target::Overview(..)))
                && (self.compose_request(cx).is_none()
                    || matches!(agent, Some(Target::Overview(_, k)) if k > 0))
            {
                return self.step_chat(m.shift, cx);
            }
            return self.toggle_target(cx);
        }
        if self.aim_key(key, cx) {
            return;
        }
        // ⌃⌘E: the emoji picker (#240).
        if Compose::emoji_key(key) {
            return self.open_compose_emoji(cx);
        }
        // ⇧⌘A: a file or an image attached (#214); ⌘V with a screenshot on the clipboard attaches it.
        if key.key == "a" && m.secondary() && m.shift && m.number_of_modifiers() == 2 {
            return self.pick_attachment(cx);
        }
        if self.paste_attachment(key, cx) {
            return;
        }
        if self.vertical_key(key, cx) {
            return;
        }
        match Compose::shortcut(key) {
            Some(Short::Helper(helper)) => return self.apply_helper(helper, cx),
            Some(Short::Preview) => return self.toggle_preview(cx),
            None => {}
        }
        let Some(compose) = self.compose.as_mut() else {
            return;
        };
        match compose.edit_key(key, cx) {
            // An edit with nothing changed — one begun by a stray click — goes; a description changed closes too, what
            // was written kept for the next edit (the owner, 2026-12-29).
            Typed::Leave => return self.leave_edit(cx),
            Typed::Cancel => return self.cancel_comment(cx),
            Typed::Ignored => return,
            Typed::Changed => {}
        }
        // The box grows with its text.
        self.keep_description_edit();
        self.diff_list(cx).remeasure();
        cx.notify();
    }

    /// Puts `text` at the composer's caret (a reply that mentions the author).
    pub(super) fn insert_into_compose(&mut self, text: &str) {
        if let Some(c) = self.compose.as_mut() {
            c.insert(text);
        }
    }

    /// The file whose comment being written waits without the keyboard: Changes puts a pencil on its row (#168).
    pub(super) fn draft_path(&self, cx: &App) -> Option<String> {
        let c = self.compose.as_ref()?;
        (!c.edit.text().trim().is_empty() && !self.has_keyboard(Input::Compose, cx))
            .then(|| c.path.clone())
    }

    /// The list for the token being typed in the composer, if one is open.
    pub(super) fn compose_completion(
        &self,
        cx: &App,
    ) -> Option<(usize, Vec<super::complete::Choice>)> {
        let c = self.compose.as_ref().filter(|c| !c.preview)?;
        self.completion(c.edit.text(), c.edit.caret(), c.closed, cx)
    }

    /// ↑ ↓ and ⌘← ⌘→ (⇧ selecting) in the composer: by the lines as drawn. Any other key forgets
    /// the x ↑ ↓ keep. Returns whether it took the key.
    pub(super) fn vertical_key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> bool {
        use input::Drawn;
        let m = key.modifiers;
        let Some(motion) = input::drawn_motion(key) else {
            self.field_goal = None;
            return false;
        };
        if matches!(motion, Drawn::Start | Drawn::End) {
            self.field_goal = None;
        }
        let Some(layout) = self.field_lines.borrow().clone() else {
            return false;
        };
        let moved = if let Some(compose) = self.compose.as_mut() {
            input::drawn(
                &mut compose.edit,
                &layout,
                &mut self.field_goal,
                motion,
                m.shift,
            )
        } else {
            false
        };
        if moved {
            cx.notify();
        }
        moved
    }

    /// A click in the composer's text: the caret goes there; ⇧ extends the selection, a double
    /// click takes the word; a drag (`drag`) selects.
    fn compose_place(
        &mut self,
        at: usize,
        shift: bool,
        clicks: usize,
        drag: bool,
        lower: bool,
        cx: &mut Context<Self>,
    ) {
        if self.compose.is_none() {
            return;
        }
        // Clicked, it has the keys again, and a filter that had them lets go.
        self.take_keyboard(Input::Compose, cx);
        let Some(compose) = self.compose.as_mut() else {
            return;
        };
        compose.place(at, shift, clicks, drag, lower);
        self.field_goal = None;
        cx.notify();
    }

    /// A markdown helper of the composer's toolbar, on the selection or at the caret.
    pub(super) fn apply_helper(&mut self, helper: Helper, cx: &mut Context<Self>) {
        if self.compose.is_some() {
            self.take_keyboard(Input::Compose, cx);
        }
        let Some(compose) = self.compose.as_mut() else {
            return;
        };
        compose.apply(helper);
        self.keep_description_edit();
        self.diff_list(cx).remeasure();
        cx.notify();
    }

    /// ☺ and ⌃⌘E (#240): the emoji picker over the composer, its search taking the keyboard; on closing the keys
    /// return to the text.
    pub(super) fn open_compose_emoji(&mut self, cx: &mut Context<Self>) {
        if self.compose.is_none() {
            return;
        }
        self.take_keyboard(Input::Compose, cx);
        if let Some(compose) = self.compose.as_mut() {
            compose.open_emoji();
        }
        self.diff_list(cx).remeasure();
        cx.notify();
    }

    /// The picker closes, an emoji put into the text when `name` is given.
    pub(super) fn close_compose_emoji(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        let Some(compose) = self.compose.as_mut() else {
            return;
        };
        match name {
            Some(name) => compose.put_emoji(name),
            None => compose.emoji = None,
        }
        self.take_keyboard(Input::Compose, cx);
        self.keep_description_edit();
        self.diff_list(cx).remeasure();
        cx.notify();
    }

    /// Keys while the composer's picker is open (`Picker::key`): ↵ puts it in, esc or ⌃⌘E closes.
    pub(super) fn compose_emoji_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if Compose::emoji_key(&event.keystroke) {
            return self.close_compose_emoji(None, cx);
        }
        let Some(picker) = self.compose.as_mut().and_then(|c| c.emoji.as_mut()) else {
            return;
        };
        match picker.key(event, false, cx) {
            Some(PickerKey::Pick(name)) => self.close_compose_emoji(name.as_deref(), cx),
            Some(PickerKey::Close) => self.close_compose_emoji(None, cx),
            None => {
                self.diff_list(cx).remeasure();
                cx.notify()
            }
        }
    }

    /// Whether `compose` offers Suggest: a comment for everyone on a request, on lines of its new side.
    fn suggests(&self, compose: &Compose) -> bool {
        matches!(compose.target, Target::Request(_))
            && !compose.old
            && compose.line > 0
            && compose.page.is_none()
            && compose.overview().is_none()
    }

    /// Suggest: the lines commented on as a suggested change, at the caret, the caret then on their last line, where
    /// the change is typed.
    pub(super) fn suggest_lines(&mut self, cx: &mut Context<Self>) {
        let Some(data) = self.diff_data(cx) else {
            return;
        };
        let github = self.web.as_ref().is_some_and(|w| w.github);
        let Some(compose) = self.compose.as_mut() else {
            return;
        };
        let (first, last) = (compose.first.unwrap_or(compose.line), compose.line);
        let lines: Vec<&str> = (first..=last)
            .map(|n| data.side(compose.old).line(n).0)
            .collect();
        // GitLab counts the lines it replaces from the one the comment is on; GitHub takes the comment's range.
        let fence = match github || first == last {
            true => "```suggestion".to_owned(),
            false => format!("```suggestion:-{}+0", last - first),
        };
        let block = format!("{fence}\n{}\n```", lines.join("\n"));
        let text = compose.edit.text();
        if text.trim().is_empty() {
            compose.edit = TextEdit::new(block);
            compose.edit.move_to(crate::textedit::Move::End, false);
        } else {
            let caret = compose.edit.caret();
            let fresh = caret == 0 || text[..caret].ends_with('\n');
            compose
                .edit
                .insert(&format!("{}{block}\n", if fresh { "" } else { "\n" }));
            compose.edit.move_to(crate::textedit::Move::Up, false);
        }
        compose.edit.move_to(crate::textedit::Move::Up, false);
        compose.edit.move_to(crate::textedit::Move::LineEnd, false);
        compose.preview = false;
        cx.notify();
    }

    pub(super) fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        if self.compose.is_some() {
            self.take_keyboard(Input::Compose, cx);
        }
        if let Some(compose) = self.compose.as_mut() {
            compose.toggle_preview();
            self.diff_list(cx).remeasure();
            cx.notify();
        }
    }

    /// ⌥M: comments drawn as formatted markdown, or as the text written.
    pub(super) fn toggle_rich_comments(&mut self, cx: &mut Context<Self>) {
        self.settings.rich_comments = !self.settings.rich_comments;
        self.save_settings(cx);
        self.diff_list(cx).remeasure();
        cx.notify();
    }

    /// A comment on one line, for a folded thread or a tool window: without its markdown when Rich.
    pub(super) fn one_line(&self, body: &str) -> String {
        artoo_ui_kit::format::one_line(body, self.settings.rich_comments)
    }

    /// The project's web address, which relative links in a comment are relative to.
    pub(super) fn link_base(&self) -> Option<&str> {
        self.web.as_ref().map(|w| w.base.as_str())
    }

    /// The *Raw* / *Rich* switch beside a comment that has markdown.
    pub(super) fn rich_switch(&self, id: impl Into<gpui::ElementId>) -> gpui::Stateful<gpui::Div> {
        discussion::rich_switch(id, self.settings.rich_comments)
    }

    /// The composer of a new comment, drawn under its line where its comment will stand: as wide as a discussion's
    /// card, with no avatar beside it (the owner, 2026-12-26). A reply is not drawn here but inside its discussion
    /// (`requests::render_request_thread`).
    pub(super) fn render_composer(
        &self,
        indent: f32,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        let Some(boxed) = self.compose_box(this, cx) else {
            return div().into_any_element();
        };
        // Under 520 px of row the indent gives way and the box takes the row
        // (Design shell rounds 4 and 6, #129).
        let row = self.widths.width("composer-row");
        let roomy = row == 0. || row >= 520.;
        let field = div()
            .relative()
            .w_full()
            .child(self.widths.measure("composer-row"))
            .pl(px(if roomy { indent } else { 8. }))
            .pr(px(if roomy { 12. } else { 8. }))
            .pt(px(10.))
            .pb(px(12.))
            .child(div().max_w(px(discussion::WIDE)).flex().child(boxed));
        // It grows from under its line, just opened (`take_keyboard`'s mark), and closes there (`let_go`).
        self.folding("line-composer", "composer", self.compose.is_some(), field)
            .unwrap_or_else(|| div().into_any_element())
    }

    /// The new comment's input: the one input component (variant D), who reads it in its `To:` chip over the text,
    /// its outline in their colour (#200).
    pub(super) fn compose_box(&self, this: WeakEntity<Self>, cx: &gpui::App) -> Option<gpui::Div> {
        let compose = self.compose_shown()?;
        let on = this.clone();
        let on: artoo_ui_kit::composer::OnFoot = std::rc::Rc::new(move |event, cx| {
            on.update(cx, |this, cx| this.foot_event(event, cx)).ok();
        });
        let act = self.compose_acts(this.clone());
        let input = self.new_comment_box(compose, on, act, cx);
        let boxed = typing::input_box_of(input, Input::Compose, this);
        let boxed = compose.with_lines(boxed);
        Some(boxed.relative().child(super::tours::box_here()))
    }

    /// `compose` as a new comment is drawn, its presses answered by `on` and `act`.
    pub(super) fn new_comment_box(
        &self,
        compose: &Compose,
        on: artoo_ui_kit::composer::OnFoot,
        act: ComposeActs,
        cx: &gpui::App,
    ) -> gpui::Div {
        let aim = matches!(compose.target, Target::Agent | Target::Overview(..))
            .then(|| self.compose_aim(cx));
        let words = match compose.target {
            Target::Request(iid) => format!("Everyone on {}", super::words::number(iid)),
            // A reply in the Inbox, or a comment on the request from Discussions (#199).
            Target::InboxReply => match self.inbox_reply(cx) {
                Some((iid, _)) => format!("Everyone on {}", super::words::number(iid)),
                None => "Everyone on the request".to_owned(),
            },
            // The chat it will go to (`aim`).
            _ if let Some(aim) = &aim => self.aim_words(aim, cx),
            _ => "Your agent".to_owned(),
        };
        let mark = (aim.as_ref())
            .and_then(Aim::chat)
            .map(|c| self.agents.mark(&c.session, cx));
        let both = self.request_of(compose, cx).is_some()
            && offers_audience(compose.target, &compose.path);
        let audience = Audience {
            words,
            mark,
            both,
            switch: both || (aim.is_some() && self.steps_chats(cx)),
            // Everyone on a request in the host's orange (the kit's default).
            hue: None,
        };
        let head = compose.audience_chip(&audience, on.clone());
        // Where it is written is lit on the page: no words for it (the owner, 2026-12-21).
        // Suggest leads the tools of a comment on a request's new lines (the owner, 2026-12-21: not on the
        // selection's toolbar).
        let lead = self.suggests(compose).then(|| {
            let on = on.clone();
            artoo_ui_kit::components::icon_button(
                "compose-suggest",
                "pencil",
                artoo_ui_kit::components::Size::Row,
            )
            .tooltip_show_delay(artoo_ui_kit::hover::LONG)
            .tooltip(|_, cx| {
                cx.new(|_| {
                    artoo_ui_kit::hover::Tip(
                        "Suggest a change: the lines go in, to be edited into what they should be",
                    )
                })
                .into()
            })
            .on_click(move |_, _, cx| on(FootEvent::Suggest, cx))
            .into_any_element()
        });
        let look = FootLook {
            audience,
            room: self.compose_room(cx),
            // GitHub keeps no pending comment on a request as a whole (#241).
            review: compose.overview().is_none() || !self.on_github(),
        };
        let tail = compose.foot(look, on);
        let placeholder: gpui::SharedString =
            match (compose.target, aim.as_ref().and_then(Aim::chat)) {
                (Target::Agent | Target::Overview(..), Some(c)) => format!(
                    "Note for {}",
                    c.agent.split_whitespace().next().unwrap_or("your agent")
                )
                .into(),
                (Target::Agent | Target::Overview(..), None) => "Note for your agent".into(),
                (Target::Request(_), _) if compose.overview().is_some() => self.first_words(cx),
                (Target::Request(_), _) if compose.first.is_some() => {
                    "Comment on these lines".into()
                }
                (Target::Request(_), _) => "Comment on this line".into(),
                _ => "Comment".into(),
            };
        // The outline takes the audience's colour: the chat's hue, or the request's (#200).
        let tone = mark.map_or(compose.tone(), |(_, hue)| hue);
        self.input_of(
            compose,
            tone,
            placeholder,
            Some(head),
            lead,
            match compose.target {
                // A note on a paragraph is a line or two: no tools (The Design's `a1-comp`).
                Target::Overview(_, k) if k > 0 => &[],
                _ => &[
                    Helper::Bold,
                    Helper::Code,
                    Helper::Link,
                    Helper::Bullet,
                    Helper::Mention,
                ],
            },
            tail,
            act,
            cx,
        )
    }

    /// A click on a new comment's foot (`Compose::foot`).
    pub(super) fn foot_event(&mut self, event: FootEvent, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        match event {
            FootEvent::Cancel => self.cancel_comment(cx),
            FootEvent::Readers(at) => self.open_readers(at, cx),
            FootEvent::AddToReview => match self.compose.as_ref().map(|c| c.target) {
                Some(Target::Request(iid)) => self.post_comment(iid, true, cx),
                Some(Target::Reply(ix)) => self.reply_to_review(ix, cx),
                Some(Target::Answer(id)) => self.save_answer_note(id, true, cx),
                Some(target) if for_agent(target) => self.add_comment(cx),
                _ => {}
            },
            FootEvent::Add => match self.compose.as_ref().map(|c| c.target) {
                Some(target) if for_agent(target) => self.send_comment(cx),
                _ => self.add_comment(cx),
            },
            FootEvent::Suggest => self.suggest_lines(cx),
            // At S, what folded: into the primary's own ▾.
            FootEvent::Folded(at) => {
                let more = match self.compose.as_ref().map(|c| c.target) {
                    Some(Target::Request(iid)) => vec![vec![
                        Entry::new(
                            "Add to review",
                            Act::new(move |this, _, cx| this.post_comment(iid, true, cx)),
                        )
                        .key("⇧⌘↵"),
                    ]],
                    // A reply's own ▾ (#199): sent, and its discussion resolved, or opened again when resolved.
                    Some(Target::Reply(ix)) => {
                        let resolved = self.request_thread(ix, cx).is_some_and(|t| t.resolved);
                        vec![vec![
                            Entry::new(
                                if resolved {
                                    "Reply and reopen"
                                } else {
                                    "Reply and resolve"
                                },
                                Act::new(move |this, _, cx| this.reply_and_resolve(ix, cx)),
                            )
                            .key("⌥⌘↵"),
                        ]]
                    }
                    _ => Vec::new(),
                };
                self.open_menu(at, more, cx)
            }
        }
    }

    /// A reply: the discussion's own one-line field, grown inside its outline (variant D).
    pub(super) fn reply_editor(&self, this: WeakEntity<Self>, cx: &gpui::App) -> Option<Writing> {
        let writing = |editor: gpui::Div| Writing {
            editor: editor.into_any_element(),
            leaving: self.compose.is_none(),
        };
        let compose = self.compose_shown()?;
        let on = this.clone();
        let on: artoo_ui_kit::composer::OnFoot = std::rc::Rc::new(move |event, cx| {
            on.update(cx, |this, cx| this.foot_event(event, cx)).ok();
        });
        let (tail, placeholder) = compose.reply_foot(
            self.compose_room(cx),
            self.inbox,
            (self.compose.is_some(), self.motion.recent("composer")),
            on.clone(),
        );
        // Who reads a reply, the `To:` chip over its text (#200): everyone on the request, or — ⇥ — the chat a note
        // for your agent goes to.
        let head = match compose.target {
            Target::Reply(_) => Some(Audience {
                words: self.current_request(cx).map_or_else(
                    || "Everyone on the request".to_owned(),
                    |iid| format!("Everyone on {}", super::words::number(iid)),
                ),
                mark: None,
                both: false,
                switch: true,
                hue: None,
            }),
            Target::ThreadNote(_) => {
                let aim = self.compose_aim(cx);
                Some(Audience {
                    words: self.aim_words(&aim, cx),
                    mark: aim.chat().map(|c| self.agents.mark(&c.session, cx)),
                    both: false,
                    switch: true,
                    hue: None,
                })
            }
            // In an agent's card on the request's diff: ⇥ writes to everyone there instead.
            Target::Answer(id)
                if self.answer_in == super::agent_comments::Shown::Diff
                    && self.compose_request(cx).is_some() =>
            {
                let c = self.comments(cx).iter().find(|c| c.id == id);
                Some(Audience {
                    words: c
                        .and_then(|c| self.agent_name_of(c, cx))
                        .unwrap_or_else(|| "Your agent".to_owned()),
                    mark: None,
                    both: false,
                    switch: true,
                    hue: None,
                })
            }
            _ => None,
        };
        // In its discussion's card it has no box: who reads it is the glyph that leads its tools, its words in its hover.
        if let Some(audience) = head {
            let agent = compose.source() == artoo_ui_kit::discussion::Source::Agent;
            // A general discussion's reply stays everyone's (`offers_audience`).
            let switch = match offers_audience(compose.target, &compose.path) {
                true => "  ·  ⇥ switches",
                false => "",
            };
            let said = format!("{} reads it{switch}", audience.words);
            let readers = artoo_ui_kit::components::icon_button(
                "reply-readers",
                if agent { "bot" } else { "users" },
                artoo_ui_kit::components::Size::Row,
            )
            .when(agent, |s| {
                s.bg(artoo_ui_kit::theme::tint(artoo_ui_kit::theme::T::Agent, 16))
            })
            .tooltip_show_delay(artoo_ui_kit::hover::LONG)
            .tooltip(move |_, cx| {
                let said = said.clone();
                cx.new(|_| artoo_ui_kit::hover::TipOwned(said.into()))
                    .into()
            })
            .on_click(move |e: &gpui::ClickEvent, _, cx| on(FootEvent::Readers(e.position()), cx))
            .into_any_element();
            let look = self.look_of(
                compose,
                compose.tone(),
                placeholder.into(),
                None,
                Some(readers),
                &REPLY_TOOLS,
                tail,
                cx,
            );
            let input = compose.render_in_card(look, self.compose_acts(this.clone()), cx);
            return Some(writing(typing::input_box_of(input, Input::Compose, this)));
        }
        // In the Inbox too, and in a comment's card for the agent (no reader to choose there).
        if matches!(
            compose.target,
            Target::InboxReply | Target::Answer(_) | Target::AnswerValue(_)
        ) {
            let look = self.look_of(
                compose,
                compose.tone(),
                placeholder.into(),
                None,
                None,
                &REPLY_TOOLS,
                tail,
                cx,
            );
            let input = compose.render_in_card(look, self.compose_acts(this.clone()), cx);
            return Some(writing(typing::input_box_of(input, Input::Compose, this)));
        }
        Some(writing(self.open_input(
            compose,
            compose.tone(),
            placeholder.into(),
            None,
            None,
            &REPLY_TOOLS,
            tail,
            this,
            cx,
        )))
    }

    /// The readers' pill's menu: everyone on the request or your agent's chat, the one that reads it ticked; for the
    /// agent, another chat.
    fn open_readers(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let Some(compose) = self.compose.as_ref() else {
            return;
        };
        let target = compose.target;
        let agent = compose.source() == artoo_ui_kit::discussion::Source::Agent;
        let request = match target {
            Target::Reply(_) | Target::ThreadNote(_) => self.current_request(cx),
            _ => self.compose_request(cx),
        };
        let mut groups = Vec::new();
        if let Some(iid) = request.filter(|_| offers_audience(target, &compose.path) || agent) {
            // A note on a paragraph of the description is the agent's alone.
            if !matches!(target, Target::Overview(_, k) if k > 0) {
                groups.push(vec![
                    Entry::new(
                        format!("Everyone on {}", super::words::number(iid)),
                        Act::new(move |this: &mut Self, _, cx| {
                            if agent {
                                this.toggle_target(cx)
                            }
                        }),
                    )
                    .icon("users")
                    .picked(!agent),
                ]);
            }
        }
        // Each chat on its own line: a click, or its key while writing, and it goes there.
        let chats = self.compose_chats(agent, cx);
        if chats.is_empty() && !agent && !groups.is_empty() {
            groups.push(vec![
                Entry::new(
                    "Your agent",
                    Act::new(|this: &mut Self, _, cx| this.toggle_target(cx)),
                )
                .icon("bot")
                .picked(false),
            ]);
        } else if !chats.is_empty() {
            groups.push(chats);
        }
        if matches!(target, Target::Agent | Target::Overview(..)) {
            groups.push(vec![
                Entry::new(
                    "Send to another chat…",
                    Act::new(|this, _, cx| this.add_and_pick_chat(cx)),
                ),
                Entry::new(
                    "Copy as markdown",
                    Act::new(|this, _, cx| this.add_and_copy(cx)),
                ),
            ]);
        }
        if !groups.is_empty() {
            self.open_wide(at, groups, super::aim::LIST, cx);
        }
    }

    /// The one input component, open and in the box that gives it the keyboard, its presses answered here.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open_input(
        &self,
        compose: &Compose,
        tone: gpui::Rgba,
        placeholder: gpui::SharedString,
        head: Option<gpui::AnyElement>,
        lead: Option<gpui::AnyElement>,
        tools: &[Helper],
        tail: Vec<gpui::AnyElement>,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::Div {
        let act = self.compose_acts(this.clone());
        let input = self.input_of(compose, tone, placeholder, head, lead, tools, tail, act, cx);
        typing::input_box_of(input, Input::Compose, this)
    }

    /// A description's editor (`Compose::render_source`), in the box that gives it the keyboard.
    pub(super) fn open_source(
        &self,
        compose: &Compose,
        tail: Vec<gpui::AnyElement>,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::Div {
        let act = self.compose_acts(this.clone());
        let look = self.look_of(
            compose,
            compose.tone(),
            "What this request does".into(),
            None,
            None,
            &[Helper::Bold, Helper::Code, Helper::Link, Helper::Bullet],
            tail,
            cx,
        );
        let input = compose.render_source(look, act, cx);
        typing::input_box_of(input, Input::Compose, this)
    }

    /// The one input component (`Compose::render_input`), drawn as the tab has it.
    #[allow(clippy::too_many_arguments)]
    fn input_of(
        &self,
        compose: &Compose,
        tone: gpui::Rgba,
        placeholder: gpui::SharedString,
        head: Option<gpui::AnyElement>,
        lead: Option<gpui::AnyElement>,
        tools: &[Helper],
        tail: Vec<gpui::AnyElement>,
        act: ComposeActs,
        cx: &gpui::App,
    ) -> gpui::Div {
        let look = self.look_of(compose, tone, placeholder, head, lead, tools, tail, cx);
        compose.render_input(look, act, cx)
    }

    /// What `compose` is drawn with, in this tab.
    #[allow(clippy::too_many_arguments)]
    fn look_of(
        &self,
        compose: &Compose,
        tone: gpui::Rgba,
        placeholder: gpui::SharedString,
        head: Option<gpui::AnyElement>,
        lead: Option<gpui::AnyElement>,
        tools: &[Helper],
        tail: Vec<gpui::AnyElement>,
        cx: &gpui::App,
    ) -> Look {
        let live = self
            .compose
            .as_ref()
            .is_some_and(|c| std::ptr::eq(c, compose));
        Look {
            tone,
            placeholder,
            head,
            lead,
            tools: tools.to_vec(),
            tail,
            folded: artoo_ui_kit::composer::tools_fold(self.widths.width("composer")),
            // Without the keyboard it shows no caret (#168), nor does one not open yet (#241).
            focused: live && self.has_keyboard(Input::Compose, cx),
            lines: live.then(|| self.field_lines.clone()),
            completion: self
                .compose_completion(cx)
                .filter(|_| live)
                .map(|(_, choices)| super::complete::render_list(&choices, compose.pick)),
            // Its own width decides its buttons' (`compose_narrow`).
            measure: self.widths.measure("composer").into_any_element(),
            link_base: self.link_base().map(str::to_owned),
            clip: self.compose_clip(compose)
                && !matches!(compose.target, Target::Overview(_, k) if k > 0),
            preview: true,
        }
    }

    /// What the composer's presses do: the keyboard taken, the caret placed, the folded helpers' menu.
    fn compose_acts(&self, this: WeakEntity<Self>) -> ComposeActs {
        let act: ComposeActs = std::rc::Rc::new(move |act, cx| {
            this.update(cx, |this, cx| match act {
                ComposeAct::Helper(h) => this.apply_helper(h, cx),
                ComposeAct::Preview => this.toggle_preview(cx),
                ComposeAct::Format { at, tools } => {
                    let preview = this.compose.as_ref().is_some_and(|c| c.preview);
                    this.open_menu(at, format_menu(&tools, preview), cx)
                }
                ComposeAct::Place {
                    at,
                    shift,
                    clicks,
                    drag,
                    lower,
                } => this.compose_place(at, shift, clicks, drag, lower, cx),
                ComposeAct::Clip => this.pick_attachment(cx),
                ComposeAct::Dropped(paths) => this.attach_files(paths, cx),
                ComposeAct::Unattach(id) => this.unattach(id, cx),
                ComposeAct::Retry(id) => this.retry_attachment(id, cx),
                ComposeAct::Emoji => this.open_compose_emoji(cx),
                ComposeAct::PutEmoji(name) => this.close_compose_emoji(Some(&name), cx),
                // Pressed elsewhere: the keys go where the press does.
                ComposeAct::CloseEmoji => {
                    if let Some(c) = this.compose.as_mut() {
                        c.emoji = None;
                        cx.notify();
                    }
                }
                ComposeAct::EmojiPicker(edit) => {
                    if let Some(p) = this.compose.as_mut().and_then(|c| c.emoji.as_mut()) {
                        edit(p);
                        this.diff_list(cx).remeasure();
                        cx.notify();
                    }
                }
            })
            .ok();
        });
        act
    }
}

/// Design's composer tools: Bold, Code, Link, List, Mention (the clip after them).
const REPLY_TOOLS: [Helper; 5] = [
    Helper::Bold,
    Helper::Code,
    Helper::Link,
    Helper::Bullet,
    Helper::Mention,
];

/// The folded helpers' menu: `tools`, then Preview, on when `preview`.
fn format_menu(tools: &[Helper], preview: bool) -> Vec<Vec<super::menu::Entry>> {
    use super::menu::{Act, Entry};
    let mut helpers: Vec<Entry> = tools
        .iter()
        .map(|&h| {
            let (_, tip) = markdown::helper_look(h);
            let (name, key) = tip.split_once("  ").unwrap_or((tip, ""));
            let name = name.split(" — ").next().unwrap_or(name);
            Entry::new(name, Act::new(move |this, _, cx| this.apply_helper(h, cx))).key(key)
        })
        .collect();
    // ☺ after List, as along the box (#240).
    let at = (tools.iter().position(|&h| h == Helper::Bullet)).map_or(helpers.len(), |at| at + 1);
    let emoji = Entry::new("Emoji", Act::new(|this, _, cx| this.open_compose_emoji(cx)));
    let key = if artoo_core::platform::MAC {
        "⌃⌘E"
    } else {
        ""
    };
    helpers.insert(at, emoji.key(key));
    vec![
        helpers,
        vec![
            Entry::new("Preview", Act::new(|this, _, cx| this.toggle_preview(cx)))
                .key("⌘⇧P")
                .checked(preview),
        ],
    ]
}

/// Whether the Everyone / Agent segments are offered for a comment aimed at `target` on `path`. Not for the
/// Inbox's reply nor a general discussion's reply (no path): the Discussions window draws only those targets,
/// so switching them to Agent would close the field (#239).
pub(super) fn offers_audience(target: Target, path: &str) -> bool {
    match target {
        Target::InboxReply => false,
        Target::Reply(_) => !path.is_empty(),
        Target::Overview(_, k) => k == 0,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discussions_replies_do_not_offer_the_agent_segment() {
        assert!(!offers_audience(Target::InboxReply, ""));
        assert!(!offers_audience(Target::Reply(2), ""));
    }

    #[test]
    fn line_comments_and_diff_replies_still_offer_both_segments() {
        assert!(offers_audience(Target::Request(7), "a.rs"));
        assert!(offers_audience(Target::Agent, "a.rs"));
        assert!(offers_audience(Target::Reply(0), "a.rs"));
    }
}
