//! Files a module or a plugin opens (the owner, 2026-12-22: a registry of what opens a file, so a plugin may show
//! one Code cannot — a Lottie animation, a font, a database).
//!
//! An opener says which files it shows (`Opener::claims`: by the file's path and its first bytes) and draws one as
//! the file's page (`Opener::open`), in Code's file page under its head, in place of the text or of the page that
//! says a file cannot be read. The first one added that claims a file opens it; one nobody claims stays Code's, as it
//! was. A plugin adds its own in its `install` (`add`).

use gpui::{AnyView, App, Global, SharedString};
use std::path::Path;
use std::rc::Rc;

/// How many of a file's first bytes an opener is shown to claim it by (`Opener::claims`).
pub const HEAD: usize = 512;

/// What opens a kind of file.
pub trait Opener {
    /// Its id, for the log and the tests: `lottie.player`.
    fn id(&self) -> &'static str;

    /// What it is called where it is named: `Lottie`.
    fn name(&self) -> SharedString;

    /// Whether it shows the file at `path` (where it is on the disk), by its name or by its first bytes (`head`, at
    /// most `HEAD`; fewer for a shorter file).
    fn claims(&self, path: &Path, head: &[u8]) -> bool;

    /// The file's page: a view of its own, which reads the file at `path` itself. Made once each time the file is
    /// opened; dropped once another is shown.
    fn open(&self, path: &Path, cx: &mut App) -> AnyView;
}

#[derive(Default)]
struct Openers(Vec<Rc<dyn Opener>>);

impl Global for Openers {}

/// Offers an opener to every tab (a plugin's `install`): it opens what it claims and no opener added before it does.
pub fn add(cx: &mut App, opener: Rc<dyn Opener>) {
    cx.default_global::<Openers>().0.push(opener);
}

/// Who opens the file at `path`, its first bytes `head`: the first opener added that claims it. None: Code shows it.
pub fn of(cx: &App, path: &Path, head: &[u8]) -> Option<Rc<dyn Opener>> {
    let openers = cx.try_global::<Openers>()?;
    (openers.0.iter()).find(|o| o.claims(path, head)).cloned()
}

/// The first `HEAD` bytes of the file at `path`, for `of`; none when it cannot be read.
pub fn head_of(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut head = Vec::with_capacity(HEAD);
    std::fs::File::open(path)
        .ok()?
        .take(HEAD as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lottie;

    impl Opener for Lottie {
        fn id(&self) -> &'static str {
            "lottie.player"
        }
        fn name(&self) -> SharedString {
            "Lottie".into()
        }
        fn claims(&self, path: &Path, head: &[u8]) -> bool {
            path.extension().is_some_and(|e| e == "lottie") || head.starts_with(b"{\"v\":")
        }
        fn open(&self, _path: &Path, _cx: &mut App) -> AnyView {
            unreachable!("not opened in the test")
        }
    }

    #[test]
    fn the_first_opener_that_claims_a_file_opens_it_and_nobody_leaves_it_to_code() {
        gpui::TestAppContext::single().update(|cx| {
            assert!(of(cx, Path::new("/a/b.lottie"), b"").is_none());
            add(cx, Rc::new(Lottie));
            let by_name = of(cx, Path::new("/a/b.lottie"), b"PK");
            assert_eq!(by_name.map(|o| o.id()), Some("lottie.player"));
            let by_head = of(cx, Path::new("/a/anim.json"), b"{\"v\":\"5.7\"}");
            assert_eq!(by_head.map(|o| o.id()), Some("lottie.player"));
            assert!(of(cx, Path::new("/a/README.md"), b"# Hi").is_none());
        });
    }

    #[test]
    fn a_files_head_is_its_first_bytes_and_a_missing_file_has_none() {
        let dir = std::env::temp_dir().join(format!("artoo-openers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("big.bin");
        std::fs::write(&file, vec![7u8; HEAD * 2]).unwrap();
        assert_eq!(head_of(&file).map(|h| h.len()), Some(HEAD));
        assert!(head_of(&dir.join("none")).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
