//! Open in (#78): what the page shows — Code's file or folder, else the diff's file — in the app it
//! belongs to, named on the button: a text file in your editor at its line, an image or a PDF in
//! Preview, anything else in the app the system opens it with, a folder in your editor. ▾ lists
//! the other apps, Reveal in Finder, Copy path, and "Always open .kt files in …", a choice kept per
//! extension in `open-with.txt`. ⌥⌘O opens, ⌥⌘R reveals.

use super::menu::{Act, Entry};
use super::nav::Page;
use super::spaces::CODE;
use super::{Workspace, icons, px, theme};
use crate::editor::{self, Editor};
use crate::files::binary;
use crate::platform;
use gpui::{AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, div, prelude::*};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const FILE: &str = "open-with.txt";

use artoo_ui_kit::controls::REVEAL;
use artoo_ui_kit::hover::Hover;

/// An app a file opens in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum App {
    /// One of the editors Artoo opens at a line.
    Editor(Editor),
    /// Any other, by name and where it is.
    Other { name: String, path: PathBuf },
    /// What the system opens it with, where the system does not name it (Windows, Linux).
    Default,
}

impl App {
    pub fn name(&self) -> String {
        match self {
            App::Editor(e) => e.label.to_owned(),
            App::Other { name, .. } => name.clone(),
            App::Default => "the default app".to_owned(),
        }
    }

    /// As `open-with.txt` writes it.
    fn key(&self) -> String {
        match self {
            App::Editor(e) => format!("editor:{}", e.key),
            App::Other { name, path } => format!("app:{name}\t{}", path.display()),
            App::Default => "default".to_owned(),
        }
    }

    /// `text` as `open-with.txt` wrote it, its editor one of `editors`.
    fn parse(text: &str, editors: &[Editor]) -> Option<App> {
        if text == "default" {
            return Some(App::Default);
        }
        if let Some(key) = text.strip_prefix("editor:") {
            return editor::find(key, editors).map(App::Editor);
        }
        let (name, path) = text.strip_prefix("app:")?.split_once('\t')?;
        Some(App::Other {
            name: name.to_owned(),
            path: PathBuf::from(path),
        })
    }

    /// Still here to open things.
    fn installed(&self) -> bool {
        match self {
            App::Editor(e) => e.installed(),
            App::Other { path, .. } => path.exists(),
            App::Default => true,
        }
    }

    /// Opens `path` at `line` where the app can.
    fn open(&self, path: &Path, line: u32) -> Result<(), String> {
        match self {
            App::Editor(e) => e.open(path, line),
            App::Other { name, path: app } => platform::open_with(path, Some(app))
                .map_err(|e| format!("Could not open it in {name}: {e}")),
            App::Default => {
                platform::open_with(path, None).map_err(|e| format!("Could not open it: {e}"))
            }
        }
    }
}

/// What kind of thing a target is, as the rule reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Text,
    /// An image or a PDF.
    Picture,
    Other,
}

/// The app `kind` opens in: the one kept for its extension while it is there, else a folder or a
/// text file in the editor, a picture in Preview, anything else in the system's default; failing
/// those, the system's default. None: nothing opens it, the button asks.
pub fn rule(
    kind: Kind,
    kept: Option<App>,
    editor: Option<Editor>,
    preview: Option<PathBuf>,
    default: Option<App>,
) -> Option<App> {
    let preview = preview.map(|path| App::Other {
        name: "Preview".to_owned(),
        path,
    });
    kept.or(match kind {
        Kind::Folder | Kind::Text => editor.map(App::Editor).or(default),
        Kind::Picture => preview.or(default),
        Kind::Other => default,
    })
}

/// The kind of `path`: a folder, a picture by its extension, else text when its start has no NUL.
fn kind_of(path: &Path) -> Kind {
    if path.is_dir() {
        return Kind::Folder;
    }
    let name = path.to_string_lossy();
    if crate::git::ImageKind::of(&name).is_some() || name.to_lowercase().ends_with(".pdf") {
        return Kind::Picture;
    }
    let mut head = [0u8; 8000];
    let read = std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
        .unwrap_or(0);
    if binary(&head[..read]) {
        Kind::Other
    } else {
        Kind::Text
    }
}

/// `path`'s extension as the kept choices are: lower case, with no dot.
fn extension(path: &Path) -> Option<String> {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| !e.is_empty())
}

/// The kept choices, by extension; a choice of an editor not among `editors` is dropped.
pub fn load(editors: &[Editor]) -> HashMap<String, App> {
    crate::storage::read(FILE)
        .lines()
        .filter_map(|l| {
            let (ext, app) = l.split_once('\t')?;
            Some((ext.to_owned(), App::parse(app, editors)?))
        })
        .collect()
}

fn save(choices: &HashMap<String, App>) {
    let mut lines: Vec<String> = choices
        .iter()
        .map(|(ext, app)| format!("{ext}\t{}", app.key()))
        .collect();
    lines.sort();
    crate::storage::save(FILE, lines.join("\n") + "\n");
}

/// The app the button names for a path, as last worked out: the rule reads the disk and asks the
/// system, so not on every frame. And the app last picked in the ▾, which the path keeps for the
/// session — what "Always open" then keeps for its extension.
#[derive(Default)]
pub struct Cache {
    named: std::cell::RefCell<Option<Named>>,
    picked: Option<(PathBuf, App)>,
}

/// The bar's Open in, as `Placed` keeps where it stands: its ▾ hangs under it.
const BUTTON: &str = "bar-open-in";

/// A path, the editor chosen in Settings then, and the app the rule named.
type Named = (PathBuf, Option<String>, Option<App>);

impl Workspace {
    /// What the page shows, to open, and at which line: Code's file at the top line shown, or its
    /// folder; a diff's file at its change.
    pub(super) fn open_target(&self, cx: &gpui::App) -> Option<(PathBuf, u32)> {
        let root = self.root.clone()?;
        match (self.nav.space, self.shown_page()) {
            (CODE, Some(Page::File(path))) => {
                let line = self.file_top_line(&path, cx);
                Some((root.join(path), line))
            }
            (CODE, Some(Page::Folder(path))) => Some((root.join(path), 1)),
            (CODE, _) => Some((root, 1)),
            // A page showing a diff: not a request's Overview or Commits.
            (_, Some(_))
                if matches!(self.page_tab(cx), None | Some(super::nav::Section::Changes)) =>
            {
                let line = self.rv().change_line(cx).unwrap_or(1);
                Some((root.join(self.current_path(cx)?), line))
            }
            _ => None,
        }
    }

    /// The editor files open in: the one chosen in Settings while it is installed, else the first
    /// installed.
    pub(super) fn editor(&self, cx: &gpui::App) -> Option<Editor> {
        editor::pick(
            self.settings.editor.as_deref(),
            artoo_shell_api::editors(cx),
        )
    }

    /// The app `path` opens in: the one picked for it in the ▾, else by the rule.
    pub(super) fn open_app(&self, path: &Path, cx: &gpui::App) -> Option<App> {
        if let Some((at, app)) = &self.open_cache.picked
            && at == path
        {
            return Some(app.clone());
        }
        let chosen = self.settings.editor.clone();
        if let Some((at, editor, app)) = self.open_cache.named.borrow().as_ref()
            && at == path
            && *editor == chosen
        {
            return app.clone();
        }
        let kind = kind_of(path);
        let kept = extension(path)
            .filter(|_| kind != Kind::Folder)
            .and_then(|ext| self.open_with.get(&ext).cloned())
            .filter(App::installed);
        let default = if !platform::NAMES_APPS {
            Some(App::Default)
        } else if kind == Kind::Folder {
            None
        } else {
            platform::apps_for(path)
                .into_iter()
                .next()
                .map(|(name, path)| App::Other { name, path })
        };
        let app = rule(kind, kept, self.editor(cx), platform::preview(), default);
        *self.open_cache.named.borrow_mut() = Some((path.to_owned(), chosen, app.clone()));
        app
    }

    /// ⌥⌘O: the page's file or folder in its app; with none, it says to choose one.
    pub(super) fn open_in(&mut self, cx: &mut Context<Self>) {
        let Some((path, line)) = self.open_target(cx) else {
            return;
        };
        match self.open_app(&path, cx) {
            Some(app) => self.error = app.open(&path, line).err().map(Into::into),
            None => {
                self.error =
                    Some("Nothing here opens this file. Choose an app in Open in’s ▾.".into())
            }
        }
        cx.notify();
    }

    /// ⌥⌘R: the page's file or folder in Finder.
    pub(super) fn reveal_target(&mut self, cx: &mut Context<Self>) {
        if let Some((path, _)) = self.open_target(cx) {
            cx.reveal_path(&path);
        }
    }

    /// Open in's ▾ under the bar's button, its right edge on the button's (The Design's 191); at `at`, the button's
    /// place not known yet.
    pub(super) fn open_in_menu_here(
        &mut self,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let at = self.open_in_hangs().unwrap_or(at);
        self.open_in_menu(at, cx);
        // The ▾ lit while it is open.
        cx.notify();
    }

    /// Where Open in's ▾ hangs from: 4 under the button, its right edge on the button's.
    fn open_in_hangs(&self) -> Option<gpui::Point<gpui::Pixels>> {
        self.placed.under_end(BUTTON, super::menu::WIDTH)
    }

    /// Open in's ▾ (The Design's 191): `Open the folder with` (or the file), the apps that open it, each with its
    /// glyph, the current one ticked at the row's end; Reveal in Finder, Copy path and what features add; the choice to
    /// keep for its extension; Editor settings.
    pub(super) fn open_in_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let Some((path, _)) = self.open_target(cx) else {
            return;
        };
        let now = self.open_app(&path, cx);
        let kind = kind_of(&path);
        let editors = artoo_shell_api::editors(cx);
        let yours = self.editor(cx);
        let mut apps: Vec<(App, Option<(&'static str, &'static str)>)> = Vec::new();
        if matches!(kind, Kind::Text | Kind::Folder) {
            apps.extend(editors.iter().copied().filter(|e| e.installed()).map(|e| {
                (
                    App::Editor(e),
                    if Some(e) == yours {
                        Some(("user-check", "Your editor"))
                    } else {
                        None
                    },
                )
            }));
        }
        if kind != Kind::Folder {
            if !platform::NAMES_APPS {
                apps.push((App::Default, None));
            }
            for (n, (name, at)) in platform::apps_for(&path).into_iter().enumerate() {
                // An editor the system lists is the one above, which opens at the line.
                let editor = editors.iter().any(|e| e.bundle() == name);
                if !editor && !apps.iter().any(|(a, _)| a.name() == name) {
                    let note = (n == 0).then_some(("star", "The default for this kind of file"));
                    apps.push((App::Other { name, path: at }, note));
                }
            }
        }
        if let Some(now) = &now
            && !apps.iter().any(|(a, _)| a == now)
        {
            apps.insert(0, (now.clone(), None));
        }
        let open = apps
            .into_iter()
            .map(|(app, note)| {
                let on = now.as_ref() == Some(&app);
                // An editor's `code` glyph, as The Design's 191 has; another app the bar's own.
                let glyph = if matches!(app, App::Editor(_)) {
                    "code"
                } else {
                    "external"
                };
                let entry = Entry::new(app.name(), {
                    let app = app.clone();
                    Act::new(move |this, _, cx| this.open_with_app(app.clone(), cx))
                })
                .icon(glyph)
                .picked(on);
                // The one it opens in says so by its tick alone, as The Design's 191 (Zed, your editor, ticked).
                match note.filter(|_| !on) {
                    Some((icon, tip)) => entry.note(icon, tip),
                    None => entry,
                }
            })
            .collect();
        let mut places = vec![
            Entry::new(REVEAL, Act::reveal(path.clone()))
                .icon("folder")
                .key("⌥⌘R"),
            Entry::new("Copy path", Act::copy(path.display().to_string())).icon("copy"),
        ];
        // What features add (the Terminal plugin's New terminal here), about the folder: this one or the file's.
        let folder = if path.is_dir() {
            path.clone()
        } else {
            path.parent()
                .map_or_else(|| path.clone(), Path::to_path_buf)
        };
        for row in artoo_shell_api::open_in(cx) {
            let (run, folder) = (row.run.clone(), folder.clone());
            let mut entry = Entry::new(
                row.words,
                Act::new(move |_, window, cx| run(&folder, window, cx)),
            )
            .key(action_key(row.action, cx));
            entry.lead = Some(artoo_ui_kit::menu::Lead::Icon(row.icon, theme::muted()));
            places.push(entry);
        }
        let mut keep = Vec::new();
        if let (Some(ext), Some(app)) = (extension(&path).filter(|_| kind != Kind::Folder), &now) {
            let kept = self.open_with.get(&ext) == Some(app);
            keep.push(
                Entry::new(
                    format!("Always open .{ext} in {}", app.name()),
                    Act::new(move |this, _, cx| this.always_open(ext.clone(), cx)),
                )
                .icon("pin")
                .picked(kept),
            );
        }
        keep.push(
            Entry::new(
                "Editor settings…",
                Act::new(|this, _, cx| this.open_settings(cx)),
            )
            .icon("settings"),
        );
        let title = if kind == Kind::Folder {
            "Open the folder with"
        } else {
            "Open the file with"
        };
        self.open_titled(
            at,
            vec![(Some(title), open), (None, places), (None, keep)],
            cx,
        );
    }

    /// A pick in the ▾: the target opens in `app`, and the button names it for the target until
    /// another is picked or the session ends.
    pub(super) fn open_with_app(&mut self, app: App, cx: &gpui::App) {
        if let Some((path, line)) = self.open_target(cx) {
            self.error = app.open(&path, line).err().map(Into::into);
            self.open_cache.picked = Some((path, app));
        }
    }

    /// A file or folder of Code's tree opened in `app`.
    pub(super) fn open_path_with(&mut self, path: &Path, app: App) {
        self.error = app.open(path, 1).err().map(Into::into);
    }

    /// "Always open .ext files in …": kept, or let go when it was.
    pub(super) fn always_open(&mut self, ext: String, cx: &gpui::App) {
        let Some((path, _)) = self.open_target(cx) else {
            return;
        };
        match self.open_app(&path, cx) {
            Some(app) if self.open_with.get(&ext) != Some(&app) => {
                self.open_with.insert(ext, app);
            }
            _ => {
                self.open_with.remove(&ext);
            }
        }
        save(&self.open_with);
        *self.open_cache.named.borrow_mut() = None;
    }

    /// The bar's Open in: the button naming the app with ⌥⌘O, and its ▾; "Choose an app…" when
    /// nothing opens it, which opens the ▾.
    pub(super) fn open_in_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (path, _) = self.open_target(cx)?;
        let main = match self.open_app(&path, cx) {
            Some(app) => self
                .bar_action(
                    "bar-open-in",
                    "external",
                    &format!("Open in {}", app.name()),
                    "⌥⌘O",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_in(cx))),
            None => self
                .bar_action("bar-open-in", "external", "Choose an app…", "")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, e: &MouseDownEvent, _, cx| {
                        this.open_in_menu_here(e.position, cx)
                    }),
                ),
        };
        // Lit while its menu is open, as The Design's 191 draws it.
        let lit = self
            .open_in_hangs()
            .is_some_and(|at| self.ctx_menu.read(cx).opened_at() == Some(at));
        let more = div()
            .id("bar-open-in-more")
            .flex_none()
            .h(px(28.))
            .w(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_r(px(super::ROW_RADIUS))
            .border_1()
            .border_l_0()
            .border_color(theme::island_border())
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .when(lit, |s| s.bg(theme::overlay(3)))
            .child(icons::icon("chevron").size(px(13.)).text_color(if lit {
                theme::text()
            } else {
                theme::muted()
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.open_in_menu_here(e.position, cx)
                }),
            );
        Some(
            div()
                .relative()
                .flex()
                .flex_none()
                .child(main.rounded_r(px(0.)))
                .child(more)
                // Where it stands, so its ▾ hangs under it (The Design's 191: it opened at the click, past the page).
                .child(self.placed.mark(BUTTON))
                .into_any_element(),
        )
    }

    /// A file Code cannot show as text: so it says, with Open in and Reveal in Finder.
    pub(super) fn render_binary(&self, cx: &mut Context<Self>) -> AnyElement {
        let app = self
            .open_target(cx)
            .and_then(|(path, _)| self.open_app(&path, cx));
        let label = app.as_ref().map_or_else(
            || "Choose an app…".to_owned(),
            |a| format!("Open in {}", a.name()),
        );
        let known = app.is_some();
        let actions = div()
            .flex()
            .gap_1()
            .items_center()
            .child(
                super::bar::bar_button("binary-open", &label, "", false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        if known {
                            this.open_in(cx)
                        } else {
                            this.open_in_menu(e.position, cx)
                        }
                    }),
                ),
            )
            .child(
                // The diff toolbar's 28 px icon square.
                artoo_ui_kit::components::icon_button(
                    "binary-reveal",
                    "folder",
                    artoo_ui_kit::components::Size::Bar,
                )
                .tip(format!(
                    "{REVEAL}  {}",
                    artoo_ui_kit::keys::text("\u{2325}\u{2318}R")
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reveal_target(cx))),
            );
        // Its glyph in a tile, why, and where it opens, 160 down the page (The Design's 115).
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .pt(px(160.))
            .px(px(24.))
            .text_size(px(13.))
            .text_center()
            .text_color(theme::quiet())
            .child(
                div()
                    .size(px(40.))
                    .mb(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::overlay(10))
                    .bg(theme::overlay(4))
                    .child(icons::icon("file").size(px(20.)).text_color(theme::muted())),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme::text())
                    .child("This file can’t be shown as text"),
            )
            // Why there is no picture either (Design round 89, C5).
            .child(
                div()
                    .pb(px(6.))
                    .child("Images are shown here; other binary files open where they belong."),
            )
            .child(actions)
            .into_any_element()
    }
}

/// The key of the command offered as `id` (`artoo_shell_api::Action::id`) as a menu writes it (`⌥⌘T`); "" for none.
/// Kept once per text, as a menu's row holds its key for good.
fn action_key(id: &str, cx: &gpui::App) -> &'static str {
    static SAID: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let (Some(action), Some(keys)) = (
        artoo_shell_api::actions(cx).iter().find(|a| a.id == id),
        artoo_shell_api::keys::get(cx),
    ) else {
        return "";
    };
    let text = keys.foot(action.act.as_ref(), cx);
    if text.is_empty() {
        return "";
    }
    let Ok(mut said) = SAID.lock() else {
        return "";
    };
    if let Some(kept) = said.iter().find(|k| **k == text) {
        return kept;
    }
    let kept: &'static str = Box::leak(text.into_boxed_str());
    said.push(kept);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> Option<App> {
        Some(App::Other {
            name: name.to_owned(),
            path: PathBuf::from(format!("/Applications/{name}.app")),
        })
    }

    #[test]
    fn each_kind_names_its_app() {
        let zed = Some(editor::ZED);
        let preview = Some(PathBuf::from("/System/Applications/Preview.app"));
        let name = |kind, kept, editor, default| {
            rule(kind, kept, editor, preview.clone(), default).map(|a| a.name())
        };
        // A text file and a folder: the editor; with none, the system's default.
        assert_eq!(
            name(Kind::Text, None, zed, app("TextEdit")).as_deref(),
            Some("Zed")
        );
        assert_eq!(name(Kind::Folder, None, zed, None).as_deref(), Some("Zed"));
        assert_eq!(
            name(Kind::Text, None, None, app("TextEdit")).as_deref(),
            Some("TextEdit")
        );
        // A picture: Preview, whatever the default.
        assert_eq!(
            name(Kind::Picture, None, zed, app("Pixelmator")).as_deref(),
            Some("Preview")
        );
        // Anything else: the system's default; with none, nothing to name — the button asks.
        assert_eq!(
            name(Kind::Other, None, zed, app("Adobe Photoshop")).as_deref(),
            Some("Adobe Photoshop")
        );
        assert_eq!(name(Kind::Other, None, zed, None), None);
        // A choice kept for the extension comes first.
        let kept = Some(App::Editor(editor::VS_CODE));
        assert_eq!(
            name(Kind::Text, kept, zed, None).as_deref(),
            Some("VS Code")
        );
    }

    #[test]
    fn a_kept_choice_reads_back() {
        for app in [
            App::Editor(editor::ZED),
            App::Default,
            App::Other {
                name: "Adobe Photoshop".into(),
                path: "/Applications/Adobe Photoshop 2026/Adobe Photoshop 2026.app".into(),
            },
        ] {
            assert_eq!(App::parse(&app.key(), &editor::BUILT_IN), Some(app));
        }
    }
}
