//! A world built into a git repository: its files and history on `main`, each request's pushes on a branch of its
//! own (the older pushes kept under `refs/fixture/`), the ignored folders and the working tree's changes on disk.
//! Every commit has its author and a date before `NOW`, and git reads no configuration of the machine, so the same
//! world always gives the same hashes.

use crate::world::{DAY, NOW, Person, World};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The remote the fixture's requests belong to: an invented GitLab.
pub const REMOTE: &str = "https://gitlab.example.com/acme/payments-service.git";
pub const PROJECT: &str = "acme/payments-service";

/// One push of a request's branch, as the host lists its versions.
#[derive(Clone, Debug)]
pub struct Pushed {
    pub base: String,
    pub head: String,
    pub at: i64,
}

pub struct Built {
    pub dir: PathBuf,
    /// Each request's pushes, oldest first.
    pub pushes: BTreeMap<u64, Vec<Pushed>>,
    /// The commits on `main`, each message and its hash.
    pub commits: Vec<(String, String)>,
}

impl Built {
    /// `text` with each `{sha:<message>}` the hash of main's commit with that message, or with that first line, and
    /// each `{push:<iid>:<n>}` the head of request `iid`'s `n`th push (a version you read, say).
    pub fn shas(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (message, hash) in &self.commits {
            out = out.replace(&format!("{{sha:{message}}}"), hash);
            let subject = message.lines().next().unwrap_or_default();
            out = out.replace(&format!("{{sha:{subject}}}"), hash);
        }
        for (iid, pushes) in &self.pushes {
            for (n, p) in pushes.iter().enumerate() {
                out = out.replace(&format!("{{push:{iid}:{}}}", n + 1), &p.head);
            }
        }
        out
    }
}

struct Git<'a> {
    dir: &'a Path,
}

impl Git<'_> {
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.args(args)
            .current_dir(self.dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("LC_ALL", "C")
            .env("TZ", "UTC");
        c
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        let out = self.command(args).output().context("git")?;
        if !out.status.success() {
            bail!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    /// Everything written so far, committed by `who` `ago` seconds before now: the new commit's hash.
    fn commit(&self, who: Person, message: &str, ago: i64) -> Result<String> {
        self.run(&["add", "-A"])?;
        let when = format!("@{} +0000", NOW - ago);
        let email = format!("{}@example.com", who.login);
        let out = self
            .command(&["commit", "-q", "--allow-empty", "-m", message])
            .env("GIT_AUTHOR_NAME", who.name)
            .env("GIT_AUTHOR_EMAIL", &email)
            .env("GIT_AUTHOR_DATE", &when)
            .env("GIT_COMMITTER_NAME", who.name)
            .env("GIT_COMMITTER_EMAIL", &email)
            .env("GIT_COMMITTER_DATE", &when)
            .output()?;
        if !out.status.success() {
            bail!(
                "git commit: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        self.run(&["rev-parse", "HEAD"])
    }
}

fn write_all(root: &Path, files: &[(String, String)]) -> Result<()> {
    for (path, text) in files {
        let file = root.join(path);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&file, text).with_context(|| path.clone())?;
    }
    Ok(())
}

/// Builds `world` into `dir`, which is emptied first.
pub fn build(dir: &Path, world: &World) -> Result<Built> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    let git = Git { dir };
    git.run(&["init", "-q", "-b", "main"])?;
    git.run(&["config", "commit.gpgsign", "false"])?;
    git.run(&["remote", "add", "origin", REMOTE])?;
    write_all(dir, &world.files)?;
    let start = "Start the payments service";
    let first = git.commit(crate::world::SOREN, start, 30 * DAY)?;
    let mut commits = vec![(start.to_owned(), first.clone())];
    for (who, message, files, ago) in &world.history {
        write_all(dir, files)?;
        commits.push((message.clone(), git.commit(*who, message, *ago)?));
    }
    let mut pushes = BTreeMap::new();
    for r in &world.requests {
        let mut done: Vec<Pushed> = Vec::new();
        for v in &r.versions {
            git.run(&["checkout", "-q", "--detach", &first])?;
            write_all(dir, &v.files)?;
            let head = git.commit(r.author, &r.title, v.ago)?;
            done.push(Pushed {
                base: first.clone(),
                head,
                at: NOW - v.ago,
            });
        }
        for (k, p) in done.iter().enumerate() {
            let name = if k + 1 == done.len() {
                format!("refs/heads/{}", r.branch)
            } else {
                format!("refs/fixture/{}/v{}", r.iid, k + 1)
            };
            git.run(&["update-ref", &name, &p.head])?;
        }
        pushes.insert(r.iid, done);
    }
    // Fetched from origin: main and each request's branch as remote-tracking refs.
    if world.fetched {
        let main = git.run(&["rev-parse", "main"])?;
        git.run(&["update-ref", "refs/remotes/origin/main", main.trim()])?;
        for r in &world.requests {
            if let Some(last) = pushes.get(&r.iid).and_then(|p: &Vec<Pushed>| p.last()) {
                let name = format!("refs/remotes/origin/{}", r.branch);
                git.run(&["update-ref", &name, &last.head])?;
            }
        }
    }
    git.run(&["checkout", "-q", "main"])?;
    write_all(dir, &world.ignored)?;
    write_all(dir, &world.dirty)?;
    Ok(Built {
        dir: dir.to_owned(),
        pushes,
        commits,
    })
}

/// `branch` checked out in the repository at `dir`.
pub fn checkout(dir: &Path, branch: &str) -> Result<()> {
    Git { dir }.run(&["checkout", "-q", branch]).map(|_| ())
}

/// A copy of the built repository for one case: the app may touch the index, and cases run side by side.
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        std::fs::remove_dir_all(to)?;
    }
    let status = Command::new("cp").arg("-R").arg(from).arg(to).status()?;
    if !status.success() {
        bail!("cp {} {}", from.display(), to.display());
    }
    Ok(())
}
