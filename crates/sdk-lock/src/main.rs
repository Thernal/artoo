//! The plugin SDK's version rule (#259). A plugin is built against one SDK — the shared library and the crates in it
//! (`artoo-plugin-sdk`) — and loads only into an Artoo whose SDK is that same build. The SDK's crates carry a version
//! of their own, not the app's, so an Artoo release that leaves them alone ships the very same SDK and every plugin
//! built for it keeps loading. What keeps that promise is this rule:
//!
//! - `sdk.lock` (at the root) names the SDK the last release shipped: its version and the fingerprint of its sources
//!   (`fingerprint`: every file of its crates, and the crates.io packages they build with, as `Cargo.lock` has them);
//! - its sources unchanged, its version is the lock's — another would break every plugin built for it for nothing;
//! - its sources changed, its version is a greater major (`N.0.0`: any change is a new ABI) — the plugins are built
//!   again for it once, at the next release, whatever else changed meanwhile;
//! - a release whose SDK changed writes its lock (`cargo run -p artoo-sdk-lock -- write`), and the release workflow
//!   checks it did (`-- release`).
//!
//! `cargo test --workspace` runs the rule (`check`); `cargo run -p artoo-sdk-lock [-- check | release | write]` says
//! where the SDK stands, fails a release that did not write its lock, or writes it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The SDK's crate, from which the others are found (its path dependencies, theirs …).
const SDK: &str = "plugin-sdk";

/// The workspace's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A crate of the SDK: its package name and its folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Crate {
    name: String,
    dir: PathBuf,
}

/// A manifest's value of `key = "…"` in `[package]`.
fn package_value(manifest: &str, key: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if in_package
            && let Some(rest) = line.strip_prefix(key)
            && let Some(value) = rest.trim_start().strip_prefix('=')
        {
            return Some(value.trim().trim_matches('"').to_owned());
        }
    }
    None
}

/// A manifest's path dependencies that are built into it: `[dependencies]` and a target's, `[build-dependencies]`;
/// not `[dev-dependencies]`.
fn path_deps(manifest: &str) -> Vec<String> {
    let mut built = false;
    let mut out = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            built = (line.ends_with("dependencies]") && !line.contains("dev-dependencies"))
                || line == "[dependencies]";
            continue;
        }
        if built && let Some((_, rest)) = line.split_once("path = \"") {
            out.extend(rest.split('"').next().map(str::to_owned));
        }
    }
    out
}

/// The SDK's crates: its own and every crate of the workspace it is built from.
fn sdk_crates(root: &Path) -> Vec<Crate> {
    let mut found: BTreeSet<Crate> = BTreeSet::new();
    let mut todo = vec![root.join("crates").join(SDK)];
    while let Some(dir) = todo.pop() {
        let Ok(dir) = dir.canonicalize() else {
            continue;
        };
        let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let name = package_value(&manifest, "name").unwrap_or_default();
        if !found.insert(Crate {
            name,
            dir: dir.clone(),
        }) {
            continue;
        }
        todo.extend(path_deps(&manifest).iter().map(|p| dir.join(p)));
    }
    found.into_iter().collect()
}

/// The version every crate of the SDK has, written out (not the workspace's); why not when one has another.
fn version(crates: &[Crate]) -> Result<String, String> {
    let mut versions: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for c in crates {
        let manifest = std::fs::read_to_string(c.dir.join("Cargo.toml")).unwrap_or_default();
        let v = package_value(&manifest, "version").unwrap_or_default();
        versions.entry(v).or_default().push(&c.name);
    }
    match versions.len() {
        1 => {
            let (v, _) = versions.into_iter().next().unwrap_or_default();
            if v.is_empty() || v.contains("workspace") {
                Err("the SDK's crates take the app's version: each writes the SDK's own (`version = \"N.0.0\"`)".into())
            } else {
                Ok(v)
            }
        }
        _ => Err(format!(
            "the SDK's crates are of different versions — every one has the SDK's: {versions:?}"
        )),
    }
}

/// The files of a crate that build it: its manifest, its build script and everything under `src/`, by their path in
/// the crate, in order.
fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for top in ["Cargo.toml", "build.rs"] {
        if dir.join(top).is_file() {
            out.push((top.to_owned(), dir.join(top)));
        }
    }
    let mut todo = vec![dir.join("src")];
    while let Some(d) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if let Ok(rel) = path.strip_prefix(dir) {
                out.push((rel.to_string_lossy().replace('\\', "/"), path));
            }
        }
    }
    out.sort();
    out
}

/// One package of `Cargo.lock`: its line in the fingerprint, and the names it depends on.
struct Locked {
    line: String,
    deps: Vec<String>,
}

/// `Cargo.lock`'s packages by name (a name twice, at two versions, both kept).
fn locked(lock: &str) -> BTreeMap<String, Vec<Locked>> {
    let mut out: BTreeMap<String, Vec<Locked>> = BTreeMap::new();
    for block in lock.split("[[package]]").skip(1) {
        let value = |key: &str| {
            (block.lines().map(str::trim))
                .find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('='))
                .map(|v| v.trim().trim_matches('"').to_owned())
                .unwrap_or_default()
        };
        let deps = match block.split_once("dependencies = [") {
            Some((_, rest)) => (rest.split(']').next().unwrap_or_default().split(','))
                .map(|d| d.trim().trim_matches('"'))
                .filter(|d| !d.is_empty())
                .map(|d| d.split(' ').next().unwrap_or(d).to_owned())
                .collect(),
            None => Vec::new(),
        };
        let name = value("name");
        let line = format!(
            "{name} {} {} {}",
            value("version"),
            value("source"),
            value("checksum")
        );
        out.entry(name).or_default().push(Locked { line, deps });
    }
    out
}

/// The SDK's fingerprint: SHA-1 over its crates' files and the packages they build with.
fn fingerprint(root: &Path, crates: &[Crate]) -> String {
    let mut hash = sha1_smol::Sha1::new();
    for c in crates {
        for (rel, path) in files(&c.dir) {
            hash.update(format!("{}/{rel}\0", c.name).as_bytes());
            hash.update(&std::fs::read(&path).unwrap_or_default());
            hash.update(b"\0");
        }
    }
    let lock = locked(&std::fs::read_to_string(root.join("Cargo.lock")).unwrap_or_default());
    let ours: BTreeSet<&str> = crates.iter().map(|c| c.name.as_str()).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut todo: Vec<String> = ours.iter().map(|s| (*s).to_owned()).collect();
    let mut lines: BTreeSet<&str> = BTreeSet::new();
    while let Some(name) = todo.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        for package in lock.get(&name).into_iter().flatten() {
            if !ours.contains(name.as_str()) {
                lines.insert(&package.line);
            }
            todo.extend(package.deps.iter().cloned());
        }
    }
    for line in lines {
        hash.update(line.as_bytes());
        hash.update(b"\n");
    }
    hash.digest().to_string()
}

/// `sdk.lock`: the last release's SDK.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Lock {
    version: String,
    fingerprint: String,
}

fn read_lock(root: &Path) -> Option<Lock> {
    let text = std::fs::read_to_string(root.join("sdk.lock")).ok()?;
    let value = |key: &str| {
        (text.lines())
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
            .map(|v| v.trim().to_owned())
    };
    Some(Lock {
        version: value("version")?,
        fingerprint: value("fingerprint")?,
    })
}

fn write_lock(root: &Path, lock: &Lock) -> std::io::Result<()> {
    std::fs::write(
        root.join("sdk.lock"),
        format!(
            "# The plugin SDK the last release shipped (#259, crates/sdk-lock): its version and its sources' fingerprint.\n\
             # Written by a release whose SDK changed: cargo run -p artoo-sdk-lock -- write\n\
             version {}\nfingerprint {}\n",
            lock.version, lock.fingerprint
        ),
    )
}

/// `N.0.0`'s `N`.
fn major(version: &str) -> Option<u64> {
    let mut parts = version.split('.');
    let n = parts.next()?.parse().ok()?;
    (parts.next() == Some("0") && parts.next() == Some("0") && parts.next().is_none()).then_some(n)
}

/// Where the SDK stands against its lock; why it breaks the rule, if it does. `release`: this is a release, which
/// must have written its lock.
fn check(root: &Path, release: bool) -> Result<String, String> {
    let crates = sdk_crates(root);
    let version = version(&crates)?;
    let now = major(&version).ok_or_else(|| {
        format!("the SDK's version is {version}: it is N.0.0 — any change of it is a new ABI")
    })?;
    let lock = read_lock(root)
        .ok_or("no sdk.lock at the root: write it (cargo run -p artoo-sdk-lock -- write)")?;
    let locked = major(&lock.version).unwrap_or(0);
    let print = fingerprint(root, &crates);
    let names: Vec<&str> = crates.iter().map(|c| c.name.as_str()).collect();
    if print == lock.fingerprint {
        return if version == lock.version {
            Ok(format!("SDK {version}, as released"))
        } else {
            Err(format!(
                "nothing in the plugin SDK changed since its release {}: keep that version — {version} would break every plugin built for it",
                lock.version
            ))
        };
    }
    if release {
        return Err(format!(
            "the plugin SDK changed since sdk.lock's {} and this release did not write it: cargo run -p artoo-sdk-lock -- write",
            lock.version
        ));
    }
    if now > locked {
        Ok(format!(
            "SDK {version}: changed since the release of {}, its plugins built again for it at the next release",
            lock.version
        ))
    } else {
        Err(format!(
            "the plugin SDK's sources changed since its release {}: give its crates ({}) version {}.0.0 — the plugins built for {} are built again for it once, at the next release",
            lock.version,
            names.join(", "),
            locked + 1,
            lock.version
        ))
    }
}

fn main() {
    let root = root();
    let said = match std::env::args().nth(1).as_deref() {
        Some("write") => {
            let crates = sdk_crates(&root);
            let lock = version(&crates).map(|version| Lock {
                version,
                fingerprint: fingerprint(&root, &crates),
            });
            lock.and_then(|lock| {
                write_lock(&root, &lock)
                    .map(|()| format!("sdk.lock: SDK {} {}", lock.version, lock.fingerprint))
                    .map_err(|e| e.to_string())
            })
        }
        Some("release") => check(&root, true),
        _ => check(&root, false),
    };
    match said {
        Ok(said) => println!("{said}"),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sdk_keeps_its_version_while_its_sources_do() {
        if let Err(why) = check(&root(), false) {
            panic!("{why}");
        }
    }

    #[test]
    fn the_sdk_is_its_crates_and_theirs() {
        let names: Vec<String> = sdk_crates(&root()).into_iter().map(|c| c.name).collect();
        for name in [
            "artoo-plugin-sdk",
            "artoo-plugin-api",
            "artoo-core",
            "artoo-ui-kit",
            "artoo-shell-api",
        ] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
        assert!(
            !names.iter().any(|n| n == "artoo-review" || n == "artoo"),
            "{names:?}"
        );
    }

    #[test]
    fn a_lock_names_its_packages_and_what_they_build_with() {
        let lock = locked(
            "[[package]]\nname = \"a\"\nversion = \"1.0.0\"\ndependencies = [\n \"b\",\n \"c 2.0.0\",\n]\n\n\
             [[package]]\nname = \"b\"\nversion = \"0.1.0\"\nsource = \"registry+x\"\nchecksum = \"ff\"\n",
        );
        assert_eq!(lock["a"][0].deps, ["b", "c"]);
        assert_eq!(lock["b"][0].line, "b 0.1.0 registry+x ff");
        assert_eq!(major("3.0.0"), Some(3));
        assert_eq!(major("3.1.0"), None);
    }
}
