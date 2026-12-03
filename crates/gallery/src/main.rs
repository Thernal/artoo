//! `artoo-gallery` (the owner, 2026-12-03): every named state of Artoo drawn offscreen by the snapshot build, crossed
//! by theme, window size and data, into PNGs and a page to look at them side by side; and those pictures compared
//! with the accepted ones, as screenshot tests are. A developer's tool: the app never depends on it, no release
//! builds it, and each case runs in a home of its own, so nothing of the developer's is read or changed.
//!
//! ```text
//! cargo run -p artoo-gallery -- render   [--cross | --all] [--only words] [--jobs N] [--no-build] [--plugins]
//! cargo run -p artoo-gallery -- check    (render, then compare with the accepted pictures; fails on a difference)
//! cargo run -p artoo-gallery -- accept   [--only words]   (the last render becomes the accepted pictures)
//! cargo run -p artoo-gallery -- list     (the cases a render would draw)
//! ```
//!
//! `--plugins` also draws the plugins' scenes, each plugin built against this snapshot build first (`../Tasks`,
//! `../Terminal`; a plugin loads only into the SDK build it was built with). In a snapshot the Terminal plugin runs
//! zsh as "you" in the case's own home, its clock pinned: never the account's shell, files or history.

mod compare;
mod host;
mod page;
mod repo;
mod run;
mod scene;
mod scenes;
mod seeds;
mod world;

use anyhow::{Context, Result, bail};
use scene::{Breadth, Case};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

struct Opts {
    command: String,
    breadth: Breadth,
    only: Vec<String>,
    jobs: usize,
    build: bool,
    plugins: bool,
}

fn opts() -> Result<Opts> {
    let mut args = std::env::args().skip(1);
    let mut o = Opts {
        command: String::new(),
        breadth: Breadth::Quick,
        only: Vec::new(),
        jobs: std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6)),
        build: true,
        plugins: false,
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--cross" => o.breadth = Breadth::Cross,
            "--all" => o.breadth = Breadth::All,
            "--only" => {
                let words = args.next().context("--only takes words")?;
                o.only.extend(words.split(',').map(str::to_owned));
            }
            "--jobs" => o.jobs = args.next().context("--jobs takes a number")?.parse()?,
            "--no-build" => o.build = false,
            "--plugins" => o.plugins = true,
            c if !c.starts_with('-') && o.command.is_empty() => o.command = c.to_owned(),
            other => bail!("unknown argument {other}"),
        }
    }
    if o.command.is_empty() {
        o.command = "render".into();
    }
    Ok(o)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn accepted_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("accepted")
}

/// The plugins built beside this repository (`../Tasks`, `../Terminal`), as `scripts/build.sh debug` leaves them.
fn plugins(root: &Path) -> std::collections::BTreeMap<&'static str, PathBuf> {
    let mut found = std::collections::BTreeMap::new();
    for (name, repo, lib) in [
        ("tasks", "Tasks", "libartoo_tasks.dylib"),
        ("terminal", "Terminal", "libartoo_terminal.dylib"),
    ] {
        let from_env = std::env::var_os(format!("ARTOO_GALLERY_{}", name.to_uppercase()));
        let path = from_env.map(PathBuf::from).unwrap_or_else(|| {
            root.join("..")
                .join(repo)
                .join("target/aarch64-apple-darwin/debug")
                .join(lib)
        });
        if path.exists() {
            found.insert(name, path);
        }
    }
    found
}

/// Builds each plugin repository beside this one against the snapshot app just built: a plugin loads only into the
/// build of the SDK it was built with. The SDK is the app's own (`artoo sdk-build`, its `target/debug/deps`), as an
/// unpacked SDK folder under `target/gallery/sdk` (`ARTOO_SDK`, the plugins' `scripts/build.sh`).
fn build_plugins(root: &Path) -> Result<()> {
    let sdk = root.join("target/gallery/sdk");
    std::fs::create_dir_all(&sdk)?;
    let deps = sdk.join("deps");
    let _ = std::fs::remove_file(&deps);
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("target/debug/deps"), &deps)?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(root.join("target/debug/deps"), &deps)?;
    let text = |mut c: Command| -> Result<String> {
        let out = c.output()?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    let mut build = Command::new(root.join("target/debug/artoo"));
    build.arg("sdk-build");
    let mut rustc = Command::new("rustc");
    rustc.arg("-V");
    std::fs::write(
        sdk.join("sdk.txt"),
        format!(
            "version={}\ntarget=aarch64-apple-darwin\nrustc={}\nbuild={}\n",
            env!("CARGO_PKG_VERSION"),
            text(rustc)?,
            text(build)?
        ),
    )?;
    for repo in ["Tasks", "Terminal"] {
        let dir = root.join("..").join(repo);
        if !dir.join("scripts/build.sh").exists() {
            continue;
        }
        eprintln!("Building the {repo} plugin against it …");
        let out = Command::new("sh")
            .args(["scripts/build.sh", "debug"])
            .env("ARTOO_SDK", &sdk)
            .current_dir(&dir)
            .output()?;
        if !out.status.success() {
            let text = String::from_utf8_lossy(&out.stderr);
            let errors: Vec<&str> = text
                .lines()
                .filter(|l| l.starts_with("error"))
                .take(20)
                .collect();
            bail!("the {repo} plugin's build failed:\n{}", errors.join("\n"));
        }
    }
    Ok(())
}

fn build(root: &Path) -> Result<()> {
    eprintln!("Building the snapshot app (cargo build --features snapshot) …");
    let out = Command::new(env!("CARGO"))
        .args(["build", "-q", "--features", "snapshot", "--bin", "artoo"])
        .current_dir(root)
        .output()?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        let errors: Vec<&str> = text
            .lines()
            .filter(|l| !l.contains("block v0.1.6"))
            .take(40)
            .collect();
        bail!("the build failed:\n{}", errors.join("\n"));
    }
    Ok(())
}

fn cases(o: &Opts) -> Vec<Case> {
    let all = scene::expand(&scenes::all(), o.breadth, &o.only);
    if o.plugins {
        all
    } else {
        all.into_iter().filter(|c| c.plugin.is_none()).collect()
    }
}

fn rel(from: &Path, file: &Path) -> String {
    file.strip_prefix(from)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| format!("file://{}", file.display()))
}

fn main() -> ExitCode {
    match go() {
        Ok(code) => code,
        Err(why) => {
            eprintln!("artoo-gallery: {why:#}");
            ExitCode::FAILURE
        }
    }
}

fn go() -> Result<ExitCode> {
    let o = opts()?;
    let root = root().canonicalize()?;
    let out = root.join("target/gallery");
    let ctx = run::Ctx {
        root: root.clone(),
        out: out.clone(),
        jobs: o.jobs,
        plugins: plugins(&root),
    };
    match o.command.as_str() {
        "list" => {
            for c in cases(&o) {
                println!("{}", c.id);
            }
            Ok(ExitCode::SUCCESS)
        }
        "accept" => {
            let pictures = ctx.pictures();
            let mut n = 0;
            // Every case the last render drew, the plugins' too.
            for c in scene::expand(&scenes::all(), o.breadth, &o.only) {
                let from = run::picture(&pictures, &c);
                if !from.exists() {
                    continue;
                }
                let to = run::picture(&accepted_dir(), &c);
                if let Some(dir) = to.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::copy(&from, &to)?;
                n += 1;
            }
            eprintln!("{n} pictures accepted into {}", accepted_dir().display());
            Ok(ExitCode::SUCCESS)
        }
        "render" | "check" => {
            let check = o.command == "check";
            if o.build {
                build(&root)?;
                if o.plugins {
                    build_plugins(&root)?;
                }
            }
            let cases = cases(&o);
            eprintln!("{} cases, {} at a time", cases.len(), ctx.jobs);
            let _ = std::fs::remove_dir_all(out.join("diff"));
            let outcomes = run::run(&ctx, &cases)?;
            let accepted = accepted_dir();
            let mut entries = Vec::new();
            let mut bad = 0;
            for (case, outcome) in cases.iter().zip(&outcomes) {
                let acc = run::picture(&accepted, case);
                let diff = run::picture(&out.join("diff"), case);
                let verdict = match (&outcome.png, check) {
                    (Some(png), true) => Some(compare::compare(png, &acc, &diff)?),
                    _ => None,
                };
                if outcome.why.is_some()
                    || matches!(verdict, Some(ref v) if *v != compare::Verdict::Same)
                {
                    bad += 1;
                    let what = match (&outcome.why, &verdict) {
                        (Some(why), _) => why.clone(),
                        (None, Some(compare::Verdict::Changed(n))) => format!("{n} px changed"),
                        (None, Some(compare::Verdict::Resized)) => "resized".to_owned(),
                        _ => "new".to_owned(),
                    };
                    eprintln!("  {}: {what}", case.id);
                }
                entries.push(page::Entry {
                    id: case.id.clone(),
                    scene: case.scene,
                    about: case.about,
                    values: case.values.clone(),
                    png: outcome.png.as_ref().map(|p| rel(&out, p)),
                    accepted: acc.exists().then(|| format!("file://{}", acc.display())),
                    diff: diff.exists().then(|| rel(&out, &diff)),
                    verdict,
                    why: outcome.why.clone(),
                });
            }
            let file = out.join("index.html");
            page::write(&file, "Artoo — snapshot gallery", &entries)?;
            eprintln!("{}", file.display());
            if check && bad > 0 {
                eprintln!(
                    "{bad} of {} differ from the accepted pictures, are new or failed",
                    cases.len()
                );
                return Ok(ExitCode::FAILURE);
            }
            Ok(ExitCode::SUCCESS)
        }
        other => bail!("unknown command {other}: render, check, accept or list"),
    }
}
