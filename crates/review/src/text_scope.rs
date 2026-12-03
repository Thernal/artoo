//! ⌘K's Code tab: the text in the repository's files, as the Search window finds it, so the search everywhere finds
//! code too (the owner, 2026-12-03: one search for everything, its tabs the filters). What is typed is looked for once
//! it stays, in the background, plain and in any case; the lines found are listed by their file and line, the first
//! few in All. A pick opens the file at its line, as a line the Search window lists does.

use crate::repo_search::{self, Cache, Look, Scan};
use crate::review::{Review, ReviewEvent};
use artoo_review_api::FoundInFiles;
use artoo_shell_api::Frame;
use artoo_shell_api::search::{AllOf, Ask, Find, Opens, Search, SearchWindow};
use gpui::{App, Entity};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The scope's id.
pub const SCOPE: &str = "text";

/// How long what is typed stays before it is looked for: typing on looks only for what it ends at.
const SETTLE: Duration = Duration::from_millis(250);

/// The fewest letters looked for: fewer find nearly every line.
const FROM: usize = 2;

/// The most lines listed.
const MOST: usize = 200;

/// What the scope keeps between keys: the repository's paths, the words waiting, the words found last.
#[derive(Default)]
struct Text {
    root: Option<PathBuf>,
    paths: Arc<Vec<String>>,
    waiting: Option<String>,
    found: Option<(String, Vec<Hit>)>,
}

/// A line found: its file, its number, its words.
#[derive(Clone)]
struct Hit {
    path: String,
    line: u32,
    text: String,
}

pub(crate) fn scope(review: Entity<Review>, frame: Rc<dyn Frame>) -> Search {
    let text = Rc::new(RefCell::new(Text::default()));
    let (listed, list_review) = (text.clone(), review.clone());
    Search {
        id: SCOPE,
        label: "Code",
        placeholder: "Text in the repository's files",
        go: "review.find-in-files",
        order: 15,
        all: AllOf {
            few: 3,
            order: 15,
            prefix: None,
            alone: false,
        },
        find: Rc::new(move |ask, cx| find(ask, &text, &review, &frame, cx)),
        // The paths listed once as ⌘K opens, in the background, for every key after.
        opened: Some(Rc::new(move |cx: &mut App| {
            let Some(root) = list_review.read(cx).root.clone() else {
                return;
            };
            let text = listed.clone();
            cx.spawn(async move |cx| {
                let at = root.clone();
                let paths = cx
                    .background_executor()
                    .spawn(async move { repo_search::repository_paths(&at) })
                    .await;
                let mut t = text.borrow_mut();
                if t.root.as_ref() != Some(&root) {
                    t.found = None;
                }
                t.root = Some(root);
                t.paths = Arc::new(paths);
            })
            .detach();
        })),
    }
}

/// The lines found for what is typed, once looked for; nothing while it waits.
fn find(
    ask: Ask,
    text: &Rc<RefCell<Text>>,
    review: &Entity<Review>,
    frame: &Rc<dyn Frame>,
    cx: &App,
) -> Vec<Find> {
    let words = ask.text.trim().to_owned();
    if words.chars().count() < FROM {
        text.borrow_mut().waiting = None;
        return Vec::new();
    }
    if let Some((asked, hits)) = &text.borrow().found
        && *asked == words
    {
        let few = if ask.all { 3 } else { MOST };
        return (hits.iter().take(few))
            .map(|h| hit_find(h, &words, review))
            .collect();
    }
    if text.borrow().waiting.as_deref() == Some(words.as_str()) {
        return Vec::new();
    }
    let root = review.read(cx).root.clone();
    let Some(root) = root else {
        return Vec::new();
    };
    text.borrow_mut().waiting = Some(words.clone());
    let (text, window) = (text.clone(), frame.services().get::<Rc<dyn SearchWindow>>());
    cx.spawn(async move |cx| {
        cx.background_executor().timer(SETTLE).await;
        if text.borrow().waiting.as_deref() != Some(words.as_str()) {
            return;
        }
        let known = {
            let t = text.borrow();
            (t.root.as_ref() == Some(&root) && !t.paths.is_empty()).then(|| t.paths.clone())
        };
        let asked = words.clone();
        let hits = cx
            .background_executor()
            .spawn(async move { look(root, known, &asked) })
            .await;
        {
            let mut t = text.borrow_mut();
            if t.waiting.as_deref() != Some(words.as_str()) {
                return;
            }
            t.waiting = None;
            t.found = Some((words, hits));
        }
        if let Some(window) = window {
            cx.update(|cx| window.again(cx));
        }
    })
    .detach();
    Vec::new()
}

/// The lines of the repository at `root` that hold `words`, plain and in any case, the paths listed when not known.
fn look(root: PathBuf, paths: Option<Arc<Vec<String>>>, words: &str) -> Vec<Hit> {
    let Ok(query) = repo_search::compile(words, false, false, false) else {
        return Vec::new();
    };
    let paths = paths.unwrap_or_else(|| Arc::new(repo_search::repository_paths(&root)));
    let looks: Vec<Look> = (0..paths.len())
        .map(|file| Look { file, always: true })
        .collect();
    let scan = Scan {
        root,
        paths: paths.clone(),
        query,
        cache: Arc::new(Mutex::new(Cache::default())),
        full: AtomicBool::new(false),
        since: None,
    };
    let mut hits = Vec::new();
    for (file, found) in repo_search::scan(&scan, &looks, MOST) {
        let Some(path) = paths.get(file) else {
            continue;
        };
        for line in found.lines {
            hits.push(Hit {
                path: path.clone(),
                line: line.line,
                text: line.text.trim().chars().take(160).collect(),
            });
            if hits.len() >= MOST {
                return hits;
            }
        }
    }
    hits
}

/// A line's find: its words, its file and line after; a pick opens it there.
fn hit_find(hit: &Hit, words: &str, review: &Entity<Review>) -> Find {
    let found = FoundInFiles {
        query: words.to_owned(),
        path: hit.path.clone(),
        line: hit.line,
        old: false,
    };
    let review = review.clone();
    let open = Opens::Run(Rc::new(move |cx: &mut App| {
        let found = found.clone();
        review.update(cx, |_, cx| cx.emit(ReviewEvent::InFiles(found)));
    }));
    Find::new(
        "Code",
        hit.text.clone(),
        format!("{}:{}", hit.path, hit.line),
        open,
    )
    .glyph("code")
}
