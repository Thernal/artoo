//! The branches' scopes of search everywhere (`artoo_shell_api::search`): the branches the list shows, ranked by
//! their names, `#` narrowing the All tab to them (⌘⇧B); and the commits of what is open, by words of the message,
//! the author or the id (⌘⇧C). A pick opens the branch's page, or the commit's.

use artoo_branches_api::{BranchRoute, Branches, Selection};
use artoo_core::rank::{Prepared, rank};
use artoo_core::route::Place;
use artoo_shell_api::Services;
use artoo_shell_api::search::{AllOf, Ask, Find, Opens, Search};
use artoo_ui_kit::format;
use gpui::App;
use std::rc::{Rc, Weak};

/// The branches' scope in a tab, reading them through their handle there.
pub fn scope(services: Weak<Services>) -> Search {
    Search {
        id: artoo_branches_api::SEARCH,
        label: "Branches",
        placeholder: "Branches",
        go: "shell.search-branches",
        order: 30,
        all: AllOf {
            few: 3,
            order: 10,
            prefix: Some('#'),
            alone: false,
        },
        find: finds(services, find),
        opened: None,
    }
}

/// The commits' scope in a tab: the commits listed of the branch open, or of the request.
pub fn commits(services: Weak<Services>) -> Search {
    Search {
        id: artoo_branches_api::SEARCH_COMMITS,
        label: "Commits",
        placeholder: "Commits — by words of the message, the author or the id",
        go: "shell.search-commits",
        order: 20,
        all: AllOf {
            few: 4,
            order: 30,
            prefix: None,
            alone: false,
        },
        find: finds(services, find_commits),
        opened: None,
    }
}

fn finds(
    services: Weak<Services>,
    find: fn(Ask, &dyn Branches, &App) -> Vec<Find>,
) -> artoo_shell_api::search::Finds {
    Rc::new(move |ask, cx| {
        let Some(services) = services.upgrade() else {
            return Vec::new();
        };
        match services.get::<Rc<dyn Branches>>() {
            Some(branches) => find(ask, &*branches, cx),
            None => Vec::new(),
        }
    })
}

fn find(ask: Ask, branches: &dyn Branches, cx: &App) -> Vec<Find> {
    rank(branches.listed(cx), ask.text, |(_, b)| &b.name)
        .into_iter()
        .take(60)
        .map(|(_, b)| {
            let open = Opens::Route(BranchRoute { refname: b.refname }.route());
            Find::new("Branches", b.name.clone(), format::short(b.tip), open)
        })
        .collect()
}

/// Every commit until something is typed (the All tab asks only once it is).
fn find_commits(ask: Ask, branches: &dyn Branches, cx: &App) -> Vec<Find> {
    // The words read once for every commit (#247); an id is written out only for a first word that could start one.
    let words = Prepared::new(ask.text);
    let id = (ask.text.split_whitespace().next())
        .map(str::to_lowercase)
        .filter(|w| w.chars().all(|c| c.is_ascii_hexdigit()));
    let keep = |c: &artoo_core::git::CommitInfo| {
        words.matches(&c.summary)
            || words.matches(&c.author)
            || id
                .as_ref()
                .is_some_and(|w| c.id.to_string().starts_with(w.as_str()))
    };
    branches
        .commits_where(&keep, 60, cx)
        .into_iter()
        .filter_map(|c| {
            // Its page, as a click on it in the list opens.
            let at = branches.commit_of(c.id, cx)?;
            let open = Opens::Route(branches.route_of(Selection::Commit(at), cx)?);
            let detail = format!("{} · {}", format::short(c.id), c.author);
            Some(Find::new("Commits", c.summary.clone(), detail, open))
        })
        .collect()
}
