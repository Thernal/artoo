//! Back to where a comment for an agent was written (the owner, 2026-12-24): a click on it — in the Agents window, the
//! Inbox, its card's band — opens the page it was written on, a comparison, a commit, the working tree, a request, a
//! file in Code, at its line. The page is kept on the comment (`Comment::route`); one kept before that is found by its
//! section, its branch and its commit.

use super::Workspace;
use super::nav::{Page, Section};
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
        self.comment_wanted = None;
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id).cloned() else {
            return;
        };
        // A note on a plugin's place: the plugin's page for it, while the plugin is on (#212).
        if let Some(on) = &c.on {
            return match artoo_agents_api::places::route(cx, on) {
                Some(route) if self.drawn().has(&route) => self.go_page(route, cx),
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
            self.inbox = false;
            self.file_jump = Some((c.path.clone(), c.line));
            self.nav.space = super::spaces::CODE;
            return self.open_code_file(c.path, false, cx);
        };
        // A request may still have to be read: the way a link to its line goes.
        if let Some(Page::Request(iid)) = Page::from_route(&route)
            && (self.nav_page() != Some(&route) || !self.request_loaded(iid, cx))
        {
            let at = Some(c.line);
            let line = (!c.path.is_empty()).then(|| crate::links::DiffLine {
                file: crate::links::path_hash(&c.path),
                new: at.filter(|_| !c.old),
                old: at.filter(|_| c.old),
            });
            let note = None;
            return self.go_to(crate::links::Target::Request { iid, note, line }, cx);
        }
        // On screen, or loaded under another page: its line at once; else as its diff comes in.
        let loaded = self.loaded_page(cx).as_ref() == Some(&route) && self.shown_diff(cx).is_some();
        if self.nav_page() != Some(&route) {
            self.go_page(route.clone(), cx);
        }
        match loaded {
            true => self.land_on_comment(&c, cx),
            false => self.comment_wanted = Some((id, route)),
        }
    }

    /// The diff of the page a comment was wanted on came in: at its line.
    pub(super) fn land_wanted(&mut self, cx: &mut Context<Self>) {
        let Some((id, route)) = self.comment_wanted.take() else {
            return;
        };
        // Gone elsewhere meanwhile.
        if self.nav_page() != Some(&route) {
            return;
        }
        let Some(c) = self.comments(cx).iter().find(|c| c.id == id).cloned() else {
            return;
        };
        self.land_on_comment(&c, cx);
        self.light(id, cx);
    }

    /// `c` on the page it was written on, on screen: its Changes, the file, the line and its card.
    fn land_on_comment(&mut self, c: &Comment, cx: &mut Context<Self>) {
        if self.compare_tab(cx) == Some(false) {
            self.turn_compare(true, cx);
        }
        if (self.page_section(cx)).is_some_and(|s| s != Section::Changes) {
            self.show_section(Section::Changes, cx);
        }
        // On the changes as a whole.
        if c.path.is_empty() {
            return;
        }
        let at =
            (self.shown_diff(cx)).and_then(|d| d.files.iter().position(|f| f.path() == c.path));
        let Some(ix) = at else {
            // The working tree showing only what is not staged: the whole of it may have the file.
            if let Some(super::Header::WorkingTree {
                only_unstaged: true,
                ..
            }) = self.shown_diff(cx).as_ref().map(|d| &d.header)
                && let Some(route) = self.nav_page().cloned()
            {
                self.comment_wanted = Some((c.id, route));
                return self.set_only_unstaged(false, cx);
            }
            let name = c.path.rsplit('/').next().unwrap_or(&c.path);
            return self.toast_info(
                format!("{name} is not in these changes any more").into(),
                cx,
            );
        };
        self.jump = Some(c.id);
        self.rv().set_jump_line(Some((c.line, c.old)), cx);
        match self.current_path(cx).as_deref() == Some(c.path.as_str()) {
            true => self.apply_jump(cx),
            false => self.select_file(ix, cx),
        }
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
