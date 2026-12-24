//! Whom a comment for an agent goes to, as the tab shows and changes it (the owner, 2026-12-24: several chats at once).
//! The rule is the agents' (`artoo_agents::Aim`); here is the page it is asked for, the target held while a comment is
//! written — nothing that happens meanwhile moves it —, the chats a click on the `To:` chip lists, their keys, and a
//! draft's own chip.

use super::Workspace;
use super::composer::{Target, offers_audience};
use super::menu::{Act, Entry};
use super::{format, px, theme};
use crate::bus::Chat;
use crate::comment::Comment;
use artoo_agents_api::aim::Aim;
use artoo_ui_kit::menu::Lead;
use gpui::{App, Context, Pixels, Point, WeakEntity, prelude::*};

/// The keys that pick a chat while a comment is written, the first nine.
const KEYS: [&str; 9] = ["⌥1", "⌥2", "⌥3", "⌥4", "⌥5", "⌥6", "⌥7", "⌥8", "⌥9"];

/// How wide the list of chats is: their names are tasks, a line long.
pub(super) const LIST: f32 = 340.;

/// The chat the comment being written goes to, held from when it was begun.
pub(super) struct Held {
    /// The place it is written on: another place is another comment.
    on: (String, bool, u32),
    chat: Chat,
}

impl Workspace {
    /// The page on screen as targets are kept by: its item's route. None where files are read in Code, which are not
    /// changes anyone opened.
    fn target_page(&self) -> Option<String> {
        if self.nav.space == super::spaces::CODE {
            return None;
        }
        self.item_of(self.nav_page()?).map(|item| item.text())
    }

    fn written_on(&self) -> Option<(String, bool, u32)> {
        let c = self.compose.as_ref()?;
        Some((c.path.clone(), c.old, c.line))
    }

    /// Where a note being written goes: the chat held for it, else what its page says.
    pub(super) fn compose_aim(&self, cx: &App) -> Aim {
        if let Some(held) =
            (self.compose_held.as_ref()).filter(|h| self.written_on() == Some(h.on.clone()))
        {
            return artoo_agents::aim_still(&self.agents, &held.chat, cx);
        }
        artoo_agents::aim(
            &self.agents,
            self.target_page().as_deref(),
            self.page_branch(cx).as_deref(),
            cx,
        )
    }

    /// A comment's field took the keyboard: its target is held as it is now. One written in keeps what it had.
    pub(super) fn hold_target(&mut self, cx: &App) {
        let place = self.written_on();
        let written = (self.compose.as_ref()).is_some_and(|c| !c.edit.text().trim().is_empty());
        if written && self.compose_held.as_ref().map(|h| &h.on) == place.as_ref() {
            return;
        }
        self.compose_held = None;
        if let (Some(on), Aim::Chat(chat)) = (place, self.compose_aim(cx)) {
            self.hold(on, *chat);
        }
    }

    fn hold(&mut self, on: (String, bool, u32), chat: Chat) {
        self.compose_held = Some(Held { on, chat });
    }

    /// `comment` written for the chat its composer named.
    pub(super) fn aimed(&self, mut comment: Comment, cx: &App) -> Comment {
        comment.sent = self.compose_aim(cx).bound();
        comment
    }

    /// The comment being written, and those after it on this page, go to `chat`.
    pub(super) fn aim_compose(&mut self, chat: Chat, cx: &mut Context<Self>) {
        // From everyone on the request to an agent's chat, as ⇥ does.
        if (self.compose.as_ref())
            .is_some_and(|c| c.source() != artoo_ui_kit::discussion::Source::Agent)
        {
            self.toggle_target(cx);
        }
        let (page, branch) = (self.target_page(), self.page_branch(cx));
        artoo_agents::aim_at(&self.agents, page.as_deref(), branch.as_deref(), &chat, cx);
        if let Some(on) = self.written_on() {
            self.hold(on, chat);
        }
        cx.notify();
    }

    /// Whether the comment being written can be for an agent's chat.
    fn takes_chat(&self) -> bool {
        self.compose.as_ref().is_some_and(|c| match c.target {
            Target::Agent | Target::Overview(..) | Target::ThreadNote(_) => true,
            Target::Request(_) | Target::Reply(_) => offers_audience(c.target, &c.path),
            _ => false,
        })
    }

    /// ⌥1…⌥9 while a comment is written: the chat at that place in the `To:` list. Whether it took the key.
    pub(super) fn aim_key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> bool {
        let m = key.modifiers;
        let digit = key
            .key
            .parse::<usize>()
            .ok()
            .filter(|d| (1..=9).contains(d));
        let Some(digit) = digit.filter(|_| m.alt && m.number_of_modifiers() == 1) else {
            return false;
        };
        if !self.takes_chat() {
            return false;
        }
        if let Some(chat) = artoo_agents::offered(&self.agents, cx).get(digit - 1) {
            self.aim_compose(chat.clone(), cx);
        }
        true
    }

    /// ⇥ where only an agent reads it: the next chat, ⇧⇥ the one before.
    pub(super) fn step_chat(&mut self, back: bool, cx: &mut Context<Self>) {
        let chats = artoo_agents::offered(&self.agents, cx);
        if chats.is_empty() {
            return;
        }
        let now = self.compose_aim(cx);
        let at = (now.chat()).and_then(|n| chats.iter().position(|c| c.session == n.session));
        let next = match (at, back) {
            (None, _) => 0,
            (Some(at), false) => (at + 1) % chats.len(),
            (Some(at), true) => (at + chats.len() - 1) % chats.len(),
        };
        self.aim_compose(chats[next].clone(), cx);
    }

    /// Whether ⇥ steps through the chats: more than one to choose from.
    pub(super) fn steps_chats(&self, cx: &App) -> bool {
        artoo_agents::offered(&self.agents, cx).len() > 1
    }

    /// A chat as the `To:` chip and its list name it: the agent's first word and the chat's task
    /// (`Claude · fix the login state`).
    pub(super) fn chat_words(chat: &Chat) -> String {
        let agent = chat.agent.split_whitespace().next().unwrap_or("Agent");
        match chat.title.trim() {
            "" => agent.to_owned(),
            title => format!("{agent} · {}", format::one_line(title, false)),
        }
    }

    /// Where a comment goes, in the chip's words.
    pub(super) fn aim_words(&self, aim: &Aim, cx: &App) -> String {
        match aim {
            Aim::Chat(chat) => Self::chat_words(chat),
            Aim::Gone(kept) if !kept.title.trim().is_empty() => {
                format!(
                    "Choose a chat · {} ended",
                    format::one_line(&kept.title, false)
                )
            }
            Aim::Gone(_) => "Choose a chat · the last one ended".to_owned(),
            Aim::Ask if artoo_agents::offered(&self.agents, cx).is_empty() => {
                "Your agent".to_owned()
            }
            Aim::Ask => "Choose a chat".to_owned(),
        }
    }

    /// The chats to choose from, each always at its place: its letter on its hue, its branch, how it is. `pick` is
    /// what choosing one does, `keys` says the composer's keys pick them.
    fn chat_entries(
        &self,
        now: Option<&str>,
        keys: bool,
        pick: impl Fn(&mut Self, Chat, &mut Context<Self>) + Clone + 'static,
        cx: &App,
    ) -> Vec<Entry> {
        let listening = self.agents.listening(cx);
        (artoo_agents::offered(&self.agents, cx).into_iter())
            .enumerate()
            .map(|(ix, chat)| {
                let (letter, hue) = self.agents.mark(&chat.session, cx);
                let on = now == Some(chat.session.as_str());
                let state = if chat.asleep() {
                    Some("asleep")
                } else {
                    (!listening.contains(&chat.session)).then_some("not listening")
                };
                // Its task leads: the agent, the same for most, is under it with the branch.
                let agent = chat.agent.split_whitespace().next().unwrap_or("Agent");
                let task = format::one_line(&chat.title, false);
                let (words, under) = match (task.is_empty(), chat.branch.is_empty()) {
                    (true, _) => (agent.to_owned(), chat.branch.clone()),
                    (_, true) => (task, agent.to_owned()),
                    _ => (task, format!("{agent} · {}", chat.branch)),
                };
                let pick = pick.clone();
                let mut entry = Entry::new(
                    words,
                    Act::new(move |this: &mut Self, _, cx| pick(this, chat.clone(), cx)),
                )
                .lead(Lead::Letter(letter, hue))
                .picked(on);
                if !under.is_empty() {
                    entry = entry.under(under);
                }
                if let Some(state) = state {
                    entry = entry.detail(state);
                }
                match KEYS.get(ix).filter(|_| keys) {
                    Some(key) => entry.key(key),
                    None => entry,
                }
            })
            .collect()
    }

    /// The composer's `To:` list of chats, the one it goes to ticked while an agent reads it (`agent`).
    pub(super) fn compose_chats(&self, agent: bool, cx: &App) -> Vec<Entry> {
        let aim = self.compose_aim(cx);
        let now = aim.chat().filter(|_| agent).map(|c| c.session.clone());
        self.chat_entries(
            now.as_deref(),
            true,
            |this, chat, cx| this.aim_compose(chat, cx),
            cx,
        )
    }

    /// A comment's chip under your name: the chat it goes to, or went to, on its hue. A draft's opens the list of the
    /// others.
    pub(super) fn chat_chip(
        &self,
        c: &Comment,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> gpui::AnyElement {
        let id = c.id;
        let draft = c.state == crate::comment::State::Draft;
        let aim = artoo_agents::aim_of(&self.agents, c, cx);
        let mark = aim.chat().map(|c| self.agents.mark(&c.session, cx));
        let tone = mark.map_or_else(theme::agent, |(_, hue)| hue);
        let words = match (&aim, &c.sent) {
            (Aim::Chat(_), _) => format!("To {}", self.aim_words(&aim, cx)),
            // Sent, and its chat gone since.
            (_, Some(sent)) if !draft && !sent.title.is_empty() => {
                format!("To {}", format::one_line(&sent.title, false))
            }
            _ if !draft => "To your agent".to_owned(),
            _ => self.aim_words(&aim, cx),
        };
        artoo_ui_kit::controls::badge_look("", Some(tone))
            .id(("comment-to", id))
            .flex_shrink(1.)
            .min_w_0()
            .max_w(px(280.))
            // The hue is the letter's and the frame's: the words stay easy to read.
            .when(mark.is_some(), |s| s.text_color(theme::text()))
            .children(mark.map(|(letter, hue)| artoo_ui_kit::monogram::letter(letter, hue, 12.)))
            .child(super::hover::cut(("comment-to-words", id), words).min_w_0())
            .when(draft, |s| {
                s.child(
                    super::icons::icon("chevron")
                        .size(px(9.))
                        .flex_none()
                        .text_color(tone),
                )
                .cursor_pointer()
                .hover(move |s| s.bg(gpui::Rgba { a: 0.18, ..tone }))
                .on_click(move |event, _, cx| {
                    cx.stop_propagation();
                    let at = event.position();
                    this.update(cx, |this, cx| this.open_draft_chats(id, at, cx))
                        .ok();
                })
            })
            .into_any_element()
    }

    /// The chats draft `id` can go to instead, at `at`.
    pub(super) fn open_draft_chats(&mut self, id: u64, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id) else {
            return;
        };
        let aim = artoo_agents::aim_of(&self.agents, c, cx);
        let now = aim.chat().map(|c| c.session.clone());
        let chats = self.chat_entries(
            now.as_deref(),
            false,
            move |this, chat, cx| {
                artoo_agents::retarget(&this.agents, id, &chat, cx);
                cx.notify();
            },
            cx,
        );
        let other = Entry::new(
            "Send to another chat…",
            Act::new(move |this: &mut Self, _, cx| this.open_agent_pick_for(vec![id], cx)),
        );
        let groups = [chats, vec![other]].into_iter().filter(|g| !g.is_empty());
        self.open_wide(at, groups.collect(), LIST, cx);
    }

    /// Chat `session` opened `item`: comments there go back to it. `over`, whatever was picked there before.
    pub(super) fn opened_by(
        &self,
        item: &artoo_core::route::Route,
        session: Option<&str>,
        over: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(session) = session.filter(|s| !s.is_empty()) {
            artoo_agents::opened(&self.agents, &item.text(), session, over, cx);
        }
    }
}
