//! Revert and Cherry-pick… on a merged request (Design round 46, M4), made as the host's own buttons make them, so
//! Artoo writes nothing to the repository (the agent's choice, the owner 2026-12-13; read-only towards the repository,
//! AGENTS.md): GitLab makes a branch off the target — or off the branch picked — holding the revert or the pick, which
//! is fetched and opened with the New merge request form filled in, nothing created until the person creates it;
//! GitHub opens the reverting pull request as a draft, which opens here. GitHub has no call for a cherry-pick: no
//! Cherry-pick… there.

use super::Workspace;
use artoo_agents_api::bus::RequestDraft;
use artoo_hosts_api::Undone;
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
        let said = match &onto {
            None => format!("Reverting {number}…"),
            Some(onto) => format!("Cherry-picking {number} onto {onto}…"),
        };
        self.toast_info(said.into(), cx);
        let work = cx.background_executor().spawn(async move {
            let made = match onto {
                None => host.revert(iid, &landed, &target),
                Some(onto) => host.cherry_pick(&landed, &onto).map(Undone::Branch),
            };
            let made = made.map_err(|e| e.to_string())?;
            // The branch the host made, here as its remote-tracking ref, for the form to read.
            if let Undone::Branch(name) = &made {
                artoo_core::git::fetch::fetch_branch(&root, name)?;
            }
            Ok::<_, String>(made)
        });
        cx.spawn(async move |this, cx| {
            let made = work.await;
            this.update(cx, |this, cx| match made {
                Ok(Undone::Branch(name)) => this.open_undoing(name, draft, cx),
                Ok(Undone::Request(number)) => this.open_request(number, cx),
                Err(e) => {
                    this.error = Some(e.into());
                    cx.notify();
                }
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
