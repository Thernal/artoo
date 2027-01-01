//! Branches' contract (#165 stage 4): the routes of a branch's pages — the branch, a commit of it, a run of its
//! commits, two of its versions compared —, of two refs compared and of the working tree, which anyone opens through
//! the `Frame`; and the branches listed, as a part reads them (`Branches`).

use artoo_core::git::{BranchRef, CommitInfo, Deco, Version, WebRemote};
use artoo_core::route::{Place, Route};
use gpui::{AnyElement, AnyView, App, Window};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// What of the branch open the diff shows: a commit, a run of commits (indexes, newest first), two versions, the
/// working tree, or nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Selection {
    None,
    Commit(usize),
    /// A run of the list's commits as one diff: the newest's index and the oldest's.
    Commits {
        newest: usize,
        oldest: usize,
    },
    Versions {
        from: usize,
        to: usize,
    },
    WorkingTree,
}

/// What showing a route came to (`Branches::take_shown`), for what the tab does after.
pub enum Shows {
    /// Branch `ix` (of `Branches::list`) opened, `read` anew when there is one to read; what follows its read is the
    /// branches' own.
    Branch { ix: usize, read: bool },
    /// Request `number` to open: what it is read from waits for the requests (the tab's for now).
    Request(u64),
    /// Shown: the commit it is, kept among the places opened lately; `follow` when the page on screen follows
    /// what is shown.
    Shown {
        commit: Option<CommitInfo>,
        follow: bool,
    },
    /// Nothing changed.
    Stay,
}

/// What the side panel holds on a route (`Branches::panel_shows`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PanelShows {
    pub versions: bool,
    pub commits: bool,
    /// A comparison's own commits.
    pub compare: bool,
    /// The review's Changes are left out: the main line's Commits tab (#208).
    pub no_changes: bool,
}

/// A page waiting, shown (`Branches::finish_waiting`): the commit it shows, when it shows one.
pub struct Finished {
    pub commit: Option<CommitInfo>,
}

/// What showing a branch read came to (`Branches::show_read`).
pub struct Settled {
    /// The commits shown, in order: the tab keeps them among the places opened lately.
    pub commits: Vec<CommitInfo>,
    /// A page of the branch or of the request on it is shown, which the page on screen follows; not the branch's
    /// own Changes.
    pub follow: bool,
}

/// What the tab hears of the branches' reads (`Branches::on_event`).
#[derive(Clone)]
pub enum Event {
    /// The branch open was read: the tab shows it (`Branches::show_read`).
    Read,
    /// More of its history is listed.
    Older,
    /// ↵ in the commits' search: commit `ix`, the first found, shown.
    Picked(usize),
    /// A read failed: what to say.
    Failed(String),
    /// The working tree changed: what shows it reads it again.
    Working,
    /// The working tree's poll came round, changed or not: what rides on its beat looks (the agents' answers,
    /// pictures come in).
    Beat,
    /// The repository re-read after it changed under the window (`Branches::reload`): what it found.
    Reloaded(Reloaded),
}

/// What a re-read of the repository found.
#[derive(Clone)]
pub enum Reloaded {
    /// No branch is open: the branches are listed anew, nothing else.
    Listed,
    /// The branch open is gone: the checked-out one, or the first, to fall back to.
    Gone {
        refname: String,
        fallback: Option<usize>,
    },
    /// Nothing new on the branch open.
    Same,
    /// Only the reflog moved: a new version of the same history; `seen` versions were listed before.
    Versions { seen: usize },
    /// New commits, held back until the user asks for them.
    Held,
    /// The repository could not be read (mid-rebase, for a moment): the next change tries again.
    Unreadable,
}

/// What showing the commits held back leaves to do with the diff shown (`Branches::apply_pending`).
pub enum Applied {
    /// The selection still holds, at its new index.
    Kept,
    /// The commit shown is gone: the newest is shown instead.
    Newest,
    /// What was shown no longer is: the diff goes.
    Cleared,
}

/// A ref by its name, at its tip: a comparison's or a merge request's side.
pub type NamedTip = (String, git2::Oid);

/// A merge request on the branch open: its base and head, and its number.
pub type RequestSides = (NamedTip, NamedTip, u64);

/// What a merge request is read from (`Branches::request_branch`): its own fields, as its host says them.
pub struct RequestOf<'a> {
    pub number: u64,
    /// The branch it is from, and the one it goes into.
    pub source: &'a str,
    pub target: &'a str,
    /// Its head, as the host has it.
    pub head: &'a str,
    /// Open, not merged nor closed.
    pub open: bool,
    /// The commit it was merged with, once it is.
    pub merged_with: Option<&'a str>,
    /// On GitHub, where a fork's pull request is fetched to `pr/<n>`.
    pub github: bool,
}

/// A card a long hover shows (a commit's, a branch's), made when it shows.
pub type Card = std::rc::Rc<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// What the version comparison shows: the files that changed, or the commits paired up.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VersionTab {
    Files,
    Commits,
}

/// What a request's Changes shows of it (#187, Design A1): its whole diff, what changed since the version you read
/// (`Since v2`: that version against the latest), or one commit at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Range {
    All,
    Since,
    Commits,
    /// Two of its versions compared, as Compare… picked them (Design round 87, D1; GitLab's "Compare v1 and v3").
    Compare,
}

/// The range a request's page shows (`Branches::range`), and the version of it you read — its number — when a push
/// came after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RangeOn {
    pub on: Range,
    pub read: Option<usize>,
    /// The versions compared, by their numbers, while `Compare`.
    pub pair: Option<(usize, usize)>,
    /// How many versions the request has: Compare… is offered from two.
    pub versions: usize,
}

/// Branches' tabs (Design round 89, A2): the working tree, the drafts and the local branches; or each remote's.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BranchTab {
    #[default]
    Local,
    Remote,
}

/// A section of the panel the history's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fold {
    Versions,
    Commits,
}

/// What a click in the branches' views asks: the branches answer their own (a version clicked, the commits'
/// search's chip, a fold, the version comparison's tab, the message), the tab the rest (`TabActs`).
#[derive(Clone)]
pub enum Act {
    /// Version `ix` clicked, with ⌘ (`more`) or not: from the one picked to it, else to the latest.
    Version { ix: usize, more: bool },
    /// Commit `ix` clicked: its diff, the drawer gone.
    Commit(usize),
    /// A right click on commit `ix` at `at`: its menu.
    CommitMenu {
        ix: usize,
        at: gpui::Point<gpui::Pixels>,
    },
    /// The run of commits picked on a Commits page, reviewed as one diff (↵).
    ReviewPicked,
    /// A Commits page's order, clicked at `at`: Newest first or Oldest first (Design round 87, C1).
    CommitsOrder { at: gpui::Point<gpui::Pixels> },
    /// A replaced version's head on a Commits page, by its tip: its commits unfolded or folded (Design round 87, C1).
    UnfoldVersion(git2::Oid),
    /// A commit no longer on the branch (a replaced version's), clicked: its own page.
    ShowCommit(git2::Oid),
    /// A comparison's commit `ix` clicked, with ⇧ (`span`) or not (`Branches::pick_compare`).
    PickCompare { ix: usize, span: bool },
    /// The comparison whole again: the "only" pill's ×.
    WholeCompare,
    /// The working tree's chip: its diff against HEAD.
    WorkingTree,
    /// The search's chip: the commits' search, their section open.
    FindCommits,
    /// A commit's Overview, its Changes link: the commit's Changes tab.
    CommitChanges,
    /// A click in the search's field: it takes the keyboard.
    FindField,
    /// A section of the side panel folded or opened.
    Fold(Fold),
    /// A press in the Commits section: its list takes the keyboard (↑ ↓).
    CommitsZone,
    /// A right click on the branch line at `at`: branch `ix`'s menu.
    BranchMenu {
        ix: usize,
        at: gpui::Point<gpui::Pixels>,
    },
    /// A row of Branches clicked, `clicks` times: picked, or opened.
    PickRow { row: BranchRow, clicks: usize },
    /// A row of Branches opened: the working tree, a draft's form, or the branch.
    OpenRow(BranchRow),
    /// The merged branches deleted from this Mac, together (Design round 96, B2).
    DeleteMerged,
    /// Request draft `ix` discarded (#222).
    DeleteDraft(usize),
    /// A branch's request, by its number.
    ShowRequest(u64),
    /// A branch's request, by its number, ⌘/Ctrl-clicked: its page on the host, in the browser.
    ShowRequestOnWeb(u64),
    /// A right click on a request's number at `at`: the request's menu.
    RequestMenu {
        iid: u64,
        at: gpui::Point<gpui::Pixels>,
    },
    /// A remote's branches folded or open.
    ToggleRemote(String),
    /// The working tree's halves: what is not staged only, or all of it.
    OnlyUnstaged(bool),
    /// What `head` changed against `base`, since their merge base or directly, a request's diff or not.
    Compare {
        base: (String, git2::Oid),
        head: (String, git2::Oid),
        since: bool,
        request: Option<u64>,
    },
    /// A request's range on its Changes: All, Since the version you read, Commits.
    Range(Range),
    /// Compare… on a request's Changes: the menu of its versions' pairs, at `at`.
    CompareMenu { at: gpui::Point<gpui::Pixels> },
    /// Versions `from` and `to` compared: an interdiff's way back to their commits.
    Versions { from: usize, to: usize },
    /// The version comparison's tab: its files, or its commits paired.
    VersionTab(VersionTab),
    /// A commit's message open under its title, or folded.
    Message,
    /// The pill's newer commits listed.
    ShowNew,
    /// Text to the clipboard: a commit's id.
    Copy(String),
    /// A page on the host: a commit's.
    OpenUrl(String),
    /// The working tree opened in the editor (`EditorName`).
    OpenInEditor,
}

/// The tab's answer to what the branches' views ask it (`Act`), in its services: the branches answer their own
/// first.
#[derive(Clone)]
pub struct TabActs(pub Acts);

/// The editor the tab opens the working tree in, by name, as the tab last drew; none while none is installed.
#[derive(Clone, Default)]
pub struct EditorName(pub std::rc::Rc<std::cell::Cell<Option<&'static str>>>);

/// What a branch has that its remote has not (`Branches::unpushed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unpushed {
    pub name: String,
    /// `origin`.
    pub remote: String,
    /// Its commits not pushed; for a branch never pushed, its own.
    pub commits: usize,
    /// The branch was rewritten: how many commits the remote has that it has not, and the remote's tip as last fetched.
    pub over: Option<(usize, git2::Oid)>,
    /// The main line: pushed on, never pushed over.
    pub main: bool,
}

/// What a stash's comparison calls its head side: `Stash 1a2b3c4 · Half of it`, its commit's short id, by which the
/// stash is known again, then its words.
pub fn stash_side(short: &str, words: &str) -> String {
    format!("Stash {short} \u{b7} {words}")
}

/// The stash `side` of a comparison is: its commit's short id and its words.
pub fn stash_of(side: &str) -> Option<(&str, &str)> {
    let (short, words) = side.strip_prefix("Stash ")?.split_once(" \u{b7} ")?;
    let hex = short.len() >= 4 && short.chars().all(|c| c.is_ascii_hexdigit());
    hex.then_some((short, words))
}

/// What a comparison of `base` and `head` is called: both, or a stash by its words.
pub fn compared(base: &str, head: &str) -> String {
    match stash_of(head) {
        Some((_, words)) => format!("Stash \u{b7} {words}"),
        None => format!("{base} \u{2026} {head}"),
    }
}

/// How a view asks an `Act`.
pub type Acts = std::rc::Rc<dyn Fn(Act, &mut App)>;

/// Who hears what the branches' reads come to (`Branches::on_event`).
pub type Hears = std::rc::Rc<dyn Fn(&Event, &mut App)>;

/// The Branches space, by its id (`artoo_shell_api::spaces`): the branches offer it, their pages are in it.
pub const SPACE: &str = "branches";

/// The branches' scope of search everywhere, by its id (`artoo_shell_api::search`): ⌘⇧B opens ⌘K on it.
pub const SEARCH: &str = "branches";

/// The commits' scope of search everywhere (the branch open's, or the request's): ⌘⇧C opens ⌘K on it.
pub const SEARCH_COMMITS: &str = "commits";

/// A comparison's first list (`artoo_shell_api::search::List`), the base picked: ⌥⌘C opens it.
pub const COMPARE: &str = "compare";

/// A comparison's second list, what to compare with the base: the first's pick opens it.
pub const COMPARE_WITH: &str = "compare-with";

/// The commits' search, as one of the tab's inputs.
pub const SEARCH_INPUT: &str = "branches.search";

/// A row of Branches' list: the working tree, or a branch (#72), by its place in `Branches::list`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BranchRow {
    WorkingTree,
    /// A new request's kept draft (#222), by its place in `Branches::draft`.
    Draft(usize),
    Branch(usize),
}

/// The working tree's files as last looked at (`Rc<dyn WorkingFiles>` in the tab's services).
pub trait WorkingFiles {
    /// A fingerprint of which files there are, not of what they hold: Code's tree is read again only when it changes.
    /// None before the first look.
    fn listing(&self, cx: &App) -> Option<u64>;
}

/// What a part reads of the tab's branches (`Rc<dyn Branches>` in its services).
pub trait Branches {
    /// The branches listed, local and remote.
    fn list(&self, cx: &App) -> Arc<Vec<BranchRef>>;

    /// The new requests' kept drafts read again (#222): the form was left, or a request created.
    fn read_drafts(&self, cx: &mut App);

    /// Request draft `ix` of the list's group.
    fn draft(&self, ix: usize, cx: &App) -> Option<artoo_core::request_drafts::Kept>;

    /// What the branch open as `refname` has not pushed yet; none while there is nothing to push, or it is a remote's.
    fn unpushed(&self, refname: &str, cx: &App) -> Option<Unpushed>;

    /// The merged local branches of the list's group, by name.
    fn merged(&self, cx: &App) -> Vec<String>;

    /// How many commits of the branch open are listed.
    fn commit_count(&self, cx: &App) -> usize;

    /// How many files the working tree changes, as its poll last counted them.
    fn working_count(&self, cx: &App) -> usize;

    /// The versions of the branch open, oldest first: each one's number and tip.
    fn versions(&self, cx: &App) -> Vec<(usize, git2::Oid)>;

    /// Its commits as a page of their own, the version each came with on it when `versions`. Asked from a view's
    /// own drawing.
    fn commits_page(&self, versions: bool, cx: &mut App) -> AnyElement;

    /// The side panel of a branch's or a request's page, at `width` (`Pages::side`).
    fn panel(&self, width: f32, cx: &mut App) -> Option<AnyElement>;

    /// A branch's, a comparison's, the working tree's or a request's route on screen (`Pages::show`): what it shows
    /// read, unless it is what is loaded.
    fn show(&self, route: &Route, cx: &mut App);

    /// The route of what the branch open shows now: a request's page while the request open is on it, a
    /// comparison `on_screen` kept while a run of its commits narrows it; `None` while no branch is open.
    fn loaded(&self, on_screen: Option<&Route>, cx: &App) -> Option<Route>;

    /// Whether branch `refname`'s page has Commits and Changes as tabs: it is the one open, off the main line, and
    /// not the one checked out, whose page is the Working tree (#209).
    fn tabbed(&self, refname: &str, cx: &App) -> bool;

    /// The branch whose own page is the Working tree (#209): the one checked out, off the main line, while it is
    /// open. Its refname.
    fn checked_out(&self, cx: &App) -> Option<String>;

    /// Whether branch `refname` is the one open and the main line itself (#208).
    fn main_line(&self, refname: &str, cx: &App) -> bool;

    /// The open branch's facts in one quiet run — `↑2 ↓0` from the main line, where it is pushed —, for a row another
    /// part draws (New merge request's Request · Changes); none for the main line or before they are read.
    fn facts(&self, cx: &App) -> Option<AnyElement>;

    /// The main line's page shows its Changes tab in the side panel, not its Commits (#208).
    fn main_changes(&self, cx: &App) -> bool;
    fn set_main_changes(&self, on: bool, cx: &mut App);

    /// A commit of a branch is on its Overview tab, not its Changes.
    fn commit_overview(&self, cx: &App) -> bool;
    fn set_commit_overview(&self, on: bool, cx: &mut App);

    /// A commit, or a run of them (newest, oldest), came on screen as a page: its Commits page has it picked.
    fn pick_commits(&self, newest: git2::Oid, oldest: Option<git2::Oid>, cx: &mut App);

    /// A request's diff waits for its branch to be read: what is shown does not move the page yet.
    fn settling(&self, cx: &App) -> bool;

    /// Another page came on screen: nothing waits to be shown.
    fn stop_waiting(&self, cx: &mut App);

    /// Esc from `route`'s page back to the list: its row is picked (the working tree's, a branch's).
    fn back_to_list(&self, route: &Route, cx: &mut App);

    /// The page `selection` of the branch open is once shown: a commit, a run or two versions, of the request open
    /// while it is on the branch. None for a selection that is not one of those.
    fn route_of(&self, selection: Selection, cx: &App) -> Option<Route>;

    /// What showing the last route came to, taken once (`Pages::show` said it).
    fn take_shown(&self, cx: &mut App) -> Option<Shows>;

    /// The page waiting shown, once what it asks for is in (a request's commits, a branch's versions); `None`
    /// while it waits, or when none does.
    fn finish_waiting(&self, cx: &mut App) -> Option<Finished>;

    /// A project opened at `root` with its `branches`, the refs' decorations when it is a repository; `fresh`
    /// when it is another than before (the commits' search starts over).
    fn opened(
        &self,
        root: PathBuf,
        branches: Vec<BranchRef>,
        decor: Option<HashMap<git2::Oid, Vec<Deco>>>,
        fresh: bool,
        cx: &mut App,
    );

    /// The branch to open first: the one named `refname`, else the checked-out one, else the first listed.
    fn first_branch(&self, refname: Option<&str>, cx: &App) -> Option<usize>;

    /// Branch `ix` (of `list`) opened at commit `keep`, what the one before showed forgotten; whether it is read
    /// anew.
    fn open_branch(&self, ix: usize, keep: Option<git2::Oid>, cx: &mut App) -> bool;

    /// What the branch open showed forgotten: no branch open.
    fn forget(&self, cx: &mut App);

    /// The diff of the branch open let go; the branch stays open.
    fn clear_diff(&self, cx: &mut App);

    /// Commit `ix` of the branch open shown, `keep` the file to open in it: the commit, when there is one.
    fn show_commit(&self, ix: usize, keep: Option<String>, cx: &mut App) -> Option<CommitInfo>;

    /// A run of its commits as one diff (indexes, newest first); whether it was shown.
    fn show_commits(
        &self,
        newest: usize,
        oldest: usize,
        keep: Option<String>,
        cx: &mut App,
    ) -> bool;

    /// Two of its versions compared; whether they were.
    fn show_versions(&self, from: usize, to: usize, keep: Option<String>, cx: &mut App) -> bool;

    /// The interdiff of one modified commit of the comparison shown; whether it was shown.
    fn show_interdiff(&self, pair: usize, cx: &mut App) -> bool;

    /// The branch read shown (`Event::Read`): its page, the commit asked for, or the request waiting for it.
    fn show_read(&self, cx: &mut App) -> Option<Settled>;

    /// The branch open, by its place in `list`.
    fn branch(&self, cx: &App) -> Option<usize>;

    /// What of the branch open the diff shows.
    fn selection(&self, cx: &App) -> Selection;

    /// Commit `ix` of those listed of the branch open.
    fn commit(&self, ix: usize, cx: &App) -> Option<CommitInfo>;

    /// The listed commit whose id starts with `prefix`.
    fn commit_ix(&self, prefix: &str, cx: &App) -> Option<usize>;

    /// The commits' search given `text`: the list filtered.
    fn search(&self, text: String, cx: &mut App);

    /// `hear` hears what the branches' reads come to, for as long as the tab lives.
    fn on_event(&self, hear: Hears, cx: &mut App);

    /// The repository changed under the window: the branches and the branch open read again in the background;
    /// what it found is said (`Event::Reloaded`).
    fn reload(&self, cx: &mut App);

    /// What was found on the branch open no longer applies (another one is open, or it is read anew), nor does a
    /// re-read under way.
    fn forget_news(&self, cx: &mut App);

    /// The commits held back shown, the selection kept where it still holds; with how many versions were listed
    /// before. `None` when nothing was held back.
    fn apply_pending(&self, cx: &mut App) -> Option<(Applied, usize)>;

    /// The branches a search lists, with their place in `list` (a request's fetched head is none of them).
    fn listed(&self, cx: &App) -> Vec<(usize, BranchRef)>;

    /// Branches' rows in the order the list shows them, `filter` typed.
    fn rows(&self, filter: &str, cx: &App) -> Vec<BranchRow>;

    /// The row picked in the list, else the one it picks when nothing is.
    fn picked_row(&self, cx: &App) -> Option<BranchRow>;

    /// `row` picked in the list (none: nothing); the working tree's files read when it is its row.
    fn pick_row(&self, row: Option<BranchRow>, cx: &mut App);

    /// The list's tab, Local or Remote (Design round 89, A2), and how many branches each holds.
    fn tab(&self, cx: &App) -> (BranchTab, usize, usize);

    /// Tab `tab` shown; the row picked goes, as the other tab's rows do.
    fn set_tab(&self, tab: BranchTab, cx: &mut App);

    /// A remote's branches folded or open in the list.
    fn toggle_remote(&self, remote: String, cx: &mut App);

    /// When each branch's tip was made and how far it is from the main line, read for the list's rows.
    fn read_facts(&self, cx: &mut App);

    /// The working tree's files read again when they changed since the last read.
    fn read_tree(&self, cx: &mut App);

    /// The commits' search opened (it is typed in the branches' own input).
    fn open_find(&self, cx: &mut App);

    /// The commits' search closed.
    fn close_find(&self, cx: &mut App);

    /// Something is typed in the commits' search.
    fn searching(&self, cx: &App) -> bool;

    /// The commits filtered again by what the search says.
    fn refilter(&self, cx: &mut App);

    /// The paths of every commit listed read, for the search's `path:`.
    fn index_paths(&self, cx: &mut App);

    /// The working tree looked at while the project is open (`plain` a folder without git, where only the beat
    /// runs; `shown` whether the tab is on screen).
    fn start_working_poll(
        &self,
        plain: bool,
        shown: std::rc::Rc<std::cell::Cell<bool>>,
        cx: &mut App,
    );

    /// The working tree shown against `HEAD`, `keep` the file to stay on (a reload finds a file partly staged at
    /// its place, #22).
    fn show_working_tree(&self, keep: Option<String>, cx: &mut App);

    /// The working tree's halves: what is not staged only, or all of it.
    fn set_only_unstaged(&self, on: bool, cx: &mut App);

    /// Commit `id`'s place in the list.
    fn commit_of(&self, id: git2::Oid, cx: &App) -> Option<usize>;

    /// The first `limit` commits of the list that `keep` keeps, newest first.
    fn commits_where(
        &self,
        keep: &dyn Fn(&CommitInfo) -> bool,
        limit: usize,
        cx: &App,
    ) -> Vec<CommitInfo>;

    /// Version `ix` of the request open (oldest first), and its latest.
    fn version(&self, ix: usize, cx: &App) -> Option<Version>;
    fn latest_version(&self, cx: &App) -> Option<Version>;

    /// Whether the host has commit `sha` — a remote branch or a request it fetched has it —, so it has a link; and
    /// its first parent, none for one that starts the history.
    fn pushed(&self, sha: git2::Oid, cx: &App) -> bool;
    fn parent(&self, sha: git2::Oid, cx: &App) -> Option<git2::Oid>;

    /// The version comparison shows the files that changed (not its commits paired).
    fn show_version_files(&self, cx: &mut App);

    /// What the request open shows of itself on `route`, its page, one under its Changes or a commit under its
    /// Commits: the range, and the version you read (#187). None on any other page, or while it is not loaded.
    fn range(&self, route: Option<&Route>, cx: &App) -> Option<RangeOn>;

    /// What range `range` of the request open shows: `Since` the version you read against the latest, `Commits` its
    /// first commit after that version, else its first. None for `All` (its page) and where there is nothing to show.
    fn range_pick(&self, range: Range, cx: &App) -> Option<Selection>;

    /// The files of the request open that are as they were at the version you read, when the diff shown is what
    /// changed since it: dimmed among its Changes.
    fn still(&self, cx: &App) -> Option<Vec<artoo_core::git::FileStat>>;

    /// The request open opened anew: the version of it you read is taken now and kept while it stays open, so
    /// reading what changed since does not take its `Since` away (#187).
    fn keep_read(&self, cx: &mut App);

    /// The Commits section folded; the commit's message open over its diff; newer commits or versions waiting
    /// to be shown; a branch being read.
    fn commits_folded(&self, cx: &App) -> bool;
    /// The Commits section folded (`folded`) or opened, as the user leaves it: a comparison's tabs (Design round 89).
    fn set_commits_folded(&self, folded: bool, cx: &mut App);
    /// The comparison's page shows its Changes tab in the side panel, not its Commits, kept as the user leaves it; the
    /// tab turned over.
    fn compare_changes(&self, cx: &App) -> bool;
    fn set_compare_changes(&self, on: bool, cx: &mut App);
    /// How many commits the comparison shown holds, once read.
    fn compare_count(&self, cx: &App) -> Option<usize>;
    fn message_open(&self, cx: &App) -> bool;
    fn has_news(&self, cx: &App) -> bool;
    fn reading(&self, cx: &App) -> bool;

    /// The search's text goes, its list left as it is (another field took the keyboard).
    fn drop_find(&self, cx: &mut App);

    /// ↑ ↓ in the commit list: what the selection moves to (a commit, the working tree above the first), if it
    /// moves.
    fn step_row(&self, down: bool, cx: &App) -> Option<Selection>;

    /// ↑ ↓ in a Commits page: another commit picked, nothing opened; ↵ opens what is picked, a commit or a run.
    fn step_pick(&self, down: bool, cx: &mut App);
    /// ⇧↑ ⇧↓ in a Commits page: the run picked grows or shrinks by one at its moving end, as a list's rows are picked
    /// (`artoo_ui_kit::picks`); ⌘A: every commit, one run.
    fn extend_pick(&self, down: bool, cx: &mut App);
    fn pick_all(&self, cx: &mut App);
    /// A Commits page's order: the oldest first, or the newest (Design round 87, C1).
    fn oldest_first(&self, cx: &App) -> bool;
    fn set_oldest_first(&self, on: bool, cx: &mut App);
    fn picked(&self, cx: &App) -> Option<Selection>;

    /// What the side panel holds on `route`, a request being written there or not (`creating`).
    fn panel_shows(&self, route: Option<&Route>, creating: bool, cx: &App) -> PanelShows;

    /// A diff arrived: the branch page learns how many files it has, when it is the page's own. The branch
    /// page's count.
    fn count_files(&self, cx: &mut App);
    fn branch_files(&self, cx: &App) -> Option<usize>;

    /// Commit `id`'s card (`web` its page on the host), branch `ix`'s (`request` the one riding on it).
    fn commit_card(&self, id: git2::Oid, web: Option<&WebRemote>, cx: &App) -> Option<Card>;
    fn branch_card(&self, ix: usize, request: Option<(u64, String)>, cx: &App) -> Option<Card>;

    /// What `head` changed against `base`, since their merge base or directly, a request's diff or not.
    fn compare(
        &self,
        base: NamedTip,
        head: NamedTip,
        since: bool,
        request: Option<u64>,
        cx: &mut App,
    );

    /// The comparison `route` is, its commits read; a run of them narrowing its diff.
    fn compare_listed(&self, route: Option<&Route>, cx: &App) -> bool;
    fn compare_narrowed(&self, route: Option<&Route>, cx: &App) -> bool;

    /// The commits of the comparison `route` is read, unless they are these already (esc back from a pick); none
    /// picked. Any other route has none.
    fn read_compare(&self, route: Option<&Route>, cx: &mut App);

    /// A click on a comparison's commit `ix`: its diff alone; with ⇧ (`span`) the run from the one clicked last
    /// to it; `keep` the file to stay on. Whether it is shown.
    fn pick_compare(&self, ix: usize, span: bool, keep: Option<String>, cx: &mut App) -> bool;

    /// The run picked shown under the comparison's own page. Whether a run is picked.
    fn show_compare_pick(&self, keep: Option<String>, cx: &mut App) -> bool;

    /// ↑ ↓ in the commits of the comparison `route` is: the one above or below the run picked, shown. Whether it
    /// moved.
    fn step_compare(
        &self,
        route: Option<&Route>,
        down: bool,
        keep: Option<String>,
        cx: &mut App,
    ) -> bool;
    /// ⇧↑ ⇧↓ there: the run picked grows or shrinks by one from where it began, shown; ⌘A: all of them, shown. Whether
    /// it changed.
    fn extend_compare(
        &self,
        route: Option<&Route>,
        down: bool,
        keep: Option<String>,
        cx: &mut App,
    ) -> bool;
    fn pick_all_compare(&self, route: Option<&Route>, keep: Option<String>, cx: &mut App) -> bool;

    /// The title of `route`'s comparison narrowed to one of its commits: the commit's subject.
    fn compare_title(&self, route: &Route, cx: &App) -> Option<String>;

    /// The merge request waiting for its branch to be read, and the one whose diff is open.
    fn request_sides(&self, cx: &App) -> (Option<RequestSides>, Option<RequestSides>);
    fn set_pending_request(&self, sides: Option<RequestSides>, cx: &mut App);
    fn set_open_request(&self, sides: Option<RequestSides>, cx: &mut App);

    /// The branch request `of` is read from, and its sides when they are not the branches' own.
    fn request_branch(&self, of: &RequestOf, cx: &App) -> Option<(usize, Option<RequestSides>)>;

    /// The branches read again (a fetch): the branch open stays open where it still is.
    fn set_list(&self, branches: Vec<BranchRef>, cx: &mut App);

    /// The open request's Commits read again from `base` to `head`; a commit or a run picked in it stays picked.
    fn show_request_commits(&self, base: &NamedTip, head: &NamedTip, cx: &mut App);

    /// The host's versions of the open request in the timeline, when there is more than one.
    fn show_request_versions(&self, versions: Option<&(u64, Vec<Version>)>, cx: &mut App);

    /// `hear` is told whenever the branches change, to draw again.
    fn on_change(&self, hear: std::rc::Rc<dyn Fn(&mut App)>, cx: &mut App);

    /// What the diff the review shows is of, in a few words (its title on `route`, a comparison narrowed to one
    /// commit that commit's subject).
    fn diff_title(&self, route: Option<&Route>, cx: &App) -> Option<String>;
}

/// A branch, by its refname.
#[derive(Serialize, Deserialize)]
pub struct BranchRoute {
    pub refname: String,
}

impl Place for BranchRoute {
    const KIND: &'static str = "branches.branch";
}

/// A commit of a branch.
#[derive(Serialize, Deserialize)]
pub struct BranchCommitRoute {
    pub refname: String,
    pub commit: String,
}

impl Place for BranchCommitRoute {
    const KIND: &'static str = "branches.commit";
}

/// A run of a branch's commits, newest and oldest.
#[derive(Serialize, Deserialize)]
pub struct BranchCommitsRoute {
    pub refname: String,
    pub newest: String,
    pub oldest: String,
}

impl Place for BranchCommitsRoute {
    const KIND: &'static str = "branches.commits";
}

/// Two versions of a branch compared.
#[derive(Serialize, Deserialize)]
pub struct VersionsRoute {
    pub refname: String,
    pub from: usize,
    pub to: usize,
}

impl Place for VersionsRoute {
    const KIND: &'static str = "branches.versions";
}

/// What is not committed.
#[derive(Serialize, Deserialize)]
pub struct WorkingTreeRoute {}

impl Place for WorkingTreeRoute {
    const KIND: &'static str = "branches.working-tree";
}

/// Two refs compared, each with the commit it was at; since their merge base or directly.
#[derive(Serialize, Deserialize)]
pub struct CompareRoute {
    pub base: String,
    pub base_commit: String,
    pub head: String,
    pub head_commit: String,
    pub since: bool,
}

impl Place for CompareRoute {
    const KIND: &'static str = "branches.compare";
}
