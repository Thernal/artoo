//! Back to where a comment for an agent was written (the owner, 2026-12-24): a click on it — in the Agents window, the
//! Inbox, its card's band — opens the page it was written on, a comparison, a commit, the working tree, a request, a
//! file in Code, at its line. The page is kept on the comment (`Comment::route`); one kept before that is found by its
//! section, its branch and its commit.

use super::Workspace;
use super::address::Want;
use super::nav::Page;
use crate::address::Spot;
use crate::comment::{Comment, IN_CODE};
use artoo_core::route::Route;
use gpui::{App, Context};

impl Workspace {
    /// Comment `id` shown where it was written, lit for a moment.
    pub(super) fn go_to_comment(&mut self, id: u64, cx: &mut Context<Self>) {
        self.jumping(cx, |this, cx| this.open_written(id, cx));
        self.light(id, cx);
    }

    fn open_written(&mut self, id: u64, cx: &mut Context<Self>) {
        self.wanted = None;
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id).cloned() else {
            return;
        };
        // A note on a plugin's place: the plugin's page for it, while the plugin is on (#212).
        if let Some(on) = &c.on {
            return match artoo_agents_api::places::route(cx, on) {
                Some(route) if self.drawn().has(&route) => self.open_at(route, None, cx),
                _ => self.toast_info(format!("Nothing here opens {}", on.reads).into(), cx),
            };
        }
        // A folder's note: the folder's page, where it is written (#97).
        if let Some(folder) = c.path.strip_suffix('/') {
            return self.open_folder_page(folder.to_owned(), cx);
        }
        let Some(route) = self.written_page(&c, cx) else {
            if c.path.is_empty() || c.old {
                return self.toast_info("The page it was written on was not kept".into(), cx);
            }
            // Written on the file itself.
            return self.open_on_disk(c.path, Some(c.line), cx);
        };
        // A request may still have to be read: the way a link to its line goes.
        if let Some(Page::Request(iid)) = Page::from_route(&route)
            && (self.nav_page() != Some(&route) || !self.request_loaded(iid, cx))
        {
            let spot = (!c.path.is_empty()).then(|| Spot::Line {
                path: c.path.clone(),
                line: Some(c.line),
                old: c.old,
            });
            return self.open_at(route, spot, cx);
        }
        self.show_at(route, Want::Comment(id), cx);
    }

    /// The page `c` was written on; None for one written on a file read in Code, or on nothing known.
    fn written_page(&self, c: &Comment, cx: &App) -> Option<Route> {
        if c.page.as_deref() == Some(IN_CODE) {
            return None;
        }
        let drawn = self.drawn();
        let kept = (c.route.as_deref())
            .and_then(Route::parse)
            .filter(|route| drawn.space(route).is_some());
        if kept.is_some() {
            return kept;
        }
        // Kept before the page was: a request says which; the rest by the branch and the commit it was written on.
        if let Some(iid) = written_on_request(c.page.as_deref()) {
            return Some(Page::Request(iid).route());
        }
        if c.at.ends_with("working tree") {
            return Some(Page::WorkingTree.route());
        }
        let head = (c.commit.as_deref()).and_then(|id| git2::Oid::from_str(id).ok());
        let open = (self.nav.open.iter().map(|o| &o.page))
            .find(|page| matches!(Page::from_route(page), Some(Page::Compare(_, h, _)) if Some(h.1) == head));
        if let Some(page) = open {
            return Some(page.clone());
        }
        let branch = (c.branch.as_ref()).and_then(|name| {
            self.branch_list(cx)
                .iter()
                .find(|b| &b.name == name)
                .map(|b| b.refname.clone())
        });
        if let Some(refname) = branch
            && self.branches().is_some_and(|b| b.tabbed(&refname, cx))
        {
            return Some(Page::Branch(refname).route());
        }
        let Some(head) = head else {
            return c.page.is_some().then(|| Page::WorkingTree.route());
        };
        let repo = crate::git::Repo::open(self.root.as_ref()?).ok()?;
        let base = repo.parent_of(head).ok()?;
        let short = super::format::short;
        Some(Page::Compare((short(base), base), (short(head), head), true).route())
    }
}

/// The request a note was written on, from its `Comment::page` (`request:398`).
fn written_on_request(page: Option<&str>) -> Option<u64> {
    page?.strip_prefix("request:")?.parse().ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_note_on_a_requests_diff_names_its_request() {
        assert_eq!(super::written_on_request(Some("request:398")), Some(398));
        assert_eq!(super::written_on_request(Some("code")), None);
        assert_eq!(super::written_on_request(None), None);
    }
}
