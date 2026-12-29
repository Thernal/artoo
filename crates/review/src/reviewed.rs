//! The marks of files read: which files of a diff a reviewer read, kept per commit, version range or merge request on
//! this machine (`Store`); a file that changes in a newer version loses its mark (`fingerprint`).

use crate::diff::Header;
use crate::review::Review;
use artoo_core::git::FileDiff;
use artoo_core::storage;
use artoo_review_api::{Host, ReviewOf, Seen};
use gpui::App;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub use artoo_review_api::ReviewState as State;

/// A file marked reviewed: its fingerprint then, when (0: not known, an older mark), and the head
/// the diff was at — its version says "at v2" (X59).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mark {
    fp: u64,
    time: i64,
    head: Option<git2::Oid>,
}

impl Mark {
    fn now(fp: u64, head: Option<git2::Oid>) -> Self {
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        Self { fp, time, head }
    }
}

/// Past `limit` entries, the one written longest ago (`age`, smallest first) goes, never `keep`,
/// the one just written: a `HashMap`'s first key is none of the two, and was often the new one
/// (#163).
fn cap<V, A: Ord>(map: &mut HashMap<String, V>, limit: usize, keep: &str, age: impl Fn(&V) -> A) {
    while map.len() > limit {
        let Some(oldest) = map
            .iter()
            .filter(|(key, _)| *key != keep)
            .min_by_key(|(_, v)| age(v))
            .map(|(key, _)| key.clone())
        else {
            return;
        };
        map.remove(&oldest);
    }
}

/// Between the open paths of a head's progress (`reviewed-progress.txt`'s fourth column).
const OPEN_SEP: &str = "\u{1f}";

/// Every mark ever made: per scope, per path, the file when it was marked.
#[derive(Default)]
pub struct Store {
    marks: HashMap<String, HashMap<String, Mark>>,
    /// `root|commit` of every head whose whole diff was reviewed: a branch or merge request whose tip
    /// is one of them shows ✓, and a new push (a new tip) takes it away. The value is the order it
    /// was written in: the file keeps them oldest first.
    heads: HashMap<String, u64>,
    /// `root|commit` → (files reviewed, files, order written) of the last whole diff read up to that
    /// head: how far a branch or request got, for the lists. Kept oldest first too.
    progress: HashMap<String, (u32, u32, u64)>,
    /// `root|commit` → the paths of that whole diff left open: a mark made in another reading of the same
    /// head (Since v2) moves its count without the whole diff open (#182).
    open: HashMap<String, Vec<String>>,
    /// The order the next head or progress written takes.
    next: u64,
    /// One more each time a mark is made or taken back: what is counted from the marks is counted again (#209).
    pub generation: u64,
}

impl Store {
    /// The marks every tab reads and writes, read from this machine once: each tab keeping its own copy wrote it
    /// whole over the others', and a file marked in one tab was unmarked after the next start.
    pub fn shared() -> Rc<RefCell<Self>> {
        thread_local! {
            static SHARED: Rc<RefCell<Store>> = Rc::new(RefCell::new(Store::load()));
        }
        SHARED.with(Rc::clone)
    }

    fn load() -> Self {
        let mut store = Self::parse(&storage::read("reviewed.txt"));
        store.heads = storage::read("reviewed-heads.txt")
            .lines()
            .zip(0..)
            .map(|(key, order)| (key.to_owned(), order))
            .collect();
        store.progress = storage::read("reviewed-progress.txt")
            .lines()
            .zip(0..)
            .filter_map(|(line, order)| {
                let mut parts = line.split('\t');
                let key = parts.next()?.to_owned();
                let done = parts.next()?.parse().ok()?;
                let total = parts.next()?.parse().ok()?;
                Some((key, (done, total, order), parts.next().map(str::to_owned)))
            })
            .map(|(key, progress, open)| {
                if let Some(open) = open.filter(|o| !o.is_empty()) {
                    let paths = open.split(OPEN_SEP).map(str::to_owned).collect();
                    store.open.insert(key.clone(), paths);
                }
                (key, progress)
            })
            .collect();
        store.next = store.heads.len().max(store.progress.len()) as u64;
        store
    }

    fn tick(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// How far the whole diff up to `head` got: (files reviewed, files).
    pub fn head_progress(&self, root: &str, head: git2::Oid) -> Option<(u32, u32)> {
        self.progress
            .get(&Self::head_key(root, head))
            .map(|&(done, total, _)| (done, total))
    }

    /// How far the whole diff up to `head` got, and its files left `open`.
    pub fn set_progress(
        &mut self,
        root: &str,
        head: git2::Oid,
        done: u32,
        total: u32,
        open: Vec<String>,
    ) {
        let key = Self::head_key(root, head);
        if self.head_progress(root, head) == Some((done, total))
            && self.open.get(&key).is_some_and(|o| *o == open)
        {
            return;
        }
        if done == 0 {
            self.progress.remove(&key);
            self.open.remove(&key);
        } else {
            let order = self.tick();
            self.progress.insert(key.clone(), (done, total, order));
            self.open.insert(key.clone(), open);
        }
        cap(&mut self.progress, 500, &key, |&(_, _, order)| order);
        self.open.retain(|k, _| self.progress.contains_key(k));
        self.save_progress();
    }

    fn save_progress(&self) {
        let mut rows: Vec<_> = self.progress.iter().collect();
        rows.sort_unstable_by_key(|(_, (_, _, order))| *order);
        let lines: Vec<String> = rows
            .into_iter()
            .map(|(k, (d, t, _))| {
                let open = self
                    .open
                    .get(k)
                    .map(|o| o.join(OPEN_SEP))
                    .unwrap_or_default();
                format!("{k}\t{d}\t{t}\t{open}")
            })
            .collect();
        storage::save("reviewed-progress.txt", lines.join("\n") + "\n");
    }

    /// File `path` read in another reading of the whole diff up to `head` (Since v2, #182): no longer open
    /// there, its count one more, and the head reviewed once none is open. Whether it moved anything.
    pub fn read_at(&mut self, root: &str, head: git2::Oid, path: &str) -> bool {
        let key = Self::head_key(root, head);
        let Some(open) = self.open.get_mut(&key) else {
            return false;
        };
        let Some(at) = open.iter().position(|p| p == path) else {
            return false;
        };
        open.remove(at);
        let left = open.is_empty();
        if let Some((done, total, _)) = self.progress.get(&key).copied() {
            let order = self.tick();
            self.progress
                .insert(key, ((done + 1).min(total), total, order));
        }
        self.save_progress();
        if left {
            self.set_head(root, head, true);
        }
        true
    }

    /// Whether a reading of `root` marked `path` with fingerprint `fp`: the same change read anywhere — a
    /// comparison of the same branch, a commit that is its only change (#182).
    pub fn read_anywhere(&self, root: &str, path: &str, fp: u64) -> bool {
        let prefix = format!("{root}|");
        (self.marks.iter())
            .filter(|(scope, _)| scope.starts_with(&prefix))
            .any(|(_, files)| files.get(path).is_some_and(|m| m.fp == fp))
    }

    /// Every file marked in `root`, by its path and the fingerprint it was marked with: what `read_anywhere` asks, at
    /// once.
    pub fn read_files(&self, root: &str) -> std::collections::HashSet<(&str, u64)> {
        let prefix = format!("{root}|");
        (self.marks.iter())
            .filter(|(scope, _)| scope.starts_with(&prefix))
            .flat_map(|(_, files)| files.iter().map(|(path, m)| (path.as_str(), m.fp)))
            .collect()
    }

    /// Whether `path` was read in a since view up to `head` (`Since v2`): what changed since a version read,
    /// read to this head (#182).
    pub fn read_since(&self, root: &str, path: &str, head: git2::Oid) -> bool {
        let (prefix, suffix) = (format!("{root}|ver:"), format!("..{head}"));
        (self.marks.iter())
            .filter(|(scope, _)| scope.starts_with(&prefix) && scope.ends_with(&suffix))
            .any(|(_, files)| files.contains_key(path))
    }

    /// Un-views `path` of `root` everywhere it counts as read in another reading (#232): the same change marked in
    /// any other comparison, in a since view, in a commit. Without it the file stays ticked by its crossing.
    pub fn unread_elsewhere(&mut self, root: &str, path: &str, fp: u64, scope: &str) {
        let prefix = format!("{root}|");
        let mut moved = false;
        self.marks.retain(|key, files| {
            if key == scope || !key.starts_with(&prefix) {
                return true;
            }
            let kept_by_commit_or_since = key[prefix.len()..].starts_with("commit:")
                || key[prefix.len()..].starts_with("ver:");
            if files
                .get(path)
                .is_some_and(|m| m.fp == fp || kept_by_commit_or_since)
            {
                files.remove(path);
                moved = true;
            }
            !files.is_empty()
        });
        if moved {
            self.save();
        }
    }

    /// Whether `path` was marked in commit `id`'s own diff.
    pub fn read_in_commit(&self, root: &str, path: &str, id: git2::Oid) -> bool {
        (self.marks.get(&format!("{root}|commit:{id}"))).is_some_and(|f| f.contains_key(path))
    }

    /// Whether `path` was marked in any commit of `root`: only then are a branch's commits asked.
    pub fn read_in_commits(&self, root: &str, path: &str) -> bool {
        let prefix = format!("{root}|commit:");
        (self.marks.iter())
            .filter(|(scope, _)| scope.starts_with(&prefix))
            .any(|(_, files)| files.contains_key(path))
    }

    fn save_heads(&mut self) {
        // A head read whole moves a request between the list's groups (#251).
        self.generation += 1;
        let mut rows: Vec<_> = self.heads.iter().collect();
        rows.sort_unstable_by_key(|(_, order)| **order);
        let lines: Vec<&str> = rows.into_iter().map(|(k, _)| k.as_str()).collect();
        storage::save("reviewed-heads.txt", lines.join("\n") + "\n");
    }

    fn head_key(root: &str, head: git2::Oid) -> String {
        format!("{root}|{head}")
    }

    pub fn head_done(&self, root: &str, head: git2::Oid) -> bool {
        self.heads.contains_key(&Self::head_key(root, head))
    }

    pub fn set_head(&mut self, root: &str, head: git2::Oid, done: bool) {
        let key = Self::head_key(root, head);
        let changed = if done {
            !self.heads.contains_key(&key) && {
                let order = self.tick();
                self.heads.insert(key.clone(), order);
                true
            }
        } else {
            self.heads.remove(&key).is_some()
        };
        if changed {
            cap(&mut self.heads, 500, &key, |&order| order);
            self.save_heads();
        }
    }

    /// The scopes of `root` that keep the marks of `of`: a request's own, a branch's against each base it was read
    /// against.
    fn scopes_of(&self, root: &str, of: &ReviewOf) -> Vec<String> {
        let ours = |scope: &str| {
            let Some(key) = scope.strip_prefix(root).and_then(|s| s.strip_prefix('|')) else {
                return false;
            };
            match of {
                ReviewOf::Request(iid) => key == format!("mr:{iid}"),
                ReviewOf::Branch(names) => (key.strip_prefix("name:"))
                    .and_then(|key| key.split_once("..."))
                    .is_some_and(|(_, head)| names.iter().any(|name| name == head)),
            }
        };
        self.marks.keys().filter(|s| ours(s)).cloned().collect()
    }

    /// Every mark of `of` goes, here and where the same change was read (`unread_elsewhere`), and how far its `head`
    /// got.
    pub fn forget(&mut self, root: &str, of: &ReviewOf, head: Option<git2::Oid>) {
        for scope in self.scopes_of(root, of) {
            for (path, mark) in self.marks.remove(&scope).unwrap_or_default() {
                self.unread_elsewhere(root, &path, mark.fp, &scope);
            }
        }
        self.save();
        if let Some(head) = head {
            self.set_head(root, head, false);
            self.set_progress(root, head, 0, 0, Vec::new());
        }
    }

    /// Marks or unmarks many files of one scope with a single write.
    pub fn set_many(
        &mut self,
        scope: &str,
        files: &[(String, u64)],
        done: bool,
        head: Option<git2::Oid>,
    ) {
        let entry = self.marks.entry(scope.to_owned()).or_default();
        for (path, fp) in files {
            if done {
                entry.insert(path.clone(), Mark::now(*fp, head));
            } else {
                entry.remove(path);
            }
        }
        if entry.is_empty() {
            self.marks.remove(scope);
        }
        self.prune(scope);
        self.save();
    }

    /// `scope path fingerprint [time head]`, tab apart; older lines have no time and head.
    fn parse(text: &str) -> Self {
        let mut marks: HashMap<String, HashMap<String, Mark>> = HashMap::new();
        for line in text.lines() {
            let mut parts = line.splitn(5, '\t');
            let (Some(scope), Some(path), Some(fp)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let time = parts.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let head = parts.next().and_then(|h| git2::Oid::from_str(h).ok());
            if let Ok(fp) = u64::from_str_radix(fp, 16) {
                marks
                    .entry(scope.to_owned())
                    .or_default()
                    .insert(path.to_owned(), Mark { fp, time, head });
            }
        }
        Self {
            marks,
            ..Self::default()
        }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        for (scope, files) in &self.marks {
            for (path, m) in files {
                let head = m.head.map(|h| h.to_string()).unwrap_or_default();
                out.push_str(&format!(
                    "{scope}\t{path}\t{:x}\t{}\t{head}\n",
                    m.fp, m.time
                ));
            }
        }
        out
    }

    fn save(&mut self) {
        self.generation += 1;
        storage::save("reviewed.txt", self.render());
    }

    pub fn get(&self, scope: &str, path: &str) -> Option<u64> {
        self.marks.get(scope)?.get(path).map(|m| m.fp)
    }

    /// The heads the files of `scope` were marked at, one per file marked.
    pub fn marked_heads(&self, scope: &str) -> Vec<Option<git2::Oid>> {
        self.marks
            .get(scope)
            .map(|m| m.values().map(|m| m.head).collect())
            .unwrap_or_default()
    }

    /// The head the newest mark of `scope` was made at, when it is not `now`: the push last
    /// viewed (X22).
    pub fn last_head(&self, scope: &str, now: Option<git2::Oid>) -> Option<git2::Oid> {
        self.marks
            .get(scope)?
            .values()
            .filter(|m| m.head.is_some() && m.head != now)
            .max_by_key(|m| m.time)?
            .head
    }

    /// When the file was marked, and the head the diff was at then.
    pub fn when(&self, scope: &str, path: &str) -> Option<(i64, Option<git2::Oid>)> {
        let m = self.marks.get(scope)?.get(path)?;
        (m.time > 0).then_some((m.time, m.head))
    }

    pub fn set(&mut self, scope: &str, path: &str, fp: u64, head: Option<git2::Oid>) {
        self.marks
            .entry(scope.to_owned())
            .or_default()
            .insert(path.to_owned(), Mark::now(fp, head));
        self.prune(scope);
        self.save();
    }

    pub fn clear(&mut self, scope: &str, path: &str) {
        if let Some(files) = self.marks.get_mut(scope) {
            files.remove(path);
            if files.is_empty() {
                self.marks.remove(scope);
            }
        }
        self.save();
    }

    /// The file does not grow without end: past 300 scopes, the one whose newest mark is oldest
    /// goes, never `scope`, the one just marked.
    /// The comparisons of `root` whose marks were kept by commit, before they were kept by name (#209):
    /// `root|range:<base>..<head>`, each with its two commits.
    pub fn old_ranges(&self, root: &str) -> Vec<(String, git2::Oid, git2::Oid)> {
        let prefix = format!("{root}|range:");
        (self.marks.keys())
            .filter_map(|key| {
                let (base, head) = key.strip_prefix(&prefix)?.split_once("..")?;
                let base = git2::Oid::from_str(base).ok()?;
                let head = git2::Oid::from_str(head).ok()?;
                Some((key.clone(), base, head))
            })
            .collect()
    }

    /// Whether anything is marked under `scope`.
    pub fn has_marks(&self, scope: &str) -> bool {
        self.marks.get(scope).is_some_and(|m| !m.is_empty())
    }

    /// Scope `to`, with nothing marked yet, given the marks of scopes `from`, oldest first: a later one's mark of a
    /// file over an earlier one's. The marks keep their fingerprints, so a file changed since turns `↻`. Whether
    /// any moved.
    pub fn carry(&mut self, from: &[String], to: &str) -> bool {
        if self.has_marks(to) {
            return false;
        }
        let mut carried: HashMap<String, Mark> = HashMap::new();
        for key in from {
            if let Some(files) = self.marks.get(key) {
                carried.extend(files.iter().map(|(path, m)| (path.clone(), *m)));
            }
        }
        if carried.is_empty() {
            return false;
        }
        self.marks.insert(to.to_owned(), carried);
        self.prune(to);
        self.save();
        true
    }

    fn prune(&mut self, scope: &str) {
        cap(&mut self.marks, 300, scope, |files| {
            files.values().map(|m| m.time).max().unwrap_or(0)
        });
    }
}

/// The file after `now` in `order`, going round, that is not `done`; none when it is the only one
/// left or there is none.
pub fn next_open(order: &[usize], now: usize, done: impl Fn(usize) -> bool) -> Option<usize> {
    let at = order.iter().position(|&ix| ix == now).unwrap_or(0);
    (1..=order.len())
        .map(|step| order[(at + step) % order.len()])
        .find(|&ix| !done(ix))
        .filter(|&ix| ix != now)
}

fn feed(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h ^= u64::from(*b);
        *h = h.wrapping_mul(0x100_0000_01b3);
    }
}

/// What a file's change is, for the purpose of "is it the change I read" (#182, the spec's patch-id): its kind and the
/// text of its added and removed lines, each with its whitespace squeezed, in order — no line numbers, nothing of the
/// file around them, so a rebase that leaves the file's own change alone keeps its mark. An image's sides by their
/// bytes. Hashed with FNV-1a, which does not change between builds.
pub fn fingerprint(file: &FileDiff) -> u64 {
    use artoo_core::git::LineKind;
    fn lines(text: Option<&str>) -> Vec<&str> {
        text.map(|t| t.lines().collect()).unwrap_or_default()
    }
    let (old, new) = (
        lines(file.old_text.as_deref()),
        lines(file.new_text.as_deref()),
    );
    let at = |side: &[&'_ str], n: Option<u32>| -> String {
        let line = n
            .and_then(|n| side.get((n as usize).checked_sub(1)?))
            .copied();
        line.unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    feed(&mut h, format!("{:?}", file.change).as_bytes());
    for line in file.hunks.iter().flat_map(|hunk| &hunk.lines) {
        let (sign, text) = match line.kind {
            LineKind::Added => (b'+', at(&new, line.new_line)),
            LineKind::Removed => (b'-', at(&old, line.old_line)),
            _ => continue,
        };
        feed(&mut h, &[sign]);
        feed(&mut h, text.as_bytes());
        feed(&mut h, b"\n");
    }
    for side in [&file.old_image, &file.new_image].into_iter().flatten() {
        feed(&mut h, &side.bytes);
    }
    h
}

/// The fingerprint marks were made with before #182 (the whole file, line numbers and all): a mark made then still
/// counts while its file is as it was.
pub fn legacy_fingerprint(file: &FileDiff) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    feed(
        &mut h,
        format!("{:?}{}{}", file.change, file.added, file.removed).as_bytes(),
    );
    for hunk in &file.hunks {
        for line in &hunk.lines {
            feed(
                &mut h,
                format!("{:?}{:?}{:?}", line.kind, line.old_line, line.new_line).as_bytes(),
            );
        }
    }
    feed(
        &mut h,
        file.new_text.as_deref().unwrap_or_default().as_bytes(),
    );
    feed(
        &mut h,
        file.old_text.as_deref().unwrap_or_default().as_bytes(),
    );
    h
}

/// The key the marks of a diff with `header` in the repository at `root` are kept under (see `review_scope`).
fn scope_key(root: &str, header: &Header) -> Option<String> {
    let key = match header {
        Header::Commit(c) => format!("commit:{}", c.id),
        Header::Compare {
            request: Some(iid), ..
        } => format!("mr:{iid}"),
        Header::Compare {
            base,
            head,
            since_merge_base,
            ..
        } => {
            let dots = if *since_merge_base { "..." } else { ".." };
            format!("name:{}{dots}{}", base.0, head.0)
        }
        Header::Versions { from, to, .. } => format!("ver:{}..{}", from.tip, to.tip),
        // The checked-out branch's whole work: its own comparison's ticks, by its names (#209).
        Header::WorkingTree {
            since: Some(since), ..
        } => format!("name:{}...{}", since.base.0, since.branch.0),
        Header::WorkingTree { only_unstaged, .. } => match only_unstaged {
            true => "worktree:unstaged".to_owned(),
            false => "worktree".to_owned(),
        },
        Header::Interdiff { .. } => return None,
    };
    Some(format!("{root}|{key}"))
}

/// Beside a file's box: an agent answered on it since it was viewed.
pub fn answered_chip() -> gpui::Div {
    use artoo_ui_kit::{icons, px, theme};
    use gpui::{ParentElement, Styled, div};
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(12.))
        .text_color(theme::agent())
        .child(icons::icon("bot").size(px(13.)).text_color(theme::agent()))
        .child("Answered")
}

/// A card's `☐ Viewed` (a branch's, #209) or `☐ Reviewed` box, `ticked` or not; `cap` shows its key, `V`.
pub fn viewed_box(
    id: impl Into<gpui::ElementId>,
    word: &'static str,
    ticked: bool,
    cap: bool,
) -> gpui::Stateful<gpui::Div> {
    use artoo_ui_kit::{px, theme};
    use gpui::{ParentElement, Styled, div, prelude::*};
    div()
        .id(id)
        .flex_none()
        .h(px(24.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .cursor_pointer()
        .hover(|s| s.text_color(theme::text()))
        .child(artoo_ui_kit::components::checkbox(ticked))
        .child(word)
        .when(cap, |d| {
            d.child(artoo_ui_kit::keys::caps("V", artoo_ui_kit::keys::On::Plain))
        })
}

impl Review {
    /// The name file `ix`'s mark is kept under: its path — but a file partly staged is listed twice (#22), two
    /// changes, and its staged one is kept under its row's key, or marking either unmarked the other.
    fn mark_key(&self, ix: usize) -> Option<String> {
        let diff = self.diff.as_ref()?;
        let path = diff.files.get(ix)?.path();
        let unstaged = diff.tags.unstaged;
        let twice = unstaged
            .is_some_and(|n| ix >= n && diff.files.iter().take(n).any(|f| f.path() == path));
        Some(match twice {
            true => crate::changes::row_key(unstaged, ix, path),
            false => path.to_owned(),
        })
    }

    /// `mark_key`, for the list's tooltips.
    pub(crate) fn marked_when(&self, ix: usize) -> Option<(i64, Option<git2::Oid>)> {
        let (scope, key) = (self.review_scope.as_deref()?, self.mark_key(ix)?);
        self.reviewed.borrow().when(scope, &key)
    }

    pub fn review_state(&self, ix: usize) -> Option<State> {
        let scope = self.review_scope.as_deref()?;
        let key = self.mark_key(ix)?;
        let same =
            |was: u64| self.fps.get(ix) == Some(&was) || self.legacy_fps.get(ix) == Some(&was);
        // An agent wrote on it after it was marked. A mark kept with no time says nothing of it.
        let answered = (self.diff.as_ref())
            .and_then(|d| self.answered.get(d.files.get(ix)?.path()))
            .zip(self.marked_when(ix))
            .is_some_and(|(said, (marked, _))| marked > 0 && *said > marked);
        if answered {
            return Some(State::Answered);
        }
        Some(match self.reviewed.borrow().get(scope, &key) {
            Some(was) if same(was) => State::Done,
            // Read in another reading of the same change (#182).
            _ if self.crossed.get(ix).copied().unwrap_or(false) => State::Done,
            Some(_) => State::Stale,
            None => State::Open,
        })
    }

    /// Which files of the open diff were read in another reading (#182): the same change marked anywhere; on a
    /// branch or request, what changed since a version read up to its head (`Since v2`), or every commit of it
    /// that touches the file marked.
    fn crossings(&self) -> Vec<bool> {
        let (Some(root), Some(diff)) = (self.root.as_ref(), self.diff.as_ref()) else {
            return Vec::new();
        };
        let root_key = root.display().to_string();
        let whole = match &diff.header {
            Header::Compare {
                head,
                start,
                commits,
                ..
            } => Some((head.1, *start, *commits)),
            _ => None,
        };
        // The branch's commits and what each touched, asked of git once and only when a commit was marked.
        let mut touched: Option<Vec<(git2::Oid, Vec<String>)>> = None;
        let mut commits_of = |path: &str| -> Option<Vec<git2::Oid>> {
            let (head, start, count) = whole?;
            let touched = touched.get_or_insert_with(|| {
                let Ok(repo) = artoo_core::git::Repo::open(root) else {
                    return Vec::new();
                };
                let ids: Vec<git2::Oid> = (repo.log(head, 0, count.max(1), Some(start)))
                    .map(|log| {
                        log.into_iter()
                            .map(|c| c.id)
                            .filter(|id| *id != start)
                            .collect()
                    })
                    .unwrap_or_default();
                repo.changed_paths(&ids)
            });
            let ids: Vec<git2::Oid> = (touched.iter())
                .filter(|(_, paths)| paths.iter().any(|p| p == path))
                .map(|(id, _)| *id)
                .collect();
            (!ids.is_empty()).then_some(ids)
        };
        (diff.files.iter().zip(&self.fps))
            .map(|(file, &fp)| {
                let path = file.path();
                self.reviewed.borrow().read_anywhere(&root_key, path, fp)
                    || whole.is_some_and(|(head, ..)| {
                        self.reviewed.borrow().read_since(&root_key, path, head)
                    })
                    || (whole.is_some() && self.reviewed.borrow().read_in_commits(&root_key, path))
                        && commits_of(path).is_some_and(|ids| {
                            ids.iter().all(|id| {
                                self.reviewed.borrow().read_in_commit(&root_key, path, *id)
                            })
                        })
            })
            .collect()
    }

    /// What a file's chip says when its change moved since it was marked (#182, Design A1): `↻ v2`, the version
    /// it was read at — the icon and the version, no word; `↻` alone where the version is not known.
    pub fn stale_chip(&self, ix: usize, host: &Rc<dyn Host>, cx: &App) -> String {
        let version = (self.marked_when(ix)).and_then(|(_, head)| host.version_of(head?, cx));
        match version {
            Some(n) => format!("↻ v{n}"),
            None => "↻".to_owned(),
        }
    }

    /// The steps file `ix` changed through while the diff is what changed since the version you viewed (Design round
    /// 87, D1): `v2 → v3` on its card, before the counts, each version a code chip; gone once it is reviewed again.
    pub fn since_step(&self, ix: usize) -> Option<gpui::Stateful<gpui::Div>> {
        use artoo_ui_kit::hover::Hover;
        use artoo_ui_kit::{icons, px, theme, tokens};
        use gpui::{FontWeight, ParentElement, Styled, div, prelude::*};
        let from = self.since.as_ref()?.version;
        let to = match &self.diff.as_ref()?.header {
            Header::Versions { to, .. } => to.number,
            _ => return None,
        };
        let version = |n: usize| {
            div()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(tokens::RADIUS_XS))
                .bg(theme::overlay(6))
                .font_family(theme::code_font())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(11.))
                .text_color(theme::body())
                .child(format!("v{n}"))
        };
        (self.review_state(ix) != Some(State::Done)).then(|| {
            div()
                .id(("since-step", ix))
                .mr(px(10.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(version(from))
                .child(
                    icons::icon("arrow-right")
                        .size(px(11.))
                        .text_color(theme::faint()),
                )
                .child(version(to))
                .tip(format!("Changed in v{to}, since you viewed v{from}"))
        })
    }

    /// `↻` beside file `ix`'s name where marks are a Viewed box and it changed since it was ticked (#209); on a
    /// request's card the since step says it instead (`since_step`).
    pub fn ticked_chip(&self, ix: usize) -> Option<gpui::Stateful<gpui::Div>> {
        use artoo_ui_kit::hover::Hover;
        use artoo_ui_kit::{px, theme};
        use gpui::{ParentElement, Styled, div, prelude::*};
        let changed = self.viewing() && self.review_state(ix) == Some(State::Stale);
        (self.since.is_none() && changed).then(|| {
            div()
                .id(("since-chip", ix))
                .flex_none()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(theme::accent_mark())
                .text_size(px(11.))
                .text_color(theme::accent_text())
                .child("↻")
                .tip("Changed since you ticked it")
        })
    }

    /// How many of each commit `ids`' files you viewed, of how many (#209): a file ticked in the commit's own diff,
    /// or the same change ticked anywhere — in the working tree before it was committed, on its branch. None for a
    /// commit not read yet; asking starts reading the first forty, in the background.
    pub fn commit_viewed(
        &mut self,
        ids: &[git2::Oid],
        cx: &mut gpui::Context<Self>,
    ) -> Vec<Option<(usize, usize)>> {
        let Some(root) = self.root.clone() else {
            return vec![None; ids.len()];
        };
        let missing: Vec<git2::Oid> = (ids.iter())
            .filter(|id| !self.commit_fps.contains_key(id))
            .take(40)
            .copied()
            .collect();
        if !missing.is_empty() && self.commit_fps_reading.is_none() {
            let settings = artoo_core::git::DiffSettings {
                ignore_whitespace: self.options.ignore_whitespace,
            };
            let at = root.clone();
            self.commit_fps_reading = Some(cx.spawn(async move |this, cx| {
                let read = cx
                    .background_executor()
                    .spawn(async move {
                        let Ok(repo) = artoo_core::git::Repo::open(&at) else {
                            return Vec::new();
                        };
                        (missing.into_iter())
                            .map(|id| {
                                let files = repo.commit_diff(id, settings).unwrap_or_default();
                                let fps = (files.iter())
                                    .map(|f| (f.path().to_owned(), fingerprint(f)))
                                    .collect();
                                (id, fps)
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                this.update(cx, |rv, cx| {
                    rv.commit_fps.extend(read);
                    rv.commit_fps_reading = None;
                    cx.emit(crate::review::ReviewEvent::Changed);
                    cx.notify();
                })
                .ok();
            }));
        }
        // Counted again only when a mark moved or more commits were read: a row asks on every frame.
        let at = (self.reviewed.borrow().generation, self.commit_fps.len());
        if self.viewed_counts.0 != at {
            let store = self.reviewed.borrow();
            let read = store.read_files(&root.display().to_string());
            let counts = (self.commit_fps.iter())
                .map(|(id, fps)| {
                    let done = (fps.iter())
                        .filter(|(path, fp)| read.contains(&(path.as_str(), *fp)))
                        .count();
                    (*id, (done, fps.len()))
                })
                .collect();
            self.viewed_counts = (at, counts);
        }
        (ids.iter())
            .map(|id| self.viewed_counts.1.get(id).copied())
            .collect()
    }

    /// How many files are marked read, of how many.
    pub fn review_progress(&self) -> Option<(usize, usize)> {
        self.review_scope.as_ref()?;
        let total = self.diff.as_ref()?.files.len();
        let done = (0..total)
            .filter(|&ix| self.review_state(ix) == Some(State::Done))
            .count();
        Some((done, total))
    }

    /// Every file of the open diff is reviewed.
    pub fn all_reviewed(&self) -> bool {
        self.review_progress()
            .is_some_and(|(done, total)| total > 0 && done == total)
    }

    /// The files under folder `path` of the tree.
    pub fn files_under(&self, path: &str) -> Vec<usize> {
        let prefix = format!("{path}/");
        self.diff
            .as_ref()
            .map(|d| {
                d.files
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.path().starts_with(&prefix))
                    .map(|(ix, _)| ix)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The key the marks of the open diff are kept under. A branch's pages keep them too: your own work is reviewed
    /// there before it goes out (the developer, 2026-10-23; #74 had none). A comparison and the working tree keep
    /// them by name, not by commit (#209): a file ticked stays ticked while commits leave its change alone, and turns
    /// `↻` when one changes it.
    fn review_scope(&self) -> Option<String> {
        let root = self.root.as_ref()?.display().to_string();
        scope_key(&root, &self.diff.as_ref()?.header)
    }

    /// Whether the open diff's marks are a Viewed box (#209): Branches' diffs — a commit, a branch, a comparison, the
    /// working tree; a merge request's whole diff and its versions keep Mark reviewed.
    pub fn viewing(&self) -> bool {
        !matches!(
            self.diff.as_ref().map(|d| &d.header),
            None | Some(
                Header::Compare {
                    request: Some(_),
                    ..
                } | Header::Versions { .. }
                    | Header::Interdiff { .. }
            )
        )
    }

    /// Records whether the head of the open diff is fully reviewed; the card offering what is next
    /// comes up the moment it becomes so.
    fn sync_complete(&mut self) {
        let (Some(root), Some(head)) = (self.root.clone(), self.viewed_rev()) else {
            return;
        };
        let root = root.display().to_string();
        let done = self.all_reviewed();
        // Only a whole branch or request (a compare) makes its head count as reviewed; one commit read is not its
        // branch read, nor what changed since a version (#182: its marks reach the whole diff through `read_at`).
        let whole = matches!(
            self.diff.as_ref().map(|d| &d.header),
            Some(Header::Compare { .. })
        );
        if done && !(whole && self.reviewed.borrow().head_done(&root, head)) {
            self.done_card = true;
        }
        if !done {
            self.done_card = false;
        }
        self.record_head();
    }

    /// The head of the open branch or request kept as its marks stand: reviewed or not, and how far.
    fn record_head(&mut self) {
        let (Some(root), Some(head)) = (self.root.clone(), self.viewed_rev()) else {
            return;
        };
        let root = root.display().to_string();
        let done = self.all_reviewed();
        if matches!(
            self.diff.as_ref().map(|d| &d.header),
            Some(Header::Compare { .. })
        ) {
            self.reviewed.borrow_mut().set_head(&root, head, done);
            if let Some((reviewed, total)) = self.review_progress() {
                let open: Vec<String> = (0..total)
                    .filter(|&ix| self.review_state(ix) != Some(State::Done))
                    .filter_map(|ix| Some(self.diff.as_ref()?.files.get(ix)?.path().to_owned()))
                    .collect();
                self.reviewed.borrow_mut().set_progress(
                    &root,
                    head,
                    reviewed as u32,
                    total as u32,
                    open,
                );
            }
        }
    }

    /// How far the review of the branch or request ending at `head` got, when it started and is
    /// not done: (files reviewed, files).
    pub fn head_part(&self, head: git2::Oid) -> Option<(u32, u32)> {
        let root = self.root.as_ref()?.display().to_string();
        if self.reviewed.borrow().head_done(&root, head) {
            return None;
        }
        self.reviewed
            .borrow()
            .head_progress(&root, head)
            .filter(|&(done, total)| done > 0 && done < total)
    }

    /// How far your review of request `iid` got, against `head`, its head now (#72).
    pub fn request_seen(&self, iid: u64, head: Option<git2::Oid>) -> Seen {
        let Some(root) = self.root.as_ref().map(|r| r.display().to_string()) else {
            return Seen::Never;
        };
        if head.is_some_and(|h| self.reviewed.borrow().head_done(&root, h)) {
            return Seen::Done;
        }
        let heads = self
            .reviewed
            .borrow()
            .marked_heads(&format!("{root}|mr:{iid}"));
        if heads.is_empty() {
            Seen::Never
        } else if head.is_some() && heads.iter().all(|h| *h == head) {
            Seen::Started
        } else {
            Seen::Earlier
        }
    }

    /// The head of request `iid` you last reviewed at, when it was pushed since (`Seen::Earlier`).
    pub fn reviewed_head(&self, iid: u64, head: Option<git2::Oid>) -> Option<git2::Oid> {
        let root = self.root.as_ref()?.display().to_string();
        self.reviewed
            .borrow()
            .last_head(&format!("{root}|mr:{iid}"), head)
    }

    /// Whether the whole diff of a branch or request ending at `head` was reviewed.
    pub fn head_reviewed(&self, head: git2::Oid) -> bool {
        self.root.as_ref().is_some_and(|r| {
            self.reviewed
                .borrow()
                .head_done(&r.display().to_string(), head)
        })
    }

    /// A branch's ticks made while comparisons were kept by commit (before #209), carried to its name once: those of
    /// every old comparison of the same branch — its head one of this head's commits, its base one of this base's —,
    /// oldest first.
    fn carry_old_marks(&mut self) {
        let (Some(scope), Some(root)) = (self.review_scope.clone(), self.root.clone()) else {
            return;
        };
        let (base, head) = match self.diff.as_ref().map(|d| &d.header) {
            Some(Header::Compare {
                base,
                head,
                request: None,
                ..
            }) => (base.1, head.1),
            Some(Header::WorkingTree {
                since: Some(since), ..
            }) => (since.base.1, since.branch.1),
            _ => return,
        };
        if self.reviewed.borrow().has_marks(&scope) {
            return;
        }
        let old = self
            .reviewed
            .borrow()
            .old_ranges(&root.display().to_string());
        if old.is_empty() {
            return;
        }
        let Ok(repo) = artoo_core::git::Repo::open(&root) else {
            return;
        };
        let mut from: Vec<(i64, String)> = (old.into_iter())
            .filter(|(_, b, h)| repo.contains(head, *h) && repo.contains(base, *b))
            .map(|(key, _, h)| (repo.commit(h).map_or(0, |c| c.time), key))
            .collect();
        from.sort();
        let from: Vec<String> = from.into_iter().map(|(_, key)| key).collect();
        self.reviewed.borrow_mut().carry(&from, &scope);
    }

    /// Called when a diff arrives: its scope and the fingerprint of each file.
    pub fn index(&mut self) {
        self.review_scope = self.review_scope();
        self.carry_old_marks();
        (self.fps, self.legacy_fps) = match (&self.review_scope, &self.diff) {
            (Some(_), Some(d)) => (
                d.files.iter().map(fingerprint).collect(),
                d.files.iter().map(legacy_fingerprint).collect(),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        self.crossed = self.crossings();
        self.done_card = false;
        // Its line is not on screen any more.
        self.blame_tip = None;
        self.record_read();
        // Another diff, another range on the toolbar's left: measured anew (#187).
        self.tools.left.set(0.);
    }

    /// A request that comes already read — pushed since, its files' changes the ones marked, or marked in another
    /// reading — is recorded as it stands, as a mark would record it: without this its new head stayed unreviewed,
    /// so ⌥↓ came back to it and its marks in a since view reached nothing. No done card: nothing was just marked.
    fn record_read(&mut self) {
        let request = matches!(
            self.diff.as_ref().map(|d| &d.header),
            Some(Header::Compare {
                request: Some(_),
                ..
            })
        );
        let some = self.review_progress().is_some_and(|(done, _)| done > 0);
        // A head recorded reviewed is not taken back by a diff that came, only by an unmark.
        let kept = self.viewed_rev().is_some_and(|h| self.head_reviewed(h)) && !self.all_reviewed();
        if request && some && !kept {
            self.record_head();
        }
    }

    pub fn any_viewed(&self, of: &ReviewOf, head: Option<git2::Oid>) -> bool {
        let Some(root) = self.root.as_ref().map(|r| r.display().to_string()) else {
            return false;
        };
        let store = self.reviewed.borrow();
        !store.scopes_of(&root, of).is_empty()
            || head.is_some_and(|h| {
                store.head_done(&root, h) || store.head_progress(&root, h).is_some()
            })
    }

    /// Every file of `of` no longer viewed: of the diff open too, when it is that one's.
    pub fn unview(&mut self, of: &ReviewOf, head: Option<git2::Oid>) {
        let Some(root) = self.root.as_ref().map(|r| r.display().to_string()) else {
            return;
        };
        let open = match (self.diff.as_ref().map(|d| &d.header), of) {
            (Some(Header::Compare { request, .. }), ReviewOf::Request(iid)) => {
                *request == Some(*iid)
            }
            (
                Some(Header::Compare {
                    request: None,
                    head,
                    ..
                }),
                ReviewOf::Branch(names),
            ) => names.contains(&head.0),
            _ => false,
        };
        if open {
            let all: Vec<usize> = (0..self.fps.len()).collect();
            self.set_reviewed_many(&all, false);
        }
        self.reviewed.borrow_mut().forget(&root, of, head);
    }

    /// Marks file `ix` read (`done`) or unmarks it; false when the diff keeps no marks.
    pub fn set_reviewed(&mut self, ix: usize, done: bool) -> bool {
        let (Some(scope), Some(fp)) = (self.review_scope.clone(), self.fps.get(ix).copied()) else {
            return false;
        };
        let Some(path) = self
            .diff
            .as_ref()
            .and_then(|d| d.files.get(ix))
            .map(|f| f.path().to_owned())
        else {
            return false;
        };
        let Some(key) = self.mark_key(ix) else {
            return false;
        };
        if done {
            let head = self.viewed_rev();
            self.reviewed.borrow_mut().set(&scope, &key, fp, head);
            self.read_through(&[path]);
        } else {
            self.reviewed.borrow_mut().clear(&scope, &key);
            // A file read in another reading stays ticked by that crossing until it is unmarked there too (#232).
            if let Some(root) = self.root.as_ref().map(|r| r.display().to_string()) {
                self.reviewed
                    .borrow_mut()
                    .unread_elsewhere(&root, &path, fp, &scope);
            }
            if let Some(c) = self.crossed.get_mut(ix) {
                *c = false;
            }
        }
        self.review_changed(&[ix]);
        self.sync_complete();
        true
    }

    /// Files `paths` marked in a since view (`Since v2`): read in the whole diff up to the same head too, its
    /// count moving without it open (#182).
    fn read_through(&mut self, paths: &[String]) {
        let (Some(root), Some(Header::Versions { to, .. })) = (
            self.root.as_ref().map(|r| r.display().to_string()),
            self.diff.as_ref().map(|d| &d.header),
        ) else {
            return;
        };
        let head = to.tip;
        for path in paths {
            self.reviewed.borrow_mut().read_at(&root, head, path);
        }
    }

    /// Marks or unmarks files `ixs` at once; false when the diff keeps no marks.
    pub fn set_reviewed_many(&mut self, ixs: &[usize], done: bool) -> bool {
        let Some(scope) = self.review_scope.clone() else {
            return false;
        };
        let files: Vec<(String, u64)> = ixs
            .iter()
            .filter_map(|&ix| Some((self.mark_key(ix)?, *self.fps.get(ix)?)))
            .collect();
        let head = self.viewed_rev();
        self.reviewed
            .borrow_mut()
            .set_many(&scope, &files, done, head);
        if !done {
            if let Some(root) = self.root.as_ref().map(|r| r.display().to_string()) {
                for (path, fp) in &files {
                    self.reviewed
                        .borrow_mut()
                        .unread_elsewhere(&root, path, *fp, &scope);
                }
            }
            for &ix in ixs {
                if let Some(c) = self.crossed.get_mut(ix) {
                    *c = false;
                }
            }
        }
        if done {
            let paths: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
            self.read_through(&paths);
        }
        self.review_changed(ixs);
        self.sync_complete();
        true
    }

    /// The next file, in the tree's order, that is not marked read: its collapsed folders open, and a
    /// generated file folded opens too, as its "Show it anyway" (#144, #167).
    pub fn next_unreviewed(&mut self) -> Option<usize> {
        let order = self.file_order_all();
        // One an agent answered on first: what you asked about is ready.
        let ix = next_open(&order, self.file, |ix| {
            self.review_state(ix) != Some(State::Answered)
        })
        .or_else(|| {
            next_open(&order, self.file, |ix| {
                self.review_state(ix) == Some(State::Done)
            })
        })?;
        self.open_folders_of(ix);
        if let Some(path) = self
            .diff
            .as_ref()
            .and_then(|d| d.files.get(ix))
            .filter(|f| self.generated_folded(f))
            .map(|f| f.path().to_owned())
        {
            self.unfolded.insert(path);
            self.sync_stack();
        }
        Some(ix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_core::git::{ChangeKind, DiffLine, Hunk, LineKind};

    /// `path` whose line `at` (1-based) changes from `was` to `is` among `around`'s other lines.
    fn changed(path: &str, around: &[&str], at: usize, was: &str, is: &str) -> FileDiff {
        let side = |line: &str| {
            let mut lines: Vec<&str> = around.to_vec();
            lines.insert(at - 1, line);
            lines.join("\n")
        };
        let line = |kind, old: Option<usize>, new: Option<usize>| DiffLine {
            kind,
            old_line: old.map(|n| n as u32),
            new_line: new.map(|n| n as u32),
        };
        FileDiff {
            old_path: Some(path.to_owned()),
            new_path: Some(path.to_owned()),
            change: ChangeKind::Modified,
            added: 1,
            removed: 1,
            hunks: vec![Hunk {
                lines: vec![
                    line(LineKind::Removed, Some(at), None),
                    line(LineKind::Added, None, Some(at)),
                ],
            }],
            old_text: Some(side(was).into()),
            new_text: Some(side(is).into()),
            note: None,
            old_image: None,
            new_image: None,
            pictures: Vec::new(),
        }
    }

    /// A review of the repository at `root` showing `files` under `header`.
    fn reviewing(
        root: &str,
        header: Header,
        files: Vec<FileDiff>,
        unstaged: Option<usize>,
    ) -> Review {
        let mut rv = Review::new(artoo_core::storage::Settings::default());
        rv.root = Some(root.into());
        rv.loaded(
            crate::diff::Diff {
                header,
                files: std::sync::Arc::new(files),
                pairs: Vec::new(),
                tags: artoo_review_api::diff::FileTags {
                    words: Vec::new(),
                    unstaged,
                },
            },
            None,
        );
        rv
    }

    /// Request `iid` compared up to a head made of the byte `head`.
    fn request(iid: u64, head: u8) -> Header {
        let at = |n: u8| git2::Oid::from_bytes(&[n; 20]).unwrap();
        Header::Compare {
            base: ("main".into(), at(1)),
            head: ("feature".into(), at(head)),
            since_merge_base: true,
            start: at(1),
            commits: 1,
            request: Some(iid),
            stale: None,
        }
    }

    #[test]
    fn a_file_marked_in_one_tab_stays_marked_when_another_tab_marks() {
        let file = |path| changed(path, &["fn a() {}"], 1, "1", "2");
        let mut first = reviewing("/tabs/one", request(1, 2), vec![file("a.rs")], None);
        let mut second = reviewing("/tabs/two", request(2, 3), vec![file("b.rs")], None);
        assert!(first.set_reviewed(0, true));
        assert!(second.set_reviewed(0, true));
        // What is written to disk holds both.
        let written = second.reviewed.borrow().render();
        assert!(written.contains("/tabs/one|mr:1\ta.rs"), "{written}");
        assert!(written.contains("/tabs/two|mr:2\tb.rs"), "{written}");
    }

    #[test]
    fn both_changes_of_a_partly_staged_file_keep_their_marks() {
        let staged = changed("a.rs", &["fn a() {}"], 1, "1", "2");
        let not = changed("a.rs", &["fn a() {}"], 1, "2", "3");
        let header = Header::WorkingTree {
            only_unstaged: false,
            since: None,
        };
        let mut rv = reviewing("/partly/staged", header, vec![not, staged], Some(1));
        assert!(rv.set_reviewed(0, true));
        assert!(rv.set_reviewed(1, true));
        assert_eq!(rv.review_state(0), Some(State::Done));
        assert_eq!(rv.review_state(1), Some(State::Done));
        assert!(rv.set_reviewed(0, false));
        assert_eq!(rv.review_state(0), Some(State::Open));
        assert_eq!(rv.review_state(1), Some(State::Done));
    }

    #[test]
    fn a_viewed_file_an_agent_answered_on_is_the_next_to_look_at() {
        let files = ["a.rs", "b.rs", "c.rs"].map(|p| changed(p, &["fn a() {}"], 1, "1", "2"));
        let mut rv = reviewing("/answered", request(7, 2), files.to_vec(), None);
        assert!(rv.set_reviewed(0, true));
        assert!(rv.set_reviewed(2, true));
        let now = rv.marked_when(2).unwrap().0;
        // Said before it was viewed: known already. On one never viewed: open as it was.
        rv.answered = [("a.rs", now - 5), ("b.rs", now + 5), ("c.rs", now + 5)]
            .map(|(p, at)| (p.to_owned(), at))
            .into();
        assert_eq!(rv.review_state(0), Some(State::Done));
        assert_eq!(rv.review_state(1), Some(State::Open));
        assert_eq!(rv.review_state(2), Some(State::Answered));
        // Before the open one between them.
        assert_eq!(rv.next_unreviewed(), Some(2));
    }

    #[test]
    fn a_push_that_leaves_every_change_as_read_leaves_the_request_reviewed() {
        let files = || vec![changed("a.rs", &["fn a() {}"], 1, "1", "2")];
        let at = |n: u8| Some(git2::Oid::from_bytes(&[n; 20]).unwrap());
        let mut rv = reviewing("/pushed/same", request(7, 2), files(), None);
        assert!(rv.set_reviewed(0, true));
        assert_eq!(rv.request_seen(7, at(2)), Seen::Done);
        assert_eq!(rv.request_seen(7, at(3)), Seen::Earlier);
        // A rebase: a new head, the same change.
        let rv = reviewing("/pushed/same", request(7, 3), files(), None);
        assert_eq!(rv.request_seen(7, at(3)), Seen::Done);
        assert!(!rv.done_card);
    }

    #[test]
    fn unviewing_a_file_takes_its_crossings_with_it() {
        let mut store = Store::default();
        let (here, other) = ("/r|name:a...b", "/r|commit:abc");
        store.set(here, "a.rs", 7, None);
        store.set(other, "a.rs", 7, None);
        store.set("/r|worktree", "a.rs", 9, None);
        assert!(store.read_anywhere("/r", "a.rs", 7));
        store.clear(here, "a.rs");
        // Cleared here, it still reads as viewed through the other scope: the bug.
        assert!(store.read_anywhere("/r", "a.rs", 7));
        store.unread_elsewhere("/r", "a.rs", 7, here);
        assert!(!store.read_anywhere("/r", "a.rs", 7));
        assert!(!store.read_in_commits("/r", "a.rs"));
        // Another change of the file (other fingerprint) is another reading, left alone.
        assert_eq!(store.get("/r|worktree", "a.rs"), Some(9));
    }

    #[test]
    fn a_rebase_that_keeps_a_files_change_keeps_its_fingerprint() {
        let read = changed(
            "a.rs",
            &["fn a() {}", "fn b() {}"],
            2,
            "let x = 1;",
            "let x = 2;",
        );
        // main grew the file above the change, elsewhere: the lines move, the change is the same.
        let rebased = changed(
            "a.rs",
            &["// new header", "use std::fmt;", "fn a() {}", "fn b() {}"],
            4,
            "let x = 1;",
            "let  x = 2;",
        );
        assert_eq!(fingerprint(&read), fingerprint(&rebased));
        assert_ne!(legacy_fingerprint(&read), legacy_fingerprint(&rebased));
        // A push that changes the hunk itself.
        let pushed = changed(
            "a.rs",
            &["fn a() {}", "fn b() {}"],
            2,
            "let x = 1;",
            "let x = 3;",
        );
        assert_ne!(fingerprint(&read), fingerprint(&pushed));
    }

    #[test]
    fn a_mark_is_found_in_any_reading_of_the_same_change() {
        let mut store = Store::default();
        let (v2, v3, commit) = (
            git2::Oid::from_bytes(&[2; 20]).unwrap(),
            git2::Oid::from_bytes(&[3; 20]).unwrap(),
            git2::Oid::from_bytes(&[9; 20]).unwrap(),
        );
        // In a comparison: the same change's fingerprint, read anywhere in the repository.
        store.set("/r|range:a..b", "a.rs", 42, Some(v3));
        assert!(store.read_anywhere("/r", "a.rs", 42));
        assert!(!store.read_anywhere("/r", "a.rs", 43));
        assert!(!store.read_anywhere("/other", "a.rs", 42));
        // In Since v2, up to v3.
        store.set(&format!("/r|ver:{v2}..{v3}"), "b.rs", 7, Some(v3));
        assert!(store.read_since("/r", "b.rs", v3));
        assert!(!store.read_since("/r", "b.rs", v2));
        assert!(!store.read_since("/r", "a.rs", v3));
        // In a commit.
        assert!(!store.read_in_commits("/r", "c.rs"));
        store.set(&format!("/r|commit:{commit}"), "c.rs", 1, Some(commit));
        assert!(store.read_in_commits("/r", "c.rs"));
        assert!(store.read_in_commit("/r", "c.rs", commit));
        assert!(!store.read_in_commit("/r", "c.rs", v2));
    }

    #[test]
    fn ticks_kept_by_commit_are_carried_to_the_branchs_name_once() {
        let at = |n: u8| git2::Oid::from_bytes(&[n; 20]).unwrap();
        let mut store = Store::default();
        let (older, newer) = (
            format!("/r|range:{}..{}", at(1), at(2)),
            format!("/r|range:{}..{}", at(1), at(3)),
        );
        store.set(&older, "a.rs", 1, Some(at(2)));
        store.set(&older, "b.rs", 2, Some(at(2)));
        store.set(&newer, "a.rs", 11, Some(at(3)));
        store.set("/r|commit:x", "c.rs", 3, None);
        let mut old = store.old_ranges("/r");
        old.sort();
        let mut want = vec![(older.clone(), at(1), at(2)), (newer.clone(), at(1), at(3))];
        want.sort();
        assert_eq!(old, want);
        assert!(store.old_ranges("/other").is_empty());
        // Oldest first: the newer comparison's mark of a file over the older's.
        let to = "/r|name:main...feature";
        assert!(store.carry(&[older, newer], to));
        let carried: HashMap<_, _> = store.marks[to]
            .iter()
            .map(|(p, m)| (p.as_str(), m.fp))
            .collect();
        assert_eq!(carried, HashMap::from([("a.rs", 11), ("b.rs", 2)]));
        // Once: a scope with marks takes none.
        assert!(!store.carry(&["/r|commit:x".to_owned()], to));
        assert!(!store.carry(&[], "/r|name:main...empty"));
    }

    #[test]
    fn a_branch_keeps_its_ticks_by_name_while_commits_arrive() {
        let at = |n: u8| git2::Oid::from_bytes(&[n; 20]).unwrap();
        let branch = |tip| Header::Compare {
            base: ("main".to_owned(), at(1)),
            head: ("feature/x".to_owned(), tip),
            since_merge_base: true,
            start: at(1),
            commits: 1,
            request: None,
            stale: None,
        };
        let (before, after) = (
            scope_key("/r", &branch(at(2))).unwrap(),
            scope_key("/r", &branch(at(3))).unwrap(),
        );
        assert_eq!(before, after);
        // Its Working tree page, checked out: the same ticks (#209).
        let since = artoo_review_api::diff::Since {
            base: ("main".to_owned(), at(1)),
            branch: ("feature/x".to_owned(), at(4)),
        };
        let work = Header::WorkingTree {
            only_unstaged: false,
            since: Some(since),
        };
        assert_eq!(scope_key("/r", &work), Some(before.clone()));
        let around = ["fun a() {", "}"];
        let ticked = changed("a.rs", &around, 2, "  old()", "  new()");
        let changed_again = changed("a.rs", &around, 2, "  old()", "  newer()");
        let mut store = Store::default();
        store.set(&before, "a.rs", fingerprint(&ticked), Some(at(2)));
        // A commit that leaves the file alone: the same change, still ticked.
        assert_eq!(store.get(&after, "a.rs"), Some(fingerprint(&ticked)));
        // One that changes it: ticked, another change now — `↻`.
        let was = store.get(&after, "a.rs");
        assert!(was.is_some() && was != Some(fingerprint(&changed_again)));
        // The working tree keeps its own, by halves.
        assert_eq!(
            scope_key(
                "/r",
                &Header::WorkingTree {
                    only_unstaged: false,
                    since: None,
                }
            )
            .as_deref(),
            Some("/r|worktree")
        );
        assert_ne!(
            scope_key(
                "/r",
                &Header::WorkingTree {
                    only_unstaged: true,
                    since: None,
                }
            ),
            scope_key(
                "/r",
                &Header::WorkingTree {
                    only_unstaged: false,
                    since: None,
                }
            )
        );
    }

    #[test]
    fn a_file_read_since_a_version_moves_the_whole_count_and_the_last_one_finishes_it() {
        let mut store = Store::default();
        let head = git2::Oid::from_bytes(&[3; 20]).unwrap();
        let open = vec!["a.rs".to_owned(), "b.rs".to_owned()];
        store.set_progress("/r", head, 6, 8, open);
        // Read in the request already: nothing moves.
        assert!(!store.read_at("/r", head, "c.rs"));
        assert_eq!(store.head_progress("/r", head), Some((6, 8)));
        assert!(store.read_at("/r", head, "a.rs"));
        assert_eq!(store.head_progress("/r", head), Some((7, 8)));
        assert!(!store.head_done("/r", head));
        assert!(store.read_at("/r", head, "b.rs"));
        assert_eq!(store.head_progress("/r", head), Some((8, 8)));
        assert!(store.head_done("/r", head));
        // Another head: its own count, untouched.
        let other = git2::Oid::from_bytes(&[4; 20]).unwrap();
        assert!(!store.read_at("/r", other, "a.rs"));
    }

    #[test]
    fn marks_survive_a_round_trip() {
        let mut store = Store::default();
        let head = git2::Oid::from_bytes(&[7; 20]).unwrap();
        store.marks.insert(
            "/r|mr:412".into(),
            HashMap::from([(
                "src/a.rs".to_owned(),
                Mark {
                    fp: 0xdead_beef_u64,
                    time: 1_792_149_840,
                    head: Some(head),
                },
            )]),
        );
        let again = Store::parse(&store.render());
        assert_eq!(again.get("/r|mr:412", "src/a.rs"), Some(0xdead_beef));
        assert_eq!(
            again.when("/r|mr:412", "src/a.rs"),
            Some((1_792_149_840, Some(head)))
        );
        assert_eq!(again.get("/r|mr:413", "src/a.rs"), None);
        // A line from before marks had a time still reads.
        let old = Store::parse("/r|mr:412\tsrc/a.rs\tdeadbeef\n");
        assert_eq!(old.get("/r|mr:412", "src/a.rs"), Some(0xdead_beef));
        assert_eq!(old.when("/r|mr:412", "src/a.rs"), None);
    }

    #[test]
    fn a_folder_is_marked_and_unmarked_at_once() {
        let mut store = Store::default();
        let files = [("ui/a.rs".to_owned(), 1), ("ui/b.rs".to_owned(), 2)];
        store.set_many("s", &files, true, None);
        assert_eq!(
            (store.get("s", "ui/a.rs"), store.get("s", "ui/b.rs")),
            (Some(1), Some(2))
        );
        store.set_many("s", &files[..1], false, None);
        assert_eq!(
            (store.get("s", "ui/a.rs"), store.get("s", "ui/b.rs")),
            (None, Some(2))
        );
    }

    #[test]
    fn a_reviewed_head_stops_counting_when_the_branch_moves() {
        let mut store = Store::default();
        let (old, new) = (
            git2::Oid::from_bytes(&[1; 20]).unwrap(),
            git2::Oid::from_bytes(&[2; 20]).unwrap(),
        );
        store.set_head("/r", old, true);
        assert!(store.head_done("/r", old));
        assert!(!store.head_done("/r", new));
        assert!(!store.head_done("/other", old));
        store.set_head("/r", old, false);
        assert!(!store.head_done("/r", old));
    }

    #[test]
    fn past_the_limit_the_oldest_goes_and_the_new_one_stays() {
        let mut store = Store::default();
        let mark = |time| Mark {
            fp: 1,
            time,
            head: None,
        };
        for i in 0..300 {
            store.marks.insert(
                format!("/r|mr:{i}"),
                HashMap::from([("a".to_owned(), mark(1_000 + i))]),
            );
        }
        // A scope is as old as its newest mark: mr:0's second file makes it the newest of them.
        store
            .marks
            .get_mut("/r|mr:0")
            .unwrap()
            .insert("b".into(), mark(2_000));
        store.set("/r|mr:300", "a", 1, None);
        assert!(store.marks.contains_key("/r|mr:0") && !store.marks.contains_key("/r|mr:1"));
        for i in 301..600 {
            let scope = format!("/r|mr:{i}");
            store.set(&scope, "a", 1, None);
            assert_eq!(store.get(&scope, "a"), Some(1), "{scope} lost its mark");
            assert_eq!(store.marks.len(), 300);
        }
        assert!(
            store
                .marks
                .keys()
                .all(|s| s["/r|mr:".len()..].parse::<u32>().unwrap() >= 300)
        );

        let head =
            |i: u32| git2::Oid::from_bytes(&[&[0; 16][..], &i.to_be_bytes()].concat()).unwrap();
        for i in 0..600 {
            store.set_head("/r", head(i), true);
            store.set_progress("/r", head(i), 1, 2, Vec::new());
            assert!(store.head_done("/r", head(i)));
            assert_eq!(store.head_progress("/r", head(i)), Some((1, 2)));
        }
        assert_eq!((store.heads.len(), store.progress.len()), (500, 500));
        assert!(!store.head_done("/r", head(99)) && store.head_done("/r", head(100)));
        assert_eq!(store.head_progress("/r", head(99)), None);
    }

    #[test]
    fn v_walks_every_file_and_goes_round() {
        // Tree order with every folder open: A/a.kt, B/b.kt, C/d.kt, c.kt, e.kt (#167).
        let order = [0, 1, 3, 2, 4];
        let done = |set: &'static [usize]| move |ix| set.contains(&ix);
        // From c.kt: e.kt; from e.kt round to a.kt; b.kt, reviewed, is passed.
        assert_eq!(next_open(&order, 2, done(&[])), Some(4));
        assert_eq!(next_open(&order, 4, done(&[0])), Some(1));
        assert_eq!(next_open(&order, 4, done(&[0, 1])), Some(3));
        // Everything else reviewed: nowhere to go.
        assert_eq!(next_open(&order, 2, done(&[0, 1, 3, 4])), None);
        assert_eq!(next_open(&[], 0, done(&[])), None);
    }

    #[test]
    fn junk_lines_are_skipped() {
        let store = Store::parse("nonsense\nscope\tpath\tzz\nscope\tp\t1f\n");
        assert_eq!(store.get("scope", "p"), Some(0x1f));
        assert_eq!(store.get("scope", "path"), None);
    }

    #[test]
    fn unviewing_a_request_or_a_branch_takes_every_mark_of_it_and_no_other() {
        let mut store = Store::default();
        let head = git2::Oid::from_bytes(&[7; 20]).unwrap();
        store.set("/r|mr:4", "a.rs", 1, Some(head));
        store.set("/r|mr:41", "b.rs", 2, None);
        store.set("/r|name:main...feature", "c.rs", 3, None);
        store.set("/r|name:dev...feature", "c.rs", 3, None);
        store.set("/r|name:main...feature-2", "d.rs", 4, None);
        store.set("/other|mr:4", "a.rs", 1, None);
        store.set("/r|commit:abc", "a.rs", 1, None);
        store.set_head("/r", head, true);

        store.forget("/r", &ReviewOf::Request(4), Some(head));
        assert_eq!(store.get("/r|mr:4", "a.rs"), None);
        assert!(!store.head_done("/r", head));
        // Read in its commit too, it would have stayed viewed by that.
        assert_eq!(store.get("/r|commit:abc", "a.rs"), None);
        assert_eq!(store.get("/r|mr:41", "b.rs"), Some(2));
        assert_eq!(store.get("/other|mr:4", "a.rs"), Some(1));

        store.forget("/r", &ReviewOf::Branch(vec!["feature".into()]), None);
        assert_eq!(store.get("/r|name:main...feature", "c.rs"), None);
        assert_eq!(store.get("/r|name:dev...feature", "c.rs"), None);
        assert_eq!(store.get("/r|name:main...feature-2", "d.rs"), Some(4));
    }
}
