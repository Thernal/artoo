//! The commits that changed one file (Design round 96, C1), newest first, through its renames, as `git log --follow`
//! has them.

use super::Oid;
use std::path::Path;
use std::process::{Command, Stdio};

/// A commit that changed the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileCommit {
    pub id: Oid,
    pub author: String,
    pub time: i64,
    pub summary: String,
    pub added: usize,
    pub removed: usize,
    /// The file's path in that commit.
    pub path: String,
}

/// The commits reachable from `rev` that changed the file at `path`, the newest `most`. Blocks; run it off the main
/// thread.
pub fn file_log(root: &Path, rev: Oid, path: &str, most: usize) -> Result<Vec<FileCommit>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "log",
            "--follow",
            "--numstat",
            "--format=%x01%H%x00%an%x00%at%x00%s",
        ])
        .arg(format!("--max-count={most}"))
        .arg(rev.to_string())
        .arg("--")
        .arg(path)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "git is not installed".to_owned())?;
    if !out.status.success() {
        return Err("Git could not read the file's history".to_owned());
    }
    Ok(parse(&String::from_utf8_lossy(&out.stdout), path))
}

fn parse(out: &str, path: &str) -> Vec<FileCommit> {
    let mut path = path.to_owned();
    (out.split('\u{1}').skip(1))
        .filter_map(|one| {
            let (head, stat) = one.split_once('\n').unwrap_or((one, ""));
            let mut head = head.splitn(4, '\0');
            let id = Oid::from_str(head.next()?).ok()?;
            let (author, time) = (head.next()?.to_owned(), head.next()?.parse().ok()?);
            let summary = head.next()?.to_owned();
            // `12\t3\ta.kt`, a rename `1\t1\tlogin/{A.kt => B.kt}`; a binary file counts `-`.
            let mut stat =
                (stat.lines().find(|l| !l.trim().is_empty()).unwrap_or("")).splitn(3, '\t');
            let mut count = || stat.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let (added, removed) = (count(), count());
            let now = path.clone();
            if let Some(was) = stat.next().and_then(renamed_from) {
                path = was;
            }
            Some(FileCommit {
                id,
                author,
                time,
                summary,
                added,
                removed,
                path: now,
            })
        })
        .collect()
}

/// What a numstat's path was before the rename it says; `None` when it says none.
fn renamed_from(said: &str) -> Option<String> {
    if let (Some(open), Some(close)) = (said.find('{'), said.find('}'))
        && let Some((was, _)) = said[open + 1..close].split_once(" => ")
    {
        let whole = format!("{}{was}{}", &said[..open], &said[close + 1..]);
        return Some(whole.replace("//", "/"));
    }
    said.split_once(" => ").map(|(was, _)| was.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_followed_through_its_renames() {
        let sha = |c: char| c.to_string().repeat(40);
        let out = format!(
            "\u{1}{}\0Ann\0300\0Newest\n\n2\t1\tui/{{A.kt => B.kt}}\n\u{1}{}\0Ben\0200\0Older\n\n12\t0\tui/A.kt\n",
            sha('a'),
            sha('b')
        );
        let log = parse(&out, "ui/B.kt");
        assert_eq!(log.len(), 2);
        assert_eq!((log[0].added, log[0].removed), (2, 1));
        assert_eq!(log[0].path, "ui/B.kt");
        assert_eq!(log[1].path, "ui/A.kt");
        assert_eq!(log[1].summary, "Older");
        assert_eq!(renamed_from("a/{ => b}/c.kt").as_deref(), Some("a/c.kt"));
        assert_eq!(renamed_from("old.kt => new.kt").as_deref(), Some("old.kt"));
        assert_eq!(renamed_from("same.kt"), None);
    }
}
