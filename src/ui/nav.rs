//! Where the window is (#71). Each space keeps one page, and its stack follows from it: a page's
//! parent is the page above it (`Page::parent`) — Merge requests › !398 › a commit of it. Esc goes
//! one page up and a space's root has none above it; ⌘[ ⌘] walk every page seen, across spaces; a
//! page reached from another space by a link says where it came from (‹ Inbox). The requests and
//! branches opened stay under their space in the menu, each with the page, file and scroll it was
//! left at; × or ⌘W closes one. A project reopens on the space and pages it was left on
//! (`nav.txt`).
//!
//! The page decides what is loaded: `show` loads it when the loaded branch, selection or request
//! differ from it, and the places that open something (a list's row, ⌘K, a notification, a link)
//! say where they went through `arrive`.

use super::groups::Groups;
use super::spaces::{BRANCHES, CODE, INBOX, KEPT, REQUESTS, Space};
use super::{Selection, Workspace, recents, zones};
use artoo_branches_api::Shows;
use artoo_core::route::{Place, Route};
use artoo_requests_api::RequestRoute;
use artoo_ui_kit::format;
use git2::Oid;
use gpui::{App, Context, ListOffset};
use std::collections::{HashMap, HashSet};

/// The pages the tab still coordinates, as it reads their routes (`Page::from_route`): Code's, the branches' and the
/// requests' item screen — its bar, its sections, its links. What any page is under, what stays open of it and
/// which space it is in are its pages' (`Drawn`); a route of another kind is kept and shown all the same.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Page {
    /// A file read in Code.
    File(String),
    /// A folder of the project in Code, by its path: its notes for the agent, its files, its
    /// README (#97).
    Folder(String),
    /// A branch, by its refname: off the main line its Commits · Changes (#74), the main line its
    /// commits with one of them shown.
    Branch(String),
    /// A commit of a branch off the main line: a level under its Commits (#74).
    BranchCommit(String, Oid),
    /// A run of a branch's commits picked with shift, newest and oldest: one diff, a level under
    /// its Commits.
    BranchCommits(String, Oid, Oid),
    /// Two versions of a branch compared.
    Versions(String, usize, usize),
    /// What is not committed, against `HEAD`.
    WorkingTree,
    /// Two refs compared (⌥⌘C): what the head changed against the base, since their merge base
    /// or directly (#147).
    Compare((String, Oid), (String, Oid), bool),
    Request(u64),
    /// A commit of a request.
    RequestCommit(u64, Oid),
    /// A run of a request's commits picked with shift, newest and oldest.
    RequestCommits(u64, Oid, Oid),
    /// Two versions of a request compared.
    RequestVersions(u64, usize, usize),
}

impl Page {
    /// A page as `nav.txt` kept it before routes (#165): read, never written.
    fn parse_key(key: &str) -> Option<Page> {
        let (kind, rest) = key.split_once(':').unwrap_or((key, ""));
        let mut parts = rest.splitn(4, ':');
        let mut next = || parts.next();
        Some(match kind {
            "file" => Page::File(rest.to_owned()),
            "folder" => Page::Folder(rest.to_owned()),
            "branch" => Page::Branch(rest.to_owned()),
            "branch-commit" => {
                let (id, refname) = rest.split_once(':')?;
                Page::BranchCommit(refname.to_owned(), Oid::from_str(id).ok()?)
            }
            "branch-commits" => {
                let (a, b) = (Oid::from_str(next()?).ok()?, Oid::from_str(next()?).ok()?);
                Page::BranchCommits(next()?.to_owned(), a, b)
            }
            "versions" => {
                let (a, b) = (next()?.parse().ok()?, next()?.parse().ok()?);
                Page::Versions(next()?.to_owned(), a, b)
            }
            "working-tree" => Page::WorkingTree,
            "compare" | "compare-direct" => {
                let (a, b) = (Oid::from_str(next()?).ok()?, Oid::from_str(next()?).ok()?);
                let (base, head) = (next()?.to_owned(), next()?.to_owned());
                Page::Compare((base, a), (head, b), kind == "compare")
            }
            "request" => Page::Request(rest.parse().ok()?),
            "request-commit" => {
                Page::RequestCommit(next()?.parse().ok()?, Oid::from_str(next()?).ok()?)
            }
            "request-commits" => Page::RequestCommits(
                next()?.parse().ok()?,
                Oid::from_str(next()?).ok()?,
                Oid::from_str(next()?).ok()?,
            ),
            "request-versions" => Page::RequestVersions(
                next()?.parse().ok()?,
                next()?.parse().ok()?,
                next()?.parse().ok()?,
            ),
            _ => return None,
        })
    }
}

/// An item open under a space as `nav.txt` kept it before routes (#165): read, never written.
fn item_key(key: &str) -> Option<Route> {
    match key.split_once(':')? {
        ("request", iid) => Some(Page::Request(iid.parse().ok()?).route()),
        ("branch", refname) => Some(Page::Branch(refname.to_owned()).route()),
        _ => None,
    }
}

/// What the tab's pages say of the routes they draw (`Pages`): the space each kind is in, its page one up, what
/// stays open of it. A kind no page draws in the tab is none of theirs: `nav.txt` drops it.
#[derive(Default)]
pub(super) struct Drawn(Vec<Drawer>);

#[derive(Clone, Copy)]
struct Drawer {
    space: Space,
    kinds: &'static [&'static str],
    parent: fn(&Route) -> Option<Route>,
    item: fn(&Route) -> Option<Route>,
    screen: fn(Option<&Route>) -> artoo_shell_api::Screen,
}

impl Drawn {
    pub(super) fn of<'a>(pages: impl IntoIterator<Item = &'a artoo_shell_api::Pages>) -> Self {
        Self(
            pages
                .into_iter()
                .map(|p| Drawer {
                    space: Space(p.space),
                    kinds: p.kinds,
                    parent: p.parent,
                    item: p.item,
                    screen: p.screen,
                })
                .collect(),
        )
    }

    fn drawer(&self, route: &Route) -> Option<&Drawer> {
        self.0
            .iter()
            .find(|d| d.kinds.contains(&route.kind.as_str()))
    }

    /// Whether a page of the tab draws `route`.
    pub(super) fn has(&self, route: &Route) -> bool {
        self.drawer(route).is_some()
    }

    /// The space `route` is in.
    pub(super) fn space(&self, route: &Route) -> Option<Space> {
        self.drawer(route).map(|d| d.space)
    }

    /// The page one up from `route`; none when that is its space's own page.
    pub(super) fn parent(&self, route: &Route) -> Option<Route> {
        (self.drawer(route)?.parent)(route)
    }

    /// What stays open under its space once `route` was seen.
    pub(super) fn item(&self, route: &Route) -> Option<Route> {
        (self.drawer(route)?.item)(route)
    }

    /// What the tab frames `route` as (`Pages::screen`); a page of its own when no page draws it.
    pub(super) fn screen(&self, route: &Route) -> artoo_shell_api::Screen {
        self.drawer(route)
            .map_or(artoo_shell_api::Screen::Own, |d| (d.screen)(Some(route)))
    }

    /// The page item `item` opens on when nothing kept another: itself when it is a page (a request, a branch),
    /// none when no page draws it (a comparison, whose page is the one it was left on).
    pub(super) fn item_page(&self, item: &Route) -> Option<Route> {
        self.has(item).then(|| item.clone())
    }
}

/// A request's section tabs (#73): tabs, not levels — the request is one page, a commit of it a
/// level under Commits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Overview,
    Commits,
    Changes,
}

impl Section {
    pub const ALL: [Section; 3] = [Section::Overview, Section::Commits, Section::Changes];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Commits => "Commits",
            Section::Changes => "Changes",
        }
    }
}

pub use artoo_branches_api::BranchRow;

/// A request or branch open under its space, and where it was left.
#[derive(Clone)]
pub struct Opened {
    /// What it is (`Drawn::item`): a request's page, a branch's, a comparison's key.
    pub item: Route,
    /// The page it was on.
    pub page: Route,
    /// The file and scroll it was at.
    place: Option<(String, ListOffset)>,
    /// The files of its diff when it was last shown: an agent draft on one is unsent work here.
    pub paths: Vec<String>,
    /// A request's section tab (#73).
    pub section: Section,
    /// A request only looked at: one italic row the next one opened replaces; touched — a file marked, a comment,
    /// a reply, an approval —, it stays (#194).
    pub preview: bool,
    /// When it was last on screen, the latest the highest: ⌘E lists what is open by it (#194).
    pub seen: u64,
}

/// What `nav.txt` keeps of a project.
struct Saved {
    repo: String,
    space: Space,
    pages: HashMap<Space, Route>,
    /// Each with its page when the item alone cannot say it: a comparison's.
    open: Vec<(Route, Option<Route>)>,
    groups: Groups,
}

/// A page seen, or a place in it a jump left (a file, a line, a find, #194): ⌘[ ⌘] come back to it.
#[derive(Clone, Debug)]
struct Moment {
    space: Space,
    page: Option<Route>,
    /// Where the diff was scrolled as it was left, for coming back to it on the same page.
    place: Option<(String, ListOffset)>,
    /// The line at the top of the view then, which ‹'s menu names it by (#194).
    line: Option<u32>,
    /// Pushed by a jump not landed yet: the page it lands on, when another, takes its place.
    landing: bool,
    /// The section of the page it was left from, when a jump went to another (#242): ⌘[ comes back to it.
    section: Option<Section>,
}

impl Moment {
    fn new(space: Space, page: Option<Route>) -> Self {
        Self {
            space,
            page,
            place: None,
            line: None,
            landing: false,
            section: None,
        }
    }
}

/// Two moments are one when they are the same page: where in it is what a jump adds.
impl PartialEq for Moment {
    fn eq(&self, other: &Self) -> bool {
        self.space == other.space && self.page == other.page
    }
}

pub struct Nav {
    pub space: Space,
    /// Each space's page; none at its root.
    pages: HashMap<Space, Route>,
    time: Vec<Moment>,
    at: usize,
    pub open: Vec<Opened>,
    /// The groups of them (#246).
    pub groups: Groups,
    /// The spaces whose open items the menu folds away (none at first).
    pub folded: HashSet<Space>,
    /// A space and page to show once the request list is in (a project reopened on one).
    pending_show: Option<(Space, Option<Route>)>,
    /// The menu's open items picked with shift or ⌘ (`artoo_ui_kit::picks`): ⌘W closes them, a drag takes them along.
    pub picked: artoo_ui_kit::picks::Picks<Route>,
    /// This project's pages pinned to every project (Design round 49): open here, drawn under Pinned and under no
    /// tab of its own.
    pub pinned: Vec<Route>,
    /// Loading what a page needs, or coming back to a moment: no new moment, no link.
    restoring: bool,
    /// The clock of `Opened::seen`.
    tick: u64,
    /// The pages ⌘W closed, the last last, each with when: ⌘⇧T opens the newest again, unless a project's tab was
    /// closed after it.
    pub closed: Vec<(Route, std::time::Instant)>,
}

impl Default for Nav {
    fn default() -> Self {
        Self {
            space: BRANCHES,
            pages: Default::default(),
            time: Vec::new(),
            at: 0,
            open: Vec::new(),
            groups: Groups::default(),
            // Every place's pages shown at first, Branches' too, as The Design draws Open.
            folded: HashSet::new(),
            pending_show: None,
            picked: Default::default(),
            pinned: Vec::new(),
            restoring: false,
            tick: 0,
            closed: Vec::new(),
        }
    }
}

impl Nav {
    pub fn can_back(&self) -> bool {
        self.at > 0
    }

    pub fn can_forward(&self) -> bool {
        self.at + 1 < self.time.len()
    }

    /// A new moment; the ones ahead of it are dropped, the same one twice is one. A jump that lands on another page
    /// is that page's moment.
    fn remember(&mut self, moment: Moment) {
        if self.time.get(self.at) == Some(&moment) {
            return;
        }
        if let Some(now) = self.time.get_mut(self.at)
            && now.landing
        {
            *now = moment;
            return;
        }
        let keep = (self.at + 1).min(self.time.len());
        self.time.truncate(keep);
        self.time.push(moment);
        // A long day is a long list: the oldest go.
        if self.time.len() > 200 {
            self.time.remove(0);
        }
        self.at = self.time.len() - 1;
    }

    /// A jump from `place` on the page on screen: where it leaves is a stop, and where it lands another (#194).
    fn jump(
        &mut self,
        place: Option<(String, ListOffset)>,
        line: Option<u32>,
        section: Option<Section>,
    ) {
        let Some(now) = self.time.get_mut(self.at) else {
            return;
        };
        if now.landing {
            return;
        }
        now.place = place;
        now.line = line;
        now.section = section;
        let next = Moment {
            place: None,
            line: None,
            section: None,
            landing: true,
            ..now.clone()
        };
        self.time.truncate(self.at + 1);
        self.time.push(next);
        if self.time.len() > 200 {
            self.time.remove(0);
        }
        self.at = self.time.len() - 1;
    }

    /// The jump is over on the page it began on.
    fn landed(&mut self) {
        if let Some(now) = self.time.get_mut(self.at) {
            now.landing = false;
        }
    }

    pub(super) fn opened(&self, item: &Route) -> Option<&Opened> {
        self.open.iter().find(|o| &o.item == item)
    }

    fn opened_mut(&mut self, item: &Route) -> Option<&mut Opened> {
        self.open.iter_mut().find(|o| &o.item == item)
    }

    /// `item` came on screen: ⌘E lists it first among what is open.
    fn see(&mut self, item: &Route) {
        self.tick += 1;
        let tick = self.tick;
        if let Some(open) = self.opened_mut(item) {
            open.seen = tick;
        }
    }

    /// Request `iid` was touched — a file marked, a comment, a reply, an approval —: no longer only looked at.
    pub(super) fn touched(&mut self, iid: u64) {
        let item = RequestRoute { number: iid }.route();
        if let Some(open) = self.opened_mut(&item) {
            open.preview = false;
        }
    }

    /// `nav.txt`'s line for project `repo`: the space, each space's page, the open items, then the pages of any
    /// other space. The spaces with a column are `KEPT`, the one on screen by its place there; another is kept by
    /// its id.
    fn line(&self, repo: &str, drawn: &Drawn) -> String {
        let pages: Vec<String> = KEPT
            .iter()
            .map(|space| {
                self.pages
                    .get(space)
                    .map_or_else(|| "-".to_owned(), Route::text)
            })
            .collect();
        let space = KEPT
            .iter()
            .position(|s| *s == self.space)
            .map_or_else(|| self.space.name().to_owned(), |ix| ix.to_string());
        // An item as its own page; a comparison as the page it was left on: its sides' commits come
        // back with it (#149).
        let open: Vec<String> = self
            .open
            .iter()
            .map(|o| {
                drawn
                    .item_page(&o.item)
                    .unwrap_or_else(|| o.page.clone())
                    .text()
            })
            .collect();
        // Each a route, which says its space: a line written before them ends at the open items.
        let mut others: Vec<(&str, String)> = self
            .pages
            .iter()
            .filter(|(space, _)| !KEPT.contains(space))
            .map(|(space, page)| (space.name(), page.text()))
            .collect();
        others.sort();
        let mut others: String = others.into_iter().map(|(_, p)| format!("\t{p}")).collect();
        // Their groups last, where a line written before them ends.
        if let Some(groups) = self.groups.line() {
            others.push('\t');
            others.push_str(&groups);
        }
        format!(
            "{repo}\t{space}\t{}\t{}{others}",
            pages.join("\t"),
            open.join(" ")
        )
    }

    /// What `line` kept: the space, the pages and the open items. A space kept by its id is one of `known`; a
    /// route of a kind no page of the tab draws is dropped.
    fn read(line: &str, known: &[Space], drawn: &Drawn) -> Option<Saved> {
        let mut cols = line.split('\t');
        let repo = cols.next()?.to_owned();
        let space = cols.next()?;
        let space = match space.parse::<usize>() {
            Ok(ix) => *KEPT.get(ix)?,
            Err(_) => *known.iter().find(|s| s.name() == space)?,
        };
        // Each kept as a route; a line written before routes as the keys it had then.
        let route_of = |text: &str| {
            Route::parse(text)
                .or_else(|| Page::parse_key(text).map(|p| p.route()))
                .map(reopened)
                .filter(|route| drawn.has(route))
        };
        let mut pages = HashMap::new();
        for space in KEPT {
            if let Some(page) = route_of(cols.next()?) {
                pages.insert(space, page);
            }
        }
        let open = cols
            .next()
            .unwrap_or_default()
            .split(' ')
            .filter_map(|key| match route_of(key) {
                // An item's own page is the item alone.
                Some(page) => {
                    let item = drawn.item(&page)?;
                    Some(if item == page {
                        (item, None)
                    } else {
                        (item, Some(page))
                    })
                }
                None => Some((item_key(key).filter(|r| drawn.has(r))?, None)),
            })
            .collect::<Vec<_>>();
        // Each open page with its tab, as the groups are kept against.
        let items: Vec<(Route, String)> = (open.iter())
            .map(|(item, page)| {
                let tab = drawn.space(page.as_ref().unwrap_or(item));
                (
                    item.clone(),
                    tab.map_or_else(String::new, |s| s.name().to_owned()),
                )
            })
            .collect();
        let mut groups = Groups::default();
        for column in cols {
            if let Some(read) = Groups::read(column, &items) {
                groups = read;
            } else if let Some(page) = route_of(column)
                && let Some(space) = drawn.space(&page).filter(|s| !KEPT.contains(s))
            {
                pages.insert(space, page);
            }
        }
        Some(Saved {
            repo,
            space,
            pages,
            open,
            groups,
        })
    }
}

/// The page a request is opened again on: its Changes are All, always (`Since v2` is chosen each time), so one kept on
/// two of its versions is the request's own page.
fn reopened(page: Route) -> Route {
    match Page::from_route(&page) {
        Some(Page::RequestVersions(number, ..)) => Page::Request(number).route(),
        _ => page,
    }
}

const FILE: &str = "nav.txt";

/// A row's words split into its number (`!398`, `#412`: kept when it is named) and its title.
pub(super) fn split_number(label: &str) -> (&str, &str) {
    match label.split_once(' ') {
        Some((number, title)) if number.starts_with(['!', '#']) => (number, title),
        _ => ("", label),
    }
}

/// An open page's row as the reviewer's name gives it: `!398 Login fix` for `!398 Refactor the login screen`.
pub(super) fn named_label(label: &str, name: &str) -> String {
    match split_number(label).0 {
        "" => name.to_owned(),
        number => format!("{number} {name}"),
    }
}

impl Workspace {
    fn page_name_key(&self, item: &Route) -> Option<String> {
        // A pinned page's row names its project's page (Design round 49).
        if let Some((project, item)) = super::pinned::of_key(item) {
            return Some(artoo_core::storage::name_key(&project, &item.text()));
        }
        Some(artoo_core::storage::name_key(
            self.root.as_deref()?,
            &item.text(),
        ))
    }

    /// The name the reviewer gave open page `item`.
    pub(super) fn page_name(&self, item: &Route) -> Option<&str> {
        let key = self.page_name_key(item)?;
        self.page_names.get(&key).map(String::as_str)
    }

    /// Rename… or a double click: the page's row becomes a field, its name or its title typed in it.
    pub(super) fn start_rename(&mut self, item: Route, cx: &mut Context<Self>) {
        let own = self.page_name(&item).map(str::to_owned);
        self.label_name = own
            .or_else(|| self.row_title(&item, cx))
            .unwrap_or_default();
        self.renaming_group = None;
        self.pin_group_rename = false;
        self.renaming = Some(item);
        self.start_field(super::lists::Field::Rename, cx);
    }

    /// ↵: the name kept; empty, the page is called by its own words again.
    pub(super) fn save_rename(&mut self, cx: &mut Context<Self>) {
        self.save_pinned_group_name(cx);
        self.save_group_name();
        if let Some(item) = self.renaming.clone()
            && let Some(key) = self.page_name_key(&item)
        {
            let name = self.label_name.trim().to_owned();
            if name.is_empty() {
                self.page_names.remove(&key);
            } else {
                self.page_names.insert(key, name);
            }
            artoo_core::storage::save_names(&self.page_names);
            // A pinned page of another project: its tab reads the names again.
            if let Some((project, _)) = super::pinned::of_key(&item)
                && let Some(tab) = self.tab_of_project(&project, &[cx.entity_id()], cx)
            {
                tab.update(cx, |tab, cx| {
                    tab.page_names = artoo_core::storage::load_names();
                    cx.notify();
                });
            }
        }
        self.cancel_rename(cx);
    }

    /// Esc or a click elsewhere: the row as it was.
    pub(super) fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        self.renaming = None;
        self.renaming_group = None;
        self.pin_group_rename = false;
        self.label_name.clear();
        if self.field == Some(super::lists::Field::Rename) {
            self.field = None;
        }
        cx.notify();
    }

    /// The page of the space on screen; None at its root.
    pub(super) fn nav_page(&self) -> Option<&Route> {
        self.nav.pages.get(&self.nav.space)
    }

    /// The page on screen as the tab reads it, when it is one it coordinates.
    pub(super) fn shown_page(&self) -> Option<Page> {
        self.nav_page().and_then(Page::from_route)
    }

    /// The page space `space` keeps.
    pub(super) fn page_of(&self, space: Space) -> Option<&Route> {
        self.nav.pages.get(&space)
    }

    /// What the tab's pages say of the routes they draw.
    pub(super) fn drawn(&self) -> Drawn {
        Drawn::of(self.parts.iter().filter_map(|p| p.pages.as_ref()))
    }

    /// What stays open of `route` under its space (`Drawn::item`).
    pub(super) fn item_of(&self, route: &Route) -> Option<Route> {
        self.drawn().item(route)
    }

    /// What the page on screen is framed as, as its pages say (`Pages::screen`); a page of its own when none draws
    /// it.
    pub(super) fn screen(&self) -> artoo_shell_api::Screen {
        let route = self.nav_page();
        self.pages_drawing(self.nav.space, route)
            .map_or(artoo_shell_api::Screen::Own, |p| (p.screen)(route))
    }

    /// At a list of the tab's: the space's own page is its list (the branches', the requests').
    pub(super) fn at_root_list(&self) -> bool {
        self.screen() == artoo_shell_api::Screen::List
    }

    /// At the Inbox's list: its Filter in the bar, as a list's (#197).
    pub(super) fn at_inbox(&self) -> bool {
        self.nav.space == INBOX && self.nav_page().is_none()
    }

    /// What is loaded, as a page of Branches or Merge requests (`History::loaded_route`).
    pub(super) fn loaded_page(&self, cx: &App) -> Option<Route> {
        self.branches()?
            .loaded(self.nav_page(), cx)
            .filter(|route| self.drawn().has(route))
    }

    /// The review as a page asks it (`Review`), and what the tab reads most of it: the diff shown, the file it is at
    /// and its path, the open file's rows, whether the diff is narrow, the view's options, the diff's list, a code
    /// character's width, the repository it reads.
    pub(super) fn review_api(&self) -> Option<std::rc::Rc<dyn artoo_review_api::Review>> {
        self.services.get()
    }

    pub(super) fn shown_diff(
        &self,
        cx: &App,
    ) -> Option<std::sync::Arc<artoo_review_api::diff::Diff>> {
        self.review_api()?.shown(cx)
    }

    pub(super) fn diff_file(&self, cx: &App) -> usize {
        self.review_api().map_or(0, |r| r.file(cx))
    }

    pub(super) fn current_path(&self, cx: &App) -> Option<String> {
        self.review_api()?.current_path(cx)
    }

    pub(super) fn diff_data(&self, cx: &App) -> Option<std::sync::Arc<crate::rows::FileData>> {
        self.review_api()?.data(cx)
    }

    pub(super) fn tight(&self, cx: &App) -> bool {
        self.review_api().is_some_and(|r| r.tight(cx))
    }

    pub(super) fn diff_narrow(&self, cx: &App) -> bool {
        self.review_api().is_some_and(|r| r.narrow(cx))
    }

    pub(super) fn view_options(&self, cx: &App) -> crate::storage::ViewOptions {
        self.review_api().map(|r| r.options(cx)).unwrap_or_default()
    }

    pub(super) fn diff_list(&self, cx: &App) -> gpui::ListState {
        match self.review_api() {
            Some(r) => r.diff_list(cx),
            None => gpui::ListState::new(0, gpui::ListAlignment::Top, gpui::px(0.)),
        }
    }

    pub(super) fn char_width(&self, cx: &App) -> f32 {
        self.review_api().map_or(0., |r| r.char_width(cx))
    }

    pub(super) fn review_root(&self, cx: &App) -> Option<std::path::PathBuf> {
        self.review_api()?.root(cx)
    }

    /// The review, which every tab has (its parts make it): what the tab asks of the diff.
    pub(super) fn rv(&self) -> std::rc::Rc<dyn artoo_review_api::Review> {
        self.services
            .get()
            .expect("a tab's review: artoo_review::install")
    }

    /// The requests as a page asks them.
    pub(super) fn requests_api(&self) -> Option<std::rc::Rc<dyn artoo_requests_api::Requests>> {
        self.services.get()
    }

    /// What the tab reads most of the requests (`Requests`): the one open, a request by its number, the list, the
    /// open one's discussions and your pending comments on it.
    pub(super) fn current_request(&self, cx: &App) -> Option<u64> {
        self.requests_api()?.current(cx)
    }

    pub(super) fn find_request(&self, number: u64, cx: &App) -> Option<crate::mr::Mr> {
        self.requests_api()?.find(number, cx)
    }

    pub(super) fn request_list(&self, cx: &App) -> Vec<crate::mr::Mr> {
        self.requests_api().map(|r| r.list(cx)).unwrap_or_default()
    }

    pub(super) fn requests_available(&self, cx: &App) -> bool {
        self.requests_api().is_some_and(|r| r.available(cx))
    }

    pub(super) fn requests_listing(&self, cx: &App) -> bool {
        self.requests_api().is_some_and(|r| r.listing(cx))
    }

    pub(super) fn request_login(&self, cx: &App) -> Option<String> {
        self.requests_api()?.login(cx)
    }

    pub(super) fn request_members(&self, cx: &App) -> Vec<(String, String)> {
        self.requests_api()
            .map(|r| r.members(cx))
            .unwrap_or_default()
    }

    pub(super) fn request_threads(&self, cx: &App) -> Vec<crate::mr::Thread> {
        self.requests_api()
            .map(|r| r.threads(cx))
            .unwrap_or_default()
    }

    pub(super) fn request_thread(&self, ix: usize, cx: &App) -> Option<crate::mr::Thread> {
        self.requests_api()?.thread(ix, cx)
    }

    pub(super) fn request_drafts(&self, cx: &App) -> Vec<crate::mr::Draft> {
        self.requests_api()
            .map(|r| r.drafts(cx))
            .unwrap_or_default()
    }

    /// The branches as a page asks them.
    pub(super) fn branches(&self) -> Option<std::rc::Rc<dyn artoo_branches_api::Branches>> {
        self.services.get()
    }

    /// What the tab reads most of the branches (`Branches`): the list, the branch open, what the diff shows of it,
    /// its commits and versions.
    pub(super) fn branch_list(&self, cx: &App) -> std::sync::Arc<Vec<crate::git::BranchRef>> {
        self.branches().map(|b| b.list(cx)).unwrap_or_default()
    }

    pub(super) fn branch_ix(&self, cx: &App) -> Option<usize> {
        self.branches()?.branch(cx)
    }

    pub(super) fn selection(&self, cx: &App) -> Selection {
        self.branches().map_or(Selection::None, |b| b.selection(cx))
    }

    pub(super) fn commit_count(&self, cx: &App) -> usize {
        self.branches().map_or(0, |b| b.commit_count(cx))
    }

    pub(super) fn commit_info(&self, ix: usize, cx: &App) -> Option<crate::git::CommitInfo> {
        self.branches()?.commit(ix, cx)
    }

    pub(super) fn commit_at(&self, id: Oid, cx: &App) -> Option<usize> {
        self.branches()?.commit_of(id, cx)
    }

    pub(super) fn version_at(&self, ix: usize, cx: &App) -> Option<artoo_core::git::Version> {
        self.branches()?.version(ix, cx)
    }

    /// Something was opened: its space and page come on screen, over the Inbox or Settings.
    pub(super) fn arrive(&mut self, page: Route, cx: &mut App) {
        let Some(space) = self.drawn().space(&page) else {
            return;
        };
        self.inbox = space == INBOX;
        self.settings_open = false;
        self.set_page(page, cx);
    }

    /// The section a request opened anew starts on: Overview when you have never been inside it,
    /// else Changes (#73).
    fn first_section(&self, item: &Route, cx: &App) -> Section {
        match Page::from_route(item) {
            Some(Page::Request(iid)) if !self.opened_before(iid, cx) => Section::Overview,
            _ => Section::Changes,
        }
    }

    /// The section tabs of the page's item: a request's three (#73), a branch off the main line's
    /// Commits and Changes (#74); none for anything else.
    pub(super) fn item_sections(&self, cx: &App) -> &'static [Section] {
        match self.shown_page() {
            Some(
                Page::Request(_)
                | Page::RequestCommit(..)
                | Page::RequestCommits(..)
                | Page::RequestVersions(..),
            ) => &Section::ALL,
            Some(Page::BranchCommit(..)) => &[Section::Overview, Section::Changes],
            Some(Page::Branch(refname) | Page::BranchCommits(refname, ..))
                if self.branches().is_some_and(|b| b.tabbed(&refname, cx)) =>
            {
                &[Section::Commits, Section::Changes]
            }
            _ => &[],
        }
    }

    /// The section tab of the item on screen: a commit of it is under Commits, two versions
    /// compared under Changes.
    pub(super) fn page_section(&self, cx: &App) -> Option<Section> {
        if self.item_sections(cx).is_empty() {
            return None;
        }
        // A branch's commit has its own two tabs, kept by the branches.
        if matches!(self.shown_page(), Some(Page::BranchCommit(..))) {
            let overview = self.branches().is_some_and(|b| b.commit_overview(cx));
            return Some(if overview {
                Section::Overview
            } else {
                Section::Changes
            });
        }
        let item = self.item_of(self.nav_page()?)?;
        Some(
            self.nav
                .opened(&item)
                .map_or(Section::Changes, |o| o.section),
        )
    }

    /// The item's tab on screen when it is the tabbed page itself, not a level under it.
    pub(super) fn page_tab(&self, cx: &App) -> Option<Section> {
        matches!(self.shown_page(), Some(Page::Request(_) | Page::Branch(_)))
            .then(|| self.page_section(cx))
            .flatten()
    }

    /// Section `section` of the item on screen; from a level under it, the item's page again.
    pub(super) fn show_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if !self.item_sections(cx).contains(&section) {
            return;
        }
        // A commit's Overview and Changes are its own, not the item's: the page stays.
        if matches!(self.shown_page(), Some(Page::BranchCommit(..))) {
            if let Some(b) = self.branches() {
                b.set_commit_overview(section == Section::Overview, cx);
            }
            return cx.notify();
        }
        let Some(page) = self.nav_page().cloned() else {
            return;
        };
        let drawn = self.drawn();
        let (Some(item), Some(space)) = (drawn.item(&page), drawn.space(&page)) else {
            return;
        };
        if let Some(open) = self.nav.opened_mut(&item) {
            open.section = section;
        }
        let top = drawn.item_page(&item).unwrap_or_else(|| page.clone());
        if page != top {
            self.show(space, Some(top), cx);
        }
        cx.notify();
    }

    /// ⌃⇥ and ⌃⇧⇥: the next or the previous section tab, going round.
    pub(super) fn step_section(&mut self, forward: bool, cx: &mut Context<Self>) {
        // In Code they walk the files open as tabs (#75).
        if self.nav.space == CODE {
            return self.step_code_tab(forward, cx);
        }
        // In the Inbox they walk its tabs, All · Mentions · Reviews (#191; Design round 90, A3: the other kinds are in
        // Filter's menu).
        if self.at_inbox()
            && let Some(requests) = self.requests_api()
        {
            use artoo_core::notice::Why;
            let shown = requests.inbox_filter(cx);
            let whys: Vec<Option<Why>> = std::iter::once(None).chain(Why::TABS.map(Some)).collect();
            let at = whys.iter().position(|w| *w == shown.why).unwrap_or(0);
            let n = whys.len();
            let why = whys[(at + if forward { 1 } else { n - 1 }) % n];
            return self.inbox_act(
                artoo_requests_api::InboxEvent::Filter(artoo_requests_api::InboxFilter {
                    why,
                    ..shown
                }),
                cx,
            );
        }
        // On the merge requests' list they walk its tabs, All · To review · Mine (#191).
        if self.nav.space == REQUESTS
            && self.at_root_list()
            && self.requests_available(cx)
            && let Some(requests) = self.requests_api()
        {
            use artoo_requests_api::Scope;
            let scopes = [Scope::All, Scope::ReviewMe, Scope::Mine];
            let at = scopes
                .iter()
                .position(|s| *s == requests.scope(cx))
                .unwrap_or(0);
            let n = scopes.len();
            requests.set_scope(scopes[(at + if forward { 1 } else { n - 1 }) % n], cx);
            return cx.notify();
        }
        // On the main line they turn its two tabs over (#208).
        if let Some(Page::Branch(refname)) = self.shown_page()
            && let Some(b) = self.branches()
            && b.main_line(&refname, cx)
        {
            let changes = !b.main_changes(cx);
            return self.main_tab(changes, cx);
        }
        // And a comparison's.
        if let Some(changes) = self.compare_tab(cx) {
            return self.turn_compare(!changes, cx);
        }
        let (sections, Some(at)) = (self.item_sections(cx), self.page_section(cx)) else {
            return;
        };
        let n = sections.len();
        let ix = sections.iter().position(|s| *s == at).unwrap_or(0);
        self.show_section(sections[(ix + if forward { 1 } else { n - 1 }) % n], cx);
    }

    /// `page` becomes its space's and the space the one on screen; the request or branch it is of
    /// stays open in the menu; a moment of time.
    fn set_page(&mut self, page: Route, cx: &mut App) {
        let drawn = self.drawn();
        let Some(space) = drawn.space(&page) else {
            return;
        };
        self.keep_place(cx);
        // A link clicked on the page left: its card does not come over this one.
        self.mention_hover = None;
        // Shown for another tab, the pinned page went elsewhere in its project: the project switches (O1).
        if self.host_tab.is_some()
            && !drawn
                .item(&page)
                .is_some_and(|i| self.nav.pinned.contains(&i))
        {
            self.leave_host(cx);
        }
        self.nav.space = space;
        self.nav.pages.insert(space, page.clone());
        if let Some(item) = drawn.item(&page) {
            match self.nav.opened_mut(&item) {
                Some(open) => open.page = page.clone(),
                None => {
                    let section = self.first_section(&item, cx);
                    // A request opened anew is looked at until touched: it takes the place of the one looked at
                    // before (#194).
                    let preview = !self.nav.restoring
                        && matches!(Page::from_route(&item), Some(Page::Request(_)));
                    if preview {
                        let gone: Vec<Route> = (self.nav.open.iter())
                            .filter(|o| o.preview)
                            .map(|o| o.item.clone())
                            .collect();
                        self.nav.open.retain(|o| !o.preview);
                        self.nav.picked.retain(|p| !gone.contains(p));
                    }
                    self.nav.open.push(Opened {
                        item: item.clone(),
                        page: page.clone(),
                        place: None,
                        paths: Vec::new(),
                        section,
                        preview,
                        seen: 0,
                    })
                }
            }
            // A branch's commit opens on its Changes; its Overview is for that page only.
            if !matches!(Page::from_route(&page), Some(Page::BranchCommit(..)))
                && let Some(branches) = self.branches()
            {
                branches.set_commit_overview(false, cx);
            }
            // A commit of a request is a level under Commits, picked there when esc comes back to
            // it; two versions compared are Changes (#73).
            let section = match Page::from_route(&page) {
                Some(Page::RequestCommit(_, id) | Page::BranchCommit(_, id)) => {
                    if let Some(branches) = self.branches() {
                        branches.pick_commits(id, None, cx);
                    }
                    Some(Section::Commits)
                }
                // A run is picked there as it was, newest first.
                Some(
                    Page::RequestCommits(_, newest, oldest)
                    | Page::BranchCommits(_, newest, oldest),
                ) => {
                    if let Some(branches) = self.branches() {
                        branches.pick_commits(newest, Some(oldest), cx);
                    }
                    Some(Section::Commits)
                }
                Some(Page::RequestVersions(..)) => Some(Section::Changes),
                _ => None,
            };
            if let Some(section) = section
                && let Some(open) = self.nav.opened_mut(&item)
            {
                open.section = section;
            }
            self.nav.see(&item);
        }
        self.remember_moment();
        self.save_nav();
    }

    /// Page `page` opened from where the tab is (a pick, a step, a part's `Frame::open`): it comes
    /// on screen, kept in the history, and what it shows is loaded (`load_page`).
    pub(super) fn go_page(&mut self, page: Route, cx: &mut Context<Self>) {
        self.arrive(page.clone(), cx);
        self.load_page(page, true, cx);
        cx.notify();
    }

    /// `selection` of the branch open picked — a commit, a run, two versions —: opened as the page
    /// it is (`History::route_of`); loaded as it is where it is no page of the item on screen.
    pub(super) fn pick(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let drawn = self.drawn();
        let item = self.nav_page().and_then(|p| drawn.item(p));
        let page = self
            .branches()
            .and_then(|b| b.route_of(selection, cx))
            .filter(|page| drawn.space(page) == Some(self.nav.space) && drawn.item(page) == item);
        match (page, selection) {
            (Some(page), _) => self.go_page(page, cx),
            (None, Selection::Commit(ix)) => self.select_commit(ix, cx),
            (None, Selection::Commits { newest, oldest }) => {
                self.select_commits(newest, oldest, cx)
            }
            (None, Selection::Versions { from, to }) => self.select_versions(from, to, cx),
            (None, Selection::None | Selection::WorkingTree) => {}
        }
    }

    /// Commit `ix` of the list opened from wherever the window is (a ⌘K result, a link, a place
    /// opened lately): its page, kept in the history and loaded; where it is none, loaded and
    /// followed.
    pub(super) fn open_commit(&mut self, ix: usize, cx: &mut Context<Self>) {
        match self
            .branches()
            .and_then(|b| b.route_of(Selection::Commit(ix), cx))
            .filter(|route| self.drawn().has(route))
        {
            Some(page) => self.go_page(page, cx),
            None => {
                self.select_commit(ix, cx);
                self.follow_loaded(cx);
            }
        }
    }

    /// What is loaded comes on screen as its page, from wherever the window was (a ⌘K result, a
    /// file of the diff).
    pub(super) fn follow_loaded(&mut self, cx: &mut App) {
        if let Some(page) = self.loaded_page(cx) {
            self.arrive(page, cx);
        }
    }

    /// What is selected inside the open request or branch changed (a commit, versions): the page
    /// follows. Not while a request is still loading, nor while a page is being put back.
    pub(super) fn record(&mut self, cx: &mut App) {
        if self.branches().is_some_and(|b| b.settling(cx)) || self.nav.restoring {
            return;
        }
        let Some(page) = self.loaded_page(cx) else {
            return;
        };
        let drawn = self.drawn();
        if drawn.space(&page) == Some(self.nav.space)
            && drawn.item(&page) == self.nav_page().and_then(|p| drawn.item(p))
        {
            self.set_page(page, cx);
        }
    }

    fn remember_moment(&mut self) {
        if self.nav.restoring {
            return;
        }
        let moment = Moment::new(self.nav.space, self.nav_page().cloned());
        self.nav.remember(moment);
    }

    /// `jump` — to a file, a line, a find — from where the diff on screen is: where it leaves is a stop ⌘[ comes
    /// back to, and where it lands another (#194). Scrolling and ↑ ↓ are no jump.
    pub(super) fn jumping(
        &mut self,
        cx: &mut Context<Self>,
        jump: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        if !self.nav.restoring {
            let place = self.rv().place(cx);
            let section = self.page_section(cx);
            self.nav.jump(place, self.rv().top_line(cx), section);
        }
        self.keep_line(cx);
        jump(self, cx);
        self.nav.landed();
    }

    /// The moment on screen is left: where its diff is, kept for coming back to it.
    fn leave_moment(&mut self, cx: &App) {
        let page = self.nav_page().cloned();
        let place = self.rv().place(cx);
        let line = self.rv().top_line(cx);
        if let Some(now) = self.nav.time.get_mut(self.nav.at) {
            now.landing = false;
            if now.page == page && place.is_some() {
                now.place = place;
                now.line = line;
            }
        }
    }

    /// Back to `place` in the diff on screen: scrolled there, its file opened first when another is shown alone.
    fn return_to(&mut self, place: (String, ListOffset), cx: &mut Context<Self>) {
        if self.rv().go_place(place.clone(), cx) {
            return;
        }
        let ix = (self.shown_diff(cx).as_ref())
            .and_then(|d| d.files.iter().position(|f| f.path() == place.0));
        if let Some(ix) = ix {
            self.rv().restore_at(Some(place), cx);
            self.select_file(ix, cx);
        }
    }

    /// Before the loaded request or branch makes way: where it was, for coming back to it.
    fn keep_place(&mut self, cx: &App) {
        self.keep_line(cx);
        let Some(page) = self.loaded_page(cx) else {
            return;
        };
        let Some(item) = self.item_of(&page) else {
            return;
        };
        let review = self.rv();
        let place = review.place(cx);
        let paths: Vec<String> = review
            .shown(cx)
            .map(|d| d.files.iter().map(|f| f.path().to_owned()).collect())
            .unwrap_or_default();
        if let Some(open) = self.nav.opened_mut(&item) {
            open.page = page;
            if place.is_some() {
                open.place = place;
            }
            if !paths.is_empty() {
                open.paths = paths;
            }
        }
    }

    /// Shows `page` of `space`, loading what it needs. The menu, esc, ⌘[ ⌘] and the open items
    /// come here.
    pub(super) fn show(&mut self, space: Space, page: Option<Route>, cx: &mut Context<Self>) {
        // Leaving the requests list lands what waits in it (round 41).
        let on_list = |space: Space, page: &Option<Route>| space == REQUESTS && page.is_none();
        if on_list(self.nav.space, &self.nav_page().cloned())
            && !on_list(space, &page)
            && let Some(requests) = self.requests_api()
        {
            requests.apply_held(cx);
        }
        self.keep_place(cx);
        self.nav.space = space;
        match &page {
            Some(page) => self.nav.pages.insert(space, page.clone()),
            None => self.nav.pages.remove(&space),
        };
        if let Some(branches) = self.branches() {
            branches.stop_waiting(cx);
        }
        self.inbox = space == INBOX;
        self.settings_open = false;
        self.nav.restoring = true;
        match page {
            None => self.enter_root(space, cx),
            Some(page) => self.load_page(page, false, cx),
        }
        self.nav.restoring = false;
        if let Some(item) = (self.nav_page().cloned()).and_then(|p| self.drawn().item(&p)) {
            self.nav.see(&item);
        }
        self.remember_moment();
        self.save_nav();
        cx.notify();
    }

    /// A space's root: the Inbox's list, the list of branches or requests; Code's project, and any other space's
    /// own page as its pages draw it.
    fn enter_root(&mut self, space: Space, cx: &mut Context<Self>) {
        match space {
            INBOX => {
                // On screen before the pick: the row it reads stays under New.
                self.watch_inbox(cx);
                // The first row shown: a notice, or an agent's answer (#116).
                let first = self.inbox_rows(cx).first().copied();
                if let Some(requests) = self.requests_api() {
                    requests.inbox_pick(first, cx);
                }
                self.refresh_notices(cx);
            }
            BRANCHES => {
                self.zone = zones::Zone::List;
                self.show_pages(space, None, false, cx);
            }
            REQUESTS => {
                self.pick_first_request(cx);
                self.read_preview(cx);
                self.zone = zones::Zone::List;
                // A project without a token: the connect panel takes the keyboard.
                if self.requests_api().is_some_and(|r| r.connectable(cx))
                    && let Some(connecting) = self.connecting()
                {
                    connecting.take_keyboard(cx);
                }
            }
            _ => {
                self.show_pages(space, None, false, cx);
                // A plugin's list takes the keys as Branches' and the requests' do: ↑ ↓ pick, ↵ opens.
                if self.at_root_list() {
                    self.zone = zones::Zone::List;
                }
            }
        }
    }

    /// Loads what `page` shows: its feature's pages read it (`Pages::show`), `opened` anew or gone
    /// back to. An item shown in place of another comes back where it was left.
    fn load_page(&mut self, page: Route, opened: bool, cx: &mut Context<Self>) {
        let drawn = self.drawn();
        if let Some(item) = drawn.item(&page) {
            let loaded = self.loaded_page(cx).and_then(|p| drawn.item(&p));
            if loaded.as_ref() != Some(&item) {
                let place = self.nav.opened(&item).and_then(|o| o.place.clone());
                self.rv().restore_at(place, cx);
            }
        }
        if let Some(space) = drawn.space(&page) {
            self.show_pages(space, Some(&page), opened, cx);
        }
        // A branch's or a request's: what the tab does after (`History::show_opened`) — the request
        // on the branch, the watch, the page following what is shown, the places opened lately.
        match self.branches().and_then(|b| b.take_shown(cx)) {
            Some(Shows::Branch { ix, read }) => self.branch_opened(ix, read, cx),
            Some(Shows::Request(iid)) => self.select_request(iid, cx),
            Some(Shows::Shown { commit, follow }) => {
                if follow {
                    self.record(cx);
                }
                if let Some(commit) = commit {
                    self.remember_commit(&commit);
                }
            }
            Some(Shows::Stay) | None => {}
        }
    }

    /// What a page waited for is in (a request's commits, a branch's versions): the page is shown
    /// (`History::finish_waiting`). Whether it was.
    pub(super) fn finish_pending(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(finished) = self.branches().and_then(|b| b.finish_waiting(cx)) else {
            return false;
        };
        self.record(cx);
        if let Some(commit) = finished.commit {
            self.remember_commit(&commit);
        }
        cx.notify();
        true
    }

    /// Commit `commit` kept among the places opened lately.
    pub(super) fn remember_commit(&mut self, commit: &artoo_core::git::CommitInfo) {
        self.remember_place(
            recents::Key::Commit(commit.id),
            artoo_core::emoji::shown(&commit.summary),
            format!("commit {}", format::short(commit.id)),
        );
    }

    /// Esc, once nothing smaller is open: one page up; nothing at a space's root.
    pub(super) fn go_up(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.nav_page().cloned() else {
            return;
        };
        let drawn = self.drawn();
        let up = drawn.parent(&page);
        if up.is_none() {
            // Back at the root: the list selects what was open.
            match drawn.item(&page).as_ref().and_then(Page::from_route) {
                Some(Page::Request(iid)) => {
                    if let Some(requests) = self.requests_api() {
                        requests.back_to_list(iid, cx);
                    }
                }
                Some(Page::Branch(_) | Page::WorkingTree) => {
                    if let Some(branches) = self.branches() {
                        branches.back_to_list(&page, cx);
                    }
                }
                _ => {}
            }
        }
        self.show(self.nav.space, up, cx);
    }

    /// ⌘[ and ⌘]: the page seen before or after, in whatever space.
    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.nav.can_back() {
            self.leave_moment(cx);
            self.nav.at -= 1;
            self.travel(cx);
        }
    }

    pub(super) fn go_forward(&mut self, cx: &mut Context<Self>) {
        if self.nav.can_forward() {
            self.leave_moment(cx);
            self.nav.at += 1;
            self.travel(cx);
        }
    }

    fn travel(&mut self, cx: &mut Context<Self>) {
        let Some(moment) = self.nav.time.get(self.nav.at).cloned() else {
            return;
        };
        let at = self.nav.at;
        // A place on the page on screen: the diff scrolls back to it (#194).
        let here = !self.settings_open
            && moment.space == self.nav.space
            && moment.page.as_ref() == self.nav_page();
        if here {
            // Left from another section: back to it (#242).
            if let Some(section) = moment.section {
                self.show_section(section, cx);
            }
            if let Some(place) = moment.place {
                self.return_to(place, cx);
            }
            return cx.notify();
        }
        self.show(moment.space, moment.page, cx);
        if let Some(section) = moment.section {
            self.show_section(section, cx);
        }
        // Showing it is not a new moment.
        self.nav.at = at;
    }

    /// A space's row or ⌃⌘1…4: the page it was left on; its row again, its root.
    pub(super) fn enter_space(&mut self, space: Space, cx: &mut Context<Self>) {
        let page = if space == self.nav.space && !self.settings_open {
            None
        } else {
            self.page_of(space).cloned()
        };
        self.show(space, page, cx);
    }

    /// An open item's row in the menu: back to it, as it was left.
    pub(super) fn show_open(&mut self, item: &Route, cx: &mut Context<Self>) {
        // One an agent gathered starts where its comments are (#148).
        if let Some(Page::Request(iid)) = Page::from_route(item)
            && self.agent_fresh.remove(&iid)
        {
            return self.open_gathered(iid, cx);
        }
        let Some(page) = self.nav.opened(item).map(|o| reopened(o.page.clone())) else {
            return;
        };
        let Some(space) = self.drawn().space(&page) else {
            return;
        };
        self.show(space, Some(page), cx);
    }

    /// `page`'s request, comparison or working tree open under its space without loading it, on
    /// Changes, after the others (#148, #149). One open already keeps its place; a comparison not
    /// on screen goes to the commits `page` has. Whether it was added.
    pub(super) fn open_quietly(&mut self, page: Route, cx: &App) -> bool {
        let drawn = self.drawn();
        let Some(item) = drawn.item(&page) else {
            return false;
        };
        let loaded = self.loaded_page(cx).and_then(|p| drawn.item(&p)).as_ref() == Some(&item);
        if let Some(open) = self.nav.opened_mut(&item) {
            // One no page draws (a comparison) is the page it is given.
            if !loaded && !drawn.has(&item) {
                open.page = page;
            }
            return false;
        }
        self.nav.open.push(Opened {
            item,
            page,
            place: None,
            paths: Vec::new(),
            section: Section::Changes,
            preview: false,
            seen: 0,
        });
        true
    }

    /// × on an open item, or ⌘W on the one on screen: it leaves the menu; on screen, its space's
    /// root comes.
    pub(super) fn close_open(&mut self, item: &Route, cx: &mut Context<Self>) {
        self.sync_groups();
        let before = self.before_groups();
        self.close_one(item, cx);
        // The last page out of a group ends it, said with Undo (#246).
        self.regrouped(before, cx);
    }

    /// Open item `item` closed, the groups left to the caller (`regrouped`) — once its part, asked, lets it
    /// (`Parts::closing`, #260): one that asks first closes it later with `Frame::close_item`.
    pub(super) fn close_one(&mut self, item: &Route, cx: &mut Context<Self>) {
        let asks = self.parts.iter().filter_map(|p| p.closing.clone());
        let keeps = asks
            .collect::<Vec<_>>()
            .into_iter()
            .any(|may| !may(item, cx));
        if !keeps {
            self.close_now(item, cx);
        }
    }

    /// Open item `item` closed without asking its part (`Frame::close_item`). The one on screen gives its place to
    /// the page after it in the menu, else the one before it; the space's root only when none is left (the owner,
    /// 2026-12-03).
    pub(super) fn close_now(&mut self, item: &Route, cx: &mut Context<Self>) {
        let drawn = self.drawn();
        let space = self.item_space(item);
        let neighbour = space.and_then(|space| self.neighbour_of(item, space));
        if let Some(opened) = self.nav.opened(item).cloned() {
            // A pinned page closes in every project, said with Undo (Design round 49): its Undo, not ⌘⇧T, brings
            // it back.
            if self.nav.pinned.contains(item) {
                self.closed_pinned(opened, cx);
            } else {
                self.remember_closed(opened.page);
            }
        }
        self.nav.open.retain(|o| &o.item != item);
        self.nav.groups.leave(item);
        self.nav.picked.retain(|o| o != item);
        let shown = space
            .and_then(|space| self.page_of(space))
            .and_then(|p| drawn.item(p))
            .as_ref()
            == Some(item);
        if let Some(space) = space.filter(|_| shown) {
            self.nav.pages.remove(&space);
            if let Some(Page::Request(iid)) = Page::from_route(item)
                && self.requests_api().and_then(|r| r.current(cx)) == Some(iid)
            {
                self.drop_request(cx);
            }
            if space == self.nav.space {
                match neighbour {
                    Some(next) => self.show_open(&next, cx),
                    None => self.show(space, None, cx),
                }
            }
        }
        self.save_nav();
        cx.notify();
    }

    /// The open page under `space` that takes `item`'s place: the next in the menu's order, else the one before.
    fn neighbour_of(&self, item: &Route, space: Space) -> Option<Route> {
        let order: Vec<Route> = (self.synced_groups().order().into_iter())
            .filter(|r| self.item_space(r) == Some(space))
            .collect();
        let at = order.iter().position(|r| r == item)?;
        (order.get(at + 1))
            .or_else(|| at.checked_sub(1).and_then(|i| order.get(i)))
            .cloned()
    }

    /// Page `page` closed now, for ⌘⇧T; twenty are kept.
    pub(super) fn remember_closed(&mut self, page: Route) {
        self.nav.closed.retain(|(p, _)| *p != page);
        self.nav.closed.push((page, std::time::Instant::now()));
        let over = self.nav.closed.len().saturating_sub(20);
        self.nav.closed.drain(..over);
    }

    /// ⌘⇧T: the page closed last opened again where it was, when it was closed after the last project's tab
    /// (`tab_at`). Whether one was.
    pub(super) fn reopen_page(
        &mut self,
        tab_at: Option<std::time::Instant>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((page, at)) = self.nav.closed.last().cloned() else {
            return false;
        };
        if tab_at.is_some_and(|tab| tab > at) {
            return false;
        }
        self.nav.closed.pop();
        let page = reopened(page);
        let Some(space) = self.drawn().space(&page) else {
            return self.reopen_page(tab_at, cx);
        };
        self.show(space, Some(page), cx);
        true
    }

    /// ⌘W: closes the open items picked in the menu, else what is open on screen — a request, a
    /// branch, a file's or a folder's tab in Code.
    pub(super) fn close_shown(&mut self, cx: &mut Context<Self>) {
        if self.close_picked(cx) {
            return;
        }
        let Some(page) = self.nav_page() else {
            return;
        };
        match self.item_of(page) {
            Some(item) => self.close_open(&item, cx),
            None => self.close_own(self.nav.space, cx),
        }
    }

    /// The request list came in: requests open in the menu that are not in it any more (merged,
    /// closed) stay there, what became of them read once (#114: no pin needed); a page waiting
    /// for the list is shown.
    pub(super) fn requests_listed(&mut self, cx: &mut Context<Self>) {
        let open: Vec<u64> = self
            .nav
            .open
            .iter()
            .filter_map(|o| match Page::from_route(&o.item) {
                Some(Page::Request(iid)) => Some(iid),
                _ => None,
            })
            .collect();
        if let Some(requests) = self.requests_api() {
            let gone = requests.unlisted(&open, cx);
            self.read_left(gone, cx);
        }
        if let Some((space, page)) = self.nav.pending_show.take() {
            self.show(space, page, cx);
        }
        // The list came in under its root: the first request is picked and previewed (#72).
        if self.nav.space == REQUESTS && self.at_root_list() {
            self.pick_first_request(cx);
            self.read_preview(cx);
        }
    }

    /// The project just opened: the space and pages it was left on, else its checked-out branch.
    pub(super) fn restore_nav(&mut self, head: Option<usize>, cx: &mut Context<Self>) {
        let repo = self.nav_repo();
        let known: Vec<Space> = artoo_shell_api::spaces::known(cx)
            .iter()
            .map(|s| s.space)
            .collect();
        let drawn = self.drawn();
        let saved = crate::storage::read(FILE)
            .lines()
            .filter_map(|line| Nav::read(line, &known, &drawn))
            .find(|saved| Some(&saved.repo) == repo.as_ref());
        self.nav = Nav::default();
        if let Some(branches) = self.branches() {
            branches.stop_waiting(cx);
        }
        let Some(Saved {
            space,
            pages,
            open,
            groups,
            ..
        }) = saved
        else {
            if let Some(ix) = head {
                self.open_branch(ix, None, cx);
            }
            return;
        };
        self.nav.pages = pages;
        for (item, kept) in open {
            let Some(page) = self
                .nav
                .pages
                .values()
                .find(|p| drawn.item(p).as_ref() == Some(&item))
                .cloned()
                .or(kept)
                .or_else(|| drawn.item_page(&item))
            else {
                continue;
            };
            self.nav.open.push(Opened {
                item,
                page,
                place: None,
                paths: Vec::new(),
                section: Section::Changes,
                preview: false,
                seen: 0,
            });
        }
        // A page pinned stands under Pinned; one closed there while this project was not open is gone.
        self.take_pinned(cx);
        // A page that did not come back is in no group; a group stays, kept as it was left.
        self.nav.groups = groups;
        self.sync_groups();
        self.gather_open();
        let page = self.nav.pages.get(&space).cloned();
        // Underneath a page that loads nothing of its own, the checked-out branch, as before:
        // ⌘K's commits and the files' revision come from it.
        let page_space = page.as_ref().and_then(|p| drawn.space(p));
        let item = page.as_ref().map(|p| drawn.screen(p)) == Some(artoo_shell_api::Screen::Item);
        if !item && let Some(ix) = head {
            self.nav.restoring = true;
            self.select_branch(ix, None, cx);
            self.nav.restoring = false;
        }
        let needs_list = page_space == Some(REQUESTS);
        if needs_list && self.requests_api().is_some_and(|r| r.listing(cx)) {
            self.nav.space = space;
            self.nav.pages.remove(&space);
            self.nav.pending_show = Some((space, page));
        } else {
            self.show(space, page, cx);
        }
        // Opened to show its pinned page for another tab (Design round 49, O1).
        self.show_pending_visit(cx);
    }

    fn nav_repo(&self) -> Option<String> {
        self.root.as_ref().map(|r| crate::comment::key(r))
    }

    pub(super) fn save_nav(&self) {
        let Some(repo) = self.nav_repo() else {
            return;
        };
        let mut lines: Vec<String> = crate::storage::read(FILE)
            .lines()
            .filter(|l| l.split('\t').next() != Some(repo.as_str()))
            .map(str::to_owned)
            .collect();
        lines.push(self.nav.line(&repo, &self.drawn()));
        crate::storage::save(FILE, lines.join("\n") + "\n");
    }

    /// ⌥⌘→ ⌥⌘← (Ctrl+PageDown, Ctrl+PageUp elsewhere): the next or the previous item open under
    /// the space — its requests or branches, Code's tabs —, going round.
    pub(super) fn step_open_item(&mut self, forward: bool, cx: &mut Context<Self>) {
        let space = self.nav.space;
        if space == CODE {
            return self.step_code_tab(forward, cx);
        }
        let items: Vec<Route> = self
            .open_items(space)
            .into_iter()
            .map(|o| o.item.clone())
            .collect();
        let n = items.len();
        if n == 0 {
            return;
        }
        let at = self
            .page_of(space)
            .and_then(|p| self.item_of(p))
            .and_then(|i| items.iter().position(|x| *x == i));
        let to = match at {
            Some(at) => (at + if forward { 1 } else { n - 1 }) % n,
            None if forward => 0,
            None => n - 1,
        };
        self.nav.picked.clear();
        self.show_open(&items[to], cx);
    }

    /// The items ⌥⌘→ and ⌥⌘← step to from the page on screen (`step_open_item`), for the menu to show their keys over
    /// them while ⌘ is held (#193): none in Code, whose tabs it steps, nor where there is nowhere else to go.
    pub(super) fn open_steps(&self) -> (Option<Route>, Option<Route>) {
        let space = self.nav.space;
        if space == CODE {
            return (None, None);
        }
        let items: Vec<Route> = (self.open_items(space).into_iter())
            .map(|o| o.item.clone())
            .collect();
        let n = items.len();
        let at = (self.page_of(space))
            .and_then(|p| self.item_of(p))
            .and_then(|i| items.iter().position(|x| *x == i));
        let (next, previous) = match at {
            Some(at) => ((at + 1) % n, (at + n - 1) % n),
            None if n > 0 => (0, n - 1),
            None => return (None, None),
        };
        let other = |to: usize| (Some(to) != at).then(|| items[to].clone());
        let next_item = other(next);
        // Two open: both keys go to the other one, which says ⌥⌘→ alone.
        let previous_item = other(previous).filter(|p| Some(p) != next_item.as_ref());
        (next_item, previous_item)
    }

    /// The open items of `space`, oldest first.
    pub(super) fn open_items(&self, space: Space) -> Vec<&Opened> {
        let drawn = self.drawn();
        self.nav
            .open
            .iter()
            .filter(|o| drawn.space(&o.page) == Some(space))
            .collect()
    }

    /// The space item `item` is open under: its page's.
    pub(super) fn item_space(&self, item: &Route) -> Option<Space> {
        let drawn = self.drawn();
        self.nav
            .opened(item)
            .and_then(|o| drawn.space(&o.page))
            .or_else(|| drawn.space(item))
    }

    /// The page place `space` is left on that no item stays open for (a file in Code): a row of the menu's too, closed
    /// and picked as the open pages are.
    pub(super) fn own_page(&self, space: Space) -> Option<&Route> {
        self.page_of(space).filter(|p| self.item_of(p).is_none())
    }

    /// The open pages in the order the menu draws them, whatever they are — requests, branches, a plugin's pages, the
    /// file Code is at —: each place's in turn, or as they were opened, then those in Groups; one folded away is left
    /// out.
    fn menu_items(&self, cx: &App) -> Vec<Route> {
        let flat = self.layout.opens_flat;
        let groups = self.synced_groups();
        let shown = |space: Space| -> Vec<Route> {
            (groups.rows(&super::grouping::list_of(space)).into_iter())
                .filter_map(|(_, row)| match row {
                    super::groups::Row::Page(item) => Some(item.clone()),
                    super::groups::Row::Head(_) => None,
                })
                .filter(|item| self.nav.opened(item).is_some())
                .collect()
        };
        let folded = |space: &Space| self.nav.folded.contains(space);
        let offered = self.offered_spaces(cx);
        let spaces = artoo_shell_api::spaces::ordered(&self.layout.spaces, &offered);
        let places = (spaces.iter())
            .map(|info| info.space)
            .filter(|space| *space != artoo_shell_api::spaces::GROUPS && (flat || !folded(space)))
            .map(|space| (self.own_page(space).cloned(), shown(space)));
        let at = |item: &Route| self.nav.open.iter().position(|o| &o.item == item);
        let mut items = run_of(places, flat.then_some(&at));
        if !folded(&artoo_shell_api::spaces::GROUPS) {
            items.extend(shown(artoo_shell_api::spaces::GROUPS));
        }
        items
    }

    /// Shift or ⌘ and a click on an open item in the menu: picked as a list's rows are (`artoo_ui_kit::picks`) among
    /// all the menu's open pages, of whatever kind (the owner, 2026-12-29), from the one on screen when none was, to
    /// close with ⌘W or drag together.
    pub(super) fn pick_open(
        &mut self,
        item: Route,
        how: artoo_ui_kit::picks::Click,
        cx: &mut Context<Self>,
    ) {
        let items = self.menu_items(cx);
        // Nothing picked yet: the picking begins at the page on screen, as a list's at its selected row.
        if self.nav.picked.is_empty()
            && let Some(shown) =
                (self.nav_page()).map(|p| self.item_of(p).unwrap_or_else(|| p.clone()))
            && items.contains(&shown)
        {
            self.nav.picked.only(shown);
        }
        self.nav.picked.keep(&items);
        self.nav.picked.click(&items, item, how);
        cx.notify();
    }

    /// ⌘W with open items picked in the menu: they all close.
    pub(super) fn close_picked(&mut self, cx: &mut Context<Self>) -> bool {
        if self.nav.picked.is_empty() {
            return false;
        }
        for item in self.nav.picked.take() {
            match self.drawn().space(&item) {
                Some(space) if self.own_page(space) == Some(&item) => self.close_own(space, cx),
                _ => self.close_open(&item, cx),
            }
        }
        true
    }

    /// The row of place `space`'s own page closed (`own_page`): on screen, as ⌘W closes it; from another place its
    /// row goes, and you stay where you are.
    pub(super) fn close_own(&mut self, space: Space, cx: &mut Context<Self>) {
        let Some(page) = self.own_page(space).cloned() else {
            return;
        };
        let code = matches!(
            Page::from_route(&page),
            Some(Page::File(_) | Page::Folder(_))
        );
        if self.nav.space == space && !code {
            return self.go_up(cx);
        }
        self.remember_closed(page);
        if self.nav.space == space {
            return self.close_code_tab(cx);
        }
        self.nav.pages.remove(&space);
        self.save_nav();
        cx.notify();
    }

    /// Whether `item` is the one on screen.
    pub(super) fn is_shown(&self, item: &Route) -> bool {
        self.nav_page().and_then(|p| self.item_of(p)).as_ref() == Some(item)
    }

    /// The menu's open items of a space shown or folded away.
    pub(super) fn toggle_open_items(&mut self, space: Space, cx: &mut Context<Self>) {
        self.mark_motion(&format!("opens-{}", space.id()), cx);
        if !self.nav.folded.remove(&space) {
            self.nav.folded.insert(space);
        }
        cx.notify();
    }

    /// Opens branch `ix` as a page of Branches (a list's row, ⌘K, a link).
    pub(super) fn open_branch(&mut self, ix: usize, keep: Option<Oid>, cx: &mut Context<Self>) {
        let Some(refname) = self
            .branches()
            .and_then(|b| b.list(cx).get(ix).map(|b| b.refname.clone()))
        else {
            return;
        };
        let item = Page::Branch(refname).route();
        let place = (!self.is_shown(&item))
            .then(|| self.nav.opened(&item).and_then(|o| o.place.clone()))
            .flatten();
        self.arrive(item, cx);
        self.rv().restore_at(place, cx);
        self.select_branch(ix, keep, cx);
    }
}

/// Where a page was opened among the others; none for a place's own page.
type OpenedAt<'a> = &'a dyn Fn(&Route) -> Option<usize>;

/// The run shift picks through: each place's own page, then its open ones; with `at`, where each was opened, in that
/// order, the places' own pages last, as the menu draws them.
fn run_of(
    places: impl Iterator<Item = (Option<Route>, Vec<Route>)>,
    at: Option<OpenedAt>,
) -> Vec<Route> {
    let mut run: Vec<Route> = places
        .flat_map(|(own, pages)| own.into_iter().chain(pages))
        .collect();
    if let Some(at) = at {
        run.sort_by_key(|page| at(page).unwrap_or(usize::MAX));
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_runs_from_the_first_open_page_to_the_last_a_file_in_code_among_them() {
        use artoo_ui_kit::picks::{Click, Picks};
        let file = Page::File("src/a.rs".into()).route();
        let (tree, one, two) = (
            Page::WorkingTree.route(),
            Page::Request(1).route(),
            Page::Request(2).route(),
        );
        let places = || {
            [
                (Some(file.clone()), vec![]),
                (None, vec![one.clone(), two.clone()]),
                (None, vec![tree.clone()]),
            ]
            .into_iter()
        };
        // By place, as the menu stacks them.
        let by_place = run_of(places(), None);
        assert_eq!(by_place, [&file, &one, &two, &tree].map(Route::clone));
        // In the order opened, the file last.
        let opened = [two.clone(), tree.clone(), one.clone()];
        let at = |page: &Route| opened.iter().position(|o| o == page);
        let run = run_of(places(), Some(&at));
        assert_eq!(run, [&two, &tree, &one, &file].map(Route::clone));
        for (from, to) in [(&two, &file), (&file, &two)] {
            let mut picks = Picks::default();
            picks.only(from.clone());
            let shift = Click {
                range: true,
                toggle: false,
            };
            picks.click(&run, to.clone(), shift);
            assert!(run.iter().all(|page| picks.contains(page)));
        }
    }

    /// The tab's pages as their owners draw them (`Pages::parent`, `Pages::item`; each owner tests its own), and a
    /// plugin's space of its own.
    fn drawn() -> Drawn {
        fn parent(route: &Route) -> Option<Route> {
            match Page::from_route(route)? {
                Page::RequestCommit(n, _)
                | Page::RequestCommits(n, ..)
                | Page::RequestVersions(n, ..) => Some(Page::Request(n).route()),
                Page::BranchCommit(b, _) | Page::BranchCommits(b, ..) | Page::Versions(b, ..) => {
                    Some(Page::Branch(b).route())
                }
                Page::File(path) | Page::Folder(path) => {
                    Some(Page::Folder(path.rsplit_once('/')?.0.to_owned()).route())
                }
                _ => None,
            }
        }
        fn item(route: &Route) -> Option<Route> {
            Some(match Page::from_route(route)? {
                Page::Request(n)
                | Page::RequestCommit(n, _)
                | Page::RequestCommits(n, ..)
                | Page::RequestVersions(n, ..) => Page::Request(n).route(),
                Page::Branch(b)
                | Page::BranchCommit(b, _)
                | Page::BranchCommits(b, ..)
                | Page::Versions(b, ..) => Page::Branch(b).route(),
                Page::WorkingTree => Page::WorkingTree.route(),
                Page::Compare((a, _), (b, _), _) => comparison(&a, &b),
                Page::File(_) | Page::Folder(_) => return None,
            })
        }
        let jira: fn(&Route) -> Option<Route> = |r| Some(r.clone());
        Drawn(vec![
            Drawer {
                space: CODE,
                kinds: &["code.file", "code.folder"],
                parent,
                item,
                screen: |_| artoo_shell_api::Screen::Own,
            },
            Drawer {
                space: BRANCHES,
                kinds: &[
                    "branches.branch",
                    "branches.commit",
                    "branches.commits",
                    "branches.versions",
                    "branches.working-tree",
                    "branches.compare",
                ],
                parent,
                item,
                screen: |_| artoo_shell_api::Screen::Item,
            },
            Drawer {
                space: REQUESTS,
                kinds: &[
                    "requests.request",
                    "requests.commit",
                    "requests.commits",
                    "requests.versions",
                ],
                parent,
                item,
                screen: |_| artoo_shell_api::Screen::Item,
            },
            Drawer {
                space: Space("jira"),
                kinds: &["jira.issue"],
                parent: |_| None,
                item: jira,
                screen: |_| artoo_shell_api::Screen::Own,
            },
        ])
    }

    /// Two refs compared as the branches keep them open: by their names, either way round.
    fn comparison(a: &str, b: &str) -> Route {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        Route {
            kind: "branches.comparison".to_owned(),
            args: format!(r#"{{"a":"{a}","b":"{b}"}}"#),
        }
    }

    #[test]
    fn a_page_is_in_the_space_of_the_pages_that_draw_it() {
        let drawn = drawn();
        let id = Oid::from_str("0123456789012345678901234567890123456789").unwrap();
        assert_eq!(
            drawn.space(&Page::RequestCommit(398, id).route()),
            Some(REQUESTS)
        );
        assert_eq!(
            drawn.space(&Page::File("a/b.kt".into()).route()),
            Some(CODE)
        );
        let gone = Route::parse(r#"plugin.page{"x":1}"#).unwrap();
        assert!(!drawn.has(&gone) && drawn.space(&gone).is_none());
        // An item that is a page opens on itself; one no page draws (a comparison) on the page it was left on.
        let request = Page::Request(398).route();
        assert_eq!(drawn.item_page(&request), Some(request));
        assert_eq!(drawn.item_page(&comparison("main", "x")), None);
    }

    #[test]
    fn a_page_is_framed_as_its_pages_say() {
        use artoo_shell_api::Screen;
        let drawn = drawn();
        assert_eq!(drawn.screen(&Page::Request(398).route()), Screen::Item);
        assert_eq!(drawn.screen(&Page::WorkingTree.route()), Screen::Item);
        assert_eq!(
            drawn.screen(&Page::File("a/b.kt".into()).route()),
            Screen::Own
        );
        // A plugin's page has its own; one nobody draws has no islands but the tool window.
        let issue = Route::parse(r#"jira.issue{"key":"PAY-1"}"#).unwrap();
        assert_eq!(drawn.screen(&issue), Screen::Own);
        let gone = Route::parse(r#"plugin.page{"x":1}"#).unwrap();
        assert_eq!(drawn.screen(&gone), Screen::Own);
    }

    #[test]
    fn pages_and_open_items_survive_nav_txt() {
        let drawn = drawn();
        let id = Oid::from_str("0123456789012345678901234567890123456789").unwrap();
        let pages = [
            Page::File("src/a b.rs".into()),
            Page::Folder("core/money".into()),
            Page::Branch("refs/heads/feature/x".into()),
            Page::BranchCommit("refs/heads/feature/x".into(), id),
            Page::Versions("refs/remotes/origin/x".into(), 1, 3),
            Page::WorkingTree,
            Page::Compare(("main".into(), id), ("origin/x".into(), id), true),
            Page::Compare(("main".into(), id), ("origin/x".into(), id), false),
            Page::Request(398),
            Page::RequestCommit(398, id),
            Page::RequestVersions(398, 0, 2),
        ];
        for page in pages {
            assert_eq!(Page::from_route(&page.route()), Some(page.clone()));
            assert_eq!(
                Route::parse(&page.route().text()).and_then(|r| Page::from_route(&r)),
                Some(page)
            );
        }
        // nav.txt before routes (#165): its keys still read.
        assert_eq!(
            Page::parse_key(&format!("branch-commit:{id}:refs/heads/feature/x")),
            Some(Page::BranchCommit("refs/heads/feature/x".into(), id))
        );
        assert_eq!(
            Page::parse_key("file:src/a b.rs"),
            Some(Page::File("src/a b.rs".into()))
        );
        // A compare kept before Direct was kept with it is since the merge base (#147).
        assert_eq!(
            Page::parse_key(&format!("compare:{id}:{id}:main:origin/x")),
            Some(Page::Compare(
                ("main".into(), id),
                ("origin/x".into(), id),
                true
            ))
        );
        let mut nav = Nav {
            space: REQUESTS,
            ..Nav::default()
        };
        nav.pages
            .insert(CODE, Page::File("README.md".into()).route());
        nav.pages
            .insert(REQUESTS, Page::RequestCommit(398, id).route());
        let compare = Page::Compare(("main".into(), id), ("origin/x".into(), id), false).route();
        for (item, page) in [
            (Page::Request(398).route(), Page::Request(398).route()),
            (
                Page::Branch("refs/heads/main".into()).route(),
                Page::WorkingTree.route(),
            ),
            (comparison("main", "origin/x"), compare.clone()),
            (Page::WorkingTree.route(), Page::WorkingTree.route()),
        ] {
            nav.open.push(Opened {
                page,
                item,
                place: None,
                paths: Vec::new(),
                section: Section::Changes,
                preview: false,
                seen: 0,
            });
        }
        let Saved {
            repo,
            space,
            pages,
            open,
            ..
        } = Nav::read(&nav.line("_Users_me_repo", &drawn), &[], &drawn).unwrap();
        assert_eq!(repo, "_Users_me_repo");
        assert_eq!(space, REQUESTS);
        assert_eq!(
            pages.get(&CODE).cloned(),
            Some(Page::File("README.md".into()).route())
        );
        assert_eq!(pages.get(&BRANCHES), None);
        assert_eq!(
            pages.get(&REQUESTS).cloned(),
            Some(Page::RequestCommit(398, id).route())
        );
        // A comparison comes back with its page, its sides' commits in it; an item that is a page alone.
        assert_eq!(
            open,
            [
                (Page::Request(398).route(), None),
                (Page::Branch("refs/heads/main".into()).route(), None),
                (comparison("main", "origin/x"), Some(compare)),
                (Page::WorkingTree.route(), None),
            ]
        );
    }

    /// A route of a kind no page of the tab draws (a plugin gone) is dropped where it is read, column or item.
    #[test]
    fn a_route_nobody_draws_is_dropped() {
        let drawn = drawn();
        let gone = r#"plugin.page{"x":1}"#;
        let line = format!("r\t1\t-\t{gone}\t-\t-\t{gone} requests.request{{\"number\":7}}");
        let Saved { pages, open, .. } = Nav::read(&line, &[], &drawn).unwrap();
        assert!(pages.is_empty());
        assert_eq!(open, [(Page::Request(7).route(), None)]);
    }

    /// A space `nav.txt` has no column for is kept by its id, and its page after the open items; both read back
    /// while its owner offers them.
    #[test]
    fn a_space_of_its_own_is_kept_by_its_id() {
        let (drawn, jira) = (drawn(), Space("jira"));
        let issue = Route::parse(r#"jira.issue{"key":"DCT-123"}"#).unwrap();
        let mut nav = Nav {
            space: jira,
            ..Nav::default()
        };
        nav.pages.insert(jira, issue.clone());
        let line = nav.line("r", &drawn);
        assert!(line.starts_with("r\tjira\t"), "{line}");
        assert!(line.ends_with(&format!("\t{}", issue.text())), "{line}");
        let saved = Nav::read(&line, &[jira], &drawn).unwrap();
        assert_eq!(saved.space, jira);
        assert_eq!(saved.pages.get(&jira), Some(&issue));
        assert!(Nav::read(&line, &[], &drawn).is_none());
        // Its pages gone, the line still reads: only what they drew is dropped.
        let none = Drawn::default();
        let saved = Nav::read(&line, &[jira], &none).unwrap();
        assert!(saved.pages.is_empty());
    }

    /// All is always the default: a request left on two of its versions comes back on All its changes.
    #[test]
    fn a_request_kept_on_its_versions_comes_back_on_all() {
        let drawn = drawn();
        let since = Page::RequestVersions(7, 0, 1).route().text();
        let line = format!("r\t1\t-\t-\t-\t{since}\t{since}");
        let Saved { pages, open, .. } = Nav::read(&line, &[], &drawn).unwrap();
        assert_eq!(pages.get(&REQUESTS), Some(&Page::Request(7).route()));
        assert_eq!(open, [(Page::Request(7).route(), None)]);
    }

    #[test]
    fn a_line_written_before_routes_still_reads() {
        let drawn = drawn();
        let id = "0123456789012345678901234567890123456789";
        let line = format!(
            "_Users_me_repo\t3\t-\tfile:README.md\t-\trequest-commit:398:{id}\trequest:398 branch:refs/heads/main compare-direct:{id}:{id}:main:origin/x working-tree"
        );
        let Saved {
            space, pages, open, ..
        } = Nav::read(&line, &[], &drawn).unwrap();
        let id = Oid::from_str(id).unwrap();
        assert_eq!(space, REQUESTS);
        assert_eq!(
            pages.get(&CODE).cloned(),
            Some(Page::File("README.md".into()).route())
        );
        assert_eq!(
            pages.get(&REQUESTS).cloned(),
            Some(Page::RequestCommit(398, id).route())
        );
        let compare = Page::Compare(("main".into(), id), ("origin/x".into(), id), false).route();
        assert_eq!(
            open,
            [
                (Page::Request(398).route(), None),
                (Page::Branch("refs/heads/main".into()).route(), None),
                (comparison("main", "origin/x"), Some(compare)),
                (Page::WorkingTree.route(), None),
            ]
        );
    }

    #[test]
    fn time_drops_what_was_ahead_and_keeps_one_of_a_kind() {
        let mut nav = Nav::default();
        let at = |space, page: Option<Page>| Moment::new(space, page.map(|p| p.route()));
        nav.remember(at(INBOX, None));
        nav.remember(at(REQUESTS, Some(Page::Request(1))));
        nav.remember(at(REQUESTS, Some(Page::Request(1))));
        nav.remember(at(BRANCHES, None));
        assert_eq!(nav.time.len(), 3);
        // A commit of the main line is a page of its own: a moment after its branch's.
        let id = Oid::from_str("0123456789012345678901234567890123456789").unwrap();
        let main = "refs/heads/main".to_owned();
        nav.remember(at(BRANCHES, Some(Page::Branch(main.clone()))));
        nav.remember(at(BRANCHES, Some(Page::BranchCommit(main, id))));
        assert_eq!(nav.time.len(), 5);
        nav.time.truncate(3);
        nav.at = 0;
        assert!(nav.can_forward() && !nav.can_back());
        nav.remember(at(CODE, None));
        assert_eq!(nav.time.len(), 2);
        assert!(!nav.can_forward());
    }

    #[test]
    fn a_renamed_request_keeps_its_number_and_a_branch_has_none() {
        assert_eq!(
            named_label("!398 Refactor the login screen state", "Login fix"),
            "!398 Login fix"
        );
        assert_eq!(named_label("feature/login-state", "Login"), "Login");
        assert_eq!(split_number("!398 Refactor"), ("!398", "Refactor"));
        assert_eq!(split_number("feature/a b"), ("", "feature/a b"));
    }

    #[test]
    fn a_jump_is_a_stop_and_one_landing_on_another_page_is_that_page() {
        let mut nav = Nav::default();
        let at = |space, page: Option<Page>| Moment::new(space, page.map(|p| p.route()));
        let place = |path: &str| Some((path.to_owned(), ListOffset::default()));
        nav.remember(at(REQUESTS, Some(Page::Request(1))));
        // A line gone to in the same request: where it left is a stop, ⌘[ comes back to it.
        nav.jump(place("a.kt"), Some(12), None);
        nav.landed();
        assert_eq!(nav.time.len(), 2);
        assert!(nav.can_back());
        assert_eq!(
            nav.time[0].place.as_ref().map(|(p, _)| p.as_str()),
            Some("a.kt")
        );
        // The line in view goes with it, for ‹'s menu (#194).
        assert_eq!(nav.time[0].line, Some(12));
        // The same page remembered again is no new moment.
        nav.remember(at(REQUESTS, Some(Page::Request(1))));
        assert_eq!(nav.time.len(), 2);
        // A jump that lands on another page is that page's moment, not a second of this one.
        nav.jump(place("b.kt"), None, None);
        nav.remember(at(CODE, Some(Page::File("b.kt".into()))));
        assert_eq!(nav.time.len(), 3);
        assert_eq!(nav.time[2].page, Some(Page::File("b.kt".into()).route()));
        assert!(!nav.time[2].landing);
    }
}
