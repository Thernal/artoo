//! The Inbox, a place of the menu (#49), as Design L4 draws it (STYLE.md: "notifications listed,
//! the selected one previewed and answerable"): the notifications on the left under Today and
//! Earlier; on the right the selected one's request, the code its discussion is on (the lines
//! around it as the request changed them), the whole discussion, and a reply written there —
//! Reply ⌘↵, Resolve. A notice with no discussion (a mention in the request's description, say)
//! is answered with a comment on the request; a review request is only opened. j k move, ↵ opens
//! the request, e is done with it, r replies. Per project: the open repository's notices, and
//! among them what your agents answered on your notes (#116): a question, or "done".

use super::composer::Target;
use super::{Workspace, px};
use artoo_agents_api::view::{
    About, AnswerEvent, AnswerLook, From, OnAnswer, answer_preview, answer_row,
};
pub(super) use artoo_requests_api::InboxRow;
use artoo_requests_api::{InboxEvent, OnInbox, RowLook};
use artoo_ui_kit::markdown::Selecting;
use artoo_ui_kit::menu::Lead;
use artoo_ui_kit::theme;
use artoo_ui_kit::toast::Words;
use gpui::{AnyElement, App, Context, Pixels, Point, WeakEntity, div, prelude::*};
use std::rc::Rc;

impl Workspace {
    /// What the Inbox lists under its filter, newest first (`Requests::inbox_rows`).
    pub(super) fn inbox_rows(&self, cx: &App) -> Vec<InboxRow> {
        let answers = self.agents.inbox_answers(cx);
        self.requests_api()
            .map(|r| r.inbox_rows(&answers, &self.bfilter, cx))
            .unwrap_or_default()
    }

    /// Your notes an agent answered that wait for you: it asked something (your answer, once
    /// given, waits to be sent from here), or it says it is done. With when it last wrote, and
    /// the key that is read once looked at (a new answer is new again).
    /// The Inbox's count: notices not read, and agents' answers not looked at.
    pub(super) fn inbox_unread(&self, cx: &App) -> usize {
        let answers = self.agents.inbox_answers(cx);
        self.requests_api()
            .map_or(0, |r| r.unread_with(&answers, cx))
    }

    /// The Inbox's selected row (`Requests::inbox_current`).
    pub(super) fn inbox_current(&self, cx: &App) -> Option<InboxRow> {
        let answers = self.agents.inbox_answers(cx);
        self.requests_api()?.inbox_current(&answers, cx)
    }

    /// What the Inbox's composer writes to: a request, and its discussion; it set.
    pub(super) fn inbox_reply(&self, cx: &App) -> Option<(u64, Option<String>)> {
        self.requests_api()?.inbox_reply(cx)
    }

    pub(super) fn set_inbox_reply(&self, reply: Option<(u64, Option<String>)>, cx: &mut App) {
        if let Some(requests) = self.requests_api() {
            requests.set_inbox_reply(reply, cx);
        }
    }

    /// Your answer to agent's question `id` was written in the Inbox: it goes to its chat now,
    /// and the next row is selected (Design D: "Answer, next").
    pub(super) fn inbox_answered(&mut self, id: u64, cx: &mut Context<Self>) {
        let rows = self.inbox_rows(cx);
        let at = rows.iter().position(|r| *r == InboxRow::Agent(id));
        self.send_agent(vec![id], cx);
        let rows = self.inbox_rows(cx);
        if let Some(&next) = at.and_then(|a| rows.get(a).or(rows.last())) {
            self.inbox_select(next, cx);
        }
    }

    /// An agent's comment's menu: the ⋯ in its answer's head in the Inbox (`inbox`), its right click in the diff and
    /// the Agents window. Mark unread (the Inbox's); Edit a draft; its words, the agent's answer and its place copied;
    /// Stop listening to its chat, Archive, Delete (with Undo). Opening it is its click, so no row here does that.
    pub(super) fn agent_comment_menu(
        &mut self,
        id: u64,
        at: Point<Pixels>,
        inbox: bool,
        cx: &mut Context<Self>,
    ) {
        use super::menu::{Act, Entry};
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let glyph = |name| Lead::Icon(name, theme::muted());
        let mut first = Vec::new();
        if inbox {
            let key = format!("agent:{}:{}", c.id, c.replies.len());
            first.push(
                Entry::new(
                    "Mark unread",
                    Act::new(move |this, _, cx| this.mark_unread(key.clone(), cx)),
                )
                .lead(glyph("eye")),
            );
        }
        if c.state == crate::comment::State::Draft {
            first.push(
                Entry::new(
                    "Edit",
                    Act::new(move |this, _, cx| {
                        this.start_edit(super::composer::Change::Agent(id), cx)
                    }),
                )
                .lead(glyph("pencil")),
            );
        }
        let mut copy = vec![
            Entry::new(
                "Copy text",
                Act::copy_said(c.body.clone(), "Comment".into()),
            )
            .lead(glyph("copy")),
        ];
        if let Some(said) = c.replies.last().map(|r| r.body.clone()) {
            let what = if inbox {
                "Copy question"
            } else {
                "Copy answer"
            };
            copy.push(
                Entry::new(what, Act::copy_said(said, "The agent's words".into()))
                    .lead(glyph("bot")),
            );
        }
        let place = c.reads();
        copy.push(
            Entry::new(
                format!("Copy {place}"),
                Act::copy_said(place.clone(), place),
            )
            .lead(glyph("file")),
        );
        let mut put = Vec::new();
        let listening = c
            .sent
            .as_ref()
            .map(|s| s.session.clone())
            .filter(|s| self.agents.listening(cx).contains(s));
        if let Some(session) = listening {
            put.push(
                Entry::new(
                    "Stop listening",
                    Act::new(move |this, _, cx| {
                        this.agents.stop_listening(&session, cx);
                        this.refresh_chats(cx);
                        this.toast_info("Stopped listening to the chat".into(), cx);
                    }),
                )
                .lead(glyph("circle-slash")),
            );
        }
        // Where it was written, and its file.
        let mut open = vec![
            Entry::new(
                "Open where it was written",
                Act::new(move |this, _, cx| {
                    this.inbox = false;
                    this.go_to_comment(id, cx)
                }),
            )
            .lead(glyph("code")),
        ];
        if !c.old && c.on.is_none() && !c.path.is_empty() && !c.is_folder() {
            let (path, line) = (c.path.clone(), c.line);
            open.push(
                Entry::new(
                    "Open the file in Code",
                    Act::new(move |this, _, cx| {
                        this.inbox = false;
                        this.open_cited(path.clone(), line, cx)
                    }),
                )
                .lead(glyph("file")),
            );
        }
        let archived = c.archived;
        if c.state != crate::comment::State::Draft {
            put.push(
                Entry::new(
                    if archived { "Unarchive" } else { "Archive" },
                    Act::new(move |this, _, cx| {
                        if inbox {
                            this.inbox_step(true, cx);
                        }
                        this.agents.archive(id, !archived, cx);
                        this.refresh_rows(cx);
                    }),
                )
                .lead(glyph("archive")),
            );
        }
        put.push(
            Entry::new(
                "Delete",
                Act::new(move |this, _, cx| {
                    if inbox {
                        this.inbox_step(true, cx);
                    }
                    this.delete_draft(id, cx);
                }),
            )
            .danger(),
        );
        let groups = [first, open, copy, put]
            .into_iter()
            .filter(|g| !g.is_empty())
            .collect();
        let at = if inbox {
            Point::new(at.x, at.y + px(18.))
        } else {
            at
        };
        self.open_menu(at, groups, cx);
    }

    /// The ⋯ in a notice's head (Design: "More: Unsubscribe, Mark unread"): Mark unread, the comment's link copied,
    /// then the request's link and number copied.
    pub(super) fn notice_menu(&mut self, ix: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let Some(requests) = self.requests_api() else {
            return;
        };
        let glyph = |name| Lead::Icon(name, theme::muted());
        let mut first = Vec::new();
        if let Some(key) = requests.notice_key(ix, cx) {
            first.push(
                Entry::new(
                    "Mark unread",
                    Act::new(move |this, _, cx| this.mark_unread(key.clone(), cx)),
                )
                .lead(glyph("eye")),
            );
        }
        if let Some(url) = requests.notice_link(ix, cx) {
            first.push(
                Entry::new(
                    "Copy link to comment",
                    Act::copy_said(url, "Link to the comment".into()),
                )
                .lead(glyph("link")),
            );
        }
        let mut groups = vec![first];
        let linked = (requests.notice_request(ix, cx))
            .and_then(|iid| self.request_url(iid, cx))
            .and_then(|url| self.linked(&url, cx));
        if let Some(linked) = linked {
            // Its Open rows left out: Open request is the head's button.
            groups.extend(self.link_groups(&linked, cx).into_iter().skip(1));
        }
        groups.retain(|g| !g.is_empty());
        self.open_menu(Point::new(at.x, at.y + px(18.)), groups, cx);
    }

    /// A comment of a notice's discussion right-clicked in the Inbox: Reply; its link and words copied, it on the host.
    fn inbox_note_menu(&mut self, ix: usize, note: u64, at: Point<Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let Some((body, link)) = self
            .requests_api()
            .and_then(|r| r.notice_note(ix, note, cx))
        else {
            return;
        };
        let glyph = |name| Lead::Icon(name, theme::muted());
        let reply = vec![
            Entry::new(
                "Reply",
                Act::new(move |this, _, cx| this.reply_in_inbox(cx)),
            )
            .lead(glyph("message")),
        ];
        let open = vec![
            Entry::new(
                "Open in the merge request",
                Act::new(move |this, _, cx| {
                    this.inbox = false;
                    this.open_notice(ix, cx)
                }),
            )
            .lead(glyph("code")),
        ];
        let mut copy = Vec::new();
        if let Some(link) = &link {
            copy.push(
                Entry::new(
                    "Copy link to comment",
                    Act::copy_said(link.clone(), "Link to the comment".into()),
                )
                .lead(glyph("link")),
            );
        }
        copy.push(
            Entry::new("Copy text", Act::copy_said(body, "Comment".into())).lead(glyph("copy")),
        );
        if let Some(link) = link {
            let host = if self.on_github() { "GitHub" } else { "GitLab" };
            copy.push(
                Entry::new(format!("Open in {host}"), Act::open_url(link)).lead(glyph("external")),
            );
        }
        self.open_menu(at, vec![reply, open, copy], cx);
    }

    /// Row `key` (a notice's, an answer's) not read again; the next row selected, as a mail app does, so looking at
    /// it does not read it at once.
    fn mark_unread(&mut self, key: String, cx: &mut Context<Self>) {
        self.inbox_step(true, cx);
        if let Some(requests) = self.requests_api() {
            requests.mark_unread(key, cx);
        }
        cx.notify();
    }

    /// j k in the Inbox: the next or previous listed notice.
    pub(super) fn inbox_step(&mut self, down: bool, cx: &mut Context<Self>) {
        let answers = self.agents.inbox_answers(cx);
        let next = self
            .requests_api()
            .and_then(|r| r.inbox_step(&answers, &self.bfilter, down, cx));
        if let Some(next) = next {
            self.inbox_select(next, cx);
        }
    }

    /// Row `row` is about to go: the selection on to the one below it, or above it when it is the last.
    fn inbox_leave(&mut self, row: InboxRow, cx: &mut Context<Self>) {
        let rows = self.inbox_rows(cx);
        let next = row_beside(&rows, row);
        if let Some(next) = next {
            self.inbox_select(next, cx);
        }
    }

    pub(super) fn inbox_select(&mut self, row: InboxRow, cx: &mut Context<Self>) {
        if Some(row) != self.inbox_current(cx) {
            self.drop_inbox_reply();
        }
        let Some(requests) = self.requests_api() else {
            return;
        };
        // One row selected: the ones picked with it let go, as a plain click or step does in any list.
        if !requests.inbox_picks(cx).is_empty() {
            requests.set_inbox_picks(Default::default(), cx);
        }
        requests.inbox_pick(Some(row), cx);
        match row {
            // The code its discussion is on, read once; looked at, it is read, as an answer and a part's row are
            // (the owner, 2026-12-03: one opened in the Inbox kept its dot).
            InboxRow::Notice(ix) => {
                requests.read_excerpt(cx);
                requests.open_notice(ix, cx);
            }
            InboxRow::Agent(id) => {
                // Looked at: read, until the agent writes again.
                if let Some(a) = (self.agents.inbox_answers(cx).into_iter()).find(|a| a.id == id) {
                    requests.mark_read(a.key, cx);
                }
            }
            // A part's row is read as the requests pick it (#196).
            InboxRow::Part(_) => {}
        }
        cx.notify();
    }

    /// A plugin's row `id` done (E): the selection on to the next, the row kept done for the whole app so no read of its
    /// plugin lists it again and the Inbox's Done does, Undo in the toast (#263); done at its source too where its part
    /// says how. Another project's (All projects) is done in its own tab, and said here.
    pub(super) fn done_part(&mut self, id: u64, cx: &mut Context<Self>) {
        self.inbox_leave(InboxRow::Part(id), cx);
        if self.inbox_part(id, cx).is_none()
            && let Some((tab, key)) = self.elsewhere_row(id, cx)
        {
            return self.done_row_of(tab, key, cx);
        }
        let done = self.part_done(id, cx);
        self.toast_done(done, cx);
    }

    /// Part row `id` done here: kept done, its part told; what the toast says.
    fn part_done(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) -> Option<artoo_requests_api::Dismissed> {
        let (lister, row) = self.inbox_part(id, cx)?;
        if let Some(done) = lister.done {
            done(&row.key, cx);
        }
        self.requests_api()?
            .dismiss_part(row.key, row.says, row.about, cx)
    }

    /// An agent's answer `id` done (E), as any notice is (the owner, 2026-12-23): the selection on to the next, the
    /// comment archived — off the Inbox, its line and the Agents window; a "done" resolved first —, kept under the
    /// Inbox's Done, Undo in the toast. Its agent's next answer lists it again.
    pub(super) fn done_agent_row(&mut self, id: u64, cx: &mut Context<Self>) {
        self.inbox_leave(InboxRow::Agent(id), cx);
        let done = self.agent_done(id, cx);
        self.toast_done(done, cx);
    }

    /// Agent's answer `id` done here; what the toast says.
    fn agent_done(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) -> Option<artoo_requests_api::Dismissed> {
        use crate::comment::State;
        let c = self.comments(cx).iter().find(|c| c.id == id).cloned()?;
        let addressed = c.state == State::Addressed;
        if addressed {
            self.resolve_agent_comment(id, cx);
        }
        self.agents.archive(id, true, cx);
        self.refresh_rows(cx);
        // Under Done as a part's row is: what happened, where and what was said.
        let said = c.body.lines().next().unwrap_or_default().trim();
        let about = format!("{} {said}", c.reads()).trim().to_owned();
        let says = format!(
            "{} {}",
            self.agent_of(&c, cx).agent,
            artoo_agents_api::comment::verb(&c)
        );
        let kept = self
            .requests_api()
            .and_then(|r| r.dismiss_part(self.agent_done_key(id), says, about.clone(), cx));
        let agents = self.agents.clone();
        let undo: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
            if let Some(kept) = &kept {
                (kept.undo)(cx);
            }
            if addressed {
                agents.set_state(id, State::Addressed, cx);
            }
            agents.archive(id, false, cx);
        });
        Some(artoo_requests_api::Dismissed {
            about: c.reads(),
            undo,
        })
    }

    /// The key an agent's answer done here is kept under Done by: its project's, as comments are numbered in each.
    fn agent_done_key(&self, id: u64) -> String {
        let root = (self.root.as_ref()).map_or(String::new(), |r| r.display().to_string());
        format!("agent:{root}:{id}")
    }

    /// The row whose own key in tab `tab` is `key` (All projects) done there — its selection left as it is —, its toast
    /// here.
    fn done_row_of(&mut self, tab: u64, key: String, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.as_ref().and_then(gpui::WeakEntity::upgrade) else {
            return;
        };
        let here = cx.entity().downgrade();
        cx.defer(move |cx| {
            let Some(ws) = shell.read(cx).tab_by_id(tab) else {
                return;
            };
            let done = ws.update(cx, |ws, cx| {
                let answers = ws.agents.inbox_answers(cx);
                match ws.requests_api()?.inbox_row_of(&key, &answers, cx)? {
                    InboxRow::Notice(ix) => ws.requests_api()?.dismiss_notice(ix, cx),
                    InboxRow::Part(id) => ws.part_done(id, cx),
                    InboxRow::Agent(id) => ws.agent_done(id, cx),
                }
            });
            here.update(cx, |this, cx| this.toast_done(done, cx)).ok();
        });
    }

    /// "Done", with Undo, for a row done (E); the list drawn again.
    pub(super) fn toast_done(
        &mut self,
        done: Option<artoo_requests_api::Dismissed>,
        cx: &mut Context<Self>,
    ) {
        if let Some(done) = done {
            let words = Words::new("Done").about(done.about);
            self.toasts
                .update(cx, |t, cx| t.show_with(words, "Undo", done.undo, cx));
        }
        cx.notify();
    }

    /// A part's row `id` (a plugin's, #196), with what lists it, while it is listed.
    pub(super) fn inbox_part(
        &self,
        id: u64,
        cx: &App,
    ) -> Option<(
        artoo_shell_api::notices::Lister,
        artoo_shell_api::notices::Listed,
    )> {
        artoo_shell_api::notices::Listers::of(&self.services).find(id, cx)
    }

    /// A part's row opened: its part shows what it is about; one of another project's (All projects) opens that
    /// project's tab on the row.
    fn open_inbox_part(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some((lister, row)) = self.inbox_part(id, cx) {
            self.inbox = false;
            (lister.open)(&row.key, cx);
        } else if let Some((tab, key)) = self.elsewhere_row(id, cx) {
            self.go_to_row_of(tab, key, cx);
        } else if let Some(note) = (self.comments(cx).iter())
            .map(|c| c.id)
            .find(|&c| artoo_shell_api::notices::row_id(&self.agent_done_key(c)) == id)
        {
            // An agent's answer under Done: the note it answered, as ↵ on its row opens it.
            self.go_to_comment(note, cx);
        }
    }

    /// The other project's row `id` (All projects): its tab and its own key there.
    fn elsewhere_row(&self, id: u64, cx: &App) -> Option<(u64, String)> {
        let rows = artoo_shell_api::notices::Elsewhere::of(&self.services)?;
        (rows.0)(cx)
            .into_iter()
            .filter(|r| artoo_shell_api::notices::row_id(&r.key) == id)
            .find_map(|r| {
                let (tab, own) = artoo_shell_api::notices::of_elsewhere(&r.key)?;
                Some((tab, own.to_owned()))
            })
    }

    /// Tab `tab`'s Inbox, with the row whose key there is `key` selected.
    fn go_to_row_of(&mut self, tab: u64, key: String, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.as_ref().and_then(gpui::WeakEntity::upgrade) else {
            return;
        };
        let window = self.window;
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    shell.update(cx, |s, cx| {
                        let Some(ws) = s.tab_by_id(tab) else {
                            return;
                        };
                        if let Some(ix) = s.tab_ix(ws.entity_id()) {
                            s.select(ix, window, cx);
                        }
                        ws.update(cx, |ws, cx| ws.show_inbox_row(&key, cx));
                    });
                })
                .ok();
        });
    }

    /// Tells the requests whether the Inbox is on screen: while it is, a new notice waits to be shown; once left, it
    /// lands (round 41).
    pub(super) fn watch_inbox(&mut self, cx: &mut Context<Self>) {
        let on = self.nav.space == super::spaces::INBOX && !self.settings_open;
        if let Some(requests) = self.requests_api() {
            requests.watch_inbox(on, cx);
        }
    }

    /// The Inbox, with the row whose key is `key` selected (another project's tab asks it, All projects).
    fn show_inbox_row(&mut self, key: &str, cx: &mut Context<Self>) {
        self.go_space(super::spaces::INBOX, cx);
        let answers = self.agents.inbox_answers(cx);
        let row = self
            .requests_api()
            .and_then(|r| r.inbox_row_of(key, &answers, cx));
        if let Some(row) = row {
            self.inbox_select(row, cx);
        }
    }

    /// An empty reply goes when another notice is chosen; one with text stays until sent or
    /// cancelled.
    fn drop_inbox_reply(&mut self) {
        if self.compose.as_ref().is_some_and(|c| {
            matches!(c.target, Target::InboxReply | Target::Answer(_))
                && c.edit.text().trim().is_empty()
        }) {
            self.compose = None;
        }
    }

    /// ↵ in the Inbox: the notice's request, or the line of the note the agent answered.
    pub(super) fn inbox_open(&mut self, cx: &mut Context<Self>) {
        match self.inbox_current(cx) {
            Some(InboxRow::Agent(id)) => self.go_to_comment(id, cx),
            Some(InboxRow::Notice(ix)) => self.open_notice(ix, cx),
            Some(InboxRow::Part(id)) => self.open_inbox_part(id, cx),
            None => {}
        }
    }

    /// Snooze's menu for the row selected (Design round 73 B1): later today, tomorrow, next week, each with when.
    pub(super) fn snooze_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        let entries = (requests.snooze_choices().into_iter())
            .map(|(words, until)| {
                // Its time, without the day its words already say: Later today 12:30, Tomorrow 09:00.
                let when = ahead(until);
                let when = (when
                    .strip_prefix("Today ")
                    .or(when.strip_prefix("Tomorrow ")))
                .map_or_else(|| when.clone(), str::to_owned);
                super::menu::Entry::new(
                    words,
                    super::menu::Act::new(move |this, _, cx| this.snooze_current(until, cx)),
                )
                .detail(when)
            })
            .collect();
        // Under the clock clicked, not over the head's buttons.
        self.open_menu(Point::new(at.x, at.y + px(18.)), vec![entries], cx);
    }

    /// The rows H and the picked ones' buttons act on: those picked, else the one selected.
    fn inbox_acted(&self, cx: &App) -> Vec<InboxRow> {
        let picks = self
            .requests_api()
            .map(|r| r.inbox_picks(cx).set().to_vec());
        match picks.filter(|p| !p.is_empty()) {
            Some(picks) => picks,
            None => self.inbox_current(cx).into_iter().collect(),
        }
    }

    /// The row selected, or every one picked, snoozed until `until`: the next one selected, a toast to undo it.
    fn snooze_current(&mut self, until: i64, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        let answers = self.agents.inbox_answers(cx);
        let mut snoozed: Vec<_> = (self.inbox_acted(cx).into_iter())
            .filter_map(|row| requests.snooze_row(row, &answers, until, cx))
            .collect();
        requests.set_inbox_picks(Default::default(), cx);
        let Some(one) = snoozed.pop() else {
            return;
        };
        let snoozed = match snoozed.len() {
            0 => one,
            n => artoo_requests_api::Dismissed {
                about: format!("{} notifications", n + 1),
                undo: Rc::new(move |cx| {
                    (one.undo)(cx);
                    snoozed.iter().for_each(|s| (s.undo)(cx));
                }),
            },
        };
        // The first row left selected, as after Done.
        if let Some(&first) = self.inbox_rows(cx).first() {
            self.inbox_select(first, cx);
        }
        let words = Words::new(format!("Snoozed till {}", ahead(until))).about(snoozed.about);
        self.toasts
            .update(cx, |t, cx| t.show_with(words, "Undo", snoozed.undo, cx));
        cx.notify();
    }

    /// Row `row` clicked with shift or ⌘: picked along with others (`artoo_ui_kit::picks`), from the row selected when
    /// none were; nothing opens or is read.
    fn inbox_pick_more(
        &mut self,
        row: InboxRow,
        how: artoo_ui_kit::picks::Click,
        cx: &mut Context<Self>,
    ) {
        let rows = self.inbox_rows(cx);
        let current = self.inbox_current(cx);
        let Some(requests) = self.requests_api() else {
            return;
        };
        let mut picks = requests.inbox_picks(cx);
        if picks.is_empty()
            && let Some(c) = current.filter(|c| rows.contains(c))
        {
            picks.only(c);
        }
        picks.click(&rows, row, how);
        requests.set_inbox_picks(picks, cx);
        self.drop_inbox_reply();
        cx.notify();
    }

    /// ⇧↑ ⇧↓ (⇧K ⇧J) in the Inbox: the run of rows picked grows or shrinks by one, from the row selected.
    pub(super) fn inbox_extend(&mut self, down: bool, cx: &mut Context<Self>) {
        let rows = self.inbox_rows(cx);
        let current = self.inbox_current(cx);
        let Some(requests) = self.requests_api() else {
            return;
        };
        let mut picks = requests.inbox_picks(cx);
        if picks.step(&rows, current.as_ref(), down).is_some() {
            requests.set_inbox_picks(picks, cx);
            self.drop_inbox_reply();
        }
        cx.notify();
    }

    /// ⌘A in the Inbox: every row listed picked.
    pub(super) fn inbox_pick_all(&mut self, cx: &mut Context<Self>) {
        let rows = self.inbox_rows(cx);
        if let Some(requests) = self.requests_api() {
            let mut picks = requests.inbox_picks(cx);
            picks.all(&rows);
            requests.set_inbox_picks(picks, cx);
        }
        self.drop_inbox_reply();
        cx.notify();
    }

    /// esc with rows picked in the Inbox: they let go, the row selected stays. Whether there were any.
    pub(super) fn inbox_let_go(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(requests) = self.requests_api() else {
            return false;
        };
        if requests.inbox_picks(cx).is_empty() {
            return false;
        }
        requests.set_inbox_picks(Default::default(), cx);
        cx.notify();
        true
    }

    /// e with several rows picked: all of them done at once, one toast saying how many, its Undo bringing them all
    /// back.
    fn inbox_done_picked(&mut self, rows: Vec<InboxRow>, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.set_inbox_picks(Default::default(), cx);
        }
        // A notice is taken out of the list by its place: the last first, so the others' stay.
        let mut notices: Vec<usize> = (rows.iter())
            .filter_map(|r| match r {
                InboxRow::Notice(ix) => Some(*ix),
                _ => None,
            })
            .collect();
        notices.sort_unstable_by(|a, b| b.cmp(a));
        let mut done: Vec<artoo_requests_api::Dismissed> = Vec::new();
        for ix in notices {
            done.extend(self.requests_api().and_then(|r| r.dismiss_notice(ix, cx)));
        }
        for row in &rows {
            match *row {
                InboxRow::Agent(id) => done.extend(self.agent_done(id, cx)),
                InboxRow::Part(id) if self.inbox_part(id, cx).is_some() => {
                    done.extend(self.part_done(id, cx))
                }
                // Another project's (All projects), done in its own tab.
                InboxRow::Part(id) => {
                    if let Some((tab, key)) = self.elsewhere_row(id, cx) {
                        self.done_row_of(tab, key, cx);
                    }
                }
                InboxRow::Notice(_) => {}
            }
        }
        // The first row left selected, as after one done.
        if let Some(&first) = self.inbox_rows(cx).first() {
            self.inbox_select(first, cx);
        }
        match done.len() {
            0 => cx.notify(),
            1 => self.toast_done(done.pop(), cx),
            n => {
                let undos: Vec<_> = done.into_iter().map(|d| d.undo).collect();
                let undo: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
                    for u in undos.iter().rev() {
                        u(cx);
                    }
                });
                self.toast_done(
                    Some(artoo_requests_api::Dismissed {
                        about: format!("{n} notifications"),
                        undo,
                    }),
                    cx,
                );
            }
        }
    }

    /// e in the Inbox: done with the selected row, whatever it is — a request's notice, a part's row, an agent's answer
    /// alike (the owner, 2026-12-23) —: gone from the list at once, kept under Done, Undo in the toast. With several
    /// picked, all of them.
    pub(super) fn inbox_done(&mut self, cx: &mut Context<Self>) {
        let picks = self.requests_api().map(|r| r.inbox_picks(cx));
        if let Some(picks) = picks.filter(|p| !p.is_empty()) {
            return self.inbox_done_picked(picks.set().to_vec(), cx);
        }
        match self.inbox_current(cx) {
            Some(InboxRow::Agent(id)) => self.done_agent_row(id, cx),
            Some(InboxRow::Notice(ix)) => self.dismiss_notice(ix, cx),
            Some(InboxRow::Part(id)) => self.done_part(id, cx),
            None => {}
        }
    }

    /// r in the Inbox: the composer under the selected notice. A review request has nothing to
    /// answer.
    pub(super) fn reply_in_inbox(&mut self, cx: &mut Context<Self>) {
        // An agent's question: your answer, in its thread; a part's row has nothing to reply to.
        match self.inbox_current(cx) {
            Some(InboxRow::Agent(id)) => {
                return self.start_answer(id, super::agent_comments::Shown::Inbox, cx);
            }
            Some(InboxRow::Part(_)) => return,
            _ => {}
        }
        let Some((iid, discussion, spot)) = self.requests_api().and_then(|r| r.inbox_reply_to(cx))
        else {
            return;
        };
        self.start_inbox_reply(iid, discussion, spot, cx);
    }

    /// Resolves (or opens again) discussion `id` of request `iid` from the Inbox: at once, faded
    /// until the host answers (#139).
    fn inbox_resolve(&mut self, iid: u64, id: String, resolved: bool, cx: &mut Context<Self>) {
        let change = artoo_requests_api::Change::Resolve {
            thread: id,
            resolved,
        };
        self.send_change(iid, change, Self::say_refused, cx);
    }

    /// The first row listed selected, when the one selected is no longer listed (a filter changed, #197).
    pub(super) fn inbox_refilter(&mut self, cx: &mut Context<Self>) {
        let rows = self.inbox_rows(cx);
        if self.inbox_current(cx).is_some_and(|r| rows.contains(&r)) {
            return;
        }
        if let Some(&first) = rows.first() {
            self.inbox_select(first, cx);
        }
    }

    /// A click in the Inbox (`InboxHost::act`).
    pub(super) fn inbox_act(&mut self, event: InboxEvent, cx: &mut Context<Self>) {
        match event {
            InboxEvent::Filter(f) => {
                if let Some(requests) = self.requests_api() {
                    requests.set_inbox_filter(f, cx);
                }
                if let Some(&first) = self.inbox_rows(cx).first() {
                    self.inbox_select(first, cx);
                }
                cx.notify();
            }
            // Every row again: no kind, no source, nothing typed in Filter.
            InboxEvent::ShowAll => {
                if let Some(requests) = self.requests_api() {
                    requests.set_inbox_filter(Default::default(), cx);
                }
                self.bfilter.clear();
                if self.field == Some(super::lists::Field::Branches) {
                    self.leave_input(cx);
                }
                if let Some(&first) = self.inbox_rows(cx).first() {
                    self.inbox_select(first, cx);
                }
                cx.notify();
            }
            InboxEvent::Pick(ix) => {
                if self.compact() {
                    self.inbox = false;
                    return self.open_notice(ix, cx);
                }
                self.inbox_select(InboxRow::Notice(ix), cx)
            }
            InboxEvent::Open(ix) => {
                self.inbox = false;
                self.open_notice(ix, cx)
            }
            InboxEvent::Done(ix) => self.dismiss_notice(ix, cx),
            InboxEvent::PickPart(id) => {
                if self.compact() {
                    return self.open_inbox_part(id, cx);
                }
                self.inbox_select(InboxRow::Part(id), cx)
            }
            InboxEvent::PickMore(row, how) => self.inbox_pick_more(row, how, cx),
            InboxEvent::OpenPart(id) => self.open_inbox_part(id, cx),
            InboxEvent::DonePart(id) => self.done_part(id, cx),
            InboxEvent::Reply => self.reply_in_inbox(cx),
            InboxEvent::SendAgain { iid, note } => self.send_change(
                iid,
                artoo_requests_api::Change::Again(note),
                Self::say_refused,
                cx,
            ),
            InboxEvent::DropUnsent { iid, note } => {
                let thread = String::new();
                self.send_change(
                    iid,
                    artoo_requests_api::Change::Delete { thread, note },
                    Self::say_refused,
                    cx,
                )
            }
            InboxEvent::Resolve { iid, id, resolved } => self.inbox_resolve(iid, id, resolved, cx),
            InboxEvent::Menu { iid, at } => self.request_context(iid, at, cx),
            InboxEvent::OnWeb(iid) => self.open_request_or_browser(iid, true, cx),
            InboxEvent::OpenRequest(iid) => self.open_request_or_browser(iid, false, cx),
            InboxEvent::ReadAll => self.read_all_notices(cx),
            InboxEvent::DonePicked => self.inbox_done(cx),
            InboxEvent::ReadPicked => {
                let (rows, answers) = (self.inbox_acted(cx), self.agents.inbox_answers(cx));
                if let Some(requests) = self.requests_api() {
                    requests.read_rows(&rows, &answers, cx);
                }
                cx.notify();
            }
            InboxEvent::Retry => self.reload(cx),
            InboxEvent::Snooze(at) => self.snooze_menu(at, cx),
            InboxEvent::NoteMenu { key, note, at } => {
                if let Some(ix) = self.requests_api().and_then(|r| r.notice_by_key(&key, cx)) {
                    self.inbox_note_menu(ix, note, at, cx);
                }
            }
            InboxEvent::More(at) => match self.inbox_current(cx) {
                Some(InboxRow::Notice(ix)) => self.notice_menu(ix, at, cx),
                Some(InboxRow::Agent(id)) => self.agent_comment_menu(id, at, true, cx),
                _ => {}
            },
            InboxEvent::OpenPlace => {
                if let Some(InboxRow::Notice(ix)) = self.inbox_current(cx) {
                    self.inbox = false;
                    self.open_notice(ix, cx);
                }
            }
        }
    }

    /// The Inbox's filters, in its page bar (#71).
    pub(super) fn inbox_filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.weak_entity();
        let on: OnInbox = Rc::new(move |event, cx| {
            this.update(cx, |this, cx| this.inbox_act(event, cx)).ok();
        });
        self.requests_api()
            .map(|r| r.inbox_filters(on, self.compact(), cx))
            .unwrap_or_else(|| div().into_any_element())
    }

    /// Who an agent's answer is from: the chat's agent ("Claude"), and the chat's title.
    fn agent_of(&self, c: &crate::comment::Comment, cx: &App) -> From {
        let title = c
            .sent
            .as_ref()
            .map(|s| crate::labels::chat(&s.session).unwrap_or_else(|| s.title.clone()))
            .unwrap_or_default();
        let agent = c
            .sent
            .as_ref()
            .and_then(|s| {
                self.agents
                    .chats(cx)
                    .iter()
                    .find(|ch| ch.session == s.session)
                    .map(|ch| ch.agent.clone())
            })
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| "Agent".to_owned());
        From {
            agent,
            chat: title,
            about: self.about_of(c, cx),
        }
    }

    /// The open request note `c` was written on: the one its branch is the source of. A plugin's place names none.
    fn about_of(&self, c: &crate::comment::Comment, cx: &App) -> Option<About> {
        let branch = c.branch.as_deref().filter(|_| c.on.is_none())?;
        let list = self.requests_api()?.list(cx);
        list.into_iter()
            .find(|m| m.source == branch)
            .map(|m| About {
                number: m.iid,
                title: artoo_core::emoji::shown(&m.title),
                author: m.author,
            })
    }

    /// How the Inbox's agents' answers ask the tab.
    fn answer_on(this: WeakEntity<Self>) -> OnAnswer {
        Rc::new(move |event, cx| {
            this.update(cx, |this, cx| match event {
                AnswerEvent::Pick(id) => {
                    if this.compact() {
                        return this.go_to_comment(id, cx);
                    }
                    this.inbox_select(InboxRow::Agent(id), cx)
                }
                AnswerEvent::PickMore(id, how) => {
                    this.inbox_pick_more(InboxRow::Agent(id), how, cx)
                }
                AnswerEvent::Open(id) => this.go_to_comment(id, cx),
                AnswerEvent::Done => this.inbox_done(cx),
                AnswerEvent::Snooze(at) => this.snooze_menu(at, cx),
                AnswerEvent::More(id, at) => {
                    this.agent_comment_menu(id, Point::new(at.x, at.y + px(18.)), true, cx)
                }
            })
            .ok();
        })
    }
}

/// What the Inbox (the requests' page) asks of the tab: your notes an agent answered, drawn by the agents
/// (`artoo_agents_api::view::answer_row`), the composer, the clicks.
pub(super) struct InboxHost(pub WeakEntity<Workspace>);

impl artoo_requests_api::InboxHost for InboxHost {
    fn answer_row(&self, id: u64, look: RowLook, cx: &App) -> AnyElement {
        let Some(tab) = self.0.upgrade() else {
            return div().into_any_element();
        };
        let this = tab.read(cx);
        let Some(c) = this.comments(cx).iter().find(|c| c.id == id) else {
            return div().id(("inbox-agent", id as usize)).into_any_element();
        };
        let look = AnswerLook {
            fresh: look.fresh,
            on: look.on,
            picked: look.picked,
            wide: look.wide,
        };
        let on = Workspace::answer_on(self.0.clone());
        answer_row(c, this.agent_of(c, cx), look, &on, cx).into_any_element()
    }

    fn answer_preview(&self, id: u64, tight: bool, cx: &App) -> Option<(AnyElement, AnyElement)> {
        let this = self.0.upgrade()?.read(cx);
        let c = this.comments(cx).iter().find(|c| c.id == id)?;
        let thread = this.render_answer_thread(id, self.0.clone(), cx);
        let on = Workspace::answer_on(self.0.clone());
        Some(answer_preview(
            c,
            this.agent_of(c, cx),
            thread,
            tight,
            &on,
            cx,
        ))
    }

    fn writing(&self, cx: &App) -> Option<artoo_ui_kit::thread::Writing> {
        let this = self.0.upgrade()?.read(cx);
        this.compose_shown()
            .filter(|c| c.target == Target::InboxReply)?;
        let editor = this.reply_editor(self.0.clone(), cx)?;
        // Its column's width, as a row of its own.
        Some(editor.map(|e| {
            div()
                .flex_1()
                .min_w_0()
                .max_w(px(720.))
                .flex()
                .child(e)
                .into_any_element()
        }))
    }

    fn selecting(&self, cx: &App) -> Option<Selecting> {
        Some(self.0.upgrade()?.read(cx).selecting(self.0.clone()))
    }

    fn rich(&self, cx: &App) -> bool {
        self.0
            .upgrade()
            .is_some_and(|tab| tab.read(cx).settings.rich_comments)
    }

    fn narrow(&self, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|tab| tab.read(cx).compact())
    }

    fn act(&self, event: InboxEvent, cx: &mut App) {
        self.0.update(cx, |this, cx| this.inbox_act(event, cx)).ok();
    }
}

/// The row the selection goes to as `row` leaves `rows`: the one below it, whatever its kind; the last one's, the one
/// above.
pub(super) fn row_beside(rows: &[InboxRow], row: InboxRow) -> Option<InboxRow> {
    let at = rows.iter().position(|r| *r == row)?;
    (rows.get(at + 1))
        .or_else(|| rows.get(at.checked_sub(1)?))
        .copied()
}

/// A time ahead, for a row that says when something comes back (Snooze, Design round 73 B1): `Today 15:04`,
/// `Tomorrow 09:00`, the weekday within a week (`Mon 09:00`), then `Nov 28 09:00`.
fn ahead(time: i64) -> String {
    ahead_at(artoo_ui_kit::format::now(), time)
}

fn ahead_at(now: i64, time: i64) -> String {
    use artoo_ui_kit::format::{clock, date, local_offset, month_day};
    let day = |t: i64| (t + local_offset(t)).div_euclid(86400);
    let at = clock(time);
    match day(time) - day(now) {
        ..=0 => format!("Today {at}"),
        1 => format!("Tomorrow {at}"),
        2..7 => {
            const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
            format!("{} {at}", DAYS[day(time).rem_euclid(7) as usize])
        }
        _ => format!("{} {at}", month_day(&date(time)).unwrap_or_default()),
    }
}

#[cfg(test)]
mod ahead_tests {
    use super::ahead_at;
    use artoo_ui_kit::format::local_offset;

    #[test]
    fn done_goes_on_from_the_last_notice_to_an_agents_answer() {
        use super::InboxRow::{Agent, Notice, Part};
        let rows = [Notice(1), Notice(0), Agent(7), Part(3)];
        assert_eq!(super::row_beside(&rows, Notice(1)), Some(Notice(0)));
        assert_eq!(super::row_beside(&rows, Notice(0)), Some(Agent(7)));
        assert_eq!(super::row_beside(&rows, Agent(7)), Some(Part(3)));
        assert_eq!(super::row_beside(&rows, Part(3)), Some(Agent(7)));
        assert_eq!(super::row_beside(&rows[..1], Notice(1)), None);
        assert_eq!(super::row_beside(&rows, Agent(8)), None);
    }

    #[test]
    fn a_time_ahead_says_today_tomorrow_the_weekday_then_the_date() {
        // Noon of day 20 000 (Friday, 2024-10-04) in local time.
        let noon = 20_000 * 86400 + 43200;
        let now = noon - local_offset(noon);
        assert!(ahead_at(now, now + 3 * 3600).starts_with("Today "));
        assert!(ahead_at(now, now + 86400).starts_with("Tomorrow "));
        assert!(ahead_at(now, now + 3 * 86400).starts_with("Mon "));
        assert!(ahead_at(now, now + 10 * 86400).starts_with("Oct 14 "));
    }
}
