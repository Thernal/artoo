//! Revert and Cherry-pick… on a merged request (Design round 46, M4), made as the host's own buttons make them, so
//! Artoo writes nothing to the repository (the agent's choice, the owner 2026-12-13; read-only towards the repository,
//! AGENTS.md): GitLab makes a branch off the target — or off the branch picked — holding the revert or the pick, which
//! is fetched and opened with the New merge request form filled in, nothing created until the person creates it;
//! GitHub opens the reverting pull request as a draft, which opens here. GitHub has no call for a cherry-pick: no
//! Cherry-pick… there. A commit's page has them too (Design round 89, B1), where GitLab makes them: a branch off the
//! page's branch holding the commit undone, or off the branch picked holding it again.

use super::Workspace;
use artoo_agents_api::bus::RequestDraft;
use artoo_hosts_api::Undone;
use artoo_ui_kit::toast::Words;
use gpui::Context;

impl Workspace {
    /// Whether the request on screen is merged: its bar and ⌘K's Here offer Revert and Cherry-pick….
    pub(super) fn merged_request_shown(&self, cx: &gpui::App) -> bool {
        (self.current_request(cx))
            .and_then(|iid| self.find_request(iid, cx))
            .is_some_and(|m| m.state == crate::mr::MrState::Merged)
    }

    /// Whether Cherry-pick… is offered: the host makes one (GitLab).
    pub(super) fn cherry_picks(&self) -> bool {
        self.host.as_ref().is_some_and(|h| h.cherry_picks())
    }

    /// Revert on a merged request: undone on a branch of its own off its target, or as GitHub's draft.
    pub(super) fn revert_request(&mut self, cx: &mut Context<Self>) {
        self.undo_request(None, cx);
    }

    /// Cherry-pick…'s branch `onto` picked: the request's change again on a branch off it.
    pub(super) fn cherry_pick_request(&mut self, onto: String, cx: &mut Context<Self>) {
        self.undo_request(Some(onto), cx);
    }

    fn undo_request(&mut self, onto: Option<String>, cx: &mut Context<Self>) {
        let (Some(root), Some(host), Some(iid)) = (
            self.root.clone(),
            self.host.clone(),
            self.current_request(cx),
        ) else {
            return;
        };
        let Some(m) = self
            .find_request(iid, cx)
            .filter(|m| m.state == crate::mr::MrState::Merged)
        else {
            return;
        };
        let Some(landed) = m.merged_with.clone() else {
            self.error = Some("The host does not say which commit it landed as".into());
            return cx.notify();
        };
        let number = super::words::number(iid);
        let short = landed[..landed.len().min(7)].to_owned();
        let target = m.target.clone();
        let draft = match &onto {
            None => RequestDraft {
                target: target.clone(),
                title: format!("Revert \"{}\"", m.title),
                description: format!("Reverts {number} ({short})."),
                ..Default::default()
            },
            Some(onto) => RequestDraft {
                target: onto.clone(),
                title: m.title.clone(),
                description: format!("{number} ({short}) again, into {onto}."),
                ..Default::default()
            },
        };
        let (said, done) = match &onto {
            None => (format!("Reverting {number}…"), format!("Reverted {number}")),
            Some(onto) => (
                format!("Cherry-picking {number} onto {onto}…"),
                format!("Cherry-picked {number} onto {onto}"),
            ),
        };
        self.undo_on_host(
            root,
            (said, done, number),
            draft,
            move || match onto {
                None => host.revert(iid, &landed, &target),
                Some(onto) => host.cherry_pick(&landed, &onto).map(Undone::Branch),
            },
            cx,
        );
    }

    /// The commit on a branch's page Revert and Cherry-pick… work on (Design round 89, B1), and the branch as the host
    /// names it; offered where the host makes them (GitLab).
    pub(super) fn commit_undoable(&self, cx: &gpui::App) -> Option<(git2::Oid, String)> {
        let Some(super::nav::Page::BranchCommit(_, oid)) = self.shown_page() else {
            return None;
        };
        self.cherry_picks().then_some(())?;
        Some((oid, self.runs_branch(cx)?))
    }

    /// Revert on a commit's page: a branch off the page's branch holding the commit undone.
    pub(super) fn revert_commit(&mut self, cx: &mut Context<Self>) {
        self.undo_commit(None, cx);
    }

    /// Cherry-pick…'s branch `onto` picked on a commit's page: the commit again on a branch off it.
    pub(super) fn cherry_pick_commit(&mut self, onto: String, cx: &mut Context<Self>) {
        self.undo_commit(Some(onto), cx);
    }

    fn undo_commit(&mut self, onto: Option<String>, cx: &mut Context<Self>) {
        let (Some(root), Some(host), Some((oid, branch))) = (
            self.root.clone(),
            self.host.clone(),
            self.commit_undoable(cx),
        ) else {
            return;
        };
        let landed = oid.to_string();
        let short = landed[..7].to_owned();
        let subject = (artoo_core::git::Repo::open(&root).ok())
            .and_then(|r| r.commit(oid).ok())
            .map(|c| c.summary)
            .unwrap_or_else(|| short.clone());
        let (draft, said) = match &onto {
            None => (
                RequestDraft {
                    target: branch.clone(),
                    title: format!("Revert \"{subject}\""),
                    description: format!("Reverts {short}."),
                    ..Default::default()
                },
                (format!("Reverting {short}…"), format!("Reverted {short}")),
            ),
            Some(onto) => (
                RequestDraft {
                    target: onto.clone(),
                    title: subject,
                    description: format!("{short} again, into {onto}."),
                    ..Default::default()
                },
                (
                    format!("Cherry-picking {short} onto {onto}…"),
                    format!("Cherry-picked {short} onto {onto}"),
                ),
            ),
        };
        let here = root.clone();
        let (said, done) = said;
        self.undo_on_host(
            root,
            (said, done, short.clone()),
            draft,
            move || {
                // The host makes it from its own copy: a commit only on this Mac is pushed first.
                if !pushed(&here, oid) {
                    anyhow::bail!("{short} is only on this Mac: push it first");
                }
                match onto {
                    None => host.revert_commit(&landed, &branch),
                    Some(onto) => host.cherry_pick(&landed, &onto),
                }
                .map(Undone::Branch)
            },
            cx,
        );
    }

    /// What `make` makes on the host, in a toast while it works (`said.0`), its end then in the same toast (Design
    /// round 68, C4), `said.2`, what is undone, in bold in both: `said.1` and the branch made, which is fetched and opens with `draft`, or GitHub's request, which
    /// opens; or the host's refusal. No Cancel: once asked, the host makes it.
    fn undo_on_host(
        &mut self,
        root: std::path::PathBuf,
        (said, done, what): (String, String, String),
        draft: RequestDraft,
        make: impl FnOnce() -> anyhow::Result<Undone> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let toast = self.toast_working(Words::new(said).naming(&what), cx);
        let work = cx.background_executor().spawn(async move {
            let made = make().map_err(|e| e.to_string())?;
            // The branch the host made, here as its remote-tracking ref, for the form to read.
            if let Undone::Branch(name) = &made {
                artoo_core::git::fetch::fetch_branch(&root, name)?;
            }
            Ok::<_, String>(made)
        });
        cx.spawn(async move |this, cx| {
            let made = work.await;
            this.update(cx, |this, cx| match made {
                Ok(Undone::Branch(name)) => {
                    let words = Words::new(done).naming(&what).about(name.clone());
                    this.toast_settle(toast, Ok(words), cx);
                    this.open_undoing(name, draft, cx);
                }
                Ok(Undone::Request(number)) => {
                    let request = artoo_ui_kit::words::number(number);
                    let words = Words::new(done)
                        .naming(&what)
                        .about(format!("{request} opened as a draft"));
                    this.toast_settle(toast, Ok(words), cx);
                    this.open_request(number, cx);
                }
                Err(e) => this.toast_settle(toast, Err(e), cx),
            })
            .ok();
        })
        .detach();
    }

    /// The branch made: kept as a draft for its request, as an agent's is (#152), and once the branches are read again
    /// with it, its page with the form filled in (`undo_listed`).
    fn open_undoing(&mut self, name: String, mut draft: RequestDraft, cx: &mut Context<Self>) {
        draft.source = name.clone();
        self.agent_requests.retain(|(_, d)| d.source != name);
        self.agent_requests.push((String::new(), draft));
        self.undo_waiting = Some(name);
        if let Some(branches) = self.branches() {
            branches.reload(cx);
        }
    }

    /// The branches read again: the branch Revert or Cherry-pick… made, once listed, opens with its form.
    pub(super) fn undo_listed(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.undo_waiting.take() else {
            return;
        };
        match self.draft_branch(&name, cx) {
            Some(_) => self.open_agent_draft(name, cx),
            None => self.undo_waiting = Some(name),
        }
    }
}

/// Whether a remote-tracking branch holds commit `oid`: the host has it. Through artoo-core: git2's own calls are
/// the plugin SDK's, and the app links only those it makes.
fn pushed(root: &std::path::Path, oid: git2::Oid) -> bool {
    let Ok(repo) = artoo_core::git::Repo::open(root) else {
        return false;
    };
    (repo.branches().unwrap_or_default().iter())
        .filter(|b| b.kind == artoo_core::git::RefKind::Remote)
        .any(|b| repo.contains(b.tip, oid))
}
