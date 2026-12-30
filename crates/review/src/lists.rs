//! The Changes list as the review keeps it: a file's key in the tree, the rows shown (`changes::file_items`) and
//! the files in their order, the folders opened to show a file, the list scrolled to it.

use crate::changes::{FileItem, file_items, files_of, inside, row_key, since_items};
use crate::review::Review;
use artoo_core::git::FileStat;
use gpui::ScrollStrategy;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

/// What the Changes list's rows are built from (`Review::items`): the diff — held, so no other takes its address
/// —, the list's form, the filter, the folded folders.
pub struct ItemsOf {
    diff: Arc<crate::diff::Diff>,
    list: bool,
    filter: String,
    collapsed: (usize, u64),
    still: Option<Rc<Vec<FileStat>>>,
    hidden: Option<HashSet<usize>>,
}

impl PartialEq for ItemsOf {
    fn eq(&self, other: &ItemsOf) -> bool {
        Arc::ptr_eq(&self.diff, &other.diff)
            && match (&self.still, &other.still) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && self.hidden == other.hidden
            && (self.list, &self.filter, self.collapsed)
                == (other.list, &other.filter, other.collapsed)
    }
}

/// The folded folders, in any order, as one number and their count.
fn folds(collapsed: &HashSet<String>) -> (usize, u64) {
    let each = |dir: &String| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        dir.hash(&mut h);
        h.finish()
    };
    (
        collapsed.len(),
        collapsed.iter().map(each).fold(0, |a, b| a ^ b),
    )
}

impl Review {
    /// File `ix`'s key in the tree (`row_key`).
    pub fn file_key(&self, ix: usize) -> Option<String> {
        let diff = self.diff.as_ref()?;
        Some(row_key(diff.tags.unstaged, ix, diff.files.get(ix)?.path()))
    }

    /// Opens every collapsed folder file `ix` is under, at any depth, and its group.
    pub fn open_folders_of(&mut self, ix: usize) {
        if let Some(key) = self.file_key(ix) {
            self.collapsed.retain(|dir| !inside(&key, dir));
        }
    }

    /// The Changes list is one flat list: as its view is set, or a new request's (`plain`).
    pub fn flat(&self) -> bool {
        self.options.list_files || self.plain.get()
    }

    /// The Changes list's rows: built again only when the diff, the list's form, the filter or a folder's fold
    /// changed since they were last.
    pub fn items(&self) -> Rc<Vec<FileItem>> {
        let Some(diff) = &self.diff else {
            return Rc::default();
        };
        let of = ItemsOf {
            diff: diff.clone(),
            list: self.flat(),
            filter: self.pfilter.clone(),
            collapsed: folds(&self.collapsed),
            still: self.since.as_ref().map(|s| s.still.clone()),
            hidden: self.viewed_hidden(),
        };
        if let Some((built, items)) = self.items_built.borrow().as_ref()
            && *built == of
        {
            return items.clone();
        }
        let items = Rc::new(match &self.since {
            Some(since) => since_items(
                &diff.files,
                // As they were at the version you read: nothing of theirs is left to view.
                match of.hidden {
                    Some(_) => &[],
                    None => &since.still[..],
                },
                self.flat(),
                &self.pfilter,
                &self.collapsed,
                of.hidden.as_ref(),
            ),
            None => file_items(
                &diff.files,
                self.flat(),
                &self.pfilter,
                &self.collapsed,
                diff.tags.unstaged,
                of.hidden.as_ref(),
            ),
        });
        *self.items_built.borrow_mut() = Some((of, items.clone()));
        items
    }

    /// The files the list leaves out while it shows only those not viewed: the viewed ones, but the one open, which
    /// goes once you leave it. None while it shows them all.
    fn viewed_hidden(&self) -> Option<HashSet<usize>> {
        let diff = (self.diff.as_ref()).filter(|_| self.only_unviewed())?;
        let viewed = |ix: &usize| {
            *ix != self.file && self.review_state(*ix) == Some(crate::reviewed::State::Done)
        };
        Some((0..diff.files.len()).filter(viewed).collect())
    }

    /// Whether the list leaves out the files viewed: as asked, where files are viewed and not staged.
    pub(crate) fn only_unviewed(&self) -> bool {
        self.options.only_unviewed
            && !self.staging()
            && !self.plain.get()
            && self.review_progress().is_some()
    }

    /// File indexes in the order the island shows them: what ← and → walk through.
    pub fn file_order(&self) -> Vec<usize> {
        files_of(&self.items())
    }

    /// File indexes in the tree's order with every folder open: what `v` walks, so a collapsed
    /// folder's files are not passed over (#167). A filter still narrows it.
    pub fn file_order_all(&self) -> Vec<usize> {
        match &self.diff {
            Some(diff) => files_of(&file_items(
                &diff.files,
                self.flat(),
                &self.pfilter,
                &HashSet::new(),
                diff.tags.unstaged,
                self.viewed_hidden().as_ref(),
            )),
            None => Vec::new(),
        }
    }

    /// Scrolls the files island to show file `ix`.
    pub fn scroll_file_into_view(&self, ix: usize) {
        let at = self
            .items()
            .iter()
            .position(|item| matches!(item, FileItem::File { ix: i, .. } if *i == ix));
        let Some(at) = at else {
            return;
        };
        // The working tree's side is two lists: the one the file is in.
        if self.staging() {
            let (a, b) = self.worktree_ranges();
            if b.contains(&at) {
                self.staged_scroll
                    .scroll_to_item(at - b.start, ScrollStrategy::Nearest);
            } else if a.contains(&at) {
                self.file_scroll
                    .scroll_to_item(at - a.start, ScrollStrategy::Nearest);
            }
            return;
        }
        self.file_scroll.scroll_to_item(at, ScrollStrategy::Nearest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{Diff, Header};

    fn diff(paths: &[&str]) -> Arc<Diff> {
        let files = paths
            .iter()
            .map(|p| artoo_core::git::FileDiff {
                old_path: Some((*p).to_owned()),
                new_path: Some((*p).to_owned()),
                change: artoo_core::git::ChangeKind::Modified,
                added: 1,
                removed: 0,
                hunks: Vec::new(),
                old_text: None,
                new_text: None,
                note: None,
                old_image: None,
                new_image: None,
                pictures: Vec::new(),
            })
            .collect();
        Arc::new(Diff {
            header: Header::WorkingTree {
                only_unstaged: false,
                since: None,
            },
            files: Arc::new(files),
            pairs: Vec::new(),
            tags: Default::default(),
        })
    }

    #[test]
    fn the_rows_are_built_again_only_when_what_they_show_changed() {
        let mut rv = Review::new(artoo_core::storage::Settings::default());
        rv.diff = Some(diff(&["a/x.rs", "b/y.rs"]));
        let first = rv.items();
        // Read again with nothing changed: the same rows, not built again.
        assert!(Rc::ptr_eq(&first, &rv.items()));
        // A folder folded, the filter typed, another diff: built again.
        rv.collapsed.insert("a".to_owned());
        let folded = rv.items();
        assert!(!Rc::ptr_eq(&first, &folded));
        assert_eq!(files_of(&folded), [1]);
        rv.pfilter = "y".to_owned();
        assert!(!Rc::ptr_eq(&folded, &rv.items()));
        rv.diff = Some(diff(&["a/x.rs", "b/y.rs"]));
        let other = rv.items();
        assert!(Rc::ptr_eq(&other, &rv.items()));
        assert!(!Rc::ptr_eq(&folded, &other));
    }
}
