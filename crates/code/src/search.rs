//! Code's scope of search everywhere (⌘P, `@` in All; `artoo_shell_api::search`): the files of the diff on screen,
//! ranked by their names, then — once something is typed — the project's, read as ⌘K opens. A pick is the tab's
//! (`Host::pick_file`): a file of the diff picked there, else read in Code.

use crate::space::CodeSpace;
use artoo_code_api::Host;
use artoo_core::rank::{Prepared, rank};
use artoo_review_api::Review;
use artoo_shell_api::Services;
use artoo_shell_api::search::{AllOf, Ask, Find, Opens, Search, SearchWindow};
use gpui::{App, WeakEntity};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};
use std::sync::Arc;

/// The project's files at most a search runs through at once, as it is typed; past that the ranking runs in the
/// background and the finds come when it is done (#247).
const AT_ONCE: usize = 5_000;

/// The project's files found for a text, the best first: at most this many, for those the diff has are left out.
const KEPT: usize = 200;

/// The project's files ranked for a text (`ranked`), kept while the text stays: ⌘K asks each scope for the same
/// text more than once as it is typed (its tab, the counts, All), and a large project is ranked once, in the
/// background.
#[derive(Default)]
struct Ranked {
    /// The text, the files it was ranked over (their list's address), and what was found.
    done: Option<(String, usize, Rc<Vec<String>>)>,
    /// The text being ranked in the background, and the ranking: dropped, it stops.
    running: Option<(String, gpui::Task<()>)>,
}

/// The scope in a tab: the diff on screen through the review's handle there, the project's files through Code's.
pub fn scope(code: WeakEntity<CodeSpace>, services: Weak<Services>, host: Rc<dyn Host>) -> Search {
    let files: Rc<RefCell<Arc<Vec<String>>>> = Rc::default();
    let read = files.clone();
    let ranked: Rc<RefCell<Ranked>> = Rc::default();
    // The project's files being read as ⌘K opens: dropped, the reading stops.
    let reading: Rc<RefCell<Option<gpui::Task<()>>>> = Rc::default();
    let opener = services.clone();
    Search {
        id: artoo_code_api::SEARCH,
        label: "Files",
        placeholder: "Files — this diff's first, then the repository's",
        go: "shell.search-files",
        order: 10,
        all: AllOf {
            few: 3,
            order: 20,
            prefix: Some('@'),
            alone: false,
        },
        find: Rc::new(move |ask, cx| {
            let diff = (services.upgrade())
                .and_then(|s| s.get::<Rc<dyn Review>>())
                .and_then(|review| review.shown(cx));
            let changed: Vec<&str> = (diff.iter())
                .flat_map(|d| d.files.iter().map(|f| f.path()))
                .collect();
            let files = files.borrow().clone();
            let repo = repository(ask.text, &files, &ranked, &services, cx);
            find(ask, &changed, &repo, &host)
        }),
        opened: Some(Rc::new(move |cx| {
            let found = (code.upgrade()).map(|c| c.read(cx).search_files());
            match found {
                Some(Ok(files)) => *read.borrow_mut() = files,
                // Read in the background: ⌘K opens at once, the diff's files first, the project's when they are in.
                Some(Err(Some((root, plain)))) => {
                    let job = (cx.background_executor())
                        .spawn(async move { crate::space::read_files(&root, plain) });
                    let (read, services) = (Rc::downgrade(&read), opener.clone());
                    *reading.borrow_mut() = Some(cx.spawn(async move |cx| {
                        let files = job.await;
                        let Some(read) = read.upgrade() else {
                            return;
                        };
                        *read.borrow_mut() = Arc::new(files);
                        let window =
                            (services.upgrade()).and_then(|s| s.get::<Rc<dyn SearchWindow>>());
                        if let Some(window) = window {
                            cx.update(|cx| window.again(cx));
                        }
                    }));
                }
                Some(Err(None)) | None => *read.borrow_mut() = Arc::default(),
            }
        })),
    }
}

/// The project's files found for `text`, the best first: ranked now when the project is small or the text was
/// ranked already; else ranked in the background — ⌘K is asked again once it is done — and meanwhile what was found
/// for the text before that still matches.
fn repository(
    text: &str,
    files: &Arc<Vec<String>>,
    ranked: &Rc<RefCell<Ranked>>,
    services: &Weak<Services>,
    cx: &App,
) -> Rc<Vec<String>> {
    let query = text.trim().to_owned();
    if query.is_empty() {
        return Rc::default();
    }
    let list = Arc::as_ptr(files) as usize;
    let mut state = ranked.borrow_mut();
    match &state.done {
        Some((q, l, found)) if *q == query && *l == list => return found.clone(),
        _ => {}
    }
    if files.len() <= AT_ONCE {
        let found = Rc::new(rank_files(files, &query));
        state.done = Some((query, list, found.clone()));
        return found;
    }
    if state.running.as_ref().is_none_or(|(q, _)| *q != query) {
        let (all, text) = (files.clone(), query.clone());
        let job = cx
            .background_executor()
            .spawn(async move { rank_files(&all, &text) });
        let (keep, services, text) = (Rc::downgrade(ranked), services.clone(), query.clone());
        let task = cx.spawn(async move |cx| {
            let found = job.await;
            let Some(keep) = keep.upgrade() else {
                return;
            };
            {
                let mut state = keep.borrow_mut();
                state.done = Some((text, list, Rc::new(found)));
                state.running = None;
            }
            let window = (services.upgrade()).and_then(|s| s.get::<Rc<dyn SearchWindow>>());
            if let Some(window) = window {
                cx.update(|cx| window.again(cx));
            }
        });
        state.running = Some((query.clone(), task));
    }
    // Until then: what the text before found that this one matches too.
    let words = Prepared::new(&query);
    let before = (state.done.as_ref())
        .filter(|(_, l, _)| *l == list)
        .map(|(_, _, found)| found.iter().filter(|f| words.matches(f)).cloned().collect())
        .unwrap_or_default();
    Rc::new(before)
}

/// The project's files that match `query`, the best first: those whose names do by their rank, then those whose
/// paths alone do, in their order; one pass over them all.
fn rank_files(files: &[String], query: &str) -> Vec<String> {
    let words = Prepared::new(query);
    let mut by_name: Vec<((u8, usize), &String)> = Vec::new();
    let mut by_path: Vec<&String> = Vec::new();
    for file in files {
        let name = file.rsplit('/').next().unwrap_or_default();
        match words.score(name) {
            Some(score) => by_name.push((score, file)),
            None if by_path.len() < KEPT && words.matches(file) => by_path.push(file),
            None => {}
        }
    }
    by_name.sort_by_key(|(score, _)| *score);
    (by_name.into_iter().map(|(_, f)| f))
        .chain(by_path)
        .take(KEPT)
        .cloned()
        .collect()
}

/// The diff's files ranked by their names, then those whose path has the words; the project's (`repo`, ranked
/// already) after them, but for those the diff has.
fn find(ask: Ask, changed: &[&str], repo: &[String], host: &Rc<dyn Host>) -> Vec<Find> {
    let query = ask.text;
    let words = Prepared::new(query);
    let by_path = |path: &str| {
        !query.trim().is_empty()
            && words.matches(path)
            && words
                .score(path.rsplit('/').next().unwrap_or_default())
                .is_none()
    };
    // In All, a file is one of the Files.
    let group = |own: &'static str| if ask.all { "Files" } else { own };
    let pick = |path: &str, in_diff: bool| {
        let (host, path) = (host.clone(), path.to_owned());
        Opens::Run(Rc::new(move |cx| host.pick_file(path.clone(), in_diff, cx)))
    };
    let mut seen = HashSet::new();
    let mut finds = Vec::new();
    let in_diff = rank(changed.iter(), query, |p| {
        p.rsplit('/').next().unwrap_or_default()
    });
    // A diff of thousands of files: its first, the rest found by typing (#247).
    for path in (in_diff.into_iter())
        .chain(changed.iter().filter(|p| by_path(p)))
        .take(KEPT)
    {
        if seen.insert(*path) {
            finds.push(found(path, group("In this diff"), pick(path, true)));
        }
    }
    finds.extend(
        (repo.iter())
            .filter(|f| seen.insert(f.as_str()))
            .take(60)
            .map(|f| found(f, group("In the repository"), pick(f, false))),
    );
    finds
}

/// A file found: its name, which leads, and its folder, which follows it fainter — as IDEs list files.
fn found(path: &str, group: &'static str, open: Opens) -> Find {
    let (label, detail) = match path.rsplit_once('/') {
        Some((folder, name)) => (name.to_owned(), folder.to_owned()),
        None => (path.to_owned(), String::new()),
    };
    Find::new(group, label, detail, open).file(path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_projects_files_by_name_first_then_by_path_in_one_pass() {
        let files: Vec<String> = [
            "src/ui/login_view.rs",
            "docs/login/README.md",
            "src/LoginViewModel.kt",
            "src/other.rs",
        ]
        .map(String::from)
        .to_vec();
        // A name holding the word before a path that holds it alone; a name by its words' starts after both.
        assert_eq!(
            rank_files(&files, "login"),
            [
                "src/ui/login_view.rs",
                "src/LoginViewModel.kt",
                "docs/login/README.md"
            ]
        );
        assert_eq!(rank_files(&files, "lvm"), ["src/LoginViewModel.kt"]);
        assert!(rank_files(&files, "zzz").is_empty());
        // Never more than are kept.
        let many: Vec<String> = (0..KEPT * 2).map(|n| format!("a/login{n}.rs")).collect();
        assert_eq!(rank_files(&many, "login").len(), KEPT);
    }
}
