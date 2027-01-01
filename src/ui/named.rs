//! The files of this computer a text names (`artoo_core::named`): a comment's `/tmp/preview.png`, an agent's
//! `build/preview/Login.png`. One that is there is a link, wherever the tab draws the text; one that is not stays the
//! words it is. The disk is asked aside, never while drawing: a word is plain until its file is known to be there.
//! A click shows the file and runs nothing: a picture whole in the viewer, any other file in Code, at its line.

use super::Workspace;
use super::menu::{Act, Entry};
use artoo_core::named::{self, Named};
use artoo_images_api::{Image, Picture, Viewer};
use artoo_ui_kit::markdown::FILE_SCHEME;
use artoo_ui_kit::menu::Lead;
use artoo_ui_kit::theme;
use gpui::{App, Context, Pixels, Point};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long what was seen of a file holds: a text drawn later asks again.
const HOLDS: Duration = Duration::from_secs(3);
/// The files remembered; past it all are forgotten, and asked again as they are drawn.
const KEPT: usize = 4096;
/// The largest picture shown.
const LARGEST: u64 = 64 * 1024 * 1024;

/// What was seen of a file, and when it was asked.
#[derive(Clone, Copy)]
struct Seen {
    there: bool,
    asked: Instant,
}

thread_local! {
    static SEEN: RefCell<HashMap<PathBuf, Seen>> = RefCell::new(HashMap::new());
}

/// Whether `path` is a file, as last seen; asked again aside when that is old, the windows drawn again when it
/// changed.
fn there(path: &Path, cx: &App) -> bool {
    let seen = SEEN.with_borrow(|seen| seen.get(path).copied());
    if let Some(seen) = seen
        && seen.asked.elapsed() < HOLDS
    {
        return seen.there;
    }
    let was = seen.is_some_and(|s| s.there);
    SEEN.with_borrow_mut(|seen| {
        if seen.len() >= KEPT {
            seen.clear();
        }
        let asked = Instant::now();
        seen.insert(path.to_path_buf(), Seen { there: was, asked });
    });
    let path = path.to_path_buf();
    cx.spawn(async move |cx| {
        let asked = path.clone();
        let is = (cx.background_executor())
            .spawn(async move { asked.is_file() })
            .await;
        if is != was {
            SEEN.with_borrow_mut(|seen| {
                if let Some(seen) = seen.get_mut(&path) {
                    seen.there = is;
                }
            });
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
    was
}

/// The links of `text` to files that are there, those of project `root` by their paths in it too.
pub(super) fn find(text: &str, root: Option<&Path>, cx: &App) -> Vec<(Range<usize>, String)> {
    let home = std::env::home_dir();
    let mut found: Vec<(Range<usize>, String)> = Vec::new();
    for range in named::words(text) {
        // Inside a path with spaces found whole.
        if found.last().is_some_and(|(r, _)| range.start < r.end) {
            continue;
        }
        if let Some(file) = named::file(&text[range.clone()], root, home.as_deref())
            && there(&file.path, cx)
        {
            found.push((range, address(&file)));
        }
    }
    found
}

fn address(file: &Named) -> String {
    let line = file.line.map(|l| l.to_string()).unwrap_or_default();
    format!("{FILE_SCHEME}{line}:{}", file.path.to_string_lossy())
}

/// The file a link's address leads to; none for any other link.
pub(super) fn read(address: &str) -> Option<Named> {
    let (line, path) = address.strip_prefix(FILE_SCHEME)?.split_once(':')?;
    Some(Named {
        path: path.into(),
        line: line.parse().ok(),
    })
}

/// How a picture is read, by its file's extension; none for a file that is no picture.
fn picture_format(path: &Path) -> Option<gpui::ImageFormat> {
    use gpui::ImageFormat as F;
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => F::Png,
        "jpg" | "jpeg" => F::Jpeg,
        "webp" => F::Webp,
        "gif" => F::Gif,
        "svg" => F::Svg,
        "bmp" => F::Bmp,
        "tif" | "tiff" => F::Tiff,
        "ico" => F::Ico,
        _ => return None,
    })
}

/// What was read of a file clicked.
enum Shown {
    Gone,
    Picture(Arc<gpui::Image>),
    File,
}

fn look(path: &Path) -> Shown {
    let Some(about) = path.metadata().ok().filter(std::fs::Metadata::is_file) else {
        return Shown::Gone;
    };
    let Some(format) = picture_format(path).filter(|_| about.len() <= LARGEST) else {
        return Shown::File;
    };
    match std::fs::read(path) {
        Ok(bytes) => Shown::Picture(Arc::new(gpui::Image::from_bytes(format, bytes))),
        Err(_) => Shown::File,
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl Workspace {
    /// A named file clicked: shown, once it is read.
    pub(super) fn open_named(&mut self, file: Named, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let path = file.path.clone();
            let shown = (cx.background_executor())
                .spawn(async move { look(&path) })
                .await;
            this.update(cx, |this, cx| this.show_named(file, shown, cx))
                .ok();
        })
        .detach();
    }

    fn show_named(&mut self, file: Named, shown: Shown, cx: &mut Context<Self>) {
        let name = name(&file.path);
        match (shown, self.services.get::<Rc<dyn Viewer>>()) {
            (Shown::Gone, _) => {
                SEEN.with_borrow_mut(|seen| seen.remove(&file.path));
                self.toast_info(format!("{name} is not there any more").into(), cx);
            }
            (Shown::Picture(picture), Some(viewer)) => {
                let image = Image {
                    key: file.path.to_string_lossy().into_owned(),
                    name,
                    picture: Picture::Decoded(picture),
                    added: None,
                    source: None,
                };
                // The viewer draws over the tab: after this update.
                cx.defer(move |cx| viewer.open(vec![image], 0, cx));
            }
            // A tab with no project has no Code: where the file is.
            _ if self.root.is_none() => cx.reveal_path(&file.path),
            _ => {
                let inside = (self.root.as_deref())
                    .and_then(|root| file.path.strip_prefix(root).ok())
                    .map(|p| p.to_string_lossy().replace('\\', "/"));
                let path = inside.unwrap_or_else(|| file.path.to_string_lossy().into_owned());
                self.open_on_disk(path, file.line, cx);
            }
        }
    }

    /// A named file right-clicked: what opens it, where it is, its path.
    pub(super) fn named_menu(&mut self, file: Named, at: Point<Pixels>, cx: &mut Context<Self>) {
        let glyph = |name| Lead::Icon(name, theme::muted());
        let (path, shown) = (file.path.clone(), file.clone());
        let entries = vec![
            Entry::new(
                format!("Open {}", name(&file.path)),
                Act::new(move |this, _, cx| this.open_named(shown.clone(), cx)),
            )
            .lead(glyph("file")),
            Entry::new(
                artoo_ui_kit::controls::REVEAL,
                Act::new(move |_, _, cx| cx.reveal_path(&path)),
            )
            .lead(glyph("folder")),
            Entry::new(
                "Copy path",
                Act::copy_said(
                    file.path.to_string_lossy().into_owned(),
                    "The path".to_owned(),
                ),
            )
            .lead(glyph("copy")),
        ];
        self.open_wide(at, vec![entries], 210., cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_file_is_a_link_once_it_is_seen_and_words_again_once_it_is_gone() {
        let dir = std::env::temp_dir().join(format!("artoo-named-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("out")).unwrap();
        let picture = dir.join("out/shot.png");
        std::fs::write(&picture, b"x").unwrap();
        let text = "See out/shot.png and out/none.png";
        let cx = gpui::TestAppContext::single();
        // Asked as it is drawn: words yet.
        assert!(cx.update(|cx| find(text, Some(&dir), cx)).is_empty());
        cx.run_until_parked();
        let found = cx.update(|cx| find(text, Some(&dir), cx));
        assert_eq!(found.len(), 1);
        assert_eq!(&text[found[0].0.clone()], "out/shot.png");
        assert_eq!(read(&found[0].1).unwrap().path, picture);
        assert!(matches!(look(&picture), Shown::Picture(_)));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(look(&picture), Shown::Gone));
        // Old: asked again.
        SEEN.with_borrow_mut(|seen| {
            for seen in seen.values_mut() {
                seen.asked -= HOLDS;
            }
        });
        cx.update(|cx| find(text, Some(&dir), cx));
        cx.run_until_parked();
        assert!(cx.update(|cx| find(text, Some(&dir), cx)).is_empty());
    }

    #[test]
    fn an_address_keeps_its_line() {
        let file = Named {
            path: "/tmp/a:b.rs".into(),
            line: Some(12),
        };
        assert_eq!(read(&address(&file)), Some(file));
        assert_eq!(read("https://x.example"), None);
    }
}
