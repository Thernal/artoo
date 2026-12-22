//! The Agents tab (#76, #77, #94, #220): a tool window on the right in Code, Branches and Merge requests, in two
//! levels — this project's sessions, each with what it is doing in words, those waiting for you first, each row a way
//! in (its chevron at the far end); and one session's discussions under a head with `‹` back to the list (the owner,
//! 2026-11-27: no chat — each comment for the agent a discussion of its own, as a request's Discussions window draws
//! them, `threads`): what needs you first, your drafts with an additional message and Send all at the foot. Its
//! level and what is folded are its own; what a click does to a comment is the tab's (`AgentsHost`).

use crate::chats::Chats;
use crate::comments::AgentComments;
use crate::drafts as drafts_view;
use crate::notes::{AgentNotes, shown_of};
use crate::review::{self, Kind, State, kind_of};
use crate::sessions::{self, Session};
use crate::threads::{self, Group, Own};
use crate::view::chat_badge;
use artoo_agents_api::view::WINDOW;
/// What the window asks of the tab, the contract's.
pub use artoo_agents_api::view::{Act, AgentsHost};
use artoo_shell_api::{Badge, Frame, ListKey, MenuItem, Tool};
use artoo_ui_kit::discussion::{self, Kind as Button};
use artoo_ui_kit::format::{self, plural};
use artoo_ui_kit::hover::{self, CutInTip, Hover};
use artoo_ui_kit::input::{self, Area};
use artoo_ui_kit::{ROW_RADIUS, icons, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, KeyDownEvent, MouseButton, Render,
    WeakEntity, Window, div, prelude::*,
};
use std::cell::Cell;
use std::rc::Rc;

/// Which level of the tab is on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Level {
    /// The one session when there is one, else the list.
    Auto,
    List,
    /// A session's conversation, by session id.
    Chat(String),
}

/// The Agents tab.
pub struct AgentsWindow {
    chats: Entity<Chats>,
    comments: Entity<AgentComments>,
    /// The agents' notes on their changes: those on the changes the page shows head the list (Design round 90, B1).
    notes: Entity<AgentNotes>,
    /// The notes' lists folded, by their notes' uid.
    notes_shut: std::collections::HashSet<String>,
    frame: Rc<dyn Frame>,
    level: Level,
    /// The session picked in the list (↑ ↓, ↵ opens it).
    row: Option<String>,
    /// The groups of a session's discussions whose fold was flipped (Done starts folded, the rest open).
    flipped: std::collections::HashSet<Group>,
    /// The message to go with the drafts, and its field.
    note: String,
    note_area: Area,
    /// Whether the field at the foot takes typed keys: a session is open with drafts to send.
    typing: Rc<Cell<bool>>,
    /// A snapshot run's first act (`ARTOO_SNAPSHOT_AGENTS`: `send-all`, `jump`, `chats`), done once.
    snapshot: Cell<Option<&'static str>>,
    /// The chats archived (Design round 75 D1), by session: out of the list until shown under Archived.
    archived: std::collections::HashSet<String>,
    /// The list shows the archived chats instead.
    show_archived: bool,
    /// The chats' list open over the open chat from its title's ▾ (The Design's 208), Find a chat taking the keys.
    pop: bool,
    /// Whether a Claude Code profile has Artoo, read once the empty window is drawn and again as it opens.
    connected: Cell<Option<bool>>,
    /// Find a chat (Design round 75 D1): its text while the field is open, and its caret.
    find: Option<String>,
    find_area: Area,
}

/// The chats archived, a session a line (`AgentsWindow::archived`).
const ARCHIVED: &str = "agents-archived.txt";

fn load_archived() -> std::collections::HashSet<String> {
    artoo_core::storage::read(ARCHIVED)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A field at the tab's foot with its button (#243): one line sits in the row's middle, the button beside it at the
/// same height; as the text grows to more lines, the button stays at the last line's end.
fn field_row(field: gpui::Div, button: impl IntoElement) -> gpui::Div {
    div().flex_none().px(px(10.)).pb(px(10.)).pt(px(6.)).child(
        div()
            .flex()
            .items_end()
            .gap(px(8.))
            .pl(px(12.))
            .pr(px(6.))
            .py(px(6.))
            .rounded(px(ROW_RADIUS + 2.))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::base())
            .text_size(px(13.))
            .child(
                // As tall as the button at least, its line centred in it.
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h(px(28.))
                    .flex()
                    .items_center()
                    .child(field.w_full()),
            )
            .child(button),
    )
}

/// What a snapshot run does on the tab first, named by `ARTOO_SNAPSHOT_AGENTS`.
fn snapshot_act() -> Option<&'static str> {
    if !artoo_core::storage::snapshot_run() {
        return None;
    }
    match std::env::var("ARTOO_SNAPSHOT_AGENTS").ok()?.as_str() {
        "send-all" => Some("send-all"),
        "jump" => Some("jump"),
        "chats" => Some("chats"),
        _ => None,
    }
}

/// The groups a snapshot run starts with their fold flipped (`ARTOO_SNAPSHOT_AGENTS_FLIP`: `needs-you,with-agent,done`).
fn snapshot_flipped() -> std::collections::HashSet<Group> {
    if !artoo_core::storage::snapshot_run() {
        return Default::default();
    }
    (std::env::var("ARTOO_SNAPSHOT_AGENTS_FLIP").unwrap_or_default())
        .split(',')
        .filter_map(|g| match g.trim() {
            "needs-you" => Some(Group::NeedsYou),
            "drafts" => Some(Group::Drafts),
            "with-agent" => Some(Group::WithAgent),
            "done" => Some(Group::Done),
            _ => None,
        })
        .collect()
}

/// The Agents window as a tab's tool window.
pub fn tool(
    chats: Entity<Chats>,
    comments: Entity<AgentComments>,
    notes: Entity<AgentNotes>,
    frame: Rc<dyn Frame>,
    cx: &mut App,
) -> Tool {
    let window = cx.new(|cx| {
        cx.observe(&chats, |_, _, cx| cx.notify()).detach();
        cx.observe(&comments, |_, _, cx| cx.notify()).detach();
        cx.observe(&notes, |_, _, cx| cx.notify()).detach();
        AgentsWindow {
            chats: chats.clone(),
            comments: comments.clone(),
            notes,
            notes_shut: Default::default(),
            frame,
            level: Level::Auto,
            row: None,
            flipped: snapshot_flipped(),
            note: String::new(),
            note_area: Area::default(),
            typing: Rc::new(Cell::new(false)),
            snapshot: Cell::new(snapshot_act()),
            archived: load_archived(),
            show_archived: false,
            pop: false,
            connected: Cell::new(None),
            find: None,
            find_area: Area::default(),
        }
    });
    let (opened, keys, typed, headed) = (
        window.clone(),
        window.clone(),
        window.clone(),
        window.downgrade(),
    );
    let typing = window.read(cx).typing.clone();
    Tool {
        id: WINDOW,
        icon: "bot",
        tip: "Agents  ⇧⌘A",
        title: "Agents",
        heading: None,
        // Every space, a plugin's too (Tasks), and the Inbox as The Design's 211 draws its stripe.
        spaces: &[],
        not_in: &[],
        on_pages: false,
        stripe: true,
        // After what is about the page, before Report a problem.
        order: 20,
        badge: Some(Rc::new(move |cx| badge(&chats, &comments, cx))),
        // Nothing after its title: the sections count their own (Drafts 2), and the stripe's icon says what needs you
        // (#201; the owner, 2026-12-22: "2 drafts" by the title said it twice).
        count: Some(Rc::new(|_| None)),
        view: window.into(),
        // The chats read again as it opens, once the tab is free to say where.
        opened: Rc::new(move |cx| {
            let window = opened.clone();
            cx.defer(move |cx| window.update(cx, |w, cx| w.refresh_chats(cx)));
        }),
        closed: Rc::new(|_| {}),
        typing,
        key: Rc::new(move |event, _, cx| typed.update(cx, |w, cx| w.key(event, cx))),
        list_key: Some(Rc::new(move |key, cx| {
            keys.update(cx, |w, cx| w.list_key(key, cx))
        })),
        level: None,
        actions: None,
        head: Some(Rc::new(move |cx| {
            let window = headed.upgrade()?;
            window.read(cx).head(headed.clone(), cx)
        })),
    }
}

/// The stripe's icon: what needs you — the questions an agent asks, the drafts, the notes a gone chat never took —
/// (#201). Nothing under it (the owner, 2026-11-27: a dot per listening chat swelled the stripe once there were many).
fn badge(chats: &Entity<Chats>, comments: &Entity<AgentComments>, cx: &App) -> Badge {
    let chats = chats.read(cx);
    let listening = chats.listening();
    let alive = |s: &str| listening.contains(s);
    let (mut asks, mut drafts, mut waiting) = (0, 0, 0);
    for c in comments.read(cx).list.iter().filter(|c| !c.archived) {
        match kind_of(c, &alive) {
            Kind::Asks => asks += 1,
            Kind::Draft => drafts += 1,
            Kind::Waiting => waiting += 1,
            _ => {}
        }
    }
    let what = [
        (asks > 0).then(|| plural(asks, "question")),
        (drafts > 0).then(|| plural(drafts, "draft")),
        (waiting > 0).then(|| plural(waiting, "note not taken")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    Badge {
        count: asks + drafts + waiting,
        color: theme::agent(),
        what,
        under: None,
    }
}

impl AgentsWindow {
    fn host(&self) -> Option<Rc<dyn AgentsHost>> {
        self.frame.services().get::<Rc<dyn AgentsHost>>()
    }

    /// The project's main working tree, whatever worktree of it is open.
    fn main(&self, cx: &App) -> Option<std::path::PathBuf> {
        let places = self.frame.places(cx);
        places.project.or(places.root)
    }

    /// Reads this repository's chats again (`Chats::refresh`).
    fn refresh_chats(&mut self, cx: &mut Context<Self>) {
        self.connected.set(None);
        let main = self.main(cx);
        let comments = self.comments.clone();
        self.chats.update(cx, |c, cx| {
            if c.refresh(main.as_deref(), &comments.read(cx).list) {
                cx.notify();
            }
        });
    }

    /// The sessions of the list, in its order: those not archived, or the archived ones while they are shown.
    fn sessions(&self, cx: &App) -> Vec<Session> {
        let mut all = self.all_sessions(cx);
        all.retain(|s| self.archived.contains(&s.chat.session) == self.show_archived);
        all
    }

    fn all_sessions(&self, cx: &App) -> Vec<Session> {
        let chats = self.chats.read(cx);
        sessions::sessions(
            &chats.list,
            &self.comments.read(cx).list,
            &chats.messages,
            &chats.spoken,
            format::now(),
        )
    }

    /// Archives chats `sessions`, or takes them out of the archive (Design round 75 D1).
    fn archive(&mut self, sessions: &[String], on: bool, cx: &mut Context<Self>) {
        for s in sessions {
            if on {
                self.archived.insert(s.clone());
            } else {
                self.archived.remove(s);
            }
        }
        let mut lines: Vec<&String> = self.archived.iter().collect();
        lines.sort();
        artoo_core::storage::save(
            ARCHIVED,
            lines
                .into_iter()
                .map(|l| format!("{l}\n"))
                .collect::<String>(),
        );
        if on && matches!(&self.level, Level::Chat(id) if sessions.contains(id)) {
            self.level = Level::List;
        }
        cx.notify();
    }

    /// Deletes chat `session` (Design round 75 D1): what Artoo keeps of it goes, and it stays out of the list should
    /// its watcher write it again; the agent's own transcript is left.
    fn delete_chat(&mut self, session: String, cx: &mut Context<Self>) {
        if let Some(bus) = crate::agents::Bus::new() {
            bus.forget_chat(&session);
        }
        self.archive(std::slice::from_ref(&session), true, cx);
        self.refresh_chats(cx);
    }

    /// Delete…'s question, as a menu at `at`: what goes and what stays.
    fn ask_delete(&self, session: String, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        self.frame.menu(
            at,
            vec![vec![
                MenuItem::new("Delete the chat", move |_, cx| {
                    this.update(cx, |w, cx| w.delete_chat(session.clone(), cx))
                        .ok();
                })
                .icon("trash")
                .under("What Artoo keeps of it goes; the agent's transcript stays"),
            ]],
            cx,
        );
    }

    /// The session whose conversation is open, if any: the one asked for while it is still listed, the only one
    /// when there is one and the list was not asked for.
    fn open_session<'a>(&self, list: &'a [Session]) -> Option<&'a Session> {
        match &self.level {
            Level::Chat(id) => list.iter().find(|s| s.chat.session == *id),
            Level::Auto if list.len() == 1 => list.first(),
            _ => None,
        }
    }

    /// ↑ ↓ pick a session in the list, ↵ opens it.
    fn list_key(&mut self, key: ListKey, cx: &mut Context<Self>) -> bool {
        if key == ListKey::Done {
            return self.done_first(cx);
        }
        let all = self.sessions(cx);
        if (self.open_session(&all).is_some() && !self.pop) || all.is_empty() {
            return false;
        }
        let list = self.found(all);
        if list.is_empty() {
            return false;
        }
        let at = self
            .row
            .as_ref()
            .and_then(|id| list.iter().position(|s| s.chat.session == *id));
        match key {
            ListKey::Up | ListKey::Down => {
                let to = match (at, key == ListKey::Down) {
                    (Some(i), true) => (i + 1).min(list.len() - 1),
                    (Some(i), false) => i.saturating_sub(1),
                    (None, _) => 0,
                };
                self.row = Some(list[to].chat.session.clone());
            }
            ListKey::Enter => {
                let Some(i) = at else { return false };
                self.level = Level::Chat(list[i].chat.session.clone());
                self.pop = false;
            }
            ListKey::Delete | ListKey::Done => return false,
        }
        cx.notify();
        true
    }

    /// E in the open chat (Design round 75 D3, "Done  E"): the first thing it says it did, under Needs you, closed.
    fn done_first(&mut self, cx: &mut Context<Self>) -> bool {
        let list = self.sessions(cx);
        let Some(chat) = self.open_session(&list).map(|s| s.chat.clone()) else {
            return false;
        };
        let first = {
            let chats = self.chats.read(cx);
            let listening = chats.listening();
            let comments = self.comments.read(cx).list.clone();
            threads::grouped(&comments, &chat, &chats.list, &|x: &str| {
                listening.contains(x)
            })
            .into_iter()
            .find(|(g, _)| *g == Group::NeedsYou)
            .and_then(|(_, l)| {
                l.into_iter()
                    .find(|c| c.state == State::Addressed)
                    .map(|c| c.id)
            })
        };
        let Some(id) = first else {
            return false;
        };
        self.own(Own::Close(id), cx);
        true
    }

    /// The chats the list shows: those whose title, agent or branch holds what Find a chat has typed.
    fn found(&self, list: Vec<Session>) -> Vec<Session> {
        let typed = self.find.as_deref().unwrap_or("").trim().to_lowercase();
        if typed.is_empty() {
            return list;
        }
        (list.into_iter())
            .filter(|s| {
                [&s.chat.title, &s.chat.agent, &s.chat.branch]
                    .iter()
                    .any(|t| t.to_lowercase().contains(&typed))
            })
            .collect()
    }

    /// ⌘⇧J (Design round 75 D1): the chats' list, its Find a chat taking the keys.
    pub fn open_chats(&mut self, cx: &mut Context<Self>) {
        // Over the chat open, as its title's ▾ opens them (The Design's 208); else the list in its place.
        let list = self.sessions(cx);
        match self.open_session(&list).map(|s| s.chat.session.clone()) {
            Some(open) => {
                self.pop = true;
                self.row = Some(open);
            }
            None => self.level = Level::List,
        }
        self.find = Some(String::new());
        self.find_area = Area::default();
        cx.notify();
    }

    /// Whether the window shows the chats' list.
    fn at_list(&self, cx: &App) -> bool {
        let list = self.sessions(cx);
        self.open_session(&list).is_none() && !list.is_empty()
    }

    /// A key typed into Find a chat: ↑ ↓ ↵ walk and open the chats found, esc closes it.
    fn find_key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) {
        match key.key.as_str() {
            "up" => {
                self.list_key(ListKey::Up, cx);
            }
            "down" => {
                self.list_key(ListKey::Down, cx);
            }
            "enter" => {
                if self.row.is_none() {
                    self.list_key(ListKey::Down, cx);
                }
                if self.list_key(ListKey::Enter, cx) {
                    self.find = None;
                }
            }
            "escape" => {
                self.find = None;
                self.pop = false;
            }
            _ => {
                let mut text = self.find.clone().unwrap_or_default();
                if matches!(
                    input::edit(&mut text, &mut self.find_area.edit, key, cx),
                    input::Edit::Changed
                ) {
                    self.row = None;
                }
                self.find = Some(text);
            }
        }
        cx.notify();
    }

    /// A chat's agent as The Design marks it in the chats' list and its head (`h.agent`, `.chl-g`; the owner,
    /// 2026-12-22: "the Claude boxes are not like this in the design"): the bot on a square in the hue of the agent's
    /// name — Claude Code's, Codex's —, a green dot at its corner while the session lives.
    fn agent_mark(agent: &str, live: bool, size: f32) -> gpui::Div {
        let (hue, _) = theme::identity(agent);
        artoo_ui_kit::monogram::monogram_glyph("bot", hue, size)
            .relative()
            .children(live.then(|| {
                div()
                    .absolute()
                    .right(px(-2.))
                    .bottom(px(-2.))
                    .size(px(7.))
                    .rounded_full()
                    .bg(theme::added())
                    .border_2()
                    .border_color(theme::floating())
            }))
    }

    /// A row of the list, as The Design's `.chl-row` (208): the agent's mark, the chat's name and under it who, its
    /// branch and what needs you in its colour, the short time at the end, where a hover puts Archive and Delete….
    fn row(&self, ix: usize, s: &Session, cx: &mut Context<Self>) -> AnyElement {
        let chat = &s.chat;
        let on = self.row.as_deref() == Some(chat.session.as_str());
        let (session, agent) = (chat.session.clone(), chat.agent.clone());
        let named = (session.clone(), agent);
        // What it is doing, in words, in its tooltip.
        let said: gpui::SharedString = format!("{}\n{}", s.tip(), s.line()).into();
        // Its second line as Design's (round 75 D1): who · its branch, then what needs you in its colour.
        let state = if s.waits() {
            Some(("needs you", theme::warning()))
        } else if matches!(s.doing, sessions::Doing::Working(_)) {
            Some(("working", theme::agent()))
        } else if matches!(s.doing, sessions::Doing::Asleep(_)) {
            Some(("asleep", theme::faint()))
        } else {
            None
        };
        let who = if chat.branch.is_empty() {
            chat.agent.clone()
        } else {
            format!("{} · {}", chat.agent, chat.branch)
        };
        let group: gpui::SharedString = format!("session-row-{ix}").into();
        let (archive_id, delete_id) = (chat.session.clone(), chat.session.clone());
        let archived = self.show_archived;
        div()
            .id(("session-row", ix))
            .group(group.clone())
            // Its right click names it (the developer, 2026-10-23: chats mixed up).
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                    let host = this.host();
                    let (session, agent) = named.clone();
                    this.frame.menu(
                        e.position,
                        vec![vec![MenuItem::new("Name this chat…", move |_, cx| {
                            if let Some(host) = &host {
                                host.act(
                                    Act::NameChat {
                                        session: session.clone(),
                                        agent: agent.clone(),
                                    },
                                    cx,
                                );
                            }
                        })]],
                        cx,
                    )
                }),
            )
            .relative()
            .when(!self.pop, |d| d.mx(px(6.)))
            .flex_none()
            .h(px(44.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(7.))
            .cursor_pointer()
            .when(on, |d| d.bg(theme::overlay(5)))
            .when(!on, |d| d.hover(|d| d.bg(theme::overlay(4))))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.level = Level::Chat(session.clone());
                this.row = Some(session.clone());
                this.pop = false;
                cx.notify();
            }))
            .tooltip_show_delay(hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(said.clone())).into())
            .child(Self::agent_mark(&chat.agent, !s.ended(), 26.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .min_w_0()
                            .cut_in_tip()
                            .text_size(px(artoo_ui_kit::tokens::FONT_SIZE_BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text())
                            .child(sessions::name(chat)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(11.5))
                            .text_color(theme::quiet())
                            .child(hover::cut(("session-who", ix), who).min_w_0())
                            .children(state.map(|(word, colour)| {
                                div()
                                    .flex_none()
                                    .text_color(colour)
                                    .child(format!("· {word}"))
                            })),
                    ),
            )
            // Its short time, where a hover puts Archive and Delete… (`.when`, as wide as those two).
            .child(
                div()
                    .flex_none()
                    .min_w(px(50.))
                    .flex()
                    .justify_end()
                    .text_size(px(11.5))
                    .text_color(theme::quiet())
                    .group_hover(group.clone(), |d| d.invisible())
                    .child(format::short_ago(s.last)),
            )
            // A way in: its chevron at the far end (the owner, 2026-11-27); under the pointer, Archive and Delete…
            // in its place (Design round 75 D1). Over a chat, a pick in a list, as The Design's 208: no chevron.
            .child(
                div()
                    .absolute()
                    .right(px(8.))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .invisible()
                    .group_hover(group, |d| d.visible())
                    .child(
                        artoo_ui_kit::components::icon_button(
                            ("session-archive", ix),
                            if archived { "rotate-ccw" } else { "archive" },
                            artoo_ui_kit::components::Size::Inner,
                        )
                        .tip(if archived { "Unarchive" } else { "Archive" })
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.archive(std::slice::from_ref(&archive_id), !archived, cx);
                            },
                        )),
                    )
                    .child(
                        artoo_ui_kit::components::icon_button(
                            ("session-delete", ix),
                            "trash",
                            artoo_ui_kit::components::Size::Inner,
                        )
                        .tip("Delete…")
                        .on_click(cx.listener(
                            move |this, e: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.ask_delete(delete_id.clone(), e.position(), cx);
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    /// Every draft not sent, whatever chat it goes to, under `Drafts N`: where it is and its first line; a click goes
    /// to it. None without any.
    fn unsent(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut drafts: Vec<artoo_agents_api::comment::Comment> =
            (self.comments.read(cx).list.iter())
                .filter(|c| c.state == State::Draft && !c.archived)
                .cloned()
                .collect();
        if drafts.is_empty() {
            return None;
        }
        drafts.sort_by_key(|c| std::cmp::Reverse(c.written));
        let host = self.host();
        // The branch only when not the open one (Design round 75 C1).
        let open_branch = host.as_ref().and_then(|h| h.branch(cx));
        let rich = host.as_ref().is_none_or(|h| h.rich(cx));
        let count = drafts.len();
        let folded = self.flipped.contains(&Group::Drafts);
        let rows = drafts.into_iter().enumerate().map(|(n, c)| {
            let host = host.clone();
            let id = c.id;
            let name = c.path.rsplit('/').next().unwrap_or(&c.path).to_owned();
            let place = if c.path.is_empty() {
                "General".to_owned()
            } else {
                format!("{name}:{}", c.line)
            };
            let branch = c
                .branch
                .clone()
                .filter(|b| !b.is_empty() && open_branch.as_deref() != Some(b.as_str()));
            // An item: its words first, where under them, the agent's edge at its left (Design round 75 C1).
            div()
                .id(("agents-unsent", n))
                .relative()
                .mx(px(10.))
                .mb(px(6.))
                .px(px(12.))
                .py(px(8.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::card())
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()))
                .child(artoo_ui_kit::controls::edge(
                    theme::agent(),
                    2.,
                    artoo_ui_kit::tokens::RADIUS_MD,
                ))
                .child(
                    div()
                        .text_size(px(13.))
                        .cut_in_tip()
                        .child(format::one_line(&c.body, rich)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child(icons::file_icon(&c.path, 12.))
                        .child(
                            div()
                                .min_w_0()
                                .cut_in_tip()
                                .font_family(theme::code_font())
                                .child(place),
                        )
                        .children(branch.map(|b| {
                            div()
                                .flex_none()
                                .h(px(18.))
                                .px(px(6.))
                                .flex()
                                .items_center()
                                .gap(px(3.))
                                .rounded(px(artoo_ui_kit::tokens::RADIUS_XS))
                                .bg(theme::hover())
                                .text_color(theme::muted())
                                .child(
                                    icons::icon("branch")
                                        .size(px(11.))
                                        .text_color(theme::muted()),
                                )
                                .child(b)
                        })),
                )
                .tip(c.path.clone())
                .on_click(move |_: &ClickEvent, _, cx| {
                    if let Some(host) = &host {
                        host.act(Act::Show(id), cx)
                    }
                })
        });
        // A fold header with its count; why they wait, in its tooltip (Design round 75 C1).
        let head = div()
            .id("agents-unsent-head")
            .h(px(32.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .child(
                icons::icon(if folded {
                    "chevron-right"
                } else {
                    "chevron-down"
                })
                .size(px(14.))
                .text_color(theme::muted()),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child("Drafts"),
            )
            .child(artoo_ui_kit::components::count(count.to_string()))
            .child(
                div()
                    .id("agents-unsent-why")
                    .flex()
                    .items_center()
                    .child(icons::icon("info").size(px(13.)).text_color(theme::faint()))
                    .tip("Drafts: the next agent session takes them"),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if !this.flipped.remove(&Group::Drafts) {
                    this.flipped.insert(Group::Drafts);
                }
                cx.notify();
            }));
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .pt(px(4.))
                .pb(px(6.))
                .child(head)
                .when(!folded, |d| d.children(rows))
                .into_any_element(),
        )
    }

    /// The list: its head counts the sessions and those waiting; the ended ones come under `Ended today`.
    /// Your agents' notes on the changes the page shows (Design round 90, B1), each one's card — its mark, `Claude
    /// Code's changes` and when, the branch they are on and how many notes on how many files, the summary —, then its
    /// notes under `Its notes`, each its place, when and words; a click goes to the note's line. None while the page
    /// shows no changes noted.
    fn agent_changes(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use artoo_agents_api::notes::On;
        use artoo_agents_api::view::{NoteEvent, NotesHost, OnNote};
        let services = self.frame.services();
        let host = services.get::<Rc<dyn NotesHost>>()?;
        let review = services.get::<Rc<dyn artoo_review_api::Review>>()?;
        let selecting = self.frame.selecting(cx)?;
        let diff = review.shown(cx).filter(|_| host.shows_notes(cx))?;
        let rich = host.rich(cx);
        let (notes, chats) = (self.notes.read(cx), self.chats.read(cx));
        let shown = artoo_agents_api::notes::shown(&notes.all, &shown_of(&diff), host.branch(cx));
        if shown.is_empty() {
            return None;
        }
        let on: OnNote = Rc::new(move |event, cx| host.note(event, cx));
        let cards: Vec<AnyElement> = shown
            .iter()
            .map(|n| {
                let (letter, hue) = chats.agent_mark(&n.agent);
                let live: Vec<_> = n.notes.iter().filter(|x| !x.hidden).collect();
                let mut files: Vec<&str> = live.iter().map(|x| x.path.as_str()).collect();
                files.sort_unstable();
                files.dedup();
                let (glyph, place) = match &n.on {
                    On::WorkingTree => ("pencil", "Uncommitted changes".to_owned()),
                    On::Head { name, .. } => ("branch", name.clone()),
                };
                let (hide, uid_all) = (on.clone(), n.uid.clone());
                let card = div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(12.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::card())
                    .text_size(px(13.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(chat_badge(letter, hue, false))
                            .child(
                                hover::cut(
                                    gpui::SharedString::from(format!("agents-changes-{}", n.uid)),
                                    format!("{}'s changes", n.agent),
                                )
                                .flex_1()
                                .min_w_0()
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.))
                                    .text_color(theme::faint())
                                    .child(format::short_ago(n.at)),
                            )
                            // Every note of these, and the summary, hidden at once; kept, with Undo.
                            .child(
                                artoo_ui_kit::components::icon_button(
                                    gpui::SharedString::from(format!(
                                        "agents-notes-hide-{}",
                                        n.uid
                                    )),
                                    "eye-off",
                                    artoo_ui_kit::components::Size::Row,
                                )
                                .tip("Hide these notes; Claude is not told")
                                .on_click(
                                    move |_: &ClickEvent, _, cx| {
                                        hide(NoteEvent::HideAll(uid_all.clone()), cx)
                                    },
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(
                                div()
                                    .flex()
                                    .min_w_0()
                                    .items_center()
                                    .gap(px(4.))
                                    .px(px(6.))
                                    .h(px(20.))
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(theme::island_border())
                                    .child(
                                        icons::icon(glyph).size(px(12.)).text_color(theme::muted()),
                                    )
                                    // A branch's name cut in its middle, as everywhere.
                                    .child(
                                        hover::name(
                                            gpui::SharedString::from(format!(
                                                "agents-changes-on-{}",
                                                n.uid
                                            )),
                                            place,
                                        )
                                        .min_w_0()
                                        .font_family(theme::code_font())
                                        .text_color(theme::text()),
                                    ),
                            )
                            .children((!live.is_empty()).then(|| {
                                format!(
                                    "{} on {}",
                                    plural(live.len(), "note"),
                                    plural(files.len(), "file")
                                )
                            })),
                    )
                    .children((!n.summary.is_empty()).then(|| {
                        div().pt(px(2.)).child(artoo_ui_kit::markdown::body(
                            &n.summary,
                            rich,
                            format!("md-window-summary-{}", n.uid),
                            None,
                            Some(selecting.clone()),
                            cx,
                        ))
                    }));
                let shut = self.notes_shut.contains(&n.uid);
                let uid = n.uid.clone();
                let fold = div()
                    .id(gpui::SharedString::from(format!(
                        "agents-notes-fold-{}",
                        n.uid
                    )))
                    .h(px(28.))
                    .mt(px(6.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    .text_size(px(12.))
                    .child(
                        icons::icon(if shut { "chevron-right" } else { "chevron" })
                            .size(px(12.))
                            .text_color(theme::muted()),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child("Its notes"),
                    )
                    .child(
                        div()
                            .text_color(theme::faint())
                            .child(live.len().to_string()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if !this.notes_shut.remove(&uid) {
                            this.notes_shut.insert(uid.clone());
                        }
                        cx.notify();
                    }));
                let rows = (!shut).then(|| {
                    live.iter()
                        .map(|x| {
                            let (id, on) = (x.id, on.clone());
                            let name = x.path.rsplit('/').next().unwrap_or(&x.path);
                            div()
                                .id(("agents-note", id as usize))
                                .px(px(10.))
                                .py(px(8.))
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .rounded(px(ROW_RADIUS))
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::hover()))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .text_size(px(12.))
                                        .text_color(theme::muted())
                                        .child(icons::file_icon(&x.path, 13.))
                                        .child(
                                            // The row's tooltip says the whole path.
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .cut_in_tip()
                                                .font_family(theme::code_font())
                                                .child(format!("{name}:{}", x.line)),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_color(theme::faint())
                                                .child(format::short_ago(n.at)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(theme::text())
                                        .child(artoo_core::markdown::plain(&x.body)),
                                )
                                .tip(format!("{}:{}", x.path, x.line))
                                .on_mouse_down(gpui::MouseButton::Right, {
                                    let on = on.clone();
                                    move |e: &gpui::MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        on(NoteEvent::Menu(id, e.position), cx)
                                    }
                                })
                                .on_click(move |_: &ClickEvent, _, cx| on(NoteEvent::Show(id), cx))
                                .into_any_element()
                        })
                        .collect::<Vec<_>>()
                });
                div()
                    .flex()
                    .flex_col()
                    .child(card)
                    .child(fold)
                    .children(rows.into_iter().flatten())
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .id("agents-changes")
                .flex_none()
                .max_h(px(520.))
                .overflow_y_scroll()
                .p(px(10.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .border_b_1()
                .border_color(theme::island_border())
                .children(cards)
                .into_any_element(),
        )
    }

    fn list(&self, list: &[Session], cx: &mut Context<Self>) -> AnyElement {
        let changes = self.agent_changes(cx);
        let head = sessions::summary(list);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut ended_shown = false;
        let found = self.found(list.to_vec());
        if found.is_empty() {
            rows.push(
                div()
                    .px(px(14.))
                    .py(px(10.))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(format!(
                        "No chat matches \u{201c}{}\u{201d}.",
                        self.find.as_deref().unwrap_or("").trim()
                    ))
                    .into_any_element(),
            );
        }
        // Find a chat at its top (Design round 75 D1), ⌘⇧J's.
        let find = (list.len() > 1 || self.find.is_some()).then(|| {
            div()
                .flex_none()
                .px(px(8.))
                .pt(px(8.))
                .pb(px(2.))
                .child(self.find_field(cx))
        });
        for (ix, s) in found.iter().enumerate() {
            if s.ended() && !ended_shown {
                ended_shown = true;
                rows.push(
                    div()
                        .px(px(14.))
                        .pt(px(10.))
                        .pb(px(4.))
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child("Ended today")
                        .into_any_element(),
                );
            }
            rows.push(self.row(ix, s, cx));
        }
        let unsent = (!self.show_archived).then(|| self.unsent(cx)).flatten();
        let foot = self.list_foot(list, cx);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(changes)
            .children(unsent)
            .children(head.map(|head| {
                div()
                    .flex_none()
                    .px(px(14.))
                    .pt(px(8.))
                    .pb(px(6.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(head)
            }))
            .children(find)
            .child(
                div()
                    .id("agents-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .children(foot)
            .into_any_element()
    }

    /// Find a chat (Design round 75 D1), ⌘⇧J's: over the list, and atop the chats' list over a chat (208).
    fn find_field(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let active = self.find.is_some();
        let text = self.find.clone().unwrap_or_default();

        artoo_ui_kit::components::field_frame("agents-find", active, artoo_ui_kit::height::ROW)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if this.find.is_none() {
                    this.find = Some(String::new());
                    this.find_area = Area::default();
                }
                cx.notify();
            }))
            .child(
                icons::icon("search")
                    .flex_none()
                    .size(px(14.))
                    .text_color(theme::faint()),
            )
            .child(self.find_area.field_of(
                &text,
                active,
                "Find a chat",
                false,
                |w: &mut AgentsWindow| Some(&mut w.find_area),
                cx.entity().downgrade(),
            ))
            .tip("Find a chat  \u{2318}\u{21e7}J")
    }

    /// The chats' foot (Design round 75 D1): the quiet ones — ended, nothing waiting — archived at once; the archive.
    fn list_foot(&self, list: &[Session], cx: &mut Context<Self>) -> Option<gpui::Div> {
        let quiet: Vec<String> = list
            .iter()
            .filter(|s| s.ended() && !s.waits())
            .map(|s| s.chat.session.clone())
            .collect();
        let kept = self.archived.len();
        let archived_label = if self.show_archived {
            "Back to the chats".to_owned()
        } else {
            format!("Archived {kept}")
        };
        (!quiet.is_empty() || kept > 0 || self.show_archived).then(|| {
            div()
                .flex_none()
                .px(px(8.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .border_t_1()
                .border_color(theme::island_border())
                .children((!self.show_archived && !quiet.is_empty()).then(|| {
                    let n = quiet.len();
                    artoo_ui_kit::components::button_with(
                        "agents-archive-quiet",
                        // Words are outlined, never bare (the owner, 2026-12-20).
                        artoo_ui_kit::components::Kind::Outlined,
                        artoo_ui_kit::components::Size::Row,
                        Some("archive"),
                        "Archive quiet ones",
                    )
                    .child(artoo_ui_kit::components::count(n.to_string()))
                    .tip("The chats that ended with nothing waiting")
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.archive(&quiet, true, cx);
                        },
                    ))
                }))
                .child(div().flex_1())
                .children((kept > 0 || self.show_archived).then(|| {
                    artoo_ui_kit::components::button_with(
                        "agents-archived",
                        artoo_ui_kit::components::Kind::Outlined,
                        artoo_ui_kit::components::Size::Row,
                        None,
                        &archived_label,
                    )
                    .when(!self.show_archived, |b| {
                        b.child(
                            icons::icon("chevron-right")
                                .size(px(13.))
                                .text_color(theme::faint()),
                        )
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.show_archived = !this.show_archived;
                        cx.notify();
                    }))
                }))
        })
    }

    /// The chats' list over the chat open (The Design's 208, `.chl-pop`): Find a chat, every chat with the open one
    /// marked, the foot; a click outside or esc closes it.
    fn chats_pop(&self, list: &[Session], cx: &mut Context<Self>) -> AnyElement {
        let found = self.found(list.to_vec());
        let rows: Vec<AnyElement> = found
            .iter()
            .enumerate()
            .map(|(ix, s)| self.row(ix, s, cx))
            .collect();
        div()
            .id("agents-chats-pop")
            .absolute()
            // Close under the head, as `.chl-pop`'s 40 from the window's top.
            .top(px(-6.))
            .left(px(8.))
            .right(px(8.))
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(px(artoo_ui_kit::tokens::RADIUS_LG))
            .bg(theme::floating())
            .border_1()
            .border_color(theme::float_ring())
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.pop = false;
                this.find = None;
                cx.notify();
            }))
            .child(div().pb(px(4.)).child(self.find_field(cx)))
            .child(
                div()
                    .id("agents-chats-pop-list")
                    .max_h(px(360.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows),
            )
            .children(self.list_foot(list, cx).map(|f| f.mt(px(4.))))
            .into_any_element()
    }

    /// No session in this project: The Design's `.tw-empty`, its glyph in a box; then what to do (the owner,
    /// 2026-12-22: "what should the user do"): with no Claude Code connected, Connect; else a terminal here to start
    /// one in, as the Terminal plugin offers it, and the agents' settings.
    fn empty(&self, cx: &App) -> AnyElement {
        use artoo_ui_kit::components::{Kind, Size, button_with};
        let root = self.main(cx);
        let connected = self.connected.get().unwrap_or_else(|| {
            let any = crate::claude::profiles()
                .iter()
                .any(|p| crate::claude::connected(p));
            self.connected.set(Some(any));
            any
        });
        let settings = {
            let frame = self.frame.clone();
            move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
                frame.open_settings(artoo_agents_api::view::SETTINGS, cx)
            }
        };
        let terminal = (connected)
            .then(|| artoo_shell_api::open_in(cx).into_iter().next())
            .flatten()
            .zip(root);
        let actions = div()
            .pt(px(6.))
            .flex()
            .gap(px(8.))
            .when(!connected, |d| {
                d.child(
                    button_with(
                        "agents-connect",
                        Kind::Primary,
                        Size::Row,
                        None,
                        "Connect Claude Code…",
                    )
                    .on_click(settings.clone()),
                )
            })
            .children(terminal.map(|(row, root)| {
                let run = row.run.clone();
                button_with(
                    "agents-terminal",
                    Kind::Primary,
                    Size::Row,
                    Some(row.icon),
                    row.words,
                )
                .on_click(move |_, window, cx| run(&root, window, cx))
            }))
            .when(connected, |d| {
                d.child(
                    button_with(
                        "agents-settings",
                        Kind::Outlined,
                        Size::Row,
                        Some("settings"),
                        "Agent settings…",
                    )
                    .on_click(settings),
                )
            });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .px(px(24.))
            .pb(px(60.))
            .child(
                div()
                    .mb(px(4.))
                    .size(px(44.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(theme::overlay(4))
                    .border_1()
                    .border_color(theme::border())
                    .child(icons::icon("bot").size(px(20.)).text_color(theme::muted())),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("No agent session yet"),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme::quiet())
                    .text_center()
                    .child("Start an agent in this project. Its session shows up here by itself."),
            )
            .child(actions)
            .into_any_element()
    }

    /// The open chat's row as the window's head (Design round 75 D1): its face, the agent, its title and ▾ to the chats'
    /// list, the other chats waiting for you counted after it, its ⋯; the shell puts it before ×. None with no chat
    /// open: the window's own title then.
    pub(crate) fn head(&self, this: WeakEntity<Self>, cx: &App) -> Option<AnyElement> {
        let list = self.sessions(cx);
        let s = self.open_session(&list)?;
        let total = list.len();
        let others_wait = list
            .iter()
            .filter(|o| o.waits() && o.chat.session != s.chat.session)
            .count();
        Some(self.chat_head(s, total, others_wait, this))
    }

    fn chat_head(
        &self,
        s: &Session,
        total: usize,
        others_wait: usize,
        this: WeakEntity<Self>,
    ) -> AnyElement {
        // What it is doing, then the chats it leads to.
        let back_tip: gpui::SharedString = if others_wait > 0 {
            format!(
                "{}\nThe chats \u{b7} {total} \u{b7} {others_wait} wait for you",
                s.head_line()
            )
        } else {
            format!("{}\nThe chats \u{b7} {total}", s.head_line())
        }
        .into();
        // The chat you are in, a way to the chats' list (Design round 75 D1): its face, the agent, its title, ▾; the
        // other chats waiting for you counted after it.
        // As The Design's `.chatp` (208): as wide as what it says, 30 high, lit while its chats are open.
        let pick = div()
            .id("agents-back")
            .flex_shrink(1.)
            .min_w_0()
            .h(px(30.))
            .ml(px(-6.))
            .pl(px(4.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .when(self.pop, |d| d.bg(theme::overlay(6)))
            .hover(|d| d.bg(theme::overlay(6)))
            .tooltip_show_delay(hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(back_tip.clone())).into())
            .child(Self::agent_mark(&s.chat.agent, false, 20.))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text())
                    .child(s.chat.agent.clone()),
            )
            .child(
                div()
                    .min_w_0()
                    .cut_in_tip()
                    .font_family(theme::code_font())
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .child(sessions::name(&s.chat)),
            )
            // An svg draws in its own colour only: without one the chevron is not seen (#243).
            .child(
                icons::icon("chevron-down")
                    .flex_none()
                    .size(px(12.))
                    .text_color(theme::quiet()),
            )
            .children((others_wait > 0).then(|| {
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::warning())
                    .child(others_wait.to_string())
            }))
            .on_click({
                let this = this.clone();
                move |_: &ClickEvent, _, cx| {
                    this.update(cx, |w, cx| {
                        // The chats over this one (The Design's 208), not in its place.
                        if w.pop {
                            w.pop = false;
                            w.find = None;
                            cx.notify();
                        } else {
                            w.open_chats(cx);
                        }
                    })
                    .ok();
                }
            });
        let (session, agent) = (s.chat.session.clone(), s.chat.agent.clone());
        let (host, frame) = (self.host(), self.frame.clone());
        let more = artoo_ui_kit::components::icon_button(
            "agents-chat-more",
            "ellipsis",
            artoo_ui_kit::components::Size::Row,
        )
        .tip("More: Rename, Archive, Delete…")
        .on_click(move |e: &ClickEvent, _, cx| {
            let at = e.position();
            let w = this.clone();
            let (rename, archive, delete) = (session.clone(), session.clone(), session.clone());
            let (agent, host, frame) = (agent.clone(), host.clone(), frame.clone());
            let (w1, w2) = (w.clone(), w);
            frame.menu(
                at,
                vec![
                    vec![
                        MenuItem::new("Rename…", move |_, cx| {
                            if let Some(host) = &host {
                                host.act(
                                    Act::NameChat {
                                        session: rename.clone(),
                                        agent: agent.clone(),
                                    },
                                    cx,
                                );
                            }
                        })
                        .icon("pencil"),
                        MenuItem::new("Archive", move |_, cx| {
                            w1.update(cx, |w, cx| {
                                w.archive(std::slice::from_ref(&archive), true, cx)
                            })
                            .ok();
                        })
                        .icon("archive"),
                    ],
                    vec![
                        MenuItem::new("Delete…", move |_, cx| {
                            w2.update(cx, |w, cx| w.ask_delete(delete.clone(), at, cx))
                                .ok();
                        })
                        .icon("trash"),
                    ],
                ],
                cx,
            );
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(pick)
            .child(div().flex_1())
            .child(more)
            .into_any_element()
    }

    /// A session: its head, then its discussions (`threads`) — what needs you first —, and while there are drafts the
    /// field for a message to go with them and Send all at the foot, as a request's Discussions window has Submit
    /// review (the owner, 2026-11-27: no chat).
    fn session_view(&self, s: &Session, cx: &mut Context<Self>) -> AnyElement {
        let chats = self.chats.read(cx);
        let listening = chats.listening();
        let mark = chats.mark(&s.chat.session);
        let comments = self.comments.read(cx).list.clone();
        let groups = threads::grouped(&comments, &s.chat, &chats.list, &|x: &str| {
            listening.contains(x)
        });
        let drafts = groups
            .iter()
            .find(|(g, _)| *g == Group::Drafts)
            .map_or(0, |(_, l)| l.len());
        // While something needs you, the rest start folded under their counts (Design round 75); Done always does.
        let needs_you = groups.iter().any(|(g, _)| *g == Group::NeedsYou);
        let starts_folded =
            |g: Group, needs_you: bool| g == Group::Done || (needs_you && g != Group::NeedsYou);
        let host = self.host();
        let this = cx.entity().downgrade();
        let (fold_this, own_this) = (this.clone(), this);
        let look = Rc::new(threads::Look {
            agent: s.chat.agent.clone(),
            mark,
            rich: host.as_ref().is_none_or(|h| h.rich(cx)),
            host,
            folder: s.chat.repo.clone(),
            session: s.chat.session.clone(),
            title: s.chat.title.clone(),
            folded: [
                Group::NeedsYou,
                Group::Drafts,
                Group::WithAgent,
                Group::Done,
            ]
            .into_iter()
            .filter(|g| self.flipped.contains(g) != starts_folded(*g, needs_you))
            .collect(),
            fold: Rc::new(move |group, cx| {
                fold_this
                    .update(cx, |w, cx| {
                        if !w.flipped.remove(&group) {
                            w.flipped.insert(group);
                        }
                        cx.notify();
                    })
                    .ok();
            }),
            own: Rc::new(move |own, cx| {
                own_this.update(cx, |w, cx| w.own(own, cx)).ok();
            }),
        });
        let body = if groups.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .px(px(24.))
                .text_center()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Nothing between you yet"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(format!(
                            "A comment you write for {} on a line comes here; so does each thing it asks you.",
                            s.chat.agent.trim_end_matches(" Code")
                        )),
                )
                .into_any_element()
        } else {
            div()
                .id("agents-threads")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt(px(4.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .children(threads::view(&groups, &look, cx))
                .into_any_element()
        };
        let foot = (drafts > 0).then(|| {
            let all = discussion::button(
                "agents-send-all",
                format!("Send all · {drafts}"),
                None,
                Button::Primary(mark.1),
            )
            .h(px(28.))
            .px(px(10.))
            .tooltip_show_delay(hover::LONG)
            .tooltip(move |_, cx| {
                cx.new(|_| {
                    hover::TipOwned(
                        format!("{}  \u{21b5}", drafts_view::send_all_tip(drafts)).into(),
                    )
                })
                .into()
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.send_all(cx)));
            div()
                .flex_none()
                .border_t_1()
                .border_color(theme::island_border())
                .pt(px(4.))
                .child(field_row(
                    self.note_area.field_of(
                        &self.note,
                        true,
                        "Additional message\u{2026}",
                        true,
                        |w: &mut AgentsWindow| Some(&mut w.note_area),
                        cx.entity().downgrade(),
                    ),
                    all,
                ))
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(body)
            .children(foot)
            .into_any_element()
    }

    /// What the window does to a comment itself: closed, opened again as a draft, taken back from a chat that has
    /// not taken it.
    fn own(&mut self, own: Own, cx: &mut Context<Self>) {
        crate::comments::change(&self.comments, cx, |c| match own {
            Own::Close(id) => c.change(id, |c| c.state = State::Resolved),
            Own::Reopen(id) => c.change(id, |c| c.state = State::Draft),
            Own::TakeBack(id) => c.withdraw(id),
        });
        cx.notify();
    }

    /// Send all: your message first when there is one, then each comment as a message of its own, to the open
    /// session.
    fn send_all(&mut self, cx: &mut Context<Self>) {
        let list = self.sessions(cx);
        let Some(chat) = self.open_session(&list).map(|s| s.chat.clone()) else {
            return;
        };
        let chats = &self.chats.read(cx).list;
        let ids: Vec<u64> = sessions::drafts_of(&self.comments.read(cx).list, &chat, chats)
            .iter()
            .map(|c| c.id)
            .collect();
        let (Some(main), Some(host)) = (self.main(cx), self.host()) else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        review::send_all_message(&main, &chat.session, &self.note, &ids, format::now());
        host.act(
            Act::SendTo {
                ids,
                session: chat.session,
                title: chat.title,
            },
            cx,
        );
        self.note.clear();
        self.note_area = Area::default();
        self.refresh_chats(cx);
        cx.notify();
    }

    /// A typed key while the tab has the keyboard: the message to go with the drafts. ↵ sends them all, ⇧↵ breaks
    /// the line.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if !self.typing.get() {
            return;
        }
        if self.find.is_some() && (self.at_list(cx) || self.pop) {
            return self.find_key(key, cx);
        }
        if key.key == "enter" {
            if key.modifiers.shift {
                input::sync(&self.note, &mut self.note_area.edit);
                self.note_area.edit.insert("\n");
                self.note = self.note_area.edit.text().to_owned();
                return cx.notify();
            }
            return self.send_all(cx);
        }
        input::edit_area(&mut self.note, &mut self.note_area.edit, key, cx);
        cx.notify();
    }
}

impl Render for AgentsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.sessions(cx);
        // The first chat open, the chats' list over it (The Design's 208).
        if self.snapshot.get() == Some("chats")
            && let Some(first) = list.first()
        {
            self.snapshot.take();
            self.level = Level::Chat(first.chat.session.clone());
            self.row = Some(first.chat.session.clone());
            self.pop = true;
        }
        let drafts = (self.open_session(&list)).map_or(0, |s| {
            let chats = &self.chats.read(cx).list;
            sessions::drafts(&self.comments.read(cx).list, &s.chat, chats)
        });
        // The keys go to the drafts' message in a session, to Find a chat over the list.
        let at_list = self.open_session(&list).is_none() && !list.is_empty();
        self.typing.set(if at_list || self.pop {
            self.find.is_some()
        } else {
            drafts > 0
        });
        if let Some(open_chat) = self.open_session(&list).map(|s| s.chat.clone())
            && let Some(act) = self.snapshot.take()
        {
            let chats = &self.chats.read(cx).list;
            let first = sessions::drafts_of(&self.comments.read(cx).list, &open_chat, chats)
                .first()
                .map(|c| c.id);
            if act == "jump"
                && let (Some(host), Some(id)) = (self.host(), first)
            {
                cx.defer(move |cx| host.act(Act::Show(id), cx));
            }
            if act == "send-all" {
                cx.spawn(async move |this, cx| {
                    let _ = this.update(cx, |w, cx| w.send_all(cx));
                })
                .detach();
            }
        }
        let changes = list.is_empty().then(|| self.agent_changes(cx)).flatten();
        let body = if list.is_empty() {
            // Drafts written with no session to take them are listed, not hidden behind the stripe's count (the
            // owner, 2026-12-03: "2 drafts" could not be found). An agent's notes on the page fill the window alone,
            // no word of sessions under them (The Design's 217).
            match (self.unsent(cx), &changes) {
                (Some(unsent), _) => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(unsent)
                    .child(self.empty(cx))
                    .into_any_element(),
                (None, Some(_)) => div().into_any_element(),
                (None, None) => self.empty(cx),
            }
        } else if let Some(open) = self.open_session(&list) {
            let view = self.session_view(open, cx);
            match self.pop {
                true => div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(view)
                    .child(self.chats_pop(&list, cx))
                    .into_any_element(),
                false => view,
            }
        } else {
            self.list(&list, cx)
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(changes)
            .child(body)
    }
}
