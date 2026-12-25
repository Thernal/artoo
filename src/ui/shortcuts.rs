//! The keyboard card's keys, grouped by what one is doing; the frame draws the card
//! (`artoo_shell_api::shortcuts`).

use super::Workspace;
use super::keymap::{self, Keymap, Preset};
use artoo_shell_api::shortcuts::{self, Group, Keys};
use gpui::{Context, prelude::*};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};

/// The card was shown at launch in this run already (a new tab does not show it again).
pub(super) static SHOWN: AtomicBool = AtomicBool::new(false);

/// (group, [(keys, what it does)]).
const GROUPS: &[Group] = &[
    (
        "Move",
        &[
            ("⌃⌘1 ⌃⌘2 ⌃⌘3 ⌃⌘4", "Inbox, Code, Branches, Merge requests"),
            ("Tab ⇧Tab", "next / previous island"),
            ("⌃1", "switch to a branch"),
            ("⌃2 ⌃3 ⌃4", "commits, files, diff"),
            ("j k", "next / previous commit"),
            ("h l  ← →", "previous / next file"),
            (
                "[  ]",
                "on a commit: the one before / after it; else the file",
            ),
            ("n p", "next / previous change"),
            (
                "v  ⇧v",
                "mark the file reviewed and go on · toggle the mark",
            ),
            ("⇧n ⇧p", "next / previous discussion"),
            ("⌥⇧V", "mark all files reviewed / unmark all"),
            ("⌥↓ ⌥↑", "next unreviewed / previous merge request"),
            ("Space ⇧Space", "page down / up"),
            ("esc", "one page up · ⌘W closes what is open"),
            ("⌘[ ⌘]", "back / forward, across spaces"),
        ],
    ),
    (
        "Comment",
        &[
            ("c", "comment by line number"),
            ("↑ ↓ in it", "step the line"),
            ("Tab in the box", "agent / merge request"),
            (
                "⌘↵",
                "add or post · save an agent's proposed edit on screen",
            ),
            (
                "⇧⌘↵",
                "keep pending · submit review (comment, approve, request changes)",
            ),
            ("⌥N ⌥P", "next / previous of your pending comments"),
            ("a", "approve the merge request · take the approval back"),
            (
                "⌘⇧N",
                "the Inbox: mentions, review requests, replies (j k ↵ e)",
            ),
            ("r  x  o", "reply to, resolve, fold a discussion"),
            (
                "e",
                "edit your comment in the discussion · on a request's Overview, your description",
            ),
            ("⇧e", "react to the discussion's newest note"),
            ("⌘⇧D", "show or hide the Discussions window · esc hides it"),
            ("⌥M", "comments as markdown / raw text"),
            ("⌥⌘A", "send the comments for your agent to its chat"),
            ("⇧⌘A", AGENTS_ROW),
            ("⌘B ⌘I ⌘⇧X ⌘⇧E ⌘⇧K", "bold, italic, strike, code, link"),
            ("⌘⇧P in the box", "preview the markdown"),
            // macOS alone: elsewhere those keys are ⇧⌘E's (code).
            #[cfg(target_os = "macos")]
            ("⌃⌘E in the box", "an emoji (☺)"),
        ],
    ),
    (
        "Find",
        &[
            ("⌘K", "search everywhere · ⇥ the next tab, > actions"),
            ("⌘P  ⌘⇧C  ⌘⇧B", "find a file · a commit · a branch"),
            ("⌘⇧R  ⌘⇧P", "find a merge request · an action"),
            ("⌘F", "find in the diff · filter a space's list"),
            ("⌘⌥F", "search all files of the diff"),
            (
                "⌘⇧F",
                "search here: the code, the requests, the tasks, the commits",
            ),
            (
                "⌥⌘P",
                "filter the changed files by path; in Code, pin the tab",
            ),
            ("⌥⌘C", "compare two refs"),
            ("⌥⇧⌘C", "copy the link to this page"),
            (
                "↵  ⌥↵  ⇧⌘C",
                "a link's menu, a picked request: open here · in the browser · copy",
            ),
            ("⇧F10", "the picked request's link menu"),
            (
                "⌘-click",
                "a link in the browser; ⌘ held says where it goes",
            ),
            ("⌘E", "recent places"),
            ("⌘⇧O", "functions and types this file changes"),
            ("B  ⇧B", "bookmark a line · list the bookmarks"),
        ],
    ),
    (
        "View",
        &[
            ("⌥U ⌥D ⌥Z", "split, mode, wrap"),
            ("⌥E ⌥W", "full file, whitespace"),
            ("⌥⌘B", "annotate: who wrote each line"),
            ("⌘J ⌥⌘2", "side panel, fold Changes"),
            ("⌘B", "fold the menu to icons"),
            ("⌘.", "zen: the diff alone, the keys of a review below"),
            ("⌘+  ⌘−  ⌘0", "interface bigger, smaller, actual size"),
            ("⌘T ⇧⌘W ⌘1…9", "tabs"),
            ("⇧⌘M", "new merge request"),
            ("⌥⌘O ⌥⌘R", "the file or folder in its app · in Finder"),
            ("?", "this card"),
            (
                "⌥ ⌥",
                "tapped twice: the keys of what is on screen, until the next key",
            ),
        ],
    ),
];

/// The words of the Agents window's row; its keys are the ones in use.
pub(super) const AGENTS_ROW: &str = "show or hide the Agents window";

/// `GROUPS` with the Agents window's row showing `agents_key` (the preset's or the user's key, not the shipped
/// one); one copy is kept per key, since the card takes its groups for good.
pub(super) fn groups(agents_key: &str) -> &'static [Group] {
    static KEPT: OnceLock<Mutex<HashMap<String, &'static [Group]>>> = OnceLock::new();
    let mut kept = KEPT.get_or_init(Default::default).lock().unwrap();
    if let Some(groups) = kept.get(agents_key) {
        return groups;
    }
    let key: &'static str = Box::leak(agents_key.to_owned().into_boxed_str());
    let groups: Vec<Group> = GROUPS
        .iter()
        .map(|&(title, rows)| {
            let rows: Vec<(&'static str, &'static str)> = rows
                .iter()
                .map(|&(keys, what)| {
                    if what == AGENTS_ROW {
                        (key, what)
                    } else {
                        (keys, what)
                    }
                })
                .collect();
            (title, &*Box::leak(rows.into_boxed_slice()))
        })
        .collect();
    let groups: &'static [Group] = Box::leak(groups.into_boxed_slice());
    kept.insert(agents_key.to_owned(), groups);
    groups
}

/// The key the Agents window has now, as the card writes it.
pub(super) fn agents_key(keymap: &Keymap) -> String {
    // The card writes a letter key in capitals (`⇧⌘A`), as `symbols` leaves it.
    let mut key = keymap.key_now(&artoo_agents::ToggleAgents);
    if key.ends_with(|c: char| c.is_ascii_lowercase()) {
        key = key.to_uppercase();
    }
    key
}

impl Workspace {
    pub(super) fn toggle_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.shortcuts = !self.shortcuts;
        cx.notify();
    }

    pub(super) fn render_shortcuts(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.shortcuts {
            return None;
        }
        let (tab, menus) = (cx.entity().downgrade(), cx.entity().downgrade());
        let settings = tab.clone();
        let keymap = cx.global::<Keymap>();
        let keys = Keys {
            presets: Preset::ALL
                .into_iter()
                .map(|p| (p.label(), p == keymap.preset()))
                .collect(),
            changes: keymap
                .changes()
                .into_iter()
                .map(|(label, keys)| (label, keys.iter().map(|k| keymap::symbols(k)).collect()))
                .collect(),
        };
        Some(shortcuts::card(
            groups(&agents_key(keymap)),
            keys,
            Rc::new(move |cx| {
                tab.update(cx, |this, cx| {
                    this.shortcuts = false;
                    cx.notify()
                })
                .ok();
            }),
            // Change keys: Settings → Keyboard in its place.
            Rc::new(move |cx| {
                settings
                    .update(cx, |this, cx| {
                        this.shortcuts = false;
                        this.settings_query.clear();
                        this.open_settings(cx);
                        this.open_settings_section("keyboard", cx);
                        cx.notify()
                    })
                    .ok();
            }),
            // A preset picked: the menus show its keys.
            Rc::new(move |ix, cx| {
                keymap::set_preset(Preset::ALL[ix], cx);
                menus
                    .update(cx, |this, cx| {
                        this.refresh_menus(cx);
                        cx.notify()
                    })
                    .ok();
            }),
            cx,
        ))
    }
}
