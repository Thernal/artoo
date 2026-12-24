//! A tab's chats (#77, #94, #117): this repository's, read again on every beat of the poll — the stripe shows who
//! listens, a toast who comes and goes —, the one a page's comments go to (`targets`) and a chat's mark. The reviewer's comments they carry are the tab's, handed in.

use crate::agents::{self, Bus, Chat};
use crate::review::{Comment, State};
use crate::targets::Targets;
use artoo_agents_api::aim::Aim;
use artoo_agents_api::bus::Mark;
use artoo_agents_api::tab::Said;
use artoo_core::labels;
use artoo_ui_kit::theme;
use gpui::{Context, Rgba, Task};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The chats of a tab's repository.
#[derive(Default)]
pub struct Chats {
    /// As last read; one long gone with nothing of the review on it is left out (#77).
    pub list: Vec<Chat>,
    /// Read once: from then on their coming and going is said.
    known: bool,
    /// Which chat each page's comments go to, and each chat's place (`crate::targets`).
    pub targets: Targets,
    /// The providers' beat under way (`beat_providers`).
    providers_task: Option<Task<()>>,
    /// The marks agents left on the project's requests — a pending comment of theirs, a request gathered (#148,
    /// #150) —, as last read, and when they last changed (none: read on the next beat).
    pub marks: Vec<Mark>,
    pub marks_stamp: Option<std::time::SystemTime>,
    /// The reviewer's messages and what agents said of their own accord (#220), as last read: the sessions' last
    /// words.
    pub messages: Vec<artoo_agents_api::conversation::Message>,
    pub spoken: Vec<artoo_agents_api::conversation::Said>,
}

impl Chats {
    /// `project`'s marks read again when they changed: whether they did.
    pub fn read_marks(&mut self, project: &Path, cx: &gpui::App) -> bool {
        let folder = artoo_agents_api::bus::folder(cx);
        let stamp = folder.marks_stamp(project);
        if stamp == self.marks_stamp {
            return false;
        }
        self.marks_stamp = stamp;
        self.marks = folder.marks(project);
        true
    }

    /// Agent `agent`'s mark: its letter on the hue of its newest chat here, else the accent.
    pub fn agent_mark(&self, agent: &str) -> (char, Rgba) {
        match (self.list.iter())
            .filter(|c| c.agent == agent)
            .max_by_key(|c| c.beat)
        {
            Some(chat) => self.mark(&chat.session),
            None => (agent.chars().next().unwrap_or('?'), theme::accent()),
        }
    }

    /// A session that runs no watcher of its own (Codex's) listens through the app, and what was sent to one is
    /// handed over (each provider's `beat`, #18) — off the window's thread, one beat at a time; a snapshot leaves the
    /// agents alone. `project` the tab's.
    pub fn beat_providers(&mut self, project: PathBuf, cx: &mut Context<Self>) {
        if artoo_core::storage::snapshot_run() || self.providers_task.is_some() {
            return;
        }
        let providers = artoo_agents_api::provider::all(cx);
        self.providers_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .spawn(async move {
                    for provider in &providers {
                        provider.beat(&project);
                    }
                })
                .await;
            this.update(cx, |this, _| this.providers_task = None).ok();
        }));
    }

    /// The sessions listening now.
    pub fn listening(&self) -> HashSet<String> {
        self.list
            .iter()
            .filter(|c| c.listening())
            .map(|c| c.session.clone())
            .collect()
    }

    /// A chat's mark (#77): its agent's first letter on a hue of its own — the code palette's, never the agent's
    /// purple or the public orange — it keeps as others come and go (`Targets::hue`).
    pub fn mark(&self, session: &str) -> (char, Rgba) {
        let hues = [
            theme::accent(),
            theme::added(),
            theme::renamed(),
            theme::removed(),
        ];
        let mut sessions: Vec<&str> = self.list.iter().map(|c| c.session.as_str()).collect();
        sessions.sort_unstable();
        let at = (self.targets.hue(session))
            .or_else(|| sessions.iter().position(|s| *s == session))
            .unwrap_or(0);
        let letter = self
            .list
            .iter()
            .find(|c| c.session == session)
            .and_then(|c| c.agent.chars().next())
            .unwrap_or('?');
        (letter, hues[at % hues.len()])
    }

    /// Where a comment written on `page`, of `branch`, goes (`Targets::aim`).
    pub fn aim(&self, page: Option<&str>, branch: Option<&str>) -> Aim {
        self.targets.aim(page, branch, &self.list)
    }

    /// Reads `root`'s chats again; whether they changed. One long gone with none of `comments` on it is not
    /// listed (#77).
    pub fn refresh(&mut self, root: Option<&Path>, comments: &[Comment]) -> bool {
        let mut chats = match (root, Bus::new()) {
            (Some(root), Some(bus)) => named(bus.chats(root)),
            _ => Vec::new(),
        };
        chats.retain(|c| {
            c.listening()
                || agents::now() - c.beat < 24 * 3600
                || comments
                    .iter()
                    .any(|n| n.sent.as_ref().is_some_and(|s| s.session == c.session))
        });
        let changed = chats != self.list;
        self.list = chats;
        if let Some(root) = root {
            self.targets.read(root);
            self.targets.see(&self.list);
        }
        if let (Some(root), Some(bus)) = (root, Bus::new()) {
            let (messages, spoken) = (bus.messages(root), bus.said(root));
            if messages != self.messages || spoken != self.spoken {
                self.messages = messages;
                self.spoken = spoken;
                return true;
            }
        }
        changed
    }

    /// The poll's beat: `root`'s chats read again. Whether they changed, and what to say of each that began
    /// listening or went since the last beat — none the first time.
    pub fn beat(&mut self, root: Option<&Path>, comments: &[Comment]) -> (bool, Vec<Said>) {
        let before = self.list.clone();
        let changed = self.refresh(root, comments);
        let said = if changed && self.known {
            self.said(&before, comments)
        } else {
            Vec::new()
        };
        self.known = true;
        (changed, said)
    }

    /// A line for each chat that began listening or went since `before`; one taking notes to work on says nothing
    /// (#77), nor one that fell asleep or went on under another session of its process (Claude Code's /clear).
    fn said(&self, before: &[Chat], comments: &[Comment]) -> Vec<Said> {
        let said_of = |c: &Chat, what: &str, began: bool| Said {
            text: format!("{} {what}", c.agent),
            session: c.session.clone(),
            branch: c.branch.clone(),
            began,
        };
        let working = |session: &str| {
            comments.iter().any(|c| {
                c.state == State::Sent
                    && c.sent
                        .as_ref()
                        .is_some_and(|s| s.session == session && s.delivered)
            })
        };
        let goes_on = |c: &Chat| {
            c.pid != 0
                && (self.list.iter())
                    .any(|o| o.pid == c.pid && o.session != c.session && o.listening())
        };
        let mut said = Vec::new();
        for c in &self.list {
            let was = before.iter().find(|b| b.session == c.session);
            match (was.map(Chat::listening), c.listening()) {
                (None, true) => said.push(said_of(c, "started listening", true)),
                (Some(true), false) if !working(&c.session) && !c.asleep() && !goes_on(c) => {
                    said.push(said_of(c, "stopped listening", false))
                }
                _ => {}
            }
        }
        for b in before {
            if b.listening() && !self.list.iter().any(|c| c.session == b.session) {
                said.push(said_of(b, "stopped listening", false));
            }
        }
        said
    }

    /// Chat `session` stops listening: its record goes, its watcher ends when it finds that, and the hook starts none
    /// for it at the next message, until the agent is asked to listen again.
    pub fn stop_listening(&mut self, session: &str) {
        if let Some(bus) = Bus::new() {
            bus.silence(session, true);
            bus.stop(session);
        }
        self.list.retain(|c| c.session != session);
    }
}

/// Chats by the names they were given (`labels`), the rest by their first message.
pub fn named(mut chats: Vec<Chat>) -> Vec<Chat> {
    for c in &mut chats {
        if let Some(name) = labels::chat(&c.session) {
            c.title = name;
        }
    }
    chats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(session: &str, beat: i64) -> Chat {
        Chat {
            session: session.into(),
            agent: "Codex".into(),
            branch: "feature/ledger-cache".into(),
            watcher: 4242,
            beat,
            ..Default::default()
        }
    }

    #[test]
    fn a_chat_that_began_is_told_with_its_branch_and_session() {
        let chats = Chats {
            list: vec![chat("s1", agents::now())],
            ..Default::default()
        };
        let said = chats.said(&[], &[]);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].text, "Codex started listening");
        assert_eq!(said[0].branch, "feature/ledger-cache");
        assert_eq!(said[0].session, "s1");
        assert!(said[0].began);
    }

    #[test]
    fn a_chat_that_went_is_told_without_a_way_to_stop_it() {
        let before = vec![chat("s1", agents::now())];
        let said = Chats::default().said(&before, &[]);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].text, "Codex stopped listening");
        assert!(!said[0].began);
    }

    #[test]
    fn one_that_fell_asleep_or_went_on_after_clear_is_not_said_to_have_stopped() {
        let before = vec![chat("s1", agents::now())];
        let mut asleep = before[0].clone();
        asleep.life = agents::Life::Asleep;
        let chats = Chats {
            list: vec![asleep.clone()],
            ..Default::default()
        };
        assert!(chats.said(&before, &[]).is_empty());
        // Nor is it news when it wakes.
        let woken = Chats {
            list: before.clone(),
            ..Default::default()
        };
        assert!(woken.said(&[asleep], &[]).is_empty());
        // After /clear: the new session is said, the old one not.
        let mut cleared = chat("s1", agents::now());
        (cleared.pid, cleared.life) = (7, agents::Life::Ended);
        let mut new = chat("s2", agents::now());
        new.pid = 7;
        let chats = Chats {
            list: vec![new, cleared],
            ..Default::default()
        };
        let said = chats.said(&before, &[]);
        assert_eq!(said.len(), 1);
        assert_eq!((said[0].session.as_str(), said[0].began), ("s2", true));
    }
}
