//! The lists the tab shows alone in ⌘K's window, offered as a feature offers its own (`artoo_shell_api::search::List`,
//! D18): the places opened lately (⌘E), the lines marked with B (⇧B), the functions and types the open file changes
//! (⌘⇧O), switching to a branch or a merge request (⌘B), opening a repository (⌘T, the rail's +), a face for the
//! interface or the code (#24, a face's Other…); and a link of a host's pasted in All, one place to go. Their finds
//! read the tab, which the window lets them: it finds them outside the tab's update.

use super::keymap::Keymap;
use super::{Workspace, fonts, format, theme};
use crate::address::Address;
use artoo_shell_api::search::{AllOf, Ask, Find, Finds, List, Opens, Said, Says, Search};
use git2::Oid;
use gpui::{App, Context, SharedString, WeakEntity};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub(super) const RECENT: &str = artoo_shell_api::search::RECENT;
pub(super) const BOOKMARKS: &str = "bookmarks";
pub(super) const STRUCTURE: &str = "structure";
pub(super) const SWITCH: &str = "switch";
pub(super) const PROJECTS: &str = "projects";
/// Cherry-pick… on a merged request: the branches on the host to make it again on.
pub(super) const CHERRY_PICK: &str = "cherry-pick";
/// The branch a request merges into, picked anew: the host's.
pub(super) const TARGET: &str = "target-branch";
/// The repository's stashes, each to look at.
pub(super) const STASHES: &str = "stashes";
const FACES_UI: &str = "faces";
const FACES_CODE: &str = "code-faces";

/// The list of the faces for the code, or the interface's.
pub(super) fn faces_of(code: bool) -> &'static str {
    if code { FACES_CODE } else { FACES_UI }
}

/// The tab's scope All shows alone: a link of a host's pasted, opened as the tab opens a link (`open_link`).
pub(super) fn searches(tab: WeakEntity<Workspace>) -> Vec<Search> {
    let picks = tab.clone();
    let opens = tab.clone();
    vec![
        settings_search(opens),
        Search {
            id: "link",
            label: "Link",
            placeholder: "",
            go: "",
            order: u16::MAX,
            all: AllOf {
                few: 1,
                order: 0,
                prefix: None,
                alone: true,
            },
            find: Rc::new(move |ask, cx| {
                if let Some(address) = (ask.all).then(|| Address::parse(ask.text)).flatten() {
                    let detail = address.project.said();
                    let open = doing(&picks, move |this, cx| {
                        this.open_address(address.clone(), cx)
                    });
                    return vec![
                        Find::new("Link", "Open in Artoo".to_owned(), detail, open)
                            .key("↵".to_owned()),
                    ];
                }
                let Some(link) = (ask.all)
                    .then(|| artoo_hosts_api::get(cx).link(ask.text))
                    .flatten()
                else {
                    return Vec::new();
                };
                let label = format!("Open {}", link.describe());
                let detail = link.project().to_owned();
                let open = doing(&picks, move |this, cx| this.open_link(link.clone(), cx));
                vec![Find::new("Link", label, detail, open).key("↵".to_owned())]
            }),
            opened: None,
        },
    ]
}

/// Settings by their words (#203): each found with its value's section, ↵ opens that section.
fn settings_search(tab: WeakEntity<Workspace>) -> Search {
    Search {
        id: "settings",
        label: "Settings",
        placeholder: "Settings — a word of one's name",
        go: "",
        order: 85,
        all: AllOf {
            few: 3,
            order: 50,
            prefix: None,
            alone: false,
        },
        find: Rc::new(move |ask, cx| {
            let sections = artoo_shell_api::settings_sections(cx);
            let title = |id: &str| sections.iter().find(|s| s.id == id).map_or("", |s| s.title);
            (artoo_shell_api::settings_named(cx).into_iter())
                .filter(|n| n.found(ask.text, title(n.section)))
                .map(|n| {
                    let (section, label) = (n.section, n.label);
                    // Its section opens with its row lit (#203).
                    let open = doing(&tab, move |this, cx| {
                        this.open_settings(cx);
                        this.open_settings_section(section, cx);
                        this.settings_lit = Some(label.into());
                        cx.notify();
                    });
                    // Its section follows its name, as a file's folder does.
                    Find::new(
                        "Settings",
                        n.found_as.unwrap_or(n.label).to_owned(),
                        title(section).to_owned(),
                        open,
                    )
                    .glyph("settings")
                    .value(n.value.map(|v| v()).unwrap_or_default())
                    .in_folder()
                })
                .collect()
        }),
        opened: None,
    }
}

/// The tab's lists, reading it through `tab`.
pub(super) fn lists(tab: WeakEntity<Workspace>) -> Vec<List> {
    vec![
        list(
            RECENT,
            recent(tab.clone()),
            says("Recent places", "Nothing opened yet."),
        ),
        list(
            BOOKMARKS,
            bookmarks(tab.clone()),
            says(
                "Bookmarks — lines marked with B",
                "No bookmarks yet: click a line and press B.",
            ),
        ),
        list(
            STRUCTURE,
            structure(tab.clone()),
            says(
                "Functions and types this file changes",
                "No function or type of this file is changed (or the language is not known).",
            ),
        ),
        switch(tab.clone()),
        list(
            CHERRY_PICK,
            cherry_pick(tab.clone()),
            says(
                "Cherry-pick onto a branch",
                "No other branch on the host by that name.",
            ),
        ),
        list(
            STASHES,
            stashes(tab.clone()),
            says("Look at a stash", "No stash by those words."),
        ),
        list(
            TARGET,
            target(tab.clone()),
            says("Merge into", "No other branch on the host by that name."),
        ),
        list(
            PROJECTS,
            projects(tab.clone()),
            Rc::new(|_| Said {
                title: Some("Open a repository".to_owned()),
                placeholder: "Open a repository — type to filter, or a path".into(),
                empty: "None by that name. Browse… finds it on disk.",
            }),
        ),
        faces(false, tab.clone()),
        faces(true, tab),
    ]
}

/// A list that only finds.
fn list(id: &'static str, find: Finds, says: Says) -> List {
    List {
        id,
        says,
        find,
        opened: None,
        closed: None,
        back: None,
        tab: None,
    }
}

/// A list's words, the same however it stands.
fn says(placeholder: &'static str, empty: &'static str) -> Says {
    Rc::new(move |_| Said {
        title: None,
        placeholder: placeholder.into(),
        empty,
    })
}

/// Finds reading the tab; none once it is gone.
fn reading(
    tab: WeakEntity<Workspace>,
    find: impl Fn(&Workspace, Ask, &App) -> Vec<Find> + 'static,
) -> Finds {
    Rc::new(move |ask, cx| (tab.upgrade()).map_or_else(Vec::new, |t| find(t.read(cx), ask, cx)))
}

/// A pick the tab does, once ⌘K has closed.
fn doing(
    tab: &WeakEntity<Workspace>,
    act: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
) -> Opens {
    let tab = tab.clone();
    Opens::Run(Rc::new(move |cx| {
        tab.update(cx, |this, cx| act(this, cx)).ok();
    }))
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

fn matches(words: &[String], hay: &str) -> bool {
    words.iter().all(|w| crate::rank::word_matches(w, hay))
}

/// The places opened lately, newest first.
fn recent(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, cx| {
        let words = words(ask.text);
        // What is open first, the latest on screen first (#194); then the places, without a request open already.
        let mut opened: Vec<&super::nav::Opened> = this.nav.open.iter().collect();
        opened.sort_by_key(|o| std::cmp::Reverse(o.seen));
        let open_requests: Vec<u64> = (opened.iter())
            .filter_map(|o| match super::nav::Page::from_route(&o.item) {
                Some(super::nav::Page::Request(iid)) => Some(iid),
                _ => None,
            })
            .collect();
        let shown = this.nav_page().and_then(|p| this.item_of(p));
        let first_shown = opened
            .first()
            .is_some_and(|o| Some(&o.item) == shown.as_ref());
        let open = (opened.into_iter())
            .map(|o| (o.item.clone(), this.open_words(o, cx)))
            .filter(|(_, w)| matches(&words, &format!("{} {}", w.label, w.detail)))
            .map(|(item, w)| {
                let page = super::nav::Page::from_route(&item);
                let glyph = page_glyph(page.as_ref());
                // A branch's name in the code font, as everywhere (Design round 91, D2).
                let branch = matches!(page, Some(super::nav::Page::Branch(_)));
                let open = doing(&picks, move |this, cx| this.show_open(&item, cx));
                let mut find = Find::new("Open", w.label, w.detail, open);
                if branch {
                    find = find.face(artoo_ui_kit::theme::code_font());
                }
                if let Some((text, tip)) = w.review {
                    find = find.badge_text("eye", text, tip);
                }
                let find = w.dots.into_iter().fold(find, Find::dot);
                match glyph {
                    Some(glyph) => find.glyph(glyph),
                    None => find,
                }
            });
        let places = (this.recents.iter())
            .filter(|r| !matches!(r.key, super::recents::Key::Request(iid) if open_requests.contains(&iid)))
            .filter(|r| {
                let path = match &r.key {
                    super::recents::Key::File { path, .. } => path.as_str(),
                    _ => "",
                };
                matches(&words, &format!("{} {} {path}", r.label, r.detail))
            })
            .take(14)
            .map(|r| {
                let (key, line) = (r.key.clone(), r.line);
                let open = doing(&picks, move |this, cx| {
                    this.open_recent(key.clone(), line, cx)
                });
                // A file is its name and the line, the request or folder it was in at the end.
                let label = match (&r.key, r.line) {
                    (super::recents::Key::File { .. }, Some(line)) => {
                        format!("{}:{line}", r.label)
                    }
                    _ => r.label.clone(),
                };
                // A request its number first and its author's face at the end, a commit its id in the code's font
                // (Design round 91, D1).
                match &r.key {
                    super::recents::Key::File { path, .. } => {
                        Find::new("Recent", label, r.detail.clone(), open).file_icon(path.clone())
                    }
                    super::recents::Key::Commit(id) => {
                        Find::new("Recent", label, super::format::short(*id), open)
                            .glyph("commit")
                            .code()
                    }
                    super::recents::Key::Request(iid) => {
                        let author = (this.find_request(*iid, cx)).map(|m| m.author).unwrap_or_default();
                        let label = format!("{} {label}", super::words::number(*iid));
                        Find::new("Recent", label, String::new(), open)
                            .glyph("pull-request")
                            .author(author)
                    }
                }
            });
        let mut finds: Vec<Find> = open.chain(places).collect();
        // The first row the page on screen: the list opens on the second, so ↵ goes back (#194).
        if ask.text.trim().is_empty()
            && first_shown
            && let Some(find) = finds.get_mut(1)
        {
            find.start = true;
        }
        finds
    })
}

/// The icon a page open wears in ⌘K (#192): a request's, a branch's, a commit's; a file's comes from its path.
fn page_glyph(page: Option<&super::nav::Page>) -> Option<&'static str> {
    use super::nav::Page;
    Some(match page? {
        Page::Request(_) | Page::RequestVersions(..) => "pull-request",
        Page::RequestCommit(..) | Page::RequestCommits(..) => "commit",
        Page::BranchCommit(..) | Page::BranchCommits(..) => "commit",
        Page::Branch(_) | Page::Versions(..) | Page::Compare(..) | Page::WorkingTree => "branch",
        Page::File(_) => "file",
        Page::Folder(_) => "folder",
    })
}

/// The lines marked in the open diff, by their file and line.
fn bookmarks(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, cx| {
        let words = words(ask.text);
        (this.bookmark_list(cx).into_iter())
            .filter(|m| matches(&words, &format!("{} {}", m.path, m.text)))
            .map(|m| {
                let name = m.path.rsplit('/').next().unwrap_or(&m.path);
                let label = format!("{name}:{}", m.line);
                let (path, line) = (m.path.clone(), m.line);
                let open = doing(&picks, move |this, cx| {
                    this.remember_file(&path, Some(line), cx);
                    this.jump_to_line(&path, line, false, cx)
                });
                Find::new("Bookmarks", label, m.text, open)
            })
            .collect()
    })
}

/// What the open file changes: its functions and types, each at its line.
fn structure(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, cx| {
        let words = words(ask.text);
        let diff = this.shown_diff(cx);
        let Some(file) = diff.as_ref().and_then(|d| d.files.get(this.diff_file(cx))) else {
            return Vec::new();
        };
        let name = file.path().rsplit('/').next().unwrap_or_default();
        let group = SharedString::from(format!("Changes in {name}"));
        (crate::symbols::changed(file).into_iter())
            .filter(|s| matches(&words, &s.name))
            .map(|s| {
                let (old, line) = (s.old, s.line);
                let open = doing(&picks, move |this, cx| {
                    if let Some(path) = this.current_path(cx) {
                        this.remember_file(&path, (!old).then_some(line), cx);
                        this.jump_to_line(&path, line, old, cx);
                    }
                });
                let label = format!("{}  {} {}", s.mark, s.kind, s.name);
                let detail = format!("{}line {}", if s.old { "old " } else { "" }, s.line);
                Find::new(group.clone(), label, detail, open)
            })
            .collect()
    })
}

/// Switching to a branch or a merge request; ⇥ keeps only what is not viewed yet.
fn switch(tab: WeakEntity<Workspace>) -> List {
    let only: Rc<Cell<bool>> = Rc::default();
    let (said, found, opened, flipped) = (only.clone(), only.clone(), only.clone(), only);
    let picks = tab.clone();
    List {
        id: SWITCH,
        says: Rc::new(move |_| match said.get() {
            true => Said {
                title: None,
                placeholder: "Switch to — only what is not viewed yet   ⇥ all".into(),
                empty: "Nothing left to review here.",
            },
            false => Said {
                title: None,
                placeholder: "Switch to a branch or a merge request   ⇥ only not viewed".into(),
                empty: "No branch or merge request by that name.",
            },
        }),
        find: reading(tab, move |this, ask, cx| {
            switch_finds(this, ask.text, found.get(), &picks, cx)
        }),
        opened: Some(Rc::new(move |_| opened.set(false))),
        closed: None,
        back: None,
        tab: Some(Rc::new(move |_| flipped.set(!flipped.get()))),
    }
}

/// The merge requests (when the project has them), then the local branches; each says how far its review got.
fn switch_finds(
    this: &Workspace,
    query: &str,
    open_only: bool,
    tab: &WeakEntity<Workspace>,
    cx: &App,
) -> Vec<Find> {
    let state = |head: Option<Oid>| match head {
        Some(h) if this.rv().head_reviewed(h, cx) => (true, "✓ viewed".to_owned()),
        Some(h) => match this.rv().head_part(h, cx) {
            Some((done, total)) => (false, format!("{done}/{total} viewed")),
            None => (false, "not viewed".to_owned()),
        },
        None => (false, String::new()),
    };
    let list = this.request_list(cx);
    let requests = crate::rank::rank(list.iter(), query, |m| &m.title)
        .into_iter()
        .chain(
            // `!12` or a branch name finds a request too.
            list.iter().filter(|m| {
                let q = query.trim().trim_start_matches('!');
                !q.is_empty()
                    && (m.iid.to_string() == q || crate::rank::word_matches(q, &m.source))
                    && crate::rank::score(query, &m.title).is_none()
            }),
        )
        .filter_map(|m| {
            let (done, said) = state(Oid::from_str(&m.head).ok());
            let iid = m.iid;
            let open = doing(tab, move |this, cx| this.open_request(iid, cx));
            let label = format!(
                "{} {}",
                super::words::number(m.iid),
                artoo_core::emoji::shown(&m.title)
            );
            let detail = format!("{} · {said}", m.source);
            (!(open_only && done)).then(|| Find::new("Merge requests", label, detail, open))
        });
    let list = this.branch_list(cx);
    let local = (list.iter().enumerate()).filter(|(_, b)| b.kind == crate::git::RefKind::Local);
    let branches = crate::rank::rank(local, query, |(_, b)| &b.name)
        .into_iter()
        .filter_map(|(ix, b)| {
            let (done, said) = state(Some(b.tip));
            let open = doing(tab, move |this, cx| this.open_branch(ix, None, cx));
            let detail = format!("{} · {said}", format::short(b.tip));
            (!(open_only && done)).then(|| Find::new("Branches", b.name.clone(), detail, open))
        });
    requests.take(10).chain(branches.take(10)).collect()
}

/// The host's branches but the request's target — or the commit page's branch —, the default one first: a pick makes
/// the request's change, or the commit, again on a branch off it, and opens the form for its request (`undo_request`).
fn cherry_pick(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, cx| {
        // A commit's page picks its commit, a run's all of them, off its branch (Design rounds 89, B1, and 72, B1); a
        // merged request its change.
        let picked = this.pickable(cx);
        let commit = picked.is_some();
        let target = match picked {
            Some((_, branch)) => branch,
            None => (this.current_request(cx))
                .and_then(|iid| this.find_request(iid, cx))
                .map(|m| m.target)
                .unwrap_or_default(),
        };
        host_branches(this, ask.text, &[&target], cx, |onto| {
            doing(&picks, move |this, cx| match commit {
                true => this.cherry_pick_commits(onto.clone(), cx),
                false => this.cherry_pick_request(onto.clone(), cx),
            })
        })
    })
}

/// The stashes, the newest first: a pick shows what one holds.
fn stashes(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, _| {
        let all = this.stashes.clone();
        let found = match ask.text.trim().is_empty() {
            true => all,
            false => crate::rank::rank(all, ask.text, |s| s.words.as_str()),
        };
        (found.into_iter())
            .map(|stash| {
                let (words, detail) = (stash.words.clone(), Workspace::stash_detail(&stash));
                let pick = doing(&picks, move |this, cx| this.show_stash(stash.clone(), cx));
                Find::new("Stashes", words, detail, pick).glyph("archive")
            })
            .collect()
    })
}

/// The branches a request can merge into instead: the host's, but its own and the one it goes to.
fn target(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, cx| {
        let Some(m) = (this.current_request(cx)).and_then(|iid| this.find_request(iid, cx)) else {
            return Vec::new();
        };
        host_branches(this, ask.text, &[&m.target, &m.source], cx, |name| {
            doing(&picks, move |this, cx| this.set_target(name.clone(), cx))
        })
    })
}

/// The host's branches `text` finds but those `without`, each doing `pick`; nothing typed, the newest first (Design
/// round 95, R5).
fn host_branches(
    this: &Workspace,
    text: &str,
    without: &[&str],
    cx: &App,
    pick: impl Fn(String) -> Opens,
) -> Vec<Find> {
    let list = this.branch_list(cx);
    let mut remote: Vec<(&str, i64)> = (list.iter())
        .filter(|b| b.kind == crate::git::RefKind::Remote)
        .filter_map(|b| Some((b.name.split_once('/')?.1, b.time)))
        .filter(|(name, _)| *name != "HEAD" && !without.contains(name))
        .collect();
    remote.sort_by_key(|(_, time)| std::cmp::Reverse(*time));
    let found = match text.trim().is_empty() {
        true => remote,
        false => crate::rank::rank(remote, text, |(name, _)| name),
    };
    (found.into_iter())
        .take(30)
        .map(|(name, time)| {
            let when = format::when_word(time);
            let mut find = Find::new("Branches", name.to_owned(), when, pick(name.to_owned()));
            find.glyph = Some("branch");
            find
        })
        .collect()
}

/// Opening a repository: in a tab of its own, as + means; one that has it already comes on screen.
fn projects(tab: WeakEntity<Workspace>) -> Finds {
    let picks = tab.clone();
    reading(tab, move |this, ask, cx| {
        let open = |path: PathBuf| {
            doing(&picks, move |this, cx| match this.root {
                None => this.request_open(path.clone(), None, cx),
                Some(_) => this.open_in_new_tab(path.clone(), None, cx),
            })
        };
        let key = cx.global::<Keymap>().shown(&super::Open);
        let browse = Find::new(
            "On disk",
            "Browse…".to_owned(),
            String::new(),
            doing(&picks, |this, cx| this.browse(cx)),
        )
        .key(key.unwrap_or_else(|| "⌘O".to_owned()));
        let mut finds = project_finds(
            ask.text,
            &crate::storage::recent(),
            this.root.as_deref(),
            open,
        );
        finds.push(browse);
        finds
    })
}

/// A folder typed as a path, then the repositories opened before ranked by the typed words, the one on screen
/// marked.
fn project_finds(
    query: &str,
    recent: &[PathBuf],
    here: Option<&Path>,
    open: impl Fn(PathBuf) -> Opens,
) -> Vec<Find> {
    let mut finds = Vec::new();
    let typed = query.trim();
    let expanded = match typed.strip_prefix('~') {
        Some(rest) => std::env::home_dir().map(|h| h.join(rest.trim_start_matches('/'))),
        None => Some(PathBuf::from(typed)),
    };
    if typed.starts_with(['/', '~'])
        && let Some(path) = expanded.filter(|p| p.is_dir())
    {
        let label = path.display().to_string();
        finds.push(
            Find::new("Folder", label, String::new(), open(path))
                .key("↵".to_owned())
                .in_folder(),
        );
    }
    let named: Vec<(String, &PathBuf)> = recent
        .iter()
        .map(|p| (crate::labels::project_name(p), p))
        .collect();
    // By the name first, then by the whole path as Go to file does: `work ibam` finds
    // ~/Desktop/Work/ABB/ibam, `abb` every project under ABB (the developer, 2026-10-23).
    let ranked: Vec<&(String, &PathBuf)> = if typed.is_empty() {
        named.iter().collect()
    } else {
        let words = words(typed);
        crate::rank::rank(named.iter(), typed, |(name, _)| name.as_str())
            .into_iter()
            .chain(named.iter().filter(|(name, path)| {
                crate::rank::score(typed, name).is_none()
                    && matches(&words, &format::home_relative(path))
            }))
            .collect()
    };
    finds.extend(ranked.into_iter().map(|(name, path)| {
        let detail = match here == Some(path.as_path()) {
            true => "on screen".to_owned(),
            false => format::home_relative(path),
        };
        Find::new("Opened before", name.clone(), detail, open((*path).clone())).in_folder()
    }));
    finds
}

/// Every face installed for the interface or (`code`) the code, each drawn in itself, opening on the one in use; ↵
/// keeps it.
fn faces(code: bool, tab: WeakEntity<Workspace>) -> List {
    let installed: Rc<RefCell<Vec<String>>> = Rc::default();
    let read = installed.clone();
    let placeholder = match code {
        true => "The code's face — each in its own type",
        false => "The interface's face — each in its own type",
    };
    List {
        id: faces_of(code),
        says: says(placeholder, "No face installed by that name."),
        find: Rc::new(move |ask, _| {
            let words = words(ask.text);
            let faces = theme::faces();
            let current = if code { faces.code } else { faces.ui };
            let find = |group: &'static str, face: Option<String>| {
                let picked = face.clone();
                let open = doing(&tab, move |this, cx| {
                    this.choose_face(code, picked.clone(), cx)
                });
                let detail = if face == current { "current" } else { "" };
                Find::new(
                    group,
                    fonts::face_label(code, face.as_deref()),
                    detail.to_owned(),
                    open,
                )
                .face(fonts::face_family(code, face.as_deref()))
                .current(face == current)
            };
            let default = fonts::face_label(code, None);
            (matches(&words, &default)
                .then(|| find("Default", None))
                .into_iter())
            .chain(
                (installed.borrow().iter())
                    .filter(|f| matches(&words, f))
                    .map(|f| find("Installed", Some(f.clone()))),
            )
            .collect()
        }),
        opened: Some(Rc::new(move |cx| *read.borrow_mut() = fonts::installed(cx))),
        closed: None,
        back: None,
        tab: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_found_by_its_name_then_by_its_path() {
        let recent = [
            PathBuf::from("/w/ABB/ibam-android-app"),
            PathBuf::from("/w/Thernal/artoo"),
            PathBuf::from("/w/ABB/notes"),
        ];
        let labels = |q: &str| {
            project_finds(q, &recent, None, |_| Opens::Run(Rc::new(|_| {})))
                .into_iter()
                .filter(|f| f.group == "Opened before")
                .map(|f| f.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(labels("ibam"), ["ibam-android-app"]);
        // The folder above them: every project under it.
        assert_eq!(labels("abb"), ["ibam-android-app", "notes"]);
        // A name match comes before a path match.
        assert_eq!(labels("notes"), ["notes"]);
        assert_eq!(labels("abb notes"), ["notes"]);
    }
}
