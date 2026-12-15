//! A repository's own token (Design round 74 A2): kept for one project on its host, used before the host's account's.
//! In macOS's Keychain; elsewhere — and with the connect checks' fixture — a file under `~/.config/artoo/tokens`,
//! readable by the owner only. Read once a run, then kept in memory: the Keychain is not asked on every request.

use anyhow::{Result, anyhow};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// What was read this run, by the project's web address (`WebRemote::base`).
fn read() -> &'static Mutex<HashMap<String, Option<String>>> {
    static READ: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    READ.get_or_init(Default::default)
}

/// Whether the Keychain keeps it, not a file: macOS's, outside a fixture.
fn in_keychain() -> bool {
    crate::platform::KEYCHAIN && crate::connect::fixture().is_none()
}

fn service(base: &str) -> String {
    format!("Artoo token: {base}")
}

/// The file it is kept in where there is no Keychain: beside the hosts' tokens.
fn file(base: &str) -> Option<std::path::PathBuf> {
    let safe: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(
        crate::tokens::home()?
            .join(".config/artoo/tokens/repo")
            .join(safe),
    )
}

/// Where it is kept, as the row under it says it.
pub fn kept_in() -> &'static str {
    if in_keychain() {
        "kept in the keychain"
    } else {
        "readable by you only"
    }
}

/// The project's own token, when it has one.
pub fn get(base: &str) -> Option<String> {
    if let Some(known) = read().lock().ok()?.get(base) {
        return known.clone();
    }
    let token = if in_keychain() {
        crate::platform::keychain_read(&service(base))
    } else {
        file(base).and_then(|f| std::fs::read_to_string(f).ok())
    }
    .map(|t| t.trim().to_owned())
    .filter(|t| !t.is_empty());
    if let Ok(mut all) = read().lock() {
        all.insert(base.to_owned(), token.clone());
    }
    token
}

/// The project's own token as read this run, nothing asked: what the window's thread uses (the Keychain may ask the
/// developer before it answers).
pub fn now(base: &str) -> Option<String> {
    read().lock().ok()?.get(base).cloned().flatten()
}

/// The project's own token: read when `run` (off the window's thread), else as read this run.
pub fn of(base: &str, run: bool) -> Option<String> {
    if run { get(base) } else { now(base) }
}

/// Keeps `token` as the project's own.
pub fn set(base: &str, token: &str) -> Result<()> {
    let token = token.trim();
    if in_keychain() {
        if !crate::platform::keychain_write(&service(base), token) {
            return Err(anyhow!("The keychain did not keep the token"));
        }
    } else {
        let file = file(base).ok_or_else(|| anyhow!("no home directory"))?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&file, format!("{token}\n"))?;
        crate::platform::owner_only(&file)?;
    }
    if let Ok(mut all) = read().lock() {
        all.insert(base.to_owned(), Some(token.to_owned()));
    }
    crate::kept::forget();
    Ok(())
}

/// Forgets the project's own token: its account's is used again.
pub fn forget(base: &str) {
    if in_keychain() {
        crate::platform::keychain_delete(&service(base));
    } else if let Some(file) = file(base) {
        let _ = std::fs::remove_file(file);
    }
    if let Ok(mut all) = read().lock() {
        all.insert(base.to_owned(), None);
    }
    crate::kept::forget();
}
