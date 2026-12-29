//! A changed markdown file read as a page (Design #11 A + B, `docs/specs/markdown-viewer.md`): its card has
//! Rendered | Source (M, the active file's), Rendered by default; a document turned to Source stays so between
//! launches (`page-source.txt`, per repository). The page follows the toolbar's Split | Unified. Unified draws the
//! new version with the changes in it — a bar in the margin for every changed block, green added, yellow changed
//! with its words marked, red removed (faded and struck; a removed section folds to one line). Split draws the old
//! version beside the new, block beside block, a hatched gap where one side has none. Images come from the
//! repository at each side's version (`FileDiff::pictures`). A comment on a block goes to the source line it starts
//! on, written under the block on the page; its count opens the block's comments there. Viewed one file at a time
//! the page scrolls on its own: n / p step through its changed blocks, space and ⇧space scroll it. What goes under
//! a block, the marks on its lines and Split's heads come from the tab in a `PageLook`; a click goes back to it
//! (`PageEvent`).

use crate::diff_view::LineNote;
use crate::review::{Review, ReviewEvent};
use artoo_core::git::FileDiff;
use artoo_core::markdown::Block;
use artoo_core::mddiff::{self, Change, Row};
use artoo_core::{markdown, storage};
use artoo_review_api::viewers::{Drawing, Viewer};
use artoo_ui_kit::controls::group;
use artoo_ui_kit::hover::{CutInTip, Hover};
use artoo_ui_kit::markdown::{DocPictures, Selecting, Side, changed_diagram, doc_block};
use artoo_ui_kit::{hover, icons, keys, motion, px, theme};
use gpui::{AnyElement, App, ClickEvent, FontWeight, Rgba, WeakEntity, div, prelude::*};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// A document's rows, by the texts compared (their addresses).
type Rows = RefCell<HashMap<(usize, usize), Rc<Vec<Row>>>>;

const SOURCE_FILE: &str = "page-source.txt";

/// How changed documents are read, and their rows kept between frames.
#[derive(Default)]
pub struct Page {
    /// The documents read as Source (the ordinary diff of the text), by path; of the repository
    /// `source_of`.
    source: HashSet<String>,
    source_of: Option<String>,
    /// Removed sections opened, by path and the first old line.
    pub open: HashSet<(String, u32)>,
    /// Blocks whose comments are shown under them: path, side, first line.
    pub notes_open: HashSet<(String, bool, u32)>,
    /// A document's rows, by the texts compared.
    cache: Rows,
    /// One file at a time: the page's own scroll, its children the blocks.
    pub scroll: gpui::ScrollHandle,
    /// The changed blocks among those children, as last drawn; the one n / p last went to.
    pub changes: RefCell<Vec<usize>>,
    pub at: Option<usize>,
    /// Where the changed blocks of a page among every file start under its top, by file, as last painted.
    tops: Rc<Tops>,
    /// Every block as last painted, and the one under the pointer: where `c` writes (`comment_target`).
    blocks: Rc<Blocks>,
}

/// A block a comment can go on: its file, its side (old), its first source line.
pub type BlockAt = (usize, bool, u32);

/// Every block of the pages as last painted, with where; the one under the pointer.
#[derive(Default)]
pub struct Blocks {
    drawn: RefCell<Vec<(BlockAt, gpui::Bounds<gpui::Pixels>)>>,
    hovered: std::cell::Cell<Option<BlockAt>>,
}

/// A file's changed blocks' tops, by their place among its blocks.
type Tops = RefCell<HashMap<usize, BTreeMap<usize, gpui::Pixels>>>;

/// The paths of repository `repo` in the lines of `page-source.txt` (`repo<TAB>path`).
fn source_paths(text: &str, repo: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(r, _)| *r == repo)
        .map(|(_, p)| p.to_owned())
        .collect()
}

/// `text` with repository `repo`'s lines replaced by `paths`; other repositories' kept.
fn with_source_paths(text: &str, repo: &str, paths: &HashSet<String>) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| l.split_once('\t').is_some_and(|(r, _)| r != repo))
        .map(str::to_owned)
        .chain(paths.iter().map(|p| format!("{repo}\t{p}")))
        .collect();
    lines.sort_unstable();
    lines.join("\n") + "\n"
}

impl Page {
    /// Another file: n / p start again from the top of its view.
    pub fn leave(&mut self) {
        self.at = None;
    }

    /// Document `path` is read as Source.
    pub fn is_source(&self, path: &str) -> bool {
        self.source.contains(path)
    }

    /// The documents of repository `repo` read as Source, once per repository.
    pub fn load(&mut self, repo: &str) {
        if self.source_of.as_deref() != Some(repo) {
            self.source = source_paths(&storage::read(SOURCE_FILE), repo);
            self.source_of = Some(repo.to_owned());
        }
    }

    /// Document `path` read as Source or not; remembered.
    pub fn set_source(&mut self, path: &str, source: bool) -> bool {
        let changed = if source {
            self.source.insert(path.to_owned())
        } else {
            self.source.remove(path)
        };
        if changed && let Some(repo) = &self.source_of {
            storage::save(
                SOURCE_FILE,
                with_source_paths(&storage::read(SOURCE_FILE), repo, &self.source),
            );
        }
        changed
    }

    pub fn rows(&self, file: &FileDiff) -> Rc<Vec<Row>> {
        let key = |t: &Option<std::sync::Arc<str>>| {
            t.as_ref()
                .map_or(0, |t| std::sync::Arc::as_ptr(t) as *const u8 as usize)
        };
        let key = (key(&file.old_text), key(&file.new_text));
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 16 {
            cache.clear();
        }
        cache
            .entry(key)
            .or_insert_with(|| {
                Rc::new(mddiff::diff(
                    file.old_text.as_deref().unwrap_or_default(),
                    file.new_text.as_deref().unwrap_or_default(),
                ))
            })
            .clone()
    }
}

/// The margin bar's colour for a change.
pub fn bar(change: Change) -> Option<Rgba> {
    match change {
        Change::Same => None,
        Change::Added => Some(theme::added()),
        Change::Changed => Some(theme::warning()),
        Change::Removed => Some(theme::removed()),
    }
}

/// The section a run of removed blocks starts: its heading, when it starts with one.
pub fn heading(block: &Block) -> Option<String> {
    match block {
        Block::Heading(_, i) => Some(i.text.clone()),
        _ => None,
    }
}

/// The page's id among the viewers.
pub const ID: &str = "review.page";

/// Whether `file` is a changed document with text to read as a page.
fn claims(file: &FileDiff) -> bool {
    markdown::is_document(file.path())
        && file.note.is_none()
        && !file.hunks.is_empty()
        && (file.old_text.is_some() || file.new_text.is_some())
}

/// A changed document read as a page: alone, the page the tab drew before the pane (it needs the tab's look); among
/// every file, the tab's page in the file's card.
pub fn viewer() -> Viewer {
    Viewer {
        id: ID,
        order: 10,
        claims: Rc::new(claims),
        draw: Rc::new(|d: &Drawing, cx: &App| {
            if d.alone {
                return d
                    .ready
                    .borrow_mut()
                    .take()
                    .unwrap_or_else(|| div().flex_1().into_any_element());
            }
            // The list puts its rows in the file's card itself.
            d.host.page(d.ix, cx)
        }),
    }
}

impl Review {
    /// Whether file `file` is drawn as a page (not as its text diff).
    pub fn shows_page(&self, file: &FileDiff) -> bool {
        self.viewer_of(file).is_some_and(|v| v.id == ID)
    }

    /// One file at a time, and it is a page.
    pub fn page_alone(&self) -> bool {
        self.stack.is_none()
            && self
                .diff
                .as_ref()
                .and_then(|d| d.files.get(self.file))
                .is_some_and(|f| self.shows_page(f))
    }
}

pub use artoo_review_api::{OnPage, PageEvent, PageLook};

/// A page's clicks said to the tab that holds `this` (`ReviewEvent::Page`).
pub fn emitting(this: WeakEntity<Review>) -> OnPage {
    Rc::new(move |event, cx| {
        this.update(cx, |_, cx| cx.emit(ReviewEvent::Page(event)))
            .ok();
    })
}

impl Review {
    /// File `ix`'s switch (`page_switch`), its clicks said to the tab (`emitting`).
    pub fn switch_of(&self, ix: usize, this: WeakEntity<Review>) -> Option<AnyElement> {
        let file = self.diff.as_ref()?.files.get(ix)?;
        self.page_switch(file, emitting(this))
    }

    /// Whether `file`, a text, is drawn by a viewer from outside the review (a plugin's: an Android vector as its
    /// picture), which a press turns to its text diff and back.
    fn drawn_by_another(&self, file: &FileDiff) -> bool {
        artoo_review_api::viewers::of(&self.viewers, file)
            .is_some_and(|v| v.id != ID && v.id != crate::image_view::ID)
    }

    /// Rendered | Source and M for a document's header, and for a text another viewer draws; no legend of the bars
    /// beside it (round 72 B2).
    pub fn page_switch(&self, file: &FileDiff, on: OnPage) -> Option<AnyElement> {
        let drawn = markdown::is_document(file.path()) || self.drawn_by_another(file);
        if !drawn || file.note.is_some() || file.hunks.is_empty() {
            return None;
        }
        let source = self.page.is_source(file.path());
        let set = |to: bool| {
            let on = on.clone();
            let path = file.path().to_owned();
            move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut App| {
                cx.stop_propagation();
                on(
                    PageEvent::Source {
                        path: path.clone(),
                        to,
                    },
                    cx,
                );
            }
        };
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    group()
                        .child(
                            artoo_ui_kit::components::segment_glyph(
                                gpui::ElementId::Name(
                                    format!("page-rendered-{}", file.path()).into(),
                                ),
                                "eye",
                                !source,
                            )
                            .tip("Rendered")
                            .on_click(set(false)),
                        )
                        .child(
                            artoo_ui_kit::components::segment_glyph(
                                gpui::ElementId::Name(
                                    format!("page-source-{}", file.path()).into(),
                                ),
                                "code",
                                source,
                            )
                            .tip("Source")
                            .on_click(set(true)),
                        ),
                )
                .child(keys::caps("M", keys::On::Plain))
                .into_any_element(),
        )
    }

    /// File `ix` as a page in the list of every file: Unified or Split as the toolbar says. Where its changed blocks
    /// are is kept as it is painted, for n / p.
    pub fn render_page(&self, ix: usize, look: PageLook, cx: &App) -> AnyElement {
        let coming = look.coming;
        let blocks = self.page_blocks(ix, look, cx);
        let tops = self.page.tops.clone();
        tops.borrow_mut().remove(&ix);
        let start = Rc::new(std::cell::Cell::new(px(0.)));
        let mark = {
            let start = start.clone();
            gpui::canvas(move |b, _, _| start.set(b.top()), |_, _, _, _| {})
                .absolute()
                .size_full()
        };
        let page = page_text(div().relative().w_full().flex().flex_col())
            .child(mark)
            .children(blocks.into_iter().enumerate().map(|(k, (block, changed))| {
                let (tops, start) = (tops.clone(), start.clone());
                div().relative().child(block).when(changed, |s| {
                    s.child(
                        gpui::canvas(
                            move |b, _, _| {
                                (tops.borrow_mut().entry(ix).or_default())
                                    .insert(k, b.top() - start.get());
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                })
            }));
        if coming {
            motion::appear(page, ("page-coming", ix), motion::FAST, |page, v| {
                page.opacity(v)
            })
            .into_any_element()
        } else {
            page.into_any_element()
        }
    }

    /// File `ix` alone as a page that scrolls on its own, its blocks its children, so n / p can step through the
    /// changed ones.
    pub fn render_page_alone(&self, ix: usize, look: PageLook, cx: &App) -> AnyElement {
        let blocks = self.page_blocks(ix, look, cx);
        *self.page.changes.borrow_mut() = blocks
            .iter()
            .enumerate()
            .filter(|(_, (_, changed))| *changed)
            .map(|(k, _)| k)
            .collect();
        // Laid over its place rather than in it: its blocks never make the pane taller than the window, so it
        // scrolls.
        let page = page_text(
            div()
                .id("page")
                .track_scroll(&self.page.scroll)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .overflow_y_scroll()
                .flex()
                .flex_col(),
        )
        .children(blocks.into_iter().map(|(b, _)| div().flex_none().child(b)));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(page)
            .into_any_element()
    }

    /// n / p on a page viewed alone: the next (or previous) changed block, from the last one gone to, else from
    /// the top of the view. None when no page takes the keys, else whether it went.
    pub fn step_page(&mut self, forward: bool, cx: &mut Context<Self>) -> Option<bool> {
        if self.stack.is_some() {
            return self.step_card_page(forward, cx);
        }
        if !self.page_alone() {
            return None;
        }
        let changes = self.page.changes.borrow().clone();
        let top = self.page.scroll.top_item();
        let from = self.page.at.filter(|&at| at + 1 >= top);
        let to = if forward {
            changes
                .iter()
                .copied()
                .find(|&c| from.map_or(c >= top, |at| c > at))
        } else {
            changes
                .iter()
                .rev()
                .copied()
                .find(|&c| c < from.unwrap_or(top))
        };
        let Some(to) = to else {
            return Some(false);
        };
        self.page.at = Some(to);
        let scroll = &self.page.scroll;
        match scroll.bounds_for_item(to) {
            // Laid out: it glides there, no further than the page's end.
            Some(block) => {
                let y = scroll.offset().y - (block.top() - scroll.bounds().top());
                let y = y.clamp(-scroll.max_offset().y, px(0.));
                self.glide(crate::glide::Goal::Page(y), cx);
            }
            None => scroll.scroll_to_top_of_item(to),
        }
        Some(true)
    }

    /// n / p on the active file's page among every file: its next (or previous) changed block comes up under its
    /// header. None past the last, so the next file takes the keys.
    fn step_card_page(&mut self, forward: bool, cx: &mut Context<Self>) -> Option<bool> {
        /// The stuck header with a little room under it.
        const UNDER: f32 = 45.;
        let file = self.diff.as_ref()?.files.get(self.file)?;
        if self.folded(self.file) || !self.shows_page(file) {
            return None;
        }
        let row = self.stack.as_ref()?.header(self.file)? + 1;
        let page = self.diff_list.bounds_for_item(row)?;
        let view = self.diff_list.viewport_bounds();
        // How far each is under where it would come to.
        let off: Vec<(usize, gpui::Pixels)> = (self.page.tops.borrow().get(&self.file)?.iter())
            .map(|(k, top)| (*k, page.top() + *top - view.top() - px(UNDER)))
            .collect();
        // From the one last gone to while it is in view: at the list's end it cannot come up to the header.
        let from = self.page.at.filter(|at| {
            off.iter()
                .any(|(k, y)| k == at && *y > px(-1.) && *y < view.size.height)
        });
        let (to, by) = if forward {
            (off.iter()).find(|(k, y)| from.map_or(*y > px(1.), |at| *k > at))
        } else {
            (off.iter().rev()).find(|(k, y)| from.map_or(*y < px(-1.), |at| *k < at))
        }
        .copied()?;
        self.page.at = Some(to);
        self.glide(crate::glide::Goal::By(by), cx);
        Some(true)
    }

    /// Where `c` writes on a page (the owner, 2026-12-23: as on a line of code): the block under the pointer, else the
    /// first block in view of the active file's page — the one n / p went to comes to the top. None when the active
    /// file is not a page.
    pub fn page_comment_target(&self) -> Option<BlockAt> {
        let file = self.diff.as_ref()?.files.get(self.file)?;
        if !self.shows_page(file) || (self.stack.is_some() && self.folded(self.file)) {
            return None;
        }
        let blocks = &self.page.blocks;
        if let Some(at) = blocks.hovered.get().filter(|(ix, _, _)| *ix == self.file) {
            return Some(at);
        }
        let view = match self.stack {
            Some(_) => self.diff_list.viewport_bounds(),
            None => self.page.scroll.bounds(),
        };
        // The first whose top is in view; else the one the view's top is inside.
        let mut seen: Vec<(BlockAt, gpui::Pixels)> = (blocks.drawn.borrow().iter())
            .filter(|((ix, _, _), b)| {
                *ix == self.file && b.bottom() > view.top() && b.top() < view.bottom()
            })
            .map(|(at, b)| (*at, b.top()))
            .collect();
        // Level in Split's two columns: the new side's first.
        seen.sort_by(|a, b| {
            (a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)).then(a.0.1.cmp(&b.0.1))
        });
        (seen.iter().find(|(_, top)| *top >= view.top()))
            .or_else(|| seen.last())
            .map(|(at, _)| *at)
    }

    /// Space and ⇧space on a page viewed alone: a screen down or up. Whether the page took it.
    pub fn scroll_page(&mut self, down: bool) -> bool {
        if !self.page_alone() {
            return false;
        }
        let s = &self.page.scroll;
        let step = s.bounds().size.height * 0.85;
        let y = if down {
            (s.offset().y - step).max(-s.max_offset().y)
        } else {
            (s.offset().y + step).min(px(0.))
        };
        s.set_offset(gpui::point(s.offset().x, y));
        self.page.at = None;
        true
    }

    /// A removed section shown where it was, or folded again.
    pub fn flip_page_fold(&mut self, key: (String, u32)) {
        if !self.page.open.remove(&key) {
            self.page.open.insert(key);
        }
        self.remeasure_pages();
    }

    /// File `ix`'s blocks: Unified or Split as the toolbar says, each with whether it is a change.
    fn page_blocks(&self, ix: usize, look: PageLook, cx: &App) -> Vec<(AnyElement, bool)> {
        let Some(file) = self.diff.as_ref().and_then(|d| d.files.get(ix)) else {
            return Vec::new();
        };
        let rows = self.page.rows(file);
        let path = file.path().to_owned();
        let side = |old: bool| {
            let pictures: DocPictures = file
                .pictures
                .iter()
                .filter(|p| p.old == old)
                .map(|p| (p.src.clone(), (self.images.image(&p.image), p.image.size)))
                .collect();
            Rc::new(pictures)
        };
        let (old_pics, new_pics) = (side(true), side(false));
        let PageLook {
            notes,
            under,
            heads,
            absent,
            lit,
            selecting,
            on,
            ..
        } = look;
        let ctx = BlockCtx {
            ix,
            sel: Selecting {
                place: Some(path.clone().into()),
                ..selecting
            },
            on,
            notes: Rc::new(notes),
            under: RefCell::new(under),
            lit,
            across: !self.options.unified,
            blocks: self.page.blocks.clone(),
        };
        // This file's blocks are painted again below.
        (ctx.blocks.drawn.borrow_mut()).retain(|((at, _, _), _)| *at != ix);
        if self.options.unified {
            self.unified(&rows, &path, &ctx, &old_pics, &new_pics, cx)
        } else {
            split(&rows, heads, absent, &ctx, &old_pics, &new_pics, cx)
        }
    }

    /// Unified's blocks, each with whether it is a change: what was added in one go is one block.
    fn unified(
        &self,
        rows: &[Row],
        path: &str,
        ctx: &BlockCtx,
        old_pics: &Rc<DocPictures>,
        new_pics: &Rc<DocPictures>,
        cx: &App,
    ) -> Vec<(AnyElement, bool)> {
        // In its place on the page: the same sides as Split's columns, a line no longer than it reads well.
        let placed = |el: AnyElement, space: f32| {
            div()
                .px(px(SIDE))
                .pt(px(space))
                .child(div().max_w(px(880.)).child(el))
                .into_any_element()
        };
        let mut out: Vec<(AnyElement, bool)> = vec![(div().h(px(4.)).into_any_element(), false)];
        let mut k = 0;
        while k < rows.len() {
            let row = &rows[k];
            let space = space_over(rows, k);
            // A run of removed blocks that starts a section folds to one line.
            if row.change == Change::Removed
                && let Some((first, (line, _))) = &row.old
                && heading(first).is_some()
            {
                let end = run_end(rows, k);
                let names: Vec<String> = rows[k..end]
                    .iter()
                    .filter_map(|r| r.old.as_ref().and_then(|(b, _)| heading(b)))
                    .collect();
                let key = (path.to_owned(), *line);
                let open = self.page.open.contains(&key);
                let fold = fold_line(&names, open, key, ctx.on.clone(), k);
                out.push((placed(fold, space), true));
                if open {
                    // Opened, its blocks fade in (#56, 15).
                    let blocks = motion::appear(
                        div().child(ctx.run(rows, k..end, true, true, old_pics, cx)),
                        ("removed-opening", k),
                        motion::BASE,
                        |block, v| block.opacity(v),
                    );
                    out.push((placed(blocks.into_any_element(), 8.), false));
                }
                k = end;
                continue;
            }
            let end = run_end(rows, k);
            let old = row.change == Change::Removed;
            let pics = if old { old_pics } else { new_pics };
            out.push((
                placed(ctx.run(rows, k..end, old, true, pics, cx), space),
                row.change != Change::Same,
            ));
            k = end;
        }
        out.push((div().h(px(18.)).into_any_element(), false));
        out
    }
}

/// A page's sides, and its columns' (The Design's `.mdc`).
const SIDE: f32 = 22.;

/// Where the blocks that were added, or removed, in one go with block `k` end: one block on the page. A block that
/// stayed or was changed is its own.
fn run_end(rows: &[Row], k: usize) -> usize {
    let change = rows[k].change;
    match change {
        Change::Added | Change::Removed => {
            k + (rows[k..].iter())
                .take_while(|r| r.change == change)
                .count()
        }
        Change::Same | Change::Changed => k + 1,
    }
}

/// The room over a block, after the one before it (none: the page's top): a title stands close to its text and
/// further from what is over it (The Design's `.md2`).
fn space_over(rows: &[Row], k: usize) -> f32 {
    let block = |r: &Row| r.new.as_ref().or(r.old.as_ref()).map(|(b, _)| b.clone());
    let this = block(&rows[k]);
    let title = matches!(this, Some(Block::Heading(1, _)));
    let Some(over) = k.checked_sub(1).map(|k| &rows[k]) else {
        // A title's line is taller than its words.
        return if title && rows[k].change == Change::Same {
            10.
        } else {
            12.
        };
    };
    let same = over.change == rows[k].change;
    match (block(over), this) {
        _ if !same && matches!(rows[k].change, Change::Added | Change::Removed) => 12.,
        (_, Some(Block::Heading(..))) => 14.,
        _ if !same => 12.,
        (Some(Block::Heading(..)), _) => 6.,
        _ => 10.,
    }
}

/// Split's column heads (`before`, `now`), then its rows, each with whether it is a change: a rule down the middle,
/// what one side has beside a hatched gap on the other, or — a document only one side has — beside its words.
fn split(
    rows: &[Row],
    (before, now): (String, String),
    (no_old, no_new): (String, String),
    ctx: &BlockCtx,
    old_pics: &Rc<DocPictures>,
    new_pics: &Rc<DocPictures>,
    cx: &App,
) -> Vec<(AnyElement, bool)> {
    // A row of the two columns, `space` under the one before: the rule is each row's, so it goes down the whole page.
    let pair = |space: f32, left: AnyElement, right: AnyElement| {
        let column = || div().flex_1().min_w_0().px(px(SIDE)).pt(px(space));
        div()
            .flex()
            .child(column().flex().flex_col().child(left))
            .child(
                column()
                    .border_l_1()
                    .border_color(theme::island_border())
                    .child(right),
            )
            .into_any_element()
    };
    // The Design's `.mdh`: the side's name and when, in the code's face, quiet, over a rule.
    let head = |text: String| {
        div()
            .pb(px(8.))
            .border_b_1()
            .border_color(theme::island_border())
            .font_family(theme::code_font())
            .text_size(px(12.))
            .text_color(theme::quiet())
            .name_in_tip()
            .child(text)
            .into_any_element()
    };
    let hatch = || {
        div()
            .rounded(px(6.))
            // Stripes 6 wide, 6 apart; GPUI counts them in the screen's pixels.
            .bg(gpui::pattern_slash(theme::overlay(3), 12., 12.))
    };
    // The side the whole document is missing from says so, its hatch no taller than the words need.
    let whole = |change: Change| rows.iter().all(|r| r.change == change);
    let gap = |change: Change, words: &str| match whole(change) {
        true => hatch()
            .h(px(60.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(theme::quiet())
            .child(words.to_owned())
            .into_any_element(),
        false => hatch().flex_1().min_h(px(24.)).into_any_element(),
    };
    // The keys of what may go under row `r`'s blocks, the old side's and the new's.
    let keys = |r: &Row| {
        [
            r.old.as_ref().map(|(_, (first, _))| (true, *first)),
            r.new.as_ref().map(|(_, (first, _))| (false, *first)),
        ]
        .into_iter()
        .flatten()
    };
    let has_under = |r: &Row| keys(r).any(|key| ctx.under.borrow().contains_key(&key));
    let mut out = vec![(pair(12., head(before), head(now)), false)];
    let mut k = 0;
    while k < rows.len() {
        let change = rows[k].change;
        // A run ends after a block with something under it, so that goes right under its block.
        let end = (k..run_end(rows, k))
            .find(|&j| has_under(&rows[j]))
            .map_or(run_end(rows, k), |j| j + 1);
        let old = || ctx.run(rows, k..end, true, false, old_pics, cx);
        let new = || ctx.run(rows, k..end, false, false, new_pics, cx);
        let (left, right) = match change {
            Change::Added => (gap(change, &no_old), new()),
            Change::Removed => (old(), gap(change, &no_new)),
            Change::Same | Change::Changed => (old(), new()),
        };
        out.push((
            pair(space_over(rows, k), left, right),
            change != Change::Same,
        ));
        // What goes under the run's blocks, across both columns: a thread as wide as the split diff's.
        let under: Vec<AnyElement> = (rows[k..end].iter())
            .flat_map(|r| keys(r).collect::<Vec<_>>())
            .flat_map(|key| ctx.under.borrow_mut().remove(&key).unwrap_or_default())
            .collect();
        if !under.is_empty() {
            out.push((
                div()
                    .px(px(SIDE))
                    .pt(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(under)
                    .into_any_element(),
                false,
            ));
        }
        k = end;
    }
    let none = || div().into_any_element();
    out.push((pair(18., none(), none()), false));
    out
}

/// What every block of one page needs.
struct BlockCtx {
    ix: usize,
    /// A block's text can be selected and copied, as a comment's.
    sel: Selecting,
    on: OnPage,
    notes: Rc<Vec<LineNote>>,
    /// What goes under a block (the composer, its opened comments), by side and first line.
    under: RefCell<HashMap<(bool, u32), Vec<AnyElement>>>,
    /// The block being written on, in its composer's colour.
    lit: Option<((bool, u32), Rgba)>,
    /// Split: what goes under a block is drawn across both columns, under the row (`split`), as a thread in the
    /// code's split diff (the owner, 2026-12-22); a block leaves it in `under`.
    across: bool,
    /// Where each block is painted, and the one under the pointer (`Page::blocks`).
    blocks: Rc<Blocks>,
}

impl BlockCtx {
    /// Blocks `run` of `rows` on one side, one under the other: what was changed in one go has one line down its left
    /// and its colour behind it, fading out by 70 % (The Design's `.mdadd`).
    fn run(
        &self,
        rows: &[Row],
        run: std::ops::Range<usize>,
        old: bool,
        unified: bool,
        pics: &Rc<DocPictures>,
        cx: &App,
    ) -> AnyElement {
        let first = run.start;
        let color = bar(rows[first].change);
        // A changed run's line and its room (2 + 12): a block's plus goes left of them, in the page's margin.
        let inset = if color.is_some() { 14. } else { 0. };
        let titled = |r: &Row| {
            let block = if old { &r.old } else { &r.new };
            matches!(block, Some((Block::Heading(..), _)))
        };
        let blocks = run.map(|k| {
            let space = match (k == first, color.is_some()) {
                (false, _) => space_over(rows, k),
                (true, true) if titled(&rows[k]) => 4.,
                (true, _) => 0.,
            };
            div()
                .pt(px(space))
                .child(self.block(&rows[k], old, pics, (k, inset), unified, cx))
        });
        div()
            .when_some(color, |s, c| {
                s.pl(px(12.))
                    .pt(px(2.))
                    .pb(px(4.))
                    .border_l_2()
                    .border_color(c)
                    .bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(Rgba { a: 0.08, ..c }, 0.),
                        gpui::linear_color_stop(Rgba { a: 0., ..c }, 0.7),
                    ))
            })
            .children(blocks)
            .into_any_element()
    }

    /// A block of Unified: the old one when `old` (removed: faded and struck), else the new one, or for a changed
    /// block the two read together.
    /// `at`: the row's place, and how far in from the page's side room its run starts.
    fn block(
        &self,
        r: &Row,
        old: bool,
        pics: &Rc<DocPictures>,
        (k, inset): (usize, f32),
        unified: bool,
        cx: &App,
    ) -> AnyElement {
        let (block, lines) = match (old, r) {
            (
                true,
                Row {
                    old: Some((b, l)), ..
                },
            ) => (b, *l),
            (
                false,
                Row {
                    merged: Some(m),
                    new: Some((_, l)),
                    ..
                },
            ) if unified => (m, *l),
            (
                _,
                Row {
                    new: Some((b, l)), ..
                },
            ) => (b, *l),
            (
                _,
                Row {
                    old: Some((b, l)), ..
                },
            ) => (b, *l),
            _ => return div().into_any_element(),
        };
        let struck = unified && r.change == Change::Removed;
        let key = format!("page-{}-{k}-{old}", self.ix);
        let diagram = match (&r.old, &r.new) {
            (Some((was, _)), Some((now, _))) if r.change == Change::Changed => {
                let side = match (unified, old) {
                    (true, _) => Side::Both,
                    (_, true) => Side::Before,
                    _ => Side::Now,
                };
                let (pics, sel) = (pics.clone(), self.sel.clone());
                changed_diagram((was, now), side, key.clone(), pics, sel, cx)
            }
            _ => None,
        };
        self.frame(
            diagram.unwrap_or_else(|| doc_block(block, key, pics.clone(), self.sel.clone(), cx)),
            struck,
            old,
            lines,
            (k, inset),
        )
    }

    /// A block with the comments on its lines (their count at its right) and a comment button at its left, in the
    /// page's margin, as a line's in the code (on hover; the owner, 2026-12-23), lit while a comment is written on it.
    fn frame(
        &self,
        body: AnyElement,
        struck: bool,
        old: bool,
        (first, last): (u32, u32),
        (k, inset): (usize, f32),
    ) -> AnyElement {
        let count: usize = self
            .notes
            .iter()
            .filter(|n| n.old == old && (first..=last).contains(&n.line))
            .map(|n| n.count)
            .sum();
        let (ix, show, write) = (self.ix, self.on.clone(), self.on.clone());
        let under = match self.across {
            true => Vec::new(),
            false => (self.under.borrow_mut())
                .remove(&(old, first))
                .unwrap_or_default(),
        };
        let lit = (self.lit.as_ref())
            .filter(|(at, _)| *at == (old, first))
            .map(|(_, c)| *c);
        let group_name = "page-block";
        let at: BlockAt = (ix, old, first);
        let (hover, placed) = (self.blocks.clone(), self.blocks.clone());
        div()
            .id(("page-block", k * 2 + old as usize))
            .group(group_name)
            .relative()
            // Under the pointer, `c` writes on it; painted, it is where `c` finds the first block in view.
            .on_hover(move |on: &bool, _, _| match on {
                true => hover.hovered.set(Some(at)),
                false if hover.hovered.get() == Some(at) => hover.hovered.set(None),
                false => {}
            })
            .child(
                gpui::canvas(
                    move |b, _, _| {
                        let mut drawn = placed.drawn.borrow_mut();
                        drawn.retain(|(a, _)| *a != at);
                        drawn.push((at, b));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    // Its count's room, and the comment button's after it.
                    .when(count > 0, |s| s.pr(px(64.)))
                    .when_some(lit, |s, c| {
                        s.ml(px(-8.))
                            .pl(px(6.))
                            .border_l_2()
                            .border_color(c)
                            .rounded_r(px(4.))
                            .bg(Rgba { a: 0.06, ..c })
                    })
                    .when(struck, |s| s.opacity(0.6).line_through())
                    .child(body),
            )
            .when(!under.is_empty(), |s| s.pb(px(6.)))
            .children(under)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .flex()
                    .gap(px(4.))
                    .children((count > 0).then(|| {
                        div()
                            .id(("page-notes", k * 2 + old as usize))
                            .px(px(6.))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .rounded_full()
                            .bg(theme::info_bg())
                            .text_size(px(11.))
                            .text_color(theme::accent_text())
                            .cursor_pointer()
                            .child(
                                icons::icon("message")
                                    .size(px(12.))
                                    .text_color(theme::accent_text()),
                            )
                            .child(count.to_string())
                            .on_click(move |_: &ClickEvent, _, cx| {
                                show(PageEvent::Notes { ix, old, first }, cx);
                            })
                    })),
            )
            // In the margin left of the block (and of its run's line), on its first line.
            .child(
                div()
                    .id(("page-comment", k * 2 + old as usize))
                    .absolute()
                    .top_0()
                    .left(px(-(SIDE - 1. + inset)))
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .invisible()
                    .group_hover(group_name, |s| s.visible())
                    .bg(theme::floating())
                    .text_color(theme::muted())
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::text()))
                    .child(icons::icon("plus").size(px(14.)))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        write(PageEvent::Comment { ix, old, first }, cx)
                    }),
            )
            .into_any_element()
    }
}

/// A page's type: the interface's, its words in the body's ink, its titles in the text's (The Design's `.md2`).
fn page_text<E: Styled>(el: E) -> E {
    el.font_family(theme::ui_font())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(theme::body())
}

/// "1 section removed: Known issues", and a click shows it where it was.
fn fold_line(names: &[String], open: bool, key: (String, u32), on: OnPage, k: usize) -> AnyElement {
    let what = match names.len() {
        1 => "1 section removed".to_owned(),
        n => format!("{n} sections removed"),
    };
    div()
        .id(("page-fold", k))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .h(px(28.))
        .rounded(px(4.))
        .bg(theme::removed_line())
        .text_size(px(12.))
        .text_color(theme::removed())
        .cursor_pointer()
        .child(icons::icon("x").size(px(13.)).text_color(theme::removed()))
        .child(div().flex_none().child(format!("{what}:")))
        .child(
            hover::cut(
                gpui::SharedString::from(format!("{what}-names")),
                names.join(", "),
            )
            .flex_1()
            .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            div()
                .text_color(theme::faint())
                .child(if open { "hide" } else { "show" }),
        )
        .on_click(move |_: &ClickEvent, _, cx| on(PageEvent::Fold(key.0.clone(), key.1), cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_added_in_one_go_is_one_block() {
        let rows = mddiff::diff(
            "# App\n\nWhat it is.\n",
            "# App\n\nWhat it is.\n\n## Docs\n\nSee docs.\n",
        );
        let changes: Vec<Change> = rows.iter().map(|r| r.change).collect();
        assert_eq!(
            changes,
            [Change::Same, Change::Same, Change::Added, Change::Added]
        );
        assert_eq!(run_end(&rows, 0), 1);
        assert_eq!(run_end(&rows, 2), 4);
        // Its text stands close under the title; what was added stands apart.
        assert_eq!(space_over(&rows, 1), 6.);
        assert_eq!(space_over(&rows, 2), 12.);
        assert_eq!(space_over(&rows, 3), 6.);
    }

    #[test]
    fn documents_read_as_source_are_kept_per_repository() {
        let text = "a\tREADME.md\nb\tdocs/x.md\n";
        assert_eq!(
            source_paths(text, "a"),
            HashSet::from(["README.md".to_owned()])
        );
        let paths = HashSet::from(["CHANGELOG.md".to_owned()]);
        let saved = with_source_paths(text, "a", &paths);
        assert_eq!(saved, "a\tCHANGELOG.md\nb\tdocs/x.md\n");
        assert_eq!(
            source_paths(&saved, "b"),
            HashSet::from(["docs/x.md".to_owned()])
        );
    }
}
