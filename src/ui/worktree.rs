//! The working tree's git writes, the tab's side (the owner, 2026-12-13): a file staged or taken out of the index from
//! its box in Changes, what is staged committed from the panel's foot, the changes stashed from the page's bar with
//! Undo in their toast. Each runs off the main thread (`artoo_core::git::write`), on the user's own press only, and
//! the working tree is read again after it. A failure says git's reason as the tab's error.

use super::Workspace;
use artoo_branches_api::{Selection, Unpushed};
use artoo_core::git::{fetch, write};
use artoo_ui_kit::px;
use artoo_ui_kit::toast::Words;
use gpui::{AnyElement, App, ClickEvent, Context, div, prelude::*};
use std::path::PathBuf;
use std::rc::Rc;

impl Workspace {
    /// Box pressed: the files at `paths` staged (`on`), or taken out of the index.
    pub(super) fn stage_files(&mut self, paths: Vec<String>, on: bool, cx: &mut Context<Self>) {
        self.git_write(
            move |root| {
                let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
                match on {
                    true => write::stage(root, &paths),
                    false => write::unstage(root, &paths),
                }
            },
            |_, _, _| {},
            cx,
        );
    }

    /// Commit pressed: what is staged committed with `message`; its toast names the new commit.
    pub(super) fn commit_staged(&mut self, message: String, cx: &mut Context<Self>) {
        let subject = message.lines().next().unwrap_or_default().to_owned();
        self.git_write(
            move |root| write::commit(root, &message),
            move |this, done, cx| {
                this.rv()
                    .committed(done.as_ref().map(drop).map_err(drop), cx);
                if let Ok(sha) = done {
                    let words = Words::new(format!("Committed {sha}")).about(subject.clone());
                    // Its branch can go to the remote from here (Design round 96, B1).
                    let on = (this.branch_list(cx).iter())
                        .find(|b| b.is_head)
                        .filter(|_| this.web.is_some())
                        .map(|b| b.name.clone());
                    let Some(name) = on else {
                        return this.toasts.update(cx, |t, cx| t.show(words, true, cx));
                    };
                    let tab = cx.weak_entity();
                    let push = Rc::new(move |cx: &mut App| {
                        tab.update(cx, |this, cx| this.push_head(name.clone(), cx))
                            .ok();
                    });
                    this.toasts
                        .update(cx, |t, cx| t.show_with(words, "Push", push, cx));
                }
            },
            cx,
        );
    }

    /// Push in a commit's toast: the branch it was made on, as its page's Push has it.
    fn push_head(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let main =
            (self.branches()).is_some_and(|b| b.main_line(&format!("refs/heads/{name}"), cx));
        let read = cx.background_executor().spawn(async move {
            let repo = artoo_core::git::Repo::open(&root).ok()?;
            let tip = repo.upstream_tip(&name);
            let (remote, commits, behind) = match repo.tracking(&name) {
                Some((up, ahead, behind)) => (
                    up.split('/').next().unwrap_or("origin").to_owned(),
                    ahead,
                    behind,
                ),
                None => ("origin".to_owned(), 1, 0),
            };
            Some(Unpushed {
                name,
                remote,
                commits,
                over: tip.filter(|_| behind > 0 && !main).map(|tip| (behind, tip)),
                main,
            })
        });
        cx.spawn(async move |this, cx| {
            if let Some(branch) = read.await {
                this.update(cx, |this, cx| this.push_branch(branch, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// A branch's Push (Design round 96, B1): its commits sent to its remote, its upstream set; one rewritten here asks
    /// first (`render_push_over`).
    pub(super) fn push_branch(&mut self, branch: Unpushed, cx: &mut Context<Self>) {
        if branch.over.is_some() {
            self.pushing_over = Some(branch);
            return cx.notify();
        }
        self.push_now(branch, cx);
    }

    /// The question's yes: pushed over what the remote has, unless a commit came since.
    pub(super) fn push_over(&mut self, cx: &mut Context<Self>) {
        if let Some(branch) = self.pushing_over.take() {
            self.push_now(branch, cx);
        }
    }

    fn push_now(&mut self, branch: Unpushed, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Unpushed {
            name,
            remote,
            commits,
            over,
            ..
        } = branch;
        let toast = self.toast_working(Words::new(format!("Pushing {name}")).naming(&name), cx);
        let sent = name.clone();
        let pushed = cx.background_executor().spawn(async move {
            match over {
                Some((_, seen)) => fetch::push_over(&root, &sent, seen),
                None => fetch::push_branch(&root, &sent),
            }
        });
        cx.spawn(async move |this, cx| {
            let pushed = pushed.await;
            this.update(cx, |this, cx| {
                let said = pushed.map(|()| {
                    let commits = artoo_ui_kit::format::plural(commits, "commit");
                    Words::new(format!("Pushed {commits} to {remote}")).about(name)
                });
                let went = said.is_ok();
                this.toast_settle(toast, said, cx);
                if let Some(branches) = this.branches().filter(|_| went) {
                    branches.reload(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Before a rewritten branch goes over the remote's: what is lost there, Push over it and Cancel.
    pub(super) fn render_push_over(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use artoo_ui_kit::components::{
            Kind, Size, button_with, dialog_card, dialog_ground, dialog_title,
        };
        let branch = self.pushing_over.as_ref()?;
        let (behind, _) = branch.over?;
        let (theirs, it) = match behind {
            1 => ("1 commit this branch no longer has".to_owned(), "It goes"),
            n => (format!("{n} commits this branch no longer has"), "They go"),
        };
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.pushing_over = None;
            cx.notify();
        };
        Some(
            dialog_ground("push-over-backdrop")
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, _, cx| close(this, cx)),
                )
                .child(
                    dialog_card(400.)
                        .child(dialog_title(format!("Push over {}?", branch.remote)))
                        .child(format!("{} has {theirs}. {it} from there.", branch.remote))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(8.))
                                .child(
                                    button_with(
                                        "push-over-cancel",
                                        Kind::Outlined,
                                        Size::Bar,
                                        None,
                                        "Cancel",
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _, cx| close(this, cx),
                                    )),
                                )
                                .child(
                                    button_with(
                                        "push-over",
                                        Kind::Destroys,
                                        Size::Bar,
                                        None,
                                        "Push over it",
                                    )
                                    .on_click(
                                        cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.push_over(cx)
                                        }),
                                    ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Delete on the merged branches' group: all of them gone from this Mac, Undo in the toast.
    pub(super) fn delete_merged(&mut self, cx: &mut Context<Self>) {
        let (Some(root), Some(branches)) = (self.root.clone(), self.branches()) else {
            return;
        };
        let names = branches.merged(cx);
        let deleted =
            (cx.background_executor()).spawn(async move { write::delete_branches(&root, &names) });
        cx.spawn(async move |this, cx| {
            let (gone, why) = deleted.await;
            this.update(cx, |this, cx| {
                if let Some(why) = why {
                    this.error = Some(why.into());
                }
                if !gone.is_empty() {
                    let said = match gone.len() {
                        1 => format!("Deleted {}", gone[0].name),
                        n => format!("Deleted {n} branches"),
                    };
                    let tab = cx.weak_entity();
                    let undo = Rc::new(move |cx: &mut App| {
                        let gone = gone.clone();
                        tab.update(cx, |this, cx| this.restore_branches(gone, cx))
                            .ok();
                    });
                    this.toasts
                        .update(cx, |t, cx| t.show_with(said, "Undo", undo, cx));
                }
                if let Some(branches) = this.branches() {
                    branches.reload(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Its Undo: the branches back at their tips.
    fn restore_branches(&mut self, gone: Vec<write::Gone>, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let back =
            (cx.background_executor()).spawn(async move { write::restore_branches(&root, &gone) });
        cx.spawn(async move |this, cx| {
            let back = back.await;
            this.update(cx, |this, cx| {
                if let Err(why) = back {
                    this.error = Some(why.into());
                }
                if let Some(branches) = this.branches() {
                    branches.reload(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Push in a branch's bar, with how many commits it sends: filled while nothing else there is (`fills`).
    pub(super) fn push_action(
        &self,
        refname: &str,
        fills: bool,
        tab: &gpui::WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> Option<artoo_shell_api::bar::BarAction> {
        use artoo_ui_kit::components::{Kind, Size, button_with};
        let branch = self.branches()?.unpushed(refname, cx)?;
        // Nowhere to push to.
        self.web.as_ref()?;
        let label = format!(
            "Push {}",
            artoo_ui_kit::format::plural(branch.commits, "commit")
        );
        let folded = branch.clone();
        Some(
            artoo_shell_api::bar::BarAction::new(
                "push",
                button_with(
                    "bar-push",
                    if fills { Kind::Primary } else { Kind::Outlined },
                    Size::Bar,
                    Some("arrow-up"),
                    &label,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.push_branch(branch.clone(), cx)
                })),
            )
            .folds(artoo_shell_api::MenuItem::new(
                label,
                super::bar::on_tab(tab, move |this, cx| this.push_branch(folded.clone(), cx)),
            )),
        )
    }

    /// Stash in the working tree's bar: every change put away, new files too; its toast's Undo puts them back.
    pub(super) fn stash_changes(&mut self, cx: &mut Context<Self>) {
        let files = (self.rv().staged_count(cx)).map_or(0, |(_, all)| all);
        self.git_write(
            write::stash,
            move |this, done, cx| {
                let Ok(made) = done else {
                    return;
                };
                let tab = cx.weak_entity();
                let undo = Rc::new(move |cx: &mut App| {
                    tab.update(cx, |this, cx| this.unstash(made, cx)).ok();
                });
                let said = match files {
                    0 => "Changes stashed".to_owned(),
                    1 => "1 file stashed".to_owned(),
                    n => format!("{n} files stashed"),
                };
                this.toasts
                    .update(cx, |t, cx| t.show_with(said, "Undo", undo, cx));
            },
            cx,
        );
    }

    /// A suggested change's Apply, or the batch's Commit (Design round 70 D1): committed as one on the request's
    /// branch, checked out, where its lines still read as they did; its toast names the commit.
    pub(super) fn apply_suggestions(
        &mut self,
        items: Vec<artoo_requests_api::Suggestion>,
        cx: &mut Context<Self>,
    ) {
        let Some(branch) = items.first().map(|s| s.branch.clone()) else {
            return;
        };
        let edits: Vec<write::Edit> = (items.iter())
            .map(|s| write::Edit {
                path: s.path.clone(),
                from: s.from,
                to: s.to,
                was: s.was.clone(),
                lines: s.lines.clone(),
            })
            .collect();
        let message = match items.len() {
            1 => "Apply suggestion from code review".to_owned(),
            _ => "Apply suggestions from code review".to_owned(),
        };
        let subject = message.clone();
        self.git_write(
            move |root| write::commit_edits(root, &branch, &edits, &message),
            move |this, done, cx| {
                if let Ok(sha) = done {
                    let words = Words::new(format!("Committed {sha}")).about(subject.clone());
                    this.toasts.update(cx, |t, cx| t.show(words, true, cx));
                }
            },
            cx,
        );
    }

    /// Stash's Undo: the stash it made put back, what was staged staged again.
    fn unstash(&mut self, made: git2::Oid, cx: &mut Context<Self>) {
        self.git_write(
            move |root| artoo_core::git::rework::unstash(root, made),
            |_, _, _| {},
            cx,
        );
    }

    /// `run` on the repository off the main thread, then `then` with what it gave, the error said and the working
    /// tree read again, the open file kept.
    pub(super) fn git_write<T: Send + 'static>(
        &mut self,
        run: impl FnOnce(&std::path::Path) -> Result<T, String> + Send + 'static,
        then: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(root): Option<PathBuf> = self.root.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { run(&root) })
                .await;
            this.update(cx, |this, cx| {
                this.error = (done.as_ref().err())
                    .map(|why| why.clone().into())
                    .or(this.error.take());
                then(this, done, cx);
                // On its own page only: a branch's or a stash's keeps what it shows.
                if this.branches().map(|b| b.selection(cx)) == Some(Selection::WorkingTree) {
                    let keep = this.current_path(cx);
                    this.load_working_tree(keep, cx);
                }
            })
            .ok();
        })
        .detach();
    }
}
