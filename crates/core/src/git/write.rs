//! What Artoo writes to the repository of the working tree, each on the user's own act (the owner, 2026-12-13): a
//! file staged or unstaged from its box in Changes, a commit from the panel's foot, the changes stashed from the
//! page's bar and that undone from its toast. Run with the `git` CLI, as `fetch` is, so the user's hooks, signing and
//! config apply. Each blocks; run it off the main thread. The error is a sentence a person can act on.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// Paths `paths` staged as they are on disk: a change, a new file, a deleted one (`git add -A`).
pub fn stage(root: &Path, paths: &[&str]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    git(root, &[&["add", "-A", "--"], paths].concat(), None).map(drop)
}

/// Paths `paths` taken out of the index, back to how HEAD has them; in a repository with no commit yet, out of it
/// altogether. What is on disk stays.
pub fn unstage(root: &Path, paths: &[&str]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    if git(root, &["rev-parse", "--verify", "-q", "HEAD"], None).is_ok() {
        git(
            root,
            &[&["restore", "--staged", "--"], paths].concat(),
            None,
        )
        .map(drop)
    } else {
        git(
            root,
            &[&["rm", "--cached", "-r", "-q", "--"], paths].concat(),
            None,
        )
        .map(drop)
    }
}

/// What is staged committed with `message` (its hooks run); the new commit's short sha.
pub fn commit(root: &Path, message: &str) -> Result<String, String> {
    if message.trim().is_empty() {
        return Err("Say what changed first".to_owned());
    }
    git(root, &["commit", "-q", "--file=-"], Some(message))?;
    git(root, &["rev-parse", "--short", "HEAD"], None).map(|s| s.trim().to_owned())
}

/// A suggested change to write into the working tree (Design round 70 D1): lines `from..=to` of `path`, 1-based, read
/// `was` on the version commented on; they become `lines`, none for lines taken out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub path: String,
    pub from: u32,
    pub to: u32,
    pub was: Vec<String>,
    pub lines: Vec<String>,
}

/// Suggested changes `edits` committed on branch `branch` as one commit, `message` its message (Design round 70 D1:
/// Apply, the batch): while that branch is checked out, its files with no changes of their own, and each edit's lines
/// still as they were. The commit takes those files alone; what else is staged stays staged. Its short sha.
pub fn commit_edits(
    root: &Path,
    branch: &str,
    edits: &[Edit],
    message: &str,
) -> Result<String, String> {
    let files = apply_edits(root, branch, edits)?;
    let paths: Vec<&str> = files.iter().map(String::as_str).collect();
    git(root, &[&["add", "--"], &paths[..]].concat(), None)?;
    git(
        root,
        &[&["commit", "-q", "--file=-", "--"], &paths[..]].concat(),
        Some(message),
    )?;
    git(root, &["rev-parse", "--short", "HEAD"], None).map(|s| s.trim().to_owned())
}

/// Edits `edits` written into the working tree while branch `branch` is checked out: each file's lines replaced
/// where they still read as they did. Nothing is written when one of them no longer applies, or when a file has
/// changes of its own. The files written.
pub fn apply_edits(root: &Path, branch: &str, edits: &[Edit]) -> Result<Vec<String>, String> {
    let head = git(root, &["rev-parse", "--abbrev-ref", "HEAD"], None)?;
    if head.trim() != branch {
        return Err(format!("Check out {branch} to apply its suggestions"));
    }
    let mut paths: Vec<&str> = edits.iter().map(|e| e.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    let dirty = git(
        root,
        &[&["status", "--porcelain", "--"], &paths[..]].concat(),
        None,
    )?;
    if let Some(line) = dirty.lines().next() {
        let path = line.get(3..).unwrap_or(line);
        return Err(format!(
            "{path} has changes of its own: commit or stash them first"
        ));
    }
    let mut written = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(root.join(path))
            .map_err(|e| format!("Can't read {path}: {e}"))?;
        let mine: Vec<&Edit> = edits.iter().filter(|e| e.path == path).collect();
        let text = edit_text(&text, &mine)
            .map_err(|line| format!("{path} changed at line {line} since the suggestion"))?;
        written.push((path, text));
    }
    for (path, text) in &written {
        std::fs::write(root.join(path), text).map_err(|e| format!("Can't write {path}: {e}"))?;
    }
    Ok(written.into_iter().map(|(p, _)| p.to_owned()).collect())
}

/// `text` with `edits` made, the last lines first so the numbers of the earlier ones hold; the line of the first that
/// no longer reads as it did, or that overlaps another, else. The file's own line ending is kept.
pub fn edit_text(text: &str, edits: &[&Edit]) -> Result<String, u32> {
    let mut edits = edits.to_vec();
    edits.sort_by_key(|e| std::cmp::Reverse(e.from));
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    let mut floor = u32::MAX;
    for e in edits {
        let (from, to) = (e.from as usize, e.to as usize);
        if e.from == 0 || to < from || e.to >= floor || to > lines.len() {
            return Err(e.from);
        }
        let now: Vec<&str> = (lines[from - 1..to].iter())
            .map(|l| l.trim_end_matches(['\n', '\r']))
            .collect();
        if now != e.was.iter().map(String::as_str).collect::<Vec<_>>() {
            return Err(e.from);
        }
        let closed = lines[to - 1].ends_with('\n');
        let mut new: Vec<String> = e.lines.iter().map(|l| format!("{l}{ending}")).collect();
        if !closed && let Some(last) = new.last_mut() {
            last.truncate(last.trim_end_matches(['\n', '\r']).len());
        }
        lines.splice(from - 1..to, new);
        floor = e.from;
    }
    Ok(lines.concat())
}

/// Every change of the working tree put away, new files too (`git stash push -u`); the tree is as HEAD has it after.
/// The stash made, by its commit, for `unstash`; with nothing to put away, an error rather than a stash that is not.
pub fn stash(root: &Path) -> Result<String, String> {
    let top = || git(root, &["rev-parse", "-q", "--verify", "refs/stash"], None).ok();
    let before = top();
    git(root, &["stash", "push", "--include-untracked", "-q"], None)?;
    match top() {
        Some(made) if Some(&made) != before.as_ref() => Ok(made.trim().to_owned()),
        _ => Err("Nothing to stash".to_owned()),
    }
}

/// Stash `made` put back as it was, what was staged staged again (`git stash pop --index`): Stash undone. That stash
/// and no other, wherever newer ones put it in the list.
pub fn unstash(root: &Path, made: &str) -> Result<(), String> {
    let list = git(root, &["stash", "list", "--format=%H"], None)?;
    let Some(at) = list.lines().position(|sha| sha.trim() == made) else {
        return Err("That stash is no longer there".to_owned());
    };
    git(
        root,
        &["stash", "pop", "--index", "-q", &format!("stash@{{{at}}}")],
        None,
    )
    .map(drop)
}

/// A local branch deleted, as `restore_branches` puts it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    pub name: String,
    pub tip: String,
    /// `origin/feature/x`, when it had one.
    pub upstream: Option<String>,
}

/// Local branches `names` deleted here, whether git knows them merged or not (a squash is none it sees); the remote's
/// stay. Those that went, and why the first that did not stayed.
pub fn delete_branches(root: &Path, names: &[String]) -> (Vec<Gone>, Option<String>) {
    let mut gone = Vec::new();
    let mut why = None;
    for name in names {
        let full = format!("refs/heads/{name}");
        let read = |format: &str| {
            git(
                root,
                &["for-each-ref", &format!("--format={format}"), &full],
                None,
            )
            .map(|s| s.trim().to_owned())
        };
        let done = read("%(objectname)").and_then(|tip| {
            let upstream = read("%(upstream:short)").ok().filter(|u| !u.is_empty());
            git(root, &["branch", "-q", "-D", "--", name], None)?;
            Ok(Gone {
                name: name.clone(),
                tip,
                upstream,
            })
        });
        match done {
            Ok(one) => gone.push(one),
            Err(e) => why = why.or(Some(e)),
        }
    }
    (gone, why)
}

/// Branches deleted put back where they were, their upstreams too: Delete undone. One made again since stays as it is.
pub fn restore_branches(root: &Path, gone: &[Gone]) -> Result<(), String> {
    for b in gone {
        git(root, &["branch", "-q", "--", &b.name, &b.tip], None)?;
        if let Some(up) = &b.upstream {
            // Its remote branch may be gone by now: the branch is back all the same.
            let to = format!("--set-upstream-to={up}");
            git(root, &["branch", "-q", &to, "--", &b.name], None).ok();
        }
    }
    Ok(())
}

/// `git -C root <args>`, `stdin` given it; its output, or why it failed.
fn git(root: &Path, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "git is not installed".to_owned())?;
    if let (Some(words), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(words.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let said = if said.trim().is_empty() {
        String::from_utf8_lossy(&out.stdout)
    } else {
        said
    };
    Err(explain(&said))
}

/// Git's words as a sentence: who you are not set said plainly; else its last lines (a hook's own words end its
/// output), `error:` and `fatal:` dropped.
fn explain(said: &str) -> String {
    if said.contains("Please tell me who you are") || said.contains("Author identity unknown") {
        return "Git doesn't know who you are: set user.name and user.email".to_owned();
    }
    if [
        "nothing to commit",
        "no changes added to commit",
        "nothing added to commit",
    ]
    .iter()
    .any(|w| said.contains(w))
    {
        return "Nothing is staged".to_owned();
    }
    let lines: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("hint:"))
        .collect();
    let tail = &lines[lines.len().saturating_sub(3)..];
    let words = tail
        .iter()
        .map(|l| {
            l.trim_start_matches("error: ")
                .trim_start_matches("fatal: ")
        })
        .collect::<Vec<_>>()
        .join(" ");
    match words.is_empty() {
        true => "Git refused it".to_owned(),
        false => words,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_suggestion_replaces_its_lines_only_while_they_read_as_they_did() {
        let edit = |from, to, was: &[&str], lines: &[&str]| Edit {
            path: "a.kt".into(),
            from,
            to,
            was: was.iter().map(|s| s.to_string()).collect(),
            lines: lines.iter().map(|s| s.to_string()).collect(),
        };
        let text = "one\ntwo\nthree\n";
        let swap = edit(2, 2, &["two"], &["TWO", "two and a half"]);
        assert_eq!(
            edit_text(text, &[&swap]).as_deref(),
            Ok("one\nTWO\ntwo and a half\nthree\n")
        );
        // The line changed since: not applied, its line said.
        let stale = edit(2, 2, &["2"], &["TWO"]);
        assert_eq!(edit_text(text, &[&stale]), Err(2));
        // Lines taken out; two edits of one file, the later first, the numbers holding.
        let gone = edit(1, 1, &["one"], &[]);
        let last = edit(3, 3, &["three"], &["3"]);
        assert_eq!(edit_text(text, &[&gone, &last]).as_deref(), Ok("two\n3\n"));
        // Overlapping edits are refused; a file's CRLF and its open last line are kept.
        assert!(edit_text(text, &[&edit(1, 2, &["one", "two"], &["x"]), &swap]).is_err());
        let crlf = "a\r\nb";
        assert_eq!(
            edit_text(crlf, &[&edit(2, 2, &["b"], &["B", "C"])]).as_deref(),
            Ok("a\r\nB\r\nC")
        );
    }

    use super::*;
    use tempfile::TempDir;

    fn run(root: &Path, args: &[&str]) -> String {
        git(root, args, None).unwrap()
    }

    /// A repository with one commit of `a.txt`, its identity its own.
    fn repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        run(root, &["init", "-q", "-b", "main"]);
        run(root, &["config", "user.name", "Test"]);
        run(root, &["config", "user.email", "test@example.com"]);
        run(root, &["config", "commit.gpgsign", "false"]);
        std::fs::write(root.join("a.txt"), "one\n").unwrap();
        run(root, &["add", "a.txt"]);
        run(root, &["commit", "-q", "-m", "First"]);
        dir
    }

    #[test]
    fn deleted_branches_come_back_where_they_were() {
        let dir = repo();
        let root = dir.path();
        run(root, &["checkout", "-q", "-b", "fix/one"]);
        std::fs::write(root.join("b.txt"), "b\n").unwrap();
        run(root, &["add", "b.txt"]);
        run(root, &["commit", "-q", "-m", "Second"]);
        let tip = run(root, &["rev-parse", "HEAD"]).trim().to_owned();
        run(root, &["checkout", "-q", "main"]);
        // Not merged as git sees it (a squash): it goes all the same; the one checked out stays, said.
        let (gone, why) = delete_branches(root, &["fix/one".into(), "main".into()]);
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].tip, tip);
        assert!(why.is_some());
        assert!(!run(root, &["branch"]).contains("fix/one"));
        restore_branches(root, &gone).unwrap();
        assert_eq!(run(root, &["rev-parse", "fix/one"]).trim(), tip);
    }

    fn status(root: &Path) -> String {
        run(root, &["status", "--porcelain"])
    }

    #[test]
    fn a_suggestion_commits_alone_on_its_branch_and_never_over_changes_of_its_file() {
        let dir = repo();
        let root = dir.path();
        // Windows' git checks files out with CRLF, which the edit keeps; this one reads as committed.
        run(root, &["config", "core.autocrlf", "false"]);
        std::fs::write(root.join("b.txt"), "staged\n").unwrap();
        run(root, &["add", "b.txt"]);
        let edit = Edit {
            path: "a.txt".into(),
            from: 1,
            to: 1,
            was: vec!["one".into()],
            lines: vec!["ONE".into()],
        };
        let msg = "Apply suggestion from code review";
        let refused = commit_edits(root, "feature", std::slice::from_ref(&edit), msg);
        assert_eq!(
            refused.unwrap_err(),
            "Check out feature to apply its suggestions"
        );
        std::fs::write(root.join("a.txt"), "one\nmine\n").unwrap();
        let refused = commit_edits(root, "main", std::slice::from_ref(&edit), msg).unwrap_err();
        assert!(
            refused.starts_with("a.txt has changes of its own"),
            "{refused}"
        );
        run(root, &["checkout", "-q", "--", "a.txt"]);
        commit_edits(root, "main", &[edit], msg).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("a.txt")).unwrap(),
            "ONE\n"
        );
        assert_eq!(run(root, &["log", "-1", "--format=%s"]).trim(), msg);
        // What else was staged stays staged, out of the commit.
        assert_eq!(status(root), "A  b.txt\n");
    }

    #[test]
    fn a_file_staged_unstaged_and_committed() {
        let dir = repo();
        let root = dir.path();
        std::fs::write(root.join("a.txt"), "two\n").unwrap();
        std::fs::write(root.join("b.txt"), "new\n").unwrap();
        stage(root, &["a.txt", "b.txt"]).unwrap();
        assert_eq!(status(root), "M  a.txt\nA  b.txt\n");
        unstage(root, &["b.txt"]).unwrap();
        assert_eq!(status(root), "M  a.txt\n?? b.txt\n");
        let sha = commit(root, "Say two\n\nThe body.").unwrap();
        assert!(sha.len() >= 7);
        assert_eq!(status(root), "?? b.txt\n");
        assert_eq!(
            run(root, &["log", "-1", "--format=%s|%b"]).trim(),
            "Say two|The body."
        );
        assert_eq!(commit(root, "Again").unwrap_err(), "Nothing is staged");
        assert_eq!(commit(root, "  ").unwrap_err(), "Say what changed first");
    }

    #[test]
    fn a_deleted_file_is_staged_as_gone() {
        let dir = repo();
        let root = dir.path();
        std::fs::remove_file(root.join("a.txt")).unwrap();
        stage(root, &["a.txt"]).unwrap();
        assert_eq!(status(root), "D  a.txt\n");
    }

    #[test]
    fn stash_puts_everything_away_and_unstash_brings_it_back_staged_as_it_was() {
        let dir = repo();
        let root = dir.path();
        std::fs::write(root.join("a.txt"), "two\n").unwrap();
        std::fs::write(root.join("b.txt"), "new\n").unwrap();
        stage(root, &["a.txt"]).unwrap();
        let made = stash(root).unwrap();
        assert_eq!(status(root), "");
        // A newer stash over it: Undo still puts back its own.
        std::fs::write(root.join("c.txt"), "later\n").unwrap();
        let later = stash(root).unwrap();
        assert_ne!(made, later);
        unstash(root, &made).unwrap();
        assert_eq!(status(root), "M  a.txt\n?? b.txt\n");
        assert_eq!(
            unstash(root, &made).unwrap_err(),
            "That stash is no longer there"
        );
    }

    #[test]
    fn nothing_to_stash_is_said_and_makes_no_stash() {
        let dir = repo();
        let root = dir.path();
        assert_eq!(stash(root).unwrap_err(), "Nothing to stash");
        assert_eq!(run(root, &["stash", "list"]), "");
    }

    #[test]
    fn unstaging_before_the_first_commit_takes_it_out_of_the_index() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        run(root, &["init", "-q"]);
        std::fs::write(root.join("a.txt"), "one\n").unwrap();
        stage(root, &["a.txt"]).unwrap();
        unstage(root, &["a.txt"]).unwrap();
        assert_eq!(status(root), "?? a.txt\n");
    }

    #[test]
    fn a_hook_that_refuses_says_its_own_words() {
        let dir = repo();
        let root = dir.path();
        let hook = root.join(".git/hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\necho 'lint: 2 problems' >&2\nexit 1\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(root.join("a.txt"), "two\n").unwrap();
        stage(root, &["a.txt"]).unwrap();
        assert_eq!(commit(root, "Two").unwrap_err(), "lint: 2 problems");
    }
}
