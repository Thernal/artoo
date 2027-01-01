//! Files of this computer named in a text: `/tmp/preview.png`, `~/notes/a.md:12`, `file:///tmp/a%20b.png`, a path of
//! the open project (`build/preview/Login.png`). Pure: which words may name a file and where each would be; whether
//! the file is there is asked by who draws them.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

/// A file a word names, and the line it names with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub path: PathBuf,
    pub line: Option<u32>,
}

/// The words of `text` that may name a file, by their bytes, in order and apart: each has a slash and no web address,
/// its brackets and the sentence's punctuation left out. A text that begins as a whole path does and has spaces is
/// one of them whole, before its words.
pub fn words(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let whole = text.trim();
    if is_local(whole) && whole.contains(' ') && !whole.contains('\n') {
        let at = text.len() - text.trim_start().len();
        found.push(at..at + whole.len());
    }
    let edge = |c: char| c.is_whitespace() || "<>\"'`|".contains(c);
    let mut from = 0;
    for (end, sep) in (text.char_indices().filter(|(_, c)| edge(*c))).chain([(text.len(), ' ')]) {
        let start = std::mem::replace(&mut from, end + sep.len_utf8()).min(end);
        let word = text[start..end].trim_start_matches(['(', '[', '{', '*']);
        let start = end - word.len();
        let word = &word[..ends(word)];
        let web = word.contains("://") && !word.starts_with("file://");
        if word.contains(['/', '\\']) && !web {
            found.push(start..start + word.len());
        }
    }
    found
}

/// How far `word` goes without the punctuation of its sentence, and without a bracket not opened in it.
fn ends(word: &str) -> usize {
    let mut end = word.len();
    while let Some(last) = word[..end].chars().next_back() {
        let unopened =
            |open: char| word[..end].matches(open).count() < word[..end].matches(last).count();
        let out = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '*' | '…' => true,
            ')' => unopened('('),
            ']' => unopened('['),
            '}' => unopened('{'),
            _ => false,
        };
        if !out {
            break;
        }
        end -= last.len_utf8();
    }
    end
}

/// Whether `text` is written as a path of this computer alone, never as an address on a host: a link to one that is
/// not there leads nowhere. (`/uploads/…` and `/group/project` are a host's.)
pub fn is_local(text: &str) -> bool {
    const ROOTS: [&str; 7] = [
        "file://",
        "~/",
        "/Users/",
        "/home/",
        "/tmp/",
        "/private/",
        "/var/folders/",
    ];
    ROOTS.iter().any(|r| text.starts_with(r)) || has_drive(text)
}

/// `C:\` or `C:/` at the start.
fn has_drive(text: &str) -> bool {
    matches!(text.as_bytes(), [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic())
}

/// The file `word` names: a whole path, one under `home` (`~/…`), a `file://` address, or a path inside `root`, each
/// with its line when it has one (`:12`, `:12:5`, `:12-20`, `#L12`). None for anything else, for a path that leaves
/// `root`, and for one on another computer, which is not asked for what a text says.
pub fn file(word: &str, root: Option<&Path>, home: Option<&Path>) -> Option<Named> {
    let decoded;
    let word = match word.strip_prefix("file://") {
        Some(rest) => {
            decoded = unescape(rest.strip_prefix("localhost").unwrap_or(rest))?;
            // `file:///C:/a`: the drive's own path.
            let path = (decoded.strip_prefix('/').filter(|p| has_drive(p))).unwrap_or(&decoded);
            // `file://host/a`: another computer's.
            if !path.starts_with('/') && !has_drive(path) {
                return None;
            }
            path
        }
        None => word,
    };
    let (path, line) = with_line(word);
    if path.contains('\0') || path.ends_with(['/', '\\']) {
        return None;
    }
    let elsewhere = ["//", "\\\\", "/net/"];
    let path = if elsewhere.iter().any(|e| path.starts_with(e)) {
        return None;
    } else if let Some(rest) = path.strip_prefix("~/") {
        home?.join(rest)
    } else if path.starts_with('/') || (cfg!(windows) && has_drive(path)) {
        PathBuf::from(path)
    } else {
        let inside = Path::new(path);
        let plain =
            (inside.components()).all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        if !plain || !path.contains('/') {
            return None;
        }
        root?.join(path.trim_start_matches("./"))
    };
    Some(Named { path, line })
}

/// A path and the line written after it.
fn with_line(word: &str) -> (&str, Option<u32>) {
    let number = |text: &str| -> Option<u32> {
        let first = text.split('-').next()?;
        let rest = &text[first.len()..];
        let plain = rest
            .chars()
            .all(|c| c == '-' || c == 'L' || c.is_ascii_digit());
        first.parse().ok().filter(|n| *n > 0 && plain)
    };
    if let Some((path, line)) = word.rsplit_once("#L")
        && let Some(line) = number(line)
    {
        return (path, Some(line));
    }
    let Some((path, last)) = word.rsplit_once(':') else {
        return (word, None);
    };
    let Some(last) = number(last) else {
        return (word, None);
    };
    // `path:line:column`.
    match path.rsplit_once(':') {
        Some((before, line)) if number(line).is_some() => (before, number(line)),
        _ => (path, Some(last)),
    }
}

/// `%xx` read as the bytes they stand for; none when one is broken.
pub fn unescape(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'%' => {
                let digit = |b: u8| (b as char).to_digit(16);
                let (high, low) = (bytes.next()?, bytes.next()?);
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

    fn found(text: &str) -> Vec<&str> {
        words(text).into_iter().map(|r| &text[r]).collect()
    }

    fn named(word: &str) -> Option<(String, Option<u32>)> {
        let n = file(word, Some(Path::new("/p")), Some(Path::new("/h")))?;
        Some((n.path.to_string_lossy().replace('\\', "/"), n.line))
    }

    #[test]
    fn a_word_with_a_slash_may_name_a_file_and_an_address_does_not() {
        assert_eq!(
            found(
                "See /tmp/a.png, (build/b.png). **~/c.md:12** and/or https://x.example/d.png; file:///e.png!"
            ),
            [
                "/tmp/a.png",
                "build/b.png",
                "~/c.md:12",
                "and/or",
                "file:///e.png"
            ]
        );
        assert_eq!(found("no path here. a.png"), Vec::<&str>::new());
        assert_eq!(
            found("ö/ü.png — /tmp/x(1).png)"),
            ["ö/ü.png", "/tmp/x(1).png"]
        );
    }

    #[test]
    fn a_path_with_spaces_is_one_when_the_text_is_it_alone() {
        assert_eq!(
            found("/Users/me/My Notes/a.png")[0],
            "/Users/me/My Notes/a.png"
        );
        assert_eq!(found("/tmp/a.png\nand more"), ["/tmp/a.png"]);
    }

    #[test]
    fn a_word_is_a_file_with_its_line() {
        let at = |path: &str, line| Some((path.to_owned(), line));
        assert_eq!(named("/tmp/a.png"), at("/tmp/a.png", None));
        assert_eq!(named("~/a.md:12"), at("/h/a.md", Some(12)));
        assert_eq!(named("./src/a.rs:12:5"), at("/p/src/a.rs", Some(12)));
        assert_eq!(named("src/a.rs:12-20"), at("/p/src/a.rs", Some(12)));
        assert_eq!(named("src/a.rs#L7-L9"), at("/p/src/a.rs", Some(7)));
        assert_eq!(named("file:///tmp/a%20b.png"), at("/tmp/a b.png", None));
        assert_eq!(named("src/a:b"), at("/p/src/a:b", None));
    }

    #[test]
    fn a_path_out_of_the_project_or_on_another_computer_is_none() {
        for word in [
            "../a.png",
            "src/../../a.png",
            "//host/share/a.png",
            "\\\\host\\share\\a.png",
            "file://host/a.png",
            "/net/host/a.png",
            "src/",
            "a.png",
        ] {
            assert_eq!(named(word), None, "{word}");
        }
    }

    #[test]
    fn a_path_of_this_computer_is_told_from_a_hosts() {
        assert!(is_local("/Users/me/a.png") && is_local("~/a.png") && is_local("C:\\a.png"));
        assert!(!is_local("/uploads/1/a.png") && !is_local("https://x.example/tmp/a.png"));
    }
}
