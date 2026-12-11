//! A commit's SHA in the tab's texts (Design round 85, C1): seven to forty hex digits that name a commit of the open
//! repository are a link to its page on the host, and a long hover over one opens the commit's card — its SHA at the
//! head with copy and open, no foot. A word that names no commit stays a word.

use crate::history::History;
use artoo_core::git::{Repo, WebRemote};
use artoo_core::links;
use artoo_shell_api::links::{Claim, Kind, Pattern};
use gpui::{AnyView, App, Entity, WeakEntity};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

/// What the pattern reads, kept as the history's repository changes: its root, its remote, the words looked up. Kept
/// apart from the history so finding links never reads an entity that may be drawing.
#[derive(Default)]
struct Known {
    root: Option<PathBuf>,
    web: Option<WebRemote>,
    /// Each word looked up: the whole id of the commit it names, or none.
    found: HashMap<String, Option<String>>,
}

impl Known {
    /// The whole id of the commit `word` names in the repository; looked up once.
    fn full(&mut self, word: &str) -> Option<String> {
        if let Some(found) = self.found.get(word) {
            return found.clone();
        }
        // Through the core's repository, which holds the git library (a feature links none of its own).
        let found = (self.root.as_deref())
            .and_then(|root| Repo::open(root).ok())
            .and_then(|repo| repo.resolve(word).ok())
            .map(|id| id.to_string());
        self.found.insert(word.to_owned(), found.clone());
        found
    }
}

/// The SHAs' links for the tab whose history this is: found in text, and what a commit's link is (its card).
pub(crate) fn links(history: &Entity<History>, cx: &mut App) -> (Pattern, Rc<dyn Kind>) {
    let known = Rc::new(RefCell::new(Known::default()));
    let keep = known.clone();
    let update = move |history: &Entity<History>, cx: &App| {
        let root = history.read(cx).root.clone();
        let mut known = keep.borrow_mut();
        if known.root != root {
            *known = Known {
                web: (root.as_deref())
                    .and_then(|r| Repo::open(r).ok())
                    .and_then(|r| r.web_remote()),
                root,
                found: HashMap::new(),
            };
        }
    };
    update(history, cx);
    cx.observe(history, move |history, cx| update(&history, cx))
        .detach();
    let find = known.clone();
    let pattern = Pattern {
        id: "commits.sha",
        order: 20,
        find: Rc::new(move |text, _| {
            let mut known = find.borrow_mut();
            let Some(web) = known.web.clone() else {
                return Vec::new();
            };
            (hex_words(text).into_iter())
                .filter_map(|range| {
                    let full = known.full(&text[range.clone()])?;
                    Some((range, web.commit(&full)))
                })
                .collect()
        }),
    };
    (pattern, Rc::new(Link(known, history.downgrade())))
}

/// A link to a commit of the open project.
struct Link(Rc<RefCell<Known>>, WeakEntity<History>);

impl Kind for Link {
    fn id(&self) -> &'static str {
        "branches.commit"
    }

    fn claim(&self, address: &str, _: &App) -> Option<Claim> {
        let known = self.0.borrow();
        claim_of(known.web.as_ref()?, &links::parse(address)?, address)
    }

    fn card(&self, address: &str, cx: &mut App) -> Option<AnyView> {
        let links::Target::Commit(sha) = links::parse(address)?.target else {
            return None;
        };
        let (root, web, id) = {
            let mut known = self.0.borrow_mut();
            let id = known.full(&sha)?;
            (known.root.clone()?, known.web.clone(), id)
        };
        let info = Repo::open(&root).ok()?.commit(id.parse().ok()?).ok()?;
        let card = self.1.upgrade()?.read(cx).card(info, web.as_ref());
        Some(crate::card::CommitCard::show(&card, cx))
    }
}

/// What `link`, written `address`, is, when it is a commit of project `web`.
fn claim_of(web: &WebRemote, link: &links::Link, address: &str) -> Option<Claim> {
    let links::Target::Commit(sha) = &link.target else {
        return None;
    };
    (link.base == web.base).then(|| Claim {
        name: sha[..sha.len().min(7)].to_owned(),
        icon: "commit",
        url: Some(address.to_owned()),
        site: Some(web.name().to_owned()),
        copy_name: true,
    })
}

/// The words of `text` that may be a commit's SHA: seven to forty hex digits, a digit among them, standing alone.
fn hex_words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    let close = |start: usize, end: usize, out: &mut Vec<Range<usize>>| {
        let word = &text[start..end];
        if (7..=40).contains(&word.len())
            && word
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && word.bytes().any(|b| b.is_ascii_digit())
        {
            out.push(start..end);
        }
    };
    for (i, c) in text.char_indices() {
        let part = c.is_alphanumeric() || c == '_';
        match (part, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                close(s, i, &mut out);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        close(s, text.len(), &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sha_is_a_word_of_hex_digits_alone() {
        let words = |text: &str| -> Vec<String> {
            (hex_words(text).into_iter())
                .map(|r| text[r].to_owned())
                .collect()
        };
        assert_eq!(
            words("Builds on e98ee07 and 1a2b3c4d5e6f, not deadbeef, abc1234x or c3a9"),
            ["e98ee07", "1a2b3c4d5e6f"]
        );
        assert_eq!(words("(e98ee07)."), ["e98ee07"]);
    }

    #[test]
    fn a_commits_link_is_claimed_for_its_own_project_alone() {
        let web = WebRemote {
            base: "https://gitlab.example.com/acme/app".to_owned(),
            github: false,
        };
        let claim = |url: &str| claim_of(&web, &links::parse(url)?, url);
        let found = claim("https://gitlab.example.com/acme/app/-/commit/1e0acc5f00").unwrap();
        assert_eq!(found.name, "1e0acc5");
        assert_eq!(found.open_in(), "Open in GitLab");
        assert!(claim("https://gitlab.example.com/acme/other/-/commit/1e0acc5f00").is_none());
        assert!(claim("https://gitlab.example.com/acme/app/-/merge_requests/412").is_none());
    }
}
