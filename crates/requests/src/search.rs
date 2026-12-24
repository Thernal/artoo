//! Merge requests' scope of search everywhere (⌘⇧R, `artoo_shell_api::search`): a request by words of its title or
//! its author, or by its number (`!398`, `#12`); in the All tab by its title or its number; an issue's key alone by the
//! requests whose title, description or branch names it, `closes it` on one whose description closes it (Design
//! round 78, C3). A pick opens its page.

use artoo_core::rank::word_matches;
use artoo_core::route::Place;
use artoo_requests_api::{RequestRoute, Requests};
use artoo_shell_api::Services;
use artoo_shell_api::search::{AllOf, Ask, Find, Opens, Search};
use artoo_ui_kit::words;
use gpui::App;
use std::rc::{Rc, Weak};

/// The scope in a tab, reading its requests through their handle there.
pub fn scope(services: Weak<Services>) -> Search {
    Search {
        id: artoo_requests_api::SEARCH,
        label: "Requests",
        placeholder: "Merge requests — by title or number",
        go: "shell.search-requests",
        order: 40,
        all: AllOf {
            few: 3,
            order: 40,
            prefix: None,
            alone: false,
        },
        find: Rc::new(move |ask, cx| {
            let Some(services) = services.upgrade() else {
                return Vec::new();
            };
            find(ask, &services, cx)
        }),
        opened: None,
    }
}

fn find(ask: Ask, services: &Services, cx: &App) -> Vec<Find> {
    let Some(requests) = services.get::<Rc<dyn Requests>>() else {
        return Vec::new();
    };
    let words: Vec<String> = ask.text.split_whitespace().map(str::to_lowercase).collect();
    let matches = |hay: &str| words.iter().all(|w| word_matches(w, hay));
    let number = ask.text.trim_start_matches(['!', '#']);
    let key = Some(ask.text.trim()).filter(|t| artoo_shell_api::issues::is_key(t));
    requests
        .list(cx)
        .into_iter()
        .filter(|m| {
            let by_number = m.iid.to_string() == number;
            if let Some(key) = key
                && (names(&m.title, key) || names(&m.description, key) || in_branch(&m.source, key))
            {
                return true;
            }
            match ask.all {
                true => matches(&m.title) || by_number,
                false => words.is_empty() || matches(&m.title) || matches(&m.author) || by_number,
            }
        })
        .take(60)
        .map(|m| {
            let open = Opens::Route(RequestRoute { number: m.iid }.route());
            let label = format!(
                "{} {}",
                words::number(m.iid),
                artoo_core::emoji::shown(&m.title)
            );
            // By a key, what the request is to the issue in place of its author: Design's `closes it`.
            match key {
                Some(key) => {
                    let find = Find::new("Merge requests", label, String::new(), open);
                    if closes(&m.description, key) {
                        find.value("closes it")
                    } else {
                        find
                    }
                }
                None => Find::new("Merge requests", label, m.author.clone(), open),
            }
        })
        .collect()
}

/// Whether `text` names issue `key` as a word of its own.
fn names(text: &str, key: &str) -> bool {
    artoo_shell_api::issues::scan(text)
        .into_iter()
        .any(|r| &text[r] == key)
}

/// Whether branch `name` names issue `key` where `-` joins its words too (`fix/PAY-412-refund-rounding`), as
/// `artoo_shell_api::issues::in_name` reads a key there.
fn in_branch(name: &str, key: &str) -> bool {
    let Some((project, number)) = key.split_once('-') else {
        return false;
    };
    name.split(['/', '_', '.']).any(|part| {
        let words: Vec<&str> = part.split('-').collect();
        words.windows(2).any(|w| w[0] == project && w[1] == number)
    })
}

/// Whether `text` closes issue `key` as the hosts read it: `Closes`, `Fixes` or `Resolves` (any of their forms) just
/// before it.
fn closes(text: &str, key: &str) -> bool {
    const VERBS: [&str; 9] = [
        "close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved",
    ];
    artoo_shell_api::issues::scan(text)
        .into_iter()
        .filter(|r| &text[r.clone()] == key)
        .any(|r| {
            let before = text[..r.start].trim_end_matches([' ', ':']).to_lowercase();
            VERBS.iter().any(|v| {
                before.ends_with(v)
                    && !before[..before.len() - v.len()].ends_with(|c: char| c.is_alphanumeric())
            })
        })
}

#[cfg(test)]
mod tests {
    use super::{closes, in_branch};

    #[test]
    fn a_branch_names_a_key_between_its_words() {
        assert!(in_branch("fix/PAY-412-refund-rounding", "PAY-412"));
        assert!(in_branch("PAY-412", "PAY-412"));
        assert!(!in_branch("fix/PAY-4120-x", "PAY-412"));
    }

    #[test]
    fn a_description_closes_a_key_by_the_hosts_verbs() {
        assert!(closes("Round once.\n\nCloses PAY-412", "PAY-412"));
        assert!(closes("fixes: PAY-412", "PAY-412"));
        assert!(!closes("Refs PAY-412", "PAY-412"));
        assert!(!closes("Prefixes PAY-412", "PAY-412"));
        assert!(!closes("Closes PAY-4120", "PAY-412"));
    }
}
