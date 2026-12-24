//! Which chat a comment goes to (the owner, 2026-12-24: several chats at once in one folder). Nothing here guesses by
//! who beat last, so a target never moves by itself:
//!
//! 1. a comment keeps the chat it was written for (`Comment::sent`, before it is sent: `bind`), a thread its own;
//! 2. a page keeps the chat that opened its changes, or the one picked there since — the last of the two said;
//! 3. else the only chat on the page's branch, else the chat last written to, else the only one that listens;
//! 4. else none: the reviewer is asked. A chat that ended is never replaced by another without a word.
//!
//! A chat that goes on under another session (Claude Code's /clear) is followed there. Kept per project in
//! `targets/`, with each chat's place among the project's (its hue, its number), so both stay as chats come and go.

use crate::agents::{Chat, Life};
use crate::review;
use artoo_agents_api::aim::Aim;
use artoo_agents_api::comment::{Comment, Sent, State};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many pages keep their chat, and how many chats their place.
const KEPT: usize = 200;

/// The hues a chat's mark has (`Chats::mark`).
pub const HUES: usize = 4;

/// A chat as it was when it was picked, to name it once it is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub session: String,
    pub agent: String,
    pub title: String,
    /// Its process: it may go on under another session.
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    at: i64,
}

impl Kept {
    fn of(chat: &Chat) -> Self {
        Self {
            session: chat.session.clone(),
            agent: chat.agent.clone(),
            title: chat.title.clone(),
            pid: chat.pid,
            at: crate::agents::now(),
        }
    }

    /// Ended: what is said of it, and kept by a draft written for it.
    fn gone(&self) -> Aim {
        Aim::Gone(Sent {
            session: self.session.clone(),
            title: self.title.clone(),
            ..Default::default()
        })
    }
}

fn to(chat: &Chat) -> Aim {
    Aim::Chat(Box::new(chat.clone()))
}

/// A chat's place among the project's: the order it was first seen in, and its hue.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Seen {
    n: u64,
    hue: usize,
}

/// A project's targets.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Targets {
    /// By the page's route, or `branch:<name>` where the page is no item of its own (`branch_key`).
    pages: BTreeMap<String, Kept>,
    /// The chat last written to or picked.
    last: Option<Kept>,
    seen: BTreeMap<String, Seen>,
    #[serde(skip)]
    root: Option<PathBuf>,
    #[serde(skip)]
    stamp: Option<SystemTime>,
}

/// The key of a branch's notes, for a page that is no item of its own.
pub fn branch_key(branch: &str) -> String {
    format!("branch:{branch}")
}

/// Whether what is sent to `chat` reaches it: it listens; it sleeps, and takes it when it is written in; or it works,
/// its watcher ended with what it brought, its process there.
pub fn reachable(chat: &Chat) -> bool {
    chat.listening()
        || chat.asleep()
        || (chat.life == Life::Here && chat.pid != 0 && crate::platform::alive(chat.pid))
}

/// Chat `session` among `chats`, or the one its process (`pid`, when it is known) goes on as; none once it is gone.
pub fn follow<'a>(session: &str, pid: u32, chats: &'a [Chat]) -> Option<&'a Chat> {
    let known = chats.iter().find(|c| c.session == session);
    if let Some(chat) = known.filter(|c| reachable(c)) {
        return Some(chat);
    }
    let pid = known.map_or(pid, |c| c.pid);
    chats
        .iter()
        .find(|c| pid != 0 && c.pid == pid && c.session != session && c.listening())
}

/// The chat a comment was written for, or sent to.
pub fn bound(comment: &Comment) -> Option<&Sent> {
    comment.sent.as_ref().filter(|s| !s.session.is_empty())
}

/// The only one of `chats` that listens and `is`.
fn only(chats: &[Chat], is: impl Fn(&Chat) -> bool) -> Option<&Chat> {
    let mut found = chats.iter().filter(|c| c.listening() && is(c));
    found.next().filter(|_| found.next().is_none())
}

impl Targets {
    fn store(root: &Path) -> String {
        format!("targets/{}.json", review::key(root))
    }

    /// `root`'s read again when another window changed them.
    pub fn read(&mut self, root: &Path) {
        let stamp = crate::platform::data_dir()
            .and_then(|dir| std::fs::metadata(dir.join(Self::store(root))).ok())
            .and_then(|m| m.modified().ok());
        if self.root.as_deref() == Some(root) && self.stamp == stamp {
            return;
        }
        *self = serde_json::from_str(&crate::storage::read(&Self::store(root))).unwrap_or_default();
        self.root = Some(root.to_owned());
        self.stamp = stamp;
    }

    /// Kept as they are now.
    fn save(&mut self) {
        while self.pages.len() > KEPT {
            let oldest = (self.pages.iter())
                .min_by_key(|(_, k)| k.at)
                .map(|(key, _)| key.clone());
            self.pages.remove(&oldest.unwrap_or_default());
        }
        let Some(root) = self.root.clone() else {
            return;
        };
        if let Ok(body) = serde_json::to_string_pretty(self) {
            crate::storage::save_private(&Self::store(&root), body);
        }
        self.stamp = crate::platform::data_dir()
            .and_then(|dir| std::fs::metadata(dir.join(Self::store(&root))).ok())
            .and_then(|m| m.modified().ok());
    }

    /// Page `page`'s comments go to `chat` from now on; without a page, `chat` is the one last written to.
    pub fn set(&mut self, page: Option<&str>, chat: &Chat) {
        let kept = Kept::of(chat);
        if let Some(page) = page {
            self.pages.insert(page.to_owned(), kept.clone());
        }
        self.last = Some(kept);
        self.save();
    }

    /// Chat `chat` opened page `page`: its comments go there from now on. `over`, whatever was picked before.
    pub fn opened(&mut self, page: &str, chat: &Chat, over: bool) {
        if over || !self.pages.contains_key(page) {
            self.pages.insert(page.to_owned(), Kept::of(chat));
            self.save();
        }
    }

    /// Where a comment written on `page` goes, `branch` the page's.
    pub fn aim(&self, page: Option<&str>, branch: Option<&str>, chats: &[Chat]) -> Aim {
        let by_branch = branch.map(branch_key);
        let kept = [page, by_branch.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|key| self.pages.get(key));
        if let Some(kept) = kept {
            return match follow(&kept.session, kept.pid, chats).or_else(|| only(chats, |_| true)) {
                Some(chat) => to(chat),
                None => kept.gone(),
            };
        }
        let last = || (self.last.as_ref()).and_then(|k| follow(&k.session, k.pid, chats));
        branch
            .and_then(|b| only(chats, |c| c.branch == b))
            .or_else(last)
            .or_else(|| only(chats, |_| true))
            .map_or(Aim::Ask, to)
    }

    /// Where a comment being written for `chat` goes: there still, or it ended meanwhile.
    pub fn still(chat: &Chat, chats: &[Chat]) -> Aim {
        follow(&chat.session, chat.pid, chats).map_or_else(|| Kept::of(chat).gone(), to)
    }

    /// Where `comment` goes: the chat it was written for, else what its branch says.
    pub fn aim_of(&self, comment: &Comment, chats: &[Chat]) -> Aim {
        let Some(kept) = bound(comment) else {
            return self.aim(None, comment.branch.as_deref(), chats);
        };
        match follow(&kept.session, 0, chats) {
            Some(chat) => to(chat),
            None => Aim::Gone(Sent {
                session: kept.session.clone(),
                title: kept.title.clone(),
                ..Default::default()
            }),
        }
    }

    /// Each of `chats` not seen before takes the next place and the hue fewest of the others have.
    pub fn see(&mut self, chats: &[Chat]) {
        let mut new: Vec<&str> = (chats.iter().map(|c| c.session.as_str()))
            .filter(|s| !self.seen.contains_key(*s))
            .collect();
        if new.is_empty() {
            return;
        }
        new.sort_unstable();
        for session in new {
            let n = self.seen.values().map(|s| s.n).max().unwrap_or(0) + 1;
            let worn = |hue: usize| {
                (chats.iter())
                    .filter(|c| self.seen.get(&c.session).is_some_and(|s| s.hue == hue))
                    .count()
            };
            let hue = (0..HUES).min_by_key(|&h| worn(h)).unwrap_or(0);
            self.seen.insert(session.to_owned(), Seen { n, hue });
        }
        while self.seen.len() > KEPT.max(chats.len()) {
            let oldest = (self.seen.iter())
                .filter(|(s, _)| !chats.iter().any(|c| c.session == **s))
                .min_by_key(|(_, s)| s.n)
                .map(|(s, _)| s.clone());
            self.seen.remove(&oldest.unwrap_or_default());
        }
        self.save();
    }

    /// Chat `session`'s hue, once seen.
    pub fn hue(&self, session: &str) -> Option<usize> {
        self.seen.get(session).map(|s| s.hue % HUES)
    }

    /// The chats a comment can go to, each always at its own place.
    pub fn offered(&self, chats: &[Chat]) -> Vec<Chat> {
        let mut out: Vec<Chat> = chats.iter().filter(|c| reachable(c)).cloned().collect();
        out.sort_by_key(|c| {
            let n = self.seen.get(&c.session).map_or(u64::MAX, |s| s.n);
            (n, c.session.clone())
        });
        out
    }
}

/// Whether `comment` waits, unsent, for the chat it was written for.
pub fn waits_for(comment: &Comment, session: &str, chats: &[Chat]) -> Option<bool> {
    let to = bound(comment).filter(|_| comment.state == State::Draft)?;
    follow(&to.session, 0, chats).map(|c| c.session == session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::now;
    use artoo_agents_api::aim::bind;

    fn chat(session: &str, branch: &str) -> Chat {
        Chat {
            session: session.into(),
            title: format!("chat {session}"),
            branch: branch.into(),
            watcher: 1,
            beat: now(),
            ..Default::default()
        }
    }

    fn goes(aim: Aim) -> String {
        match aim {
            Aim::Chat(c) => c.session,
            Aim::Gone(k) => format!("gone {}", k.session),
            Aim::Ask => "ask".into(),
        }
    }

    #[test]
    fn a_new_chat_never_takes_the_target() {
        let mut t = Targets::default();
        let (a, b) = (chat("a", "main"), chat("b", "main"));
        // One chat: no question.
        assert_eq!(
            goes(t.aim(None, Some("main"), std::slice::from_ref(&a))),
            "a"
        );
        // Two on one branch and none written to: asked, whichever beat last.
        assert_eq!(
            goes(t.aim(None, Some("main"), &[b.clone(), a.clone()])),
            "ask"
        );
        t.set(None, &a);
        assert_eq!(
            goes(t.aim(None, Some("main"), &[b.clone(), a.clone()])),
            "a"
        );
        assert_eq!(goes(t.aim(None, Some("main"), &[a, b])), "a");
    }

    #[test]
    fn a_page_goes_to_the_chat_that_opened_it_until_another_is_picked() {
        let mut t = Targets::default();
        let all = [chat("a", "main"), chat("b", "main")];
        t.set(None, &all[0]);
        t.opened("page", &all[1], true);
        assert_eq!(goes(t.aim(Some("page"), Some("main"), &all)), "b");
        // Another page is as it was.
        assert_eq!(goes(t.aim(Some("other"), Some("main"), &all)), "a");
        t.set(Some("page"), &all[0]);
        assert_eq!(goes(t.aim(Some("page"), Some("main"), &all)), "a");
        // Comments left on it take nothing over; its changes opened anew do.
        t.opened("page", &all[1], false);
        assert_eq!(goes(t.aim(Some("page"), Some("main"), &all)), "a");
        t.opened("page", &all[1], true);
        assert_eq!(goes(t.aim(Some("page"), Some("main"), &all)), "b");
    }

    #[test]
    fn the_only_chat_in_a_worktree_takes_its_branch() {
        let mut t = Targets::default();
        let all = [chat("a", "main"), chat("b", "feature"), chat("c", "main")];
        t.set(None, &all[0]);
        assert_eq!(goes(t.aim(None, Some("feature"), &all)), "b");
        assert_eq!(goes(t.aim(None, Some("main"), &all)), "a");
    }

    #[test]
    fn an_ended_chat_is_asked_about_and_one_cleared_followed() {
        let mut t = Targets::default();
        let mut a = chat("a", "main");
        a.pid = 7;
        t.set(Some("page"), &a);
        let others = [chat("b", "main"), chat("c", "main")];
        assert_eq!(goes(t.aim(Some("page"), None, &others)), "gone a");
        // Its process went on under another session.
        let mut cleared = chat("d", "main");
        cleared.pid = 7;
        let mut ended = a.clone();
        ended.life = Life::Ended;
        ended.beat = 0;
        let all = [chat("b", "main"), cleared, ended];
        assert_eq!(goes(t.aim(Some("page"), None, &all)), "d");
        // Written while the composer said it ended, a draft still asks once another was written to.
        let gone = t.aim(Some("page"), None, &others);
        let kept = Comment {
            sent: gone.bound(),
            ..Default::default()
        };
        t.set(None, &others[0]);
        assert_eq!(goes(t.aim_of(&kept, &others)), "gone a");
        // A draft written for it goes along; one for a chat gone asks, though another listens.
        let draft = |session: &str| Comment {
            sent: Some(bind(&chat(session, ""))),
            ..Default::default()
        };
        assert_eq!(goes(t.aim_of(&draft("a"), &all)), "d");
        assert_eq!(goes(t.aim_of(&draft("x"), &all)), "gone x");
        assert_eq!(waits_for(&draft("a"), "d", &all), Some(true));
        assert_eq!(waits_for(&draft("a"), "b", &all), Some(false));
        assert_eq!(waits_for(&draft("x"), "b", &all), None);
    }

    #[test]
    fn a_chat_at_work_or_asleep_keeps_its_comments() {
        let mut working = chat("a", "main");
        working.beat = 0;
        working.pid = std::process::id();
        assert!(!working.listening());
        assert!(reachable(&working));
        let mut asleep = chat("b", "main");
        (asleep.beat, asleep.life) = (0, Life::Asleep);
        assert!(reachable(&asleep));
        let mut ended = working.clone();
        ended.life = Life::Ended;
        assert!(!reachable(&ended));
    }

    #[test]
    fn a_chat_keeps_its_hue_and_number() {
        let mut t = Targets::default();
        let (a, b, c) = (chat("m", ""), chat("z", ""), chat("a", ""));
        t.see(&[a.clone(), b.clone()]);
        let hue = t.hue("z");
        t.see(&[c.clone(), a.clone(), b.clone()]);
        assert_eq!(t.hue("z"), hue);
        let order: Vec<String> = (t.offered(&[c, b, a]).iter())
            .map(|c| c.session.clone())
            .collect();
        assert_eq!(order, ["m", "z", "a"]);
    }
}
