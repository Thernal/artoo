//! Read-only access to a repository: branches, history, commit diffs and the versions of a
//! rewritten branch. Nothing here changes the index, the working tree, refs, reflogs or objects; what Artoo writes is
//! `fetch`'s (refs and objects from the remote, a branch pushed) and `write`'s (staging, a commit, a stash, each on the
//! user's own act).

mod diff;
pub mod fetch;
pub mod file_log;
#[cfg(any(test, feature = "sandbox"))]
pub mod fixture;
pub mod rework;
mod versions;
pub mod write;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod timings;

#[cfg(any(test, feature = "sandbox"))]
pub use diff::Hunk;
pub use diff::{
    ChangeKind, DiffLine, DiffSettings, FileDiff, FileStat, ImageKind, ImageSide, LineKind,
    svg_size,
};
pub use versions::{PairCommit, PairKind, RangePair, Version, VersionDiff};

use anyhow::{Context as _, Result};
use git2::{BranchType, Oid, Repository, Sort};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Where a repository lives on the web: GitLab, GitHub or similar, from its clone URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebRemote {
    /// `https://host/group/project`, without a trailing `.git`.
    pub base: String,
    pub github: bool,
}

impl WebRemote {
    /// `git@host:group/project.git`, `ssh://git@host:port/group/project.git` and
    /// `https://[user@]host/group/project.git` all give `https://host/group/project`.
    pub fn parse(url: &str) -> Option<Self> {
        let url = url.trim();
        let (host, path) = if let Some(rest) = url.split_once("://").map(|(_, r)| r) {
            let rest = rest.rsplit_once('@').map_or(rest, |(_, r)| r);
            let (host, path) = rest.split_once('/')?;
            (host.split(':').next()?, path)
        } else {
            // scp-like: user@host:path
            let rest = url.rsplit_once('@').map_or(url, |(_, r)| r);
            rest.split_once(':')?
        };
        let path = path.trim_matches('/').trim_end_matches(".git");
        if host.is_empty() || !path.contains('/') {
            return None;
        }
        Some(Self {
            base: format!("https://{host}/{path}"),
            github: host.contains("github"),
        })
    }

    pub fn name(&self) -> &'static str {
        if self.github { "GitHub" } else { "GitLab" }
    }

    /// The host it is kept on: `gitlab.example.com`.
    pub fn host(&self) -> &str {
        let rest = self
            .base
            .split_once("://")
            .map_or(self.base.as_str(), |(_, r)| r);
        rest.split('/').next().unwrap_or(rest)
    }

    pub fn commit(&self, sha: &str) -> String {
        if self.github {
            format!("{}/commit/{sha}", self.base)
        } else {
            format!("{}/-/commit/{sha}", self.base)
        }
    }

    /// The page of `path` at revision `sha`, at `line`.
    pub fn blob(&self, sha: &str, path: &str, line: u32) -> String {
        if self.github {
            format!("{}/blob/{sha}/{path}#L{line}", self.base)
        } else {
            format!("{}/-/blob/{sha}/{path}#L{line}", self.base)
        }
    }

    /// Request `iid`'s page.
    pub fn request(&self, iid: u64) -> String {
        if self.github {
            format!("{}/pull/{iid}", self.base)
        } else {
            format!("{}/-/merge_requests/{iid}", self.base)
        }
    }

    /// File `path` at `rev`, a branch, a tag or a commit.
    pub fn file(&self, rev: &str, path: &str) -> String {
        if self.github {
            format!("{}/blob/{rev}/{path}", self.base)
        } else {
            format!("{}/-/blob/{rev}/{path}", self.base)
        }
    }

    /// Folder `path` at `rev`; the whole project when `path` is empty.
    pub fn tree(&self, rev: &str, path: &str) -> String {
        let path = if path.is_empty() {
            String::new()
        } else {
            format!("/{path}")
        };
        if self.github {
            format!("{}/tree/{rev}{path}", self.base)
        } else {
            format!("{}/-/tree/{rev}{path}", self.base)
        }
    }

    /// What `head` changed against `base`: since their merge base, or `direct`ly.
    pub fn compare(&self, base: &str, head: &str, direct: bool) -> String {
        match (self.github, direct) {
            (true, false) => format!("{}/compare/{base}...{head}", self.base),
            (true, true) => format!("{}/compare/{base}..{head}", self.base),
            (false, false) => format!("{}/-/compare/{base}...{head}", self.base),
            (false, true) => format!("{}/-/compare/{base}...{head}?straight=true", self.base),
        }
    }

    /// The anchor a diff's page gives file `path`: GitLab the SHA-1 of the path, GitHub `diff-`
    /// and its SHA-256.
    pub fn file_anchor(&self, path: &str) -> String {
        if self.github {
            use sha2::Digest;
            let hash = sha2::Sha256::digest(path.as_bytes());
            let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            format!("diff-{hex}")
        } else {
            crate::links::path_hash(path)
        }
    }
}

/// A label on a commit: where a branch, a remote branch or a tag points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deco {
    pub name: String,
    pub kind: DecoKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecoKind {
    /// The checked-out branch: shown as `HEAD → name`.
    Head,
    Local,
    Remote,
    Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefKind {
    Local,
    Remote,
    /// A merge request's head fetched for one whose branch is not here (#114): `request_ref`,
    /// never listed with the branches.
    Request,
}

/// Where request `iid`'s head is fetched to: under no remote, so no `fetch --prune` drops it.
pub fn request_ref(iid: u64) -> String {
    format!("refs/artoo/requests/{iid}")
}

#[derive(Clone, Debug)]
pub struct BranchRef {
    /// Short name: `main`, `origin/main`.
    pub name: String,
    /// Full name: `refs/heads/main`.
    pub refname: String,
    pub kind: RefKind,
    pub tip: Oid,
    /// Its last commit's time, seconds since the epoch; 0 where it could not be read.
    pub time: i64,
    pub is_head: bool,
}

/// Branch, tag or commit `name` as the host has it among branches `list`: a remote branch with its remote dropped,
/// a local one pushed under its own name, anything not a branch as it is; why not when it is a branch only on this
/// Mac.
pub fn on_host(list: &[BranchRef], name: &str) -> Result<String, String> {
    let Some(branch) = list.iter().find(|b| b.name == name) else {
        return Ok(name.to_owned());
    };
    if branch.kind == RefKind::Remote {
        return Ok(name.split_once('/').map_or(name, |(_, n)| n).to_owned());
    }
    let pushed = list.iter().any(|b| {
        b.kind == RefKind::Remote && b.name.split_once('/').is_some_and(|(_, n)| n == name)
    });
    if pushed {
        Ok(name.to_owned())
    } else {
        Err(format!("{name} is only on this Mac: push it for a link"))
    }
}

/// Who wrote a line, and in which commit.
#[derive(Clone, Debug)]
pub struct BlameLine {
    pub id: Oid,
    pub author: String,
    pub time: i64,
    pub summary: String,
}

#[derive(Clone, Debug)]
pub struct CommitInfo {
    pub id: Oid,
    pub summary: String,
    pub message: String,
    pub author: String,
    pub email: String,
    /// Author time, seconds since the epoch.
    pub time: i64,
}

/// A branch or a tag, to compare.
#[derive(Clone, Debug)]
pub struct NamedRef {
    pub name: String,
    pub tip: Oid,
    pub tag: bool,
    /// A local branch behind its upstream.
    pub stale: Option<Stale>,
}

/// A local branch its upstream has moved past: comparing against it shows everyone else's work too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    /// `origin/develop`.
    pub upstream: String,
    pub tip: Oid,
    /// Commits the upstream has that the local branch does not.
    pub behind: usize,
}

/// Uncommitted work against `HEAD`.
#[derive(Default)]
pub struct WorkingTree {
    pub files: Vec<FileDiff>,
    /// Per file: `staged`, `partly staged`, `not staged` or `untracked`.
    pub tags: Vec<&'static str>,
    /// Grouped (`working_groups`): how many of the files, first, are what is not staged — the
    /// rest are what is; None otherwise.
    pub unstaged: Option<usize>,
}

/// What the working tree is read from: its staged and not staged changes, apart.
struct WorkingParts<'r> {
    head: Option<git2::Tree<'r>>,
    staged: Vec<FileDiff>,
    unstaged: Vec<FileDiff>,
    unstaged_paths: std::collections::HashSet<String>,
    untracked: std::collections::HashSet<String>,
}

impl WorkingParts<'_> {
    /// What `git status` says of `path`: `untracked`, `partly staged`, `staged` or `not staged`; none for a file
    /// not changed since `HEAD`.
    fn word(&self, path: &str) -> Option<&'static str> {
        match (
            self.staged.iter().any(|s| s.path() == path),
            self.unstaged_paths.contains(path),
            self.untracked.contains(path),
        ) {
            (_, _, true) => Some("untracked"),
            (true, true, _) => Some("partly staged"),
            (true, false, _) => Some("staged"),
            (false, true, _) => Some("not staged"),
            (false, false, _) => None,
        }
    }
}

/// The paths of `diff`'s changes that `keep` keeps.
fn paths_of(diff: &git2::Diff<'_>, keep: impl Fn(git2::Delta) -> bool) -> HashSet<String> {
    diff.deltas()
        .filter(|d| keep(d.status()))
        .filter_map(|d| {
            let path = d.new_file().path().or(d.old_file().path())?;
            Some(path.to_string_lossy().into_owned())
        })
        .collect()
}

/// The working tree's diff options: new files with their content.
fn working_options(settings: DiffSettings) -> git2::DiffOptions {
    let mut o = diff::options(settings);
    o.include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    o
}

pub struct Comparison {
    pub files: Vec<FileDiff>,
    /// Where the comparison starts: the base itself or its merge base with the head.
    pub start: Oid,
    /// Commits the head has beyond `start`.
    pub commits: usize,
}

pub struct Repo {
    inner: Repository,
}

/// What a look at the working tree found (`Repo::working_look`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkingLook {
    /// How many paths differ from `HEAD`.
    pub count: usize,
    /// A fingerprint of them, their status, size and modification time: an edit changes it.
    pub hash: u64,
    /// A fingerprint of what Code's tree and its first page show: the paths new, deleted or of another kind, what
    /// git ignores, the README and `HEAD`. An edit to any other file leaves it.
    pub listing: u64,
}

/// The statuses that change which files there are.
const LISTED: git2::Status = git2::Status::WT_NEW
    .union(git2::Status::WT_DELETED)
    .union(git2::Status::WT_TYPECHANGE)
    .union(git2::Status::IGNORED)
    .union(git2::Status::INDEX_NEW)
    .union(git2::Status::INDEX_DELETED);

/// Of an index entry's mode: the bits that say its kind, a link's and a submodule's.
const KIND: u32 = 0o170000;
const LINK: u32 = 0o120000;
const SUBMODULE: u32 = 0o160000;

/// How many commits, newest first, `Repo::last_commit_of` looks through before it gives up on a file not touched
/// in that many: every file opened reads it.
pub const LAST_COMMIT_WALK: usize = 5_000;

impl Repo {
    /// Opens the repository that contains `path`.
    pub fn open(path: &Path) -> Result<Self> {
        let inner = Repository::discover(path)
            .with_context(|| format!("no git repository at {}", path.display()))?;
        Ok(Self { inner })
    }

    /// The text of `path` in commit `rev`, read from the objects (no checkout); None when it is not
    /// there or not text. The new request's template and CODEOWNERS come from here.
    pub fn file_at(&self, rev: Oid, path: &str) -> Option<String> {
        let tree = self.inner.find_commit(rev).ok()?.tree().ok()?;
        let entry = tree.get_path(Path::new(path)).ok()?;
        let blob = self.inner.find_blob(entry.id()).ok()?;
        std::str::from_utf8(blob.content()).ok().map(str::to_owned)
    }

    /// What became of line `line` (1-based) of `path` from commit `old` to commit `new` (#46).
    pub fn follow_line(&self, old: Oid, new: Oid, path: &str, line: u32) -> Fate {
        let (Some(before), Some(after)) = (self.file_at(old, path), self.file_at(new, path)) else {
            return Fate::Gone;
        };
        follow(&before, &after, line)
    }

    /// The newest commit between `from` (left out) and `to` that changed `path`.
    pub fn last_change(&self, from: Oid, to: Oid, path: &str) -> Option<CommitInfo> {
        let commits = self.range_log(from, to, false).ok()?;
        let ids: Vec<Oid> = commits.iter().map(|c| c.id).collect();
        let touched = self.changed_paths(&ids);
        let id = touched
            .iter()
            .find(|(_, paths)| paths.iter().any(|p| p == path))
            .map(|(id, _)| *id)?;
        commits.into_iter().find(|c| c.id == id)
    }

    /// A new local branch `name` at `tip`, not checked out (Branches' New branch from here, Design round 72 A1). Refused
    /// when the name is taken or not a branch's.
    pub fn create_branch(&self, name: &str, tip: Oid) -> Result<()> {
        let commit = self.inner.find_commit(tip)?;
        self.inner
            .branch(name, &commit, false)
            .with_context(|| format!("No branch {name}"))?;
        Ok(())
    }

    /// Of `tips`, those a merge brought into the main line at `main`: it reaches them, and they are not steps of its own
    /// line (a branch made off it with no commit yet is not merged). Its last `most` steps are looked at.
    pub fn merged_into(&self, main: Oid, tips: &[Oid], most: usize) -> HashSet<Oid> {
        let mut left: HashSet<Oid> = (tips.iter().copied())
            .filter(|tip| *tip != main && self.contains(main, *tip))
            .collect();
        if left.is_empty() {
            return left;
        }
        let Ok(mut walk) = self.inner.revwalk() else {
            return HashSet::new();
        };
        if walk.push(main).is_err() || walk.simplify_first_parent().is_err() {
            return HashSet::new();
        }
        for id in walk.take(most).flatten() {
            left.remove(&id);
        }
        left
    }

    /// How many commits `tip` reaches, counted up to `most`: a branch's Commits (Design round 72 A1).
    pub fn commit_count(&self, tip: Oid, most: usize) -> Option<usize> {
        let mut walk = self.inner.revwalk().ok()?;
        walk.push(tip).ok()?;
        Some(walk.take(most).count())
    }

    /// The newest commit reachable from `rev` that touched `path`: the one whose version of the file differs from
    /// each of its parents' (the first commit, or a merge that brought it unlike every side, counts). `None` when
    /// `rev` has no such file, or none of the newest [`LAST_COMMIT_WALK`] commits touched it (the bar then keeps the
    /// revision's). The file bar's `a41f9c0  Oct 15`.
    pub fn last_commit_of(&self, rev: Oid, path: &str) -> Option<CommitInfo> {
        let blob_in = |commit: &git2::Commit| {
            let tree = commit.tree().ok()?;
            tree.get_path(Path::new(path)).ok().map(|e| e.id())
        };
        let mut walk = self.inner.revwalk().ok()?;
        // Newest first, streamed: a topological order would read the whole history before the first answer.
        walk.set_sorting(Sort::TIME).ok()?;
        walk.push(rev).ok()?;
        blob_in(&self.inner.find_commit(rev).ok()?)?;
        for id in walk.take(LAST_COMMIT_WALK) {
            let commit = self.inner.find_commit(id.ok()?).ok()?;
            let here = blob_in(&commit);
            if here.is_some() && commit.parents().all(|p| blob_in(&p) != here) {
                return self.commit(commit.id()).ok();
            }
        }
        None
    }

    /// `HEAD`'s commit; none before the first.
    pub fn head_tip(&self) -> Option<Oid> {
        self.inner.head().ok()?.target()
    }

    /// The files the newest commits from `rev` changed, the latest first, each with when: at most `most` of those `has`
    /// says are still there.
    pub fn changed_lately(
        &self,
        rev: Oid,
        most: usize,
        has: impl Fn(&str) -> bool,
    ) -> Vec<(String, i64)> {
        const WALK: usize = 60;
        let mut out: Vec<(String, i64)> = Vec::new();
        for commit in self.log(rev, 0, WALK, None).unwrap_or_default() {
            // A merge says again what its branch's commits did.
            if self
                .inner
                .find_commit(commit.id)
                .is_ok_and(|c| c.parent_count() > 1)
            {
                continue;
            }
            for (_, paths) in self.changed_paths(&[commit.id]) {
                for path in paths {
                    if has(&path) && !out.iter().any(|(p, _)| *p == path) {
                        out.push((path, commit.time));
                    }
                    if out.len() == most {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// Every file of `HEAD`'s tree, by path (at most `limit`): search everywhere's Files tab.
    pub fn all_files(&self, limit: usize) -> Vec<String> {
        let Ok(tree) = self.inner.head().and_then(|h| h.peel_to_tree()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let _ = tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
            if out.len() >= limit {
                return git2::TreeWalkResult::Abort;
            }
            if entry.kind() == Some(git2::ObjectType::Blob)
                && let Ok(name) = entry.name()
            {
                out.push(format!("{dir}{name}"));
            }
            git2::TreeWalkResult::Ok
        });
        out
    }

    /// The files git's index lists, by path, nothing read: blobs plain or executable, no link (0o120000) and no
    /// submodule (0o160000), which are not text to search (the repository's search, #206).
    pub fn index_files(&self) -> Vec<String> {
        let Ok(index) = self.inner.index() else {
            return Vec::new();
        };
        index
            .iter()
            .filter(|e| e.mode & 0o170000 == 0o100000)
            .map(|e| String::from_utf8_lossy(&e.path).into_owned())
            .collect()
    }

    /// The lines (0-based) of `now`, the working tree's `path`, that differ from `HEAD`'s: all of them for a file
    /// `HEAD` has not (#206).
    pub fn changed_since_head(&self, path: &str, now: &[u8]) -> HashSet<usize> {
        let mut changed = HashSet::new();
        let old = (self.inner.head().ok())
            .and_then(|h| h.peel_to_tree().ok())
            .and_then(|tree| tree.get_path(Path::new(path)).ok())
            .and_then(|entry| self.inner.find_blob(entry.id()).ok())
            .map(|blob| blob.content().to_vec());
        let Some(old) = old else {
            let lines = String::from_utf8_lossy(now).lines().count();
            return (0..lines).collect();
        };
        let Ok(patch) = git2::Patch::from_buffers(&old, None, now, None, None) else {
            return changed;
        };
        for h in 0..patch.num_hunks() {
            let lines = patch.num_lines_in_hunk(h).unwrap_or(0);
            for l in 0..lines {
                if let Ok(line) = patch.line_in_hunk(h, l)
                    && line.origin() == '+'
                    && let Some(n) = line.new_lineno()
                {
                    changed.insert(n as usize - 1);
                }
            }
        }
        changed
    }

    /// The bytes of `path` in commit `rev`: an image Code shows (#75).
    pub fn bytes_at(&self, rev: Oid, path: &str) -> Option<Vec<u8>> {
        let tree = self.inner.find_commit(rev).ok()?.tree().ok()?;
        let entry = tree.get_path(Path::new(path)).ok()?;
        Some(self.inner.find_blob(entry.id()).ok()?.content().to_vec())
    }

    /// Every file of commit `rev`'s tree, up to `limit` (Code's tree at a revision, #75).
    pub fn files_of(&self, rev: Oid, limit: usize) -> Vec<String> {
        let Ok(tree) = self.inner.find_commit(rev).and_then(|c| c.tree()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let _ = tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
            if out.len() >= limit {
                return git2::TreeWalkResult::Abort;
            }
            if entry.kind() == Some(git2::ObjectType::Blob)
                && let Ok(name) = entry.name()
            {
                out.push(format!("{dir}{name}"));
            }
            git2::TreeWalkResult::Ok
        });
        out
    }

    /// The working tree's files, up to `limit`: what the index tracks and is still on disk, and
    /// what is new and not ignored — git's own `.gitignore` (Code's tree, #75).
    ///
    /// One look at the disk, git's status: what it says is deleted leaves the index's files, what is new joins
    /// them; only a link, or a path that became another kind, is looked at by itself.
    pub fn working_files(&self, limit: usize) -> Vec<String> {
        let Some(root) = self.inner.workdir().map(Path::to_path_buf) else {
            return Vec::new();
        };
        // What git ignores is listed too (the owner, 2026-12-03: `.idea` was nowhere): a file as itself, a folder as
        // `folder/`, its files read only once it is opened (`files::unread`, `files::inside`).
        let statuses = self.inner.statuses(Some(
            git2::StatusOptions::new()
                .include_untracked(true)
                .recurse_untracked_dirs(true)
                .include_ignored(true)
                .recurse_ignored_dirs(false),
        ));
        let (mut gone, mut odd, mut new) = (HashSet::new(), HashSet::new(), Vec::new());
        for entry in statuses.iter().flat_map(|s| s.iter()) {
            let (Ok(path), status) = (entry.path(), entry.status()) else {
                continue;
            };
            if status.intersects(git2::Status::WT_NEW | git2::Status::IGNORED) {
                let name = path.trim_end_matches('/').rsplit('/').next();
                if !crate::files::never(name.unwrap_or(path)) {
                    new.push(path.to_owned());
                }
            } else if status.contains(git2::Status::WT_DELETED) {
                gone.insert(path.to_owned());
            } else if status.contains(git2::Status::WT_TYPECHANGE) {
                odd.insert(path.to_owned());
            }
        }
        // Git could not say: each file is looked at.
        let unsaid = statuses.is_err();
        let mut out: Vec<String> = self
            .inner
            .index()
            .map(|index| {
                index
                    .iter()
                    // A submodule is a folder, not a file.
                    .filter(|e| e.mode & KIND != SUBMODULE)
                    .filter_map(|e| Some((String::from_utf8(e.path).ok()?, e.mode & KIND == LINK)))
                    .filter(|(p, link)| {
                        let look = unsaid || *link || odd.contains(p);
                        !gone.contains(p) && (!look || root.join(p).is_file())
                    })
                    .map(|(p, _)| p)
                    .take(limit)
                    .collect()
            })
            .unwrap_or_default();
        out.extend(new);
        out.sort_unstable();
        out.dedup();
        out.truncate(limit);
        out
    }

    /// The names of the files directly in folder `dir` of commit `rev`.
    pub fn files_at(&self, rev: Oid, dir: &str) -> Vec<String> {
        let names = || -> Option<Vec<String>> {
            let tree = self.inner.find_commit(rev).ok()?.tree().ok()?;
            let sub = if dir.is_empty() {
                tree
            } else {
                let entry = tree.get_path(Path::new(dir)).ok()?;
                self.inner.find_tree(entry.id()).ok()?
            };
            Some(
                sub.iter()
                    .filter(|e| e.kind() == Some(git2::ObjectType::Blob))
                    .filter_map(|e| e.name().map(str::to_owned).ok())
                    .collect(),
            )
        };
        names().unwrap_or_default()
    }

    /// `user.name` from git's config: whose avatar the composer shows.
    pub fn user_name(&self) -> Option<String> {
        self.inner.config().ok()?.get_string("user.name").ok()
    }

    /// The working directory, or the git directory of a bare repository.
    pub fn root(&self) -> PathBuf {
        self.inner
            .workdir()
            .unwrap_or_else(|| self.inner.path())
            .to_path_buf()
    }

    /// The project's main working tree: this one, or for a linked worktree the one it was added
    /// from, named as `root` names it — where the review's notes for the agents are kept, whatever
    /// worktree a chat works in (#77).
    pub fn main_root(&self) -> PathBuf {
        if !self.inner.is_worktree() {
            return self.root();
        }
        self.inner
            .commondir()
            .parent()
            .and_then(|main| Repository::open(main).ok())
            .and_then(|main| main.workdir().map(Path::to_path_buf))
            .unwrap_or_else(|| self.root())
    }

    /// The branch checked out here, by name; None when `HEAD` is detached.
    pub fn head_branch(&self) -> Option<String> {
        let head = self.inner.head().ok()?;
        head.is_branch()
            .then(|| head.shorthand().ok().map(str::to_owned))
            .flatten()
    }

    /// The git directory, where refs and reflogs live.
    pub fn git_dir(&self) -> PathBuf {
        self.inner.path().to_path_buf()
    }

    /// The web address of the repository's remote (`origin`, else the first one), when it has one.
    pub fn web_remote(&self) -> Option<WebRemote> {
        let remote = self.inner.find_remote(&self.web_remote_name()?).ok()?;
        WebRemote::parse(remote.url().ok()?)
    }

    /// The URL of remote `name`, as git has it.
    pub fn remote_url(&self, name: &str) -> Option<String> {
        let remote = self.inner.find_remote(name).ok()?;
        remote.url().ok().map(str::to_owned)
    }

    /// The URL of the remote `web_remote` reads, as git has it.
    pub fn web_remote_url(&self) -> Option<String> {
        let remote = self.inner.find_remote(&self.web_remote_name()?).ok()?;
        remote.url().ok().map(str::to_owned)
    }

    /// The name of the remote `web_remote` reads: `origin`, else the first one.
    pub fn web_remote_name(&self) -> Option<String> {
        let remotes = self.inner.remotes().ok()?;
        let names: Vec<&str> = remotes.iter().flatten().flatten().collect();
        names
            .iter()
            .copied()
            .find(|n| *n == "origin")
            .or_else(|| names.first().copied())
            .map(str::to_owned)
    }

    /// The branches, remote branches and tags that point at each commit.
    pub fn decorations(&self) -> HashMap<Oid, Vec<Deco>> {
        let mut out: HashMap<Oid, Vec<Deco>> = HashMap::new();
        let head = self
            .inner
            .head()
            .ok()
            .and_then(|h| h.name().ok().map(str::to_owned));
        let Ok(refs) = self.inner.references() else {
            return out;
        };
        for reference in refs.flatten() {
            let (Ok(name), Ok(commit)) = (reference.name(), reference.peel_to_commit()) else {
                continue;
            };
            let short = lossy(reference.shorthand_bytes());
            let kind = if name.starts_with("refs/heads/") {
                if head.as_deref() == Some(name) {
                    DecoKind::Head
                } else {
                    DecoKind::Local
                }
            } else if name.starts_with("refs/remotes/") {
                // `origin/HEAD` is only a pointer to another remote branch.
                if short.ends_with("/HEAD") {
                    continue;
                }
                DecoKind::Remote
            } else if name.starts_with("refs/tags/") {
                DecoKind::Tag
            } else {
                continue;
            };
            out.entry(commit.id())
                .or_default()
                .push(Deco { name: short, kind });
        }
        for decos in out.values_mut() {
            decos.sort_by_key(|d| d.kind as u8);
        }
        out
    }

    /// Commit `id`'s time; 0 where it cannot be read.
    fn time_of(&self, id: Oid) -> i64 {
        (self.inner.find_commit(id)).map_or(0, |c| c.time().seconds())
    }

    /// Local branches first, the checked-out one at the top; remote-tracking refs after them.
    pub fn branches(&self) -> Result<Vec<BranchRef>> {
        let mut out = Vec::new();
        for item in self.inner.branches(None)? {
            let (branch, kind) = item?;
            let reference = branch.get();
            let (Ok(refname), Some(tip)) = (reference.name(), reference.target()) else {
                // Symbolic refs such as `origin/HEAD` have no direct target.
                continue;
            };
            out.push(BranchRef {
                name: lossy(reference.shorthand_bytes()),
                refname: refname.to_owned(),
                kind: match kind {
                    BranchType::Local => RefKind::Local,
                    BranchType::Remote => RefKind::Remote,
                },
                tip,
                time: self.time_of(tip),
                is_head: branch.is_head(),
            });
        }
        for reference in self.inner.references_glob("refs/artoo/requests/*")? {
            let reference = reference?;
            let (Ok(refname), Some(tip)) = (reference.name(), reference.target()) else {
                continue;
            };
            out.push(BranchRef {
                name: refname.trim_start_matches("refs/artoo/").to_owned(),
                refname: refname.to_owned(),
                kind: RefKind::Request,
                tip,
                time: self.time_of(tip),
                is_head: false,
            });
        }
        out.sort_by(|a, b| (a.kind, !a.is_head, &a.name).cmp(&(b.kind, !b.is_head, &b.name)));
        Ok(out)
    }

    /// Commits reachable from `tip`, newest first, from the `skip`th on: `count` of them, and on
    /// down to `until` when it is one of them further down (#25).
    pub fn log(
        &self,
        tip: Oid,
        skip: usize,
        count: usize,
        until: Option<Oid>,
    ) -> Result<Vec<CommitInfo>> {
        let mut walk = self.inner.revwalk()?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
        walk.push(tip)?;
        let mut reached = until.is_none_or(|id| !self.contains(tip, id));
        let mut out = Vec::new();
        for id in walk.skip(skip) {
            if out.len() >= count && reached {
                break;
            }
            let id = id?;
            reached |= until == Some(id);
            out.push(self.commit(id)?);
        }
        Ok(out)
    }

    pub fn commit(&self, id: Oid) -> Result<CommitInfo> {
        let commit = self.inner.find_commit(id)?;
        let author = commit.author();
        Ok(CommitInfo {
            id,
            summary: commit.summary_bytes().map(lossy).unwrap_or_default(),
            message: lossy(commit.message_bytes()).trim_end().to_owned(),
            author: lossy(author.name_bytes()),
            email: lossy(author.email_bytes()),
            time: author.when().seconds(),
        })
    }

    /// The files merging `source` into `target` would leave in conflict (empty: it merges
    /// cleanly), merged in memory; `None` when the two cannot be read.
    pub fn conflicts(&self, target: Oid, source: Oid) -> Option<Vec<String>> {
        let tree = |id: Oid| self.inner.find_commit(id).and_then(|c| c.tree()).ok();
        let base = self.inner.merge_base(target, source).ok()?;
        // Merged blobs go to memory, never to the repository's objects.
        let odb = self.inner.odb().ok()?;
        let _mempack = odb.add_new_mempack_backend(1000).ok()?;
        let index = self
            .inner
            .merge_trees(&tree(base)?, &tree(target)?, &tree(source)?, None)
            .ok()?;
        let mut paths: Vec<String> = index
            .conflicts()
            .ok()?
            .filter_map(Result::ok)
            .filter_map(|c| c.our.or(c.their).or(c.ancestor))
            .map(|e| String::from_utf8_lossy(&e.path).into_owned())
            .collect();
        paths.dedup();
        Some(paths)
    }

    /// The files `head` changed since it left `base` (`base...head`), in their paths' order: what a request's whole
    /// diff lists (#187). Their lines are counted while they are few; past that no file's contents are read.
    pub fn files_since(&self, base: Oid, head: Oid) -> Result<Vec<FileStat>> {
        const COUNTED: usize = 300;
        let start = self.start_of(base, head);
        let old = self.inner.find_commit(start)?.tree()?;
        let new = self.inner.find_commit(head)?.tree()?;
        let mut opts = git2::DiffOptions::new();
        opts.context_lines(0).skip_binary_check(true);
        let mut diff = self
            .inner
            .diff_tree_to_tree(Some(&old), Some(&new), Some(&mut opts))?;
        diff.find_similar(None)?;
        let counted = diff.deltas().len() <= COUNTED;
        Ok(diff
            .deltas()
            .enumerate()
            .filter_map(|(ix, d)| {
                let path = d.new_file().path().or(d.old_file().path())?;
                let (_, added, removed) = counted
                    .then(|| git2::Patch::from_diff(&diff, ix).ok().flatten())
                    .flatten()
                    .and_then(|p| p.line_stats().ok())
                    .unwrap_or_default();
                Some(FileStat {
                    path: path.to_string_lossy().into_owned(),
                    change: diff::kind_of(d.status()),
                    added,
                    removed,
                })
            })
            .collect())
    }

    /// The paths each of `ids` touched against its first parent, without reading file contents.
    pub fn changed_paths(&self, ids: &[Oid]) -> Vec<(Oid, Vec<String>)> {
        let mut opts = git2::DiffOptions::new();
        opts.context_lines(0).skip_binary_check(true);
        ids.iter()
            .map(|&id| {
                let paths = (|| -> Result<Vec<String>> {
                    let commit = self.inner.find_commit(id)?;
                    let new = commit.tree()?;
                    let old = match commit.parent_count() {
                        0 => None,
                        _ => Some(commit.parent(0)?.tree()?),
                    };
                    let diff =
                        self.inner
                            .diff_tree_to_tree(old.as_ref(), Some(&new), Some(&mut opts))?;
                    Ok(diff
                        .deltas()
                        .flat_map(|d| [d.old_file().path(), d.new_file().path()])
                        .flatten()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect())
                })();
                (id, paths.unwrap_or_default())
            })
            .collect()
    }

    /// What a commit changed against its first parent; a root commit against the empty tree.
    /// What commit `id` changed against its first parent: (files, lines added, lines removed).
    pub fn commit_stat(&self, id: Oid) -> Result<(usize, usize, usize)> {
        let commit = self.inner.find_commit(id)?;
        let old = match commit.parent(0) {
            Ok(parent) => Some(parent.tree()?),
            Err(_) => None,
        };
        let diff = self
            .inner
            .diff_tree_to_tree(old.as_ref(), Some(&commit.tree()?), None)?;
        let stats = diff.stats()?;
        Ok((stats.files_changed(), stats.insertions(), stats.deletions()))
    }

    pub fn commit_diff(&self, id: Oid, settings: DiffSettings) -> Result<Vec<FileDiff>> {
        let commit = self.inner.find_commit(id)?;
        let new = commit.tree()?;
        let old = match commit.parent_count() {
            0 => None,
            _ => Some(commit.parent(0)?.tree()?),
        };
        diff::tree_to_tree(&self.inner, old.as_ref(), Some(&new), settings)
    }

    /// The changes of the working tree against `HEAD` (staged, not staged and untracked files),
    /// a file once; with `only_unstaged` only what changed since the last `git add`. Read-only.
    pub fn working_tree(&self, settings: DiffSettings, only_unstaged: bool) -> Result<WorkingTree> {
        let Some((parts, disk)) = self.working_parts(settings)? else {
            return Ok(WorkingTree::default());
        };
        let files = match only_unstaged {
            true => self.unstaged_files(disk)?,
            false => self.whole_files(parts.head.as_ref(), &disk, settings)?,
        };
        let tags = files
            .iter()
            .map(|f| parts.word(f.path()).unwrap_or("not staged"))
            .collect();
        Ok(WorkingTree {
            files,
            tags,
            unstaged: None,
        })
    }

    /// The checked-out branch's whole work against `base`, its main line (#209): every file its commits and what is
    /// not committed changed since their merge base, a file once, read from the disk. A file not committed is
    /// tagged as `working_tree` tags it, a committed one with nothing. Read-only.
    pub fn working_since(&self, base: Oid, settings: DiffSettings) -> Result<WorkingTree> {
        let Some((parts, disk)) = self.working_parts(settings)? else {
            return Ok(WorkingTree::default());
        };
        let head = self.inner.head()?.peel_to_commit()?.id();
        let start = self.inner.merge_base(base, head)?;
        let old = self.inner.find_commit(start)?.tree()?;
        let files = self.whole_files(Some(&old), &disk, settings)?;
        let tags = files
            .iter()
            .map(|f| parts.word(f.path()).unwrap_or(""))
            .collect();
        Ok(WorkingTree {
            files,
            tags,
            unstaged: None,
        })
    }

    /// The working tree as `git status` tells it (#22): what is not staged — the index against
    /// the disk, new files too —, then what is — `HEAD` against the index (Design's order: what
    /// you have yet to stage on top). A file partly staged is in both, each with its part.
    /// Read-only.
    pub fn working_groups(&self, settings: DiffSettings) -> Result<WorkingTree> {
        let Some((mut parts, disk)) = self.working_parts(settings)? else {
            return Ok(WorkingTree::default());
        };
        parts.unstaged = self.unstaged_files(disk)?;
        let unstaged = parts.unstaged.len();
        let tags = (parts.unstaged.iter())
            .map(|f| {
                if parts.untracked.contains(f.path()) {
                    "untracked"
                } else {
                    "not staged"
                }
            })
            .chain(std::iter::repeat_n("staged", parts.staged.len()))
            .collect();
        let mut files = parts.unstaged;
        files.extend(parts.staged);
        Ok(WorkingTree {
            files,
            tags,
            unstaged: Some(unstaged),
        })
    }

    /// The working tree's staged changes and the names of the others, with the diff that has those: the index
    /// against the disk, new files too. It is the one look at every file, which costs the most of what is read here,
    /// so each form of the working tree takes it once and makes its files from it (`unstaged_files`, `whole_files`);
    /// `unstaged` is empty. None in a bare repository.
    #[allow(clippy::type_complexity)]
    fn working_parts(
        &self,
        settings: DiffSettings,
    ) -> Result<Option<(WorkingParts<'_>, git2::Diff<'_>)>> {
        if self.inner.workdir().is_none() {
            return Ok(None);
        }
        let disk = self
            .inner
            .diff_index_to_workdir(None, Some(&mut working_options(settings)))?;
        let head = self.inner.head().ok().and_then(|h| h.peel_to_tree().ok());
        let index = self.inner.index()?;
        // A document's images: on the old side from what each part is compared with — HEAD, or the index for what is
        // not staged —, on the new side from the index or the disk.
        let staged = diff::collect(
            &self.inner,
            self.inner.diff_tree_to_index(
                head.as_ref(),
                None,
                Some(&mut diff::options(settings)),
            )?,
            diff::Sides {
                old: head.as_ref(),
                new: None,
                disk: false,
                old_index: None,
                new_index: Some(&index),
            },
        )?;
        let parts = WorkingParts {
            head,
            staged,
            unstaged: Vec::new(),
            unstaged_paths: paths_of(&disk, |_| true),
            untracked: paths_of(&disk, |d| d == git2::Delta::Untracked),
        };
        Ok(Some((parts, disk)))
    }

    /// The files of `disk` (`working_parts`), a document's images on the old side from the index.
    fn unstaged_files(&self, disk: git2::Diff<'_>) -> Result<Vec<FileDiff>> {
        let index = self.inner.index()?;
        diff::collect(
            &self.inner,
            disk,
            diff::Sides {
                old: None,
                new: None,
                disk: true,
                old_index: Some(&index),
                new_index: None,
            },
        )
    }

    /// Every file changed from `old` to the disk, a file once: the index against `old` with `disk` (`working_parts`) laid
    /// over it, as libgit2's `diff_tree_to_workdir_with_index` does with a look of its own.
    fn whole_files(
        &self,
        old: Option<&git2::Tree<'_>>,
        disk: &git2::Diff<'_>,
        settings: DiffSettings,
    ) -> Result<Vec<FileDiff>> {
        let mut whole =
            self.inner
                .diff_tree_to_index(old, None, Some(&mut working_options(settings)))?;
        whole.merge(disk)?;
        diff::collect(
            &self.inner,
            whole,
            diff::Sides {
                old,
                new: None,
                disk: true,
                old_index: None,
                new_index: None,
            },
        )
    }

    /// How many paths changed in the working tree and a fingerprint of them (their status, size and
    /// modification time), to notice an edit without diffing; `(0, 0)` for a bare repository.
    pub fn working_summary(&self) -> Result<(usize, u64)> {
        self.working_look().map(|l| (l.count, l.hash))
    }

    /// The working tree looked at once (`WorkingLook`); zero for a bare repository.
    pub fn working_look(&self) -> Result<WorkingLook> {
        use std::hash::{Hash, Hasher};
        let Some(dir) = self.inner.workdir() else {
            return Ok(WorkingLook::default());
        };
        let statuses = self.inner.statuses(Some(
            git2::StatusOptions::new()
                .include_untracked(true)
                .recurse_untracked_dirs(true)
                .include_ignored(true)
                .recurse_ignored_dirs(false),
        ))?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut listing = std::collections::hash_map::DefaultHasher::new();
        // What was changed lately, which a project without a README shows, is its history's.
        self.head_tip().hash(&mut listing);
        let mut count = 0;
        for entry in statuses.iter() {
            let status = entry.status();
            if status.intersects(LISTED) {
                entry.path_bytes().hash(&mut listing);
                status.bits().hash(&mut listing);
            }
            if status.contains(git2::Status::IGNORED) {
                continue;
            }
            count += 1;
            entry.path_bytes().hash(&mut hasher);
            status.bits().hash(&mut hasher);
            let Ok(path) = entry.path() else {
                continue;
            };
            let readme = !path.contains('/') && path.to_ascii_lowercase().starts_with("readme");
            if (count <= 2000 || readme)
                && let Ok(meta) = std::fs::metadata(dir.join(path))
            {
                let seen = (meta.len(), meta.modified().ok());
                seen.hash(&mut hasher);
                if readme {
                    seen.hash(&mut listing);
                }
            }
        }
        Ok(WorkingLook {
            count,
            hash: hasher.finish(),
            listing: listing.finish(),
        })
    }

    /// Every branch and tag with the commit it points at, for picking a side to compare.
    pub fn compare_refs(&self) -> Result<Vec<NamedRef>> {
        let mut out: Vec<NamedRef> = self
            .branches()?
            .into_iter()
            .map(|b| NamedRef {
                stale: (b.kind == RefKind::Local)
                    .then(|| self.stale(&b.name))
                    .flatten(),
                name: b.name,
                tip: b.tip,
                tag: false,
            })
            .collect();
        out.extend(self.tags()?.into_iter().map(|(name, tip)| NamedRef {
            name,
            tip,
            tag: true,
            stale: None,
        }));
        Ok(out)
    }

    /// The tags, each with the commit it marks, in git's order (by name).
    pub fn tags(&self) -> Result<Vec<(String, Oid)>> {
        let mut out = Vec::new();
        for name in self.inner.tag_names(None)?.iter().flatten().flatten() {
            let tip = self
                .inner
                .revparse_single(&format!("refs/tags/{name}"))
                .and_then(|o| o.peel_to_commit())
                .map(|c| c.id());
            if let Ok(tip) = tip {
                out.push((name.to_owned(), tip));
            }
        }
        Ok(out)
    }

    /// The project's main line, as a local branch name: what `origin/HEAD` points at, else `main`
    /// or `master`, here or on origin.
    pub fn default_branch(&self) -> Option<String> {
        let pointed = self
            .inner
            .find_reference("refs/remotes/origin/HEAD")
            .ok()
            .and_then(|r| r.symbolic_target().ok().flatten().map(str::to_owned))
            .and_then(|t| t.strip_prefix("refs/remotes/origin/").map(str::to_owned));
        pointed.or_else(|| {
            ["main", "master"]
                .into_iter()
                .find(|name| {
                    self.inner.find_branch(name, BranchType::Local).is_ok()
                        || self
                            .inner
                            .find_branch(&format!("origin/{name}"), BranchType::Remote)
                            .is_ok()
                })
                .map(str::to_owned)
        })
    }

    /// What `head` adds to `base` since they parted: (files, lines added, lines removed, commits) (#189).
    pub fn range_stat(&self, base: Oid, head: Oid) -> Result<(usize, usize, usize, usize)> {
        let start = self.start_of(base, head);
        let old = self.inner.find_commit(start)?.tree()?;
        let new = self.inner.find_commit(head)?.tree()?;
        let stats = self
            .inner
            .diff_tree_to_tree(Some(&old), Some(&new), None)?
            .stats()?;
        let mut walk = self.inner.revwalk()?;
        walk.push(head)?;
        walk.hide(start)?;
        Ok((
            stats.files_changed(),
            stats.insertions(),
            stats.deletions(),
            walk.count(),
        ))
    }

    /// Commits `a` has that `b` has not, and the other way round.
    pub fn ahead_behind(&self, a: Oid, b: Oid) -> Option<(usize, usize)> {
        self.inner.graph_ahead_behind(a, b).ok()
    }

    /// A local branch's upstream and how far apart they are: (upstream, ahead, behind).
    pub fn tracking(&self, name: &str) -> Option<(String, usize, usize)> {
        let local = self.inner.find_branch(name, BranchType::Local).ok()?;
        let upstream = local.upstream().ok()?;
        let (tip, up) = (local.get().target()?, upstream.get().target()?);
        let (ahead, behind) = self.inner.graph_ahead_behind(tip, up).ok()?;
        Some((lossy(upstream.get().shorthand_bytes()), ahead, behind))
    }

    /// The tip of local branch `name` on its remote, as last fetched; none while what it tracks is another branch (made
    /// from `origin/main`, it tracks that until it is pushed).
    pub fn upstream_tip(&self, name: &str) -> Option<Oid> {
        let local = self.inner.find_branch(name, BranchType::Local).ok()?;
        let upstream = local.upstream().ok()?;
        let up = lossy(upstream.get().shorthand_bytes());
        (up.split_once('/').is_some_and(|(_, n)| n == name))
            .then(|| upstream.get().target())
            .flatten()
    }

    pub fn stale(&self, name: &str) -> Option<Stale> {
        let local = self.inner.find_branch(name, BranchType::Local).ok()?;
        let upstream = local.upstream().ok()?;
        let (tip, up) = (local.get().target()?, upstream.get().target()?);
        let (_, behind) = self.inner.graph_ahead_behind(tip, up).ok()?;
        (behind > 0).then(|| Stale {
            upstream: lossy(upstream.get().shorthand_bytes()),
            tip: up,
            behind,
        })
    }

    /// A branch, tag, `HEAD~3` or (part of) a commit id as a commit.
    /// Whether `commit` is `tip` or one of its ancestors.
    pub fn contains(&self, tip: Oid, commit: Oid) -> bool {
        tip == commit || self.inner.graph_descendant_of(tip, commit).unwrap_or(false)
    }

    /// The first parent of commit `id`.
    pub fn parent_of(&self, id: Oid) -> Result<Oid> {
        Ok(self.inner.find_commit(id)?.parent_id(0)?)
    }

    /// Whether commit `id` is in this clone's objects.
    pub fn has_commit(&self, id: Oid) -> bool {
        self.inner.find_commit(id).is_ok()
    }

    /// Where `base...head` starts, as `compare` and `range_log` read it: their merge base, else
    /// `base`.
    pub fn start_of(&self, base: Oid, head: Oid) -> Oid {
        self.inner.merge_base(base, head).unwrap_or(base)
    }

    pub fn resolve(&self, spec: &str) -> Result<Oid> {
        Ok(self
            .inner
            .revparse_single(spec.trim())?
            .peel_to_commit()?
            .id())
    }

    /// The changes from `base` to `head`; with `since_merge_base` from where the two diverged,
    /// so only what `head` added shows (`base...head`).
    pub fn compare(
        &self,
        base: Oid,
        head: Oid,
        since_merge_base: bool,
        settings: DiffSettings,
    ) -> Result<Comparison> {
        let start = if since_merge_base {
            self.start_of(base, head)
        } else {
            base
        };
        let old = self.inner.find_commit(start)?.tree()?;
        let new = self.inner.find_commit(head)?.tree()?;
        let files = diff::tree_to_tree(&self.inner, Some(&old), Some(&new), settings)?;
        let mut walk = self.inner.revwalk()?;
        walk.push(head)?;
        walk.hide(start)?;
        Ok(Comparison {
            files,
            start,
            commits: walk.count(),
        })
    }

    /// Who last wrote each line of `path` as of `rev`: one entry per line, 1-based line `n` at `n - 1`.
    pub fn blame(&self, rev: Oid, path: &str) -> Result<Vec<Option<BlameLine>>> {
        let mut opts = git2::BlameOptions::new();
        opts.newest_commit(rev);
        let blame = self.inner.blame_file(Path::new(path), Some(&mut opts))?;
        Ok(self.blame_lines(&blame))
    }

    /// The same for the working tree's `path`: a line not committed yet is `None`.
    pub fn blame_working(&self, path: &str) -> Result<Vec<Option<BlameLine>>> {
        let dir = self
            .inner
            .workdir()
            .context("a bare repository has no working tree")?;
        let text = std::fs::read(dir.join(path))?;
        let head = self.inner.blame_file(Path::new(path), None)?;
        Ok(self.blame_lines(&head.blame_buffer(&text)?))
    }

    fn blame_lines(&self, blame: &git2::Blame<'_>) -> Vec<Option<BlameLine>> {
        let mut summaries: std::collections::HashMap<Oid, String> =
            std::collections::HashMap::new();
        let mut out: Vec<Option<BlameLine>> = Vec::new();
        for hunk in blame.iter() {
            let id = hunk.final_commit_id();
            // Lines of a buffer that no commit has yet.
            if id.is_zero() {
                let end = hunk.final_start_line().saturating_sub(1) + hunk.lines_in_hunk();
                if out.len() < end {
                    out.resize(end, None);
                }
                continue;
            }
            let summary = summaries
                .entry(id)
                .or_insert_with(|| {
                    self.inner
                        .find_commit(id)
                        .ok()
                        .map(|c| c.summary_bytes().map(lossy).unwrap_or_default())
                        .unwrap_or_default()
                })
                .clone();
            let sig = hunk.final_signature();
            let line = BlameLine {
                id,
                author: sig
                    .as_ref()
                    .map(|s| lossy(s.name_bytes()))
                    .unwrap_or_default(),
                time: sig.as_ref().map_or(0, |s| s.when().seconds()),
                summary,
            };
            let start = hunk.final_start_line().saturating_sub(1);
            let end = start + hunk.lines_in_hunk();
            if out.len() < end {
                out.resize(end, None);
            }
            for slot in &mut out[start..end] {
                *slot = Some(line.clone());
            }
        }
        out
    }

    /// The commits `head` has on top of `base` (or of their merge base), newest first.
    pub fn range_log(
        &self,
        base: Oid,
        head: Oid,
        since_merge_base: bool,
    ) -> Result<Vec<CommitInfo>> {
        let start = if since_merge_base {
            self.start_of(base, head)
        } else {
            base
        };
        let mut walk = self.inner.revwalk()?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
        walk.push(head)?;
        walk.hide(start)?;
        walk.map(|id| self.commit(id?)).collect()
    }

    /// Versions from a code host's record of pushes: `(head, base, seconds)`, oldest first.
    pub fn versions_from_pushes(&self, pushes: &[(Oid, Option<Oid>, i64)]) -> Vec<Version> {
        versions::from_pushes(&self.inner, pushes)
    }

    /// The versions of a branch, oldest first, read from the ref's reflog.
    pub fn versions(&self, refname: &str) -> Result<Vec<Version>> {
        versions::versions(&self.inner, refname)
    }

    /// What changed from version `from` to version `to`, without the noise of a rebase.
    pub fn version_diff(
        &self,
        from: &Version,
        to: &Version,
        settings: DiffSettings,
    ) -> Result<VersionDiff> {
        // The virtual rebase writes merged blobs; a private handle with an in-memory object
        // backend keeps them out of the repository.
        let scratch = Repository::open(self.inner.path())?;
        versions::version_diff(&scratch, from, to, settings)
    }

    /// The commits of two versions, paired the way `git range-diff` pairs them.
    pub fn range_pairs(&self, from: &Version, to: &Version) -> Result<Vec<RangePair>> {
        versions::range_pairs(&self.inner, from, to)
    }

    /// What one commit changed against its counterpart in another version.
    pub fn interdiff(&self, old: Oid, new: Oid, settings: DiffSettings) -> Result<VersionDiff> {
        let scratch = Repository::open(self.inner.path())?;
        versions::interdiff(&scratch, old, new, settings)
    }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A value that changes whenever a ref, `HEAD` or a reflog under `git_dir` does: file sizes and
/// modification times, hashed. Reads metadata only.
/// What became of a line from one text to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// The same text, at this line now.
    Same(u32),
    /// Rewritten: its line now and what it says.
    Changed(u32, String),
    /// Removed, or its file is gone.
    Gone,
}

/// Follows `line` of `before` into `after` through their line diff.
pub fn follow(before: &str, after: &str, line: u32) -> Fate {
    let mut opts = git2::DiffOptions::new();
    opts.context_lines(0);
    let Ok(patch) = git2::Patch::from_buffers(
        before.as_bytes(),
        None,
        after.as_bytes(),
        None,
        Some(&mut opts),
    ) else {
        return Fate::Same(line);
    };
    let mut delta: i64 = 0;
    for h in 0..patch.num_hunks() {
        let Ok((hunk, count)) = patch.hunk(h) else {
            continue;
        };
        let (old_start, old_lines) = (hunk.old_start(), hunk.old_lines());
        let new_lines = hunk.new_lines() as i64;
        if old_lines == 0 {
            // Only added lines, after `old_start`.
            if line <= old_start {
                break;
            }
            delta += new_lines;
            continue;
        }
        if line < old_start {
            break;
        }
        if line < old_start + old_lines {
            // Removed here: the added line in the same place, if any, is what it became.
            let k = (line - old_start) as usize;
            let added: Vec<(u32, String)> = (0..count)
                .filter_map(|l| patch.line_in_hunk(h, l).ok())
                .filter(|l| l.origin() == '+')
                .filter_map(|l| {
                    let text = String::from_utf8_lossy(l.content()).trim_end().to_owned();
                    l.new_lineno().map(|n| (n, text))
                })
                .collect();
            return match added.get(k).or_else(|| added.last()) {
                Some((n, text)) => Fate::Changed(*n, text.clone()),
                None => Fate::Gone,
            };
        }
        delta += new_lines - old_lines as i64;
    }
    Fate::Same((line as i64 + delta).max(1) as u32)
}

pub fn fingerprint(git_dir: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    fn visit(path: &Path, hasher: &mut impl Hasher) {
        let Ok(meta) = std::fs::metadata(path) else {
            return;
        };
        path.hash(hasher);
        meta.len().hash(hasher);
        meta.modified().ok().hash(hasher);
        if meta.is_dir() {
            let mut entries: Vec<_> = std::fs::read_dir(path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .collect();
            entries.sort();
            for entry in entries {
                visit(&entry, hasher);
            }
        }
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for name in ["HEAD", "packed-refs", "refs", "logs"] {
        visit(&git_dir.join(name), &mut hasher);
    }
    hasher.finish()
}
