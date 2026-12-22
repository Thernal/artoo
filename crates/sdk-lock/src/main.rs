//! The plugin SDK's version rule (#259). A plugin is built against one SDK — the shared library and the crates in it
//! (`artoo-plugin-sdk`) — at its version `N.m` (`artoo_plugin_api::SDK`, in `crates/plugin-api/src/lib.rs`), and loads
//! into every Artoo whose SDK is `N.M` with `M` at least `m`. A plugin is built again only when what it was built
//! against changed; what is added to the SDK leaves it loading. What keeps that promise is this rule, against
//! `sdk.lock`, the SDK the last release shipped:
//!
//! - its ABI (`abi`): the compiler releases build with (`RUST` in `.github/workflows/release.yml`) and the crates.io
//!   packages the SDK builds with, as `Cargo.lock` has them. Either changed is a new major: every type inside is
//!   another.
//! - its surface (`item` lines): each type of its crates with its fields or variants, each trait with its items, each
//!   impl, the signature of each public function and of each other one a generic or inlined body names — what a
//!   plugin's code is compiled against or calls into. One gone or changed is a new major.
//! - its sources (`fingerprint`): every file of its crates. Changed with nothing of the above gone or changed — what
//!   was added, a function's body — is a new minor; unchanged, the version is the lock's.
//! - every crate of the SDK has Cargo version `N.0.0` whatever the minor: it names each symbol of the SDK, and a
//!   minor keeps the symbols a plugin was linked to.
//! - a release whose SDK changed writes its lock (`cargo run -p artoo-sdk-lock -- write`), and the release workflow
//!   checks it did (`-- release`).
//!
//! `cargo test --workspace` runs the rule (`check`); `cargo run -p artoo-sdk-lock [-- check | release | write]` says
//! where the SDK stands, fails a release that did not write its lock, or writes it.

use quote::{ToTokens, quote};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::visit_mut::{self, VisitMut};

/// The SDK's crate, from which the others are found (its path dependencies, theirs …).
const SDK: &str = "plugin-sdk";

/// Where the SDK's version is written: `pub const SDK: &str = "N.m";`.
const VERSION_FILE: &str = "crates/plugin-api/src/lib.rs";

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

/// A version `N.m` (or a Cargo `N.m.p`, read as `N.m`).
type Version = (u64, u64);

fn parse_version(text: &str) -> Option<Version> {
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

fn said((major, minor): Version) -> String {
    format!("{major}.{minor}")
}

/// The SDK's version, as `VERSION_FILE` writes it.
fn sdk_version(root: &Path) -> Result<Version, String> {
    let text = std::fs::read_to_string(root.join(VERSION_FILE)).unwrap_or_default();
    (text.lines())
        .find_map(|l| l.trim().strip_prefix("pub const SDK: &str = \""))
        .and_then(|rest| rest.split('"').next())
        .and_then(parse_version)
        .ok_or_else(|| {
            format!("{VERSION_FILE} names no SDK version (`pub const SDK: &str = \"N.m\";`)")
        })
}

/// Every crate of the SDK has Cargo version `N.0.0`, `N` the SDK's major; why not, when one has another.
fn cargo_versions(crates: &[Crate], major: u64) -> Result<(), String> {
    let want = format!("{major}.0.0");
    let wrong: Vec<String> = (crates.iter())
        .filter_map(|c| {
            let manifest = std::fs::read_to_string(c.dir.join("Cargo.toml")).unwrap_or_default();
            let v = package_value(&manifest, "version").unwrap_or_default();
            (v != want).then(|| format!("{} ({v})", c.name))
        })
        .collect();
    match wrong.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "every crate of the SDK has Cargo version {want}, its major alone (it names the SDK's symbols, which a \
             minor keeps): {}",
            wrong.join(", ")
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

/// One package of `Cargo.lock`: its line in the ABI, and the names it depends on.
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

/// The Rust releases build with: `RUST:` in the release workflow.
fn release_rust(root: &Path) -> String {
    let text =
        std::fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap_or_default();
    (text.lines())
        .find_map(|l| l.trim().strip_prefix("RUST:"))
        .map(|v| v.trim().to_owned())
        .unwrap_or_default()
}

/// The SDK's ABI: SHA-1 over the compiler releases build with and the crates.io packages its crates build with.
fn abi(root: &Path, crates: &[Crate]) -> String {
    let mut hash = sha1_smol::Sha1::new();
    hash.update(format!("rust {}\n", release_rust(root)).as_bytes());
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

/// The SDK's sources' fingerprint: SHA-1 over its crates' files.
fn fingerprint(crates: &[Crate]) -> String {
    let mut hash = sha1_smol::Sha1::new();
    for c in crates {
        for (rel, path) in files(&c.dir) {
            hash.update(format!("{}/{rel}\0", c.name).as_bytes());
            hash.update(&std::fs::read(&path).unwrap_or_default());
            hash.update(b"\0");
        }
    }
    hash.digest().to_string()
}

// ---- the surface ----------------------------------------------------------------------------------------------

/// The SDK's surface: every item of its crates by its key (`fn artoo_ui_kit::icons::icon`), each with the hash of
/// what a plugin depends on in it — a type's fields, a function's signature, a trait's items —, and the keys kept in
/// the lock (`tracked`): the types, traits, impls and statics, the public functions and constants, and the others a
/// generic or inlined body names.
#[derive(Default)]
struct Surface {
    all: BTreeMap<String, String>,
    tracked: BTreeSet<String>,
}

/// A function or constant found, kept when it is public or named where a plugin's code is compiled.
struct Callable {
    key: String,
    name: String,
    public: bool,
}

#[derive(Default)]
struct Walk {
    all: BTreeMap<String, String>,
    always: BTreeSet<String>,
    callables: Vec<Callable>,
    /// The names in the bodies compiled into a plugin: generic and inlined functions, trait defaults, exported
    /// macros.
    reach: BTreeSet<String>,
}

fn hash_of(text: &str) -> String {
    let mut hash = sha1_smol::Sha1::new();
    hash.update(text.as_bytes());
    hash.digest().to_string()[..12].to_owned()
}

fn text(t: &impl ToTokens) -> String {
    t.to_token_stream().to_string()
}

/// Whether `attrs` names `name` (`#[name]`, `#[name(…)]`).
fn has_attr(attrs: &[syn::Attribute], name: &str) -> bool {
    attrs.iter().any(|a| a.path().is_ident(name))
}

/// `#[cfg(test)]`: not in the SDK.
fn test_only(attrs: &[syn::Attribute]) -> bool {
    (attrs.iter())
        .filter(|a| a.path().is_ident("cfg"))
        .any(|a| text(&a.meta).replace(' ', "") == "cfg(test)")
}

/// The `#[cfg(…)]` an item is under, as part of its key: one item per configuration.
fn cfg_of(attrs: &[syn::Attribute]) -> String {
    (attrs.iter())
        .filter(|a| a.path().is_ident("cfg"))
        .map(|a| format!(" #[{}]", text(&a.meta)))
        .collect()
}

/// Inlined across crates: `#[inline]`, `#[inline(always)]`.
fn inlined(attrs: &[syn::Attribute]) -> bool {
    (attrs.iter())
        .filter(|a| a.path().is_ident("inline"))
        .any(|a| !text(&a.meta).contains("never"))
}

/// What a doc comment says or how a type is derived is no part of what a plugin is compiled against: gone before
/// an item is hashed (derives are keys of their own).
struct Strip;

impl VisitMut for Strip {
    fn visit_field_mut(&mut self, f: &mut syn::Field) {
        f.attrs.retain(|a| !a.path().is_ident("doc"));
        visit_mut::visit_field_mut(self, f);
    }

    fn visit_variant_mut(&mut self, v: &mut syn::Variant) {
        v.attrs.retain(|a| !a.path().is_ident("doc"));
        visit_mut::visit_variant_mut(self, v);
    }
}

fn strip_attrs(attrs: &mut Vec<syn::Attribute>) {
    attrs.retain(|a| !a.path().is_ident("doc") && !a.path().is_ident("derive"));
}

/// A signature as a plugin sees it: its arguments' names are its own.
fn signature(vis: &syn::Visibility, sig: &syn::Signature) -> String {
    let sig = bare(sig);
    text(&quote!(#vis #sig))
}

/// `sig` with its arguments unnamed and their attributes gone.
fn bare(sig: &syn::Signature) -> syn::Signature {
    let mut sig = sig.clone();
    for input in sig.inputs.iter_mut() {
        match input {
            syn::FnArg::Typed(t) => {
                t.attrs.clear();
                *t.pat = syn::parse_quote!(_);
            }
            syn::FnArg::Receiver(r) => {
                r.attrs.clear();
                r.mutability = None;
            }
        }
    }
    sig
}

/// Whether a function is compiled into a plugin that calls it: generic over a type or a constant, or taking an
/// `impl Trait`.
fn generic(sig: &syn::Signature) -> bool {
    sig.generics
        .params
        .iter()
        .any(|p| !matches!(p, syn::GenericParam::Lifetime(_)))
        || (sig.inputs.iter())
            .any(|i| matches!(i, syn::FnArg::Typed(t) if text(&t.ty).contains("impl ")))
}

fn idents(tokens: proc_macro2::TokenStream, out: &mut BTreeSet<String>) {
    for tree in tokens {
        match tree {
            proc_macro2::TokenTree::Ident(i) => {
                out.insert(i.to_string());
            }
            proc_macro2::TokenTree::Group(g) => idents(g.stream(), out),
            _ => {}
        }
    }
}

impl Walk {
    fn put(&mut self, key: String, value: &str, always: bool) {
        self.all.insert(key.clone(), hash_of(value));
        if always {
            self.always.insert(key);
        }
    }

    fn callable(&mut self, key: String, name: String, value: &str, public: bool) {
        self.put(key.clone(), value, false);
        self.callables.push(Callable { key, name, public });
    }

    fn items(&mut self, items: &[syn::Item], path: &str, dir: &Path, file: &Path) {
        for item in items {
            self.item(item, path, dir, file);
        }
    }

    fn item(&mut self, item: &syn::Item, path: &str, dir: &Path, file: &Path) {
        use syn::Item;
        match item {
            Item::Struct(_) | Item::Enum(_) | Item::Union(_) => {
                let (attrs, ident) = match item {
                    Item::Struct(s) => (&s.attrs, &s.ident),
                    Item::Enum(e) => (&e.attrs, &e.ident),
                    Item::Union(u) => (&u.attrs, &u.ident),
                    _ => return,
                };
                if test_only(attrs) {
                    return;
                }
                let name = format!("{path}::{ident}{}", cfg_of(attrs));
                for a in attrs.iter().filter(|a| a.path().is_ident("derive")) {
                    let derived = a.parse_args_with(
                        syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
                    );
                    for t in derived.into_iter().flatten() {
                        self.put(format!("impl {} for {name}", text(&t)), "derive", true);
                    }
                }
                let mut item = item.clone();
                match &mut item {
                    Item::Struct(s) => strip_attrs(&mut s.attrs),
                    Item::Enum(e) => strip_attrs(&mut e.attrs),
                    Item::Union(u) => strip_attrs(&mut u.attrs),
                    _ => {}
                }
                Strip.visit_item_mut(&mut item);
                self.put(format!("type {name}"), &text(&item), true);
            }
            Item::Trait(t) => {
                if test_only(&t.attrs) {
                    return;
                }
                let mut t = t.clone();
                strip_attrs(&mut t.attrs);
                for i in t.items.iter_mut() {
                    match i {
                        syn::TraitItem::Fn(f) => {
                            f.attrs.retain(|a| !a.path().is_ident("doc"));
                            if let Some(body) = f.default.take() {
                                idents(body.to_token_stream(), &mut self.reach);
                                f.semi_token = Some(Default::default());
                            }
                            f.sig = bare(&f.sig);
                        }
                        syn::TraitItem::Const(c) => c.attrs.retain(|a| !a.path().is_ident("doc")),
                        syn::TraitItem::Type(ty) => ty.attrs.retain(|a| !a.path().is_ident("doc")),
                        _ => {}
                    }
                }
                Strip.visit_item_trait_mut(&mut t);
                let name = format!("{path}::{}{}", t.ident, cfg_of(&t.attrs));
                self.put(format!("trait {name}"), &text(&t), true);
            }
            Item::Impl(i) => self.imp(i, path),
            Item::Fn(f) => {
                if test_only(&f.attrs) {
                    return;
                }
                if generic(&f.sig) || inlined(&f.attrs) {
                    idents(f.block.to_token_stream(), &mut self.reach);
                }
                let key = format!("fn {path}::{}{}", f.sig.ident, cfg_of(&f.attrs));
                let public = matches!(f.vis, syn::Visibility::Public(_));
                self.callable(
                    key,
                    f.sig.ident.to_string(),
                    &signature(&f.vis, &f.sig),
                    public,
                );
            }
            Item::Const(c) => {
                if test_only(&c.attrs) {
                    return;
                }
                let (vis, ident, ty) = (&c.vis, &c.ident, &c.ty);
                let key = format!("const {path}::{ident}{}", cfg_of(&c.attrs));
                let public = matches!(c.vis, syn::Visibility::Public(_));
                self.callable(
                    key,
                    ident.to_string(),
                    &text(&quote!(#vis const #ident: #ty)),
                    public,
                );
            }
            Item::Static(s) => {
                if test_only(&s.attrs) {
                    return;
                }
                let (vis, mutability, ident, ty) = (&s.vis, &s.mutability, &s.ident, &s.ty);
                let key = format!("static {path}::{ident}{}", cfg_of(&s.attrs));
                self.put(
                    key,
                    &text(&quote!(#vis static #mutability #ident: #ty)),
                    true,
                );
            }
            Item::Type(t) => {
                if test_only(&t.attrs) {
                    return;
                }
                let mut t = t.clone();
                strip_attrs(&mut t.attrs);
                let key = format!("alias {path}::{}{}", t.ident, cfg_of(&t.attrs));
                self.put(key, &text(&t), true);
            }
            Item::Use(u) => {
                if matches!(u.vis, syn::Visibility::Public(_)) && !test_only(&u.attrs) {
                    let mut leaves = Vec::new();
                    use_leaves(&u.tree, String::new(), &mut leaves);
                    for (name, target) in leaves {
                        self.put(
                            format!("use {path}::{name}{}", cfg_of(&u.attrs)),
                            &target,
                            true,
                        );
                    }
                }
            }
            Item::Macro(m) => {
                if has_attr(&m.attrs, "macro_export")
                    && let Some(ident) = &m.ident
                {
                    idents(m.mac.tokens.clone(), &mut self.reach);
                    let krate = path.split("::").next().unwrap_or_default();
                    self.put(format!("macro {krate}::{ident}"), "", true);
                }
            }
            Item::ForeignMod(f) => {
                for i in &f.items {
                    if let syn::ForeignItem::Fn(func) = i {
                        let key = format!("extern {path}::{}", func.sig.ident);
                        self.put(key, &signature(&func.vis, &func.sig), true);
                    }
                }
            }
            Item::Mod(m) => {
                if test_only(&m.attrs) {
                    return;
                }
                let inner = format!("{path}::{}", m.ident);
                let sub = dir.join(m.ident.to_string());
                match &m.content {
                    Some((_, items)) => self.items(items, &inner, &sub, file),
                    None => {
                        let named = (m.attrs.iter())
                            .find(|a| a.path().is_ident("path"))
                            .and_then(|a| match &a.meta {
                                syn::Meta::NameValue(nv) => match &nv.value {
                                    syn::Expr::Lit(syn::ExprLit {
                                        lit: syn::Lit::Str(s),
                                        ..
                                    }) => Some(s.value()),
                                    _ => None,
                                },
                                _ => None,
                            });
                        let found = match named {
                            Some(p) => [file.parent().map(|d| d.join(&p)), Some(dir.join(&p))]
                                .into_iter()
                                .flatten()
                                .find(|p| p.is_file()),
                            None => [
                                dir.join(format!("{}.rs", m.ident)),
                                dir.join(m.ident.to_string()).join("mod.rs"),
                            ]
                            .into_iter()
                            .find(|p| p.is_file()),
                        };
                        if let Some(found) = found {
                            self.file(&found, &inner);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn imp(&mut self, i: &syn::ItemImpl, path: &str) {
        if test_only(&i.attrs) {
            return;
        }
        let generic_impl =
            (i.generics.params.iter()).any(|p| !matches!(p, syn::GenericParam::Lifetime(_)));
        let (generics, self_ty, where_clause) = (&i.generics, &i.self_ty, &i.generics.where_clause);
        let unsafety = &i.unsafety;
        let owner = match &i.trait_ {
            Some((bang, t, _)) => {
                let header =
                    text(&quote!(#unsafety impl #generics #bang #t for #self_ty #where_clause));
                self.put(
                    format!("impl {path}: {header}{}", cfg_of(&i.attrs)),
                    "",
                    true,
                );
                format!("<{} as {}>", text(self_ty), text(t))
            }
            None => text(self_ty),
        };
        let traited = i.trait_.is_some();
        for item in &i.items {
            match item {
                syn::ImplItem::Fn(f) => {
                    if test_only(&f.attrs) {
                        continue;
                    }
                    if generic_impl || generic(&f.sig) || inlined(&f.attrs) {
                        idents(f.block.to_token_stream(), &mut self.reach);
                    }
                    let key = format!(
                        "fn {path}::{owner}::{}{}{}",
                        f.sig.ident,
                        cfg_of(&i.attrs),
                        cfg_of(&f.attrs)
                    );
                    let value = signature(&f.vis, &f.sig);
                    // A trait's method is the trait's to call: kept like it.
                    match traited {
                        true => self.put(key, &value, true),
                        false => {
                            let public = matches!(f.vis, syn::Visibility::Public(_));
                            self.callable(key, f.sig.ident.to_string(), &value, public)
                        }
                    }
                }
                syn::ImplItem::Const(c) => {
                    let (vis, ident, ty) = (&c.vis, &c.ident, &c.ty);
                    let key = format!("const {path}::{owner}::{ident}{}", cfg_of(&i.attrs));
                    let value = text(&quote!(#vis const #ident: #ty));
                    let public = traited || matches!(c.vis, syn::Visibility::Public(_));
                    self.callable(key, ident.to_string(), &value, public);
                }
                syn::ImplItem::Type(t) => {
                    let mut t = t.clone();
                    t.attrs.retain(|a| !a.path().is_ident("doc"));
                    let key = format!("alias {path}::{owner}::{}{}", t.ident, cfg_of(&i.attrs));
                    self.put(key, &text(&t), true);
                }
                _ => {}
            }
        }
    }

    /// The module in `file`, at `path`: its `mod x;` are found beside it (`x.rs`, `x/mod.rs`), or in its own folder
    /// when it is not a `lib.rs` or `mod.rs`.
    fn file(&mut self, file: &Path, path: &str) {
        let Ok(source) = std::fs::read_to_string(file) else {
            return;
        };
        let Ok(parsed) = syn::parse_file(&source) else {
            return;
        };
        if test_only(&parsed.attrs) {
            return;
        }
        let parent = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let dir = match stem.as_str() {
            "lib" | "main" | "mod" => parent,
            _ => parent.join(stem),
        };
        self.items(&parsed.items, path, &dir, file);
    }
}

/// A `use` tree's leaves: each name it brings in (`Name`, `alias`, `*` under its prefix) with what it names.
fn use_leaves(tree: &syn::UseTree, prefix: String, out: &mut Vec<(String, String)>) {
    let join = |p: &str, n: &str| match p.is_empty() {
        true => n.to_owned(),
        false => format!("{p}::{n}"),
    };
    match tree {
        syn::UseTree::Path(p) => use_leaves(&p.tree, join(&prefix, &p.ident.to_string()), out),
        syn::UseTree::Name(n) => {
            out.push((n.ident.to_string(), join(&prefix, &n.ident.to_string())))
        }
        syn::UseTree::Rename(r) => {
            out.push((r.rename.to_string(), join(&prefix, &r.ident.to_string())))
        }
        syn::UseTree::Glob(_) => out.push((format!("{prefix}::*"), join(&prefix, "*"))),
        syn::UseTree::Group(g) => {
            for t in &g.items {
                use_leaves(t, prefix.clone(), out);
            }
        }
    }
}

/// The surface of `crates`, read from their sources (`src/lib.rs` and the modules under it).
fn surface(crates: &[Crate]) -> Surface {
    let mut walk = Walk::default();
    for c in crates {
        let lib = c.dir.join("src").join("lib.rs");
        walk.file(&lib, &c.name.replace('-', "_"));
    }
    let mut tracked = walk.always.clone();
    for c in &walk.callables {
        if c.public || walk.reach.contains(&c.name) {
            tracked.insert(c.key.clone());
        }
    }
    Surface {
        all: walk.all,
        tracked,
    }
}

/// What of the lock's surface is gone from `now`, and what changed.
fn against(
    locked: &BTreeMap<String, String>,
    now: &BTreeMap<String, String>,
) -> (Vec<String>, Vec<String>) {
    let (mut gone, mut changed) = (Vec::new(), Vec::new());
    for (key, hash) in locked {
        match now.get(key) {
            None => gone.push(key.clone()),
            Some(h) if h != hash => changed.push(key.clone()),
            Some(_) => {}
        }
    }
    (gone, changed)
}

// ---- the lock -------------------------------------------------------------------------------------------------

/// `sdk.lock`: the last release's SDK. A lock from before the surface was kept has no ABI and no items.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Lock {
    version: Version,
    abi: Option<String>,
    fingerprint: String,
    items: Option<BTreeMap<String, String>>,
}

fn read_lock(root: &Path) -> Option<Lock> {
    parse_lock(&std::fs::read_to_string(root.join("sdk.lock")).ok()?)
}

fn parse_lock(text: &str) -> Option<Lock> {
    let value = |key: &str| {
        (text.lines())
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
            .map(|v| v.trim().to_owned())
    };
    let mut items = BTreeMap::new();
    for line in text.lines() {
        if let Some((hash, key)) = line.strip_prefix("item ").and_then(|l| l.split_once(' ')) {
            items.insert(key.to_owned(), hash.to_owned());
        }
    }
    let abi = value("abi");
    Some(Lock {
        version: parse_version(&value("version")?)?,
        items: abi.is_some().then_some(items),
        abi,
        fingerprint: value("fingerprint")?,
    })
}

fn write_lock(
    root: &Path,
    version: Version,
    abi: &str,
    fingerprint: &str,
    surface: &Surface,
) -> std::io::Result<()> {
    let mut out = format!(
        "# The plugin SDK the last release shipped (#259, crates/sdk-lock): its version, its ABI (the compiler and the\n\
         # crates.io packages), its sources' fingerprint, and its surface — each item a plugin is compiled against or\n\
         # calls, with the hash of its signature or fields. Written by a release whose SDK changed:\n\
         # cargo run -p artoo-sdk-lock -- write\n\
         version {}\nabi {abi}\nfingerprint {fingerprint}\n",
        said(version)
    );
    for key in &surface.tracked {
        out.push_str(&format!("item {} {key}\n", surface.all[key]));
    }
    std::fs::write(root.join("sdk.lock"), out)
}

/// A few of `keys`, said: `fn a, type b and 3 more`.
fn some(keys: &[String]) -> String {
    let shown: Vec<&str> = keys.iter().take(4).map(String::as_str).collect();
    match keys.len() > shown.len() {
        true => format!("{} and {} more", shown.join(", "), keys.len() - shown.len()),
        false => shown.join(", "),
    }
}

/// Where the SDK stands against its lock; why it breaks the rule, if it does. `release`: this is a release, which
/// must have written its lock.
fn check(root: &Path, release: bool) -> Result<String, String> {
    let crates = sdk_crates(root);
    let version = sdk_version(root)?;
    cargo_versions(&crates, version.0)?;
    let lock = read_lock(root)
        .ok_or("no sdk.lock at the root: write it (cargo run -p artoo-sdk-lock -- write)")?;
    let (abi, print) = (abi(root, &crates), fingerprint(&crates));
    let now = said(version);
    let was = said(lock.version);
    if print == lock.fingerprint && lock.abi.as_deref() == Some(abi.as_str()) {
        return match version == lock.version {
            true => Ok(format!("SDK {now}, as released")),
            false => Err(format!(
                "nothing in the plugin SDK changed since its release {was}: keep that version — {now} would say it did"
            )),
        };
    }
    if release {
        return Err(format!(
            "the plugin SDK changed since sdk.lock's {was} and this release did not write it: cargo run -p artoo-sdk-lock -- write"
        ));
    }
    // What the change needs: a major when what a plugin built against the lock uses is gone or changed.
    let mut why = Vec::new();
    match (&lock.abi, &lock.items) {
        (Some(locked_abi), Some(items)) => {
            if *locked_abi != abi {
                why.push("the compiler releases build with, or a crates.io package the SDK builds with, changed".to_owned());
            }
            let (gone, changed) = against(items, &surface(&crates).all);
            if !gone.is_empty() {
                why.push(format!("gone: {}", some(&gone)));
            }
            if !changed.is_empty() {
                why.push(format!("changed: {}", some(&changed)));
            }
        }
        _ => why.push(format!(
            "sdk.lock's {was} is from before the SDK's surface was kept"
        )),
    }
    let next_major = format!("{}.0", lock.version.0 + 1);
    let next_minor = format!("{}.{}", lock.version.0, lock.version.1 + 1);
    let names: Vec<&str> = crates.iter().map(|c| c.name.as_str()).collect();
    if version.0 > lock.version.0 {
        return match version.1 {
            0 => Ok(format!(
                "SDK {now}: a new major since {was}; its plugins are built again for it once, at the next release"
            )),
            _ => Err(format!(
                "a new major starts at its minor 0: SDK {}.0",
                version.0
            )),
        };
    }
    if version.0 < lock.version.0 {
        return Err(format!(
            "the plugin SDK's version {now} is under its release's, {was}"
        ));
    }
    if !why.is_empty() {
        return Err(format!(
            "the plugin SDK changed what a plugin built against {was} uses ({}): give it version {next_major} — `SDK` in \
             {VERSION_FILE}, and Cargo version {}.0.0 in its crates ({}); its plugins are built again for it once",
            why.join("; "),
            lock.version.0 + 1,
            names.join(", ")
        ));
    }
    match version.1 > lock.version.1 {
        true => Ok(format!(
            "SDK {now}: added to since {was}; the plugins built for {was} keep loading"
        )),
        false => Err(format!(
            "the plugin SDK changed since its release {was}, keeping all a plugin uses: give it version {next_minor} \
             (`SDK` in {VERSION_FILE}); the plugins built for {was} keep loading"
        )),
    }
}

fn main() {
    let root = root();
    let said_now = match std::env::args().nth(1).as_deref() {
        Some("write") => {
            let crates = sdk_crates(&root);
            sdk_version(&root).and_then(|version| {
                cargo_versions(&crates, version.0)?;
                let (abi, print, surface) =
                    (abi(&root, &crates), fingerprint(&crates), surface(&crates));
                write_lock(&root, version, &abi, &print, &surface)
                    .map(|()| {
                        format!(
                            "sdk.lock: SDK {}, {} items",
                            said(version),
                            surface.tracked.len()
                        )
                    })
                    .map_err(|e| e.to_string())
            })
        }
        Some("release") => check(&root, true),
        _ => check(&root, false),
    };
    match said_now {
        Ok(text) => println!("{text}"),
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
        assert_eq!(parse_version("3.1"), Some((3, 1)));
        assert_eq!(parse_version("5.0.0"), Some((5, 0)));
        assert_eq!(parse_version("x"), None);
    }

    #[test]
    fn a_lock_reads_back_as_written_and_an_old_one_has_no_surface() {
        let old = parse_lock("# x\nversion 5.0.0\nfingerprint ab\n").unwrap();
        assert_eq!((old.version, old.abi, old.items), ((5, 0), None, None));
        let new = parse_lock("version 6.1\nabi cd\nfingerprint ab\nitem 123 fn a::b\nitem 456 impl a: impl X for Y\n")
            .unwrap();
        assert_eq!(new.version, (6, 1));
        let items = new.items.unwrap();
        assert_eq!(items["impl a: impl X for Y"], "456");
        assert_eq!(items["fn a::b"], "123");
    }

    /// The surface of one crate whose `src/lib.rs` is `source`.
    fn surface_of(source: &str) -> Surface {
        let dir = tempfile_dir();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/lib.rs"), source).unwrap();
        std::fs::write(dir.join("src/inner.rs"), "pub fn deep() {}\n").unwrap();
        let s = surface(&[Crate {
            name: "kit".into(),
            dir: dir.clone(),
        }]);
        let _ = std::fs::remove_dir_all(&dir);
        s
    }

    fn tempfile_dir() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("artoo-sdk-lock-{}-{n}", std::process::id()))
    }

    /// The lock's items of `before`, against the surface of `after`: what is gone and what changed.
    fn change(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
        let before = surface_of(before);
        let locked: BTreeMap<String, String> = (before.tracked.iter())
            .map(|k| (k.clone(), before.all[k].clone()))
            .collect();
        against(&locked, &surface_of(after).all)
    }

    const KIT: &str = r#"
        mod inner;
        pub use inner::{deep};
        /// A box.
        #[derive(Clone, Debug)]
        pub struct Look { pub size: f32, hidden: u8 }
        pub enum Kind { A, B(u32) }
        pub trait Draw { fn draw(&self, at: f32) -> u8 { helper() } }
        impl Look { pub fn new(size: f32) -> Self { Look { size, hidden: 0 } } fn private(&self) {} }
        pub fn on<F: Fn()>(f: F) { reached(); f() }
        fn reached() {}
        fn helper() -> u8 { 0 }
        fn alone(x: u32) {}
        const ICONS: &[&str] = &["a"];
        #[cfg(test)] mod tests { pub fn t() {} }
    "#;

    #[test]
    fn the_surface_is_what_a_plugin_is_built_against() {
        let s = surface_of(KIT);
        for key in [
            "type kit::Look",
            "impl Clone for kit::Look",
            "type kit::Kind",
            "trait kit::Draw",
            "fn kit::Look::new",
            "fn kit::on",
            "fn kit::reached",
            "fn kit::helper",
            "fn kit::inner::deep",
            "use kit::deep",
        ] {
            assert!(s.tracked.contains(key), "{key} in {:?}", s.tracked);
        }
        // Private, and named by no body a plugin compiles: free to change.
        for key in ["fn kit::alone", "fn kit::Look::private", "const kit::ICONS"] {
            assert!(s.all.contains_key(key) && !s.tracked.contains(key), "{key}");
        }
        assert!(!s.all.keys().any(|k| k.contains("tests")));
    }

    #[test]
    fn what_is_added_needs_a_minor_and_what_changed_a_major() {
        // Added: a function, a type, an icon, a name to a `pub use`; a doc, an argument's name, a body.
        let added = KIT
            .replace(
                "pub use inner::{deep};",
                "pub use inner::{deep, deep as deeper};",
            )
            .replace("/// A box.", "/// A box, drawn.")
            .replace("pub fn new(size: f32)", "pub fn new(width: f32)")
            .replace(
                "fn alone(x: u32) {}",
                "fn alone(x: u64) {} pub fn more() {} pub struct New;",
            )
            .replace(r#"&["a"]"#, r#"&["a", "b"]"#)
            .replace("{ reached(); f() }", "{ reached(); f(); f() }");
        assert_eq!(change(KIT, &added), (vec![], vec![]));
        // Changed: a field, a variant, a trait's method, a signature, a function a generic body calls.
        for (from, to, key) in [
            ("hidden: u8", "hidden: u16", "type kit::Look"),
            ("B(u32)", "B(u32), C", "type kit::Kind"),
            (
                "fn draw(&self, at: f32) -> u8",
                "fn draw(&self, at: f64) -> u8",
                "trait kit::Draw",
            ),
            (
                "pub fn new(size: f32)",
                "pub fn new(size: f64)",
                "fn kit::Look::new",
            ),
            ("fn reached() {}", "fn reached(x: u8) {}", "fn kit::reached"),
        ] {
            let (gone, changed) = change(KIT, &KIT.replace(from, to));
            assert!(
                gone.is_empty() && changed == [key.to_owned()],
                "{from} → {to}: {gone:?} {changed:?}"
            );
        }
        // Gone: a public function, a derive, a re-export.
        let (gone, _) = change(
            KIT,
            &KIT.replace("#[derive(Clone, Debug)]", "#[derive(Debug)]"),
        );
        assert_eq!(gone, ["impl Clone for kit::Look"]);
        let (gone, _) = change(
            KIT,
            &KIT.replace("pub fn on<F: Fn()>(f: F) { reached(); f() }", ""),
        );
        assert!(gone.contains(&"fn kit::on".to_owned()), "{gone:?}");
    }
}
