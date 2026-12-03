//! The crates' rules (#165; the `architecture` skill): what a crate may depend on follows from its role,
//! and an implementation shows the app nothing but functions. The app (this package) may depend on all.

use std::path::{Path, PathBuf};

/// What a crate is, read from its name: one of the two shared crates, a feature's contract (`-api`), a feature's
/// implementation, or the plugins' SDK.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    Core,
    Kit,
    Contract,
    Implementation,
    Sdk,
}

/// The plugins' SDK (#175): what a plugin builds against, one shared library.
const SDK: &str = "artoo-plugin-sdk";

fn role(name: &str) -> Role {
    match name {
        "artoo-core" => Role::Core,
        "artoo-ui-kit" => Role::Kit,
        SDK => Role::Sdk,
        _ if name.ends_with("-api") => Role::Contract,
        _ => Role::Implementation,
    }
}

/// The core depends on nothing of Artoo's, the kit on the core alone, a contract on the core and the kit (its
/// types may be the kit's: a part's selection), an implementation on anything but another implementation or the
/// SDK, the SDK on what is shared (a plugin reaches no implementation). Only the app and plugins depend on the SDK.
fn may_depend(from: Role, to: Role) -> bool {
    match from {
        Role::Core => false,
        Role::Kit => to == Role::Core,
        Role::Contract => matches!(to, Role::Core | Role::Kit),
        Role::Implementation => !matches!(to, Role::Implementation | Role::Sdk),
        Role::Sdk => matches!(to, Role::Core | Role::Kit | Role::Contract),
    }
}

/// Edges the roles forbid, allowed for now, each until the stage that removes it.
const ALLOWED: &[(&str, &str)] = &[];

/// Implementations whose `lib.rs` still shows more than functions, each until the stage that narrows it: none since
/// the tab's split (the review, the branches and the requests each make their state in their parts).
const OPEN: &[&str] = &[];

/// The `artoo-*` crates `manifest` depends on, its dev-dependencies left out.
fn depends_on(manifest: &str) -> Vec<String> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line.ends_with("dependencies]") && !line.contains("dev-dependencies");
        } else if in_deps && let Some((key, _)) = line.split_once('=') {
            // `artoo-core = { … }` or `artoo-core.workspace = true`.
            let name = key.trim().split('.').next().unwrap_or_default();
            if name.starts_with("artoo-") {
                deps.push(name.to_owned());
            }
        }
    }
    deps
}

const FUNCTIONS: &[&str] = &["pub fn ", "pub const fn ", "pub async fn "];

/// The top-level items `lib` makes public that are not functions.
fn shown(lib: &str) -> Vec<&str> {
    lib.lines()
        .filter(|l| l.starts_with("pub ") && !FUNCTIONS.iter().any(|f| l.starts_with(f)))
        .collect()
}

struct Crate {
    dir: PathBuf,
    name: String,
    deps: Vec<String>,
}

/// Every crate under `crates/`.
fn crates() -> Vec<Crate> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root).unwrap() {
        let dir = entry.unwrap().path();
        let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let name = manifest
            .lines()
            .find_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))
            .unwrap()
            .to_owned();
        let deps = depends_on(&manifest);
        out.push(Crate { dir, name, deps });
    }
    out
}

#[test]
fn a_crate_depends_only_on_what_its_role_allows() {
    let mut found = Vec::new();
    for c in crates() {
        for dep in &c.deps {
            let allowed = ALLOWED.contains(&(c.name.as_str(), dep.as_str()));
            if !may_depend(role(&c.name), role(dep)) && !allowed {
                found.push(format!("{} → {dep}", c.name));
            }
        }
    }
    assert!(
        found.is_empty(),
        "dependencies their roles forbid: {found:?}"
    );
}

#[test]
fn an_allowed_edge_goes_once_it_is_gone() {
    let crates = crates();
    for (from, to) in ALLOWED {
        let still = crates
            .iter()
            .any(|c| c.name == *from && c.deps.iter().any(|d| d == to));
        assert!(still, "{from} → {to} is gone: take it out of ALLOWED");
    }
}

#[test]
fn an_implementation_shows_only_functions() {
    let mut found = Vec::new();
    for c in crates() {
        if role(&c.name) == Role::Implementation && !OPEN.contains(&c.name.as_str()) {
            // A tool with no library (`artoo-sdk-lock`, #259) shows nothing.
            let Ok(lib) = std::fs::read_to_string(c.dir.join("src/lib.rs")) else {
                continue;
            };
            found.extend(shown(&lib).iter().map(|item| format!("{}: {item}", c.name)));
        }
    }
    assert!(
        found.is_empty(),
        "implementations showing more than functions (make them pub(crate)): {found:?}"
    );
}

#[test]
fn an_open_surface_goes_once_it_is_narrow() {
    let crates = crates();
    for name in OPEN {
        let c = crates.iter().find(|c| c.name == *name).unwrap();
        assert_eq!(
            role(name),
            Role::Implementation,
            "{name} in OPEN is no implementation"
        );
        let lib = std::fs::read_to_string(c.dir.join("src/lib.rs")).unwrap();
        assert!(
            !shown(&lib).is_empty(),
            "{name} shows only functions now: take it out of OPEN"
        );
    }
}

#[test]
fn the_sdk_holds_every_contract() {
    let crates = crates();
    let sdk = crates.iter().find(|c| c.name == SDK).unwrap();
    let missing: Vec<_> = (crates.iter())
        .filter(|c| matches!(role(&c.name), Role::Core | Role::Kit | Role::Contract))
        .filter(|c| !sdk.deps.contains(&c.name))
        .map(|c| c.name.as_str())
        .collect();
    assert!(
        missing.is_empty(),
        "the SDK misses {missing:?}: a plugin could not use them (and would link its own copy)"
    );
}

/// The SDK is a `dylib` Cargo must never be asked for (a test target would be, in `cargo test --workspace`): asked
/// for, it is built without `-C prefer-dynamic`, std is linked into it, and the app no longer links. What it holds
/// is its crates; code of its own, and its tests, go in a contract inside it (`artoo-plugin-api`).
#[test]
fn the_sdk_holds_no_code_and_no_test() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/plugin-sdk");
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    assert!(
        manifest.lines().any(|l| l.trim() == "test = false"),
        "the SDK's [lib] must say test = false"
    );
    for target in ["tests", "benches", "examples", "src/bin", "src/main.rs"] {
        assert!(!dir.join(target).exists(), "the SDK has {target}");
    }
    let lib = std::fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    let code: Vec<&str> = (lib.lines().map(str::trim))
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .filter(|l| !l.starts_with("pub use ") && !l.ends_with(',') && *l != "};")
        .collect();
    assert!(code.is_empty(), "the SDK's lib.rs holds code: {code:?}");
}

#[test]
fn a_crates_role_is_read_from_its_name() {
    assert_eq!(role("artoo-core"), Role::Core);
    assert_eq!(role("artoo-ui-kit"), Role::Kit);
    assert_eq!(role("artoo-hosts-api"), Role::Contract);
    assert_eq!(role("artoo-hosts"), Role::Implementation);
    assert_eq!(role("artoo-plugin-sdk"), Role::Sdk);
    assert!(!may_depend(Role::Implementation, Role::Sdk));
    assert!(may_depend(Role::Sdk, Role::Contract));
    assert!(may_depend(Role::Implementation, Role::Contract));
    assert!(!may_depend(Role::Implementation, Role::Implementation));
    assert!(!may_depend(Role::Contract, Role::Contract));
    assert!(may_depend(Role::Contract, Role::Kit));
    assert!(!may_depend(Role::Kit, Role::Contract));
}

#[test]
fn a_libs_shown_items_are_its_public_non_functions() {
    let lib = "//! A feature.\n\nmod pages;\npub(crate) mod rows;\npub mod mr;\npub use mr::Request;\n\
               pub struct Hidden;\npub const fn zoom() -> f32 {}\npub fn install(cx: &mut App) {\n    \
               pub fn inner() {}\n}\n";
    assert_eq!(
        shown(lib),
        ["pub mod mr;", "pub use mr::Request;", "pub struct Hidden;"]
    );
}

#[test]
fn a_manifests_dependencies_are_read_without_its_dev_dependencies() {
    let manifest = "[package]\nname = \"artoo-x\"\n\n[dependencies]\nartoo-core = { path = \"../core\" }\n\
                    artoo-hosts.workspace = true\nserde.workspace = true\n\n\
                    [target.'cfg(unix)'.dependencies]\nartoo-agents = { path = \"../agents\" }\n\n\
                    [dev-dependencies]\nartoo-reports = { path = \"../reports\" }\n";
    assert_eq!(
        depends_on(manifest),
        ["artoo-core", "artoo-hosts", "artoo-agents"]
    );
}

/// The snapshot gallery (`artoo-gallery`, the owner, 2026-12-03) is a developer's tool: a binary of its own that no
/// crate and not the app depends on, never published, so nothing of it reaches a release.
#[test]
fn the_gallery_stays_a_developers_tool() {
    const GALLERY: &str = "artoo-gallery";
    let app =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    assert!(
        !depends_on(&app).iter().any(|d| d == GALLERY),
        "the app depends on {GALLERY}"
    );
    let all = crates();
    let users: Vec<&str> = (all.iter())
        .filter(|c| c.deps.iter().any(|d| d == GALLERY))
        .map(|c| c.name.as_str())
        .collect();
    assert!(users.is_empty(), "{GALLERY} is depended on by {users:?}");
    let gallery = all
        .iter()
        .find(|c| c.name == GALLERY)
        .expect("crates/gallery");
    let manifest = std::fs::read_to_string(gallery.dir.join("Cargo.toml")).unwrap();
    assert!(
        manifest.lines().any(|l| l.trim() == "publish = false"),
        "{GALLERY} must say publish = false"
    );
    assert!(
        !gallery.dir.join("src/lib.rs").exists(),
        "{GALLERY} is a binary, with no library to depend on"
    );
}
