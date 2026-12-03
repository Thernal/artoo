//! Drawing the cases: each in its own home (so nothing of the developer's is read or written), its own copy of the
//! world's repository and its own host fixture, by the debug app built with `--features snapshot`; several at once.

use crate::scene::{Case, Repo};
use crate::world::NOW;
use crate::{host, repo};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long one case may take before it is stopped.
const TIMEOUT: Duration = Duration::from_secs(120);

pub struct Ctx {
    pub root: PathBuf,
    pub out: PathBuf,
    pub jobs: usize,
    /// The plugins' libraries, by name (`tasks`, `terminal`), when they are built.
    pub plugins: BTreeMap<&'static str, PathBuf>,
}

pub struct Outcome {
    pub png: Option<PathBuf>,
    pub secs: f32,
    /// Why there is no picture.
    pub why: Option<String>,
}

impl Ctx {
    pub fn pictures(&self) -> PathBuf {
        self.out.join("out")
    }

    fn work(&self) -> PathBuf {
        self.out.join("work")
    }

    pub fn app(&self) -> PathBuf {
        self.root.join("target/debug/artoo")
    }
}

/// The file a case's picture is written to.
pub fn picture(dir: &Path, case: &Case) -> PathBuf {
    dir.join(format!("{}.png", case.id))
}

/// Builds each world the cases draw once, then draws the cases, `ctx.jobs` at a time, reporting each as it ends.
pub fn run(ctx: &Ctx, cases: &[Case]) -> Result<Vec<Outcome>> {
    std::fs::create_dir_all(ctx.pictures())?;
    let mut built = BTreeMap::new();
    for case in cases.iter().filter(|c| c.repo == Repo::Fixture) {
        if built.contains_key(&case.world.name) {
            continue;
        }
        let dir = ctx.work().join("repos").join(&case.world.name);
        let b = repo::build(&dir.join("payments-service"), &case.world)
            .with_context(|| format!("the {} world's repository", case.world.name))?;
        built.insert(case.world.name.clone(), b);
    }
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Outcome>>> = Mutex::new((0..cases.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..ctx.jobs.max(1) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(case) = cases.get(i) else {
                        break;
                    };
                    let outcome = one(ctx, case, built.get(&case.world.name));
                    let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                    match &outcome.why {
                        None => {
                            eprintln!("[{n}/{}] {} ({:.1} s)", cases.len(), case.id, outcome.secs)
                        }
                        Some(why) => eprintln!("[{n}/{}] {} — {why}", cases.len(), case.id),
                    }
                    results.lock().unwrap()[i] = Some(outcome);
                }
            });
        }
    });
    Ok(results
        .into_inner()
        .unwrap()
        .into_iter()
        .flatten()
        .collect())
}

fn one(ctx: &Ctx, case: &Case, built: Option<&repo::Built>) -> Outcome {
    let started = Instant::now();
    let result = draw(ctx, case, built);
    let secs = started.elapsed().as_secs_f32();
    match result {
        Ok(png) => Outcome {
            png: Some(png),
            secs,
            why: None,
        },
        Err(why) => Outcome {
            png: None,
            secs,
            why: Some(format!("{why:#}")),
        },
    }
}

fn draw(ctx: &Ctx, case: &Case, built: Option<&repo::Built>) -> Result<PathBuf> {
    let plugin = match case.plugin {
        Some(name) => Some(
            ctx.plugins
                .get(name)
                .with_context(|| format!("the {name} plugin is not built (--plugins)"))?,
        ),
        None => None,
    };
    let work = ctx.work().join(&case.id);
    if work.exists() {
        std::fs::remove_dir_all(&work)?;
    }
    let home = work.join("home");
    let fixture = work.join("fixture");
    let repo = work.join("payments-service");
    // ssh, the hosts' CLIs, the IDEs and the keychain answered from an empty folder (each a no): ssh reads the
    // account's own home whatever HOME says, and would ask the network.
    let ssh = work.join("ssh");
    std::fs::create_dir_all(&home)?;
    std::fs::create_dir_all(&fixture)?;
    std::fs::create_dir_all(&ssh)?;
    // A seed or a knob names the case's repository by `{repo}`, and by `{repo_key}` as the app keys its files: the
    // path as git gives the working tree, with its last `/`, each character not a letter or a digit an `_`; its home
    // by `{home}`.
    let path = repo.display().to_string();
    let home_path = home.display().to_string();
    let work_path = work.display().to_string();
    let key: String = format!("{path}/")
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    // And a commit of main by its message: `{sha:Tidy the README}`.
    let fill = |s: &str| {
        let s = s
            .replace("{repo_key}", &key)
            .replace("{repo}", &path)
            .replace("{home}", &home_path)
            .replace("{work}", &work_path);
        built.map_or(s.clone(), |b| b.shas(&s))
    };
    for (path, body) in &case.home {
        let (path, body) = (fill(path), fill(body));
        let file = home.join(path);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(file, body)?;
    }
    for (from, to) in &case.copies {
        repo::copy(&ctx.root.join(from), &work.join(to))
            .with_context(|| format!("{from} copied for the case"))?;
    }
    for (path, body) in &case.files {
        let file = work.join(fill(path));
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(file, fill(body))?;
    }
    let png = picture(&ctx.pictures(), case);
    if let Some(dir) = png.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let _ = std::fs::remove_file(&png);
    let mut command = Command::new(ctx.app());
    // Nothing of the caller's Artoo knobs; the case's own.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("ARTOO_") {
            command.env_remove(&key);
        }
    }
    command
        .env("HOME", &home)
        .env("TZ", "UTC")
        .env("RUST_BACKTRACE", "1")
        .env("ARTOO_SNAPSHOT", &png)
        .env("ARTOO_SNAPSHOT_NOW", NOW.to_string())
        .env(
            "ARTOO_SNAPSHOT_SIZE",
            format!("{}x{}", case.size.0, case.size.1),
        )
        .env("ARTOO_MR_FIXTURE", &fixture)
        .env("ARTOO_SSH_FIXTURE", &ssh)
        .stdin(Stdio::null());
    let mut view = vec![format!("theme:{}", case.theme)];
    view.extend(case.view.iter().cloned());
    command.env("ARTOO_SNAPSHOT_VIEW", view.join(","));
    for (key, value) in &case.env {
        command.env(key, fill(value));
    }
    if let Some(lib) = plugin {
        command.env("ARTOO_PLUGIN_DEV", lib);
    }
    if let (Repo::Fixture, Some(b)) = (&case.repo, built) {
        repo::copy(&b.dir, &repo)?;
        if let Some(branch) = case.checkout {
            repo::checkout(&repo, branch)?;
        }
        host::write_fixture(&fixture, &case.world, b)?;
        command.arg(&repo);
    }
    let log = std::fs::File::create(work.join("log.txt"))?;
    command.stdout(log.try_clone()?).stderr(log);
    let mut child = command
        .spawn()
        .with_context(|| ctx.app().display().to_string())?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if png.exists() {
                return Ok(png);
            }
            anyhow::bail!(
                "no picture (exit {status}); see {}",
                work.join("log.txt").display()
            );
        }
        if started.elapsed() > TIMEOUT {
            let _ = child.kill();
            anyhow::bail!("stopped after {} s", TIMEOUT.as_secs());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
