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
use gpui::{App, ClipboardItem, Context, WeakEntity, div, prelude::*};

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
    fn add_agent_comment(&mut self, cx: &mut Context<Self>) -> Option<u64> {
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

    /// ▾ → Send to another chat…: adds it and asks where it goes.
    pub(super) fn add_and_pick_chat(&mut self, cx: &mut Context<Self>) {
        if let Some(new) = self.add_agent_comment(cx) {
            self.open_agent_pick_for(vec![new], cx);
        }
    }

    /// ▾ → Copy as markdown: adds it and copies every open comment for an agent.
    pub(super) fn add_and_copy(&mut self, cx: &mut Context<Self>) {
        if self.add_agent_comment(cx).is_some() {
            self.copy_for_agent(cx);
        }
    }

    /// The note answering the agent on comment `id` (⇥ Add a note under its form).
    pub(super) fn start_answer(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
            return;
        };
        let note = c
            .answer
            .as_ref()
            .map(|a| a.note.clone())
            .unwrap_or_default();
        self.compose = Some(Compose {
            path: c.path.clone(),
            old: c.old,
            first: None,
            line: c.line,
            code: c.code.clone(),
            edit: TextEdit::new(note),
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
    pub(super) fn start_answer_value(&mut self, id: u64, cx: &mut Context<Self>) {
        let value = self
            .comments(cx)
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.answer.as_ref())
            .map(|a| a.value.clone())
            .unwrap_or_default();
        self.start_answer(id, cx);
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

    /// The answer's note goes to the drafts with the comment, for the next send.
    pub(super) fn save_answer_note(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.compose_waits() {
            return;
        }
        let Some(compose) = self.compose.take() else {
            return;
        };
        self.agents.answer_note(id, compose.edit.text(), cx);
        self.refresh_rows(cx);
        cx.notify();
        // Written in the Inbox: it goes to the chat now (#116).
        if self.inbox && self.zone != super::zones::Zone::Tool {
            self.inbox_answered(id, cx);
        }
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
        let thread = t
            .notes
            .iter()
            .map(|n| format!("> {}: {}", n.author, n.body.replace('\n', " ")))
            .collect::<Vec<_>>()
            .join("\n");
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
        self.thread_card(id, indent, false, this, cx)
    }

    /// The thread of comment `id` as the Inbox previews its answer: the card's head says who, where and what
    /// the agent did (`Claude  LoginViewModel.kt:51  Claude asks you`).
    pub(super) fn render_answer_thread(
        &self,
        id: u64,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        self.thread_card(id, 0., true, this, cx)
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

    fn thread_card(
        &self,
        id: u64,
        indent: f32,
        answer: bool,
        this: WeakEntity<Self>,
        cx: &gpui::App,
    ) -> gpui::AnyElement {
        let Some(comment) = self.comments(cx).iter().find(|c| c.id == id) else {
            return div().into_any_element();
        };
        // A resolved comment starts folded; a click flips either.
        let resolved = comment.state == State::Resolved;
        let open = self.toggled_agent.contains(&id) == resolved;
        let selecting = self.selecting(this.clone());
        let (fold, delete, raw) = (this.clone(), this.clone(), this.clone());
        let (editing, edits, menu) = (this.clone(), this.clone(), this.clone());
        let asking = this;
        let draft = comment.state == State::Draft;
        // The far end: when it went, or that it did not, with its own send (A8, K1a).
        let sent_at = comment
            .sent
            .as_ref()
            .map(|s| if s.at > 0 { s.at } else { comment.written })
            .filter(|t| *t > 0)
            .map(artoo_ui_kit::format::clock);
        // Begun by the agent (the owner, 2026-12-22): its words lead, yours answer them.
        let begun = comment.by.clone();
        let opening = comment.opening().map(|r| (r.body.clone(), r.at));
        let erase_kind = match comment.state {
            _ if begun.is_some() => Erase::Archive,
            State::Draft => Erase::Delete,
            State::Sent if comment.replies.is_empty() => Erase::Withdraw,
            _ => Erase::Archive,
        };
        let marked = open
            && markdown::has_markdown(match &opening {
                Some((words, _)) if comment.body.trim().is_empty() => words,
                _ => &comment.body,
            });
        let hover = gpui::SharedString::from(format!("agent-head-{id}"));
        let (erase, send, chip) = (delete.clone(), delete.clone(), delete.clone());
        // Its own send names the chat it goes to.
        let send_says = match artoo_agents::aim_of(&self.agents, comment, cx).chat() {
            Some(chat) => format!("Send only this one to {}", Self::chat_words(chat)),
            None => "Send only this one: you choose the chat".to_owned(),
        };
        // In the Inbox the thread is headed by where it is, as a discussion's is, and the notes say whose each is
        // (Design round 90, A5).
        let head = if answer {
            // A band across the card's top, a shade over it, a line under it (Design round 90, A5: a thread's head).
            // A merge request's thread's band (the owner, 2026-12-22: the same design): 34 high, the place in the body's
            // colour, no line under it.
            div()
                .id(("agent-bar", id))
                .mt(px(-12.))
                .px(px(14.))
                .h(px(34.))
                .flex()
                .items_center()
                .gap(px(6.))
                .bg(theme::overlay(4))
                .rounded_t(px(7.))
                .text_size(px(12.))
                .text_color(theme::body())
                .when(!comment.is_folder() && comment.on.is_none(), |s| {
                    s.child(super::icons::file_icon(&comment.path, 13.))
                })
                .child(
                    super::hover::cut("answer-place", comment.reads())
                        .min_w_0()
                        .font_family(theme::code_font()),
                )
                .into_any_element()
        } else {
            div()
                .id(("agent-bar", id))
                .group(hover.clone())
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(20.))
                .cursor_pointer()
                // Your draft is your comment, under your face (Design round 70 C1); the agent's own, under its.
                .child(match &begun {
                    Some(_) => discussion::agent_face(20.),
                    None => discussion::avatar(&self.me, true, 20.),
                })
                // A draft is yours: You beside the agent's face, when after it (its dashed circle, at the far end, says
                // it is not sent); once sent, to whom. The agent's own: its name, and that your reply waits.
                .child(if let Some(agent) = &begun {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .child(agent.clone()),
                        )
                        .child(
                            div()
                                .ml(px(-2.))
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(match &opening {
                                    Some((_, at)) => {
                                        format!("commented {}", super::format::short_ago(*at))
                                    }
                                    None => "commented".to_owned(),
                                }),
                        )
                        .children(draft.then(|| note_tag("Your reply, a draft", false)))
                        .into_any_element()
                } else if draft {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .child("You"),
                        )
                        // Whom it is for, to be changed there, and that it waits (Design round 70 C1).
                        .child(self.chat_chip(comment, chip, cx))
                        .child(note_tag("Draft", false))
                        .into_any_element()
                } else {
                    // Sent, still yours: You, and whom it went to as a tag (Design round 70 C2).
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .child("You"),
                        )
                        .child(self.chat_chip(comment, chip, cx))
                        .child(
                            div()
                                .ml(px(-2.))
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(match sent_at {
                                    Some(t) => format!("sent {t}"),
                                    None => "sent".to_owned(),
                                }),
                        )
                        .into_any_element()
                })
                .child(if open {
                    div().flex_1().into_any_element()
                } else {
                    super::hover::cut(
                        "summary",
                        self.one_line(match &opening {
                            Some((words, _)) => words,
                            None => &comment.body,
                        }),
                    )
                    .flex_1()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .into_any_element()
                })
                // Edit and Delete only on hover; the markdown switch with them when the words have markdown.
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .invisible()
                        .map(|s| match draft && open {
                            true => s.visible(),
                            false => s.group_hover(hover, |s| s.visible()),
                        })
                        .children(marked.then(|| {
                            self.rich_switch(("agent-rich", id))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    raw.update(cx, |this, cx| this.toggle_rich_comments(cx))
                                        .ok();
                                })
                        }))
                        .child(
                            artoo_ui_kit::components::icon_button(
                                ("edit-agent", id),
                                "pencil",
                                artoo_ui_kit::components::Size::Row,
                            )
                            .tip("Edit")
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                edits
                                    .update(cx, |this, cx| this.start_edit(Change::Agent(id), cx))
                                    .ok();
                            }),
                        )
                        .child(
                            // A trash is the danger's, everywhere (the owner, 2026-11-27): its glyph red, unfilled, as
                            // Design's note draws it (round 70 C1).
                            artoo_ui_kit::components::button(
                                ("delete-comment", id),
                                artoo_ui_kit::components::Kind::Quiet,
                                artoo_ui_kit::components::Size::Row,
                            )
                            .w(px(24.))
                            .px(px(0.))
                            .child(
                                super::icons::icon("trash")
                                    .size(px(16.))
                                    .text_color(theme::danger_text()),
                            )
                            .tooltip_show_delay(super::hover::LONG)
                            .tooltip(move |_, cx| {
                                cx.new(|_| {
                                    super::hover::Tip(match erase_kind {
                                        Erase::Delete => "Delete",
                                        Erase::Withdraw => "Take back",
                                        Erase::Archive => "Archive",
                                    })
                                })
                                .into()
                            })
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                erase
                                    .update(cx, |this, cx| this.erase_comment(id, erase_kind, cx))
                                    .ok();
                            }),
                        ),
                )
                .children(draft.then(|| {
                    div().flex_none().ml(px(-4.)).flex().items_center().child(
                        artoo_ui_kit::components::button_with(
                            ("send-agent", id),
                            artoo_ui_kit::components::Kind::Agent,
                            artoo_ui_kit::components::Size::Row,
                            Some("send"),
                            "Send",
                        )
                        .tooltip_show_delay(super::hover::LONG)
                        .tooltip(move |_, cx| {
                            let said = send_says.clone();
                            cx.new(|_| super::hover::TipOwned(said.into())).into()
                        })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            send.update(cx, |this, cx| this.send_agent(vec![id], cx))
                                .ok();
                        }),
                    )
                }))
                // A double click folds or opens it once, as one click does.
                .on_click(move |e: &gpui::ClickEvent, _, cx| {
                    if e.click_count() > 1 {
                        return;
                    }
                    fold.update(cx, |this, cx| {
                        this.mark_motion(&format!("agent-thread-{id}"), cx);
                        if !this.toggled_agent.remove(&id) {
                            this.toggled_agent.insert(id);
                        }
                        this.refresh_rows(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .into_any_element()
        };
        let change = Change::Agent(id);
        let edit_box = self.edit_box(change, editing.clone(), cx);
        let being_edited = edit_box.is_some();
        // Its words under its name, past the face, as every note's (Design round 70 C1).
        let words = match edit_box {
            Some(edit_box) => edit_box.into_any_element(),
            // A draft's words alone: You and when are on its head's line, beside the agent's face (the owner,
            // 2026-11-27).
            None => markdown::body(
                &comment.body,
                self.settings.rich_comments,
                format!("md-agent-{id}"),
                None,
                Some(selecting.clone()),
                cx,
            ),
        };
        // In the Inbox your note under your face, the head being its place (Design round 90, A5). The agent's own:
        // its words under its name, yours answering them once you wrote some or while you write.
        let theirs = opening.as_ref().map(|(said, at)| {
            let said = markdown::body(
                said,
                self.settings.rich_comments,
                format!("md-agent-{id}-own"),
                None,
                Some(selecting.clone()),
                cx,
            );
            (said.into_any_element(), *at)
        });
        let yours = begun.is_none() || being_edited || !comment.body.trim().is_empty();
        let body = match (answer, theirs) {
            (true, None) => discussion::your_message(words),
            // A little room under the head (the owner, 2026-12-22).
            (false, None) => div()
                .pt(px(4.))
                .pb(px(4.))
                .pl(px(30.))
                .text_color(theme::body())
                .child(words),
            (true, Some((said, at))) => div()
                .flex()
                .flex_col()
                .child(discussion::agent_message(
                    begun.as_deref().unwrap_or("Agent"),
                    super::format::short_ago(at),
                    said,
                ))
                .when(yours, |d| d.child(discussion::your_message(words))),
            (false, Some((said, _))) => div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .pt(px(4.))
                        .pb(px(4.))
                        .pl(px(30.))
                        .text_color(theme::body())
                        .child(said),
                )
                .when(yours, |d| d.child(discussion::your_message(words))),
        };
        // The last question is answered under it while the comment is open; an earlier one, or
        // the last once it is done, shows its form as it was answered.
        let last = comment.replies.len().saturating_sub(1);
        let asking_now = comment.open();
        // The agent's name, as the tag over your words says it; a chat gone, by its title.
        let agent_name = self
            .agent_name_of(comment, cx)
            .or_else(|| {
                let sent = comment.sent.as_ref()?;
                sent.title.split(" \u{b7} ").next().map(str::to_owned)
            })
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Agent".to_owned());
        let replies = (comment.replies.iter().enumerate())
            .filter(|(ix, _)| begun.is_none() || *ix > 0)
            .map(|(ix, reply)| {
                let asked = reply.form.as_ref().filter(|_| ix != last || !asking_now);
                let answered = asked.and_then(|_| match ix == last {
                    true => comment.answer.as_ref().or(reply.answered.as_ref()),
                    false => reply.answered.as_ref(),
                });
                let record = asked.map(|form| artoo_agents_api::view::record(form, answered, cx));
                // Your pick under it, your own note (Design round 70, C2).
                let yours = answered
                    .map(|a| a.said(asked))
                    .filter(|said| !said.is_empty())
                    .map(|said| discussion::your_message(div().child(said).into_any_element()));
                div()
                    .flex()
                    .flex_col()
                    // The agent's answer: its bar, no face (the owner, 2026-11-26).
                    .child(discussion::agent_message(
                        &agent_name,
                        super::format::short_ago(reply.at),
                        markdown::body(
                            &reply.body,
                            self.settings.rich_comments,
                            format!("md-agent-{id}-{ix}"),
                            None,
                            Some(selecting.clone()),
                            cx,
                        ),
                    ))
                    .children(record)
                    .children(yours)
            });
        // The agent asked with a form: answered here, the pick going to the drafts (#10 C).
        let form = self.agent_form(comment, asking.clone(), cx);
        let answering = self.compose.as_ref().is_some_and(
            |c| matches!(c.target, Target::Answer(i) | Target::AnswerValue(i) if i == id),
        );
        let answer_box = answering
            .then(|| self.reply_editor(asking, cx))
            .flatten()
            .map(|editor| div().ml(px(30.)).mt(px(4.)).mb(px(2.)).child(editor));
        let on_thread = comment.thread.is_some().then(|| {
            div()
                .mx(px(12.))
                .mb(px(6.))
                .text_size(px(11.))
                .text_color(theme::faint())
                .child("🔒 On a discussion")
        });
        // Under a draft, a line to add to it (Design round 70 C1, `.reply`): a click opens its words to edit. Under an
        // agent's own comment, a line to reply: a click makes it your draft and opens it.
        let replying = begun.is_some() && comment.state == State::Addressed;
        let adds = (draft || replying) && !answer && !being_edited;
        let words_to_add = match begun.is_some() && comment.body.trim().is_empty() {
            true => "Reply\u{2026}",
            false => "Add to it\u{2026}",
        };
        let add_to = adds.then(|| {
            let start = editing.clone();
            div()
                .id(("agent-add-to", id))
                // A little room between the words and the line over it (the owner, 2026-12-22).
                .mt(px(6.))
                .h(px(41.))
                .pl(px(14.))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_t_1()
                .border_color(theme::island_border())
                .cursor_text()
                .child(discussion::avatar(&self.me, true, 18.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme::faint())
                        .child(words_to_add),
                )
                .on_click(move |_, _, cx| {
                    start
                        .update(cx, |this, cx| {
                            if replying {
                                this.agents.set_state(id, State::Draft, cx);
                            }
                            this.start_edit(change, cx)
                        })
                        .ok();
                })
        });
        // In the Inbox, the card ends as a merge request's does: your face and a line to reply on, R its key; a question
        // asked has its own field.
        let reply_line = (answer && form.is_none() && answer_box.is_none()).then(|| {
            let start = editing.clone();
            div()
                .id(("agent-reply", id))
                .mt(px(8.))
                .pl(px(14.))
                .pr(px(8.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_t_1()
                .border_color(theme::island_border())
                .cursor_text()
                .child(discussion::avatar(&self.me, true, 18.))
                .child(
                    div()
                        .flex_1()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .text_size(px(13.))
                        .text_color(theme::faint())
                        .child(format!("Reply to {agent_name}\u{2026}")),
                )
                .child(artoo_ui_kit::keys::caps("R", artoo_ui_kit::keys::On::Plain))
                .on_click(move |_, _, cx| {
                    start.update(cx, |this, cx| this.start_answer(id, cx)).ok();
                })
        });
        let ends = adds || reply_line.is_some();
        let notes = div()
            .flex()
            .flex_col()
            // Each part keeps its own 14 from the edge: what folds is cut at its own box, and the rule over the line to
            // add runs across the card.
            .child(div().px(px(14.)).children(on_thread).child(body))
            .children(add_to)
            .child(
                div()
                    .px(px(14.))
                    .flex()
                    .flex_col()
                    .children(replies)
                    .children(form)
                    .children(answer_box),
            )
            .children(reply_line)
            // Where the thread ends with a note or a form; a line to add or reply on ends it itself.
            .when(!ends, |s| s.pb(px(8.)));
        div()
            .w_full()
            .pl(px(indent))
            // Beside its line in the diff, room round it; in the Inbox, none: it stands on the pane's edge, as a merge
            // request's thread does.
            .when(!answer, |d| d.pr(px(12.)).pt(px(10.)).pb(px(12.)))
            // Its right click: the comment's menu (Edit, copy, Stop listening, Archive, Delete).
            .on_mouse_down(
                gpui::MouseButton::Right,
                move |e: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    menu.update(cx, |this, cx| {
                        this.agent_comment_menu(id, e.position, answer, cx)
                    })
                    .ok();
                },
            )
            .child(
                // No line at its left (Design round 70 C2): the faces say whose each note is. In the Inbox a card
                // with its edge all round, as Design's thread (round 90, A5).
                // Its edge all round, as Design's thread (round 70 C1; in the Inbox round 90 A5, as wide as there is).
                discussion::frame(Source::Agent, false)
                    .border_1()
                    .border_color(theme::island_border())
                    .rounded(px(8.))
                    .px(px(0.))
                    .when(!open, |d| d.pb(px(12.)))
                    // Where `Open in Changes` took the reviewer: lit for a moment (#220).
                    .when(self.lit == Some(id), |d| {
                        let accent = theme::accent();
                        d.border_2()
                            .border_color(accent)
                            .shadow(vec![gpui::BoxShadow {
                                color: gpui::Rgba { a: 0.45, ..accent }.into(),
                                offset: gpui::point(px(0.), px(0.)),
                                blur_radius: px(16.),
                                spread_radius: px(2.),
                                inset: false,
                            }])
                    })
                    .child(head)
                    // Its notes open and fold in size and alpha (#110).
                    .children(self.folding(
                        format!("agent-thread-body-{id}"),
                        &format!("agent-thread-{id}"),
                        open,
                        notes,
                    )),
            )
            .into_any_element()
    }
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
