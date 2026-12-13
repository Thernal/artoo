//! The diff the review shows: what it is of (`Header`), its files, the version comparison's pairs and the working
//! tree's words. The review reads it (from a `Source`); a page reads what it is of to draw its header.

use artoo_core::git::{CommitInfo, FileDiff, PairCommit, RangePair, Stale, Version};
use std::collections::HashSet;
use std::sync::Arc;

/// The checked-out branch whose Working tree page shows its whole work (#209): against `base`, its main line, since
/// their merge base; `branch` its name and tip as it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Since {
    pub base: (String, git2::Oid),
    pub branch: (String, git2::Oid),
}

/// What a diff is of.
pub enum Header {
    Commit(CommitInfo),
    Versions {
        from: Version,
        to: Version,
        rebased: bool,
        conflicts: usize,
    },
    /// Uncommitted work against `HEAD`; with `since`, the checked-out branch's whole work against its main line,
    /// what is not committed with it (#209).
    WorkingTree {
        only_unstaged: bool,
        since: Option<Since>,
    },
    /// Any two refs: what `head` changed against `base`.
    Compare {
        base: (String, git2::Oid),
        head: (String, git2::Oid),
        since_merge_base: bool,
        start: git2::Oid,
        commits: usize,
        /// The merge request this is the diff of, so comments can go to it.
        request: Option<u64>,
        /// The base is a local branch behind its upstream.
        stale: Option<Stale>,
    },
    /// One commit of an older version against its counterpart in a newer one.
    Interdiff {
        from: usize,
        to: usize,
        old: PairCommit,
        new: PairCommit,
    },
}

impl Header {
    /// The commit whose changes it shows; none for the working tree.
    pub fn head(&self) -> Option<git2::Oid> {
        match self {
            Header::Commit(c) => Some(c.id),
            Header::Versions { to, .. } => Some(to.tip),
            Header::Compare { head, .. } => Some(head.1),
            Header::Interdiff { new, .. } => Some(new.id),
            Header::WorkingTree { .. } => None,
        }
    }
}

/// A diff to review: what it is of, and its files.
pub struct Diff {
    pub header: Header,
    pub files: Arc<Vec<FileDiff>>,
    /// The commits of a version comparison, paired (empty for anything else).
    pub pairs: Vec<RangePair>,
    /// The working tree's words for its files (staged, untracked…) and its two groups.
    pub tags: FileTags,
}

impl Diff {
    /// How many files: a file partly staged, in both of the working tree's groups (#22), is one.
    pub fn file_count(&self) -> usize {
        match self.tags.unstaged {
            Some(_) => self
                .files
                .iter()
                .map(FileDiff::path)
                .collect::<HashSet<_>>()
                .len(),
            None => self.files.len(),
        }
    }
}

/// The working tree's words for its files, by index: `staged`, `partly staged`, `not staged` or
/// `untracked`; empty for any other diff.
#[derive(Default)]
pub struct FileTags {
    pub words: Vec<&'static str>,
    /// In two groups (#22): how many of the files, first, are what is not staged; the rest are what is.
    pub unstaged: Option<usize>,
}

impl FileTags {
    pub fn word(&self, ix: usize) -> Option<&'static str> {
        // A committed file of the checked-out branch's whole work has no word (#209).
        self.words.get(ix).copied().filter(|w| !w.is_empty())
    }

    /// The word a row of the list shows: in a group only `untracked`, as its header says the rest.
    pub fn row_word(&self, ix: usize) -> Option<&'static str> {
        self.word(ix)
            .filter(|w| self.unstaged.is_none() || *w == "untracked")
    }
}
