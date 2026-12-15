//! The plugins' rows done in the Inbox (E, #263): kept for the whole app by their keys, since a plugin's row belongs to
//! no host project, the newest last. No list shows one again, whatever its plugin reads next; the Inbox's Done lists
//! them. Read from disk once, when the first tab starts; written in the background on each change.

use artoo_shell_api::notices::Listed;
use gpui::{App, Global};

/// A plugin's row done here: what the Inbox's Done says of it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DonePart {
    /// The row's key (`PAY-412:assigned`): the same key is the same row.
    pub key: String,
    /// What happened: `Assigned to you`.
    pub says: String,
    /// What it is about: `PAY-412 Refund rounds down on partial captures`.
    pub about: String,
    /// When it was done, Unix seconds.
    pub done: i64,
}

/// The rows done, the newest last.
#[derive(Default)]
struct Kept(Vec<DonePart>);

impl Global for Kept {}

/// The key the file keeps them under: one list for the app.
const KEY: &str = "parts";

/// Read from disk, once.
pub fn load(cx: &mut App) {
    if cx.has_global::<Kept>() {
        return;
    }
    let rows = crate::disk::read::<DonePart>(crate::disk::PARTS_DONE_FILE, KEY)
        .map(|(_, rows)| rows)
        .unwrap_or_default();
    cx.set_global(Kept(rows));
}

/// Whether row `key` was done here.
pub fn is_done(key: &str, cx: &App) -> bool {
    cx.try_global::<Kept>()
        .is_some_and(|k| k.0.iter().any(|d| d.key == key))
}

/// The rows done, the newest last.
pub fn all(cx: &App) -> Vec<DonePart> {
    cx.try_global::<Kept>()
        .map(|k| k.0.clone())
        .unwrap_or_default()
}

/// `parts` without those done here.
pub fn not_done(parts: Vec<Listed>, cx: &App) -> Vec<Listed> {
    parts.into_iter().filter(|r| !is_done(&r.key, cx)).collect()
}

/// Row `row` done here.
pub fn done(row: DonePart, cx: &mut App) {
    let at = row.done;
    let rows = with(&all(cx), row);
    keep(rows, at, cx);
}

/// Row `key` listed again (its toast's Undo).
pub fn undone(key: &str, at: i64, cx: &mut App) {
    let rows = without(&all(cx), key);
    keep(rows, at, cx);
}

/// `rows` are the ones done: kept, every window drawn again, and written in the background.
fn keep(rows: Vec<DonePart>, at: i64, cx: &mut App) {
    cx.set_global(Kept(rows.clone()));
    cx.refresh_windows();
    cx.background_executor()
        .spawn(async move { crate::disk::write(crate::disk::PARTS_DONE_FILE, KEY, at, &rows) })
        .detach();
}

/// `list` with `row` done: once, the newest last, the oldest let go past the most kept.
fn with(list: &[DonePart], row: DonePart) -> Vec<DonePart> {
    let mut list: Vec<DonePart> = list.iter().filter(|d| d.key != row.key).cloned().collect();
    list.push(row);
    let over = list.len().saturating_sub(MOST);
    list.drain(..over);
    list
}

/// `list` without row `key`.
fn without(list: &[DonePart], key: &str) -> Vec<DonePart> {
    list.iter().filter(|d| d.key != key).cloned().collect()
}

/// The most rows kept done.
const MOST: usize = 300;

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, done: i64) -> DonePart {
        DonePart {
            key: key.into(),
            says: "Assigned to you".into(),
            about: format!("{key} Refund rounds down"),
            done,
        }
    }

    #[test]
    fn a_row_done_is_kept_once_the_newest_last() {
        let list = with(&[], row("PAY-1:assigned", 10));
        let list = with(&list, row("PAY-2:assigned", 20));
        let list = with(&list, row("PAY-1:assigned", 30));
        let keys: Vec<&str> = list.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, ["PAY-2:assigned", "PAY-1:assigned"]);
        assert_eq!(list[1].done, 30);
        assert_eq!(list[1].says, "Assigned to you");
    }

    #[test]
    fn undo_lists_the_row_again_and_the_oldest_go_past_the_most() {
        let list = with(&[], row("PAY-1:assigned", 10));
        assert!(without(&list, "PAY-1:assigned").is_empty());
        let mut many = Vec::new();
        for n in 0..MOST + 5 {
            many = with(&many, row(&format!("PAY-{n}:assigned"), n as i64));
        }
        assert_eq!(many.len(), MOST);
        assert_eq!(many[0].key, "PAY-5:assigned");
    }
}
