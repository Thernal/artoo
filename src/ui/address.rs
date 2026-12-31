//! Where a place leads: the one way in for whatever points at one — an `artoo://` link (`crate::address`) from a text,
//! ⌘K, an agent, the `artoo` command or the system, a comment's own place (`comment_place.rs`), an agent's `show`.
//! `open_address` finds the project, `open_at` its page, `show_at` the spot on it once its diff is in. A page that is
//! gone opens what is left of it, a file at its line, and says so.

use super::Workspace;
use super::nav::{Page, Section};
use crate::address::{Address, Project, Spot, inside};
use crate::git::Repo;
use crate::links::{self, Target};
use artoo_core::route::Route;
use gpui::{App, Context};
use std::path::PathBuf;

/// Where to go in a project once it is open and read.
#[derive(Clone, Debug)]
pub(super) enum Goal {
    /// What a host's link points at.
    Link(Target),
    /// A page, and the spot on it.
    At(Route, Option<Spot>),
}

/// What to bring into view on a page once its diff is in.
#[derive(Clone, Debug)]
pub(super) enum Want {
    /// A comment for an agent, by its id, lit.
    Comment(u64),
    /// A line of a file, or the file when none is named; on the removed side when `old`.
    Line {
        path: String,
        line: Option<u32>,
        old: bool,
    },
}

impl Workspace {
    /// Opens `address`: here, or in its own project's tab.
    pub(super) fn open_address(&mut self, address: Address, cx: &mut Context<Self>) {
        let goal = address.route.map(|route| Goal::At(route, address.spot));
        if self.is_project(&address.project) {
            return match goal {
                Some(goal) => self.reach(goal, cx),
                None => cx.notify(),
            };
        }
        match self.folder_of(&address.project) {
            Some(path) => self.request_open(path, goal, cx),
            // Never a folder a link alone names: one opened here before.
            None => {
                let what = address.project.said();
                self.error = Some(
                    super::keys::text(&format!(
                        "{what} is not open here — open its folder once (⌘O), then its links work."
                    ))
                    .into_owned()
                    .into(),
                );
                cx.notify();
            }
        }
    }

    fn is_project(&self, project: &Project) -> bool {
        match project {
            Project::Host(_) => self.web.as_ref().is_some_and(|w| project.is_on(&w.base)),
            Project::Folder(at) => self.root.as_ref() == Some(at),
        }
    }

    /// The folder of `project` among those opened lately.
    pub(super) fn folder_of(&self, project: &Project) -> Option<PathBuf> {
        let mut known = self.recent.iter().map(|(path, _)| path);
        let found = match project {
            Project::Folder(at) => known.find(|path| *path == at),
            Project::Host(_) => known.find(|path| {
                (Repo::open(path).ok())
                    .and_then(|r| r.web_remote())
                    .is_some_and(|w| project.is_on(&w.base))
            }),
        };
        found.cloned()
    }

    pub(super) fn reach(&mut self, goal: Goal, cx: &mut Context<Self>) {
        match goal {
            Goal::Link(target) => self.go_to(target, cx),
            Goal::At(route, spot) => self.open_at(route, spot, cx),
        }
    }

    /// Whether what `goal` needs to be found is read.
    pub(super) fn reachable(&self, goal: &Goal, cx: &App) -> bool {
        let refs = || !self.branch_list(cx).is_empty();
        match goal {
            Goal::Link(Target::Request { .. }) => self.root.is_some() && !self.requests_listing(cx),
            Goal::Link(Target::Commit(_)) => self.commit_count(cx) > 0,
            Goal::Link(Target::Branch(_)) => refs(),
            Goal::At(route, _) => {
                self.root.is_some()
                    && match Page::from_route(route) {
                        Some(Page::Request(_)) => !self.requests_listing(cx),
                        Some(Page::File(_) | Page::Folder(_)) | None => self.plain || refs(),
                        Some(_) => refs(),
                    }
            }
        }
    }

    /// Page `route` of the open project on screen, at `spot`.
    pub(super) fn open_at(&mut self, route: Route, spot: Option<Spot>, cx: &mut Context<Self>) {
        self.wanted = None;
        self.inbox = false;
        let named = |path: &String| !inside(path);
        let outside = match (Page::from_route(&route), &spot) {
            (Some(Page::File(path) | Page::Folder(path)), _) if named(&path) => true,
            (_, Some(Spot::Line { path, .. })) => named(path),
            _ => false,
        };
        if outside {
            self.error = Some("That address leads out of the project.".into());
            return cx.notify();
        }
        let Some(page) = Page::from_route(&route) else {
            // A plugin's page, which finds its own spot in its route.
            match self.drawn().has(&route) {
                true => self.go_page(route, cx),
                false => {
                    self.toast_info("Nothing here opens that page: its plugin is off".into(), cx)
                }
            }
            return;
        };
        match page {
            Page::Request(iid) => {
                let (note, line) = match spot {
                    Some(Spot::Note(id)) => (Some(id), None),
                    Some(Spot::Line { path, line, old }) => (
                        None,
                        Some(links::DiffLine {
                            file: links::path_hash(&path),
                            new: line.filter(|_| !old),
                            old: line.filter(|_| old),
                        }),
                    ),
                    None => (None, None),
                };
                self.go_to(Target::Request { iid, note, line }, cx)
            }
            Page::File(path) => {
                let line = match spot {
                    Some(Spot::Line { line, .. }) => line,
                    _ => None,
                };
                self.open_on_disk(path, line, cx)
            }
            Page::Folder(path) => self.open_folder_page(path, cx),
            page => match self.found(page, cx) {
                Ok(page) => {
                    let route = page.route();
                    match spot {
                        Some(Spot::Line { path, line, old }) => {
                            self.show_at(route, Want::Line { path, line, old }, cx)
                        }
                        _ => self.go_page(route, cx),
                    }
                }
                Err(Goal::Link(target)) => self.go_to(target, cx),
                Err(Goal::At(..)) => self.open_what_is_left(spot, cx),
            },
        }
    }

    /// `page` as this clone has it: a branch of another's by its name here, its commits only those here. Else where
    /// to go in its place: a commit on whatever branch has it, or nowhere (`Goal::At`).
    fn found(&self, page: Page, cx: &App) -> Result<Page, Goal> {
        let gone = || Goal::At(page.route(), None);
        let repo = (self.root.as_ref()).and_then(|root| Repo::open(root).ok());
        let has = |id: &git2::Oid| {
            (repo.as_ref()).is_some_and(|repo| repo.resolve(&id.to_string()).is_ok())
        };
        let branch = |refname: &String| self.refname_here(refname, cx);
        match &page {
            Page::Branch(refname) => branch(refname).map(Page::Branch).ok_or_else(gone),
            Page::BranchCommit(_, id) if !has(id) => Err(gone()),
            Page::BranchCommit(refname, id) => match branch(refname) {
                Some(refname) => Ok(Page::BranchCommit(refname, *id)),
                None => Err(Goal::Link(Target::Commit(id.to_string()))),
            },
            Page::BranchCommits(refname, newest, oldest) => (branch(refname))
                .filter(|_| has(newest) && has(oldest))
                .map(|refname| Page::BranchCommits(refname, *newest, *oldest))
                .ok_or_else(gone),
            Page::Versions(refname, from, to) => branch(refname)
                .map(|refname| Page::Versions(refname, *from, *to))
                .ok_or_else(gone),
            Page::Compare(base, head, _) if !has(&base.1) || !has(&head.1) => Err(gone()),
            // A page of a request that is not listed: the request, read on its own.
            Page::RequestCommit(iid, _)
            | Page::RequestCommits(iid, ..)
            | Page::RequestVersions(iid, ..)
                if self.find_request(*iid, cx).is_none() =>
            {
                Err(Goal::Link(Target::Request {
                    iid: *iid,
                    note: None,
                    line: None,
                }))
            }
            _ => Ok(page),
        }
    }

    /// Branch `refname` as this clone has it: the same, else the one of its name, here or on a remote.
    fn refname_here(&self, refname: &str, cx: &App) -> Option<String> {
        let list = self.branch_list(cx);
        if list.iter().any(|b| b.refname == refname) {
            return Some(refname.to_owned());
        }
        let name = short_name(refname)?;
        (list.iter().find(|b| b.name == name))
            .or_else(|| {
                list.iter()
                    .find(|b| b.name.split_once('/').is_some_and(|(_, n)| n == name))
            })
            .map(|b| b.refname.clone())
    }

    /// The page is not here any more: the file its spot names, as it is on disk, and a word that it is that.
    fn open_what_is_left(&mut self, spot: Option<Spot>, cx: &mut Context<Self>) {
        let file = match spot {
            Some(Spot::Line { path, line, old }) => Some((path, line.filter(|_| !old))),
            _ => None,
        };
        let there = |path: &String| self.root.as_ref().is_some_and(|r| r.join(path).is_file());
        let Some((path, line)) = file.filter(|(path, _)| there(path)) else {
            self.error = Some("That page is not in this repository (fetch to see it).".into());
            return cx.notify();
        };
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        self.open_on_disk(path, line, cx);
        self.toast_info(
            format!("That page is not in this repository: {name} as it is now").into(),
            cx,
        );
    }

    /// File `path` of the project in Code, as it is on disk whatever version Code was at, at `line`.
    pub(super) fn open_on_disk(&mut self, path: String, line: Option<u32>, cx: &mut Context<Self>) {
        self.inbox = false;
        self.file_jump = line.map(|line| (path.clone(), line));
        self.nav.space = super::spaces::CODE;
        if let Some(code) = self.code()
            && code.revision(cx).is_some()
        {
            code.follow(None, cx);
            code.read_files(false, cx);
        }
        self.open_code_file(path, false, cx);
    }

    /// Page `route` with `want` in view: at once when it is on screen or loaded under another page, else as its diff
    /// comes in (`land_wanted`).
    pub(super) fn show_at(&mut self, route: Route, want: Want, cx: &mut Context<Self>) {
        let loaded = self.loaded_page(cx).as_ref() == Some(&route) && self.shown_diff(cx).is_some();
        if self.nav_page() != Some(&route) {
            self.go_page(route.clone(), cx);
        }
        match loaded {
            true => self.land(want, cx),
            false => self.wanted = Some((want, route)),
        }
    }

    /// The diff of the page something was wanted on came in.
    pub(super) fn land_wanted(&mut self, cx: &mut Context<Self>) {
        let Some((want, route)) = self.wanted.take() else {
            return;
        };
        // Gone elsewhere meanwhile.
        if self.nav_page() == Some(&route) {
            self.land(want, cx);
        }
    }

    /// `want` on the page on screen: its Changes, the file, the line; a comment's card lit.
    fn land(&mut self, want: Want, cx: &mut Context<Self>) {
        let (path, line, old, note) = match &want {
            Want::Line { path, line, old } => (path.clone(), *line, *old, None),
            Want::Comment(id) => {
                let Some(c) = self.comments(cx).iter().find(|c| c.id == *id) else {
                    return;
                };
                (c.path.clone(), Some(c.line), c.old, Some(*id))
            }
        };
        if let Some(id) = note {
            self.light(id, cx);
        }
        if self.compare_tab(cx) == Some(false) {
            self.turn_compare(true, cx);
        }
        if (self.page_section(cx)).is_some_and(|s| s != Section::Changes) {
            self.show_section(Section::Changes, cx);
        }
        // On the changes as a whole.
        if path.is_empty() {
            return;
        }
        let at = (self.shown_diff(cx)).and_then(|d| d.files.iter().position(|f| f.path() == path));
        let Some(ix) = at else {
            // The working tree showing only what is not staged: the whole of it may have the file.
            if let Some(super::Header::WorkingTree {
                only_unstaged: true,
                ..
            }) = self.shown_diff(cx).as_ref().map(|d| &d.header)
                && let Some(route) = self.nav_page().cloned()
            {
                self.wanted = Some((want, route));
                return self.set_only_unstaged(false, cx);
            }
            let name = path.rsplit('/').next().unwrap_or(&path);
            return self.toast_info(
                format!("{name} is not in these changes any more").into(),
                cx,
            );
        };
        if note.is_some() {
            self.jump = note;
        }
        self.rv().set_jump_line(line.map(|line| (line, old)), cx);
        match self.current_path(cx).as_deref() == Some(path.as_str()) {
            true => self.apply_jump(cx),
            false => self.select_file(ix, cx),
        }
    }

    /// The address of page `route` of the open project, at `spot`.
    pub(super) fn address_of(&self, route: &Route, spot: Option<Spot>) -> Option<Address> {
        let project = match &self.web {
            Some(web) => Project::on_host(&web.base),
            None => Project::Folder(self.root.clone()?),
        };
        Some(Address {
            project,
            route: Some(route.clone()),
            spot,
        })
    }

    /// ⌘K's Copy Artoo link: the page on screen's.
    pub(super) fn copy_address(&mut self, cx: &mut Context<Self>) {
        let address = (self.nav_page().cloned()).and_then(|page| self.address_of(&page, None));
        match address {
            Some(address) => self.link_copied(address.text(), "this page", cx),
            None => self.toast_info("Open a page to copy its link".into(), cx),
        }
    }
}

/// `feat/x` of `refs/heads/feat/x` and of `refs/remotes/origin/feat/x`.
fn short_name(refname: &str) -> Option<&str> {
    refname.strip_prefix("refs/heads/").or_else(|| {
        let (_, name) = refname.strip_prefix("refs/remotes/")?.split_once('/')?;
        Some(name)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_branch_has_one_name_here_and_on_a_remote() {
        use super::short_name;
        assert_eq!(short_name("refs/heads/feat/x"), Some("feat/x"));
        assert_eq!(short_name("refs/remotes/origin/feat/x"), Some("feat/x"));
        assert_eq!(short_name("refs/tags/v1"), None);
    }
}
