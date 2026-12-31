//! An address of a place in Artoo, as a link: `artoo://github.com/o/r/-/requests.request?number=398#file=src/a.rs&line=12`.
//!
//! - **The project** is its page on the host without the scheme, so the same link works for everyone who has the
//!   repository; one with no host is its folder (`artoo:///Users/me/notes`), on this computer alone.
//! - **The page** after `/-/` is a route (`artoo_core::route`): its kind, its fields as a query. Any kind of page has
//!   one, a plugin's too, and a plugin's spot is a field of its own route (`tasks.issue?key=PAY-412&para=4`).
//! - **The spot** after `#` is a file of its diff, a line of it and its side (`old` the removed one), or a note.
//!
//! Where one leads is `Workspace::open_address` (`ui/address.rs`), whoever hands it: a link in a text, ⌘K, an agent, the
//! `artoo` command, the system (`crate::scheme`).

use artoo_core::route::Route;
use serde_json::Value;
use std::path::PathBuf;

pub const SCHEME: &str = "artoo://";

#[derive(Clone, Debug, PartialEq)]
pub enum Project {
    /// `github.com/o/r`: its page on its host.
    Host(String),
    /// A folder of this computer, for a project with no host.
    Folder(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    /// A file, at a line when one is named, on the removed side when `old`.
    Line {
        path: String,
        line: Option<u32>,
        old: bool,
    },
    /// A comment of a merge request's discussions.
    Note(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub project: Project,
    /// None: the project alone.
    pub route: Option<Route>,
    pub spot: Option<Spot>,
}

impl Project {
    /// The project whose page on its host is `base` (`WebRemote::base`).
    pub fn on_host(base: &str) -> Self {
        Self::Host(no_scheme(base).to_owned())
    }

    /// Whether its page on its host is `base`.
    pub fn is_on(&self, base: &str) -> bool {
        matches!(self, Self::Host(at) if at.eq_ignore_ascii_case(no_scheme(base)))
    }

    /// How a message names it: `o/r`, a folder's name.
    pub fn said(&self) -> String {
        match self {
            Self::Host(at) => at.split_once('/').map_or(at.as_str(), |(_, p)| p).into(),
            Self::Folder(at) => (at.file_name())
                .map_or_else(|| at.display().to_string(), |n| n.to_string_lossy().into()),
        }
    }
}

fn no_scheme(base: &str) -> &str {
    base.split_once("://").map_or(base, |(_, rest)| rest)
}

impl Address {
    /// `text` as an address; none for what is not one.
    pub fn parse(text: &str) -> Option<Self> {
        let rest = text.trim();
        let scheme = rest.get(..SCHEME.len())?;
        if !scheme.eq_ignore_ascii_case(SCHEME) {
            return None;
        }
        let rest = &rest[SCHEME.len()..];
        let (rest, spot) = match rest.split_once('#') {
            Some((rest, spot)) => (rest, spot_of(spot)),
            None => (rest, None),
        };
        let (project, page) = match rest.split_once("/-/") {
            Some((project, page)) => (project, Some(page)),
            None => (rest, None),
        };
        let route = match page {
            Some(page) => Some(route_of(page)?),
            None => None,
        };
        let project = decode(project.trim_end_matches('/'))?;
        let project = match project.strip_prefix('/') {
            // `/C:/work`: a drive's folder.
            Some(at) if at.as_bytes().get(1) == Some(&b':') => Project::Folder(at.into()),
            Some(_) => Project::Folder(project.into()),
            None if project.contains('/') => Project::Host(project),
            None => return None,
        };
        Some(Self {
            project,
            route,
            spot,
        })
    }

    /// As a link.
    pub fn text(&self) -> String {
        let mut out = SCHEME.to_owned();
        match &self.project {
            Project::Host(at) => out.push_str(&encode(at)),
            Project::Folder(at) => {
                let at = at.display().to_string().replace('\\', "/");
                if !at.starts_with('/') {
                    out.push('/');
                }
                out.push_str(&encode(&at));
            }
        }
        if let Some(route) = &self.route {
            out.push_str("/-/");
            out.push_str(&route.kind);
            let fields = fields_of(&route.args);
            if !fields.is_empty() {
                out.push('?');
                out.push_str(&fields.join("&"));
            }
        }
        match &self.spot {
            Some(Spot::Note(id)) => out.push_str(&format!("#note={id}")),
            Some(Spot::Line { path, line, old }) => {
                out.push_str(&format!("#file={}", encode(path)));
                if let Some(line) = line {
                    out.push_str(&format!("&line={line}"));
                }
                if *old {
                    out.push_str("&old");
                }
            }
            None => {}
        }
        out
    }
}

/// Whether `path` stays inside the project it is of: an address comes from anywhere.
pub fn inside(path: &str) -> bool {
    let path = std::path::Path::new(path);
    path.components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// `requests.request?number=398` as a route, its fields in the order they stand.
fn route_of(page: &str) -> Option<Route> {
    let (kind, query) = page.split_once('?').unwrap_or((page, ""));
    let mut fields = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=')?;
        let value = decode(value)?;
        // A number or a yes as itself; anything else is a string, which one that reads as either is quoted to say.
        let value = match serde_json::from_str::<Value>(&value) {
            Ok(value) => value,
            Err(_) => Value::String(value),
        };
        fields.push(format!("{}:{value}", Value::String(decode(key)?)));
    }
    Route::parse(&format!("{kind}{{{}}}", fields.join(",")))
}

/// The fields of a route's `args`, each as a query has it, in their order.
fn fields_of(args: &str) -> Vec<String> {
    let Ok(Value::Object(fields)) = serde_json::from_str(args) else {
        return Vec::new();
    };
    let mut fields: Vec<(String, Value)> = fields.into_iter().collect();
    // The map sorts them; a route is compared by its text, so they keep the order it has them in.
    fields.sort_by_key(|(key, _)| args.find(&format!("{}:", Value::String(key.clone()))));
    (fields.into_iter())
        .map(|(key, value)| {
            let value = match value {
                Value::String(s) if serde_json::from_str::<Value>(&s).is_err() => s,
                value => value.to_string(),
            };
            format!("{}={}", encode(&key), encode(&value))
        })
        .collect()
}

fn spot_of(text: &str) -> Option<Spot> {
    let (mut path, mut line, mut old) = (None, None, false);
    for pair in text.split('&') {
        match pair.split_once('=').unwrap_or((pair, "")) {
            ("note", id) => return id.parse().ok().map(Spot::Note),
            ("file", at) => path = decode(at),
            ("line", n) => line = n.parse().ok().filter(|n| *n > 0),
            ("old", _) => old = true,
            _ => {}
        }
    }
    path.map(|path| Spot::Line { path, line, old })
}

/// `text` with everything a link may not hold as itself written `%2F`'s way.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => out.push(byte as char),
            b'-' | b'.' | b'_' | b'~' | b'/' | b':' | b'@' | b',' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'%' => {
                let (high, low) = (bytes.next()?, bytes.next()?);
                let digit = |b: u8| (b as char).to_digit(16);
                (digit(high)? * 16 + digit(low)?) as u8
            }
            byte => byte,
        });
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_branches_api::{BranchRoute, CompareRoute, WorkingTreeRoute};
    use artoo_code_api::FileRoute;
    use artoo_core::route::Place;
    use artoo_requests_api::RequestRoute;

    fn on(route: Route, spot: Option<Spot>) -> Address {
        Address {
            project: Project::on_host("https://github.com/o/r"),
            route: Some(route),
            spot,
        }
    }

    #[test]
    fn every_page_comes_back_from_its_link() {
        let line = |path: &str, line, old| {
            Some(Spot::Line {
                path: path.into(),
                line,
                old,
            })
        };
        let compare = CompareRoute {
            base: "main".into(),
            // Reads as a number: stays a string.
            base_commit: "1234567".into(),
            head: "feat/x&y=1 #2".into(),
            head_commit: "12e4".into(),
            since: true,
        };
        let refname = "refs/heads/feat/ödəniş".to_owned();
        let plugin = Route::parse(r#"tasks.issue{"key":"PAY-412","para":4}"#).unwrap();
        for (address, text) in [
            (
                on(
                    RequestRoute { number: 398 }.route(),
                    line("src/a.rs", Some(12), true),
                ),
                "artoo://github.com/o/r/-/requests.request?number=398#file=src/a.rs&line=12&old",
            ),
            (
                on(RequestRoute { number: 398 }.route(), Some(Spot::Note(77))),
                "artoo://github.com/o/r/-/requests.request?number=398#note=77",
            ),
            (
                on(WorkingTreeRoute {}.route(), None),
                "artoo://github.com/o/r/-/branches.working-tree",
            ),
            (
                on(BranchRoute { refname }.route(), None),
                "artoo://github.com/o/r/-/branches.branch?refname=refs/heads/feat/%C3%B6d%C9%99ni%C5%9F",
            ),
            (
                on(compare.route(), line("a b.kt", None, false)),
                "artoo://github.com/o/r/-/branches.compare?base=main&base_commit=%221234567%22&head=feat/x%26y%3D1%20%232&head_commit=%2212e4%22&since=true#file=a%20b.kt",
            ),
            (
                on(plugin, None),
                "artoo://github.com/o/r/-/tasks.issue?key=PAY-412&para=4",
            ),
        ] {
            assert_eq!(address.text(), text);
            assert_eq!(Address::parse(text), Some(address));
        }
    }

    #[test]
    fn a_project_is_its_page_on_the_host_or_its_folder() {
        let a = Address::parse("artoo://git.example.com:8443/g/sub/p").unwrap();
        assert!(a.project.is_on("https://git.example.com:8443/g/sub/p"));
        assert!(!a.project.is_on("https://git.example.com/g/sub/p"));
        assert_eq!((a.route, a.project.said()), (None, "g/sub/p".into()));
        let file = FileRoute {
            path: "a.md".into(),
        };
        let local = Address {
            project: Project::Folder("/Users/me/my notes".into()),
            route: Some(file.route()),
            spot: None,
        };
        let text = "artoo:///Users/me/my%20notes/-/code.file?path=a.md";
        assert_eq!(local.text(), text);
        assert_eq!(Address::parse(text), Some(local));
        let drive = Address::parse("artoo:///C:/work/p").unwrap();
        assert_eq!(drive.project, Project::Folder("C:/work/p".into()));
        assert_eq!(drive.text(), "artoo:///C:/work/p");
    }

    #[test]
    fn what_is_no_address_is_none() {
        for text in [
            "https://github.com/o/r",
            "artoo://",
            "artoo://github.com",
            "artoo://github.com/o/r/-/",
            "artoo://github.com/o/r/-/Bad Kind?x=1",
            "artoo://github.com/o/r/-/requests.request?number",
            "artoo://github.com/%zz/r",
            "ünvan",
        ] {
            assert_eq!(Address::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_path_out_of_the_project_is_not_inside_it() {
        assert!(inside("src/a.rs"));
        for path in ["../a", "/etc/passwd", "src/../../a"] {
            assert!(!inside(path), "{path}");
        }
    }
}
