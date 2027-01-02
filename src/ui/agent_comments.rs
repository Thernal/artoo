//! The agents' comments on lines (#10, #46, #50 G, #76) as the tab writes them: added from the composer, sent to a
//! chat or copied for one, an agent's form answered, a purple note on a discussion, deleted, and drawn under their
//! line as a thread. What is done to them — kept, placed in a file against its text, their lines followed — is the
//! agents' (`Agents`); the tab hears them changed (`on_comments`).

use super::composer::{Change, Compose, Target};
use super::discussion::{self, Source};
use super::hover::Hover;
use super::markdown;
use super::px;
use super::typing::Input;
use super::{Workspace, theme};
use crate::comment::{Comment, Place, State};
use crate::textedit::TextEdit;
use artoo_ui_kit::thread::{self, Folded};
use gpui::{App, ClipboardItem, Context, WeakEntity, div, prelude::*};

/// What an agent is asked of a discussion sent with the others.
const ON_DISCUSSION: &str =
    "See to this discussion: make the change it asks for, or say here why it should stay as it is.";

/// A discussion's notes, for an agent to read.
fn quoted(t: &crate::mr::Thread) -> String {
    (t.notes.iter())
        .map(|n| format!("> {}: {}", n.author, n.body.replace('\n', " ")))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Workspace {
    /// Where `comment` sits in the open file now (`None` when it belongs to another file).
    pub(super) fn place_in_open_file(&self, comment: &Comment, cx: &App) -> Option<Place> {
        if !comment.drawn_in(&self.diff_section(cx)) {
            return None;
        }
        let (path, data) = (self.current_path(cx)?, self.diff_data(cx)?);
        self.agents.place(comment, &path, &data, cx)
    }

    /// The section the diff loaded is of, as a comment keeps it (`Comment::page`, #252): a request's — its diff,
    /// a commit or versions of it — or Branches'.
    pub(super) fn diff_section(&self, cx: &App) -> String {
        use super::nav::Page;
        let request = match self.loaded_page(cx).as_ref().and_then(Page::from_route) {
            Some(
                Page::Request(iid)
                | Page::RequestCommit(iid, _)
                | Page::RequestCommits(iid, ..)
                | Page::RequestVersions(iid, ..),
            ) => Some(iid),
            Some(_) => None,
            None => match self.shown_diff(cx).as_ref().map(|d| &d.header) {
                Some(super::Header::Compare { request, .. }) => *request,
                _ => None,
            },
        };
        request.map_or_else(
            || crate::comment::IN_BRANCHES.to_owned(),
            crate::comment::in_request,
        )
    }

    /// Follows the line of every agent comment on the diff shown whose text no longer matches, from the commit it
    /// was written on to the one shown, in the background (#46, `Agents::follow_comments`).
    pub(super) fn map_agent_comments(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<String> = (self.shown_diff(cx))
            .map(|d| d.files.iter().map(|f| f.path().to_owned()).collect())
            .unwrap_or_default();
        let head = self.rv().shown_head(cx).map(|h| h.to_string());
        self.agents
            .follow_comments(self.root.clone(), head, paths, cx);
    }

    /// Adds the agent comment being written; its id, when it was added.
    pub(super) fn add_agent_comment(&mut self, cx: &mut Context<Self>) -> Option<u64> {
        let before = self.comments(cx).iter().map(|c| c.id).max().unwrap_or(0);
        self.add_comment(cx);
        self.comments(cx)
            .iter()
            .map(|c| c.id)
            .max()
            .filter(|&id| id > before)
    }

    /// 🤖 on a discussion's hover bar: the purple note for the agent on it, written in its reply
    /// field (#50 G, as ⇥ there).
    pub(super) fn start_thread_note(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.start_reply(ix, cx);
        if let Some(c) = self.compose.as_mut()
            && c.target == Target::Reply(ix)
        {
            c.target = Target::ThreadNote(ix);
        }
        cx.notify();
    }

    /// The pill's ▾ → Send to another chat…: adds it and asks where it goes.
    pub(super) fn add_and_pick_chat(&mut self, cx: &mut Context<Self>) {
        if let Some(new) = self.add_agent_comment(cx) {
            self.open_agent_pick_for(vec![new], cx);
        }
    }

    /// The pill's ▾ → Copy as markdown: adds it and copies every open comment for an agent.
    pub(super) fn add_and_copy(&mut self, cx: &mut Context<Self>) {
        if self.add_agent_comment(cx).is_some() {
            self.copy_for_agent(cx);
        }
    }

    /// A reply on comment `id`, written in its card on `at`, as one on a request's discussion is.
    pub(super) fn start_answer(&mut self, id: u64, at: Shown, cx: &mut Context<Self>) {
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
            return;
        };
        // Being written on another surface: it goes on here.
        if (self.compose.as_ref()).is_some_and(|c| c.target == Target::Answer(id)) {
            self.answer_in = at;
            self.take_keyboard(Input::Compose, cx);
            return cx.notify();
        }
        // Resolved, it is folded: it opens to be written in.
        if c.state == State::Resolved && !self.toggled_agent.contains(&id) {
            self.toggled_agent.insert(id);
        }
        self.answer_in = at;
        self.compose = Some(Compose {
            path: c.path.clone(),
            old: c.old,
            first: None,
            line: c.line,
            code: c.code.clone(),
            edit: TextEdit::default(),
            at: String::new(),
            target: Target::Answer(id),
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

    /// Text's own value on the agent's form of comment `id`, in a field of its own.
    pub(super) fn start_answer_value(&mut self, id: u64, at: Shown, cx: &mut Context<Self>) {
        let value = self
            .comments(cx)
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.answer.as_ref())
            .map(|a| a.value.clone())
            .unwrap_or_default();
        self.start_answer(id, at, cx);
        if let Some(c) = self.compose.as_mut() {
            c.target = Target::AnswerValue(id);
            c.edit = TextEdit::new(value);
        }
    }

    /// The typed value replaces any suggestion picked; it goes to the drafts like a pick.
    pub(super) fn save_answer_value(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(compose) = self.compose.take() else {
            return;
        };
        self.agents.answer_value(id, compose.edit.text(), cx);
        self.refresh_rows(cx);
        cx.notify();
    }

    /// The reply on comment `id` said in its thread and sent to its chat, as one on a request goes to everyone; with
    /// `keep` it waits with the drafts. No chat to take it: it waits, and the card asks which.
    pub(super) fn save_answer_note(&mut self, id: u64, keep: bool, cx: &mut Context<Self>) {
        if self.compose_waits() {
            return;
        }
        let Some(compose) = self.compose.take() else {
            return;
        };
        if compose.edit.text().trim().is_empty() {
            self.compose = Some(compose);
            return;
        }
        self.agents.say(id, compose.edit.text(), cx);
        self.copied = false;
        self.refresh_rows(cx);
        cx.notify();
        match self.answer_in {
            _ if keep => {}
            // Written in the Inbox: the next row comes after it (#116).
            Shown::Inbox => self.inbox_answered(id, cx),
            _ => self.send_agent(vec![id], cx),
        }
    }

    /// A note for an agent on the request open as a whole, then the card that asks which chat takes it.
    fn ask_on_request(&mut self, body: String, cx: &mut Context<Self>) {
        let data = self
            .current_request(cx)
            .and_then(|iid| self.requests_api()?.description_place(iid, 0, cx));
        let Some(on) = data.and_then(|data| {
            artoo_agents_api::places::on(cx, artoo_requests_api::DESCRIPTION_PLACE, &data)
        }) else {
            return;
        };
        let mut note = artoo_agents_api::places::note(on, body);
        note.branch = self.page_branch(cx);
        let waiting = (self.comments(cx).iter())
            .find(|c| c.unsent() && c.body == note.body && c.on == note.on)
            .map(|c| c.id);
        let id = waiting.unwrap_or_else(|| self.agents.add_comment(note, cx));
        self.open_agent_pick_for(vec![id], cx);
        self.refresh_rows(cx);
        cx.notify();
    }

    /// The files that conflict, to an agent: it changes the folder, Artoo does not (Design round 96, W2).
    pub(super) fn conflicts_to_agent(&mut self, files: Vec<String>, cx: &mut Context<Self>) {
        let Some(m) = (self.current_request(cx)).and_then(|iid| self.find_request(iid, cx)) else {
            return;
        };
        let body = format!(
            "{} conflicts with {}. Bring {} into {} and resolve these files, keeping what both sides meant:\n\n{}",
            super::words::number(m.iid),
            m.target,
            m.target,
            m.source,
            files
                .iter()
                .map(|f| format!("- `{f}`"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        self.ask_on_request(body, cx);
    }

    /// Why job `job` failed, to an agent, with the end of its log (Design round 96, W1).
    pub(super) fn log_to_agent(&mut self, job: &str, log: String, cx: &mut Context<Self>) {
        let body = format!(
            "The job `{job}` failed. Find out why and fix it. The end of its log:\n\n```\n{log}\n```"
        );
        self.ask_on_request(body, cx);
    }

    /// Every open discussion of the request to an agent at once (Design round 96, W3): a note on each, then the chat
    /// is asked for as always; the answers come back under each, for you alone. One not sent yet is not made twice.
    pub(super) fn discussions_to_agent(&mut self, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        let branch = self.page_branch(cx);
        let route = self.nav_page().map(|page| page.text());
        let page = self.diff_section(cx);
        let threads = (0..).map_while(|ix| requests.thread(ix, cx));
        let notes: Vec<Comment> = threads
            .filter(|t| !t.resolved && !t.notes.is_empty())
            .map(|t| {
                let (old, line) = match (t.new_line, t.old_line) {
                    (Some(line), _) => (false, line),
                    (None, Some(line)) => (true, line),
                    (None, None) => (false, 0),
                };
                Comment {
                    path: t.path.clone().unwrap_or_default(),
                    old,
                    line,
                    body: ON_DISCUSSION.to_owned(),
                    at: match &t.path {
                        Some(path) if line > 0 => format!("{path}:{line}"),
                        Some(path) => path.clone(),
                        None => "Discussion".to_owned(),
                    },
                    thread: Some(quoted(&t)),
                    branch: branch.clone(),
                    page: Some(page.clone()),
                    route: route.clone(),
                    ..Default::default()
                }
            })
            .collect();
        let ids = notes
            .into_iter()
            .map(|note| {
                let waiting = (self.comments(cx).iter())
                    .find(|c| c.unsent() && c.thread == note.thread && c.body == note.body)
                    .map(|c| c.id);
                waiting.unwrap_or_else(|| self.agents.add_comment(note, cx))
            })
            .collect();
        self.open_agent_pick_for(ids, cx);
        self.refresh_rows(cx);
        cx.notify();
    }

    /// A purple note on a GitLab / GitHub discussion: a comment for the agent on its line, with
    /// the discussion to read; never posted (#50 G).
    pub(super) fn add_thread_note(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.compose_waits() {
            return;
        }
        let aim = self.compose_aim(cx);
        let Some(compose) = self.compose.take() else {
            return;
        };
        let body = compose.edit.text().trim().to_owned();
        let Some(t) = self.request_thread(ix, cx) else {
            return;
        };
        if body.is_empty() {
            self.compose = Some(compose);
            return;
        }
        let thread = quoted(&t);
        let code = self
            .diff_data(cx)
            .map(|d| d.side(compose.old).line(compose.line).0.to_owned())
            .unwrap_or_default();
        let comment = Comment {
            path: compose.path,
            old: compose.old,
            line: compose.line,
            code,
            body,
            at: compose.at,
            thread: Some(thread),
            branch: self.page_branch(cx),
            page: Some(self.diff_section(cx)),
            route: self.nav_page().map(|page| page.text()),
            sent: aim.bound(),
            ..Default::default()
        };
        self.agents.add_comment(comment, cx);
        self.refresh_rows(cx);
        cx.notify();
    }

    /// Comment `id` gone; its line drawn again when the agents say so (`on_comments`).
    pub(super) fn delete_comment(&mut self, id: u64, cx: &mut Context<Self>) {
        self.agents.delete_comment(id, cx);
        self.copied = false;
        cx.notify();
    }

    /// The comment's own way out (#199): a draft deleted, `Comment deleted · Undo`; one sent withdrawn; one read
    /// archived.
    pub(super) fn erase_comment(&mut self, id: u64, erase: Erase, cx: &mut Context<Self>) {
        match erase {
            Erase::Delete => {
                let kept = self.comments(cx).iter().find(|c| c.id == id).cloned();
                self.delete_comment(id, cx);
                if let Some(comment) = kept {
                    let agents = self.agents.clone();
                    let undo = std::rc::Rc::new(move |cx: &mut App| {
                        agents.restore_comment(comment.clone(), cx)
                    });
                    self.toasts
                        .update(cx, |t, cx| t.show_with("Comment deleted", "Undo", undo, cx));
                }
            }
            Erase::Withdraw => self.agents.withdraw(id, cx),
            Erase::Archive => self.agents.archive(id, true, cx),
        }
        self.copied = false;
        cx.notify();
    }

    /// The reviewer's comments to agents, as they are now (`Agents::comments`).
    pub(super) fn comments<'a>(&self, cx: &'a App) -> &'a [Comment] {
        self.agents.comments(cx)
    }

    /// The comments as markdown, copied for pasting into an agent.
    pub(super) fn copy_for_agent(&mut self, cx: &mut Context<Self>) {
        let repo = self
            .root
            .as_ref()
            .and_then(|r| r.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // What the agent still has to do: not the comments it did or the reviewer resolved.
        let app: &App = cx;
        let text = (self.agents).export_comments(&repo, &|c| self.place_of(c, app), app);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = true;
        cx.notify();
    }

    /// A comment's place for the export and the list: exact in the open file, the written line
    /// elsewhere (the other files are not loaded).
    fn place_of(&self, comment: &Comment, cx: &App) -> Place {
        self.place_in_open_file(comment, cx)
            .unwrap_or(Place::Line(comment.line))
    }

    /// An agent note, drawn under its line: a purple discussion frame with one note.
    pub(super) fn render_thread(
        &self,
        id: u64,
        indent: f32,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        self.thread_card(id, indent, Shown::Diff, this, cx)
    }

    /// The thread of comment `id` as the Inbox previews its answer: the card's head says who, where and what
    /// the agent did (`Claude  LoginViewModel.kt:51  Claude asks you`).
    pub(super) fn render_answer_thread(
        &self,
        id: u64,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        self.thread_card(id, 0., Shown::Inbox, this, cx)
    }

    /// The agent comment `c` is for or from, by its name: `Claude`, not `Claude Code`; `None` when no chat of
    /// the tab's is the one it went to.
    pub(super) fn agent_name_of(
        &self,
        c: &crate::comment::Comment,
        cx: &gpui::App,
    ) -> Option<String> {
        c.sent
            .as_ref()
            .and_then(|s| {
                self.agents
                    .chats(cx)
                    .iter()
                    .find(|chat| chat.session == s.session)
            })
            .map(|chat| chat.agent.trim_end_matches(" Code").to_owned())
            .filter(|n| !n.is_empty())
    }

    /// The thread of comment `id`, one card wherever it is (the owner, 2026-12-24: a comment looks and answers alike
    /// everywhere), as a request's discussion is drawn: the notes in the order they were said, the first staying as
    /// the card folds; a quiet Reply… at its foot that grows into the reply, Resolve beside it.
    pub(super) fn thread_card(
        &self,
        id: u64,
        indent: f32,
        at: Shown,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
            return div().into_any_element();
        };
        let resolved = c.state == State::Resolved;
        // A resolved comment starts folded; a click flips either.
        let open = self.toggled_agent.contains(&id) == resolved;
        let mark = format!("agent-thread-{id}");
        let key = format!("agent-{}-{id}", at.word());
        let moving = self.motion.recent(&mark);
        let folded = Folded {
            open,
            moving,
            mark: &mark,
            draw: &|key, mark, open, el| self.folding(key, mark, open, el),
            heights: &self.heights,
        };
        let said = self.said_on(c, cx);
        let count = said.len();
        let form_at = after_question(&said);
        let facts = || {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .children(thread::replies(count.saturating_sub(1)))
                .children((c.state == State::Draft).then(|| note_tag("Draft", false)))
                // In the Agents window its group says so.
                .children((!c.unsent() && at != Shown::Window).then(|| discussion::state(resolved)))
        };
        let mut notes = (said.into_iter().enumerate())
            .take(if open || moving { count } else { 1 })
            .map(|(n, note)| {
                let shut = (n == 0)
                    .then(|| folded.shut(format!("{key}-facts"), facts()))
                    .flatten();
                self.agent_note(c, n, note, (at, &key), folded, shut, this.clone(), cx)
            })
            .collect::<Vec<_>>();
        let form = (open || moving)
            .then(|| self.agent_form(c, at, this.clone(), cx))
            .flatten();
        if let Some(form) = form {
            let form = div().pb(px(thread::EDGE)).child(form).into_any_element();
            notes.insert(form_at.min(notes.len()), form);
        }
        let mut notes = notes.into_iter();
        let head = notes.next();
        let rest = || {
            div()
                .flex()
                .flex_col()
                .child(div().px(px(14.)).flex().flex_col().children(notes))
                .children(self.agent_foot(c, at, &key, this.clone(), cx))
                .into_any_element()
        };
        let (unfold, menu) = (this.clone(), this.clone());
        let card = discussion::frame(Source::Agent, false)
            .id(gpui::SharedString::from(format!("{key}-card")))
            .border_color(theme::island_border())
            .px(px(0.))
            // Where a click on it elsewhere took the reviewer: lit for a moment (#220).
            .when(self.lit == Some(id) && at == Shown::Diff, |d| {
                let accent = theme::accent();
                d.border_color(accent).shadow(vec![gpui::BoxShadow {
                    color: gpui::Rgba { a: 0.45, ..accent }.into(),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(16.),
                    spread_radius: px(2.),
                    inset: false,
                }])
            })
            // Folded, a click anywhere opens it.
            .when(!open, |s| {
                s.cursor_pointer()
                    .on_click(move |_: &gpui::ClickEvent, _, cx| {
                        unfold
                            .update(cx, |this, cx| this.fold_agent_thread(id, cx))
                            .ok();
                    })
            })
            .children((at == Shown::Inbox).then(|| self.place_band(c, this.clone())))
            .children(head.map(|head| div().px(px(14.)).child(head)))
            .children(folded.rest(&key, rest))
            .when(at == Shown::Diff && super::tours::sent(id), |d| {
                d.relative().child(super::tours::box_here())
            });
        div()
            .w_full()
            .pl(px(indent))
            // Beside its line in the diff, room round it; elsewhere it stands on the edge of what holds it.
            .when(at == Shown::Diff, |d| d.pr(px(12.)).pt(px(10.)).pb(px(12.)))
            .on_mouse_down(
                gpui::MouseButton::Right,
                move |e: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    menu.update(cx, |this, cx| this.agent_card_menu(id, at, e.position, cx))
                        .ok();
                },
            )
            .child(card)
            .into_any_element()
    }

    /// The card's menu, its Edit written where it was opened.
    fn agent_card_menu(
        &mut self,
        id: u64,
        at: Shown,
        point: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.answer_in = at;
        self.agent_comment_menu(id, point, at == Shown::Inbox, cx);
    }

    /// The card of comment `id` folded, or opened, wherever it is drawn.
    fn fold_agent_thread(&mut self, id: u64, cx: &mut Context<Self>) {
        self.mark_motion(&format!("agent-thread-{id}"), cx);
        if !self.toggled_agent.remove(&id) {
            self.toggled_agent.insert(id);
        }
        self.refresh_rows(cx);
        cx.notify();
    }

    /// Everything said on `c`, in its order: the first words (yours, or the agent's on a comment it began), then each
    /// thing it said with what you picked on its form and what you replied.
    fn said_on(&self, c: &Comment, cx: &App) -> Vec<Said> {
        let agent =
            c.by.clone()
                .or_else(|| self.agent_name_of(c, cx))
                .or_else(|| {
                    // Its chat gone, by the chat's title.
                    let title = &c.sent.as_ref()?.title;
                    title.split(" \u{b7} ").next().map(str::to_owned)
                });
        let agent = agent
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Agent".to_owned());
        let draft = c.state == State::Draft;
        let last = c.replies.len();
        let sent_at = (c.sent.as_ref())
            .map(|s| if s.at > 0 { s.at } else { c.written })
            .unwrap_or(c.written);
        let yours = |body: &str, at: i64, own: Option<Change>, waits: bool| Said {
            agent: None,
            body: body.to_owned(),
            at,
            own,
            waits,
            reply: None,
        };
        let mut out = Vec::new();
        for n in 0..=last {
            if n > 0 {
                out.push(Said {
                    agent: Some(agent.clone()),
                    body: c.replies[n - 1].body.clone(),
                    at: c.replies[n - 1].at,
                    own: None,
                    waits: false,
                    reply: Some(n - 1),
                });
            }
            // Your first words: they begin the thread, or answer the agent's where it began it.
            if n == usize::from(c.by.is_some()) && (n == 0 || !c.body.trim().is_empty()) {
                let waits = draft && last == n && c.yours.is_empty();
                out.push(yours(&c.body, sent_at, Some(Change::Agent(c.id)), waits));
            }
            // What you picked on its form; the last one's form says it itself while it is open.
            if n > 0 {
                let reply = &c.replies[n - 1];
                let form = reply.form.as_ref();
                let answered = match n == last {
                    true => (c.answer.as_ref())
                        .filter(|_| form.is_none() || !c.open())
                        .or(reply.answered.as_ref()),
                    false => reply.answered.as_ref(),
                };
                if let Some(said) = answered.map(|a| a.said(form)).filter(|s| !s.is_empty()) {
                    out.push(yours(&said, 0, None, draft && n == last));
                }
            }
            for (ix, y) in c.yours_after(n) {
                let own = Change::AgentReply { id: c.id, ix };
                out.push(yours(&y.body, y.at, Some(own), draft && n == last));
            }
        }
        out
    }

    /// Note `n` of comment `c`'s card, on the surface and under the key `on`; `shut` is what the folded card says at
    /// its line's end.
    #[allow(clippy::too_many_arguments)]
    fn agent_note(
        &self,
        c: &Comment,
        n: usize,
        note: Said,
        (at, key): (Shown, &str),
        folded: Folded<'_>,
        shut: Option<gpui::AnyElement>,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        let id = c.id;
        let first = n == 0;
        let hue = (c.sent.as_ref())
            .filter(|s| !s.session.is_empty())
            .map_or_else(theme::agent, |s| self.agents.mark(&s.session, cx).1);
        let face = match &note.agent {
            Some(_) => discussion::agent_face_in(hue, 20.).into_any_element(),
            None => discussion::avatar(&self.me, true, 20.).into_any_element(),
        };
        let name = div()
            .flex_none()
            .font_weight(gpui::FontWeight::MEDIUM)
            .child(note.agent.clone().unwrap_or_else(|| "You".to_owned()));
        let mut tags = Vec::new();
        // Folded in a panel, its line is for what became of it.
        let line_is_narrow = at != Shown::Diff && (!folded.open || folded.moving);
        if first && note.agent.is_none() && !line_is_narrow {
            // Whom it is for, to be changed there while it waits (Design round 70 C1).
            tags.push(self.chat_chip(c, this.clone(), cx));
        }
        if first && c.thread.is_some() {
            tags.push(note_tag("On a discussion", false).into_any_element());
        }
        // Folded, the card's end says it.
        if note.waits && (folded.open && !folded.moving || !first) {
            tags.push(note_tag("Draft", false).into_any_element());
        }
        let timed = !note.waits && note.at > 0;
        let time = match timed {
            true => super::format::short_ago(note.at),
            false => String::new(),
        };
        let edit_box = note
            .own
            .filter(|_| self.answer_in == at)
            .and_then(|change| self.edit_box(change, this.clone(), cx));
        let editing = edit_box.is_some();
        let full = {
            let words = match (edit_box, note.agent.is_some()) {
                (Some(edit_box), _) => edit_box.into_any_element(),
                (None, true) => artoo_agents::words(
                    &note.body,
                    format!("md-{key}-{n}"),
                    self.settings.rich_comments,
                    self.root.as_deref().unwrap_or(std::path::Path::new("")),
                    std::rc::Rc::new(super::agent::AgentsHost(this.clone())),
                    Some(self.selecting(this.clone())),
                    cx,
                ),
                (None, false) => markdown::body(
                    &note.body,
                    self.settings.rich_comments,
                    format!("md-{key}-{n}"),
                    None,
                    Some(self.selecting(this.clone())),
                    cx,
                ),
            };
            // An earlier question shows its form as it was answered; the last one's is open under the notes.
            let record = note.reply.and_then(|ix| {
                let last = ix + 1 == c.replies.len();
                let reply = &c.replies[ix];
                let form = reply.form.as_ref().filter(|_| !last || !c.open())?;
                let answered = match last {
                    true => c.answer.as_ref().or(reply.answered.as_ref()),
                    false => reply.answered.as_ref(),
                };
                Some(artoo_agents_api::view::record(form, answered, cx))
            });
            div().child(words).children(record).into_any_element()
        };
        let body = match first {
            true => {
                let line = div().child(super::hover::cut(
                    gpui::SharedString::from(format!("{key}-line")),
                    self.one_line(&note.body),
                ));
                folded.words(key, &note.body, line, full).into_any_element()
            }
            false => full,
        };
        let hovered = self.hover_agent == Some((at, id, n));
        // Not before what the folded card said there has gone: both do not fit a panel's line.
        let tools = (hovered && folded.open && !folded.moving && !editing)
            .then(|| self.agent_note_tools(c, n, &note, at, this.clone()));
        let (more, fold, hover) = (this.clone(), this.clone(), this);
        let ends = first.then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    artoo_ui_kit::components::icon_button(
                        ("agent-more", id),
                        "ellipsis",
                        artoo_ui_kit::components::Size::Inner,
                    )
                    .tip("More")
                    .on_click(move |e: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let point = e.position();
                        more.update(cx, |this, cx| this.agent_card_menu(id, at, point, cx))
                            .ok();
                    }),
                )
                .child(
                    thread::fold_button(("agent-fold", id), folded.open, None).on_click(
                        move |_: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            fold.update(cx, |this, cx| this.fold_agent_thread(id, cx))
                                .ok();
                        },
                    ),
                )
        });
        let action = (first || tools.is_some()).then(|| {
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .children(shut)
                .children(tools)
                .children(ends)
                .into_any_element()
        });
        let when = timed.then_some(note.at);
        div()
            .id(gpui::SharedString::from(format!("{key}-note-{n}")))
            .relative()
            .when(!first, |s| s.pt(px(thread::NEXT)))
            .child(
                discussion::note_of(face, name, tags, time, when, body, action)
                    .pb(px(thread::EDGE)),
            )
            .on_hover(move |on: &bool, _, cx| {
                let on = *on;
                hover
                    .update(cx, |this, cx| {
                        let here = Some((at, id, n));
                        if on != (this.hover_agent == here) {
                            this.hover_agent = here.filter(|_| on);
                            cx.notify();
                        }
                    })
                    .ok();
            })
            .into_any_element()
    }

    /// The hovered note's tools: its markdown drawn or plain, Edit on yours, and its way out.
    fn agent_note_tools(
        &self,
        c: &Comment,
        n: usize,
        note: &Said,
        at: Shown,
        this: WeakEntity<Self>,
    ) -> gpui::Div {
        use artoo_ui_kit::components::{Kind, Size, button, icon_button};
        let id = c.id;
        let (raw, edit, erase) = (this.clone(), this.clone(), this);
        // The first note's is the comment's own way out (#199); a reply of yours is deleted.
        let out = match (n, note.own) {
            (0, _) => Some(match c.state {
                _ if c.by.is_some() => Erase::Archive,
                State::Draft if c.unsent() => Erase::Delete,
                State::Sent if c.replies.is_empty() => Erase::Withdraw,
                _ => Erase::Archive,
            }),
            (_, Some(_)) => Some(Erase::Delete),
            (_, None) => None,
        };
        let reply = match note.own {
            Some(Change::AgentReply { ix, .. }) => Some(ix),
            _ => None,
        };
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .children(markdown::has_markdown(&note.body).then(|| {
                self.rich_switch(("agent-rich", n))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        raw.update(cx, |this, cx| this.toggle_rich_comments(cx))
                            .ok();
                    })
            }))
            .children(note.own.map(|change| {
                icon_button(("agent-edit", n), "pencil", Size::Row)
                    .tip("Edit")
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        edit.update(cx, |this, cx| {
                            this.answer_in = at;
                            this.start_edit(change, cx)
                        })
                        .ok();
                    })
            }))
            .children(out.map(|out| {
                let (glyph, said) = match out {
                    Erase::Delete => ("trash", "Delete"),
                    Erase::Withdraw => ("undo", "Take back"),
                    Erase::Archive => ("archive", "Archive"),
                };
                button(("agent-erase", n), Kind::Quiet, Size::Row)
                    .w(px(24.))
                    .px(px(0.))
                    .child(super::icons::icon(glyph).size(px(16.)).text_color(
                        // A trash is the danger's, everywhere (the owner, 2026-11-27).
                        match out {
                            Erase::Delete => theme::danger_text(),
                            _ => theme::muted(),
                        },
                    ))
                    .tip(said)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        erase
                            .update(cx, |this, cx| match reply {
                                Some(ix) => this.agents.say_again(id, ix, "", cx),
                                // Your answer to a comment the agent began: the words go, the comment stays.
                                None if n > 0 => this.agents.edit_comment(id, String::new(), cx),
                                None => this.erase_comment(id, out, cx),
                            })
                            .ok();
                    })
            }))
    }

    /// The card's foot: your face, Reply… growing into the reply being written, and what ends the thread beside it —
    /// Send on a draft, else Resolve or Reopen. None while its own words are edited.
    fn agent_foot(
        &self,
        c: &Comment,
        at: Shown,
        key: &str,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> Option<gpui::Div> {
        use artoo_ui_kit::components::{Kind, Size, button_with};
        let id = c.id;
        let unsent = c.unsent();
        let target = (self.compose_shown())
            .filter(|_| self.answer_in == at)
            .map(|c| c.target);
        if unsent && target == Some(Target::Edit(Change::Agent(id))) {
            return None;
        }
        let writing = matches!(target, Some(Target::Answer(i) | Target::AnswerValue(i)) if i == id)
            .then(|| self.reply_editor(this.clone(), cx))
            .flatten();
        let (reply, end) = (this.clone(), this);
        // An open form sends itself.
        let asks = c.open() && c.replies.last().is_some_and(|r| r.form.is_some());
        let ends = match c.state {
            _ if asks && !artoo_agents::answer_sent(c) => None,
            State::Draft => {
                let said = match artoo_agents::aim_of(&self.agents, c, cx).chat() {
                    Some(chat) => format!("Send it to {}", Self::chat_words(chat)),
                    None => "Send it: you choose the chat".to_owned(),
                };
                Some(
                    button_with(
                        ("agent-send", id),
                        Kind::Agent,
                        Size::Bar,
                        Some("send"),
                        "Send",
                    )
                    .tip(said)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        end.update(cx, |this, cx| this.send_agent(vec![id], cx))
                            .ok();
                    }),
                )
            }
            // Nothing said on it yet: nothing to agree on.
            State::Sent if c.replies.is_empty() => None,
            state => {
                let (icon, label) = match state {
                    State::Resolved => ("rotate-ccw", "Reopen"),
                    _ => ("check", "Resolve"),
                };
                Some(
                    button_with(
                        ("agent-resolve", id),
                        Kind::Outlined,
                        Size::Bar,
                        Some(icon),
                        label,
                    )
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        end.update(cx, |this, cx| this.turn_agent_comment(id, cx))
                            .ok();
                    }),
                )
            }
        };
        let line = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .id(("agent-reply", id))
                    .flex_1()
                    .h(px(28.))
                    .pl(px(2.))
                    .flex()
                    .items_center()
                    .text_color(theme::faint())
                    .cursor_text()
                    .child(div().flex_1().child(match unsent {
                        true => "Add to it\u{2026}",
                        false => "Reply\u{2026}",
                    }))
                    .children(
                        (at == Shown::Inbox)
                            .then(|| artoo_ui_kit::keys::caps("R", artoo_ui_kit::keys::On::Plain)),
                    )
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        reply
                            .update(cx, |this, cx| match unsent {
                                true => {
                                    this.answer_in = at;
                                    this.start_edit(Change::Agent(id), cx)
                                }
                                false => this.start_answer(id, at, cx),
                            })
                            .ok();
                    }),
            )
            .into_any_element();
        Some(thread::reply_foot(
            &self.heights,
            key,
            &self.me,
            line,
            ends.map(IntoElement::into_any_element),
            writing,
        ))
    }

    /// Resolve and Reopen on the card: the reviewer agrees it is done, or not yet.
    fn turn_agent_comment(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
            return;
        };
        let resolved = c.state == State::Resolved;
        self.mark_motion(&format!("agent-thread-{id}"), cx);
        // It folds as it is resolved, and opens as it is not, however it was turned before.
        self.toggled_agent.remove(&id);
        match resolved {
            true => self.agents.set_state(id, State::Addressed, cx),
            false => self.resolve_agent_comment(id, cx),
        }
        self.refresh_rows(cx);
        cx.notify();
    }

    /// The band over the card in the Inbox, as a request's thread has it: where the comment was written, a way there.
    fn place_band(&self, c: &Comment, this: WeakEntity<Self>) -> gpui::AnyElement {
        let id = c.id;
        div()
            .id(("agent-bar", id))
            .mt(px(-12.))
            .mb(px(12.))
            .px(px(14.))
            .h(px(34.))
            .flex()
            .items_center()
            .gap(px(6.))
            .bg(theme::overlay(4))
            .rounded_t(px(7.))
            .text_size(px(12.))
            .text_color(theme::body())
            .cursor_pointer()
            .hover(|s| s.text_color(theme::text()))
            .when(
                !c.is_folder() && c.on.is_none() && !c.path.is_empty(),
                |s| s.child(super::icons::file_icon(&c.path, 13.)),
            )
            .child(
                super::hover::cut("answer-place", c.reads())
                    .min_w_0()
                    .font_family(theme::code_font()),
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                this.update(cx, |this, cx| this.go_to_comment(id, cx)).ok();
            })
            .into_any_element()
    }
}

/// Where a comment's card is drawn; the reply is written on the one it was begun on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Shown {
    /// Under its line: a diff, a file read in Code, a page.
    #[default]
    Diff,
    Inbox,
    /// The Agents window.
    Window,
}

impl Shown {
    fn word(self) -> &'static str {
        match self {
            Shown::Diff => "diff",
            Shown::Inbox => "inbox",
            Shown::Window => "window",
        }
    }
}

/// A note of a comment's card.
struct Said {
    /// The agent's name when it said it; yours otherwise.
    agent: Option<String>,
    body: String,
    /// Seconds since the epoch; 0 when it was not kept.
    at: i64,
    /// What an edit of it changes.
    own: Option<Change>,
    /// Yours, not sent yet.
    waits: bool,
    /// Which of the agent's replies it is.
    reply: Option<usize>,
}

/// Where the form of the agent's last words stands among `said`: right under them, before what you wrote since.
fn after_question(said: &[Said]) -> usize {
    (said.iter().rposition(|s| s.reply.is_some())).map_or(said.len(), |at| at + 1)
}

/// How a comment to an agent goes away, by its state (#199).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Erase {
    /// Not sent yet: deleted, with Undo.
    Delete,
    /// Sent, the agent not answered yet: taken back.
    Withdraw,
    /// The agent read it (answered, done, resolved): put away, kept.
    Archive,
}

/// A badge on a note's head (Design round 70 C1): `To your agent` in the agent's colour, or `Draft` quiet.
fn note_tag(words: impl Into<gpui::SharedString>, agent: bool) -> gpui::Stateful<gpui::Div> {
    let words = words.into();
    artoo_ui_kit::controls::badge(
        gpui::SharedString::from(format!("note-tag-{words}")),
        words,
        agent.then(theme::agent),
    )
    .when(!agent, |s| s.text_color(theme::body()))
}
