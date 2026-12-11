//! A file read in Code: what it was read at, its lines highlighted with their tabs widened, a Markdown file
//! rendered until Source, an image decoded, a binary file's size; and where a note on a line sits now.

use crate::review::{FileEvent, Host, Review, ReviewEvent};
use artoo_core::git::{ImageKind, Repo};
use artoo_core::highlight::{self, Span};
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::markdown::{self, Selecting};
use artoo_ui_kit::{ROW_RADIUS, format, icons, keys, px, theme};
use git2::Oid;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, FontStyle, HighlightStyle, Hsla,
    ListAlignment, ListState, Pixels, SharedString, StyledText, Task, UnderlineStyle, WeakEntity,
    div, img, list, point, prelude::*, size,
};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub struct FileView {
    pub path: String,
    /// What it was read at: a short id, or the working tree.
    pub at: String,
    /// The commit it was read at; None the working tree.
    pub rev: Option<Oid>,
    pub lines: Vec<String>,
    /// Its lines with their tabs widened, and their highlights.
    pub text: Rc<Vec<(SharedString, Vec<Span>)>>,
    /// Those lines as the selection copies them (#93).
    pub plain: Rc<std::cell::RefCell<Vec<String>>>,
    pub list: ListState,
    /// Its lines (0-based) that differ from HEAD, read from the working tree (#206): the gutter and the minimap mark
    /// them.
    pub changed: Rc<std::collections::HashSet<usize>>,
    /// The rows as last drawn, its notes among its lines: where a line's row is.
    pub shown: std::cell::RefCell<Rc<Vec<Row>>>,
    /// Its declarations with the lines they span: the scope line over its lines names those holding the top one
    /// (#207).
    pub scopes: Rc<Vec<artoo_core::symbols::Scope>>,
    /// A Markdown file: shown rendered, until Source.
    pub rendered: bool,
    /// An image file, decoded.
    pub image: Option<Arc<gpui::Image>>,
    /// A binary file that is no image: its size, and nothing to show (#78).
    pub binary: Option<u64>,
    /// The commit it was read at, or the working tree's HEAD, and its short age: the bar's `a41f9c0  1h`.
    /// The revision's until the file's own last commit is read (`last_commit_of`), then that one.
    pub stamp: Option<(String, String, i64)>,
    /// The read of the file's own last commit; it goes with the view.
    pub own_stamp: Reading,
}

/// The file being read for the view.
pub type Reading = Option<Task<()>>;

/// A row of the file's list: a line, a note under it, the note being written, or a name's declarations (#207).
#[derive(Clone, Copy)]
pub enum Row {
    Line(usize),
    Note(u64),
    Composer,
    Peek,
}

/// The line row `ix` is, or the one it is under (a note, the composer, a peek); `ix` itself before the rows are drawn.
fn line_of_row(rows: &[Row], ix: usize) -> usize {
    if rows.is_empty() {
        return ix;
    }
    (rows[..=ix.min(rows.len() - 1)].iter().rev())
        .find_map(|r| match r {
            Row::Line(n) => Some(*n),
            _ => None,
        })
        .unwrap_or(0)
}

/// The row line `line` is in, or the next line's; `line` itself before the rows are drawn.
fn row_of_line(rows: &[Row], line: usize) -> usize {
    if rows.is_empty() {
        return line;
    }
    (rows.iter())
        .position(|r| matches!(r, Row::Line(n) if *n >= line))
        .unwrap_or(rows.len() - 1)
}

/// What the lines of the file at `path` select as, one text across its rows (#93): where a caret in it is.
pub fn selects_as(path: &str) -> String {
    format!("file-lines-{path}")
}

/// `rows` with the peek right under line `line` (0-based), when one is open.
fn with_peek(mut rows: Vec<Row>, line: Option<usize>) -> Vec<Row> {
    if let Some(line) = line
        && let Some(at) = rows
            .iter()
            .position(|r| matches!(r, Row::Line(n) if *n == line))
    {
        rows.insert(at + 1, Row::Peek);
    }
    rows
}

impl FileView {
    /// What it was read at: a short id, or the working tree.
    pub fn at(&self) -> &str {
        &self.at
    }

    /// The commit it was read at; None the working tree.
    pub fn rev(&self) -> Option<Oid> {
        self.rev
    }

    /// Line `line` (1-based) as it is.
    pub fn line(&self, line: u32) -> Option<&str> {
        self.lines
            .get((line as usize).checked_sub(1)?)
            .map(String::as_str)
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn markdown(&self) -> bool {
        self.path.ends_with(".md") || self.path.ends_with(".markdown")
    }
}

pub use artoo_review_api::FileNotes;

/// The rows of a file of `lines`: its lines, each with the notes on it and the note being written.
pub fn rows(lines: &[String], notes: &FileNotes) -> Vec<Row> {
    let mut placed: Vec<(usize, u64)> = notes
        .notes
        .iter()
        .filter_map(|(id, line, code)| Some((place_note(lines, *line, code)?, *id)))
        .collect();
    placed.sort_unstable();
    let compose = notes.compose.map(|line| line as usize - 1);
    let mut out = Vec::with_capacity(lines.len() + placed.len() + 1);
    let mut next = placed.iter().peekable();
    for n in 0..lines.len() {
        out.push(Row::Line(n));
        while let Some(&&(at, id)) = next.peek() {
            if at != n {
                break;
            }
            out.push(Row::Note(id));
            next.next();
        }
        if compose == Some(n) {
            out.push(Row::Composer);
        }
    }
    out
}

/// Where a note on `code` written at line `line` sits now among `lines`: its line while the text
/// is there, else the nearest line with that text; None when it is gone (outdated).
pub fn place_note(lines: &[String], line: u32, code: &str) -> Option<usize> {
    let at = (line as usize).checked_sub(1)?;
    if lines.get(at).is_some_and(|l| l == code) {
        return Some(at);
    }
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| *l == code)
        .min_by_key(|(n, _)| n.abs_diff(at))
        .map(|(n, _)| n)
}

/// A line with its tabs as `tab` spaces, and its spans moved to match; an empty line is a space.
pub fn widen(line: &str, spans: &[Span], tab: usize) -> (SharedString, Vec<Span>) {
    let mut out = String::with_capacity(line.len());
    // Where each byte of `line` (and its end) lands in `out`.
    let mut at = Vec::with_capacity(line.len() + 1);
    for (i, c) in line.char_indices() {
        at.resize(i + 1, out.len());
        if c == '\t' {
            out.push_str(&" ".repeat(tab));
        } else {
            out.push(c);
        }
    }
    at.resize(line.len() + 1, out.len());
    let spans = spans
        .iter()
        .filter(|s| s.range.end <= line.len())
        .map(|s| Span {
            range: at[s.range.start]..at[s.range.end],
            ..s.clone()
        })
        .collect();
    if out.is_empty() {
        out.push(' ');
    }
    (out.into(), spans)
}

/// What the bar says first, of the revision: its short id, its title for the tooltip and its time. The working
/// tree is read as HEAD's.
fn stamp_of(root: &std::path::Path, rev: Option<Oid>) -> Option<(String, String, i64)> {
    let repo = Repo::open(root).ok()?;
    let id = match rev {
        Some(rev) => rev,
        None => repo.resolve("HEAD").ok()?,
    };
    let commit = repo.commit(id).ok()?;
    Some((format::short(id), commit.summary, commit.time))
}

/// What the bar then says: the last commit that touched `path` at the revision (HEAD for the working tree).
fn own_stamp_of(
    root: &std::path::Path,
    rev: Option<Oid>,
    path: &str,
) -> Option<(String, String, i64)> {
    let repo = Repo::open(root).ok()?;
    let at = match rev {
        Some(rev) => rev,
        None => repo.resolve("HEAD").ok()?,
    };
    let commit = repo.last_commit_of(at, path)?;
    Some((format::short(commit.id), commit.summary, commit.time))
}

impl Review {
    /// Reads `path` at `rev` (the working tree when `None`) in the background; once read it is the file
    /// shown (`ReviewEvent::FileRead`), or why it could not be.
    pub fn read_file(
        &mut self,
        root: std::path::PathBuf,
        path: String,
        rev: Option<Oid>,
        cx: &mut Context<Self>,
    ) {
        let file = path.clone();
        let root_for_stamp = root.clone();
        self.file_reading = Some(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let at = match rev {
                        Some(rev) => format::short(rev),
                        None => "the working tree".to_owned(),
                    };
                    if let Some(kind) = ImageKind::of(&file) {
                        let bytes = match rev {
                            Some(rev) => Repo::open(&root).ok()?.bytes_at(rev, &file)?,
                            None => std::fs::read(root.join(&file)).ok()?,
                        };
                        let image = gpui::Image::from_bytes(crate::image_view::format(kind), bytes);
                        return Some((
                            Vec::new(),
                            Vec::new(),
                            at,
                            Some(Arc::new(image)),
                            None,
                            Default::default(),
                            Vec::new(),
                        ));
                    }
                    let bytes = match rev {
                        Some(rev) => Repo::open(&root).ok()?.bytes_at(rev, &file)?,
                        None => std::fs::read(root.join(&file)).ok()?,
                    };
                    if artoo_core::files::binary(&bytes) {
                        let size = Some(bytes.len() as u64);
                        return Some((
                            Vec::new(),
                            Vec::new(),
                            at,
                            None,
                            size,
                            Default::default(),
                            Vec::new(),
                        ));
                    }
                    let text = String::from_utf8_lossy(&bytes);
                    let spans = highlight::highlight(&file, &text);
                    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
                    let changed = match rev {
                        None => (Repo::open(&root).ok())
                            .map(|repo| repo.changed_since_head(&file, &bytes))
                            .unwrap_or_default(),
                        Some(_) => Default::default(),
                    };
                    let scopes = artoo_core::symbols::scopes(&lines);
                    Some((lines, spans, at, None, None, changed, scopes))
                })
                .await;
            let fallback = cx
                .background_executor()
                .spawn({
                    let root = root_for_stamp.clone();
                    async move { stamp_of(&root, rev) }
                })
                .await;
            this.update(cx, |rv, cx| {
                rv.file_reading = None;
                cx.emit(match read {
                    Some((lines, spans, at, image, binary, changed, scopes)) => {
                        rv.peek = None;
                        rv.file_line = None;
                        rv.file_target = None;
                        let text: Vec<_> = lines
                            .iter()
                            .enumerate()
                            .map(|(n, l)| {
                                widen(l, spans.get(n).map_or(&[][..], Vec::as_slice), rv.tab)
                            })
                            .collect();
                        let plain = text.iter().map(|(l, _)| l.to_string()).collect();
                        let own_path = path.clone();
                        rv.file_view = Some(FileView {
                            path,
                            at,
                            rev,
                            lines,
                            text: Rc::new(text),
                            plain: Rc::new(std::cell::RefCell::new(plain)),
                            list: ListState::new(0, ListAlignment::Top, px(400.)),
                            changed: Rc::new(changed),
                            shown: Default::default(),
                            scopes: Rc::new(scopes),
                            rendered: true,
                            image,
                            binary,
                            stamp: fallback,
                            own_stamp: None,
                        });
                        // The file's own last commit takes the bar's place once read; the revision's holds it.
                        let own_root = root_for_stamp.clone();
                        let task = cx.spawn(async move |this, cx| {
                            let asked = own_path.clone();
                            let own = cx
                                .background_executor()
                                .spawn(async move { own_stamp_of(&own_root, rev, &own_path) })
                                .await;
                            this.update(cx, |rv, cx| {
                                if let (Some(own), Some(view)) = (own, rv.file_view.as_mut())
                                    && view.path == asked
                                    && view.rev == rev
                                {
                                    view.stamp = Some(own);
                                    cx.notify();
                                }
                            })
                            .ok();
                        });
                        if let Some(view) = rv.file_view.as_mut() {
                            view.own_stamp = Some(task);
                        }
                        // The find open as it came finds in its lines too: its count, its marks on the minimap.
                        rv.recompute_matches();
                        ReviewEvent::FileRead
                    }
                    None => ReviewEvent::Failed(format!("{path} is not in this version.")),
                });
            })
            .ok();
        }));
    }

    /// The file's declarations, by keyword: (1-based line, depth, kind, name) — its Outline (#76).
    pub fn file_outline(&self) -> Vec<(u32, usize, &'static str, String)> {
        let Some(view) = self.file_view.as_ref().filter(|v| v.image.is_none()) else {
            return Vec::new();
        };
        view.lines
            .iter()
            .enumerate()
            .filter_map(|(n, line)| {
                let (kind, name) = artoo_core::symbols::declaration(line)?;
                let indent = line.len() - line.trim_start().len();
                Some((n as u32 + 1, indent / 4, kind, name))
            })
            .collect()
    }

    /// The file's lines are on screen: neither an image nor a document rendered.
    /// Line `line` (0-based) of the file read comes into view, a few lines under the top (#206).
    pub fn scroll_file_to(&mut self, line: usize) {
        let Some(view) = &self.file_view else {
            return;
        };
        let shown = view.shown.borrow().clone();
        let row = (shown.iter())
            .position(|r| matches!(r, Row::Line(n) if *n == line))
            .unwrap_or(line);
        view.list.scroll_to(gpui::ListOffset {
            item_ix: row.saturating_sub(3),
            offset_in_item: px(0.),
        });
    }

    pub fn file_lines_shown(&self) -> bool {
        self.code_shown
            && (self.file_view.as_ref())
                .is_some_and(|v| v.image.is_none() && !(v.markdown() && v.rendered))
    }

    /// The file, a document, shown rendered or as its source.
    pub fn set_rendered(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.file_view {
            view.rendered = on;
        }
        cx.emit(ReviewEvent::Changed);
    }

    /// Line `line` of the file comes into view, its source shown; `notes` are what is on its lines.
    pub fn reveal_file_line(&mut self, line: u32, notes: &FileNotes) {
        let peek = self.peek.as_ref().map(|p| p.line);
        self.file_target = (line as usize).checked_sub(1);
        // A line the find holds is its current one (a line the repository's search opened, #206).
        if let Some(at) =
            (self.file_target).and_then(|n| self.file_matches.iter().position(|&m| m == n))
        {
            self.match_at = at;
        }
        let Some(view) = self.file_view.as_mut() else {
            return;
        };
        view.rendered = false;
        let rows = with_peek(rows(&view.lines, notes), peek);
        let fresh = view.list.item_count() != rows.len();
        if fresh {
            view.list.reset(rows.len());
        }
        if let Some(ix) = rows
            .iter()
            .position(|r| matches!(r, Row::Line(n) if *n + 1 == line as usize))
        {
            // Rows not measured yet (a file just read) cannot be revealed: the line goes near the
            // top, a few above it showing (#154).
            if fresh {
                let item_ix = ix.saturating_sub(4);
                view.list.scroll_to(gpui::ListOffset {
                    item_ix,
                    offset_in_item: px(0.),
                });
            } else {
                view.list.scroll_to_reveal_item(ix);
            }
        }
    }

    /// The line at the top of `path`'s view as it is scrolled, `notes` on its lines: where Open in opens it
    /// (#78).
    pub fn file_top_line(&self, path: &str, notes: &FileNotes) -> u32 {
        let Some(view) = self.file_view.as_ref().filter(|v| v.path == path) else {
            return 1;
        };
        let top = view.list.logical_scroll_top().item_ix;
        with_peek(rows(&view.lines, notes), self.peek.as_ref().map(|p| p.line))
            .iter()
            .take(top + 1)
            .rev()
            .find_map(|row| match row {
                Row::Line(n) => Some(*n as u32 + 1),
                _ => None,
            })
            .unwrap_or(1)
    }

    /// The file's head line and what is under it: its lines with `notes` on them (the threads and the
    /// composer from `host`), a document rendered, an image, or `binary` for a file that is neither. Its text
    /// selects with `selecting`.
    pub fn render_file_view(
        &self,
        host: Rc<dyn Host>,
        notes: &FileNotes,
        binary: Option<AnyElement>,
        selecting: Selecting,
        typing: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> Option<(gpui::Div, AnyElement)> {
        let view = self.file_view.as_ref()?;
        let finding = typing == Some(crate::find::INPUT);
        let head = self.render_file_head(view, typing == Some(crate::names::LINE_INPUT), cx);
        let body = if let Some(binary) = binary.filter(|_| view.binary.is_some()) {
            binary
        } else if let Some(image) = &view.image {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .child(img(image.clone()).max_w_full().max_h_full())
                .into_any_element()
        } else if view.markdown() && view.rendered {
            div()
                .id("file-rendered")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(24.))
                .py(px(18.))
                .text_size(px(13.))
                .child(markdown::body(
                    &view.lines.join("\n"),
                    true,
                    format!("file-{}", view.path),
                    None,
                    Some(selecting),
                    cx,
                ))
                .into_any_element()
        } else {
            // ⌘F's bar under the head, the lines, and the minimap at their right (#206).
            let this = cx.entity().downgrade();
            let frame = self.frame.as_ref().and_then(std::rc::Weak::upgrade);
            let bar = (self.render_find_bar(finding, this.clone())).map(|bar| match &frame {
                Some(frame) => artoo_shell_api::input_box(bar, crate::find::INPUT, frame),
                None => bar,
            });
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(bar)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(self.render_file_lines(
                                    view,
                                    host,
                                    notes,
                                    selecting,
                                    this.clone(),
                                ))
                                .children(self.render_scope(view, this.clone())),
                        )
                        .child(self.render_minimap(view, this)),
                )
                .into_any_element()
        };
        Some((head, body))
    }

    /// The file's line over it: its path, language, lines and revision; a Markdown file's rendered / source
    /// toggle; read only. A file that is not text says its kind and size on its icon (Design round 15, O2).
    fn render_file_head(
        &self,
        view: &FileView,
        line_typing: bool,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let markdown = view.markdown() && view.image.is_none();
        // What it is read at, said as the design's bar does: its path, then `a41f9c0  1h` and a lock; the facts a
        // sentence once held (lines, image, read only) are the lock's tooltip.
        let binary = view
            .binary
            .map(|size| format!("Binary · {}", crate::image_view::bytes(size as usize)));
        let facts = if view.image.is_some() {
            "image".to_owned()
        } else {
            format!("{} lines", view.lines.len())
        };
        div()
            .flex_none()
            .h(px(34.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(theme::island_border())
            .text_size(px(12.))
            .child(
                div()
                    .id("file-kind")
                    .flex_none()
                    .text_color(theme::faint())
                    .child(icons::file_icon(&view.path, 14.))
                    .when_some(binary.clone(), |d, tip| d.tip(tip)),
            )
            // Its name first, then its folders smaller, the middle ones folded (round 72 C1a).
            .child(path_crumbs(&view.path))
            .children(self.render_file_line(line_typing).map(|field| {
                match self.frame.as_ref().and_then(std::rc::Weak::upgrade) {
                    Some(frame) => {
                        artoo_shell_api::input_box(field, crate::names::LINE_INPUT, &frame)
                    }
                    None => field,
                }
            }))
            // `c` asks which line the note goes on.
            .children(
                self.goline
                    .as_ref()
                    .filter(|_| self.file_lines_shown())
                    .map(|typed| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_color(theme::agent())
                            .child("Note on line")
                            .child(
                                div()
                                    .min_w(px(28.))
                                    .px(px(6.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(theme::agent())
                                    .child(if typed.is_empty() {
                                        " ".to_owned()
                                    } else {
                                        typed.clone()
                                    }),
                            )
                            .child(keys::caps("↵", keys::On::Plain))
                    }),
            )
            .children(markdown.then(|| {
                let rendered = view.rendered;
                let (glyph, tip) = if rendered {
                    ("book-open", ("Rendered", "M shows its source"))
                } else {
                    ("code", ("Source", "M shows it rendered"))
                };
                div()
                    .id("file-rendered")
                    .size(px(22.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    .child(icons::icon(glyph).size(px(14.)).text_color(theme::muted()))
                    .tip_two(tip.0, tip.1)
                    .on_click(
                        cx.listener(move |rv, _: &ClickEvent, _, cx| {
                            rv.set_rendered(!rendered, cx)
                        }),
                    )
            }))
            .child({
                let path = view.path.clone();
                artoo_ui_kit::components::icon_button(
                    "file-copy-path",
                    "copy",
                    artoo_ui_kit::components::Size::Inner,
                )
                .tip("Copy path")
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.clone()))
                })
            })
            .children(view.stamp.clone().map(|(id, title, time)| {
                let tip = SharedString::from(format!(
                    "{title}\n{}",
                    artoo_ui_kit::hover::full_date(time)
                ));
                div()
                    .id("file-stamp")
                    .flex_none()
                    .flex()
                    .gap(px(8.))
                    .whitespace_nowrap()
                    .font_family(theme::code_font())
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                    .tooltip(move |_, cx| {
                        cx.new(|_| artoo_ui_kit::hover::TipOwned(tip.clone()))
                            .into()
                    })
                    .child(id)
                    .child(
                        div()
                            .w(px(format::SHORT_TIME_WIDTH))
                            .text_right()
                            .child(format::short_ago(time)),
                    )
            }))
            .children(binary.is_none().then(|| {
                let tip = SharedString::from(format!("Read only · {facts}"));
                div()
                    .id("file-readonly")
                    .flex_none()
                    .text_color(theme::faint())
                    .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                    .tooltip(move |_, cx| {
                        cx.new(|_| artoo_ui_kit::hover::TipOwned(tip.clone()))
                            .into()
                    })
                    .child(icons::icon("lock").size(px(13.)).text_color(theme::faint()))
            }))
    }

    /// The scope line over the lines (#207): the declarations holding the top line, the outermost first, once their own
    /// line has scrolled off; a click goes to one.
    fn render_scope(&self, view: &FileView, this: WeakEntity<Review>) -> Option<gpui::Div> {
        let top = view.list.logical_scroll_top();
        if top.item_ix == 0 && top.offset_in_item <= px(1.) {
            return None;
        }
        let shown = view.shown.borrow().clone();
        let line = (shown.iter().skip(top.item_ix)).find_map(|r| match r {
            Row::Line(n) => Some(*n as u32 + 1),
            _ => None,
        })?;
        let held = artoo_core::symbols::scopes_at(&view.scopes, line);
        if held.is_empty() {
            return None;
        }
        let size = self.code_size();
        let digits = view.lines.len().max(1).to_string().len() as f32;
        let left = digits * size * 0.62 + 42. + 3. + 8.;
        let parts = held
            .iter()
            .rev()
            .take(3)
            .rev()
            .enumerate()
            .map(|(i, scope)| {
                let (go, start) = (this.clone(), scope.start as usize - 1);
                div()
                    .id(("scope", i))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::accent_text()))
                    .when(i > 0, |s| {
                        s.child(div().text_color(theme::faint()).child("›"))
                    })
                    .child(div().text_color(theme::muted()).child(scope.kind))
                    .child(scope.name.clone())
                    .on_click(move |_, _, cx| {
                        go.update(cx, |rv, cx| {
                            rv.file_target = Some(start);
                            rv.scroll_file_to(start);
                            cx.emit(ReviewEvent::Changed);
                        })
                        .ok();
                    })
            });
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                // Over the list's own 6 px at its top too: nothing shows above it.
                .h(px((size * 1.55).round() + 8.))
                .pt(px(6.))
                .pl(px(left))
                .flex()
                .items_center()
                .gap(px(6.))
                .bg(theme::panel())
                .border_b_1()
                .border_color(theme::island_border())
                .font_family(theme::code_font())
                .text_size(px(size))
                .text_color(theme::code_text())
                .children(parts),
        )
    }

    /// The minimap (#206, Design `explore/audit/code.js`): the file drawn small — a line 4 px high, a char 1.2 px wide,
    /// each run of characters in its own colour, after a 6 px gutter where a line that differs from HEAD has its bar
    /// —, the find's hits over it at their columns (the current line's whole), and a slider over what is on screen
    /// while the pointer is over it. A file taller than the minimap scrolls in it with the page, and only the lines in
    /// view are drawn. A click or a drag scrolls there.
    fn render_minimap(&self, view: &FileView, this: WeakEntity<Review>) -> AnyElement {
        const WIDTH: f32 = 72.;
        let (lh, cw, gutter, top) = (
            f32::from(px(4.)),
            f32::from(px(1.2)),
            f32::from(px(6.)),
            f32::from(px(8.)),
        );
        let total = view.text.len().max(1);
        let shown = view.shown.borrow().clone();
        // The first line on screen, and how many lines the screen holds.
        let first = line_of_row(&shown, view.list.logical_scroll_top().item_ix);
        let row = f32::from(px((self.code_size() * 1.55).round()));
        let seen = (f32::from(view.list.viewport_bounds().size.height) / row).max(1.);
        // How far the minimap's lines are scrolled up in `room`: none while they fit, else as far as the page is down.
        let offset = move |room: f32| {
            let height = total as f32 * lh;
            if height <= room {
                return 0.;
            }
            let span = (total as f32 - seen).max(1.);
            (first as f32 / span).clamp(0., 1.) * (height - room)
        };
        // The first line a press at `y` puts on screen: the slider's middle under the pointer.
        let aim = move |y: f32, bounds: Bounds<Pixels>| {
            let room = f32::from(bounds.size.height) - top;
            let at = y - f32::from(bounds.origin.y) - top;
            let slider = (seen * lh).min(room);
            let line = if total as f32 * lh <= room {
                at / lh - seen / 2.
            } else {
                ((at - slider / 2.) / (room - slider).max(1.)).clamp(0., 1.)
                    * (total as f32 - seen).max(0.)
            };
            line.max(0.) as usize
        };
        let (text, changed, terms) = (view.text.clone(), view.changed.clone(), self.dterms.clone());
        let (matches, current) = (
            self.file_matches.clone(),
            self.file_matches.get(self.match_at).copied(),
        );
        let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut gpui::Window, _: &mut App| {
            let left = f32::from(bounds.origin.x);
            let right = left + f32::from(bounds.size.width);
            let y0 = f32::from(bounds.origin.y) + top;
            let room = f32::from(bounds.size.height) - top;
            let up = offset(room);
            let from = ((up / lh) as usize).min(text.len());
            let to = (((up + room) / lh).ceil() as usize).min(text.len());
            let quad = |window: &mut gpui::Window, x: f32, y: f32, w: f32, h: f32, color: Hsla| {
                window.paint_quad(gpui::fill(
                    Bounds::new(
                        point(gpui::px(x), gpui::px(y)),
                        size(gpui::px(w), gpui::px(h)),
                    ),
                    color,
                ));
            };
            let faded = |c: Hsla, by: f32| Hsla { a: c.a * by, ..c };
            let plain: Hsla = theme::code_text().into();
            for n in from..to {
                let y = y0 + n as f32 * lh - up;
                let (line, spans) = &text[n];
                // Each run of characters of one colour, a space ending it.
                let mut run: Option<(usize, Hsla)> = None;
                let mut col = 0usize;
                let mut at = 0usize;
                let flush = |window: &mut gpui::Window, run: Option<(usize, Hsla)>, col: usize| {
                    if let Some((start, color)) = run {
                        let x = left + gutter + start as f32 * cw;
                        let w = ((col - start) as f32 * cw).min(right - x);
                        quad(window, x, y, w, lh - 1., faded(color, 0.85));
                    }
                };
                for (b, ch) in line.char_indices() {
                    if left + gutter + col as f32 * cw > right {
                        break;
                    }
                    while at < spans.len() && spans[at].range.end <= b {
                        at += 1;
                    }
                    let color = match spans.get(at) {
                        Some(s) if s.range.start <= b => theme::code(s.color),
                        _ => plain,
                    };
                    if ch.is_whitespace() {
                        flush(window, run.take(), col);
                    } else if run.is_none_or(|(_, c)| c != color) {
                        flush(window, run.take(), col);
                        run = Some((col, color));
                    }
                    col += 1;
                }
                flush(window, run, col);
                if changed.contains(&n) {
                    quad(window, left, y, 3., lh, theme::added().into());
                }
            }
            // The find's hits in view, at their columns.
            let attention: Hsla = theme::warning().into();
            let lo = matches.partition_point(|&n| n < from);
            let hi = matches.partition_point(|&n| n < to);
            for &n in &matches[lo..hi] {
                let line = &text[n].0;
                let y = y0 + n as f32 * lh - up;
                for range in terms.ranges(line) {
                    let x = left + gutter + line[..range.start].chars().count() as f32 * cw;
                    let w = (line[range].chars().count() as f32 * cw).max(3.);
                    if Some(n) == current {
                        quad(window, x - 1., y - 2., w + 2., lh + 3., attention);
                    } else {
                        quad(window, x, y - 1., w, lh + 1., faded(attention, 0.6));
                    }
                }
            }
            // What is on screen, while the pointer is over the minimap.
            if bounds.contains(&window.mouse_position()) {
                let y = y0 + first as f32 * lh - up;
                let h = (seen * lh).min(room);
                quad(
                    window,
                    left,
                    y,
                    right - left,
                    h,
                    faded(theme::text().into(), 0.16),
                );
            }
        };
        let list = view.list.clone();
        let rows = shown.clone();
        let scroll = move |y: f32, bounds: Bounds<Pixels>| {
            let line = aim(y, bounds);
            list.scroll_to(gpui::ListOffset {
                item_ix: row_of_line(&rows, line),
                offset_in_item: gpui::px(0.),
            });
        };
        let (down, drag) = (scroll.clone(), scroll);
        let (that, those) = (this.clone(), this);
        // Where the minimap is, read as it is laid out: a press's place in it.
        let place: Rc<std::cell::Cell<Bounds<Pixels>>> = Rc::default();
        let (keep, at_down, at_drag) = (place.clone(), place.clone(), place);
        div()
            .id("minimap")
            .relative()
            .flex_none()
            .w(px(WIDTH))
            .h_full()
            .overflow_hidden()
            .cursor_pointer()
            // Its hover drawn again as the pointer comes and goes: the slider shows with it.
            .hover(|s| s.bg(gpui::transparent_black()))
            .child(
                gpui::canvas(move |bounds, _, _| keep.set(bounds), paint)
                    .absolute()
                    .size_full(),
            )
            .on_mouse_down(gpui::MouseButton::Left, move |ev, _, cx| {
                down(f32::from(ev.position.y), at_down.get());
                that.update(cx, |_, cx| cx.notify()).ok();
            })
            .on_mouse_move(move |ev, _, cx| {
                if ev.pressed_button == Some(gpui::MouseButton::Left) {
                    drag(f32::from(ev.position.y), at_drag.get());
                    those.update(cx, |_, cx| cx.notify()).ok();
                }
            })
            .into_any_element()
    }

    /// The lines with their numbers; a number's click writes a note on its line.
    fn render_file_lines(
        &self,
        view: &FileView,
        host: Rc<dyn Host>,
        notes: &FileNotes,
        selecting: Selecting,
        this: WeakEntity<Review>,
    ) -> AnyElement {
        let size = self.code_size();
        let row = (size * 1.55).round();
        let digits = view.lines.len().max(1).to_string().len() as f32;
        // Room on its left for the + that writes a note (#104).
        let gutter = digits * size * 0.62 + 42.;
        let rows = Rc::new(with_peek(
            rows(&view.lines, notes),
            self.peek.as_ref().map(|p| p.line),
        ));
        let peek = (self.peek.as_ref()).map(|p| Rc::new(crate::names::PeekLook::of(p, &view.path)));
        // The name underlined: the peek's, in the accent, or the one under the pointer while ⌘ is held (#207).
        let underlined = self.underlined();
        // A peek opened (or filled) under a line at the window's foot: how far it reaches past it, read from where
        // its line was drawn, before the rows change.
        let reveal_by = self.peek.as_ref().filter(|p| p.reveal.get()).and_then(|p| {
            let shown = view.shown.borrow();
            let ix = (shown.iter()).position(|r| matches!(r, Row::Line(n) if *n == p.line))?;
            let line = view.list.bounds_for_item(ix)?;
            p.reveal.set(false);
            let card = px(crate::names::peek_height(p));
            Some(line.bottom() + card - view.list.viewport_bounds().bottom())
        });
        let target = self.file_target;
        *view.shown.borrow_mut() = rows.clone();
        let (terms, current) = (
            self.dterms.clone(),
            self.file_matches.get(self.match_at).copied(),
        );
        let changed = view.changed.clone();
        if view.list.item_count() != rows.len() {
            let top = view.list.logical_scroll_top();
            view.list.reset(rows.len());
            view.list.scroll_to(top);
        }
        if let Some(by) = reveal_by.filter(|by| *by > gpui::px(0.)) {
            let top = view.list.logical_scroll_top();
            view.list.scroll_to(gpui::ListOffset {
                item_ix: top.item_ix,
                offset_in_item: top.offset_in_item + by,
            });
        }
        let text = view.text.clone();
        // Its lines select as one text, across rows (#93).
        let (sel, note, plain) = (
            selecting,
            SharedString::from(selects_as(&view.path)),
            view.plain.clone(),
        );
        list(view.list.clone(), move |ix, _, cx| {
            let Some(&row_kind) = rows.get(ix) else {
                return div().into_any_element();
            };
            let n = match row_kind {
                Row::Line(n) => n,
                Row::Note(id) => {
                    return host.pin(artoo_core::rows::Row::Thread(id), true, gutter + 8., cx);
                }
                Row::Composer => {
                    return host.pin(artoo_core::rows::Row::Composer, true, gutter + 8., cx);
                }
                Row::Peek => {
                    return match &peek {
                        Some(look) => crate::names::peek_card(look, gutter + 11., this.clone()),
                        None => div().into_any_element(),
                    };
                }
            };
            let (line, spans) = &text[n];
            // The find's hits tinted, the current line's filled (#206).
            let found = terms.ranges(line);
            let strong = current == Some(n);
            let name = underlined.as_ref().filter(|(at, ..)| *at == n);
            let marks: Vec<_> = name
                .map(|(_, range, _)| range.clone())
                .into_iter()
                .collect();
            let highlights = artoo_core::rows::runs(line, spans, &marks, &found, None)
                .into_iter()
                .filter(|r| r.range.end <= line.len())
                .map(|run| {
                    let style = HighlightStyle {
                        color: run.color.map(theme::code),
                        font_style: run.italic.then_some(FontStyle::Italic),
                        font_weight: run.bold.then_some(gpui::FontWeight::SEMIBOLD),
                        ..Default::default()
                    };
                    let style = match (run.found, strong) {
                        (true, true) => HighlightStyle {
                            color: Some(theme::base().into()),
                            background_color: Some(theme::warning().into()),
                            ..style
                        },
                        (true, false) => HighlightStyle {
                            background_color: Some(theme::warning_bg().into()),
                            ..style
                        },
                        _ => style,
                    };
                    let style = match name {
                        Some((_, _, peeked)) if run.marked => HighlightStyle {
                            color: if *peeked {
                                Some(theme::accent().into())
                            } else {
                                style.color
                            },
                            underline: Some(UnderlineStyle {
                                thickness: px(1.),
                                color: None,
                                wavy: false,
                            }),
                            ..style
                        },
                        _ => style,
                    };
                    (run.range, style)
                })
                .collect::<Vec<_>>();
            let is_changed = changed.contains(&n);
            let comment = host.clone();
            let styled = StyledText::new(line.clone()).with_highlights(highlights);
            let layout = styled.layout().clone();
            // ⌘-click on a name: its declarations; the pointer over one, underlined while ⌘ is held (#207).
            let (by_name, at_layout, name_note) = (this.clone(), layout.clone(), note.clone());
            let (point_at, point_layout, point_left) = (this.clone(), layout.clone(), this.clone());
            // The caret in this line, where F12 reads a name: a click's, or `Line`'s column.
            let caret = (sel.current.as_ref())
                .filter(|s| s.note == note && s.anchor == s.head && s.head.0 == n)
                .map(|s| s.head.1);
            let caret_layout = layout.clone();
            let plus = host.clone();
            // In the code's font and size on each row: the list's own reach none of its rows.
            div()
                .id(("file-row", n))
                .group("file-row")
                .relative()
                .w_full()
                .h(px(row))
                .font_family(theme::code_font())
                .text_size(px(size))
                .flex()
                .items_center()
                .when(target == Some(n), |s| s.bg(theme::hover()))
                // A note for your agent on the line, as the diff's + is (#104).
                .child(
                    div()
                        .id(("file-plus", n))
                        .absolute()
                        .left(px(3.))
                        .top(px(((row - 18.) / 2.).max(0.)))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(ROW_RADIUS))
                        .bg(theme::agent())
                        .text_color(theme::base())
                        .font_family(theme::ui_font())
                        .text_size(px(13.))
                        .cursor_pointer()
                        .invisible()
                        .group_hover("file-row", |s| s.visible())
                        .child(icons::icon("plus").size(px(13.)).text_color(theme::base()))
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            plus.file(FileEvent::Note(n as u32 + 1), cx);
                        }),
                )
                .child(
                    div()
                        .id(("file-line", n))
                        .w(px(gutter))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .pr_2()
                        .text_color(theme::muted())
                        .cursor_pointer()
                        .hover(|s| s.text_color(theme::agent()))
                        .child((n + 1).to_string())
                        .on_click(move |_, _, cx| comment.file(FileEvent::Note(n as u32 + 1), cx)),
                )
                // A line that differs from HEAD: a bar beside its number (#206).
                .child(
                    div()
                        .flex_none()
                        .w(px(3.))
                        .h_full()
                        .when(is_changed, |s| s.bg(theme::added())),
                )
                .child(
                    div()
                        .id(("file-text", n))
                        .relative()
                        .flex_1()
                        .pl_2()
                        .whitespace_nowrap()
                        .text_color(theme::code_text())
                        .on_mouse_down(gpui::MouseButton::Left, move |ev, _, cx| {
                            if !ev.modifiers.platform {
                                return;
                            }
                            let at = artoo_ui_kit::input::nearest_index(&at_layout, ev.position);
                            (by_name.update(cx, |rv, cx| rv.peek_name(&name_note, n, at, cx))).ok();
                        })
                        .on_mouse_move(move |ev, _, cx| {
                            let at = point_layout.index_for_position(ev.position).ok();
                            let cmd = ev.modifiers.platform;
                            (point_at.update(cx, |rv, cx| rv.point_name(n, at, cmd, cx))).ok();
                        })
                        .on_hover(move |hovered, _, cx| {
                            if !*hovered {
                                (point_left.update(cx, |rv, cx| rv.left_name(n, cx))).ok();
                            }
                        })
                        .child(markdown::line_block(
                            styled.into_any_element(),
                            layout,
                            note.clone(),
                            n,
                            plain.clone(),
                            sel.clone(),
                        ))
                        .children(caret.map(|at| {
                            gpui::canvas(
                                |_, _, _| (),
                                move |_, _, window, _| {
                                    if let Some(p) = caret_layout.position_for_index(at) {
                                        let h = caret_layout.line_height();
                                        window.paint_quad(gpui::fill(
                                            Bounds::new(p, gpui::size(px(2.), h)),
                                            theme::accent(),
                                        ));
                                    }
                                },
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                        })),
                )
                .into_any_element()
        })
        .flex_1()
        .py(px(6.))
        .font_family(theme::code_font())
        .text_size(px(size))
        .into_any_element()
    }
}

/// What a page asks of `review` for the file it reads (`artoo_review_api::FileView`), as the tab offers it.
pub fn file_view(review: &Entity<Review>) -> Rc<dyn artoo_review_api::FileView> {
    Rc::new(FileViewImpl(review.downgrade()))
}

struct FileViewImpl(WeakEntity<Review>);

impl artoo_review_api::FileView for FileViewImpl {
    fn read(&self, root: PathBuf, path: String, rev: Option<Oid>, cx: &mut App) {
        self.0
            .update(cx, |rv, cx| rv.read_file(root, path, rev, cx))
            .ok();
    }

    fn path(&self, cx: &App) -> Option<String> {
        Some(self.0.upgrade()?.read(cx).file_view.as_ref()?.path.clone())
    }

    fn close(&self, cx: &mut App) {
        self.0.update(cx, |rv, _| rv.file_view = None).ok();
    }
}

/// A file's place, as VS Code's breadcrumbs say it (round 72 C1a): its name in the text colour, then its folders
/// smaller and faint, the middle ones folded to "…" past four; the whole path in its tooltip.
fn path_crumbs(path: &str) -> gpui::Stateful<gpui::Div> {
    let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let name = parts.pop().unwrap_or(path).to_owned();
    let folders: Vec<String> = if parts.len() > 4 {
        (parts[..2].iter().map(|p| (*p).to_owned()))
            .chain(std::iter::once("…".to_owned()))
            .chain(parts[parts.len() - 2..].iter().map(|p| (*p).to_owned()))
            .collect()
    } else {
        parts.iter().map(|p| (*p).to_owned()).collect()
    };
    let whole = path.to_owned();
    div()
        .id("file-path")
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .overflow_hidden()
        // clip: the folders past the room left go; the whole path is the tooltip.
        .whitespace_nowrap()
        .tip(whole)
        .child(
            div()
                .flex_none()
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(name),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(theme::faint())
                .children(folders.into_iter().enumerate().flat_map(|(i, folder)| {
                    let sep = (i > 0).then(|| div().child("/").into_any_element());
                    sep.into_iter()
                        .chain(std::iter::once(div().child(folder).into_any_element()))
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewing(lines: &[&str]) -> Review {
        let mut rv = Review::new(artoo_core::storage::Settings::default());
        let lines: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
        let text: Vec<_> = lines.iter().map(|l| widen(l, &[], 4)).collect();
        rv.file_view = Some(FileView {
            path: "a.rs".to_owned(),
            at: "working tree".to_owned(),
            rev: None,
            plain: Rc::new(std::cell::RefCell::new(lines.clone())),
            lines,
            text: Rc::new(text),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            changed: Default::default(),
            shown: Default::default(),
            scopes: Default::default(),
            rendered: true,
            image: None,
            binary: None,
            stamp: None,
            own_stamp: None,
        });
        rv
    }

    #[test]
    fn find_in_a_file_counts_and_steps_through_its_hits() {
        let mut rv = viewing(&["fn one()", "let x = 1;", "fn two()", "fn Three()"]);
        assert!(rv.file_lines_shown());
        rv.set_find("fn".to_owned());
        assert_eq!(rv.file_matches, [0, 2, 3]);
        assert_eq!(rv.match_at, 0);
        assert!(rv.step_match(true));
        assert_eq!(rv.match_at, 1);
        assert!(rv.step_match(false));
        assert!(rv.step_match(false));
        assert_eq!(rv.match_at, 2);
        // Whole words and the case, as the bar's toggles say.
        rv.dfind_case = true;
        rv.set_find("three".to_owned());
        assert!(rv.file_matches.is_empty());
        rv.dfind_case = false;
        rv.dfind_word = true;
        rv.set_find("Three".to_owned());
        assert_eq!(rv.file_matches, [3]);
    }

    #[test]
    fn a_file_left_read_in_code_does_not_count_while_a_diff_is_on_screen() {
        let mut rv = viewing(&["fn one()"]);
        // A request's diff on screen, Code's file still read (#248): the find is the diff's.
        rv.code_shown = false;
        assert!(!rv.file_lines_shown());
        rv.set_find("fn".to_owned());
        // No diff rows hold it: no step goes into Code's lines unseen.
        assert!(!rv.step_match(true));
        // Code on screen again: its lines are found once it is (`set_code_shown`).
        rv.code_shown = true;
        rv.recompute_matches();
        assert!(rv.step_match(true));
        assert!(rv.file_lines_shown());
    }

    #[test]
    fn find_typed_before_the_file_arrives_counts_it_once_it_does() {
        let mut rv = Review::new(artoo_core::storage::Settings::default());
        rv.set_find("two".to_owned());
        let with = viewing(&["one", "two"]);
        rv.file_view = with.file_view;
        rv.recompute_matches();
        assert_eq!(rv.file_matches, [1]);
    }

    #[test]
    fn tabs_widen_and_the_colours_follow() {
        let span = |r: std::ops::Range<usize>| Span {
            range: r,
            color: 1,
            italic: false,
            bold: false,
        };
        let (text, spans) = widen("\tfn x", &[span(1..3)], 4);
        assert_eq!(text.as_ref(), "    fn x");
        assert_eq!(spans[0].range, 4..6);
        assert_eq!(widen("", &[], 4).0.as_ref(), " ");
    }

    #[test]
    fn a_files_rows_put_its_notes_and_the_composer_under_their_lines() {
        let lines: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let notes = FileNotes {
            notes: vec![
                (7, 2, "b".to_owned()),
                (3, 1, "a".to_owned()),
                (9, 2, "gone".to_owned()),
            ],
            compose: Some(2),
        };
        let said = |rows: Vec<Row>| -> Vec<String> {
            (rows.iter())
                .map(|r| match r {
                    Row::Line(n) => format!("line {n}"),
                    Row::Note(id) => format!("note {id}"),
                    Row::Composer => "composer".to_owned(),
                    Row::Peek => "peek".to_owned(),
                })
                .collect()
        };
        assert_eq!(
            said(rows(&lines, &notes)),
            ["line 0", "note 3", "line 1", "note 7", "composer", "line 2"]
        );
        // A name's declarations open right under its line, over its notes (#207).
        assert_eq!(
            said(with_peek(rows(&lines, &notes), Some(1))),
            [
                "line 0", "note 3", "line 1", "peek", "note 7", "composer", "line 2"
            ]
        );
    }

    #[test]
    fn a_note_follows_its_text_and_is_gone_with_it() {
        let lines: Vec<String> = ["a", "fun round()", "b", "fun round()"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // Still where it was written.
        assert_eq!(place_note(&lines, 2, "fun round()"), Some(1));
        // Lines came above it: the nearest line with its text.
        assert_eq!(place_note(&lines, 3, "fun round()"), Some(1));
        assert_eq!(place_note(&lines, 4, "fun round()"), Some(3));
        // Its text is gone: outdated.
        assert_eq!(place_note(&lines, 2, "fun round(mode)"), None);
    }
}
