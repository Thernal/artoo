//! Artoo's core: git, highlighting, the platform layer and what is remembered between runs — nothing that draws (#165).

pub mod anchor;
pub mod applog;
pub mod clock;
pub mod codeowners;
pub mod editor;
pub mod emoji;
pub mod files;
pub mod fswatch;
pub mod generated;
pub mod git;
pub mod highlight;
pub mod http;
pub mod labels;
pub mod links;
pub mod markdown;
pub mod mddiff;
mod mdhtml;
pub mod mr;
pub mod named;
pub mod notice;
pub mod platform;
pub mod rank;
pub mod request_drafts;
pub mod request_edits;
pub mod route;
pub mod rows;
pub mod search;
pub mod select;
pub mod storage;
pub mod structural;
pub mod symbols;
pub mod textedit;
pub mod themes;
pub mod worddiff;

/// The commit this build is made from, as the app said it when it started.
static COMMIT: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// The app's version, as the app said it when it started: the core is the plugin SDK's (#259), whose version is its
/// own, so the app's is no part of it.
static VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// The app says which commit it is built from (its `build.rs`), before anything asks.
pub fn set_commit(commit: &'static str) {
    COMMIT.set(commit).ok();
}

/// The app says its version, before anything asks.
pub fn set_version(version: &'static str) {
    VERSION.set(version).ok();
}

/// The commit this build is made from; "unknown" where no app said it (a crate's own tests).
pub fn commit() -> &'static str {
    COMMIT.get().copied().unwrap_or("unknown")
}

/// "0.2.0": the release this build is of.
pub fn release() -> &'static str {
    VERSION.get().copied().unwrap_or("dev")
}

/// "Artoo 0.2.0 (7c5758f)": which build it is.
pub fn version() -> String {
    let version = VERSION.get().copied().unwrap_or("dev");
    format!("Artoo {version} ({})", commit())
}
