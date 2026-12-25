//! Creating a merge request from a branch (Design #47 E, `docs/specs/new-request.md`, flow 08): the
//! request is written in place of the diff while the branch's commits and changes stay on the left.
//! From → Into, the target picked from the branch list; the description starts from the project's
//! template on the target, else the project's template setting, else a single commit's body, and
//! Templates ▾ offers the others; whether the pair merges cleanly is worked out in memory; the
//! likely reviewers — the code owners of the changed files, then who reviewed your last requests — stand a click away
//! (Design round 71, A1), and Reviewers searches the project's members for more (#190);
//! with nothing to merge, Create says so and cannot be pressed; labels and a milestone are picked from the
//! project's lists; Request | Changes (⌃⇥) shows the diff and keeps the draft. ⌘K's Create merge request… opens
//! this form, the one way in (#190: the quick way is gone). The one outward
//! action besides posting comments; it never pushes, so a branch only on this Mac is told to be
//! pushed first. The form keeps its fields' caret itself, and its field is one of the requests' inputs (`input`);
//! the tab opens it on a branch, gives it the keyboard, shows the pair's diff (`Event::Create`) and hears the
//! request was created (`Event::Created`).

use crate::requests::{Act, Acts, Event, Requests};
use artoo_branches_api::Branches;
use artoo_core::codeowners;
use artoo_core::git::{BranchRef, RefKind, Repo};
use artoo_core::markdown::Helper;
use artoo_core::mr::Whose;
use artoo_core::request_drafts::{self, Kept};
use artoo_hosts_api::{Host, Label, Milestone, Mr, MrState, NewOptions};
use artoo_shell_api::{Input, Services, Typed};
use artoo_ui_kit::complete::{list_key, render_list};
use artoo_ui_kit::components::{self, Size};
use artoo_ui_kit::controls::chip;
use artoo_ui_kit::format::{month_day, plural};
use artoo_ui_kit::hover::Hover as _;
use artoo_ui_kit::input::Area;
use artoo_ui_kit::input::{self, Edit};
use artoo_ui_kit::markdown::{self, Selecting, helper_look};
use artoo_ui_kit::room::Widths;
use artoo_ui_kit::{ROW_RADIUS, discussion, hover, icons, keys, motion, px, theme, tokens, words};
use git2::Oid;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, KeyDownEvent, Pixels, div, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// From: another branch can be picked (#159).
    Source,
    Target,
    Title,
    Description,
    /// Reviewers: what is typed searches the project's members (#190).
    Reviewers,
    /// The filter of the Labels or Milestone list open (round 71 B1, B2).
    Filter,
}

/// A list open under its field.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Templates,
    Labels,
    Milestone,
}

pub struct NewRequest {
    source: String,
    /// The branch is not on origin: Create pushes it first (the owner, 2026-11-26).
    local_only: bool,
    /// On origin, but this Mac's branch is not what origin has: Create pushes it first too.
    unpushed: bool,
    target: String,
    title: String,
    description: String,
    /// Where the description started from: "Default.md template", "the commit's message".
    started_from: Option<String>,
    /// The description as the form filled it: a template read later replaces it only while it
    /// is unchanged.
    started: String,
    /// Every template on offer (name, text), the default first.
    templates: Vec<(String, String)>,
    /// The labels chosen, and the milestone (its id).
    labels: Vec<String>,
    milestone: Option<u64>,
    /// The project's labels and milestones, read as the form opens; `lists_read` once they are.
    all_labels: Vec<Label>,
    milestones: Vec<Milestone>,
    lists_read: bool,
    menu: Option<Menu>,
    /// What is typed in the open list's filter, the row the keys stand on, and the field that had the keyboard before.
    filter: String,
    menu_at: usize,
    before: Focus,
    /// The files merging into the target would leave in conflict; `None` while not known.
    conflicts: Option<Vec<String>>,
    /// Who is likely to review it: the code owners of the changed files, each with what of it they own.
    owners: Vec<(String, String)>,
    /// Who reviewed your last merged requests, each with how many, and how many were looked at; read as the form opens.
    reviewed: (Vec<(String, usize)>, usize),
    /// How the branches Into offers take the source in, as they are worked out while its list is open.
    fits: Rc<RefCell<Fits>>,
    draft: bool,
    delete_branch: bool,
    squash: bool,
    focus: Focus,
    /// The cursor of From's or Into's list while that field has the keyboard.
    target_at: usize,
    /// That list's scroll, so the cursor stays in sight.
    list_scroll: gpui::ScrollHandle,
    /// The request that already exists for this pair.
    existing: Option<u64>,
    commits: usize,
    /// The reviewers chosen, by username.
    reviewers: Vec<String>,
    /// What is typed under Reviewers, the member picked in its list, and where the list is scrolled.
    reviewer_query: String,
    reviewer_at: usize,
    reviewer_scroll: gpui::ScrollHandle,
    /// The room over and under the Reviewers field as last drawn: its list drops where it fits.
    reviewer_room: Rc<Cell<(Pixels, Pixels)>>,
    /// Both branches are known and the source has nothing the target lacks: Create cannot be pressed.
    nothing: bool,
    /// The description as it will read, instead of its text.
    preview: bool,
    /// Request | Changes: the diff of the pair is shown, the draft kept.
    changes: bool,
    error: Option<String>,
    posting: bool,
    /// The focused field's caret, its layout as drawn and its scroll.
    area: Area,
    /// The description's completion list: the row picked, and where esc closed it.
    pick: usize,
    closed: Option<usize>,
    /// The column's fields' widths, which their lists take.
    widths: Widths,
    /// The repository's folder and whether its host is GitHub, as it was opened with (`Here`).
    root: std::path::PathBuf,
    pub(crate) github: bool,
    /// What the form held as it opened (a kept draft, else the template and the agent's words): leaving it
    /// unchanged keeps nothing (#222).
    began: Kept,
    /// The branch whose kept draft the form was opened from, so that draft goes once the form is kept under
    /// another branch or created.
    restored: Option<String>,
}

/// Into's branches, each merged with the source in memory: how many files are in conflict, by the two tips; `None` when
/// they cannot be merged here (no common start).
#[derive(Default)]
struct Fits {
    known: HashMap<(Oid, Oid), Option<usize>>,
    reading: bool,
}

/// How many of your last merged requests say who reviews them.
const LAST: usize = 5;
/// The title's own mistake, said right under it.
const NO_TITLE: &str = "A merge request needs a title";
/// How many likely reviewers stand under the field.
const LIKELY: usize = 3;

impl NewRequest {
    /// The likely reviewers not chosen yet, each with why: the files' owners first, then who reviewed your last
    /// requests, the most often first.
    fn likely(&self) -> Vec<(String, String)> {
        let (reviewed, of) = &self.reviewed;
        let past = (reviewed.iter())
            .filter(|(login, _)| !self.owners.iter().any(|(owner, _)| owner == login))
            .map(|(login, n)| (login.clone(), format!("Reviewed {n} of your last {of}")));
        (self.owners.iter().cloned())
            .chain(past)
            .filter(|(login, _)| !self.reviewers.contains(login))
            .take(LIKELY)
            .collect()
    }

    /// The form as it would be kept (#222); `saved` is left for the store.
    fn snapshot(&self) -> Kept {
        Kept {
            source: self.source.clone(),
            target: self.target.trim().to_owned(),
            title: self.title.clone(),
            description: self.description.clone(),
            labels: self.labels.clone(),
            reviewers: self.reviewers.clone(),
            milestone: self.milestone,
            draft: self.draft,
            delete_branch: self.delete_branch,
            squash: self.squash,
            saved: 0,
        }
    }

    /// `menu` opens; Labels' and Milestone's take the keyboard for their filter.
    fn open_menu(&mut self, menu: Menu) {
        if self.focus != Focus::Filter {
            self.before = self.focus;
        }
        self.menu = Some(menu);
        self.filter.clear();
        self.menu_at = 0;
        let filtered = menu != Menu::Templates;
        if filtered || self.focus == Focus::Filter {
            self.focus = if filtered { Focus::Filter } else { self.before };
            self.reset_field();
        }
    }

    /// The open list closes; the field that had the keyboard has it again.
    fn close_menu(&mut self) {
        self.menu = None;
        if self.focus == Focus::Filter {
            self.focus = self.before;
            self.reset_field();
        }
    }

    /// Another field has the keyboard: its caret starts at the end of its text, an open list's filter empty.
    fn reset_field(&mut self) {
        self.filter.clear();
        self.area = Area::new(String::new());
        self.pick = 0;
        self.closed = None;
    }

    /// The description has the keyboard: ↑ ↓ move between its lines.
    fn typing_description(&self) -> bool {
        self.focus == Focus::Description && !self.changes && !self.preview
    }
}

/// What the form reads of the repository, which the tab knows: its folder, its branches, whether
/// the host is GitHub.
pub struct Here<'a> {
    pub root: &'a Path,
    pub branches: &'a [BranchRef],
    pub github: bool,
}

pub use artoo_requests_api::{CreateKey, Drafted, INPUT, Pair};

/// The repository the form is written in: its folder and whether its host is GitHub.
pub struct Repository {
    pub root: std::path::PathBuf,
    pub github: bool,
}

impl Repository {
    /// What the form reads, with the repository's `branches`.
    pub fn of<'a>(&'a self, branches: &'a [BranchRef]) -> Here<'a> {
        Here {
            root: &self.root,
            branches,
            github: self.github,
        }
    }
}

/// What the form is drawn with that the tab knows.
pub struct CreateLook<'a> {
    /// The fields show their caret only while the form has the keyboard (#168).
    pub typing: bool,
    pub github: bool,
    /// The project's web address, which relative links in the description's preview are relative to.
    pub base: Option<String>,
    /// The preview's text selection.
    pub selecting: Option<Selecting>,
    pub branches: &'a [BranchRef],
}

/// The form's field, found again when a click lands.
fn area_of(rq: &mut Requests) -> Option<&mut Area> {
    rq.creating.as_mut().map(|n| &mut n.area)
}

pub use artoo_core::mr::source_of;

/// The tip of `name` on origin (`origin/name`).
/// Whether branch `name` here is other than origin's: commits the host has not got.
fn unpushed(branches: &[BranchRef], name: &str) -> bool {
    let local = (branches.iter())
        .find(|b| b.kind == RefKind::Local && b.name == name)
        .map(|b| b.tip);
    matches!((local, remote_tip(branches, name)), (Some(here), Some(there)) if here != there)
}

fn remote_tip(branches: &[BranchRef], name: &str) -> Option<Oid> {
    branches
        .iter()
        .find(|b| {
            b.kind == RefKind::Remote && b.name.split_once('/').is_some_and(|(_, s)| s == name)
        })
        .map(|b| b.tip)
}

/// The templates a new request can start from, read from the target with `file`/`files`, the
/// default first: GitLab's `.gitlab/merge_request_templates/*.md` (`Default.md` in any case is the
/// default); GitHub's `pull_request_template.md` in `.github/`, `docs/` or the root, then the files
/// of `.github/PULL_REQUEST_TEMPLATE/`. Each with its name and text.
pub fn templates(
    github: bool,
    file: impl Fn(&str) -> Option<String>,
    files: impl Fn(&str) -> Vec<String>,
) -> Vec<(String, String)> {
    let read = |dir: &str, name: String| {
        let path = if dir.is_empty() {
            name.clone()
        } else {
            format!("{dir}/{name}")
        };
        file(&path).map(|t| (name, t))
    };
    let markdown = |n: &String| n.to_lowercase().ends_with(".md");
    let mut out = Vec::new();
    if github {
        if let Some(found) = [".github", "docs", ""].into_iter().find_map(|dir| {
            files(dir)
                .into_iter()
                .find(|n| n.eq_ignore_ascii_case("pull_request_template.md"))
                .and_then(|name| read(dir, name))
        }) {
            out.push(found);
        }
        let dir = ".github/PULL_REQUEST_TEMPLATE";
        let mut names: Vec<String> = files(dir).into_iter().filter(markdown).collect();
        names.sort_by_key(|n| n.to_lowercase());
        out.extend(names.into_iter().filter_map(|n| read(dir, n)));
        return out;
    }
    let dir = ".gitlab/merge_request_templates";
    let mut names: Vec<String> = files(dir).into_iter().filter(markdown).collect();
    names.sort_by_key(|n| (!n.eq_ignore_ascii_case("default.md"), n.to_lowercase()));
    out.extend(names.into_iter().filter_map(|n| read(dir, n)));
    out
}

/// A template's name as the chip says it: `Default.md` without its extension.
fn template_name(name: &str) -> &str {
    name.strip_suffix(".md")
        .or_else(|| name.strip_suffix(".MD"))
        .unwrap_or(name)
}

impl Requests {
    /// Opens the form for `branch`, from what an agent drafted for it (#152) when it did; the
    /// pair whose diff the tab shows.
    pub fn open_create(
        &mut self,
        here: &Here,
        branch: &BranchRef,
        drafted: Option<Drafted>,
        host: Arc<dyn Host>,
        cx: &mut Context<Self>,
    ) -> Option<Pair> {
        let source = source_of(branch);
        let tip = branch.tip;
        let on_origin = here.branches.iter().any(|b| {
            b.kind == RefKind::Remote && b.name.split_once('/').is_some_and(|(_, n)| n == source)
        });
        // A form with words in it is kept before this one replaces it.
        self.keep_create(cx);
        // Your kept draft of this branch (#222), over an agent's.
        let kept = request_drafts::load(here.root)
            .into_iter()
            .find(|d| d.source == source);
        let target = kept
            .as_ref()
            .map(|d| d.target.clone())
            .or_else(|| drafted.as_ref().map(|d| d.target.clone()))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| {
                ["main", "master"]
                    .into_iter()
                    .find(|t| remote_tip(here.branches, t).is_some())
                    .unwrap_or("main")
                    .to_owned()
            });
        let ahead_here = unpushed(here.branches, &source);
        let repo = Repo::open(here.root).ok();
        let commit = repo.as_ref().and_then(|r| r.commit(tip).ok());
        let title = commit
            .as_ref()
            .map(|c| c.summary.clone())
            .unwrap_or_default();
        self.creating = Some(NewRequest {
            source,
            local_only: !on_origin,
            unpushed: on_origin && ahead_here,
            target,
            title,
            description: String::new(),
            started_from: None,
            started: String::new(),
            templates: Vec::new(),
            labels: Vec::new(),
            milestone: None,
            all_labels: Vec::new(),
            milestones: Vec::new(),
            lists_read: false,
            menu: None,
            filter: String::new(),
            menu_at: 0,
            before: Focus::Title,
            conflicts: None,
            owners: Vec::new(),
            reviewed: Default::default(),
            fits: Rc::default(),
            draft: false,
            delete_branch: true,
            squash: false,
            focus: Focus::Title,
            target_at: 0,
            list_scroll: gpui::ScrollHandle::new(),
            existing: None,
            commits: 0,
            reviewers: Vec::new(),
            reviewer_query: String::new(),
            reviewer_at: 0,
            reviewer_scroll: gpui::ScrollHandle::new(),
            reviewer_room: Rc::default(),
            nothing: false,
            preview: false,
            changes: false,
            error: None,
            posting: false,
            area: Area::new(String::new()),
            pick: 0,
            closed: None,
            widths: Widths::default(),
            root: here.root.to_owned(),
            github: here.github,
            began: Kept::default(),
            restored: None,
        });
        let pair = self.refresh_create(here);
        // The description: the target's template, else the one commit's message body.
        // The remote's target, else the branch here when the project has no remote yet (Push and create pushes it).
        let target_tip = self.creating.as_ref().and_then(|n| {
            remote_tip(here.branches, &n.target).or_else(|| {
                (here.branches.iter())
                    .find(|b| b.kind == RefKind::Local && b.name == n.target)
                    .map(|b| b.tip)
            })
        });
        if let Some(n) = self.creating.as_mut() {
            n.templates = match (&repo, target_tip) {
                (Some(r), Some(t)) => {
                    templates(here.github, |p| r.file_at(t, p), |d| r.files_at(t, d))
                }
                _ => Vec::new(),
            };
            if let Some((name, text)) = n.templates.first() {
                n.description = text.clone();
                n.started_from = Some(format!("from {} template", template_name(name)));
            } else if n.commits == 1
                && let Some(body) = commit
                    .as_ref()
                    .and_then(|c| c.message.split_once('\n'))
                    .map(|(_, b)| b.trim().to_owned())
                    .filter(|b| !b.is_empty())
            {
                n.description = body;
                n.started_from = Some("from the commit's message".to_owned());
            }
            n.started = n.description.clone();
            // The agent's words over the template's; `started` stays the template, so a template
            // read later leaves them.
            if let Some(d) = drafted {
                if !d.title.is_empty() {
                    n.title = d.title;
                }
                if !d.description.is_empty() {
                    n.description = d.description;
                    // A branch Revert or Cherry-pick… made has no agent to name.
                    n.started_from =
                        (!d.agent.is_empty()).then(|| format!("drafted by {}", d.agent));
                }
                n.labels = d.labels;
                if !d.reviewers.is_empty() {
                    n.reviewers = d.reviewers;
                }
            }
            if let Some(k) = kept {
                n.title = k.title;
                n.description = k.description;
                n.started_from = Some("your kept draft".to_owned());
                n.labels = k.labels;
                n.reviewers = k.reviewers;
                n.milestone = k.milestone;
                n.draft = k.draft;
                n.delete_branch = k.delete_branch;
                n.squash = k.squash;
                n.restored = Some(n.source.clone());
            }
            n.began = n.snapshot();
        }
        self.read_create_lists(host, cx);
        cx.notify();
        pair
    }

    /// The project's labels, milestones and template setting, in the background. The template
    /// setting comes after a template file and before a commit's message.
    fn read_create_lists(&mut self, host: Arc<dyn Host>, cx: &mut Context<Self>) {
        let me = self.login.clone().filter(|me| !me.is_empty());
        cx.spawn(async move |this, cx| {
            let (labels, milestones, template, past) = cx
                .background_executor()
                .spawn(async move {
                    (
                        host.labels().unwrap_or_default(),
                        host.milestones().unwrap_or_default(),
                        host.project_template().ok().flatten(),
                        me.and_then(|me| {
                            let whose = Whose::Author(me.clone());
                            let past = host.list_past(MrState::Merged, &whose, None).ok()?;
                            Some(reviewed(&past.list, &me))
                        }),
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                let Some(n) = this.creating.as_mut() else {
                    return;
                };
                n.all_labels = labels;
                n.milestones = milestones;
                n.reviewed = past.unwrap_or_default();
                n.lists_read = true;
                if let Some(text) = template {
                    let had_file = !n.templates.is_empty();
                    n.templates
                        .push(("Project settings".to_owned(), text.clone()));
                    if !had_file && n.description == n.started {
                        // Not the reviewer's words: leaving the form unchanged still keeps nothing (#222).
                        if n.began.description == n.description {
                            n.began.description = text.clone();
                        }
                        n.description = text;
                        n.started = n.description.clone();
                        n.started_from = Some("from the project's template".to_owned());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Templates ▾: the description becomes template `ix`.
    /// What the form reads of the repository: its folder and its host (`Repository::of` adds the branches).
    pub fn here(&self) -> Option<Repository> {
        Some(Repository {
            root: self.root.clone()?,
            github: self.web.as_ref().is_some_and(|w| w.github),
        })
    }

    pub fn use_template(&mut self, ix: usize) {
        let Some(n) = self.creating.as_mut() else {
            return;
        };
        // Past the last template: No template.
        if ix >= n.templates.len() {
            n.description.clear();
            n.started.clear();
            n.started_from = None;
            n.close_menu();
            n.reset_field();
            return;
        }
        if let Some((name, text)) = n.templates.get(ix).cloned() {
            n.description = text;
            n.started = n.description.clone();
            n.started_from = Some(if name == "Project settings" {
                "from the project's template".to_owned()
            } else {
                format!("from {} template", template_name(&name))
            });
            n.close_menu();
            n.reset_field();
        }
    }

    /// A snapshot's way in: `create-templates`, `create-labels`, `create-milestone`.
    pub fn open_create_menu(&mut self, name: &str, cx: &mut Context<Self>) {
        let menu = match name {
            "create-templates" => Menu::Templates,
            "create-labels" => Menu::Labels,
            "create-milestone" => Menu::Milestone,
            _ => return,
        };
        self.toggle_create_menu(menu, cx);
    }

    fn toggle_create_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        if let Some(n) = self.creating.as_mut() {
            if n.menu == Some(menu) {
                n.close_menu();
            } else {
                n.open_menu(menu);
            }
        }
        cx.notify();
    }

    /// The request is written in the diff's place.
    pub fn create_in_place(&self) -> bool {
        self.creating.is_some()
    }

    /// Recomputes what the form says about the pair: commits, an existing request, the owners;
    /// the pair, whose diff the tab shows.
    fn refresh_create(&mut self, here: &Here) -> Option<Pair> {
        let n = self.creating.as_ref()?;
        let find = |name: &str| {
            here.branches
                .iter()
                .find(|b| {
                    b.kind == RefKind::Remote
                        && b.name.split_once('/').is_some_and(|(_, s)| s == name)
                })
                .or_else(|| {
                    here.branches
                        .iter()
                        .find(|b| b.kind == RefKind::Local && b.name == name)
                })
                .map(|b| (b.name.clone(), b.tip))
        };
        let (source, target) = (find(&n.source), find(&n.target));
        let existing = self
            .list
            .iter()
            .find(|m| m.source == n.source && m.target == n.target)
            .map(|m| m.iid);
        let repo = Repo::open(here.root).ok();
        let log = match (&repo, &source, &target) {
            (Some(r), Some(s), Some(t)) => r.range_log(t.1, s.1, true).unwrap_or_default(),
            _ => Vec::new(),
        };
        let commits = log.len();
        let conflicts = match (&repo, &source, &target) {
            (Some(r), Some(s), Some(t)) => r.conflicts(t.1, s.1),
            _ => None,
        };
        // The files the request changes, commit by commit: their code owners review it.
        let ids: Vec<Oid> = log.iter().map(|c| c.id).collect();
        let mut paths: Vec<String> = repo
            .as_ref()
            .map(|r| r.changed_paths(&ids))
            .unwrap_or_default()
            .into_iter()
            .flat_map(|(_, p)| p)
            .collect();
        paths.sort_unstable();
        paths.dedup();
        let places = if here.github {
            codeowners::PLACES_GITHUB
        } else {
            codeowners::PLACES_GITLAB
        };
        let owners = match (&repo, &target) {
            (Some(r), Some(t)) => places
                .iter()
                .find_map(|p| r.file_at(t.1, p))
                .map(|text| codeowners::parse(&text))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let likely = codeowners::suggest(&owners, &paths, self.login.as_deref())
            .into_iter()
            .map(|(login, pattern)| (login, owns(&pattern)))
            .collect();
        let nothing = source.is_some() && target.is_some() && commits == 0;
        if let Some(n) = self.creating.as_mut() {
            n.existing = existing;
            n.commits = commits;
            n.nothing = nothing;
            n.conflicts = conflicts;
            n.owners = likely;
        }
        // The diff the request would hold: under Changes, and the files on the left.
        target.zip(source)
    }

    /// The branches From (`source`) or Into offers for what its filter holds, the other side left out.
    /// Into: on origin first (the default first), then those only on this Mac; From: those here
    /// first, then those only on origin. Each with whether it is only local.
    fn branch_choices(&self, branches: &[BranchRef], source: bool) -> Vec<(String, bool)> {
        let Some(n) = self.creating.as_ref() else {
            return Vec::new();
        };
        let other = if source { &n.target } else { &n.source };
        let typed = n.filter.trim().to_lowercase();
        let mut remote: Vec<String> = branches
            .iter()
            .filter(|b| b.kind == RefKind::Remote)
            .filter_map(|b| b.name.split_once('/').map(|(_, s)| s.to_owned()))
            .filter(|s| s != "HEAD" && s != other)
            .collect();
        remote.sort_by_key(|s| (!["main", "master"].contains(&s.as_str()), s.clone()));
        remote.dedup();
        let here = branches
            .iter()
            .filter(|b| b.kind == RefKind::Local && &b.name != other);
        let mut all: Vec<(String, bool)> = if source {
            let mut all: Vec<(String, bool)> = here
                .map(|b| (b.name.clone(), !remote.contains(&b.name)))
                .collect();
            let only_origin: Vec<String> = remote
                .into_iter()
                .filter(|s| !all.iter().any(|(h, _)| h == s))
                .collect();
            all.extend(only_origin.into_iter().map(|s| (s, false)));
            all
        } else {
            let local: Vec<String> = here
                .filter(|b| !remote.contains(&b.name))
                .map(|b| b.name.clone())
                .collect();
            let mut all: Vec<(String, bool)> = remote.into_iter().map(|s| (s, false)).collect();
            all.extend(local.into_iter().map(|s| (s, true)));
            all
        };
        all.retain(|(s, _)| s.to_lowercase().contains(&typed));
        all
    }

    /// The description has the keyboard: ↑ ↓ move between its lines.
    pub fn typing_description(&self) -> bool {
        self.creating
            .as_ref()
            .is_some_and(NewRequest::typing_description)
    }

    pub fn close_create(&mut self, cx: &mut Context<Self>) {
        if self.keep_create(cx) {
            cx.notify();
        }
    }

    /// The form is left: what was written in it is kept as a draft (#222), a form left as it began keeps nothing.
    /// Whether there was a form.
    pub(crate) fn keep_create(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(n) = self.creating.take() else {
            return false;
        };
        let now = n.snapshot();
        let moved = n.restored.as_ref().is_some_and(|r| *r != now.source);
        if now != n.began || moved {
            // From changed under a draft that was kept for another branch: that one goes.
            if let Some(was) = n.restored.as_ref().filter(|_| moved) {
                request_drafts::remove(&n.root, was);
            }
            request_drafts::keep(
                &n.root,
                Kept {
                    saved: request_drafts::now(),
                    ..now
                },
            );
            cx.emit(Event::Drafts);
        }
        true
    }

    /// From's list picked: the request is made from that branch, what is written kept (#159);
    /// the pair, whose diff the tab shows.
    pub fn pick_source(&mut self, here: &Here, name: String) -> Option<Pair> {
        let on_origin = remote_tip(here.branches, &name).is_some();
        let n = self.creating.as_mut()?;
        n.unpushed = on_origin && unpushed(here.branches, &name);
        n.source = name;
        n.local_only = !on_origin;
        n.focus = Focus::Target;
        n.target_at = 0;
        n.error = None;
        n.reset_field();
        self.refresh_create(here)
    }

    /// Into's list picked; the pair, whose diff the tab shows.
    pub fn pick_target(&mut self, here: &Here, name: String) -> Option<Pair> {
        let n = self.creating.as_mut()?;
        n.target = name;
        n.focus = Focus::Title;
        n.target_at = 0;
        n.error = None;
        n.reset_field();
        self.refresh_create(here)
    }

    /// The list open under From or Into: whether it is From's.
    fn branch_list(&self) -> Option<bool> {
        match self.creating.as_ref()?.focus {
            Focus::Source => Some(true),
            Focus::Target => Some(false),
            _ => None,
        }
    }

    /// The project's members Reviewers' list offers while its field is focused (#190): you left out, each with
    /// whether it is chosen already; everyone by name while nothing is typed, else eight found by username or name.
    pub(crate) fn reviewer_choices(&self) -> Vec<(String, String, bool)> {
        let Some(n) = self
            .creating
            .as_ref()
            .filter(|n| n.focus == Focus::Reviewers)
        else {
            return Vec::new();
        };
        members_for(
            &self.members,
            self.login.as_deref(),
            &n.reviewer_query,
            &n.reviewers,
        )
    }

    /// A reviewer's name as the members give it, else the username.
    fn reviewer_name(&self, login: &str) -> String {
        self.members
            .iter()
            .find(|(l, name)| l == login && !name.is_empty())
            .map_or_else(|| login.to_owned(), |(_, name)| name.clone())
    }

    /// `login` asked to review, or no longer; what was typed is cleared once one is added.
    fn toggle_reviewer(&mut self, login: &str) {
        let Some(n) = self.creating.as_mut() else {
            return;
        };
        match n.reviewers.iter().position(|r| r == login) {
            Some(at) => {
                n.reviewers.remove(at);
            }
            None => {
                n.reviewers.push(login.to_owned());
                n.reviewer_query.clear();
                n.reviewer_at = 0;
                n.reset_field();
            }
        }
    }

    /// ↑ ↓ on From's or Into's list (#159), or Reviewers' (#190): they come as the commit keys while the field has
    /// no caret, so the zones hand them here.
    pub fn step_branch_list(&mut self, branches: &[BranchRef], down: bool) -> bool {
        if let Some(n) = self.creating.as_mut()
            && n.focus == Focus::Filter
        {
            let count = side_rows(n).len();
            n.menu_at = if down {
                (n.menu_at + 1).min(count.saturating_sub(1))
            } else {
                n.menu_at.saturating_sub(1)
            };
            return true;
        }
        let members = self.reviewer_choices().len();
        if members > 0 {
            let Some(n) = self.creating.as_mut() else {
                return false;
            };
            n.reviewer_at = if down {
                (n.reviewer_at + 1).min(members - 1)
            } else {
                n.reviewer_at.saturating_sub(1)
            };
            n.reviewer_scroll.scroll_to_item(n.reviewer_at);
            return true;
        }
        let Some(source) = self.branch_list() else {
            return false;
        };
        let count = self.branch_choices(branches, source).len();
        let Some(n) = self.creating.as_mut() else {
            return false;
        };
        n.target_at = if down {
            (n.target_at + 1).min(count.saturating_sub(1))
        } else {
            n.target_at.saturating_sub(1)
        };
        n.list_scroll.scroll_to_item(n.target_at);
        true
    }

    /// The form's keys, the repository's `branches` listed; what they ask of the tab.
    pub fn create_key(
        &mut self,
        event: &KeyDownEvent,
        branches: &[BranchRef],
        cx: &mut Context<Self>,
    ) -> Option<CreateKey> {
        let key = &event.keystroke;
        let n = self.creating.as_ref()?;
        let root = n.root.clone();
        let here = &Here {
            root: &root,
            branches,
            github: n.github,
        };
        if n.posting {
            return None;
        }
        if key.key == "enter" && key.modifiers.secondary() {
            return Some(CreateKey::Create);
        }
        // `@` and `:` complete in the description (#51, #9).
        let list = n
            .typing_description()
            .then(|| self.completion(&n.description, n.area.caret(&n.description), n.closed))
            .flatten();
        let n = self.creating.as_mut()?;
        if let Some((at, choices)) = list
            && list_key(
                key,
                &mut n.description,
                &mut n.area.edit,
                &mut n.pick,
                &mut n.closed,
                at,
                &choices,
            )
        {
            cx.notify();
            return None;
        }
        // ⌃⇥: Request | Changes, the draft kept.
        if key.key == "tab" && key.modifiers.control {
            n.changes = !n.changes;
            cx.notify();
            return None;
        }
        if key.key == "escape" && n.changes {
            n.changes = false;
            cx.notify();
            return None;
        }
        if key.key == "escape" && n.menu.is_some() {
            n.close_menu();
            cx.notify();
            return None;
        }
        if n.changes {
            return None;
        }
        if key.key == "d" && key.modifiers.secondary() {
            n.draft = !n.draft;
            cx.notify();
            return None;
        }
        if key.key == "p" && key.modifiers.secondary() && key.modifiers.shift {
            n.preview = !n.preview;
            cx.notify();
            return None;
        }
        // The open list's filter: ↵ picks the row the keys stand on, ↑ ↓ step; ⇥ closes the list and goes on from
        // the field that had the keyboard.
        if n.focus == Focus::Filter {
            match key.key.as_str() {
                "enter" => {
                    if let Some(row) = side_rows(n).into_iter().nth(n.menu_at) {
                        self.side_pick(row.pick);
                    }
                    cx.notify();
                    return None;
                }
                "up" | "down" => {
                    let count = side_rows(n).len();
                    n.menu_at = if key.key == "down" {
                        (n.menu_at + 1).min(count.saturating_sub(1))
                    } else {
                        n.menu_at.saturating_sub(1)
                    };
                    cx.notify();
                    return None;
                }
                "tab" => n.close_menu(),
                _ => {}
            }
        }
        // From's or Into's list: ↵ chooses (↑ ↓ come through `step_branch_list`); esc closes
        // the list, not the card.
        if let Some(source) = self.branch_list() {
            match key.key.as_str() {
                "enter" => {
                    let at = self.creating.as_ref().map_or(0, |n| n.target_at);
                    if let Some((name, _)) =
                        self.branch_choices(here.branches, source).get(at).cloned()
                    {
                        let pair = if source {
                            self.pick_source(here, name)
                        } else {
                            self.pick_target(here, name)
                        };
                        cx.notify();
                        return pair.map(CreateKey::Compare);
                    }
                }
                "escape" => {
                    if let Some(n) = self.creating.as_mut() {
                        n.focus = Focus::Title;
                        n.reset_field();
                    }
                    cx.notify();
                    return None;
                }
                _ => {}
            }
        }
        let n = self.creating.as_mut()?;
        // The description moves by its lines as drawn.
        if n.typing_description()
            && input::vertical(
                key,
                &n.description,
                &mut n.area.edit,
                &n.area.lines,
                &mut n.area.goal,
            )
        {
            cx.notify();
            return None;
        }
        // Reviewers: ↵ adds the member picked, or takes them off; ⌫ with nothing typed takes the last off; esc
        // clears what is typed before it closes the form.
        if n.focus == Focus::Reviewers {
            let typed = n.reviewer_query.is_empty();
            match key.key.as_str() {
                "enter" => {
                    let at = n.reviewer_at;
                    if let Some((login, _, _)) = self.reviewer_choices().get(at).cloned() {
                        self.toggle_reviewer(&login);
                    }
                    cx.notify();
                    return None;
                }
                "backspace" if typed => {
                    n.reviewers.pop();
                    cx.notify();
                    return None;
                }
                "escape" if !typed => {
                    n.reviewer_query.clear();
                    n.reviewer_at = 0;
                    n.reset_field();
                    cx.notify();
                    return None;
                }
                _ => {}
            }
        }
        if key.key == "tab" {
            n.focus = match (n.focus, key.modifiers.shift) {
                (Focus::Source, false) | (Focus::Title, true) => Focus::Target,
                (Focus::Target, false) | (Focus::Description, true) => Focus::Title,
                (Focus::Title, false) | (Focus::Reviewers, true) => Focus::Description,
                (Focus::Description, false) | (Focus::Source, true) => Focus::Reviewers,
                (Focus::Reviewers, false) | (Focus::Target, true) => Focus::Source,
                (Focus::Filter, _) => Focus::Title,
            };
            n.reset_field();
            cx.notify();
            return None;
        }
        if key.key == "enter" && n.focus == Focus::Description {
            input::sync(&n.description, &mut n.area.edit);
            n.area.edit.insert("\n");
            n.description = n.area.edit.text().to_owned();
            cx.notify();
            return None;
        }
        let text = match n.focus {
            Focus::Source | Focus::Target => &mut n.filter,
            Focus::Title => &mut n.title,
            Focus::Description => &mut n.description,
            Focus::Reviewers => &mut n.reviewer_query,
            Focus::Filter => &mut n.filter,
        };
        let edit = if n.focus == Focus::Description {
            input::edit_area
        } else {
            input::edit
        };
        match edit(text, &mut n.area.edit, key, cx) {
            Edit::Escape => {
                self.close_create(cx);
                return None;
            }
            Edit::Enter { .. } => {
                if n.focus == Focus::Title {
                    n.focus = Focus::Description;
                }
            }
            Edit::Changed => {
                n.error = None;
                if matches!(n.focus, Focus::Source | Focus::Target) {
                    n.target_at = 0;
                    n.list_scroll.scroll_to_item(0);
                }
                n.reviewer_at = 0;
                n.reviewer_scroll.scroll_to_item(0);
                n.menu_at = 0;
            }
            Edit::Selected | Edit::Ignored => {}
        }
        cx.notify();
        None
    }

    /// Sends the request; `Event::Created` once the host made it. `Some` with the request
    /// already there for the pair: the tab opens it.
    pub fn submit_create(&mut self, host: Arc<dyn Host>, cx: &mut Context<Self>) -> Option<u64> {
        let n = self.creating.as_mut()?;
        if let Some(iid) = n.existing {
            self.keep_create(cx);
            return Some(iid);
        }
        if n.posting || n.nothing {
            return None;
        }
        if n.title.trim().is_empty() {
            n.error = Some(NO_TITLE.to_owned());
            cx.notify();
            return None;
        }
        n.posting = true;
        n.error = None;
        // Not on origin, or not all of it: pushed first, then made (the owner, 2026-11-26).
        let push = (n.local_only || n.unpushed).then(|| n.root.clone());
        let (source, target, title, description) = (
            n.source.clone(),
            n.target.trim().to_owned(),
            n.title.trim().to_owned(),
            n.description.trim().to_owned(),
        );
        let options = NewOptions {
            draft: n.draft,
            remove_source: n.delete_branch,
            squash: n.squash,
            reviewers: n.reviewers.clone(),
            labels: n.labels.clone(),
            milestone: n.milestone,
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Some(root) = push {
                        artoo_core::git::fetch::push_branch(&root, &source)
                            .map_err(|e| anyhow::anyhow!("Could not push {source}: {e}"))?;
                    }
                    host.create(&source, &target, &title, &description, &options)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(request) => {
                        let (iid, source) = (request.iid, request.source.clone());
                        // Created, the draft goes (#222).
                        if let Some(n) = this.creating.take() {
                            request_drafts::remove(&n.root, &n.source);
                            if let Some(was) = &n.restored {
                                request_drafts::remove(&n.root, was);
                            }
                            cx.emit(Event::Drafts);
                        }
                        this.list.insert(0, request);
                        cx.emit(Event::Created { iid, source });
                    }
                    Err(e) => {
                        if let Some(n) = this.creating.as_mut() {
                            n.posting = false;
                            n.error = Some(format!("{e:#}"));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        None
    }

    /// Request | Changes to Changes (the owner, 2026-11-26: a file picked on the left shows it there).
    pub fn show_create_changes(&mut self, cx: &mut Context<Self>) {
        if let Some(n) = self.creating.as_mut().filter(|n| !n.changes) {
            n.changes = true;
            cx.notify();
        }
    }

    /// The page's Request · Changes tabs: the form, or the pair's changes, what was written kept.
    pub fn set_create_changes(&mut self, changes: bool, cx: &mut Context<Self>) {
        if let Some(n) = self.creating.as_mut() {
            n.changes = changes;
        }
        cx.notify();
    }

    /// Request | Changes is on Changes: the diff of the pair stands in the pane.
    pub fn create_shows_changes(&self) -> bool {
        self.creating.as_ref().is_some_and(|n| n.changes)
    }

    /// What the page bar says while a request is being written: its commits and Create (#190: Create says why it
    /// cannot, and is not a button, when there is nothing to merge).
    pub fn create_bar(&self) -> Option<artoo_requests_api::CreateBar> {
        let n = self.creating.as_ref()?;
        let nothing = n.nothing && n.existing.is_none();
        let pushes = n.local_only || n.unpushed;
        let go = if n.posting && pushes {
            "Pushing…".to_owned()
        } else if n.posting {
            "Creating…".to_owned()
        } else if let Some(iid) = n.existing {
            format!("Open {}", words::number(iid))
        } else if nothing {
            "Create · Nothing to merge".to_owned()
        } else if pushes {
            "Push and create".to_owned()
        } else {
            "Create".to_owned()
        };
        Some(artoo_requests_api::CreateBar {
            commits: n.commits,
            go,
            nothing,
            blocked: n.posting,
            exists: n.existing.is_some(),
            changes: n.changes,
            source: n.source.clone(),
        })
    }

    /// After the branches, in words (round 71 A1): whether it merges cleanly, then how many commits it brings.
    fn render_merge_state(&self, n: &NewRequest) -> gpui::Div {
        let target = n.target.clone();
        let state = match &n.conflicts {
            _ if n.commits == 0 => None,
            Some(files) if files.is_empty() => Some((
                "check",
                theme::added(),
                "Merges cleanly".to_owned(),
                format!("Merges cleanly into {target}"),
            )),
            Some(files) => Some((
                "triangle-alert",
                theme::warning(),
                match files.as_slice() {
                    [one] => format!("Conflicts in {}", one.rsplit('/').next().unwrap_or(one)),
                    _ => format!("Conflicts in {}", plural(files.len(), "file")),
                },
                files.join("\n"),
            )),
            None => None,
        };
        let commits = if n.commits == 0 {
            format!("Nothing ahead of {target}")
        } else {
            plural(n.commits, "commit")
        };
        let known = state.is_some();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .ml(px(6.))
            .text_size(px(tokens::FONT_SIZE_SMALL))
            .text_color(theme::secondary())
            .children(state.map(|(icon, color, said, tip)| {
                div()
                    .id("create-merge-state")
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_color(color)
                    .child(icons::icon(icon).size(px(13.)).text_color(color))
                    .child(said)
                    .tip(tip)
            }))
            .when(known, |s| {
                s.child(div().text_color(theme::faint()).child("·"))
            })
            .child(div().id("create-ahead").child(commits))
    }

    /// Template ▾ open (round 71 A2): every template with what it asks for, then No template; the one the description
    /// started from is ticked. It floats from the chip over the field, and is not drawn with no template to offer.
    fn render_template_menu(&self, n: &NewRequest, acts: Acts) -> Option<AnyElement> {
        if n.templates.is_empty() {
            return None;
        }
        let chosen = n.templates.iter().position(|(_, text)| *text == n.started);
        let rows =
            (n.templates.iter())
                .map(|(name, text)| (Some(name.as_str()), template_gist(text)))
                .chain(std::iter::once((None, None)))
                .enumerate()
                .map(|(i, (name, gist))| {
                    let acts = acts.clone();
                    menu_row(
                        ("create-template", i),
                        icons::icon(if name.is_some() { "file" } else { "minus" })
                            .size(px(14.))
                            .into_any_element(),
                        menu_name(name.map_or_else(
                            || "No template".to_owned(),
                            |n| template_name(n).to_owned(),
                        )),
                        gist.map(quiet_end),
                        chosen.map_or(name.is_none(), |c| c == i),
                        false,
                    )
                    .on_click(move |_: &ClickEvent, _, cx| acts(Act::UseTemplate(i), cx))
                });
        Some(floating(
            menu_box().w(px(302.)).children(rows),
            gpui::Anchor::TopRight,
            4.,
        ))
    }

    /// Labels' or Milestone's list while it is open (round 71 B1, B2), with the menu it belongs to: a filter first,
    /// then the rows, floating from its row as wide as it, over what follows.
    fn render_side_menu(
        &self,
        n: &NewRequest,
        typing: bool,
        cx: &mut Context<Self>,
    ) -> Option<(Menu, AnyElement)> {
        let menu = n.menu.filter(|m| *m != Menu::Templates)?;
        let labels = menu == Menu::Labels;
        if labels && n.all_labels.is_empty() || !labels && n.milestones.is_empty() {
            return None;
        }
        let rows = side_rows(n);
        let empty = rows.is_empty();
        let id = if labels {
            "create-label-menu"
        } else {
            "create-milestone-menu"
        };
        let filter = menu_filter(
            n,
            typing && n.focus == Focus::Filter,
            if labels {
                "Filter labels…"
            } else {
                "Filter milestones…"
            },
            cx,
        );
        let list = div()
            .id(id)
            .max_h(px(260.))
            .overflow_y_scroll()
            // The wheel stays with the list, not the column under it (#159).
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .children(rows.into_iter().enumerate().map(|(i, row)| {
                let lead = match &row.pick {
                    SidePick::Label(name) => components::dot(name).into_any_element(),
                    SidePick::Milestone(id) => {
                        icons::icon(if id.is_some() { "flag" } else { "minus" })
                            .size(px(14.))
                            .into_any_element()
                    }
                };
                let pick = row.pick.clone();
                menu_row(
                    (id, i),
                    lead,
                    menu_name(row.name),
                    row.end.map(quiet_end),
                    row.on,
                    i == n.menu_at,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.side_pick(pick.clone());
                    cx.notify();
                }))
            }))
            .when(empty, |s| {
                s.child(
                    div()
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .text_color(theme::faint())
                        .child(if labels {
                            "No label has that"
                        } else {
                            "No milestone has that"
                        }),
                )
            });
        let width = n.widths.width(if labels {
            "create-labels"
        } else {
            "create-milestone"
        });
        Some((
            menu,
            floating(
                menu_box().w(px(width.max(220.))).child(filter).child(list),
                gpui::Anchor::TopLeft,
                -2.,
            ),
        ))
    }

    /// A row of the open Labels or Milestone list picked: a label is added or taken off, the list staying open; a
    /// milestone is chosen and its list closes.
    fn side_pick(&mut self, pick: SidePick) {
        let Some(n) = self.creating.as_mut() else {
            return;
        };
        match pick {
            SidePick::Label(name) => match n.labels.iter().position(|l| *l == name) {
                Some(at) => {
                    n.labels.remove(at);
                }
                None => n.labels.push(name),
            },
            SidePick::Milestone(id) => {
                n.milestone = id;
                n.close_menu();
            }
        }
    }

    /// A helper of the description's toolbar pressed: it applies at the description's caret, which takes the
    /// keyboard; `None` is @, which opens the list of people.
    pub(crate) fn description_helper(&mut self, helper: Option<Helper>) {
        let Some(n) = self.creating.as_mut() else {
            return;
        };
        if n.focus != Focus::Description || n.preview {
            n.focus = Focus::Description;
            n.preview = false;
            n.reset_field();
        }
        input::sync(&n.description, &mut n.area.edit);
        match helper {
            Some(helper) => artoo_core::markdown::apply(&mut n.area.edit, helper),
            None => {
                let at = n
                    .area
                    .edit
                    .selection()
                    .unwrap_or(n.area.edit.caret()..n.area.edit.caret());
                let after = at.start + 1;
                n.area.edit.replace(at, "@", after..after);
            }
        }
        n.description = n.area.edit.text().to_owned();
        n.closed = None;
    }

    /// How the branches Into offers take the source in, worked out in memory behind the list, a page of them at a time.
    fn weigh_targets(
        &self,
        n: &NewRequest,
        choices: &[(String, bool)],
        branches: &[BranchRef],
        cx: &mut Context<Self>,
    ) {
        const AT_ONCE: usize = 20;
        let Some(source) = tip_of(branches, &n.source) else {
            return;
        };
        let wanted: Vec<Oid> = {
            let fits = n.fits.borrow();
            if fits.reading {
                return;
            }
            (choices.iter().filter(|(_, local)| !local))
                .filter_map(|(name, _)| tip_of(branches, name))
                .filter(|tip| !fits.known.contains_key(&(*tip, source)))
                .take(AT_ONCE)
                .collect()
        };
        if wanted.is_empty() {
            return;
        }
        n.fits.borrow_mut().reading = true;
        let (fits, root) = (n.fits.clone(), n.root.clone());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let repo = Repo::open(&root).ok();
                    (wanted.into_iter())
                        .map(|tip| {
                            let files = repo.as_ref().and_then(|r| r.conflicts(tip, source));
                            ((tip, source), files.map(|files| files.len()))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            {
                let mut fits = fits.borrow_mut();
                fits.known.extend(found);
                fits.reading = false;
            }
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    /// The pair has a request already: it in the form's place, Open and another branch (Design round 95, R6).
    fn render_existing(
        &self,
        iid: u64,
        branches: gpui::Div,
        acts: Acts,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let open = move |cx: &mut gpui::App| acts(Act::CreateGo, cx);
        let press = open.clone();
        let row = self.find(iid).map(|m| {
            let small = || {
                div()
                    .flex_none()
                    .text_size(px(tokens::FONT_SIZE_SMALL))
                    .text_color(theme::muted())
            };
            components::list_item(div().id("create-has"), true)
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_none()
                                .text_color(theme::text())
                                .child(words::number(iid)),
                        )
                        .child(
                            hover::cut(
                                "create-has-title",
                                artoo_core::emoji::shown(&m.title).to_string(),
                            )
                            .flex_1()
                            .text_color(theme::text()),
                        )
                        .child(small().child(artoo_ui_kit::format::short_ago(m.updated))),
                )
                .child(small().child(m.author.clone()))
                .on_click(move |_: &ClickEvent, _, cx| press(cx))
        });
        div()
            .id("create-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(40.))
            .pt(px(28.))
            .child(branches)
            .child(
                div()
                    .mt(px(20.))
                    .max_w(px(620.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .text_size(px(tokens::FONT_SIZE_LEAD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child(words::say("This branch has a merge request").into_owned()),
                    )
                    .children(row)
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                components::button_with(
                                    "create-open",
                                    components::Kind::Primary,
                                    Size::Row,
                                    None,
                                    &format!("Open {}", words::number(iid)),
                                )
                                .tip(keys::text("⌘↵").into_owned())
                                .on_click(move |_: &ClickEvent, _, cx| open(cx)),
                            )
                            .child(
                                components::button_with(
                                    "create-another",
                                    components::Kind::Outlined,
                                    Size::Row,
                                    None,
                                    "Choose another branch",
                                )
                                .on_click(cx.listener(
                                    |this: &mut Self, _: &ClickEvent, _, cx| {
                                        if let Some(n) = this.creating.as_mut() {
                                            n.menu = None;
                                            n.focus = Focus::Source;
                                            n.target_at = 0;
                                            n.reset_field();
                                            cx.notify();
                                        }
                                    },
                                )),
                            ),
                    ),
            )
    }

    /// From's (`source`) or Into's list while it has the keyboard (round 87, E1), floating from its chip: a filter, then
    /// the branches on origin and those only here under their heads, each saying at its end how it takes the source in.
    fn render_branch_list(
        &self,
        n: &NewRequest,
        source: bool,
        typing: bool,
        branches: &[BranchRef],
        acts: Acts,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.branch_list() != Some(source) {
            return None;
        }
        let choices = self.branch_choices(branches, source);
        if !source {
            self.weigh_targets(n, &choices, branches, cx);
        }
        let from = tip_of(branches, &n.source);
        let fits = n.fits.borrow();
        let id = if source {
            "create-sources"
        } else {
            "create-targets"
        };
        // The letters typed are marked in the names.
        let typed = n.filter.trim().to_lowercase();
        let empty = choices.is_empty();
        let rows = div()
            .id(id)
            .max_h(px(260.))
            .overflow_y_scroll()
            .track_scroll(&n.list_scroll)
            // The wheel stays with the list, not the form under it.
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .children(
                choices
                    .into_iter()
                    .enumerate()
                    .scan(None, |last: &mut Option<bool>, (i, (name, local))| {
                        // A heading where the rows turn from what is on origin to what is only here.
                        let heading = (*last != Some(local)).then_some(local);
                        *last = Some(local);
                        Some((i, name, local, heading))
                    })
                    .map(|(i, name, local, heading)| {
                        let pick = name.clone();
                        let chosen = name == *if source { &n.source } else { &n.target };
                        let default = !source && ["main", "master"].contains(&name.as_str());
                        let fit = (tip_of(branches, &name).zip(from))
                            .filter(|_| !source)
                            .and_then(|pair| fits.known.get(&pair).copied().flatten());
                        let end = match fit {
                            _ if default => Some(quiet_end("default".to_owned())),
                            _ if local => Some(quiet_end("not on origin".to_owned())),
                            Some(0) => Some(quiet_end("clean".to_owned())),
                            Some(files) => Some(
                                quiet_end(plural(files, "conflict"))
                                    .text_color(theme::attention_text()),
                            ),
                            None => None,
                        };
                        let acts = acts.clone();
                        div()
                            .flex()
                            .flex_col()
                            .children(heading.map(|local| {
                                div()
                                    .px(px(10.))
                                    .h(px(32.))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::quiet_on_card())
                                    .child(if local { "Only on this Mac" } else { "origin" })
                            }))
                            .child(
                                menu_row(
                                    (id, i),
                                    icons::icon("branch").size(px(14.)).into_any_element(),
                                    branch_name(("create-target-name", i), &name, &typed)
                                        .into_any_element(),
                                    end,
                                    chosen,
                                    i == n.target_at,
                                )
                                .on_click(
                                    move |_: &ClickEvent, _, cx| {
                                        acts(
                                            if source {
                                                Act::PickSource(pick.clone())
                                            } else {
                                                Act::PickTarget(pick.clone())
                                            },
                                            cx,
                                        )
                                    },
                                ),
                            )
                    }),
            )
            .when(empty, |s| {
                s.child(
                    div()
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .text_color(theme::faint())
                        .child("No branch has that"),
                )
            });
        drop(fits);
        let filter = menu_filter(n, typing, "Filter branches…", cx);
        // No keys at its foot: a menu's are known (the owner, 2026-11-26).
        Some(floating(
            menu_box().w(px(342.)).child(filter).child(rows),
            gpui::Anchor::TopLeft,
            3.,
        ))
    }

    /// The form in the diff's place (`pieces::create_form`, which gives it the keyboard on a press), as the request will
    /// look once made (round 71 A1): the branches, the title as the title, the description in its editor; the column at
    /// its right with Reviewers first, then Labels, Milestone and what happens when it merges.
    pub fn render_create_form(
        &self,
        look: &CreateLook,
        acts: Acts,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let n = self.creating.as_ref()?;
        // The fields show their caret only while the form has the keyboard (#168).
        let typing = look.typing;
        let github = look.github;
        // Built first: they need the context to themselves.
        let template_menu = (n.menu == Some(Menu::Templates))
            .then(|| self.render_template_menu(n, acts.clone()))
            .flatten();
        let side_menu = self.render_side_menu(n, typing, cx);
        // From's and Into's lists, each under its field while it has the keyboard (#159).
        let source_list = self.render_branch_list(n, true, typing, look.branches, acts.clone(), cx);
        let target_list =
            self.render_branch_list(n, false, typing, look.branches, acts.clone(), cx);
        let open_acts = acts;
        let completion = (n.focus == Focus::Description && !n.preview)
            .then(|| self.completion(&n.description, n.area.caret(&n.description), n.closed))
            .flatten()
            .map(|(_, choices)| render_list(&choices, n.pick));
        let focus_on = |focus: Focus| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(n) = this.creating.as_mut()
                    && (n.focus != focus || n.preview)
                {
                    n.focus = focus;
                    n.preview = false;
                    n.reset_field();
                    cx.notify();
                }
            })
        };

        // From → Into: chips, a click opens the branches under one with a filter over them (Design round 87, E1), a
        // second closes them. A long name is cut in its middle past 240 px, whole in a long hover.
        let branch = |id: &'static str, focus: Focus, text: &str| {
            let open = n.focus == focus;
            let rest = if focus == Focus::Source { 7 } else { 3 };
            div()
                .id(id)
                .h(px(tokens::CONTROL_HEIGHT_XS))
                .max_w(px(300.))
                .overflow_hidden()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(tokens::RADIUS_XS))
                .border_1()
                .border_color(theme::border())
                .bg(theme::overlay(if open { 8 } else { rest }))
                .hover(|s| s.bg(theme::overlay(8)))
                .cursor_pointer()
                .font_family(theme::code_font())
                .text_size(px(tokens::FONT_SIZE_CODE))
                .text_color(theme::body())
                .child(
                    icons::icon("branch")
                        .size(px(12.))
                        .text_color(theme::muted()),
                )
                // As wide as the name, up to a long one's cut.
                .child(
                    div()
                        .flex_none()
                        .child(hover::name("name", text.to_owned()).max_w(px(240.))),
                )
                .child(
                    icons::icon("chevron")
                        .size(px(11.))
                        .text_color(theme::faint()),
                )
                .on_click(cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                    if let Some(n) = this.creating.as_mut() {
                        n.menu = None;
                        n.focus = if n.focus == focus {
                            Focus::Title
                        } else {
                            focus
                        };
                        n.target_at = 0;
                        n.reset_field();
                        cx.notify();
                    }
                }))
        };
        let branches = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .child(branch("create-source", Focus::Source, &n.source))
                    .children(source_list),
            )
            .child(
                icons::icon("arrow-right")
                    .flex_none()
                    .size(px(13.))
                    .text_color(theme::faint()),
            )
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .child(branch("create-target-field", Focus::Target, &n.target))
                    .children(target_list),
            )
            .child(self.render_merge_state(n));
        if let Some(iid) = n.existing {
            return Some(self.render_existing(iid, branches, open_acts, cx));
        }
        let untitled = n.error.as_deref() == Some(NO_TITLE);
        let title = div()
            .id("create-title")
            .cursor_text()
            .text_size(px(tokens::FONT_SIZE_DISPLAY))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(px(32.))
            .text_color(theme::text())
            // It is the title whether it has the keyboard or not: as bright (Design).
            .child(
                match typing && n.focus == Focus::Title || n.title.is_empty() {
                    true => n.area.field(
                        &n.title,
                        typing && n.focus == Focus::Title,
                        "Title",
                        true,
                        area_of,
                        cx,
                    ),
                    false => div().child(n.title.clone()),
                },
            )
            .on_click(focus_on(Focus::Title));
        // The description's editor: Write | Preview and the template at its head, the field, the helpers at its foot.
        let set_preview = |preview: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(n) = this.creating.as_mut() {
                    n.preview = preview;
                }
                cx.notify();
            })
        };
        let template = n
            .templates
            .iter()
            .find(|(_, text)| *text == n.started)
            .map(|(name, _)| template_name(name).to_owned());
        let template_chip = (!n.templates.is_empty()).then(|| {
            let open = n.menu == Some(Menu::Templates);
            let said = match &template {
                Some(name) => format!("Template: {name}"),
                None => "Template".to_owned(),
            };
            let name = template.as_ref().map(|name| {
                (
                    said.len() - name.len()..said.len(),
                    gpui::HighlightStyle {
                        color: Some(theme::text().into()),
                        font_weight: Some(FontWeight::MEDIUM),
                        ..Default::default()
                    },
                )
            });
            div()
                .id("create-templates")
                .flex_none()
                .h(px(26.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(tokens::RADIUS_SM))
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(if open {
                    theme::text()
                } else {
                    theme::secondary()
                })
                .when(open, |s| s.bg(theme::overlay(7)))
                .hover(|s| s.bg(theme::overlay(4)))
                .cursor_pointer()
                .child(icons::icon("file").size(px(13.)))
                .child(gpui::StyledText::new(said).with_highlights(name))
                .child(
                    icons::icon("chevron")
                        .size(px(11.))
                        .text_color(theme::faint()),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_create_menu(Menu::Templates, cx)
                }))
        });
        // Where the words came from when no template says it: the commit's message, the agent, a kept draft.
        let source = n
            .started_from
            .clone()
            .filter(|_| template.is_none() && !n.description.is_empty());
        let on_description = typing && n.focus == Focus::Description && !n.preview;
        let body: AnyElement = if n.preview {
            if n.description.trim().is_empty() {
                div()
                    .text_color(theme::faint())
                    .child("Nothing to preview")
                    .into_any_element()
            } else {
                markdown::body(
                    &n.description,
                    true,
                    "create-preview",
                    look.base.as_deref(),
                    look.selecting.clone(),
                    cx,
                )
            }
        } else {
            // Markdown's source in the code face, the placeholder in the interface's. Without the keyboard a template's
            // own lines stand back, as what they are: what to write there.
            div()
                .when(!n.description.is_empty(), |s| {
                    s.font_family(theme::code_font())
                })
                .line_height(px(22.))
                .child(match on_description || n.description.is_empty() {
                    true => n.area.field(
                        &n.description,
                        on_description,
                        "What it changes and why",
                        true,
                        area_of,
                        cx,
                    ),
                    false => div().child(resting(&n.description, &n.started)),
                })
                .into_any_element()
        };
        let helpers = [
            Some(Helper::Bold),
            Some(Helper::Code),
            Some(Helper::Link),
            Some(Helper::Bullet),
            None,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, helper)| {
            let (icon, tip) = helper.map_or(("at-sign", "Mention someone  @"), helper_look);
            components::icon_button(("create-helper", i), icon, Size::Row)
                .text_color(theme::faint())
                .tip(keys::text(tip).into_owned())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.description_helper(helper);
                    cx.notify();
                }))
        });
        let editor = div()
            .relative()
            .flex()
            .flex_col()
            .rounded(px(tokens::RADIUS_LG))
            .border_1()
            .border_color(if on_description {
                theme::focus()
            } else {
                theme::island_border()
            })
            .bg(theme::overlay(2))
            .child(
                div()
                    .h(px(40.))
                    .pl(px(10.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(theme::island_border())
                    .child(
                        artoo_ui_kit::controls::group()
                            .child(
                                chip("create-write", "Write", !n.preview)
                                    .on_click(set_preview(false)),
                            )
                            .child(
                                chip("create-preview", "Preview", n.preview)
                                    .on_click(set_preview(true)),
                            ),
                    )
                    .child(div().flex_1())
                    .children(source.map(|from| {
                        div()
                            .text_size(px(tokens::FONT_SIZE_SMALL))
                            .text_color(theme::faint())
                            .child(capitalized(&from))
                    }))
                    .children(
                        template_chip
                            .map(|chip| div().relative().child(chip).children(template_menu)),
                    ),
            )
            .child(
                div()
                    .id("create-description")
                    .min_h(px(230.))
                    .px(px(16.))
                    .py(px(14.))
                    .cursor_text()
                    .child(body)
                    .on_click(focus_on(Focus::Description)),
            )
            .children(completion)
            .child(
                div()
                    .h(px(38.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .border_t_1()
                    .border_color(theme::island_border())
                    .children(helpers)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(tokens::FONT_SIZE_SMALL))
                            .text_color(theme::faint())
                            .child("Markdown"),
                    ),
            );

        // The column: a section a head and its rows, a hairline under each but the last (Design's `.psec`).
        let section = |head: &'static str, rows: Vec<AnyElement>, last: bool| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .py(px(14.))
                .when(!last, |s| {
                    s.border_b_1().border_color(theme::island_border())
                })
                .child(
                    div()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .text_size(px(tokens::FONT_SIZE_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::muted())
                        .child(head),
                )
                .child(div().flex().flex_col().gap(px(2.)).children(rows))
        };
        // Reviewers (#190): a field that searches the project's members, its list under it; those chosen under the
        // field, the likely ones not chosen (the code owners) one click away under Suggested.
        let searching = n.focus == Focus::Reviewers;
        let reviewer_field = if searching {
            side_field(
                "create-reviewers",
                "users",
                // clip: a field being typed in scrolls with its caret.
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(n.area.field(
                        &n.reviewer_query,
                        typing,
                        "Search the project's members",
                        false,
                        area_of,
                        cx,
                    ))
                    .into_any_element(),
                true,
            )
            .when(typing, |s| s.border_color(theme::focus()))
            .cursor_text()
        } else {
            side_field(
                "create-reviewer-add",
                "users",
                div().child("Add reviewers").into_any_element(),
                true,
            )
            .on_click(focus_on(Focus::Reviewers))
        };
        let choices = self.reviewer_choices();
        let typed = n.reviewer_query.trim().to_lowercase();
        // Under the field while a few rows fit there, else over it; never over the field itself, which shows what
        // is typed (#190).
        let (over, under) = n.reviewer_room.get();
        let up = under < px(120.) && over > under;
        let room = if up { over } else { under };
        let member_list =
            (searching && !choices.is_empty()).then(|| {
                let list =
                    div()
                        .id("create-members")
                        .w(px(n.widths.width("create-reviewers").max(220.)))
                        .max_h(px(260.).min(room.max(px(80.))))
                        .overflow_y_scroll()
                        .track_scroll(&n.reviewer_scroll)
                        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                        .p(px(4.))
                        .rounded(px(tokens::RADIUS_MD))
                        .border_1()
                        .border_color(theme::float_ring())
                        .bg(theme::floating())
                        .shadow(theme::shadow(4))
                        .text_size(px(tokens::FONT_SIZE_BODY))
                        .children(choices.into_iter().enumerate().map(
                            |(i, (login, name, added))| {
                                let shown = if name.is_empty() { login.clone() } else { name };
                                let pick = login.clone();
                                div()
                                    .id(("create-member", i))
                                    .px(px(8.))
                                    .h(px(artoo_ui_kit::height::ROW))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .rounded(px(ROW_RADIUS))
                                    .cursor_pointer()
                                    .when(i == n.reviewer_at, |s| s.bg(theme::selected()))
                                    .hover(|s| s.bg(theme::hover()))
                                    .child(discussion::avatar(&shown, false, 18.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .children(matched(&shown, &typed)),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(tokens::FONT_SIZE_CAPTION))
                                            .text_color(theme::faint())
                                            .font_family(if added {
                                                theme::ui_font()
                                            } else {
                                                theme::code_font()
                                            })
                                            .child(if added {
                                                "added".to_owned()
                                            } else {
                                                format!("@{login}")
                                            }),
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.toggle_reviewer(&pick);
                                        cx.notify();
                                    }))
                            },
                        ));
                let (at, corner, by) = match up {
                    true => (div().top_0(), gpui::Anchor::BottomLeft, px(-4.)),
                    false => (div().bottom_0(), gpui::Anchor::TopLeft, px(4.)),
                };
                at.absolute().left_0().size_0().child(
                    gpui::deferred(
                        gpui::anchored()
                            .anchor(corner)
                            .offset(gpui::point(px(0.), by))
                            .snap_to_window_with_margin(px(8.))
                            .child(list),
                    )
                    .with_priority(1),
                )
            });
        let room_of = n.reviewer_room.clone();
        let measure_room = gpui::canvas(
            move |bounds, window, _| {
                let margin = px(12.);
                let room = (
                    bounds.top() - margin,
                    window.viewport_size().height - bounds.bottom() - margin,
                );
                if room_of.replace(room) != room {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        // A person: the face, the name with why they are likely under it, and a button that adds or removes them.
        let person = |id: (&'static str, usize), login: &str, why: Option<String>, chosen: bool| {
            let name = self.reviewer_name(login);
            let who = login.to_owned();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_h(px(34.))
                .child(discussion::avatar(&name, false, 18.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            hover::cut(
                                ("create-person-name", id.1 * 2 + chosen as usize),
                                name.clone(),
                            )
                            .text_color(theme::body())
                            .line_height(px(17.)),
                        )
                        .children(why.map(|why| {
                            hover::cut(("create-person-why", id.1 * 2 + chosen as usize), why)
                                .text_size(px(11.5))
                                .text_color(theme::faint())
                                .line_height(px(15.))
                        })),
                )
                .child(
                    components::icon_button(id, if chosen { "x" } else { "plus" }, Size::Row)
                        .bg(theme::overlay(3))
                        .border_1()
                        .border_color(theme::border())
                        .tip(format!("{} {name}", if chosen { "Remove" } else { "Add" }))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.toggle_reviewer(&who);
                            cx.notify();
                        })),
                )
                .into_any_element()
        };
        let mut reviewers = vec![
            div()
                .relative()
                .child(n.widths.measure("create-reviewers"))
                .child(reviewer_field)
                .child(measure_room)
                .children(member_list)
                .into_any_element(),
        ];
        let why = |login: &String| {
            (n.owners.iter().find(|(owner, _)| owner == login)).map(|(_, why)| why.clone())
        };
        reviewers.extend(
            n.reviewers
                .iter()
                .enumerate()
                .map(|(i, login)| person(("create-reviewer", i), login, why(login), true)),
        );
        let likely = n.likely();
        if !likely.is_empty() {
            reviewers.push(
                div()
                    .mt(px(4.))
                    .mb(px(2.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .text_color(theme::faint())
                    .child("Suggested")
                    .into_any_element(),
            );
            reviewers.extend(likely.into_iter().enumerate().map(|(i, (login, why))| {
                person(("create-suggested", i), &login, Some(why), false)
            }));
        }

        // Labels and Milestone: a row each, its list under it.
        // Still being read: a bar where the value will be, not "No labels in this project".
        let reading = |id: &'static str| {
            motion::breathe(
                id,
                div()
                    .w(px(90.))
                    .h(px(10.))
                    .rounded(px(4.))
                    .bg(theme::hover()),
            )
        };
        let quiet = |said: &'static str| div().child(said).into_any_element();
        let labels = if n.labels.is_empty() && !n.lists_read {
            reading("create-labels-loading")
        } else if n.labels.is_empty() {
            quiet(if n.all_labels.is_empty() {
                "No labels in this project"
            } else {
                "Add labels"
            })
        } else {
            div()
                .flex()
                .gap(px(6.))
                .children((n.labels.iter()).map(|name| components::tag(name.clone())))
                .into_any_element()
        };
        let milestone = match n
            .milestone
            .and_then(|id| n.milestones.iter().find(|m| m.id == id))
        {
            Some(m) => hover::cut("create-milestone-title", m.title.clone())
                .text_color(theme::text())
                .into_any_element(),
            None if !n.lists_read => reading("create-milestone-loading"),
            None => quiet(if n.milestones.is_empty() {
                "No open milestones"
            } else {
                "No milestone"
            }),
        };
        let (mut labels_menu, mut milestone_menu) = (None, None);
        match side_menu {
            Some((Menu::Labels, menu)) => labels_menu = Some(menu),
            Some((_, menu)) => milestone_menu = Some(menu),
            None => {}
        }
        let open = |menu: Menu| n.menu == Some(menu);
        // The list floats from the row, measured for its width.
        let labels = vec![
            side_field("create-labels", "tag", labels, open(Menu::Labels))
                .child(n.widths.measure("create-labels"))
                .children(labels_menu)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_create_menu(Menu::Labels, cx)
                }))
                .into_any_element(),
        ];
        // The list floats from the row, measured for its width.
        let milestone = vec![
            side_field("create-milestone", "flag", milestone, open(Menu::Milestone))
                .child(n.widths.measure("create-milestone"))
                .children(milestone_menu)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_create_menu(Menu::Milestone, cx)
                }))
                .into_any_element(),
        ];

        // When it merges: what the host does with it.
        let option = |id: &'static str, on: bool, said: &'static str| {
            div()
                .id(id)
                .h(px(26.))
                .flex()
                .items_center()
                .gap(px(9.))
                .cursor_pointer()
                .text_color(theme::body())
                .child(components::checkbox(on))
                .child(said)
        };
        let mut options = vec![
            option("create-draft", n.draft, "Start as a draft")
                .tip(keys::text("Draft  ⌘D").into_owned())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(n) = this.creating.as_mut() {
                        n.draft = !n.draft;
                    }
                    cx.notify();
                }))
                .into_any_element(),
            option("create-delete", n.delete_branch, "Delete the branch")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(n) = this.creating.as_mut() {
                        n.delete_branch = !n.delete_branch;
                    }
                    cx.notify();
                }))
                .into_any_element(),
        ];
        // GitHub squashes when merging, not when opening.
        if !github {
            options.push(
                option("create-squash", n.squash, "Squash the commits")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(n) = this.creating.as_mut() {
                            n.squash = !n.squash;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let main = div()
            .id("create-form")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(40.))
            .pt(px(28.))
            .pb(px(40.))
            .child(
                div()
                    .max_w(px(760.))
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(branches)
                            .child(title)
                            // Its own mistake right under it (Design round 95); the host's stays under the form.
                            .children(untitled.then(|| components::mistake(NO_TITLE))),
                    )
                    .child(editor)
                    .children(n.error.clone().filter(|_| !untitled).map(|e| {
                        div()
                            .text_size(px(tokens::FONT_SIZE_SMALL))
                            .text_color(theme::removed())
                            .child(e)
                    })),
            );
        let side = div()
            .id("create-side")
            .w(px(300.))
            .flex_none()
            .min_h_0()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(theme::island_border())
            .px(px(16.))
            .pt(px(4.))
            .child(section("Reviewers", reviewers, false))
            .child(section("Labels", labels, false))
            .child(section("Milestone", milestone, false))
            .child(section("When it merges", options, true));
        Some(
            div()
                .id("create-page")
                .flex_1()
                .min_h_0()
                .flex()
                .text_size(px(tokens::FONT_SIZE_BODY))
                .child(main)
                .child(side),
        )
    }
}

/// A row of the column that opens something (round 71): its glyph, what it holds, a chevron; `boxed` while it is open,
/// or always for the one that asks first (Reviewers).
fn side_field(
    id: &'static str,
    icon: &'static str,
    holds: AnyElement,
    boxed: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .relative()
        .h(px(30.))
        .px(px(8.))
        .mx(px(-8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(if boxed {
            theme::border().into()
        } else {
            gpui::transparent_black()
        })
        .when(boxed, |s| s.bg(theme::overlay(3)))
        .hover(|s| s.bg(theme::overlay(4)))
        .cursor_pointer()
        .text_size(px(tokens::FONT_SIZE_BODY))
        .text_color(if boxed {
            theme::text()
        } else {
            theme::secondary()
        })
        .child(icons::icon(icon).flex_none().size(px(14.)))
        .child(div().flex_1().min_w_0().overflow_hidden().child(holds))
        .child(
            icons::icon("chevron")
                .flex_none()
                .size(px(12.))
                .text_color(theme::faint()),
        )
}

/// `said` with its first letter a capital: "from the commit's message" as a caption.
fn capitalized(said: &str) -> String {
    let mut letters = said.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A branch's name in the list, cut in its middle, the letters `typed` (lower case) bold (Design round 87, E1).
fn branch_name(id: (&'static str, usize), name: &str, typed: &str) -> gpui::Stateful<gpui::Div> {
    let lower = name.to_lowercase();
    let at = (lower.len() == name.len() && !typed.is_empty())
        .then(|| lower.find(typed))
        .flatten();
    let Some(at) = at else {
        return hover::name(id, name.to_owned());
    };
    let mark = gpui::HighlightStyle {
        color: Some(theme::text().into()),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let shown =
        gpui::StyledText::new(name.to_owned()).with_highlights([(at..at + typed.len(), mark)]);
    hover::name_with(id, name.to_owned(), shown)
}

/// Of the project's `members` (username, name), `me` left out, each with whether it is `chosen` already: while
/// nothing is `typed`, everyone by name, the list scrolling (#190); else eight at most that it finds by username or
/// name.
fn members_for(
    members: &[(String, String)],
    me: Option<&str>,
    typed: &str,
    chosen: &[String],
) -> Vec<(String, String, bool)> {
    let typed = typed.trim().to_lowercase();
    let others = (members.iter()).filter(|(login, _)| Some(login.as_str()) != me);
    let row =
        |(login, name): &(String, String)| (login.clone(), name.clone(), chosen.contains(login));
    if typed.is_empty() {
        let mut everyone: Vec<_> = others.map(row).collect();
        everyone.sort_by_cached_key(|(login, name, _)| {
            (if name.is_empty() { login } else { name }).to_lowercase()
        });
        return everyone;
    }
    others
        .filter(|(login, name)| {
            login.to_lowercase().contains(&typed) || name.to_lowercase().contains(&typed)
        })
        .take(8)
        .map(row)
        .collect()
}

/// `text` with the part that matches `typed` (lower case) in bold: `Junip**er** Hale`.
fn matched(text: &str, typed: &str) -> Vec<AnyElement> {
    let lower = text.to_lowercase();
    // A name whose lower case changes its length is shown whole.
    let at = (lower.len() == text.len() && !typed.is_empty())
        .then(|| lower.find(typed))
        .flatten();
    match at {
        Some(at) => vec![
            div().child(text[..at].to_owned()).into_any_element(),
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(theme::text())
                .child(text[at..at + typed.len()].to_owned())
                .into_any_element(),
            div()
                .child(text[at + typed.len()..].to_owned())
                .into_any_element(),
        ],
        None => vec![div().child(text.to_owned()).into_any_element()],
    }
}

/// The form's fields as one of the tab's inputs: its keys read the branches (`Branches` in `services`); what
/// they ask of the tab comes to it as `Event::Create`. ↑ ↓ are its own while the description types.
pub fn input(requests: Entity<Requests>, services: Rc<Services>) -> Input {
    let (open, key, selected, caret) = (
        requests.downgrade(),
        requests.downgrade(),
        requests.downgrade(),
        requests.downgrade(),
    );
    Input {
        id: INPUT,
        open: Rc::new(move |cx| {
            open.upgrade()
                .is_some_and(|rq| rq.read(cx).creating.is_some())
        }),
        key: Rc::new(move |event, _, cx| {
            let Some(branches) = services.get::<Rc<dyn Branches>>().map(|b| b.list(cx)) else {
                return Typed::Kept;
            };
            key.update(cx, |rq, cx| {
                if let Some(asked) = rq.create_key(event, &branches, cx) {
                    cx.emit(Event::Create(asked));
                }
            })
            .ok();
            Typed::Kept
        }),
        left: Rc::new(|_| {}),
        selected: Rc::new(move |cx| {
            let rq = selected.upgrade()?;
            let rq = rq.read(cx);
            let n = rq.creating.as_ref()?;
            n.area.edit.selected_text().map(str::to_owned)
        }),
        caret: Rc::new(move |cx: &App| {
            caret
                .upgrade()
                .is_some_and(|rq| rq.read(cx).typing_description())
        }),
    }
}

/// What a row of the Labels or Milestone list does when picked.
#[derive(Clone)]
enum SidePick {
    Label(String),
    Milestone(Option<u64>),
}

/// A row of the Labels or Milestone list: its name, whether it is chosen, its due date (a milestone's).
struct SideRow {
    name: String,
    on: bool,
    end: Option<String>,
    pick: SidePick,
}

/// The open Labels or Milestone list's rows, those whose name holds what the filter has.
fn side_rows(n: &NewRequest) -> Vec<SideRow> {
    let typed = n.filter.trim().to_lowercase();
    let fits = |name: &str| typed.is_empty() || name.to_lowercase().contains(&typed);
    match n.menu {
        Some(Menu::Labels) => (n.all_labels.iter())
            .filter(|l| fits(&l.name))
            .map(|l| SideRow {
                name: l.name.clone(),
                on: n.labels.contains(&l.name),
                end: None,
                pick: SidePick::Label(l.name.clone()),
            })
            .collect(),
        Some(Menu::Milestone) => {
            std::iter::once(SideRow {
                name: "No milestone".to_owned(),
                on: n.milestone.is_none(),
                end: None,
                pick: SidePick::Milestone(None),
            })
            .chain(n.milestones.iter().map(|m| SideRow {
                name: m.title.clone(),
                on: n.milestone == Some(m.id),
                end:
                    m.due.as_deref().map(|day| {
                        format!("due {}", month_day(day).unwrap_or_else(|| day.to_owned()))
                    }),
                pick: SidePick::Milestone(Some(m.id)),
            }))
            .filter(|row| fits(&row.name))
            .collect()
        }
        _ => Vec::new(),
    }
}

/// What a template asks for, from its headings: "What, why, how to test".
fn template_gist(text: &str) -> Option<String> {
    let heads: Vec<&str> = (text.lines())
        .filter_map(|l| l.trim_start().strip_prefix('#'))
        .map(|h| h.trim_start_matches('#').trim())
        .filter(|h| !h.is_empty())
        .take(3)
        .collect();
    let (first, rest) = heads.split_first()?;
    let mut gist = (*first).to_owned();
    for head in rest {
        let mut letters = head.chars();
        if let Some(c) = letters.next() {
            gist.push_str(", ");
            gist.extend(c.to_lowercase().chain(letters));
        }
    }
    Some(gist)
}

/// What the owner of a CODEOWNERS pattern has of it, in words: `Owns docs/`.
fn owns(pattern: &str) -> String {
    match pattern.trim_start_matches('/') {
        "" | "*" | "**" => "Code owner".to_owned(),
        place => format!("Owns {place}"),
    }
}

/// Who reviewed the last of your merged requests `past` (`LAST` at most, newest first), the most often first, and how
/// many were looked at.
fn reviewed(past: &[Mr], me: &str) -> (Vec<(String, usize)>, usize) {
    let last = &past[..past.len().min(LAST)];
    let mut counts: Vec<(String, usize)> = Vec::new();
    for login in last.iter().flat_map(|m| &m.reviewers).filter(|l| *l != me) {
        match counts.iter_mut().find(|(l, _)| l == login) {
            Some((_, n)) => *n += 1,
            None => counts.push((login.clone(), 1)),
        }
    }
    counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    (counts, last.len())
}

/// The tip of branch `name`: origin's, or this Mac's where origin has none.
fn tip_of(branches: &[BranchRef], name: &str) -> Option<Oid> {
    remote_tip(branches, name).or_else(|| {
        (branches.iter())
            .find(|b| b.kind == RefKind::Local && b.name == name)
            .map(|b| b.tip)
    })
}

/// The description while it has no keyboard: its headings quiet, the lines of its `template` still as they came faint
/// and in the interface's face — hints, not your words —, what you wrote as it is.
fn resting(text: &str, template: &str) -> gpui::StyledText {
    let hints: Vec<&str> = (template.lines().map(str::trim))
        .filter(|l| !l.is_empty())
        .collect();
    let runs = (text.split_inclusive('\n'))
        .map(|line| {
            let said = line.trim();
            let (face, color) = match said {
                _ if said.starts_with('#') => (theme::code_font(), theme::muted()),
                _ if hints.contains(&said) => (theme::ui_font(), theme::faint()),
                _ => (theme::code_font(), theme::body()),
            };
            gpui::TextRun {
                len: line.len(),
                font: gpui::font(face),
                color: color.into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            }
        })
        .collect();
    gpui::StyledText::new(text.to_owned()).with_runs(runs)
}

/// The filter at the head of an open list: the words typed, a hairline under it.
fn menu_filter(
    n: &NewRequest,
    typing: bool,
    placeholder: &'static str,
    cx: &mut Context<Requests>,
) -> gpui::Div {
    div()
        .flex_none()
        .h(px(32.))
        .px(px(8.))
        .mb(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(theme::island_border())
        .child(
            icons::icon("search")
                .flex_none()
                .size(px(14.))
                .text_color(theme::muted()),
        )
        .child(
            // clip: a field being typed in scrolls with its caret.
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    n.area
                        .field(&n.filter, typing, placeholder, false, area_of, cx),
                ),
        )
}

/// A row's name, cut where it has no room.
fn menu_name(name: String) -> AnyElement {
    hover::cut("label", name).into_any_element()
}

/// What a row says at its end, quiet.
fn quiet_end(said: String) -> gpui::Div {
    div()
        .flex_none()
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::quiet_on_card())
        .child(said)
}

/// A row of a menu that floats from the form (round 71): its lead, its name, what it says at its end, ✓ when chosen;
/// `at` where the keys stand.
fn menu_row(
    id: impl Into<gpui::ElementId>,
    lead: AnyElement,
    label: AnyElement,
    end: Option<gpui::Div>,
    on: bool,
    at: bool,
) -> gpui::Stateful<gpui::Div> {
    // A menu's row (the kit's `row`, as `menu` draws its entries): the one the keys are at is lit.
    artoo_ui_kit::row(id, at)
        .h(px(artoo_ui_kit::height::ROW))
        .gap(px(8.))
        .text_size(px(tokens::FONT_SIZE_BODY))
        .text_color(if at { theme::text() } else { theme::body() })
        .child(
            div()
                .flex_none()
                .w(px(14.))
                .flex()
                .justify_center()
                .text_color(theme::muted())
                .child(lead),
        )
        .child(div().flex_1().min_w_0().child(label))
        .children(end)
        // The tick's room is every row's, so what a row says at its end stays where it is when the tick comes to it
        // (the owner, 2026-12-20).
        .child(div().flex_none().size(px(14.)).children(on.then(|| {
            icons::icon("check")
                .size(px(14.))
                .text_color(theme::muted())
        })))
}

/// A floating menu's box: the floating surface, its hairline and depth.
fn menu_box() -> gpui::Div {
    div()
        .p(px(4.))
        .flex()
        .flex_col()
        .rounded(px(tokens::RADIUS_MD))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow(theme::shadow(4))
}

/// `menu` floating `under` the bottom of the element it is put in, by its `corner` (top left or top right), over what
/// follows: nothing moves when it opens.
fn floating(menu: impl IntoElement, corner: gpui::Anchor, under: f32) -> AnyElement {
    let at = div().absolute().bottom_0().size_0();
    match corner {
        gpui::Anchor::TopRight => at.right_0(),
        _ => at.left_0(),
    }
    .child(
        gpui::deferred(
            gpui::anchored()
                .anchor(corner)
                .offset(gpui::point(px(0.), px(under)))
                .snap_to_window_with_margin(px(8.))
                .child(menu),
        )
        .with_priority(1),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_pushes_a_branch_origin_has_not_all_of() {
        let at = |n: u8| Oid::from_bytes(&[n; 20]).unwrap();
        let branch = |name: &str, kind: RefKind, tip: u8| BranchRef {
            name: name.to_owned(),
            refname: String::new(),
            kind,
            tip: at(tip),
            time: 0,
            is_head: false,
        };
        let list = [
            branch("fix", RefKind::Local, 2),
            branch("origin/fix", RefKind::Remote, 1),
            branch("same", RefKind::Local, 3),
            branch("origin/same", RefKind::Remote, 3),
            branch("here", RefKind::Local, 4),
        ];
        assert!(unpushed(&list, "fix"));
        assert!(!unpushed(&list, "same"));
        // Only on this Mac is `local_only`, not this.
        assert!(!unpushed(&list, "here"));
    }

    #[test]
    fn a_template_says_what_it_asks_for_from_its_headings() {
        assert_eq!(
            template_gist("## What\n\n## Why\n\n## How to test\n").as_deref(),
            Some("What, why, how to test")
        );
        assert_eq!(
            template_gist("# Release\n\n### Version\n## Changes\n## Notes\n").as_deref(),
            Some("Release, version, changes")
        );
        assert_eq!(template_gist("Plain words, no heading\n"), None);
    }

    #[test]
    fn the_templates_come_from_the_hosts_place_default_first() {
        let files = |dir: &str| match dir {
            ".gitlab/merge_request_templates" => vec![
                "Bug.md".to_owned(),
                "default.md".to_owned(),
                "notes.txt".to_owned(),
            ],
            "docs" => vec!["PULL_REQUEST_TEMPLATE.md".to_owned()],
            ".github/PULL_REQUEST_TEMPLATE" => vec!["release.md".to_owned()],
            _ => Vec::new(),
        };
        let file = |path: &str| Some(format!("text of {path}"));
        let names = |list: Vec<(String, String)>| -> Vec<String> {
            list.into_iter().map(|(n, _)| n).collect()
        };
        assert_eq!(
            names(templates(false, file, files)),
            ["default.md", "Bug.md"]
        );
        assert_eq!(
            templates(false, file, files)[0].1,
            "text of .gitlab/merge_request_templates/default.md"
        );
        assert_eq!(
            names(templates(true, file, files)),
            ["PULL_REQUEST_TEMPLATE.md", "release.md"]
        );
        assert!(templates(false, file, |_| Vec::new()).is_empty());
        assert_eq!(template_name("Default.md"), "Default");
    }

    #[test]
    fn the_likely_reviewers_are_who_reviewed_your_last_requests() {
        let past = |names: &[&[&str]]| -> Vec<Mr> {
            (names.iter())
                .map(|names| Mr {
                    reviewers: names.iter().map(|n| n.to_string()).collect(),
                    ..Default::default()
                })
                .collect()
        };
        let six = past(&[
            &["ember"],
            &["kestrel", "you"],
            &["kestrel"],
            &[],
            &["kestrel", "ember"],
            &["wren"],
        ]);
        // The last five, you left out, the most often first.
        assert_eq!(
            reviewed(&six, "you"),
            (vec![("kestrel".to_owned(), 3), ("ember".to_owned(), 2)], 5)
        );
        assert_eq!(reviewed(&past(&[&["wren"]]), "you").1, 1);
        assert_eq!(owns("/docs/"), "Owns docs/");
        assert_eq!(owns("*"), "Code owner");
    }

    #[test]
    fn reviewers_are_found_among_the_members_by_name_or_username() {
        let members: Vec<(String, String)> = [
            ("juniper", "Juniper Hale"),
            ("ember", "Ember Lind"),
            ("kestrel", "Kestrel Okafor"),
            ("you", "You"),
        ]
        .iter()
        .map(|(l, n)| (l.to_string(), n.to_string()))
        .collect();
        let found =
            |typed: &str, chosen: &[String]| members_for(&members, Some("you"), typed, chosen);
        // Nothing typed: everyone but you, by name.
        let everyone: Vec<String> = found("  ", &["kestrel".to_owned()])
            .into_iter()
            .map(|(login, _, chosen)| format!("{login}{}", if chosen { " ✓" } else { "" }))
            .collect();
        assert_eq!(everyone, ["ember", "juniper", "kestrel ✓"]);
        // By name, in any case; one already chosen says so; you are never offered.
        assert_eq!(
            found("ER", &["ember".to_owned()]),
            [
                ("juniper".to_owned(), "Juniper Hale".to_owned(), false),
                ("ember".to_owned(), "Ember Lind".to_owned(), true),
            ]
        );
        assert_eq!(found("kest", &[]).len(), 1);
        assert!(found("you", &[]).is_empty());
    }
}
