//! What a person takes back or brings in here, each on their own press (the owner, 2026-12-25; built 2026-12-30): the
//! last commit amended, or undone with its changes kept, a file's changes discarded, a stash looked at and brought
//! back, and Pull, fast-forward only. Run with the `git` CLI, as `write` is. Each blocks; run it off the main thread.
//! What Undo needs is given back by each: nothing here loses what is not in the repository.

use super::write::git;
use super::{Repo, fetch};
use git2::Oid;
use std::path::Path;

/// The commit HEAD is at, as Amend and Undo need it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    pub id: Oid,
    pub message: String,
    /// A remote's branch has it: undoing it here would leave it there.
    pub pushed: bool,
    /// The remote's main line has it: rewriting it is never pushed.
    pub on_main: bool,
    /// How many parents it has: only a commit with one is undone.
    pub parents: usize,
}

impl Last {
    /// Why it cannot be amended; `None` when it can.
    pub fn no_amend(&self) -> Option<&'static str> {
        (self.on_main).then_some("The remote's main branch has it already")
    }

    /// Why it cannot be undone; `None` when it can.
    pub fn no_undo(&self) -> Option<&'static str> {
        match (self.pushed, self.parents) {
            (true, _) => Some("The last commit is pushed already"),
            (_, 0) => Some("It is the first commit: there is none before it"),
            (_, 1) => None,
            _ => Some("The last commit is a merge"),
        }
    }
}

/// The last commit of the working tree at `root`; none before the first.
pub fn last(root: &Path) -> Option<Last> {
    let repo = Repo::open(root).ok()?;
    let id = repo.head_tip()?;
    let commit = repo.inner.find_commit(id).ok()?;
    let sha = id.to_string();
    // Said by git, which reads its commit graph: many remote branches cost nothing.
    let pushed = git(
        root,
        &["rev-list", "-1", &sha, "--not", "--remotes", "--"],
        None,
    )
    .is_ok_and(|said| said.trim().is_empty());
    let on_main = pushed
        && repo
            .default_branch()
            .and_then(|main| {
                let up = format!("refs/remotes/{}/{main}", repo.web_remote_name()?);
                repo.inner.refname_to_id(&up).ok()
            })
            .is_some_and(|main| repo.contains(main, id));
    Some(Last {
        id,
        message: super::lossy(commit.message_bytes()).trim_end().to_owned(),
        pushed,
        on_main,
        parents: commit.parent_count(),
    })
}

/// Commit `was`, the last one, made again with what is staged and `message` (`git commit --amend`, its hooks run); the
/// new one's short sha. Refused when another commit came since, or the main line of the remote has it.
pub fn amend(root: &Path, was: Oid, message: &str) -> Result<String, String> {
    if message.trim().is_empty() {
        return Err("Say what changed first".to_owned());
    }
    let last = still(root, was)?;
    if let Some(why) = last.no_amend() {
        return Err(why.to_owned());
    }
    git(
        root,
        &["commit", "--amend", "-q", "--file=-"],
        Some(message),
    )?;
    git(root, &["rev-parse", "--short", "HEAD"], None).map(|s| s.trim().to_owned())
}

/// Commit `was`, the last one, undone: the branch goes to the one before it and its changes stay, staged. Refused when
/// another came since, or a remote has it.
pub fn undo_commit(root: &Path, was: Oid) -> Result<(), String> {
    let last = still(root, was)?;
    if let Some(why) = last.no_undo() {
        return Err(why.to_owned());
    }
    git(root, &["reset", "--soft", "-q", "HEAD~1"], None).map(drop)
}

/// The branch put back at commit `to` from `from`, where Amend or Undo left it; files and index as they are. Refused
/// when something moved it since.
pub fn back_to(root: &Path, from: Oid, to: Oid) -> Result<(), String> {
    still(root, from)?;
    git(root, &["reset", "--soft", "-q", &to.to_string()], None).map(drop)
}

/// The last commit while it is `id`.
fn still(root: &Path, id: Oid) -> Result<Last, String> {
    last(root)
        .filter(|l| l.id == id)
        .ok_or_else(|| "The branch moved on since: look at its last commit again".to_owned())
}

/// What is on disk at a path.
#[derive(Clone, Debug, PartialEq, Eq)]
enum OnDisk {
    Nothing,
    /// Its bytes, as an object of the repository, and whether it can be run.
    File(Oid, bool),
    /// Where a symbolic link points, as an object.
    Link(Oid),
}

/// A file as it was before its changes were discarded: Undo puts it back. Its bytes are an object of the repository
/// (`git fsck --lost-found` finds it once Undo is gone).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discarded {
    path: String,
    before: OnDisk,
    /// As the discard left it: Undo never writes over what came after.
    after: OnDisk,
    /// Its line of `git ls-files -s`; empty when git did not know it.
    index: String,
}

/// The changes of files `paths` discarded, new files deleted: with `staged` all of them, back to HEAD's, else what is
/// not staged alone, back to the index's. What puts them back.
pub fn discard(root: &Path, paths: &[&str], staged: bool) -> Result<Vec<Discarded>, String> {
    let repo = Repo::open(root).map_err(|e| e.to_string())?;
    let mut kept = Vec::new();
    for path in paths {
        let index = git(root, &["ls-files", "-s", "-z", "--", path], None)?;
        let index = index.trim_end_matches('\0').to_owned();
        if index.contains('\0') {
            return Err(format!("{path} has conflicts: resolve them first"));
        }
        if index.starts_with("160000")
            || root.join(path).symlink_metadata().is_ok_and(|m| m.is_dir())
        {
            return Err(format!("{path} is a repository of its own"));
        }
        kept.push(Discarded {
            path: (*path).to_owned(),
            before: on_disk(&repo, &root.join(path))?,
            after: OnDisk::Nothing,
            index,
        });
    }
    let in_head =
        |path: &str| git(root, &["cat-file", "-e", &format!("HEAD:{path}")], None).is_ok();
    for ix in 0..kept.len() {
        let path = kept[ix].path.clone();
        let known = !kept[ix].index.is_empty();
        let done = if staged && in_head(&path) {
            let args = ["restore", "--source=HEAD", "--staged", "--worktree", "--"];
            git(root, &[&args[..], &[path.as_str()]].concat(), None).map(drop)
        } else if !staged && known {
            git(root, &["restore", "--", &path], None).map(drop)
        } else {
            // New: out of the index, and gone.
            let out = match known {
                true => git(root, &["update-index", "--force-remove", "--", &path], None).map(drop),
                false => Ok(()),
            };
            out.and_then(|()| match std::fs::remove_file(root.join(&path)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("Can't delete {path}: {e}"))
                }
                _ => Ok(()),
            })
        };
        let after = on_disk(&repo, &root.join(&path));
        match (done, after) {
            (Ok(()), Ok(after)) => kept[ix].after = after,
            (done, after) => {
                // Those already done come back: all of them, or none.
                kept[ix].after = after.clone().unwrap_or(OnDisk::Nothing);
                undiscard(root, &kept[..=ix]).ok();
                return Err(done.err().or(after.err()).unwrap_or_default());
            }
        }
    }
    Ok(kept)
}

/// Discard undone: each file as it was, on disk and in the index. Nothing is written when one of them changed since.
pub fn undiscard(root: &Path, kept: &[Discarded]) -> Result<(), String> {
    let repo = Repo::open(root).map_err(|e| e.to_string())?;
    for k in kept {
        if on_disk(&repo, &root.join(&k.path))? != k.after {
            return Err(format!("{} changed since: it stays as it is", k.path));
        }
    }
    for k in kept {
        let at = root.join(&k.path);
        let fail = |e: std::io::Error| format!("Can't write {}: {e}", k.path);
        let bytes = |id: Oid| {
            (repo.inner.find_blob(id))
                .map(|b| b.content().to_vec())
                .map_err(|e| e.to_string())
        };
        if k.before != OnDisk::Nothing
            && let Some(dir) = at.parent()
        {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        if k.after != OnDisk::Nothing && k.before != k.after {
            std::fs::remove_file(&at).map_err(fail)?;
        }
        match &k.before {
            OnDisk::Nothing => {}
            same if *same == k.after => {}
            OnDisk::File(id, run) => {
                std::fs::write(&at, bytes(*id)?).map_err(fail)?;
                runnable(&at, *run).map_err(fail)?;
            }
            OnDisk::Link(id) => link(&bytes(*id)?, &at).map_err(fail)?,
        }
        match k.index.is_empty() {
            true => git(
                root,
                &["update-index", "--force-remove", "--", &k.path],
                None,
            ),
            false => git(
                root,
                &["update-index", "-z", "--index-info"],
                Some(&format!("{}\0", k.index)),
            ),
        }?;
    }
    Ok(())
}

fn on_disk(repo: &Repo, at: &Path) -> Result<OnDisk, String> {
    let fail = |e: std::io::Error| format!("Can't read {}: {e}", at.display());
    let blob = |bytes: &[u8]| repo.inner.blob(bytes).map_err(|e| e.to_string());
    let meta = match at.symlink_metadata() {
        Ok(meta) => meta,
        Err(_) => return Ok(OnDisk::Nothing),
    };
    if meta.is_symlink() {
        let to = std::fs::read_link(at).map_err(fail)?;
        return Ok(OnDisk::Link(blob(to.to_string_lossy().as_bytes())?));
    }
    let bytes = std::fs::read(at).map_err(fail)?;
    Ok(OnDisk::File(blob(&bytes)?, can_run(&meta)))
}

#[cfg(unix)]
fn can_run(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o100 != 0
}

#[cfg(not(unix))]
fn can_run(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn runnable(at: &Path, run: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = at.metadata()?.permissions().mode();
    let mode = if run { mode | 0o111 } else { mode & !0o111 };
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn runnable(_: &Path, _: bool) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn link(to: &[u8], at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(String::from_utf8_lossy(to).as_ref(), at)
}

#[cfg(not(unix))]
fn link(to: &[u8], at: &Path) -> std::io::Result<()> {
    std::fs::write(at, to)
}

/// A stash, as its list says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    pub id: Oid,
    pub time: i64,
    /// The branch it was made on; empty off a branch.
    pub branch: String,
    /// What was said of it, or the commit it was made on.
    pub words: String,
    pub files: usize,
}

/// The stashes, the newest first.
pub fn stashes(root: &Path) -> Vec<Stash> {
    let Ok(list) = git(root, &["stash", "list", "--format=%H%x1f%ct%x1f%gs"], None) else {
        return Vec::new();
    };
    let repo = Repo::open(root).ok();
    (list.lines())
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\x1f');
            let id = Oid::from_str(parts.next()?).ok()?;
            let time = parts.next()?.parse().ok()?;
            let (branch, words) = stash_words(parts.next()?);
            let files = repo.as_ref().map_or(0, |r| stash_files(r, id));
            Some(Stash {
                id,
                time,
                branch,
                words,
                files,
            })
        })
        .collect()
}

/// `On main: Half of it` or `WIP on main: 1a2b3c4 Subject` as the branch and the words.
fn stash_words(said: &str) -> (String, String) {
    let (on, words) = said.split_once(": ").unwrap_or(("", said));
    let wip = on.strip_prefix("WIP on ");
    let branch = wip.or(on.strip_prefix("On ")).unwrap_or_default();
    // The commit's id before its subject says nothing in a list.
    let words = match wip.and_then(|_| words.split_once(' ')) {
        Some((_, subject)) => subject,
        None => words,
    };
    let branch = if branch == "(no branch)" { "" } else { branch };
    (branch.to_owned(), words.to_owned())
}

/// How many files stash `id` holds, its new ones too.
fn stash_files(repo: &Repo, id: Oid) -> usize {
    let Ok(stash) = repo.inner.find_commit(id) else {
        return 0;
    };
    let trees = (stash.parent(0).and_then(|p| p.tree())).and_then(|base| Ok((base, stash.tree()?)));
    let changed = trees
        .and_then(|(a, b)| repo.inner.diff_tree_to_tree(Some(&a), Some(&b), None))
        .map_or(0, |d| d.deltas().len());
    let mut new = 0;
    if let Ok(tree) = stash.parent(2).and_then(|p| p.tree()) {
        tree.walk(git2::TreeWalkMode::PreOrder, |_, entry| {
            new += usize::from(entry.kind() == Some(git2::ObjectType::Blob));
            git2::TreeWalkResult::Ok
        })
        .ok();
    }
    changed + new
}

/// Stash `id` as two commits to compare: the one it was made on, and one with everything it holds. A stash keeps its new
/// files apart, so one that has any is put together in a commit no ref names (the same each time), which git lets go of
/// in time.
pub fn stash_sides(root: &Path, id: Oid) -> Result<(Oid, Oid), String> {
    let repo = Repo::open(root).map_err(|e| e.to_string())?;
    let sides = || -> Result<(Oid, Oid), git2::Error> {
        let stash = repo.inner.find_commit(id)?;
        let base = stash.parent(0)?;
        let Ok(new) = stash.parent(2) else {
            return Ok((base.id(), id));
        };
        let new = new.tree()?;
        let mut paths = Vec::new();
        new.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
            if entry.kind() == Some(git2::ObjectType::Blob) {
                let path = [dir.as_bytes(), entry.name_bytes()].concat();
                paths.push((path, entry.id(), entry.filemode()));
            }
            git2::TreeWalkResult::Ok
        })?;
        let mut build = git2::build::TreeUpdateBuilder::new();
        for (path, blob, mode) in &paths {
            let mode = match mode {
                0o120000 => git2::FileMode::Link,
                0o100755 => git2::FileMode::BlobExecutable,
                _ => git2::FileMode::Blob,
            };
            build.upsert(path.as_slice(), *blob, mode);
        }
        let tree = build.create_updated(&repo.inner, &stash.tree()?)?;
        let whole = repo.inner.commit(
            None,
            &stash.author(),
            &stash.committer(),
            &super::lossy(stash.message_bytes()),
            &repo.inner.find_tree(tree)?,
            &[&base],
        )?;
        Ok((base.id(), whole))
    };
    sides().map_err(|e| e.message().to_owned())
}

/// Stash `id` brought back and out of the list, what was staged staged again where it still can be. Where it meets
/// changes of the same lines, git's marks are left in the files and the stash stays in the list.
pub fn unstash(root: &Path, id: Oid) -> Result<(), String> {
    let list = git(root, &["stash", "list", "--format=%H"], None)?;
    let sha = id.to_string();
    let Some(at) = list.lines().position(|s| s.trim() == sha) else {
        return Err("That stash is no longer there".to_owned());
    };
    let at = format!("stash@{{{at}}}");
    // Git puts a stash's own new files back before it looks at the rest: a refusal leaves them behind, and they would
    // be in the way of the next try.
    let new = new_files_of(root, id);
    let pop = |args: &[&str]| {
        git(root, args, None).inspect_err(|_| {
            let clashed = git2::Repository::open(root)
                .and_then(|r| r.index())
                .is_ok_and(|index| index.has_conflicts());
            for (path, blob) in new.iter().filter(|_| !clashed) {
                // Only as the stash holds it: one written over since is the user's.
                if Oid::hash_file(git2::ObjectType::Blob, path).is_ok_and(|now| now == *blob) {
                    let _ = std::fs::remove_file(path);
                }
            }
        })
    };
    let done = pop(&["stash", "pop", "--index", "-q", &at]).or_else(|e| {
        // The index moved on: the files come back, not staged.
        match e.contains("without --index") || e.contains("onflicts in index") {
            true => pop(&["stash", "pop", "-q", &at]),
            false => Err(e),
        }
    });
    done.map(drop).map_err(|e| {
        if e.contains("Index was not unstashed") || e.contains("is kept") {
            "It meets changes of the same lines: they are marked in the files, and the stash is kept"
                .to_owned()
        } else {
            e
        }
    })
}

/// The new files stash `id` holds that are not in the folder now, each with its content's id.
fn new_files_of(root: &Path, id: Oid) -> Vec<(std::path::PathBuf, Oid)> {
    let mut out = Vec::new();
    let mut read = || -> Result<(), git2::Error> {
        let repo = git2::Repository::open(root)?;
        // A stash's third parent holds them, when there are any.
        let tree = repo.find_commit(id)?.parent(2)?.tree()?;
        tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
            let path = root.join(format!("{dir}{}", entry.name().unwrap_or_default()));
            if entry.kind() == Some(git2::ObjectType::Blob) && path.symlink_metadata().is_err() {
                out.push((path, entry.id()));
            }
            git2::TreeWalkResult::Ok
        })
    };
    let _ = read();
    out
}

/// How many commits the branch checked out and its remote's each have that the other has not, as last fetched: ahead,
/// behind. None when it follows none.
pub fn apart(root: &Path) -> Option<(usize, usize)> {
    let repo = Repo::open(root).ok()?;
    let (_, ahead, behind) = repo.tracking(&repo.head_branch()?)?;
    Some((ahead, behind))
}

/// The branch checked out brought up to its remote's: fetched, then moved forward only (`git merge --ff-only`). How many
/// commits came. One that went another way is refused; nothing is merged or rebased.
pub fn pull(root: &Path) -> Result<usize, String> {
    let name = Repo::open(root)
        .ok()
        .and_then(|r| r.head_branch())
        .ok_or("No branch is checked out")?;
    fetch::all(root)?;
    // Read after the fetch: its remote's tip is what came.
    let repo = Repo::open(root).map_err(|e| e.to_string())?;
    let (upstream, ahead, behind) =
        (repo.tracking(&name)).ok_or_else(|| format!("{name} follows no branch of the remote"))?;
    match (ahead, behind) {
        (_, 0) => Ok(0),
        (0, n) => git(root, &["merge", "--ff-only", "-q", "@{upstream}"], None).map(|_| n),
        (_, _) => Err(format!(
            "{name} and {upstream} went different ways: rebase or merge in the terminal"
        )),
    }
}

/// A search of the history for a text, running; dropped, it stops.
pub struct Touching(std::process::Child);

impl Drop for Touching {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// Every commit of `tip`'s history that adds `text` to a file, or takes it out (`git log -S`, case ignored), the newest
/// first: `found` is told each as git finds it, on a thread of its own, and `None` once the history ends. `None` when git
/// cannot run.
pub fn touching(
    root: &Path,
    tip: Oid,
    text: &str,
    mut found: impl FnMut(Option<Oid>) + Send + 'static,
) -> Option<Touching> {
    use std::io::BufRead as _;
    use std::process::Stdio;
    let mut child = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["log", "--format=%H", "-i", "--no-textconv"])
        .arg(format!("-S{text}"))
        .arg(tip.to_string())
        .arg("--")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let out = child.stdout.take()?;
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(id) = Oid::from_str(line.trim()) {
                found(Some(id));
            }
        }
        found(None);
    });
    Some(Touching(child))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn run(root: &Path, args: &[&str]) -> String {
        git(root, args, None).unwrap()
    }

    fn put(root: &Path, path: &str, text: &str) {
        std::fs::write(root.join(path), text).unwrap();
    }

    fn read(root: &Path, path: &str) -> String {
        std::fs::read_to_string(root.join(path)).unwrap()
    }

    fn status(root: &Path) -> String {
        run(root, &["status", "--porcelain"])
    }

    fn settle(root: &Path) {
        run(root, &["config", "user.name", "Test"]);
        run(root, &["config", "user.email", "test@example.com"]);
        run(root, &["config", "commit.gpgsign", "false"]);
        run(root, &["config", "core.autocrlf", "false"]);
    }

    fn commit(root: &Path, path: &str, text: &str, message: &str) {
        put(root, path, text);
        run(root, &["add", "-A"]);
        run(root, &["commit", "-q", "-m", message]);
    }

    /// Two commits of `a.txt` on `main`.
    fn repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        run(root, &["init", "-q", "-b", "main"]);
        settle(root);
        commit(root, "a.txt", "one\n", "First");
        commit(root, "a.txt", "one\ntwo\n", "Second");
        dir
    }

    /// `repo` with a remote that has all of it, and a clone of that remote.
    fn cloned() -> (TempDir, TempDir, TempDir) {
        let (dir, bare, other) = (repo(), TempDir::new().unwrap(), TempDir::new().unwrap());
        run(bare.path(), &["init", "-q", "--bare", "-b", "main"]);
        let url = bare.path().to_str().unwrap().to_owned();
        run(dir.path(), &["remote", "add", "origin", &url]);
        run(dir.path(), &["push", "-q", "-u", "origin", "main"]);
        run(
            other.path(),
            &["clone", "-q", "-c", "core.autocrlf=false", &url, "."],
        );
        settle(other.path());
        (dir, bare, other)
    }

    #[test]
    fn the_last_commit_takes_what_is_staged_and_goes_back() {
        let dir = repo();
        let root = dir.path();
        let was = last(root).unwrap();
        assert_eq!((was.message.as_str(), was.parents), ("Second", 1));
        put(root, "b.txt", "b\n");
        run(root, &["add", "b.txt"]);
        amend(root, was.id, "Second, with b").unwrap();
        assert_eq!(
            run(root, &["log", "--format=%s"]),
            "Second, with b\nFirst\n"
        );
        assert_eq!(status(root), "");
        // The one before it is no longer the last: it is not amended again by mistake.
        assert!(
            amend(root, was.id, "Again")
                .unwrap_err()
                .contains("moved on")
        );
        let now = last(root).unwrap().id;
        back_to(root, now, was.id).unwrap();
        assert_eq!(run(root, &["log", "--format=%s"]), "Second\nFirst\n");
        assert_eq!(status(root), "A  b.txt\n");
    }

    #[test]
    fn a_commit_undone_leaves_its_changes_staged_and_a_pushed_or_first_one_stays() {
        let (dir, _bare, _other) = cloned();
        let root = dir.path();
        let pushed = last(root).unwrap();
        assert!(pushed.pushed);
        assert_eq!(
            undo_commit(root, pushed.id).unwrap_err(),
            "The last commit is pushed already"
        );
        commit(root, "a.txt", "three\n", "Third");
        let third = last(root).unwrap();
        assert!(!third.pushed);
        undo_commit(root, third.id).unwrap();
        assert_eq!(last(root).unwrap().id, pushed.id);
        assert_eq!(
            (status(root), read(root, "a.txt")),
            ("M  a.txt\n".into(), "three\n".into())
        );
        back_to(root, pushed.id, third.id).unwrap();
        assert_eq!(status(root), "");

        let first = TempDir::new().unwrap();
        run(first.path(), &["init", "-q"]);
        assert_eq!(last(first.path()), None);
        settle(first.path());
        commit(first.path(), "a.txt", "one\n", "First");
        let only = last(first.path()).unwrap();
        assert!(
            undo_commit(first.path(), only.id)
                .unwrap_err()
                .contains("first commit")
        );
    }

    #[test]
    fn a_commit_on_the_remotes_main_line_is_not_amended() {
        let (dir, _bare, _other) = cloned();
        let root = dir.path();
        // The project's page is on the remote with an address on the web.
        run(
            root,
            &["config", "url./nowhere/.insteadOf", "https://github.com/"],
        );
        let mut now = last(root).unwrap();
        now.on_main = true;
        assert!(now.no_amend().is_some());
        now.on_main = false;
        assert!(now.no_amend().is_none());
    }

    #[test]
    fn a_files_changes_go_and_come_back_as_they_were() {
        let dir = repo();
        let root = dir.path();
        // Partly staged: what is not staged goes alone.
        put(root, "a.txt", "staged\n");
        run(root, &["add", "a.txt"]);
        put(root, "a.txt", "staged\nmore\n");
        put(root, "i.txt", "another file\n");
        put(root, "[i].txt", "new\n");
        let before = status(root);
        let kept = discard(root, &["a.txt"], false).unwrap();
        assert_eq!(read(root, "a.txt"), "staged\n");
        undiscard(root, &kept).unwrap();
        assert_eq!(
            (status(root), read(root, "a.txt")),
            (before.clone(), "staged\nmore\n".into())
        );
        // All of it, back to HEAD's.
        let kept = discard(root, &["a.txt"], true).unwrap();
        assert_eq!(read(root, "a.txt"), "one\ntwo\n");
        undiscard(root, &kept).unwrap();
        assert_eq!(status(root), before);
        // A new file is deleted, itself alone; a name is no pattern.
        let kept = discard(root, &["[i].txt"], false).unwrap();
        assert!(!root.join("[i].txt").exists() && root.join("i.txt").exists());
        undiscard(root, &kept).unwrap();
        assert_eq!(
            (status(root), read(root, "[i].txt")),
            (before, "new\n".into())
        );
    }

    #[test]
    fn a_new_staged_file_and_a_deleted_one_are_discarded_too() {
        let dir = repo();
        let root = dir.path();
        std::fs::create_dir(root.join("sub")).unwrap();
        put(root, "sub/b.txt", "b\n");
        run(root, &["add", "-A"]);
        std::fs::remove_file(root.join("a.txt")).unwrap();
        let kept = discard(root, &["sub/b.txt"], true).unwrap();
        assert_eq!(status(root), " D a.txt\n");
        std::fs::remove_dir(root.join("sub")).unwrap();
        undiscard(root, &kept).unwrap();
        assert_eq!(status(root), " D a.txt\nA  sub/b.txt\n");
        let kept = discard(root, &["a.txt"], false).unwrap();
        assert_eq!(read(root, "a.txt"), "one\ntwo\n");
        // Changed since: Undo writes over nothing.
        put(root, "a.txt", "mine\n");
        assert!(
            undiscard(root, &kept)
                .unwrap_err()
                .contains("changed since")
        );
        assert_eq!(read(root, "a.txt"), "mine\n");
    }

    #[test]
    fn stashes_are_listed_looked_at_and_brought_back() {
        let dir = repo();
        let root = dir.path();
        assert!(stashes(root).is_empty());
        put(root, "a.txt", "one\nTWO\n");
        put(root, "new.txt", "new\n");
        run(root, &["stash", "push", "-q", "-u", "-m", "Half of it"]);
        put(root, "a.txt", "ONE\ntwo\n");
        run(root, &["stash", "push", "-q"]);
        let list = stashes(root);
        let said: Vec<_> = (list.iter())
            .map(|s| (s.branch.as_str(), s.words.as_str(), s.files))
            .collect();
        assert_eq!(said, [("main", "Second", 1), ("main", "Half of it", 2)]);
        // Its new file is among what is compared; the same commit each time it is looked at.
        let (base, whole) = stash_sides(root, list[1].id).unwrap();
        assert_eq!(base, last(root).unwrap().id);
        let files = run(
            root,
            &["diff", "--name-only", &base.to_string(), &whole.to_string()],
        );
        assert_eq!(files, "a.txt\nnew.txt\n");
        assert_eq!(stash_sides(root, list[1].id).unwrap().1, whole);
        assert_eq!(stash_sides(root, list[0].id).unwrap().1, list[0].id);
        unstash(root, list[1].id).unwrap();
        assert_eq!(status(root), " M a.txt\n?? new.txt\n");
        // The other changes the same file: refused, and it stays in the list.
        assert!(
            unstash(root, list[0].id)
                .unwrap_err()
                .contains("in the way")
        );
        run(root, &["commit", "-q", "-am", "Third"]);
        commit(root, "a.txt", "uno\ntwo\n", "Fourth");
        assert!(
            unstash(root, list[0].id)
                .unwrap_err()
                .contains("same lines")
        );
        assert_eq!(stashes(root).len(), 1);
    }

    /// Git leaves the stash's new files behind when it refuses the rest: they would stop the next try.
    #[test]
    fn a_stash_refused_leaves_nothing_behind() {
        let dir = repo();
        let root = dir.path();
        put(root, "a.txt", "one\nTWO\n");
        std::fs::create_dir(root.join("dir")).unwrap();
        put(root, "dir/new.txt", "new\n");
        run(root, &["stash", "push", "-q", "-u"]);
        let id = stashes(root)[0].id;
        put(root, "a.txt", "ONE\ntwo\n");
        assert!(unstash(root, id).unwrap_err().contains("in the way"));
        assert!(!root.join("dir/new.txt").exists());
        assert_eq!(stashes(root).len(), 1);
        // One that was here already is the user's, whatever it holds.
        std::fs::create_dir_all(root.join("dir")).unwrap();
        put(root, "dir/new.txt", "new\n");
        assert!(unstash(root, id).is_err());
        assert_eq!(read(root, "dir/new.txt"), "new\n");
        std::fs::remove_file(root.join("dir/new.txt")).unwrap();
        run(root, &["checkout", "-q", "--", "a.txt"]);
        unstash(root, id).unwrap();
        assert_eq!(read(root, "dir/new.txt"), "new\n");
        assert_eq!(read(root, "a.txt"), "one\nTWO\n");
    }

    #[test]
    fn pull_moves_forward_and_never_merges() {
        let (dir, _bare, other) = cloned();
        let root = dir.path();
        assert_eq!(pull(root), Ok(0));
        commit(other.path(), "a.txt", "theirs\n", "Theirs");
        run(other.path(), &["push", "-q"]);
        put(root, "a.txt", "mine\n");
        assert!(pull(root).unwrap_err().contains("in the way"));
        run(root, &["checkout", "-q", "--", "a.txt"]);
        assert_eq!(pull(root), Ok(1));
        assert_eq!(read(root, "a.txt"), "theirs\n");
        commit(other.path(), "a.txt", "theirs again\n", "Theirs again");
        run(other.path(), &["push", "-q"]);
        commit(root, "b.txt", "b\n", "Mine");
        let was = last(root).unwrap().id;
        assert!(pull(root).unwrap_err().contains("different ways"));
        assert_eq!(last(root).unwrap().id, was);
    }

    #[test]
    fn the_commits_that_add_or_take_out_a_text_are_found() {
        let dir = repo();
        let root = dir.path();
        commit(root, "a.txt", "one\n", "Third");
        let tip = last(root).unwrap().id;
        let (tx, rx) = std::sync::mpsc::channel();
        let running = touching(root, tip, "TWO", move |id| {
            tx.send(id).ok();
        });
        let found: Vec<Oid> = rx.iter().map_while(|id| id).collect();
        drop(running);
        let subjects: Vec<String> = (found.iter())
            .map(|id| {
                run(root, &["log", "-1", "--format=%s", &id.to_string()])
                    .trim()
                    .to_owned()
            })
            .collect();
        assert_eq!(subjects, ["Third", "Second"]);
    }
}
