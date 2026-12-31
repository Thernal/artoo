//! Links to what Artoo shows, copied without the browser (#162): a merge request's (its menu is
//! a link's, `super::links`), a branch's page on the host, a comparison's, a commit's, a file's in a diff the host
//! anchors, and the page on screen (⌘K, ⌥⇧⌘C). What each page is on the host its owner says
//! (`Pages::link`, `Pages::called`); the tab offers it in its menus. A toast says what was copied;
//! what has no link (a branch only on this Mac, what is not committed) says why instead.

use super::Workspace;
use super::menu::{Act, Entry};
use super::nav::Page;
use artoo_branches_api::{BranchCommitRoute, BranchRoute};
use artoo_core::route::{Place, Route};
use artoo_requests_api::RequestRoute;
use artoo_review_api::ReviewOf;
use artoo_shell_api::Link;
use gpui::{App, Context, Pixels, Point};

/// No GitLab or GitHub remote: nothing here has a link.
const NO_HOST: &str = "No GitLab or GitHub remote: nothing here has a link";

/// A request's or a branch's files, all of them, no longer viewed.
pub(super) const UNVIEW: &str = "Mark as unviewed";

/// Link `link` copied, its toast saying what it is.
pub(super) fn copied(link: Link) -> Act {
    Act::new(move |this, _, cx| this.link_copied(link.url.clone(), &link.what, cx))
}

impl Workspace {
    /// Route `route` on the host — with `diff`, where the host shows its diff — as the pages drawing it say; why
    /// not when nothing has one. Asked inside the tab's update: a route's owner reads its own state.
    pub(super) fn route_link(&self, route: &Route, diff: bool, cx: &App) -> Result<Link, String> {
        let web = self.web.as_ref().ok_or_else(|| NO_HOST.to_owned())?;
        let pages = (self.parts.iter())
            .filter_map(|p| p.pages.as_ref())
            .find(|p| p.kinds.contains(&route.kind.as_str()));
        match pages {
            Some(pages) => (pages.link)(Some(route), web, diff, cx),
            None => Err("Nothing here has a link".to_owned()),
        }
    }

    /// What the page on screen is, for ⌘K's "Copy link to …", as its pages say.
    pub(super) fn page_kind(&self) -> &'static str {
        self.space_pages(self.nav.space)
            .map_or("this page", |p| (p.called)(self.nav_page()))
    }

    /// ⌘K's and ⌥⇧⌘C's: the page on screen's link copied, or why it has none. Asked once the tab's update is
    /// over, as the page's owner may read the tab for it (the Inbox's notes an agent answered, Code's branches).
    pub(super) fn copy_page_link(&mut self, cx: &mut Context<Self>) {
        let (web, route) = (self.web.clone(), self.nav_page().cloned());
        let link = self.space_pages(self.nav.space).map(|p| p.link.clone());
        let tab = cx.weak_entity();
        let app: &mut App = cx;
        app.defer(move |cx| {
            let said = match (&web, link) {
                (None, _) => Err(NO_HOST.to_owned()),
                (Some(web), Some(link)) => link(route.as_ref(), web, false, cx),
                (Some(_), None) => Err("Nothing here has a link".to_owned()),
            };
            tab.update(cx, |this, cx| match said {
                Ok(link) => this.link_copied(link.url, &link.what, cx),
                Err(why) => this.toast_info(why.into(), cx),
            })
            .ok();
        });
    }

    /// A request's number clicked: its page here, or with ⌘ (Ctrl elsewhere) its page on the host in the browser.
    pub(super) fn open_request_or_browser(
        &mut self,
        iid: u64,
        browser: bool,
        cx: &mut Context<Self>,
    ) {
        match self.web.as_ref().filter(|_| browser) {
            Some(web) => cx.open_url(&web.request(iid)),
            None => self.open_request(iid, cx),
        }
    }

    /// A request's right click, wherever its row is: its link's menu.
    pub(super) fn request_context(&mut self, iid: u64, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(url) = self.request_url(iid, cx) {
            let own = self.unview_entry(&Page::Request(iid), cx);
            self.link_menu_and(&url, own.into_iter().collect(), at, cx);
        }
    }

    /// A request's or a branch's marks as the review keeps them, and the commit it ends at; None for another page.
    fn review_of(&self, page: &Page, cx: &App) -> Option<(ReviewOf, Option<git2::Oid>)> {
        match page {
            Page::Request(iid) => {
                let head = self.find_request(*iid, cx).map(|m| m.head);
                let head = head.and_then(|h| git2::Oid::from_str(&h).ok());
                Some((ReviewOf::Request(*iid), head))
            }
            Page::Branch(refname) => {
                let list = self.branches()?.list(cx);
                let branch = list.iter().find(|b| b.refname == *refname)?;
                let names = vec![branch.name.clone(), branch.refname.clone()];
                Some((ReviewOf::Branch(names), Some(branch.tip)))
            }
            _ => None,
        }
    }

    /// Whether any file of the request or branch `page` is viewed.
    pub(super) fn any_viewed(&self, page: &Page, cx: &App) -> bool {
        (self.review_of(page, cx)).is_some_and(|(of, head)| self.rv().any_viewed(&of, head, cx))
    }

    /// Every file of the request or branch `page` no longer viewed.
    pub(super) fn unview(&mut self, page: &Page, cx: &mut Context<Self>) {
        if let Some((of, head)) = self.review_of(page, cx) {
            self.rv().unview(&of, head, cx);
            cx.notify();
        }
    }

    /// Mark as unviewed in the menu of a request or a branch, while a file of it is viewed (the owner, 2026-12-29).
    pub(super) fn unview_entry(&self, page: &Page, cx: &App) -> Option<Entry> {
        let of = page.clone();
        self.any_viewed(page, cx).then(|| {
            Entry::new(UNVIEW, Act::new(move |this, _, cx| this.unview(&of, cx))).icon("eye")
        })
    }

    /// Request `iid`'s page on the host: the one the host gave, else made from the remote.
    pub(super) fn request_url(&self, iid: u64, cx: &App) -> Option<String> {
        self.web.as_ref()?;
        let link = self.route_link(&RequestRoute { number: iid }.route(), false, cx);
        link.ok().map(|l| l.url)
    }

    /// An open row's right click (The Design's 25): Rename…, Pin to every project, Move to ▸; Copy link, Open in the
    /// host; Close, Close the others.
    pub(super) fn item_context(&mut self, item: &Route, at: Point<Pixels>, cx: &mut Context<Self>) {
        let rename = {
            let item = item.clone();
            Entry::new(
                "Rename\u{2026}",
                Act::new(move |this, _, cx| this.start_rename(item.clone(), cx)),
            )
            .icon("pencil")
            .key("or double-click")
        };
        let pin = {
            let item = item.clone();
            Entry::new(
                "Pin to every project",
                Act::new(move |this, _, cx| this.pin_page(&item, cx)),
            )
            .icon("pin")
        };
        let mut groups = vec![vec![
            rename,
            pin,
            self.move_to_entry(super::groups::Unit::Page(item.clone())),
        ]];
        let mut links = self.item_links(item, cx).unwrap_or_default();
        let page = (self.nav.opened(item)).map_or_else(|| item.clone(), |o| o.page.clone());
        links.extend(self.address_of(&page, None).map(|address| {
            Entry::new(
                "Copy Artoo link",
                Act::new(move |this, _, cx| this.link_copied(address.text(), "this page", cx)),
            )
            .icon("link")
        }));
        groups.push(links);
        let unview = Page::from_route(item).and_then(|page| self.unview_entry(&page, cx));
        groups.extend(unview.map(|entry| vec![entry]));
        groups.push(self.close_entries(item));
        self.open_menu(at, groups, cx);
    }

    /// An open row's link: Copy link and Open in the host, a request's or a branch's, a comparison's page's.
    fn item_links(&self, item: &Route, cx: &App) -> Option<Vec<Entry>> {
        let page = match Page::from_route(item) {
            Some(Page::Request(_) | Page::Branch(_)) => item.clone(),
            Some(_) => return None,
            // A comparison: its link is its page's.
            None => match self.nav.opened(item).map(|o| o.page.clone()) {
                Some(page) if matches!(Page::from_route(&page), Some(Page::Compare(..))) => page,
                _ => return None,
            },
        };
        let web = self.web.as_ref()?;
        Some(match self.route_link(&page, false, cx) {
            Ok(link) => vec![
                Entry::new("Copy link", copied(link.clone())).icon("link"),
                Entry::new(format!("Open in {}", web.name()), Act::open_url(link.url))
                    .icon("external"),
            ],
            Err(_) => vec![Entry::off("No link: only on this Mac").icon("link")],
        })
    }

    /// Closing from an open row's menu: it (⌘W), the others under its space.
    fn close_entries(&self, item: &Route) -> Vec<Entry> {
        let Some(space) = self.item_space(item) else {
            return Vec::new();
        };
        let others: Vec<Route> = (self.open_items(space).into_iter())
            .map(|o| o.item.clone())
            .filter(|i| i != item)
            .collect();
        let closing = |items: Vec<Route>| {
            Act::new(move |this, _, cx| {
                for item in &items {
                    this.close_open(item, cx);
                }
            })
        };
        vec![
            Entry::new("Close", closing(vec![item.clone()]))
                .icon("x")
                .key("⌘W"),
            if others.is_empty() {
                Entry::off("Close the others")
            } else {
                Entry::new("Close the others", closing(others))
            },
        ]
    }

    /// The link of file `path` in the diff on screen, where the host anchors its files.
    pub(super) fn diff_file_link(&self, path: &str, cx: &App) -> Option<Link> {
        let web = self.web.as_ref()?;
        let page = self.route_link(&self.loaded_page(cx)?, true, cx).ok()?;
        let name = path.rsplit('/').next().unwrap_or(path);
        Some(page.at(&web.file_anchor(path), name))
    }

    /// A commit's link entry, for its right click: Copy link, or why there is none.
    pub(super) fn commit_link_entry(&self, sha: git2::Oid, cx: &App) -> Option<Entry> {
        self.web.as_ref()?;
        // A commit's page on the host is the same whatever branch it is listed under.
        let route = BranchCommitRoute {
            refname: String::new(),
            commit: sha.to_string(),
        }
        .route();
        Some(match self.route_link(&route, false, cx) {
            Ok(link) => Entry::new("Copy link", copied(link)).key("↗"),
            Err(_) => Entry::off("No link: only on this Mac"),
        })
    }

    /// Branch `refname`'s page on the host, or why it has none.
    pub(super) fn branch_link(&self, refname: &str, cx: &App) -> Result<Link, String> {
        let route = BranchRoute {
            refname: refname.to_owned(),
        };
        self.route_link(&route.route(), false, cx)
    }

    /// A branch's link entry, for its right click: Copy link, or why there is none.
    pub(super) fn branch_link_entry(&self, refname: &str, cx: &App) -> Option<Entry> {
        self.web.as_ref()?;
        Some(match self.branch_link(refname, cx) {
            Ok(link) => Entry::new("Copy link", copied(link)).key("↗"),
            Err(_) => Entry::off("No link: only on this Mac"),
        })
    }
}
