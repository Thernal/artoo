//! `open_changes` (#149): what an agent changed, opened for the reviewer as a row under Branches —
//! two refs compared, or the working tree. The refs are read here, in the agent's folder; the app
//! is told their commits, so it compares what the agent meant. `comment_changes`: the agent's own
//! comments on lines of those changes and a general one on the whole, which `open_changes` can
//! carry too (the owner, 2026-12-22: an agent comments as the reviewer does, no notes of its own).

use crate::agents::{Bus, What, event};
use crate::git::{DiffSettings, Repo};
use crate::review::{Comment, Reply, State};
use artoo_agents_api::comment::{IN_BRANCHES, Sent};
use serde_json::Value;
use std::path::Path;

/// A side as the agent named it, `HEAD` as the branch it stands for, and its commit.
fn side(repo: &Repo, name: &str) -> Result<(String, git2::Oid), String> {
    let id = repo.resolve(name).map_err(|_| {
        format!("{name} is not a branch, tag or commit here: name one that is, or fetch it first.")
    })?;
    let name = if name.trim() == "HEAD" {
        repo.head_branch()
            .unwrap_or_else(|| id.to_string()[..8].to_owned())
    } else {
        name.trim().to_owned()
    };
    Ok((name, id))
}

/// The changes an agent names: the event that opens them, how they are said, the paths they
/// change, where a comment on a path reads its line — the working tree in this folder, or the
/// head's commit —, and their name and branch as a comment on them keeps them.
struct Changes {
    what: What,
    said: String,
    paths: Vec<String>,
    head: Option<git2::Oid>,
    name: String,
    branch: Option<String>,
}

fn changes(repo: &Repo, here: &Path, project: &Path, args: &Value) -> Result<Changes, String> {
    let text = |key: &str| args[key].as_str().map(str::trim).filter(|s| !s.is_empty());
    if args["working_tree"].as_bool().unwrap_or(false) {
        // Artoo shows the project's main working tree; a linked worktree's changes are not
        // in it.
        if here != project {
            return Err(format!(
                "This folder is a worktree of {}; Artoo shows that project's own working tree, not this one. \
                 Commit the work and open it as a comparison (base and head) instead.",
                project.display()
            ));
        }
        let unstaged = args["unstaged"].as_bool().unwrap_or(false);
        let tree = repo
            .working_tree(DiffSettings::default(), unstaged)
            .map_err(|e| format!("{e:#}"))?;
        if tree.files.is_empty() {
            return Err("The working tree has no changes: nothing to open.".to_owned());
        }
        return Ok(Changes {
            what: What::WorkingTree { unstaged },
            said: format!(
                "the working tree{} — {} path(s) changed",
                if unstaged { ", not staged only" } else { "" },
                tree.files.len()
            ),
            paths: tree.files.iter().map(|f| f.path().to_owned()).collect(),
            head: None,
            name: "the working tree".to_owned(),
            branch: repo.head_branch(),
        });
    }
    let base_name = text("base")
        .map(str::to_owned)
        .or_else(|| repo.default_branch())
        .ok_or("base is missing: the ref the changes are compared against")?;
    // The main line is here as a local branch, or only as origin's.
    let base = side(repo, &base_name)
        .or_else(|e| side(repo, &format!("origin/{base_name}")).map_err(|_| e))?;
    let head = side(repo, text("head").unwrap_or("HEAD"))?;
    if base.1 == head.1 {
        return Err(format!(
            "{} and {} are the same commit: nothing to compare. Name the head that has the changes.",
            base.0, head.0
        ));
    }
    let direct = args["direct"].as_bool().unwrap_or(false);
    let compared = repo
        .compare(base.1, head.1, !direct, DiffSettings::default())
        .map_err(|e| format!("{e:#}"))?;
    let (added, removed) = compared
        .files
        .iter()
        .fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
    Ok(Changes {
        said: format!(
            "{} … {}, {} — {} file(s), +{added} −{removed}",
            base.0,
            head.0,
            if direct {
                "directly"
            } else {
                "since their merge base"
            },
            compared.files.len(),
        ),
        what: What::Compare {
            base: base.0,
            base_id: base.1.to_string(),
            head: head.0.clone(),
            head_id: head.1.to_string(),
            direct,
        },
        paths: compared.files.iter().map(|f| f.path().to_owned()).collect(),
        head: Some(head.1),
        name: head.0.clone(),
        branch: Some(head.0),
    })
}

/// The agent's comments on lines of `changes`, then its general one: each on a path they change and a line the file
/// has there, its text kept to find it again, begun by the agent and for the reviewer to read; refused with why,
/// naming the paths that changed.
fn comments(
    repo: &Repo,
    here: &Path,
    changes: &Changes,
    session: Option<String>,
    args: &Value,
) -> Result<Vec<Comment>, String> {
    let given = args["comments"].as_array().cloned().unwrap_or_default();
    let now = crate::agents::now();
    let agent = crate::agents::agent_name();
    // Begun by the agent: its words its first reply, sent from its chat, waiting for the reviewer to read.
    let begun = |path: String, line: u32, code: String, body: String| Comment {
        path,
        line,
        code,
        at: changes.name.clone(),
        written: now,
        commit: changes.head.map(|h| h.to_string()),
        state: State::Addressed,
        sent: Some(Sent {
            session: session.clone().unwrap_or_default(),
            delivered: true,
            at: now,
            ..Default::default()
        }),
        replies: vec![Reply {
            uid: crate::agents::uid(),
            body,
            at: now,
            ..Default::default()
        }],
        branch: changes.branch.clone(),
        page: Some(IN_BRANCHES.to_owned()),
        by: Some(agent.clone()),
        ..Default::default()
    };
    let mut out = Vec::with_capacity(given.len() + 1);
    for n in &given {
        let path = n["path"].as_str().unwrap_or_default().trim().to_owned();
        let body = n["text"].as_str().unwrap_or_default().trim().to_owned();
        let line = n["line"].as_u64().unwrap_or(0) as u32;
        if body.is_empty() {
            return Err(format!("The comment on {path}:{line} has no text."));
        }
        if !changes.paths.contains(&path) {
            let mut listed: Vec<&str> = changes.paths.iter().take(30).map(String::as_str).collect();
            if changes.paths.len() > listed.len() {
                listed.push("…");
            }
            return Err(format!(
                "{path} is not one of the changed files. They are:\n{}",
                listed.join("\n")
            ));
        }
        let text = match changes.head {
            Some(head) => repo.file_at(head, &path),
            None => std::fs::read_to_string(here.join(&path)).ok(),
        }
        .unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let Some(code) = (line as usize).checked_sub(1).and_then(|i| lines.get(i)) else {
            return Err(format!(
                "{path} has no line {line}: it has {} line(s) in these changes.",
                lines.len()
            ));
        };
        out.push(begun(path, line, (*code).to_owned(), body));
    }
    let general = args["general"].as_str().unwrap_or_default().trim();
    if !general.is_empty() {
        out.push(begun(String::new(), 0, String::new(), general.to_owned()));
    }
    Ok(out)
}

/// How many comments `comments` are, the general one said apart: "3 comments and a general one".
fn counted(comments: &[Comment]) -> String {
    let general = comments.iter().filter(|c| c.is_general()).count();
    let lines = comments.len() - general;
    match (lines, general) {
        (0, 0) => String::new(),
        (0, _) => "a general comment".to_owned(),
        (n, 0) => format!("{n} comment(s)"),
        (n, _) => format!("{n} comment(s) and a general one"),
    }
}

pub fn open_changes(
    bus: &Bus,
    here: &Path,
    project: &Path,
    args: &Value,
) -> Result<String, String> {
    let repo =
        Repo::open(here).map_err(|_| format!("{} is not in a git repository", here.display()))?;
    let changes = changes(&repo, here, project, args)?;
    // Its comments with them, when the agent wrote some.
    let comments = comments(&repo, here, &changes, super::my_session(bus, project), args)?;
    let with = match counted(&comments) {
        said if said.is_empty() => said,
        said => format!(", with {said}"),
    };
    let what = if comments.is_empty() {
        changes.what
    } else {
        What::Comments {
            changes: Box::new(changes.what),
            comments,
            open: true,
        }
    };
    bus.event(&event(project.to_path_buf(), what))
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Under Branches in Artoo: {}{with}.{}",
        changes.said,
        super::unseen(bus)
    ))
}

/// `draft_commit` (the owner, 2026-12-13): a commit message for the working tree, and the files it is of, opened
/// in the working tree's commit field for the reviewer to check, stage and commit. The files are checked here
/// against what changed; nothing is staged or committed.
pub fn draft_commit(
    bus: &Bus,
    here: &Path,
    project: &Path,
    args: &Value,
) -> Result<String, String> {
    let repo =
        Repo::open(here).map_err(|_| format!("{} is not in a git repository", here.display()))?;
    if here != project {
        return Err(format!(
            "This folder is a worktree of {}; Artoo commits in that project's own working tree, not this one.",
            project.display()
        ));
    }
    let message = args["message"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if message.is_empty() {
        return Err("message is missing: the commit's message".to_owned());
    }
    let tree = repo
        .working_tree(DiffSettings::default(), false)
        .map_err(|e| format!("{e:#}"))?;
    if tree.files.is_empty() {
        return Err("The working tree has no changes: nothing to commit.".to_owned());
    }
    let mut paths: Vec<String> = Vec::new();
    for path in (args["files"].as_array().into_iter().flatten()).filter_map(Value::as_str) {
        let path = path.trim().trim_start_matches("./").to_owned();
        if path.is_empty() || paths.contains(&path) {
            continue;
        }
        if !tree.files.iter().any(|f| f.path() == path) {
            return Err(format!(
                "{path} has no change in the working tree: name files that changed, from the repository's root."
            ));
        }
        paths.push(path);
    }
    let picked = match paths.len() {
        0 => "no file picked: it commits what the reviewer stages".to_owned(),
        n => format!("{n} file(s) picked"),
    };
    let subject = message.lines().next().unwrap_or_default().to_owned();
    bus.event(&event(
        project.to_path_buf(),
        What::Commit { message, paths },
    ))
    .map_err(|e| e.to_string())?;
    Ok(format!(
        "Your commit is drafted in Artoo: \"{subject}\", {picked}. The working tree opens under Branches with the message in its commit field and the files named over it, with Stage them. Nothing was staged or committed: the reviewer checks it, stages and commits. A new draft replaces this one.{}",
        super::unseen(bus)
    ))
}

/// `comment_changes`: the agent's comments on lines of the working tree or of a branch, and a general one, kept in
/// Artoo as comments it began, for the reviewer to read and answer; nothing opens and nothing goes to GitLab or
/// GitHub.
pub fn comment_changes(
    bus: &Bus,
    here: &Path,
    project: &Path,
    args: &Value,
) -> Result<String, String> {
    let repo =
        Repo::open(here).map_err(|_| format!("{} is not in a git repository", here.display()))?;
    let changes = changes(&repo, here, project, args)?;
    let comments = comments(&repo, here, &changes, super::my_session(bus, project), args)?;
    if comments.is_empty() {
        return Err(
            "No comments: give comments (path, line, text) on lines of the changes, or a general one.".into(),
        );
    }
    let said = format!("{} on {}", counted(&comments), changes.said);
    let what = What::Comments {
        changes: Box::new(changes.what),
        comments,
        open: false,
    };
    bus.event(&event(project.to_path_buf(), what))
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Left in Artoo as your comments: {said}. The reviewer reads them beside the diff and in the Agents window, and a reply comes back to you as a review comment; nothing was sent to GitLab or GitHub.{}",
        super::unseen(bus)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn changes_are_opened_by_their_commits_and_nothing_empty_is() {
        let dir = tempfile::TempDir::new().unwrap();
        let here = dir.path().join("clone");
        let git = git2::Repository::init(&here).unwrap();
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        std::fs::write(here.join("a.rs"), "one\n").unwrap();
        let mut index = git.index().unwrap();
        index.add_path(Path::new("a.rs")).unwrap();
        index.write().unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        let main = git
            .commit(Some("HEAD"), &sig, &sig, "one", &tree, &[])
            .unwrap();
        let name = git.head().unwrap().shorthand().unwrap().to_owned();
        let mut more = git.treebuilder(Some(&tree)).unwrap();
        more.insert("b.rs", git.blob(b"two\n").unwrap(), 0o100644)
            .unwrap();
        let more = git.find_tree(more.write().unwrap()).unwrap();
        let parent = git.find_commit(main).unwrap();
        let feature = git
            .commit(
                Some("refs/heads/feature"),
                &sig,
                &sig,
                "two",
                &more,
                &[&parent],
            )
            .unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let open = |args: Value| open_changes(&bus, &here, &here, &args);

        let said = open(json!({"base": name, "head": "feature"})).unwrap();
        assert!(
            said.starts_with(&format!("Under Branches in Artoo: {name} … feature, since their merge base — 1 file(s), +1 −0.")),
            "{said}"
        );
        let events = bus.events();
        assert_eq!(
            events[0].what,
            What::Compare {
                base: name.clone(),
                base_id: main.to_string(),
                head: "feature".into(),
                head_id: feature.to_string(),
                direct: false,
            }
        );
        // What is not here, or the same commit twice, is said and not opened.
        assert!(
            open(json!({"base": "nope"}))
                .unwrap_err()
                .contains("nope is not")
        );
        let same = open(json!({"base": name})).unwrap_err();
        assert!(same.contains("same commit"), "{same}");
        assert!(
            open(json!({"working_tree": true}))
                .unwrap_err()
                .contains("no changes")
        );
        std::fs::write(here.join("a.rs"), "one\nmore\n").unwrap();
        let said = open(json!({"working_tree": true, "unstaged": true})).unwrap();
        assert!(
            said.contains("the working tree, not staged only — 1 path(s)"),
            "{said}"
        );
        let events = bus.events();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .any(|e| e.what == What::WorkingTree { unstaged: true })
        );
    }

    #[test]
    fn a_commit_is_drafted_with_files_that_changed_and_nothing_is_written() {
        let dir = tempfile::TempDir::new().unwrap();
        let here = dir.path().join("clone");
        let git = git2::Repository::init(&here).unwrap();
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        std::fs::write(here.join("a.rs"), "one\n").unwrap();
        let mut index = git.index().unwrap();
        index.add_path(Path::new("a.rs")).unwrap();
        index.write().unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        git.commit(Some("HEAD"), &sig, &sig, "one", &tree, &[])
            .unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let draft = |args: Value| draft_commit(&bus, &here, &here, &args);

        let clean = draft(json!({"message": "Two"})).unwrap_err();
        assert!(clean.contains("no changes"), "{clean}");
        std::fs::write(here.join("a.rs"), "one\ntwo\n").unwrap();
        std::fs::write(here.join("b.rs"), "new\n").unwrap();
        assert!(draft(json!({})).unwrap_err().contains("message is missing"));
        let elsewhere = draft(json!({"message": "Two", "files": ["c.rs"]})).unwrap_err();
        assert!(elsewhere.contains("c.rs has no change"), "{elsewhere}");

        let said = draft(json!({"message": "Two\n\nWhy.", "files": ["./a.rs", "a.rs"]})).unwrap();
        assert!(said.contains("\"Two\", 1 file(s) picked"), "{said}");
        assert_eq!(
            bus.events()[0].what,
            What::Commit {
                message: "Two\n\nWhy.".into(),
                paths: vec!["a.rs".into()],
            }
        );
        // Nothing staged, nothing committed.
        let index = git.index().unwrap();
        assert_eq!(index.len(), 1);
        assert_eq!(
            git.head().unwrap().peel_to_commit().unwrap().message().ok(),
            Some("one")
        );
    }

    #[test]
    fn an_agents_comments_sit_on_lines_of_the_changes_and_are_refused_elsewhere() {
        let dir = tempfile::TempDir::new().unwrap();
        let here = dir.path().join("clone");
        let git = git2::Repository::init(&here).unwrap();
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        std::fs::write(here.join("a.rs"), "one\n").unwrap();
        let mut index = git.index().unwrap();
        index.add_path(Path::new("a.rs")).unwrap();
        index.write().unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        let main = git
            .commit(Some("HEAD"), &sig, &sig, "one", &tree, &[])
            .unwrap();
        let name = git.head().unwrap().shorthand().unwrap().to_owned();
        let mut more = git.treebuilder(Some(&tree)).unwrap();
        more.insert("b.rs", git.blob(b"two\nthree\n").unwrap(), 0o100644)
            .unwrap();
        let more = git.find_tree(more.write().unwrap()).unwrap();
        let parent = git.find_commit(main).unwrap();
        git.commit(
            Some("refs/heads/feature"),
            &sig,
            &sig,
            "two",
            &more,
            &[&parent],
        )
        .unwrap();
        let bus = Bus::at(dir.path().join("agents"));
        let comment = |args: Value| comment_changes(&bus, &here, &here, &args);
        let on = |comments: Value| json!({"base": name, "head": "feature", "comments": comments});

        let said = comment(json!({
            "base": name,
            "head": "feature",
            "general": "Adds b.",
            "comments": [
                {"path": "b.rs", "line": 2, "text": "Why three."},
                {"path": "b.rs", "line": 1, "text": "Why two."},
            ],
        }))
        .unwrap();
        assert!(
            said.starts_with("Left in Artoo as your comments: 2 comment(s) and a general one on "),
            "{said}"
        );
        assert!(said.contains("nothing was sent"), "{said}");
        let events = bus.events();
        let What::Comments {
            changes,
            comments,
            open,
        } = &events[0].what
        else {
            panic!("{:?}", events[0].what);
        };
        assert!(matches!(**changes, What::Compare { ref head, .. } if head == "feature"));
        assert!(!open);
        // Each begun by the agent, its words its first reply, waiting for the reviewer under Branches.
        assert_eq!(
            comments
                .iter()
                .map(|c| (c.line, c.code.as_str(), c.replies[0].body.as_str()))
                .collect::<Vec<_>>(),
            [
                (2, "three", "Why three."),
                (1, "two", "Why two."),
                (0, "", "Adds b.")
            ]
        );
        assert!(comments.iter().all(|c| c.by.is_some()
            && c.body.is_empty()
            && c.state == State::Addressed
            && c.page.as_deref() == Some(IN_BRANCHES)
            && c.branch.as_deref() == Some("feature")));
        assert!(comments[2].is_general() && comments[2].reads() == "feature");
        // A file the changes leave alone, a line the file has not, a comment with no text, nothing.
        let away = comment(on(json!([{"path": "a.rs", "line": 1, "text": "x"}]))).unwrap_err();
        assert!(
            away.contains("not one of the changed files") && away.contains("b.rs"),
            "{away}"
        );
        let past = comment(on(json!([{"path": "b.rs", "line": 9, "text": "x"}]))).unwrap_err();
        assert!(past.contains("has no line 9: it has 2"), "{past}");
        let blank = comment(on(json!([{"path": "b.rs", "line": 1, "text": " "}]))).unwrap_err();
        assert!(blank.contains("no text"), "{blank}");
        assert!(comment(on(json!([]))).unwrap_err().contains("No comments"));
        assert_eq!(bus.events().len(), 1);

        // The working tree's lines are read from the file; opened with them, it opens.
        std::fs::write(here.join("a.rs"), "one\nmore\n").unwrap();
        let said = open_changes(
            &bus,
            &here,
            &here,
            &json!({
                "working_tree": true,
                "comments": [{"path": "a.rs", "line": 2, "text": "Added."}],
            }),
        )
        .unwrap();
        assert!(said.contains("with 1 comment(s)."), "{said}");
        let events = bus.events();
        assert!(events.iter().any(|e| matches!(
            &e.what,
            What::Comments { changes, comments, open: true }
                if **changes == (What::WorkingTree { unstaged: false }) && comments[0].code == "more"
        )));
    }
}
