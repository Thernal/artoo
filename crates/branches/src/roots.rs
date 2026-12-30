//! What the Branches list reads for its rows and previews (#72): each branch's facts, which remotes are open, the
//! working tree's files — each read the history's own task —; and its rows, in the order it shows them.

use crate::history::History;
use artoo_core::git::{BranchRef, ChangeKind, DiffSettings, RefKind, Repo};
use artoo_core::rank;
use artoo_ui_kit::motion::{self, Folds, Marks};
use artoo_ui_kit::room::Heights;
use gpui::{Context, Task};
use std::collections::{BTreeMap, HashMap, HashSet};

pub use artoo_branches_api::BranchRow;

/// A branch, as its row and preview say it.
#[derive(Clone)]
pub struct Fact {
    /// When its tip was committed, its subject, its whole message and who wrote it.
    pub time: i64,
    pub summary: String,
    pub message: String,
    pub author: String,
    /// The main line and how far from it: (name, ahead, behind); none for the main line itself.
    pub against: Option<(String, usize, usize)>,
    /// Its upstream, the same way; none when it was never pushed.
    pub tracks: Option<(String, usize, usize)>,
    /// How many commits it holds, for the default branch (Design round 72 A1: "128 · the default branch").
    pub commits: Option<usize>,
    /// A merge brought it into the main line (`Repo::merged_into`).
    pub merged: bool,
}

impl Fact {
    /// What its row counts it against: the main line, or its upstream for the main line itself.
    pub fn counted(&self) -> Option<&(String, usize, usize)> {
        self.against.as_ref().or(self.tracks.as_ref())
    }
}

/// A file of the working tree, for its row and preview.
#[derive(Clone)]
pub struct TreeFile {
    pub change: ChangeKind,
    pub path: String,
    pub added: usize,
    pub removed: usize,
}

#[derive(Default)]
pub struct Roots {
    /// Per refname.
    pub facts: HashMap<String, Fact>,
    facts_task: Option<Task<()>>,
    /// The remotes folded to their name on the Remote tab; the rest show their branches.
    pub shut_remotes: HashSet<String>,
    /// The list's tab (Design round 89, A2).
    pub tab: artoo_branches_api::BranchTab,
    /// How a remote's branches fold, in size and alpha (#110): its toggle's mark, what each fold was last drawn as,
    /// its height then.
    pub remote_motion: Marks,
    pub remote_folds: Folds,
    pub remote_heights: Heights,
    /// The row picked, previewed: by a click, by ↑ ↓, or the one open as you came back.
    pub picked: Option<BranchRow>,
    /// The new requests' kept drafts (#222), the last kept first: their own group above the branches.
    pub drafts: Vec<artoo_core::request_drafts::Kept>,
    /// The working tree's files as last read, with the fingerprint they were read at.
    pub tree: Option<(u64, Vec<TreeFile>)>,
    tree_task: Option<Task<()>>,
    /// The merged requests by their source branch: its head when it was merged, the request's number (a squash leaves
    /// no trace git sees).
    pub merged_by: HashMap<String, (String, u64)>,
    /// A new branch being named in the preview (Design round 72 A1, New branch from here).
    pub naming: Option<Naming>,
}

/// The name typed for a new branch from branch `from`'s tip; `said` is why the last one was refused.
pub struct Naming {
    pub from: usize,
    pub text: String,
    pub area: artoo_ui_kit::input::Area,
    pub said: Option<String>,
}

impl History {
    /// Starts naming a new branch from branch `from`'s tip.
    pub fn start_naming(&mut self, from: usize) {
        self.roots.naming = Some(Naming {
            from,
            text: String::new(),
            area: artoo_ui_kit::input::Area::default(),
            said: None,
        });
    }

    /// The name typed for it, made a branch: none checked out, the list re-read and the new one picked. A name taken
    /// or refused stays in the field with git's reason under it.
    pub fn create_named(&mut self, cx: &mut Context<Self>) -> bool {
        let (Some(n), Some(root)) = (self.roots.naming.as_mut(), self.root.clone()) else {
            return false;
        };
        let name = n.text.trim().to_owned();
        let Some(tip) = self.branches.get(n.from).map(|b| b.tip) else {
            return false;
        };
        if name.is_empty() {
            return false;
        }
        if let Some(why) = refused(&self.branches, &name) {
            n.said = Some(why);
            cx.notify();
            return false;
        }
        let made = Repo::open(&root).and_then(|repo| repo.create_branch(&name, tip));
        match made {
            Ok(()) => {
                self.roots.naming = None;
                self.made = Some(name);
                self.reload(cx);
                true
            }
            Err(_) => {
                n.said = Some(format!("Git could not make a branch called {name}"));
                cx.notify();
                false
            }
        }
    }

    /// Local branch `ix` is merged and done with: a merge brought it in, or its request was merged with the commit it is
    /// still at. Never the one checked out, nor the main line.
    pub fn is_merged(&self, ix: usize) -> bool {
        let Some(b) = (self.branches.get(ix)).filter(|b| b.kind == RefKind::Local && !b.is_head)
        else {
            return false;
        };
        let fact = self.roots.facts.get(&b.refname);
        if fact.is_some_and(|f| f.commits.is_some()) {
            return false;
        }
        fact.is_some_and(|f| f.merged) || self.merged_by(ix).is_some()
    }

    /// The request that merged local branch `ix` as it is.
    pub fn merged_by(&self, ix: usize) -> Option<u64> {
        let b = self.branches.get(ix)?;
        let (head, iid) = self.roots.merged_by.get(&b.name)?;
        (*head == b.tip.to_string()).then_some(*iid)
    }

    /// The local branches still going, and those merged: the list's two groups, in the branches' order.
    pub fn local_groups(&self) -> (Vec<usize>, Vec<usize>) {
        (self.branches.iter().enumerate())
            .filter(|(_, b)| b.kind == RefKind::Local)
            .map(|(ix, _)| ix)
            .partition(|ix| !self.is_merged(*ix))
    }

    /// The kept drafts of new requests, read from their store (#222).
    pub fn read_drafts(&mut self) {
        let Some(root) = self.root.as_deref() else {
            return;
        };
        self.roots.drafts = artoo_core::request_drafts::load(root);
        // A draft row picked that is gone: the list picks again.
        if let Some(BranchRow::Draft(ix)) = self.roots.picked
            && ix >= self.roots.drafts.len()
        {
            self.roots.picked = None;
        }
    }

    /// Reads, in the background, when each branch's tip was made and how far it is from the main line.
    pub fn read_facts(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let branches = self.branches.clone();
        self.roots.facts_task = Some(cx.spawn(async move |this, cx| {
            let facts = cx
                .background_executor()
                .spawn(async move {
                    let repo = Repo::open(&root).ok()?;
                    let main = repo.default_branch();
                    let tip = |name: &str| branches.iter().find(|b| b.name == name).map(|b| b.tip);
                    let main_tip = main
                        .as_deref()
                        .and_then(|m| tip(m).or_else(|| tip(&format!("origin/{m}"))));
                    let locals: Vec<git2::Oid> = (branches.iter())
                        .filter(|b| b.kind == RefKind::Local)
                        .map(|b| b.tip)
                        .collect();
                    let merged = main_tip
                        .map(|main| repo.merged_into(main, &locals, 5_000))
                        .unwrap_or_default();
                    let facts: HashMap<String, Fact> = branches
                        .iter()
                        .filter_map(|b| {
                            let commit = repo.commit(b.tip).ok()?;
                            let against = match (b.kind, &main, main_tip) {
                                (RefKind::Remote, ..) => None,
                                (RefKind::Local, Some(m), _) if *m == b.name => None,
                                (RefKind::Local, Some(m), Some(t)) => repo
                                    .ahead_behind(b.tip, t)
                                    .map(|(ahead, behind)| (m.clone(), ahead, behind)),
                                _ => None,
                            };
                            let default = b.kind == RefKind::Local
                                && main.as_deref() == Some(b.name.as_str());
                            let fact = Fact {
                                time: commit.time,
                                summary: commit.summary,
                                message: commit.message.trim().to_owned(),
                                author: commit.author,
                                against,
                                tracks: (b.kind == RefKind::Local)
                                    .then(|| repo.tracking(&b.name))
                                    .flatten(),
                                commits: default
                                    .then(|| repo.commit_count(b.tip, 100_000))
                                    .flatten(),
                                merged: b.kind == RefKind::Local && merged.contains(&b.tip),
                            };
                            Some((b.refname.clone(), fact))
                        })
                        .collect();
                    Some(facts)
                })
                .await;
            this.update(cx, |h, cx| {
                if let Some(facts) = facts {
                    h.roots.facts = facts;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// Reads the working tree's files again when they changed since the last read (`wt`).
    pub fn read_tree(&mut self, settings: DiffSettings, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let (count, hash) = (self.wt.count, self.wt.hash);
        if count == 0 || self.roots.tree.as_ref().is_some_and(|t| t.0 == hash) {
            return;
        }
        self.roots.tree_task = Some(cx.spawn(async move |this, cx| {
            let files = cx
                .background_executor()
                .spawn(async move {
                    let tree = Repo::open(&root)?.working_tree(settings, false)?;
                    anyhow::Ok(
                        tree.files
                            .iter()
                            .map(|f| TreeFile {
                                change: f.change,
                                path: f.path().to_owned(),
                                added: f.added,
                                removed: f.removed,
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .await;
            this.update(cx, |h, cx| {
                if let Ok(files) = files {
                    h.roots.tree = Some((hash, files));
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// A remote's branches listed, or folded to its name; they move as they fold (#110).
    pub fn toggle_remote(&mut self, remote: String, cx: &mut Context<Self>) {
        let key = remote_key(&remote);
        // Open and still, its rows are lines of their own: the fold learns it was open, to move as it shuts.
        let open = !self.roots.shut_remotes.contains(&remote);
        self.roots.remote_folds.shutting(&key, open);
        self.roots.remote_motion.mark(key);
        motion::redraw_after(cx);
        if !self.roots.shut_remotes.remove(&remote) {
            self.roots.shut_remotes.insert(remote);
        }
        cx.notify();
    }
}

/// Why a new branch cannot be called `name`, in plain words; `None` when it can.
fn refused(branches: &[BranchRef], name: &str) -> Option<String> {
    let local = |b: &&BranchRef| b.kind == RefKind::Local;
    if branches.iter().filter(local).any(|b| b.name == name) {
        return Some(format!("A branch called {name} exists"));
    }
    // Git keeps branches as files: `fix` and `fix/fees` cannot both be.
    let under = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|rest| rest.starts_with('/'));
    if let Some(b) =
        (branches.iter().filter(local)).find(|b| under(&b.name, name) || under(name, &b.name))
    {
        return Some(format!("{} exists, so {name} cannot", b.name));
    }
    if name.contains(char::is_whitespace) {
        return Some("A branch's name has no spaces".to_owned());
    }
    (!git2::Reference::is_valid_name(&format!("refs/heads/{name}")) || name.starts_with('-'))
        .then(|| format!("{name} is no name git takes for a branch"))
}

/// Remote `remote`'s fold in the list: its mark, and the key its height is kept by.
pub fn remote_key(remote: &str) -> String {
    format!("remote-{remote}")
}

impl History {
    /// The branches a search lists, by index: a request's fetched head is none of them (#114).
    pub fn listed(&self) -> impl Iterator<Item = (usize, &BranchRef)> {
        self.branches
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind != RefKind::Request)
    }

    /// Branches' rows in the order the list shows them: on the Local tab the working tree, the drafts and the local
    /// branches; on the Remote tab the branches of each remote not folded. A `filter` lists the tab's matching
    /// branches only.
    pub fn rows(&self, filter: &str) -> Vec<BranchRow> {
        let filter = filter.to_lowercase();
        let remote = self.roots.tab == artoo_branches_api::BranchTab::Remote;
        if !filter.trim().is_empty() && remote {
            return rank::rank(
                self.listed().filter(|(_, b)| b.kind == RefKind::Remote),
                &filter,
                |(_, b)| &b.name,
            )
            .into_iter()
            .map(|(ix, _)| BranchRow::Branch(ix))
            .collect();
        }
        if remote {
            return (self.remote_branches().into_iter())
                .filter(|(r, _)| !self.roots.shut_remotes.contains(r))
                .flat_map(|(_, ixs)| ixs.into_iter().map(BranchRow::Branch))
                .collect();
        }
        if !filter.trim().is_empty() {
            let mut out: Vec<BranchRow> = self
                .roots
                .drafts
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    d.title.to_lowercase().contains(filter.trim())
                        || d.source.to_lowercase().contains(filter.trim())
                })
                .map(|(ix, _)| BranchRow::Draft(ix))
                .collect();
            out.extend(
                rank::rank(
                    self.listed().filter(|(_, b)| b.kind == RefKind::Local),
                    &filter,
                    |(_, b)| &b.name,
                )
                .into_iter()
                .map(|(ix, _)| BranchRow::Branch(ix)),
            );
            return out;
        }
        // A group folded (Design round 72 A1) leaves its rows out of the keys' walk too.
        let open = |key: &str| !self.roots.shut_remotes.contains(key);
        let mut out = Vec::new();
        if open(crate::list::TREE) {
            out.push(BranchRow::WorkingTree);
        }
        if open(crate::list::DRAFTS) {
            out.extend((0..self.roots.drafts.len()).map(BranchRow::Draft));
        }
        let (going, merged) = self.local_groups();
        if open(crate::list::LOCAL) {
            out.extend(going.into_iter().map(BranchRow::Branch));
        }
        if open(crate::list::MERGED) {
            out.extend(merged.into_iter().map(BranchRow::Branch));
        }
        out
    }

    /// The tab shown, and how many branches each holds: the local ones, every remote's.
    pub fn tab_counts(&self) -> (artoo_branches_api::BranchTab, usize, usize) {
        let count = |kind: RefKind| self.branches.iter().filter(|b| b.kind == kind).count();
        (
            self.roots.tab,
            count(RefKind::Local),
            count(RefKind::Remote),
        )
    }

    /// The remote branches, by remote.
    pub fn remote_branches(&self) -> BTreeMap<String, Vec<usize>> {
        let mut out: BTreeMap<String, Vec<usize>> = Default::default();
        for (ix, b) in self.branches.iter().enumerate() {
            if b.kind == RefKind::Remote {
                let remote = b.name.split_once('/').map_or("", |(r, _)| r);
                out.entry(remote.to_owned()).or_default().push(ix);
            }
        }
        out
    }

    /// The row Branches selects when nothing is: the working tree with changes, else the branch
    /// checked out.
    pub fn first_row(&self) -> Option<BranchRow> {
        if self.wt.count > 0 {
            return Some(BranchRow::WorkingTree);
        }
        self.branches
            .iter()
            .position(|b| b.is_head)
            .or(self.branch)
            .map(BranchRow::Branch)
    }
}

/// The new branch's name field (Design round 72 A1) as one of the tab's inputs.
pub const NAME_INPUT: &str = "branches.new-branch";

/// The new branch's name field as one of the tab's inputs: ↵ makes the branch, esc lets the name go.
pub fn name_input(history: gpui::Entity<History>) -> artoo_shell_api::Input {
    use artoo_shell_api::Typed;
    use artoo_ui_kit::input::{self, Edit};
    use std::rc::Rc;
    let (open, key, left, selected) = (
        history.downgrade(),
        history.downgrade(),
        history.downgrade(),
        history.downgrade(),
    );
    artoo_shell_api::Input {
        id: NAME_INPUT,
        open: Rc::new(move |cx| {
            open.upgrade()
                .is_some_and(|h| h.read(cx).roots.naming.is_some())
        }),
        key: Rc::new(move |event, _, cx| {
            key.update(cx, |h, cx| {
                let Some(n) = h.roots.naming.as_mut() else {
                    return Typed::Leave;
                };
                match input::edit(&mut n.text, &mut n.area.edit, &event.keystroke, cx) {
                    Edit::Enter { .. } => {
                        if h.create_named(cx) {
                            return Typed::Leave;
                        }
                    }
                    Edit::Escape => {
                        h.roots.naming = None;
                        cx.notify();
                        return Typed::Leave;
                    }
                    Edit::Changed => n.said = None,
                    Edit::Selected | Edit::Ignored => {}
                }
                cx.notify();
                Typed::Kept
            })
            .unwrap_or(Typed::Leave)
        }),
        left: Rc::new(move |cx| {
            left.update(cx, |h, cx| {
                if h.roots.naming.as_ref().is_some_and(|n| n.text.is_empty()) {
                    h.roots.naming = None;
                    cx.notify();
                }
            })
            .ok();
        }),
        selected: Rc::new(move |cx| {
            let h = selected.upgrade()?;
            let h = h.read(cx);
            h.roots
                .naming
                .as_ref()?
                .area
                .edit
                .selected_text()
                .map(str::to_owned)
        }),
        caret: Rc::new(|_| true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_core::request_drafts::Kept;

    fn kept(source: &str, title: &str) -> Kept {
        Kept {
            source: source.into(),
            target: "main".into(),
            title: title.into(),
            ..Default::default()
        }
    }

    #[test]
    fn request_drafts_are_a_group_between_the_working_tree_and_the_branches() {
        let mut h = History::default();
        h.roots.drafts = vec![
            kept("feature/cache", "Cache balances"),
            kept("fix/rounding", ""),
        ];
        assert_eq!(
            h.rows(""),
            [
                BranchRow::WorkingTree,
                BranchRow::Draft(0),
                BranchRow::Draft(1)
            ]
        );
    }

    #[test]
    fn a_filter_finds_a_draft_by_its_title_or_its_branch() {
        let mut h = History::default();
        h.roots.drafts = vec![
            kept("feature/cache", "Cache balances"),
            kept("fix/rounding", ""),
        ];
        assert_eq!(h.rows("balances"), [BranchRow::Draft(0)]);
        assert_eq!(h.rows("ROUNDING"), [BranchRow::Draft(1)]);
        assert!(h.rows("nothing like it").is_empty());
    }
}
