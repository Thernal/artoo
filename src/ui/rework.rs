//! What a person takes back or brings in here, the tab's side (the owner, 2026-12-25; built 2026-12-30): the last
//! commit amended, or undone with its changes kept, a file's changes discarded, the stashes looked at and brought
//! back, and Pull, fast-forward only. Each on their own press, never an agent's; each but Pull and a stash brought
//! back with Undo in its toast. The writes are `artoo_core::git::rework`'s.

use super::menu::{Act, Entry};
use super::nav::Page;
use super::{Header, Workspace, format};
use artoo_core::git::rework::{self, Discarded, Stash};
use artoo_shell_api::MenuItem;
use artoo_shell_api::bar::BarAction;
use artoo_ui_kit::components::{Kind, Size, button_with};
use artoo_ui_kit::format::plural;
use artoo_ui_kit::toast::Words;
use git2::Oid;
use gpui::{App, ClickEvent, Context, Pixels, Point, WeakEntity, prelude::*};

/// What undoing a commit does with what it holds.
const KEPT: &str = "Its changes stay, staged";

impl Workspace {
    /// Whether `id` is the commit checked out, on a branch.
    pub(super) fn is_last_commit(&self, id: Oid, cx: &App) -> bool {
        (self.branch_list(cx).iter()).any(|b| b.is_head && b.tip == id)
    }

    /// The two rows for the last commit: amended, and undone.
    pub(super) fn last_commit_rows(&self) -> Vec<Entry> {
        vec![
            Entry::new(
                "Amend this commit\u{2026}",
                Act::new(|this, _, cx| this.start_amend(cx)),
            ),
            Entry::new(
                "Undo this commit",
                Act::new(|this, _, cx| this.undo_last(cx)),
            )
            .under(KEPT),
        ]
    }

    /// The button beside Commit: what the last commit is, and Amend and Undo of it, each that cannot be said why.
    pub(super) fn last_commit_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.with_last(cx, move |this, last, cx| {
            let row = |label: &str, why: Option<&str>, act: Act| match why {
                Some(why) => Entry::off(label).tip(why),
                None => Entry::new(label, act),
            };
            let rows = vec![
                row(
                    "Amend the last commit\u{2026}",
                    last.no_amend(),
                    Act::new(|this, _, cx| this.start_amend(cx)),
                )
                .under(match last.no_amend() {
                    Some(why) => why.to_owned(),
                    None => last.message.lines().next().unwrap_or_default().to_owned(),
                }),
                row(
                    "Undo the last commit",
                    last.no_undo(),
                    Act::new(|this, _, cx| this.undo_last(cx)),
                )
                .under(last.no_undo().unwrap_or(KEPT)),
            ];
            this.open_menu(at, vec![rows], cx);
        });
    }

    /// `then` with the last commit, read off the main thread; before the first there is none, which is said.
    fn with_last(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, rework::Last, &mut Context<Self>) + 'static,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let read = cx
            .background_executor()
            .spawn(async move { rework::last(&root) });
        cx.spawn(async move |this, cx| {
            let last = read.await;
            this.update(cx, |this, cx| match last {
                Some(last) => then(this, last, cx),
                None => this.toast_info("No commit here yet".into(), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Amend: the working tree on screen, the last commit's message in its field; Commit there makes it again.
    pub(super) fn start_amend(&mut self, cx: &mut Context<Self>) {
        self.with_last(cx, |this, last, cx| {
            if let Some(why) = last.no_amend() {
                this.error = Some(why.into());
                return cx.notify();
            }
            this.rv()
                .set_commit_message(last.message, Some(last.id), cx);
            if !matches!(this.shown_page(), Some(Page::WorkingTree)) {
                this.open_working_tree(cx);
            }
            cx.notify();
        });
    }

    /// Commit pressed while amending `was`: the last commit made again; its toast's Undo puts the one before back.
    pub(super) fn amend_commit(&mut self, was: Oid, message: String, cx: &mut Context<Self>) {
        let subject = message.lines().next().unwrap_or_default().to_owned();
        self.git_write(
            move |root| {
                let short = rework::amend(root, was, &message)?;
                let now = rework::last(root).ok_or("No commit here yet")?;
                Ok((short, now.id))
            },
            move |this, done, cx| {
                this.rv()
                    .committed(done.as_ref().map(drop).map_err(drop), cx);
                let Ok((short, now)) = done else {
                    return;
                };
                this.reload_branches(cx);
                let words = Words::new(format!("Amended, now {short}")).about(subject);
                this.toast_undo(words, move |this, cx| this.put_back(now, was, cx), cx);
            },
            cx,
        );
    }

    /// Undo the last commit: its changes stay, staged, its message in the working tree's field unless something is
    /// being written there.
    pub(super) fn undo_last(&mut self, cx: &mut Context<Self>) {
        self.with_last(cx, |this, last, cx| {
            if let Some(why) = last.no_undo() {
                this.error = Some(why.into());
                return cx.notify();
            }
            let (was, message) = (last.id, last.message);
            let subject = message.lines().next().unwrap_or_default().to_owned();
            this.git_write(
                move |root| {
                    rework::undo_commit(root, was)?;
                    Ok(rework::last(root).ok_or("No commit here yet")?.id)
                },
                move |this, done, cx| {
                    let Ok(now) = done else {
                        return;
                    };
                    let rv = this.rv();
                    if rv.commit_message(cx).trim().is_empty() {
                        rv.set_commit_message(message.clone(), None, cx);
                    }
                    this.reload_branches(cx);
                    let words = Words::new("Commit undone, its changes are staged").about(subject);
                    let undo = move |this: &mut Self, cx: &mut Context<Self>| {
                        // Its words go from the field with it, unless they were changed.
                        let rv = this.rv();
                        if rv.commit_message(cx) == message {
                            rv.set_commit_message(String::new(), None, cx);
                        }
                        this.put_back(now, was, cx);
                    };
                    this.toast_undo(words, undo, cx);
                },
                cx,
            );
        });
    }

    /// The branch put back at commit `to` from `from`.
    fn put_back(&mut self, from: Oid, to: Oid, cx: &mut Context<Self>) {
        self.git_write(
            move |root| rework::back_to(root, from, to),
            |this, _, cx| this.reload_branches(cx),
            cx,
        );
    }

    fn reload_branches(&mut self, cx: &mut Context<Self>) {
        if let Some(branches) = self.branches() {
            branches.reload(cx);
        }
    }

    /// Discard changes for files `ixs` of the working tree on screen, in a file's menu; none in any other diff.
    pub(super) fn discard_row(&self, ixs: &[usize], cx: &App) -> Option<Entry> {
        let diff = self.shown_diff(cx)?;
        let Header::WorkingTree {
            only_unstaged,
            since: None,
        } = &diff.header
        else {
            return None;
        };
        // Each group on its own: a staged file goes back to the last commit, the other to what is staged.
        let first_staged = match only_unstaged {
            true => usize::MAX,
            false => diff.tags.unstaged.unwrap_or(usize::MAX),
        };
        let mut groups: [Vec<String>; 2] = Default::default();
        let mut files = 0;
        for ix in ixs {
            let Some(f) = diff.files.get(*ix) else {
                continue;
            };
            files += 1;
            let group = &mut groups[usize::from(*ix >= first_staged)];
            // A renamed file is both: the new one goes, the old one comes back.
            for path in [&f.old_path, &f.new_path].into_iter().flatten() {
                if !group.contains(path) {
                    group.push(path.clone());
                }
            }
        }
        let label = match files {
            0 => return None,
            1 => "Discard changes".to_owned(),
            n => format!("Discard changes of {n} files"),
        };
        let act = Act::new(move |this, _, cx| this.discard_files(groups.clone(), files, cx));
        Some(Entry::new(label, act).danger())
    }

    /// `[not staged, staged]` paths' changes discarded, `files` files of them; the toast's Undo has them back.
    fn discard_files(
        &mut self,
        [unstaged, staged]: [Vec<String>; 2],
        files: usize,
        cx: &mut Context<Self>,
    ) {
        let one = (unstaged.iter().chain(&staged).last()).filter(|_| files == 1);
        let said = Words::new("Discarded the changes").about(match one {
            Some(path) => path.rsplit('/').next().unwrap_or(path).to_owned(),
            None => plural(files, "file"),
        });
        self.git_write(
            move |root| {
                let paths = |of: &'_ [String]| of.iter().map(String::clone).collect::<Vec<_>>();
                let mut kept: Vec<Vec<Discarded>> = Vec::new();
                // What is not staged first: a file in both goes to the index, then to the last commit.
                for (of, all) in [(paths(&unstaged), false), (paths(&staged), true)] {
                    if of.is_empty() {
                        continue;
                    }
                    let of: Vec<&str> = of.iter().map(String::as_str).collect();
                    match rework::discard(root, &of, all) {
                        Ok(done) => kept.push(done),
                        Err(why) => {
                            for done in kept.iter().rev() {
                                rework::undiscard(root, done)?;
                            }
                            return Err(why);
                        }
                    }
                }
                Ok(kept)
            },
            move |this, done, cx| {
                let Ok(kept) = done else {
                    return;
                };
                let undo = move |this: &mut Self, cx: &mut Context<Self>| {
                    let kept = kept.clone();
                    this.git_write(
                        move |root| {
                            (kept.iter().rev()).try_for_each(|done| rework::undiscard(root, done))
                        },
                        |_, _, _| {},
                        cx,
                    );
                };
                this.toast_undo(said, undo, cx);
            },
            cx,
        );
    }

    /// The stashes, and how the branch checked out stands to its remote's, read again off the main thread: the working
    /// tree or the branches changed, or the stashes' list opens (`then`).
    pub(super) fn read_own(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let Some(root) = self.root.clone().filter(|_| !self.plain) else {
            return;
        };
        let read = cx
            .background_executor()
            .spawn(async move { (rework::stashes(&root), rework::apart(&root)) });
        cx.spawn(async move |this, cx| {
            let (list, apart) = read.await;
            this.update(cx, |this, cx| {
                if this.stashes != list || this.apart != apart {
                    (this.stashes, this.apart) = (list, apart);
                    cx.notify();
                }
                then(this, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The list of the stashes, dropped from its button, or alone in ⌘K's window.
    pub(super) fn open_stashes(
        &mut self,
        under: Option<gpui::Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        self.read_own(cx, move |this, cx| match under {
            Some(under) => this.search_under(super::palette_lists::STASHES, under, cx),
            None => this.search(super::palette_lists::STASHES, cx),
        });
    }

    /// Stash `stash` looked at: what it holds against the commit it was made on, a page as a comparison is.
    pub(super) fn show_stash(&mut self, stash: Stash, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let id = stash.id;
        let read = (cx.background_executor()).spawn(async move { rework::stash_sides(&root, id) });
        cx.spawn(async move |this, cx| {
            let sides = read.await;
            this.update(cx, |this, cx| match sides {
                Ok((base, whole)) => {
                    let base = (format::short(base), base);
                    let name = artoo_branches_api::stash_side(&format::short(id), &stash.words);
                    let head = (name, whole);
                    this.go_page(Page::Compare(base, head, false).route(), cx);
                }
                Err(why) => {
                    this.error = Some(why.into());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The stash a comparison's head side `name` is, while it is in the list.
    fn stash_named(&self, name: &str) -> Option<&Stash> {
        let (short, _) = artoo_branches_api::stash_of(name)?;
        (self.stashes.iter()).find(|s| s.id.to_string().starts_with(short))
    }

    /// A stash's page: Bring back in its bar, once it is known to be in the list; `Some(None)` for one that is gone.
    pub(super) fn stash_action(
        &self,
        head: &str,
        tab: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> Option<Option<BarAction>> {
        artoo_branches_api::stash_of(head)?;
        let Some(stash) = self.stash_named(head).cloned() else {
            return Some(None);
        };
        let folded = stash.clone();
        let button = button_with(
            "bar-unstash",
            Kind::Primary,
            Size::Bar,
            Some("archive"),
            "Bring back",
        )
        .on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| this.bring_back(stash.clone(), cx)),
        );
        Some(Some(BarAction::new("unstash", button).folds(
            MenuItem::new(
                "Bring back",
                super::bar::on_tab(tab, move |this, cx| this.bring_back(folded.clone(), cx)),
            ),
        )))
    }

    /// Bring back: stash `stash` in the working tree again and out of the list.
    fn bring_back(&mut self, stash: Stash, cx: &mut Context<Self>) {
        let id = stash.id;
        self.git_write(
            move |root| rework::unstash(root, id),
            move |this, done, cx| {
                this.read_own(cx, |_, _| {});
                if done.is_ok() {
                    let words = Words::new("Stash brought back").about(stash.words);
                    this.toasts.update(cx, |t, cx| t.show(words, true, cx));
                    // Its page has nothing left to say.
                    let page = this.nav_page().and_then(|p| this.item_of(p));
                    this.open_working_tree(cx);
                    if let Some(page) = page {
                        this.close_now(&page, cx);
                    }
                }
            },
            cx,
        );
    }

    /// The stashes in the working tree's bar, how many there are, their list dropped from it.
    pub(super) fn stashes_action(
        &self,
        tab: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> Option<BarAction> {
        let n = self.stashes.len();
        if n == 0 {
            return None;
        }
        let label = match n {
            1 => "1 stash".to_owned(),
            n => format!("{n} stashes"),
        };
        let button = self
            .bar_action("bar-stashes", "history", &label, "")
            .relative()
            .child(self.placed.mark("stashes"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                let under = this.placed.bounds("stashes");
                this.open_stashes(under, cx)
            }));
        Some(BarAction::new("stashes", button).folds(MenuItem::new(
            label,
            super::bar::on_tab(tab, |this, cx| this.open_stashes(None, cx)),
        )))
    }

    /// Pull in the bar of the working tree, or of the branch `refname` when that is the one checked out, while its remote has commits it has not and it has none of its own;
    /// the main line's with its own too, which is refused in words.
    pub(super) fn pull_action(
        &self,
        refname: Option<&str>,
        tab: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> Option<BarAction> {
        let (ahead, behind) = self.apart?;
        let list = self.branch_list(cx);
        let head = &(list.iter().find(|b| b.is_head))?.refname;
        let main = self.branches()?.main_line(head, cx);
        if refname.is_some_and(|r| r != head) || behind == 0 || (ahead > 0 && !main) {
            return None;
        }
        let label = format!("Pull {}", plural(behind, "commit"));
        let button = button_with(
            "bar-pull",
            Kind::Outlined,
            Size::Bar,
            Some("arrow-down"),
            &label,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pull(cx)));
        Some(BarAction::new("pull", button).folds(MenuItem::new(
            label,
            super::bar::on_tab(tab, |this, cx| this.pull(cx)),
        )))
    }

    /// Pull: the branch checked out brought up to its remote's, forward only.
    pub(super) fn pull(&mut self, cx: &mut Context<Self>) {
        let name = (self.branch_list(cx).iter())
            .find(|b| b.is_head)
            .map(|b| b.name.clone());
        let (Some(name), Some(root), false) = (name, self.root.clone(), self.pulling) else {
            return;
        };
        self.pulling = true;
        let toast = self.toast_working(Words::new(format!("Pulling {name}")).naming(&name), cx);
        let pulled = cx
            .background_executor()
            .spawn(async move { rework::pull(&root) });
        cx.spawn(async move |this, cx| {
            let pulled = pulled.await;
            this.update(cx, |this, cx| {
                this.pulling = false;
                let said = pulled.map(|n| match n {
                    0 => Words::new(format!("{name} is up to date")),
                    n => Words::new(format!("Pulled {}", plural(n, "commit"))).about(name),
                });
                this.toast_settle(toast, said, cx);
                // Fetched even when it is refused.
                this.reload_branches(cx);
                if matches!(this.shown_page(), Some(Page::WorkingTree)) {
                    let keep = this.current_path(cx);
                    this.load_working_tree(keep, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// What a stash's row says after its words.
    pub(super) fn stash_detail(stash: &Stash) -> String {
        let mut parts = Vec::new();
        if !stash.branch.is_empty() {
            parts.push(stash.branch.clone());
        }
        parts.push(plural(stash.files, "file"));
        parts.push(format::when_word(stash.time));
        parts.join(" \u{b7} ")
    }
}

/// The working tree's and the branches' own in `⋯` of the branch checked out: the last commit's acts.
pub(super) fn last_commit_items(tab: &WeakEntity<Workspace>) -> Vec<MenuItem> {
    vec![
        MenuItem::new(
            "Amend the last commit\u{2026}",
            super::bar::on_tab(tab, |this, cx| this.start_amend(cx)),
        ),
        MenuItem::new(
            "Undo the last commit",
            super::bar::on_tab(tab, |this, cx| this.undo_last(cx)),
        )
        .under(KEPT),
    ]
}
