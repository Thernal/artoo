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

    fn status(root: &Path) -> String {
        run(root, &["status", "--porcelain"])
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
