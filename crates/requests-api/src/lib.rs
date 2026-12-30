//! Merge requests' contract (#165 stage 4): the routes of a request's pages — the request, a commit of it, a run of
//! its commits, two of its versions compared —, which anyone opens through the `Frame`; and what other features ask
//! of the requests read (`Requests`, a tab's service).

use artoo_core::git::{BranchRef, DiffLine, Version, WebRemote};
pub use artoo_core::mr::HostSides;
use artoo_core::mr::{Approvals, Draft, Edits, Merge, Mr, MrState, Thread};
use artoo_core::route::Place;
use artoo_ui_kit::complete::Choice;
use artoo_ui_kit::discussion::Card;
use artoo_ui_kit::markdown::Selecting;
use artoo_ui_kit::motion::Marks;
use artoo_ui_kit::thread::Writing;
use gpui::{AnyElement, App, Div, KeyDownEvent, Pixels, Point, Stateful};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// Which requests the list shows: All · To review · Mine in Merge requests' bar (#70, #72).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Scope {
    #[default]
    All,
    /// The token's user is asked to review.
    ReviewMe,
    /// The token's user wrote it.
    Mine,
}

/// Where a reason it cannot merge is fixed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Nothing to go to: someone has to act (another approval).
    Nowhere,
    /// The request's discussions, on its Overview.
    Discussions,
    /// A page on the host: the pipeline, the request itself.
    Page(String),
    /// A comment begun with these usernames: the reviewers still to answer.
    Remind(Vec<String>),
}

/// One thing in the way: what, the words, where it is fixed; the few words Merge names it by when it is the only
/// one, `needs 1 approval`, `lint failed`, `conflicts` (#188).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub what: &'static str,
    pub detail: String,
    pub fix: Fix,
    pub short: String,
}

/// Where merging stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    /// Set to merge when the pipeline succeeds.
    Auto,
    InTheWay(Vec<Block>),
    /// The host is still working it out.
    Checking,
    /// Behind its target by this many commits, and the host can rebase it (GitLab).
    Rebase(u32),
    /// The pipeline runs: merging can be set for when it succeeds.
    Running,
    Ready,
}

/// What Merge's card is drawn with that the tab knows.
pub struct CardLook {
    /// The commits of the request's branch.
    pub commits: usize,
    /// The host is GitHub.
    pub github: bool,
    /// The message has the keyboard.
    pub active: bool,
    /// The corner its menu hangs from: Merge ▾'s right edge, under it, in from the window's right and top.
    pub at: Option<(f32, f32)>,
}

/// What a key in ☺+ asks (`Requests::reaction_key`).
pub enum GridKey {
    /// ↵: react with the one picked (none when nothing matches), and close.
    React(Option<String>),
    /// Esc.
    Close,
}

/// A change sent to a request's host (#139), as data: the requests show it at once, faded, and make the host's call.
pub enum Change {
    /// A reply in discussion `thread`.
    Reply {
        thread: String,
        body: String,
    },
    /// A reply in discussion `thread` kept pending, sent with the review (#200).
    ReplyDraft {
        thread: String,
        body: String,
    },
    /// Pending comment `id` written again before the review is sent (#200).
    EditDraft {
        id: u64,
        body: String,
    },
    /// A comment on the request.
    Comment {
        body: String,
    },
    /// A comment on the request kept pending, sent with the review (#241); GitHub keeps none.
    CommentDraft {
        body: String,
    },
    /// A comment on a line of the diff at `head` (`range` its first and last line when it spans several), or a
    /// pending one (`draft`).
    OnLine {
        head: String,
        path: String,
        old_path: String,
        new_line: Option<u32>,
        old_line: Option<u32>,
        range: Option<(DiffLine, DiffLine)>,
        body: String,
        draft: bool,
    },
    /// Note `note` of discussion `thread` written again, or deleted.
    Edit {
        thread: String,
        note: u64,
        body: String,
    },
    Delete {
        thread: String,
        note: u64,
    },
    Resolve {
        thread: String,
        resolved: bool,
    },
    /// One's approval given (on `head`), or taken back.
    Approve {
        head: String,
    },
    Unapprove,
    /// A pending comment deleted, or sent alone.
    DropDraft(u64),
    PublishDraft(u64),
    /// Comment `0`, which the host did not take, sent again as it is.
    Again(u64),
}

/// What follows a change sent once its host answered: `Ok`, taken; `Err(Some(why))`, refused; `Err(None)`, refused
/// and said already (Submit review's card back).
pub type Answered = Box<dyn FnOnce(Result<(), Option<String>>, &mut App)>;

/// Where the open request's discussions and pending comments went when what shows of it was made again: by their
/// place before, their place now (`None`: gone).
#[derive(Default)]
pub struct Moved {
    pub threads: Vec<Option<usize>>,
    pub drafts: Vec<Option<usize>>,
}

/// Which notifications the Inbox lists (#197): what happened, and whose — none, every one.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct InboxFilter {
    pub why: Option<artoo_core::notice::Why>,
    /// A source's id (`requests`, `agents`, a plugin's).
    pub source: Option<&'static str>,
}

/// A row of the Inbox: a notice from the host, or a note of yours an agent answered (#116), by its comment's id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InboxRow {
    Notice(usize),
    Agent(u64),
    /// A part's (a plugin's, #196), by its key's id (`artoo_shell_api::notices::row_id`).
    Part(u64),
}

/// Your notes an agent answered that wait for you (#116).
pub type Answers<'a> = &'a [artoo_core::notice::Answer];

/// How a row of the Inbox looks.
pub struct RowLook {
    /// Not read yet: bold, its dot blue.
    pub fresh: bool,
    /// Selected.
    pub on: bool,
    /// One of several picked: in the accent (Design round 95).
    pub picked: bool,
    /// The list has 260 px (#79): when, and the start of what was written.
    pub wide: bool,
}

/// What a click in the Inbox asks the tab.
pub enum InboxEvent {
    /// Comment `note` on request `iid`, which the host did not take, sent again, or let go.
    SendAgain {
        iid: u64,
        note: u64,
    },
    DropUnsent {
        iid: u64,
        note: u64,
    },
    /// A filter chosen: its first row is selected.
    Filter(InboxFilter),
    /// Every row again: the filters and the text in Filter cleared.
    ShowAll,
    /// Notice `0`'s row clicked: selected, or opened where the tab is narrow (#80).
    Pick(usize),
    /// Notice `0`'s request opened.
    Open(usize),
    /// Done with notice `0`.
    Done(usize),
    /// A part's row clicked: selected, or opened where the tab is narrow.
    PickPart(u64),
    /// A row clicked with shift or ⌘ (Ctrl elsewhere): picked along with others as a list's rows are, nothing opened.
    PickMore(InboxRow, artoo_ui_kit::picks::Click),
    /// A part's row opened.
    OpenPart(u64),
    /// Done with a part's row, at its source too (E).
    DonePart(u64),
    /// The composer under the notice selected.
    Reply,
    /// Discussion `id` of request `iid` resolved, or opened again.
    Resolve {
        iid: u64,
        id: String,
        resolved: bool,
    },
    /// Request `iid`'s menu, at the pointer.
    Menu {
        iid: u64,
        at: Point<Pixels>,
    },
    /// Request `iid` ⌘/Ctrl-clicked: its page on the host, in the browser.
    OnWeb(u64),
    /// Request `iid` opened from Done (a notice no longer listed).
    OpenRequest(u64),
    /// Every row read: the list's first row, `2 unread · Read all` (Design round 73 A1).
    ReadAll,
    /// Done with every row picked.
    DonePicked,
    /// The rows picked read, still listed.
    ReadPicked,
    /// The host asked again, after it did not answer.
    Retry,
    /// Snooze's menu for the row selected, or those picked, at `0` (Design round 73 B1: its clock in the pane's head, H).
    Snooze(gpui::Point<gpui::Pixels>),
    /// The ⋯ in the pane's head, at `0`: the row selected's menu (Design's "More: Unsubscribe, Mark unread").
    More(gpui::Point<gpui::Pixels>),
    /// The file's name over a notice's discussion clicked: its line in the request's diff.
    OpenPlace,
    /// Note `note` of the notice selected's discussion right-clicked: its menu (Reply, its link and words copied, it
    /// on the host).
    NoteMenu {
        /// The notice's key.
        key: String,
        note: u64,
        at: gpui::Point<gpui::Pixels>,
    },
}

/// How the tab answers the Inbox's clicks.
pub type OnInbox = Rc<dyn Fn(InboxEvent, &mut App)>;

/// What the Inbox asks of the tab (`Rc<dyn InboxHost>` in its services).
pub trait InboxHost {
    /// The row of the answer to note `id`.
    fn answer_row(&self, id: u64, look: RowLook, cx: &App) -> AnyElement;

    /// The answer to note `id` previewed, its pane's head (short where it is `tight`) and its body; `None` once it is
    /// gone.
    fn answer_preview(&self, id: u64, tight: bool, cx: &App) -> Option<(AnyElement, AnyElement)>;

    /// The composer, while it writes a reply to the notice selected.
    fn writing(&self, cx: &App) -> Option<Writing>;

    /// Selecting in comments.
    fn selecting(&self, cx: &App) -> Option<Selecting>;

    /// Comments drawn as markdown.
    fn rich(&self, cx: &App) -> bool;

    /// The tab narrow: no preview beside the list, and a click opens a notice (#80).
    fn narrow(&self, cx: &App) -> bool;

    /// A click in the Inbox.
    fn act(&self, event: InboxEvent, cx: &mut App);
}

/// What a notice is answered with: its request, its discussion (none: a comment on the request), and its path and
/// line when the discussion is on code.
pub type ReplyTo = (u64, Option<String>, Option<(String, u32)>);

/// A notice just done in the Inbox, for the toast that says so: `undo` puts its row back. The source hears of it
/// once `undo` is dropped unused, so whoever holds it says how long it can be taken back.
pub struct Dismissed {
    /// What it was about: `!398 Refund rounding`.
    pub about: String,
    pub undo: Rc<dyn Fn(&mut App)>,
}

/// A notification new since the last read, said to the system (#26) and as a toast (#198): its key, its request and
/// the request's title, what happened.
pub struct News {
    pub key: String,
    pub iid: u64,
    pub title: String,
    /// What happened, whole (#197): `Ember Lind mentioned you`, `Pipeline failed`.
    pub says: String,
    /// Its kind of notice (#196): whether it goes to the system, and as a toast.
    pub kind: &'static str,
}

/// What the requests tell the tab after a read of their own (`reading`).
pub enum Event {
    /// The open list was read, or could not be.
    Listed,
    /// Requests gone from the open list were read.
    Left,
    /// Request `iid`, opened, was read (`read`), or could not be.
    Opened { iid: u64, read: bool },
    /// The open request `iid`'s discussions, pending comments and approvals were read again: what
    /// shows is made again on them.
    Read(u64),
    /// Request `iid`'s versions were read: its diff follows them.
    Versions(u64),
    /// The lines of the outdated discussions were followed to the latest version.
    Histories,
    /// The reactions on the open request's notes were read.
    Awards,
    /// The host merged request `iid`, or set it to merge when the pipeline succeeds (`merge`).
    Merged { iid: u64, merge: Merge },
    /// GitLab finished rebasing request `iid` (#244): its commits and versions are read again.
    Rebased(u64),
    /// The host created request `iid` from branch `source`.
    Created { iid: u64, source: String },
    /// The kept drafts of new requests changed (#222): Branches' group reads them again.
    Drafts,
    /// A key on the New merge request form asks the tab: create, or the pair's diff.
    Create(CreateKey),
    /// A call to the host was refused, and why.
    Failed(String),
    /// The notifications were read: those new since the last read, to say to the system (#26).
    Noticed(Vec<News>),
}

/// GitLab's two rebases (#245): the words of each, and whether the pipeline runs again, as Rebase's button, its ▾,
/// `⋯` and ⌘K say it.
pub fn rebase_way(skip_ci: bool) -> (&'static str, &'static str) {
    match skip_ci {
        true => ("Rebase without pipeline", "The pipeline does not run again"),
        false => ("Rebase", "The pipeline runs again"),
    }
}

/// A reviewer of a request and where they stand, as the head and its `+N` menu say it (#256).
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewerSeen {
    pub name: String,
    /// Their username, when the host named it and it differs from the name.
    pub login: Option<String>,
    /// `approved`, `requested changes`, `reviewing`.
    pub said: &'static str,
    pub icon: &'static str,
}

/// A suggested change in a discussion on request `iid` (Design round 70 D1): the lines `from..=to` of `path` as the
/// request's version has them (`was`), and the lines it would put in. Committed on `branch`, checked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub iid: u64,
    pub branch: String,
    pub thread: String,
    pub path: String,
    pub from: u32,
    pub to: u32,
    pub was: Vec<String>,
    pub lines: Vec<String>,
}

/// A fact of a request picked from a list of the project's (`Act::PickFact`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickOf {
    Reviewers,
    Labels,
    Milestone,
}

/// What a view of the requests asks the tab (`Acts`).
pub enum Act {
    /// `a`: approve the request open, or take one's approval back.
    ToggleApproval,
    /// Where a reason in the way of a merge is fixed.
    GoFix(Fix),
    /// The card before a merge goes.
    OpenMerge,
    /// The files that conflict with the target, listed or not (Design round 96, W2).
    ShowConflicts(bool),
    /// These files opened in the editor.
    OpenFiles(Vec<String>),
    /// Asks an agent to resolve the conflicts in these files.
    ConflictsToAgent(Vec<String>),
    /// The place a job's log names: its line in the changes on screen, else the file in Code.
    LogLine {
        path: String,
        line: u32,
    },
    /// A failed job's log sent to an agent: the job, and the log's end.
    LogToAgent {
        job: String,
        log: String,
    },
    /// The open discussions sent to an agent together (Design round 96, W3).
    DiscussionsToAgent,
    /// Asks the person with this username to review again (Design round 96, W4).
    AskAgain(String),
    /// The host puts the request's commits on top of its target; without a pipeline when `true` (#245).
    Rebase(bool),
    /// Rebase's ▾: GitLab's two ways, at a window position (#245).
    RebaseWays(gpui::Point<gpui::Pixels>),
    /// Merging when the pipeline succeeds is cancelled.
    CancelAutoMerge,
    /// Your reaction `name` on note `note`, added or taken back.
    React {
        note: u64,
        name: String,
    },
    /// ☺+ opened on note `note`.
    OpenGrid(u64),
    /// ☺+ closed, when it is open on note `note`.
    CloseGrid(u64),
    /// A note for your agent on discussion `thread` (#50 G).
    ThreadNote(usize),
    /// A reply to discussion `thread` with `login` already mentioned.
    ReplyMentioning {
        thread: usize,
        login: String,
    },
    /// Outdated discussion `ix`'s version compared with the latest.
    CompareSince(usize),
    /// A note of what became of a discussion's line folded, or opened again: `0` names it (the thread's id and the
    /// version), the requests' own.
    FoldHistory(String),
    /// Discussion `ix` shown where it is: Changes at its line with it open, or the version it was written on when
    /// its line is not in the diff shown (#242).
    ShowThread(usize),
    /// Overview's card of discussion or pending comment `0` folded, or opened again (#241).
    FoldCard(String),
    /// + on the description's paragraph `0`, counted from 1: a note on it for the agent (#241).
    ParagraphNote(u32),
    /// The open request's title edited where it stands, or its description in place (Design round 46).
    EditTitle,
    EditDescription,
    /// Suggested changes committed as one on their request's branch: Apply on one, or the batch (Design round 70 D1).
    ApplySuggestions(Vec<Suggestion>),
    /// Your draft marked as ready, from the bar's button in Merge's place (Design round 69 B3).
    MarkReady,
    /// Its state chip's ▾ at a point: Mark as ready, or as a draft.
    StateMenu(Point<Pixels>),
    /// The pencil by one of Overview's facts at a point: its list, to pick from.
    PickFact(PickOf, Point<Pixels>),
    /// The branch it merges into picked anew, from a list under the chip.
    ChangeTarget(gpui::Bounds<Pixels>),
    /// The head's `+N` at a point: every reviewer with where they stand (#256).
    ReviewersMenu {
        at: Point<Pixels>,
        reviewers: Vec<ReviewerSeen>,
    },
    /// The diff shows line `line` of file `path` (`old`: the removed side).
    JumpToLine {
        path: String,
        line: u32,
        old: bool,
    },
    /// Submit review's card, on Approve when `approve` (the done card's, #188).
    OpenSubmit {
        approve: bool,
    },
    /// Pending comment `id` published alone (#138).
    SendNow(u64),
    /// Note `note` of discussion `thread` right-clicked in the Discussions window: its menu (`ThreadEvent::Menu`'s).
    NoteMenu {
        thread: usize,
        note: u64,
        at: gpui::Point<gpui::Pixels>,
    },
    /// Note `note` of discussion `thread`, yours, deleted from its card in the Discussions window: asked first.
    DeleteNote {
        thread: usize,
        note: u64,
    },
    /// Pending comment `id`'s right click in the Discussions window: Send now, Delete (#199).
    PendingMenu {
        id: u64,
        at: gpui::Point<gpui::Pixels>,
    },
    /// A reply to discussion `thread` begun — a general one's in the Discussions window (#199).
    Reply(usize),
    /// A reply to discussion `thread` begun on Overview, written under its card there (#255).
    OverviewReply(usize),
    /// Discussion `thread` resolved, or opened again.
    ToggleResolved(usize),
    /// A general discussion opened in the list: the keys (`x`, `r`) act on it.
    PickThread(usize),
    /// A comment on the request as a whole begun, in the Discussions window (#199).
    CommentOnRequest,
    /// A right click on request `iid`'s line: its link and its number (#162).
    RequestContext {
        iid: u64,
        at: gpui::Point<gpui::Pixels>,
    },
    /// Submit review's card sends the review.
    RunSubmit,
    /// The New merge request form creates the request, or opens the one there is.
    CreateGo,
    /// Templates ▾ chose template `ix` for the description.
    UseTemplate(usize),
    /// From's list chose a branch.
    PickSource(String),
    /// Into's list chose a branch.
    PickTarget(String),
    /// Merge's card sends the merge.
    RunMerge,
    /// Merge was refused for a push after the version on the page: the card goes, the new one
    /// comes.
    ShowNewVersion,
    /// Request `iid`'s row picked in the list, by a click.
    PickRequest(u64),
    /// Request `iid` opened, at note `note` (a discussion waiting for you) when there is one.
    OpenRequest {
        iid: u64,
        note: Option<u64>,
    },
    /// The list's group folded or unfolded.
    ToggleGroup(Group),
    /// The merged or closed page that could not be read, read again.
    RetryPast,
    /// Every request listed again: the scope All, the filter cleared.
    ShowAll,
    /// Every state listed, the open, the merged and the closed (the empty list's way out, Design round 69 A2).
    EveryState,
    /// The New merge request form, for the branch checked out.
    NewRequest,
    /// The open list read again.
    Relist,
    /// Settings, at the requests' token.
    RenewToken,
    /// Back to your branch from the request open.
    LeaveRequest,
    /// The outdated discussion's stepper: its stops `a` → `b` compared, at its line.
    SinceStep {
        a: usize,
        b: usize,
    },
    /// The outdated discussion's comparison left for all the request's changes.
    SinceAll,
    /// ↓ (`down`) or ↑ in the Discussions window: the next or the previous discussion, shown in the diff.
    StepThread {
        down: bool,
    },
}

/// How the tab answers what the requests' views ask.
pub type Acts = std::rc::Rc<dyn Fn(Act, &mut gpui::App)>;

/// An agent's draft for the branch (#152): what the form starts from.
pub struct Drafted {
    pub agent: String,
    pub target: String,
    pub title: String,
    pub description: String,
    pub labels: Vec<String>,
    pub reviewers: Vec<String>,
}

/// The pair a request would merge, Into then From, each a branch's name and tip: the tab shows
/// its diff, under Changes and as the files on the left.
pub type Pair = ((String, git2::Oid), (String, git2::Oid));

/// What a key on the form asks of the tab.
#[derive(Clone)]
pub enum CreateKey {
    /// ⌘↵: create the request, or open the one there is.
    Create,
    /// Another branch was picked: the pair's diff.
    Compare(Pair),
}

/// The New merge request form's field among the tab's inputs.
pub const INPUT: &str = "requests.create";

/// The list's groups, in their order (#189, as the design's `requests.html` names them): by what you have done on a
/// request and what is new on it; or by its author, or one list without bands (`GroupBy`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Group {
    /// Your turn, and you have not reviewed it.
    You,
    /// Your turn again: pushed or answered since you last wrote.
    Updated,
    /// You reviewed it, and nothing since waits on you.
    Reviewed,
    /// Someone else's: you were not asked and wrote nothing.
    Others,
    /// Yours.
    Yours,
    /// Grouped by author: theirs.
    Author(String),
    /// Not grouped: one list, no band.
    All,
    /// The merged by the day they were merged: today's, this week's, the ones before.
    Today,
    ThisWeek,
    Older,
}

/// How the list groups its requests (`Display ▾`, #189).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GroupBy {
    #[default]
    Turn,
    Author,
    None,
}

/// How the list orders the requests in a group (`Display ▾`, #189).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SortBy {
    /// The latest activity first.
    #[default]
    Updated,
    /// The one waiting longest first.
    Oldest,
    /// The largest first.
    Size,
}

/// How the merged or the closed are grouped (Design round 87, A1: Group: Day): by the day they were merged — the
/// closed by their last update —, by author, or one list.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PastGroupBy {
    #[default]
    Day,
    Author,
    None,
}

/// How the merged or the closed are ordered (Sort: Merged): the last merged — the closed, the last closed — first, or
/// the last updated first.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PastSortBy {
    #[default]
    Done,
    Updated,
}

/// What a discussion is drawn with that the tab knows.
pub struct ThreadLook<'a> {
    /// How far its frame sits from the left: under its line's code.
    pub indent: f32,
    pub open: bool,
    /// It has the keyboard: `r` `x` `o` `e` act on it.
    pub focused: bool,
    /// A request is open to post to.
    pub target: bool,
    /// The newest version, for the history of an outdated line.
    pub latest: Option<usize>,
    pub selecting: Selecting,
    /// Comments drawn as markdown.
    pub rich: bool,
    /// What relative links are relative to.
    pub link_base: Option<&'a str>,
    /// A narrow diff: buttons are their icons.
    pub tight: bool,
    /// The note being edited and its box, in its place.
    pub editing: Option<(u64, AnyElement)>,
    /// A reply being written to it: the box, where Reply… was.
    pub replying: Option<Option<Writing>>,
    /// A comment is being written somewhere: no note is edited meanwhile.
    pub composing: bool,
    /// One's own last note in it: `e` edits it.
    pub mine: Option<u64>,
    /// The note under the pointer: its reaction bar shows.
    pub hovered: Option<u64>,
    /// The note whose Delete asks "Delete on GitLab?".
    pub confirm: Option<u64>,
    pub github: bool,
    /// The tab's motion: reaction pills grow and fade.
    pub marks: &'a Marks,
    /// A person's card on a long hover over their avatar, by their name and login.
    pub card: &'a dyn Fn(&str, &str) -> Card,
    /// Its notes folding (#56, 10; #110): by key, motion and whether open; `None` once shut.
    pub fold: &'a dyn Fn(String, &str, bool, AnyElement) -> Option<AnyElement>,
    /// It was folded or opened a moment ago: its notes are drawn on their way.
    pub moving: bool,
    /// A line of the diff shown, on its new side, by its file's path: what a suggested change in it replaces.
    pub line_text: &'a dyn Fn(&str, u32) -> Option<String>,
}

/// A click on a discussion.
#[derive(Clone, Copy)]
pub enum ThreadEvent {
    /// One's own note `0`, which the host did not take, sent again.
    Again(u64),
    /// Folded (`false`) or opened from its bar.
    Fold(bool),
    /// Clicked: it takes the keyboard.
    Pick,
    /// The pointer came on note `note` (`true`) or left it.
    Hover {
        note: u64,
        on: bool,
    },
    Reply,
    /// Resolved, or opened again.
    Resolve,
    /// One's own note `0` edited.
    Edit(u64),
    /// Delete on note `0`: it asks first.
    AskDelete(u64),
    /// Deleted on the host, asked.
    Delete(u64),
    /// Cancel on the question.
    KeepNote,
    /// Note `note` right-clicked: Reply, its link and words copied, the host, Edit and Delete for one's own, Resolve.
    Menu {
        note: u64,
        at: gpui::Point<gpui::Pixels>,
    },
}

/// Comment `note` on request page `page`: GitLab's `#note_<id>`; GitHub's `#discussion_r<id>` for one on a line of
/// code (`on_code`), else `#issuecomment-<id>`.
pub fn comment_link(page: &str, note: u64, github: bool, on_code: bool) -> String {
    match (github, on_code) {
        (false, _) => format!("{page}#note_{note}"),
        (true, true) => format!("{page}#discussion_r{note}"),
        (true, false) => format!("{page}#issuecomment-{note}"),
    }
}

/// What answers a discussion's clicks.
pub type OnThread = Rc<dyn Fn(ThreadEvent, &mut App)>;

/// What a pending comment is drawn with that the tab knows.
pub struct DraftLook<'a> {
    pub indent: f32,
    /// It has the keyboard.
    pub focused: bool,
    pub selecting: Selecting,
    pub rich: bool,
    pub link_base: Option<&'a str>,
    pub tight: bool,
    /// The host publishes one pending comment alone (GitLab); GitHub only with its review (#138).
    pub one: bool,
    /// The agent that wrote it, when one did (#150).
    pub agent: Option<&'a str>,
    pub me: &'a str,
    /// Being written again: the editor, in place of its text (#200).
    pub edit: Option<AnyElement>,
}

/// A click on a pending comment.
#[derive(Clone, Copy)]
pub enum DraftEvent {
    /// Send this now: published alone.
    Send,
    ToggleRich,
    Delete,
    /// Written again before the review is sent (#200).
    Edit,
    /// Not taken by the host: sent again.
    Again,
}

/// What answers a pending comment's clicks.
pub type OnDraft = Rc<dyn Fn(DraftEvent, &mut App)>;

/// The Merge requests space, by its id (`artoo_shell_api::spaces`): the requests offer it, their pages are in it.
pub const SPACE: &str = "requests";

/// The requests' source of notices (#196): shown under the repository's host's name (`GitLab`), in the Inbox (#197)
/// and on a toast (#198).
pub const NOTICES: &str = "requests";

/// The Inbox space, by its id: the requests offer it with their notifications, its page is theirs.
pub const INBOX: &str = "inbox";

/// Merge requests' scope of search everywhere, by its id (`artoo_shell_api::search`): ⌘⇧R opens ⌘K on it.
pub const SEARCH: &str = "requests";

/// The Discussions tool window's id: the layout keeps it open by it, the View menu and ⇧⌘D name it.
pub const DISCUSSIONS: &str = "discussions";

/// The Pipelines tool window's id (#257).
pub const PIPELINES: &str = "pipelines";

/// What the Pipelines window asks of the tab (`Rc<dyn RunsHost>` in its services): the branch whose runs it lists —
/// a request's source branch on a request's page, the branch on a branch's —; none on another page.
pub trait RunsHost {
    fn branch(&self, cx: &App) -> Option<String>;
}

/// What the Discussions window asks of the tab (`Rc<dyn DiscussionsHost>` in its services).
pub trait DiscussionsHost {
    /// Whether the request's diff is on screen, as the tab began to draw: its icon asks while the tab draws, when
    /// the tab cannot be read.
    fn showing(&self, cx: &App) -> bool;
    /// What it is drawn with: whether the request's diff is on screen, and what the tab knows of its comments.
    fn listing(&self, cx: &App) -> Listing;
    /// The composer while it writes in the window — a reply to a general discussion, or a comment on the request —,
    /// and the discussion it answers (none: the request) (#199).
    fn composer(&self, cx: &App) -> Option<(Option<usize>, Writing)>;
}

/// What the Discussions window is drawn with that the tab knows.
pub struct Listing {
    /// The request's diff is on screen: its discussions are listed, else none.
    pub showing: bool,
    /// Comments are drawn rich: a line of one is without its markdown.
    pub rich: bool,
    /// The host is GitHub: a pending comment is not sent alone (#138).
    pub github: bool,
    /// The agent that wrote a pending comment, by its id (#150).
    pub agents: HashMap<u64, String>,
    /// The discussion the diff is at, by its place among the request's: its card is lit.
    pub at: Option<usize>,
    /// Where a comment's links start from.
    pub base: Option<String>,
}

/// What the card is drawn with that the tab knows.
pub struct SubmitLook {
    /// The summary has the keyboard.
    pub active: bool,
    /// Comments are drawn rich: a pending one's line is without its markdown.
    pub rich: bool,
    /// The host is GitHub: a pending comment is not sent alone (#138).
    pub github: bool,
    /// The agent that wrote a pending comment, by its id (#150).
    pub agents: HashMap<u64, String>,
}

/// A comparison opened from an outdated discussion: the versions that changed its line, to step
/// through (#46 C, its stepper v3 → v5 → v7).
#[derive(Clone, Debug)]
pub struct Since {
    pub iid: u64,
    /// The discussion it was opened from.
    pub thread: String,
    pub path: String,
    /// Version numbers, oldest first, with where the line is in each (`None`: gone).
    pub stops: Vec<(usize, Option<u32>)>,
}

/// What Merge requests' own page asks of the tab (`Rc<dyn RootHost>` in its services).
pub trait RootHost {
    /// The panel that connects the project's host, in the list's place while it has no token.
    fn connect(&self, cx: &mut App) -> AnyElement;

    /// A row folding with its group (#110): by its key, its group's motion and whether it is open; `None` once it
    /// is shut.
    fn fold(
        &self,
        key: String,
        moving: &str,
        open: bool,
        row: AnyElement,
        cx: &App,
    ) -> Option<AnyElement>;

    /// Comments drawn as markdown.
    fn rich(&self, cx: &App) -> bool;

    /// The tab narrow: no preview beside the list, and a click opens a request (#80).
    fn narrow(&self, cx: &App) -> bool;
}

/// Who hears what the requests' reads come to (`Requests::on_event`).
pub type Hears = Rc<dyn Fn(&Event, &mut App)>;

/// How the tab answers the requests' acts besides their own: offered in the services before their parts are made.
#[derive(Clone)]
pub struct TabActs(pub Acts);

/// What of an open request can be edited, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editable {
    pub title: String,
    pub description: String,
    pub draft: bool,
    /// The host lets you: an open request of yours, or one you may write to.
    pub can: bool,
    /// Who is asked to review, by username and name.
    pub reviewers: Vec<(String, String)>,
    pub labels: Vec<artoo_core::mr::Label>,
    /// Its milestone's title.
    pub milestone: Option<String>,
    /// The branch it merges into.
    pub target: String,
}

/// The kind of place a note for an agent on a request's description is on (`artoo_agents_api::places`, #241).
pub const DESCRIPTION_PLACE: &str = "requests.description";

/// The composers Overview has on request `0`, written by the tab (#241).
#[derive(Clone)]
pub struct OverviewComposers(pub Composers);

/// Overview's composers on a request, as the tab draws them now.
pub type Composers = Rc<dyn Fn(u64, &App) -> OverviewComposer>;

/// The composer at the end of Overview's discussions, the note on a paragraph of the description while one is
/// written (its number, from 1), and what the tab draws while the request is edited: the title's field, the
/// description's editor or an agent's proposed text in its place, the proposal's bar over it.
#[derive(Default)]
pub struct OverviewComposer {
    pub title: Option<AnyElement>,
    pub description: Option<AnyElement>,
    pub proposal: Option<AnyElement>,
    pub end: Option<AnyElement>,
    pub paragraph: Option<(u32, AnyElement)>,
    /// The reply being written to discussion `0` (by its place among the request's), under its card (#255).
    pub reply: Option<(usize, Writing)>,
}

/// What other features ask of a tab's merge requests, from its services (`Rc<dyn Requests>`).
pub trait Requests {
    /// The request on branch `branch` (a local or remote one by its name, a request's own ref by its number): its
    /// number and title.
    fn of_branch(&self, branch: &BranchRef, cx: &App) -> Option<(u64, String)>;

    /// The merged requests read, by their source branch: its head when it was merged, the request's number.
    /// `read_merged` (Branches opened): yours and the newest of everyone's are read, at most every few minutes.
    fn merged_sources(&self, cx: &App) -> Rc<std::collections::HashMap<String, (String, u64)>>;
    fn read_merged(&self, cx: &mut App);

    /// The request open, by its number: the one whose branch is read.
    fn current(&self, cx: &App) -> Option<u64>;

    /// Your reading of the open requests read again from the review's marks when they or the list moved, so the
    /// list groups a request read whole at its head under Reviewed (#251). Cheap when nothing moved.
    fn sync_reviews(&self, cx: &mut App);

    /// The list is being read.
    fn listing(&self, cx: &App) -> bool;

    /// A project without a token: connecting is offered instead of the list.
    fn connectable(&self, cx: &App) -> bool;

    /// Of `numbers`, those the list read lacks (merged, closed, gone); none while the list failed.
    fn unlisted(&self, numbers: &[u64], cx: &App) -> Vec<u64>;

    /// Esc from request `number`'s page back to the list: its row is picked and brought into view.
    fn back_to_list(&self, number: u64, cx: &mut App);

    /// The versions the host keeps of the request open (its number with them), once read.
    fn versions(&self, cx: &App) -> Option<(u64, Vec<Version>)>;

    /// Request `number` wherever it was read: the open list, the merged or closed, those that left the list.
    fn find(&self, number: u64, cx: &App) -> Option<Mr>;

    /// The open list.
    fn list(&self, cx: &App) -> Vec<Mr>;

    /// The host has a token: the requests are read.
    fn available(&self, cx: &App) -> bool;

    /// The token's username: one's own notes are the ones it wrote.
    fn login(&self, cx: &App) -> Option<String>;

    /// The project's members, (username, name).
    fn members(&self, cx: &App) -> Vec<(String, String)>;

    /// Who approved the request open, and where you stand.
    fn approvals(&self, cx: &App) -> Option<Approvals>;

    /// The request open's discussions, discussion `ix`, and your pending comments on it.
    fn threads(&self, cx: &App) -> Vec<Thread>;
    fn thread(&self, ix: usize, cx: &App) -> Option<Thread>;
    fn drafts(&self, cx: &App) -> Vec<Draft>;

    /// Where pending comment `ix` is: its own place, or for a reply its discussion's — (path, new line, old line).
    fn draft_place(&self, ix: usize, cx: &App) -> Option<(String, Option<u32>, Option<u32>)>;

    /// The discussions on lines of file `path`: (index, old side, line).
    fn threads_in(&self, path: &str, cx: &App) -> Vec<(usize, bool, u32)>;

    /// What a long hover on request `number`'s title says.
    fn request_tip(&self, number: u64, cx: &App) -> Option<String>;

    /// The host's id of request `number`'s version at `head` (a link to two of them compared names the newer by it).
    fn version_id(&self, number: u64, head: git2::Oid, cx: &App) -> Option<u64>;

    /// Request `number` was read alone already (gone from the list, a link's): one try each.
    fn tried(&self, number: u64, cx: &App) -> bool;

    /// How many of the open list `scope` lists.
    fn count_in(&self, scope: Scope, cx: &App) -> usize;

    /// ☺+ is open; Merge's card is open.
    fn grid_open(&self, cx: &App) -> bool;
    fn merge_card_open(&self, cx: &App) -> bool;

    /// The list completing the token before `caret` in `text`, unless it was closed with esc at `closed`.
    fn completion(
        &self,
        text: &str,
        caret: usize,
        closed: Option<usize>,
        cx: &App,
    ) -> Option<(usize, Vec<Choice>)>;

    /// The files of request `number`'s whole diff when it was last loaded (its Changes tab's count); a diff of a
    /// request arrived.
    fn files(&self, number: u64, cx: &App) -> Option<usize>;
    fn set_files(&self, files: Option<(u64, usize)>, cx: &mut App);

    /// The row picked in the list.
    fn picked_row(&self, cx: &App) -> Option<u64>;

    /// The request open's approval chip and Merge's control, on its bar; `compact` in a narrow window.
    fn approval_chip(&self, compact: bool, cx: &mut App) -> Option<AnyElement>;
    fn merge_control(&self, github: bool, cx: &mut App) -> Option<AnyElement>;

    /// The repository open and its remote's web address: what the requests read and ask their host.
    fn set_repository(&self, root: Option<PathBuf>, web: Option<WebRemote>, cx: &mut App);

    /// The list: nothing read (a repository without a remote); whether a token is there, connecting is offered or
    /// a token is being read; cleared (no token); read.
    fn reset(&self, cx: &mut App);
    fn set_token(&self, available: bool, connectable: bool, loading: bool, cx: &mut App);
    fn clear_list(&self, cx: &mut App);
    fn read_list(&self, cx: &mut App);

    /// What the list's freshness slot says (#round 41): from the kept copy, a read in flight, the last error, what waits.
    fn slot(&self, cx: &App) -> artoo_ui_kit::fresh::Slot;
    /// Changes a read brought are held, not shown (a new, a moved, a gone request): `1 new ↑`. How many wait.
    fn held(&self, cx: &App) -> usize;
    /// Shows what is held (a click on the slot's count, `⌘R`, leaving the list); false when nothing waited.
    fn apply_held(&self, cx: &mut App) -> bool;
    /// The freshness slot and the hairline for the open list's head (round 41); none while the merged or closed show.
    fn fresh_slot(&self, cx: &App) -> Option<AnyElement>;
    fn fresh_hairline(&self, cx: &App) -> Option<AnyElement>;
    /// The Inbox's freshness slot, for its head (round 41); none with no host to read. `retry` reads again.
    fn inbox_slot(&self, retry: Rc<dyn Fn(&mut App)>, cx: &App) -> Option<AnyElement>;
    /// The hairline under that head while a read takes long.
    fn inbox_hairline(&self, cx: &App) -> Option<AnyElement>;
    /// What is new is known: the notices were read or kept, or there is no host to read.
    fn inbox_counted(&self, cx: &App) -> bool;
    /// The notices' first read is under way with nothing to show.
    fn inbox_first_reading(&self, cx: &App) -> bool;
    /// The Inbox came on screen or was left. While on screen a new notice waits behind `1 new ↑`; leaving lands it.
    fn watch_inbox(&self, on: bool, cx: &mut App);
    /// Shows the notices that wait (`⌘R`).
    fn apply_inbox_held(&self, cx: &mut App);
    /// A snapshot's state of the Inbox (`ARTOO_SNAPSHOT_FRESH`), as if the host had answered so.
    fn force_inbox_fresh(&self, state: &str, cx: &mut App);
    /// The first read is under way and its content not shown: the tabs' counts are tints.
    fn first_reading(&self, cx: &App) -> bool;
    /// The open list has been read, or kept from before: its counts are known.
    fn answered(&self, cx: &App) -> bool;
    /// The open request page's freshness slot, for its head (round 41).
    fn page_slot(&self, cx: &App) -> Option<AnyElement>;
    /// The hairline under that head while a read or the merge takes long.
    fn page_hairline(&self, cx: &App) -> Option<AnyElement>;
    /// Nothing of the open page is read yet: its tabs' counts are tints.
    fn page_first_reading(&self, cx: &App) -> bool;
    /// The open request was merged, here or elsewhere, while its page was open.
    fn merged_on_page(&self, cx: &App) -> bool;
    /// A snapshot's state of the open page (`ARTOO_SNAPSHOT_FRESH`).
    fn force_page_fresh(&self, state: &str, cx: &mut App);
    /// A snapshot's state of the open list (`ARTOO_SNAPSHOT_FRESH`), as if the host had answered so.
    fn force_fresh(&self, state: &str, cx: &mut App);

    /// The list shows the merged or the closed requests, or the open ones again (#114); the scope it shows.
    fn set_view(&self, state: MrState, cx: &mut App);
    /// `All states`: the open, the merged and the closed in one list, until a state is picked again.
    fn every_state(&self, cx: &App) -> bool;
    fn set_every_state(&self, cx: &mut App);
    /// How many requests of `state` the scope shown has, as far as it is known: the open list's, or what the host
    /// said of a merged or closed list read.
    fn state_count(&self, state: MrState, cx: &App) -> Option<usize>;
    fn scope(&self, cx: &App) -> Scope;

    /// The next page of `scope`'s merged or closed requests; the page that could not be read, again; what became
    /// of requests `numbers`, gone from the open list or a link's.
    fn load_past_page(&self, scope: Scope, cx: &mut App);
    fn retry_past_page(&self, cx: &mut App);
    fn read_left(&self, numbers: Vec<u64>, cx: &mut App);

    /// The open request's discussions, pending comments and approvals read again; request `number` read as the
    /// one opened; its versions read (what its host compares it from forgotten first).
    fn reload_threads(&self, cx: &mut App);
    fn read_open(&self, number: u64, cx: &mut App);
    fn load_versions(&self, number: u64, cx: &mut App);

    /// The lines of the discussions written on an earlier version followed to the latest; the reactions on the
    /// open request's notes read; your reaction `name` on note `note` added or taken back.
    fn compute_histories(&self, cx: &mut App);
    fn load_awards(&self, cx: &mut App);
    fn toggle_reaction(&self, note: u64, name: &str, cx: &mut App);

    /// The request picked in the list: its pipeline and approvals, and for a merged one whether its branch is gone.
    fn read_preview(&self, request: &Mr, cx: &mut App);

    /// Where merging the open request stands, read again; the merge sent; the host's rebase; the merge when the
    /// pipeline succeeds cancelled.
    fn reload_merge(&self, cx: &mut App);
    fn run_merge(&self, cx: &mut App);
    fn rebase(&self, skip_ci: bool, cx: &mut App);
    /// The open project rebased without a pipeline last (#245): the way Rebase's button takes.
    fn rebase_skips_ci(&self, cx: &App) -> bool;
    fn cancel_auto_merge(&self, cx: &mut App);

    /// The host merged request `number` (`merge` what was sent), or set it to merge when the pipeline succeeds:
    /// what a toast says of it, the open one's merge state following.
    fn merged(&self, number: u64, merge: &Merge, github: bool, cx: &mut App) -> Option<String>;

    /// Merge's card: opened (`when` the pipeline succeeds), its keys (whether one merges), gone with the merge's
    /// state (a push came after the version on the page).
    fn open_merge_card(&self, when: bool, github: bool, cx: &mut App) -> bool;
    fn merge_key(&self, event: &KeyDownEvent, cx: &mut App) -> bool;
    fn drop_merge(&self, cx: &mut App);

    /// The New merge request form sends its request; the number of the one created, or of the one there is.
    fn submit_create(&self, cx: &mut App) -> Option<u64>;

    /// Where merging the open request stands; its pipeline's page.
    fn merge_stand(&self, cx: &App) -> Option<Stand>;
    fn pipeline_url(&self, cx: &App) -> Option<String>;

    /// Merge's card, while it is open.
    fn merge_card(&self, look: CardLook, cx: &mut App) -> Option<AnyElement>;

    /// ☺+ opened on note `note`, closed; the note it is open on; a key in it (`github` the host's emoji).
    /// The data of a note's place on request `number` (`DESCRIPTION_PLACE`): paragraph `k` of its description,
    /// from 1, or with 0 the request.
    fn description_place(&self, number: u64, k: u32, cx: &App) -> Option<String>;
    /// Overview goes to its end, where a new discussion is written.
    fn overview_end(&self, cx: &App);
    /// Whether the request on screen is being merged: what else its bar does waits.
    fn merges_now(&self, cx: &App) -> bool;
    /// Whether the request on screen is your own draft: nothing of a review stands in its bar.
    fn your_draft(&self, cx: &App) -> bool;
    /// Saves `edits` to request `number` on its host, what shows of it changed once it is taken; `done` told
    /// either way. False without a host.
    fn edit(&self, number: u64, edits: Edits, done: Answered, cx: &mut App) -> bool;
    /// Request `number`'s title, description, whether it is a draft, and whether the host lets you edit it; none
    /// while it is not the one open and read.
    fn editable(&self, number: u64, cx: &App) -> Option<Editable>;
    fn open_grid(&self, note: u64, cx: &mut App);
    fn close_grid(&self, cx: &mut App);
    fn grid_note(&self, cx: &App) -> Option<u64>;
    fn reaction_key(&self, event: &KeyDownEvent, github: bool, cx: &mut App) -> Option<GridKey>;

    /// `change` sent on request `number`: it shows at once, faded, the request's notices read again on their next
    /// look; `answered` follows the host's answer. `false`: there is no host.
    fn send(&self, number: u64, change: Change, answered: Answered, cx: &mut App) -> bool;
    /// What Submit review's card submits, sent (`answered` as `send`'s); `false` when nothing went (the card says
    /// why).
    fn submit(&self, answered: Answered, cx: &mut App) -> bool;
    /// What shows of request `number` made again with the changes waiting on it, `me` the name they show by:
    /// where the discussions and pending comments went, when it is the one open.
    fn show_waiting(&self, number: u64, me: &str, cx: &mut App) -> Option<Moved>;
    /// The changes the request open and the Inbox both hold now are let go.
    fn settle_waiting(&self, cx: &mut App);
    /// An id given to what is not on the host yet: a note or a pending comment, a discussion.
    fn is_temp(&self, id: u64) -> bool;
    fn is_temp_thread(&self, id: &str) -> bool;
    /// Whether comment `id` is one the host did not take: written again, sent again or let go where it is.
    fn is_unsent(&self, id: u64, cx: &App) -> bool;

    /// The Inbox's notifications read again in the background, and every few minutes after (`me` the name the
    /// changes waiting show by); what is new is told as an event. `refresh_notices` (the Inbox opened): the
    /// to-dos alone read again, everything when no read came in yet.
    fn read_notices(&self, me: &str, cx: &mut App);
    fn refresh_notices(&self, me: &str, cx: &mut App);
    /// Notice `ix` opened, read from now on: its request and its note.
    fn open_notice(&self, ix: usize, cx: &mut App) -> Option<(u64, Option<u64>)>;
    /// `e`: done with notice `ix`, gone at once; once nothing can undo it, a to-do is marked done on the host
    /// (refused, it comes back and the tab hears why), a comment read from now on.
    fn dismiss_notice(&self, ix: usize, cx: &mut App) -> Option<Dismissed>;
    /// `e` on a plugin's row keyed `key` (what happened `says`, what about `about`): kept done for the whole app, so
    /// no list shows it again whatever its plugin reads next, and the Inbox's Done lists it (#263). `undo` lists it
    /// again.
    fn dismiss_part(
        &self,
        key: String,
        says: String,
        about: String,
        cx: &mut App,
    ) -> Option<Dismissed>;
    /// `h`: row `row` (with the agents' `answers`) snoozed until `until`, Unix seconds — in no list until then, and
    /// listed again unread (Design round 73 B1). What it was about, and its Undo.
    fn snooze_row(
        &self,
        row: InboxRow,
        answers: Answers,
        until: i64,
        cx: &mut App,
    ) -> Option<Dismissed>;
    /// Rows `rows` (with the agents' `answers`) read, still listed.
    fn read_rows(&self, rows: &[InboxRow], answers: Answers, cx: &mut App);
    /// The times Snooze offers, by their words: later today, tomorrow, next week (`snoozed::choices`).
    fn snooze_choices(&self) -> Vec<(&'static str, i64)>;
    /// Everything listed read, and `others` (the agents' answers' keys) with it; key `key` read.
    fn read_all_notices(&self, others: Vec<String>, cx: &mut App);
    fn mark_read(&self, key: String, cx: &mut App);
    /// `key` not read again: bold, counted (Mark unread in the ⋯ of a row's pane).
    fn mark_unread(&self, key: String, cx: &mut App);
    /// Notice `ix`'s key; the comment it is about on the host — its request's page at it, `…/412#note_9981` —, none for
    /// a notice of no comment.
    fn notice_key(&self, ix: usize, cx: &App) -> Option<String>;
    fn notice_link(&self, ix: usize, cx: &App) -> Option<String>;
    /// Notice `ix` in one line: who did what, on which request, and what they wrote.
    fn notice_says(&self, ix: usize, cx: &App) -> Option<String>;
    /// Note `note` of notice `ix`'s discussion: its words, and its link on the host.
    fn notice_note(&self, ix: usize, note: u64, cx: &App) -> Option<(String, Option<String>)>;
    /// The notice keyed `key`, by its place; the request of notice `ix`; the request of the notice selected.
    fn notice_by_key(&self, key: &str, cx: &App) -> Option<usize>;
    fn notice_request(&self, ix: usize, cx: &App) -> Option<u64>;
    fn selected_notice(&self, cx: &App) -> Option<u64>;
    /// Request `number` has notices not read.
    fn unread_of(&self, number: u64, cx: &App) -> bool;
    /// The Inbox's count: notices not read, and the agents' `answers` not looked at.
    fn unread_with(&self, answers: Answers, cx: &App) -> usize;
    /// The discussions of request `number` waiting for its author, as the notifications read them.
    fn waiting_threads(&self, number: u64, cx: &App) -> Vec<Thread>;

    /// What the Inbox lists under its filters and the text in Filter (`query`), new first, then newest first, with
    /// the agents' `answers`; the row selected; the row after it or before it (j k).
    fn inbox_rows(&self, answers: Answers, query: &str, cx: &App) -> Vec<InboxRow>;
    fn inbox_current(&self, answers: Answers, cx: &App) -> Option<InboxRow>;
    fn inbox_step(&self, answers: Answers, query: &str, down: bool, cx: &App) -> Option<InboxRow>;
    /// Row `row` selected (none: the first notice).
    fn inbox_pick(&self, row: Option<InboxRow>, cx: &mut App);
    /// The rows picked with shift, ⌘ or ⌘A (`artoo_ui_kit::picks`): lit, E marks them all done; none while one row
    /// is only selected.
    fn inbox_picks(&self, cx: &App) -> artoo_ui_kit::picks::Picks<InboxRow>;
    fn set_inbox_picks(&self, picks: artoo_ui_kit::picks::Picks<InboxRow>, cx: &mut App);
    /// The code the selected notice's discussion is on, read once, in the background.
    fn read_excerpt(&self, cx: &mut App);
    fn set_inbox_filter(&self, filter: InboxFilter, cx: &mut App);
    fn inbox_filter(&self, cx: &App) -> InboxFilter;
    /// The row of the notice, answer or part whose own key is `key`.
    fn inbox_row_of(&self, key: &str, answers: Answers, cx: &App) -> Option<InboxRow>;
    /// The Inbox's filters, in its page bar: what happened, and `Source ▾` (#197); `compact` in a narrow window,
    /// what happened as one menu.
    fn inbox_filters(&self, on: OnInbox, compact: bool, cx: &App) -> AnyElement;
    /// Filter and Display, the Inbox's actions at its head's right end (Design round 73 A1).
    fn inbox_tools(&self, cx: &App) -> Option<AnyElement>;
    /// What the notice selected is answered with: its request, its discussion (none: a comment on the request)
    /// and where that is on the code; none for a review request or a to-do.
    fn inbox_reply_to(&self, cx: &App) -> Option<ReplyTo>;
    /// What the Inbox's composer writes to: a request, and its discussion.
    fn inbox_reply(&self, cx: &App) -> Option<(u64, Option<String>)>;
    fn set_inbox_reply(&self, reply: Option<(u64, Option<String>)>, cx: &mut App);

    /// The request open set to `number`, riding on the branch open: what was kept of another goes, it counts as
    /// opened, and the walk to the next to review starts from its group.
    fn follow(&self, number: Option<u64>, cx: &mut App);
    /// Its discussions are being read.
    fn reading(&self, cx: &App) -> bool;
    /// Request `number`'s head, or what its host compares it from, to be fetched: `true` the first time only.
    fn fetch_head_once(&self, number: u64, cx: &mut App) -> bool;
    fn fetch_sides_once(&self, number: u64, cx: &mut App) -> bool;
    /// The base and head request `number`'s host compares it from, once read.
    fn host_sides(&self, number: u64, cx: &App) -> Option<HostSides>;
    /// The requests the scope and `filter` let through, in the order the list shows them; the next to review below
    /// the open one, passing those whose every file is reviewed at their head (`done`); the group of request `m`.
    fn shown(&self, filter: &str, cx: &App) -> Vec<Mr>;
    /// Whether a request read here comes from branch `name`: open, merged, closed or just left the list. A branch gone
    /// then went with its request, which says so itself.
    fn comes_from(&self, name: &str, cx: &App) -> bool;
    fn next_request(&self, filter: &str, done: &dyn Fn(&Mr) -> bool, cx: &App) -> Option<Mr>;
    fn group_of(&self, m: &Mr, cx: &App) -> Group;
    /// The state the list shows (Open ▾); the scope (All · To review · Mine) set; how many of scope `scope` the
    /// list's `filter` leaves, as its chip says it ("12", "20+").
    fn view(&self, cx: &App) -> MrState;
    fn set_scope(&self, scope: Scope, cx: &mut App);
    fn scope_count(&self, scope: Scope, filter: &str, cx: &App) -> String;
    /// The list's group `group` folded or unfolded: the key its motion goes by.
    fn toggle_group(&self, group: Group, cx: &mut App) -> String;
    /// The row picked in the list (by a click, ↑ ↓); it scrolled into sight; a group folded (unless `filtering`);
    /// request `number` opened before; the list's folds and opened requests read for project `key`.
    fn pick_row(&self, number: Option<u64>, cx: &mut App);
    fn reveal_row(&self, cx: &mut App);
    fn folds(&self, group: &Group, filtering: bool, cx: &App) -> bool;
    /// How the list groups and orders its rows (`Display ▾`); either changed, and kept.
    fn display(&self, cx: &App) -> (GroupBy, SortBy);
    fn set_display(&self, group: Option<GroupBy>, sort: Option<SortBy>, cx: &mut App);
    /// How the merged and the closed are grouped and ordered (Group: Day, Sort: Merged); either changed, and kept.
    fn past_display(&self, cx: &App) -> (PastGroupBy, PastSortBy);
    fn set_past_display(&self, group: Option<PastGroupBy>, sort: Option<PastSortBy>, cx: &mut App);
    fn row_opened(&self, number: u64, cx: &App) -> bool;
    fn load_rows(&self, key: &str, cx: &mut App);

    /// Discussion `ix` of the request open, as `look` says, and pending comment `ix`.
    fn render_thread(&self, ix: usize, look: ThreadLook, on: OnThread, cx: &App) -> AnyElement;
    fn render_draft(&self, ix: usize, look: DraftLook, on: OnDraft, cx: &App) -> AnyElement;
    /// The pending comments on lines of file `path`: (index, old side, line); the discussion pending comment `ix`
    /// replies to.
    fn drafts_in(&self, path: &str, cx: &App) -> Vec<(usize, bool, u32)>;
    fn draft_thread(&self, ix: usize, cx: &App) -> Option<usize>;
    /// Submit review's card opened (`false` with no request open) — on Approve when `approve` (#188) —, closed;
    /// whether it is open; a key on it (`true`: ⌘↵ submits); its body and foot, for the tool window.
    fn open_submit(&self, approve: bool, cx: &mut App) -> bool;
    fn close_submit(&self, cx: &mut App);
    fn submitting(&self, cx: &App) -> bool;
    fn submit_key(&self, event: &KeyDownEvent, cx: &mut App) -> bool;
    fn submit_card(&self, look: SubmitLook, cx: &mut App) -> Option<(Stateful<Div>, Div)>;

    /// New merge request's form opened on `branch` (from an agent's draft for it): the pair it would merge.
    fn open_create(
        &self,
        branch: &BranchRef,
        drafted: Option<Drafted>,
        cx: &mut App,
    ) -> Option<Pair>;
    /// Templates ▾ chose `ix`; a list over the form opened (a snapshot's way in).
    fn use_template(&self, ix: usize, cx: &mut App);
    fn open_create_menu(&self, name: &str, cx: &mut App);
    /// The form is open.
    fn creating(&self, cx: &App) -> bool;
    /// What the page bar says of the form while it is open: how many commits it merges and its Create.
    fn create_bar(&self, cx: &App) -> Option<CreateBar>;
    /// The form is closed, what was written dropped.
    fn close_create(&self, cx: &mut App);
    /// The form steps aside for Changes, what was written kept: a file of the pair was picked on the left.
    fn show_create_changes(&self, cx: &mut App);
    /// The page's Request · Changes tabs (Design round 71): the form (`false`) or the pair's changes, what was
    /// written kept.
    fn set_create_changes(&self, changes: bool, cx: &mut App);
    /// From's (`source`) or Into's list chose `name`: the pair; ↑ ↓ on the list open (`true`: taken).
    fn pick_branch(&self, name: String, source: bool, cx: &mut App) -> Option<Pair>;
    fn step_branch_list(&self, down: bool, cx: &mut App) -> bool;

    /// Compare with the new version for discussion `ix`, `latest` the newest: the stepper set, its last stop; the
    /// stepper as it is; left (the request it was on); the line of discussion `thread` changed since it was written.
    fn start_since(&self, ix: usize, latest: usize, cx: &mut App) -> Option<usize>;
    fn since(&self, cx: &App) -> Option<Since>;
    fn leave_since(&self, cx: &mut App) -> Option<u64>;
    fn line_changed(&self, thread: &str, cx: &App) -> bool;

    /// `hear` hears what the requests' reads come to, and is told whenever they change (to draw again), for as long
    /// as the tab lives.
    fn on_event(&self, hear: Hears, cx: &mut App);
    fn on_change(&self, hear: Rc<dyn Fn(&mut App)>, cx: &mut App);
}

/// A merge request, by its number.
#[derive(Serialize, Deserialize)]
pub struct RequestRoute {
    pub number: u64,
}

impl Place for RequestRoute {
    const KIND: &'static str = "requests.request";
}

/// A commit of a merge request.
#[derive(Serialize, Deserialize)]
pub struct RequestCommitRoute {
    pub number: u64,
    pub commit: String,
}

impl Place for RequestCommitRoute {
    const KIND: &'static str = "requests.commit";
}

/// A run of a merge request's commits, newest and oldest.
#[derive(Serialize, Deserialize)]
pub struct RequestCommitsRoute {
    pub number: u64,
    pub newest: String,
    pub oldest: String,
}

impl Place for RequestCommitsRoute {
    const KIND: &'static str = "requests.commits";
}

/// Two versions of a merge request compared.
#[derive(Serialize, Deserialize)]
pub struct RequestVersionsRoute {
    pub number: u64,
    pub from: usize,
    pub to: usize,
}

impl Place for RequestVersionsRoute {
    const KIND: &'static str = "requests.versions";
}

/// What the page bar holds while a new merge request is being written (`Requests::create_bar`).
pub struct CreateBar {
    /// The commits of the pair.
    pub commits: usize,
    /// Create's word: `Create`, `Creating…`, `Open !12`, `Create · Nothing to merge`.
    pub go: String,
    /// Nothing to merge, or the request is there already: Create is not a primary button.
    pub nothing: bool,
    /// The pair has a request already: the page offers it, the bar no Create.
    pub exists: bool,
    /// Create cannot be pressed now.
    pub blocked: bool,
    /// The form steps aside for the pair's changes: the bar's Changes tab is lit.
    pub changes: bool,
    /// The branch it merges from, the path's crumb before New merge request.
    pub source: String,
}
