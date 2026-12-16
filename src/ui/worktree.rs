//! The working tree's git writes, the tab's side (the owner, 2026-12-13): a file staged or taken out of the index from
//! its box in Changes, what is staged committed from the panel's foot, the changes stashed from the page's bar with
//! Undo in their toast. Each runs off the main thread (`artoo_core::git::write`), on the user's own press only, and
//! the working tree is read again after it. A failure says git's reason as the tab's error.

use super::Workspace;
use artoo_core::git::write;
use artoo_ui_kit::toast::Words;
use gpui::{App, Context};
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
                .map(|()| String::new())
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
                    this.toasts.update(cx, |t, cx| t.show(words, true, cx));
                }
            },
            cx,
        );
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
                    let made = made.clone();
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
    fn unstash(&mut self, made: String, cx: &mut Context<Self>) {
        self.git_write(
            move |root| write::unstash(root, &made).map(|()| String::new()),
            |_, _, _| {},
            cx,
        );
    }

    /// `run` on the repository off the main thread, then `then` with what it gave, the error said and the working
    /// tree read again, the open file kept.
    fn git_write(
        &mut self,
        run: impl FnOnce(&std::path::Path) -> Result<String, String> + Send + 'static,
        then: impl FnOnce(&mut Self, Result<String, String>, &mut Context<Self>) + 'static,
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
                if let Err(why) = &done {
                    this.error = Some(why.clone().into());
                }
                then(this, done, cx);
                let keep = this.current_path(cx);
                this.load_working_tree(keep, cx);
            })
            .ok();
        })
        .detach();
    }
}
