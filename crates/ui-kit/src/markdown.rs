//! Comment bodies drawn as markdown (parsed by `artoo_core::markdown`): GitLab discussions are written in it, so
//! the raw text reads badly. *Rich* draws it formatted, *Raw* shows the text as written; the choice
//! is a setting (⌥M), and a comment without markdown looks the same either way.

use crate::diagrams::{Ask, Drawn};
use crate::hover::Hover;
use crate::pictures::{Picture, Pictures};
use crate::{icons, px, theme};
use artoo_core::highlight;
use artoo_core::markdown::{self, Block, Extent, Helper, ImageSize, Inline, Mark};
use gpui::{
    AnyElement, App, Div, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText,
    MouseButton, SharedString, StrikethroughStyle, StyledText, TextLayout, div, prelude::*,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// The images a document draws, by the path it writes: the decoded image and its size.
pub type DocPictures = HashMap<String, Picture>;

/// A selection in the text of one comment. The comment's text blocks (paragraphs, headings, list
/// items, lines of code) are numbered in reading order; an end is (block, byte in it).
#[derive(Clone, Debug)]
pub struct TextSel {
    pub note: SharedString,
    pub anchor: (usize, usize),
    pub head: (usize, usize),
    /// The blocks' text, for copying.
    pub texts: Rc<RefCell<Vec<String>>>,
}

impl TextSel {
    /// Its two ends, first then last: (block, byte in it).
    pub fn ends(&self) -> ((usize, usize), (usize, usize)) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    /// What is selected in block `block` of length `len`.
    fn in_block(&self, block: usize, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ends();
        if block < start.0 || block > end.0 || start == end {
            return None;
        }
        let from = if block == start.0 { start.1 } else { 0 };
        let to = if block == end.0 { end.1 } else { len };
        (from < to).then_some(from..to.min(len))
    }

    /// The selected text, blocks joined by line breaks; `None` when nothing is selected.
    pub fn text(&self) -> Option<String> {
        let (start, end) = self.ends();
        if start == end {
            return None;
        }
        let texts = self.texts.borrow();
        let parts: Vec<&str> = (start.0..=end.0)
            .filter_map(|b| {
                let t = texts.get(b)?;
                let range = self.in_block(b, t.len())?;
                t.get(range)
            })
            .collect();
        let copied = parts.join("\n").replace(MARK_PAD, "").replace(CODE_PAD, "");
        Some(copied.trim_matches(CODE_PAD_CHAR).to_owned())
    }
}

/// A press in a comment's text.
pub enum Press {
    Down {
        note: SharedString,
        block: usize,
        at: usize,
        clicks: usize,
        shift: bool,
        texts: Rc<RefCell<Vec<String>>>,
    },
    Drag {
        note: SharedString,
        block: usize,
        at: usize,
    },
}

/// Where a comment's text sends its presses.
pub type OnPress = Rc<dyn Fn(Press, &mut App)>;
/// A link clicked in a comment: `true` when the app followed it itself.
pub type OnLink = Rc<dyn Fn(&str, &mut App) -> bool>;
/// A link's address in the browser (⌘/Ctrl-click): a tracker's key has the tracker's own address, which the kit cannot
/// name; none when it has none.
pub type OnBrowser = Rc<dyn Fn(&str, &App) -> Option<String>>;
/// A link right-clicked at a window position: `true` when the app knows the link and its menu opened.
pub type OnLinkMenu = Rc<dyn Fn(&str, gpui::Point<gpui::Pixels>, &mut App) -> bool>;
/// The `@login` mention or the link under the pointer and where it is drawn, or `None` off both: the
/// workspace shows the person's card (#51, X62) or the link's (`has_card`) when the pointer rests there.
pub type OnMention = Rc<dyn Fn(Option<(String, gpui::Bounds<gpui::Pixels>)>, &mut App)>;

/// The address a tracker's issue key is a link to (`artoo_shell_api::issues`): the app follows it, the browser
/// never.
pub const ISSUE_SCHEME: &str = "artoo-issue:";

/// The address of a file of this computer a text names (`artoo_core::named`), found by the tab while it is there: the
/// app opens it, the browser never.
pub const FILE_SCHEME: &str = "artoo-file:";

/// Whether a link at `address` has a card on a long hover: an issue key's, or a web address.
pub fn has_card(address: &str) -> bool {
    address.starts_with(ISSUE_SCHEME)
        || address.starts_with("https://")
        || address.starts_with("http://")
}

/// A picture from the web clicked, by its address as the text writes it: the page opens it whole (#211).
pub type OnImage = Rc<dyn Fn(&str, &mut gpui::Window, &mut App)>;

/// The links a text has without being written as links (a request's `!398`): each one's bytes and its address,
/// in order and apart. The tab gives its features' (`artoo_shell_api::links`, #171).
pub type FindLinks = Rc<dyn Fn(&str, &App) -> Vec<(Range<usize>, String)>>;

/// A mark drawn in the text before a found link (Design round 85: an issue key's tracker), as the link's card draws
/// its source: the glyph of the tab it opens in, or the source's letters in its hue.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkMark {
    Glyph(&'static str),
    Letters(String, gpui::Rgba),
}

/// The mark a found link has, by its address; none draws the link alone.
pub type MarkOf = Rc<dyn Fn(&str, &App) -> Option<LinkMark>>;

/// The room a link's mark takes in its text: narrow no-break spaces, so the mark stays on its link's line. A copy
/// leaves it out (`TextSel::text`).
pub const MARK_PAD: &str = "\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}";

/// A mark's side, Design's 14.
const MARK_SIDE: f32 = 14.;

/// Selecting in comments: the selection now, and where presses go.
#[derive(Clone)]
pub struct Selecting {
    pub current: Option<TextSel>,
    pub on: OnPress,
    /// GitLab links into the open project open in the app (⌘-click: the browser).
    pub link: OnLink,
    /// A key's address in the browser, for ⌘/Ctrl-click; none, a key follows the plain click.
    pub browser: Option<OnBrowser>,
    /// A right click on a link opens its menu; none, a right click on a link is the text's.
    pub link_menu: Option<OnLinkMenu>,
    pub mention: OnMention,
    /// The links found in its text, drawn and followed as the written ones are.
    pub find: FindLinks,
    /// The mark before a found link, by its address (an issue key's tracker); none draws links alone.
    pub mark: Option<MarkOf>,
    /// Where a picture's click goes, when its page opens it whole (#211); none, its address opens.
    pub image: Option<OnImage>,
    /// The picture open whole now, by its address as written: drawn marked where it stands.
    pub shown: Option<String>,
    /// Where the text is, said over a diagram opened whole (`!398 · description`).
    pub place: Option<SharedString>,
}

/// Where relative links of a comment point: GitLab writes uploads as `/uploads/…`, relative to the
/// project, and other pages relative to the host.
pub fn resolve(url: &str, base: Option<&str>) -> String {
    let Some(base) = base.filter(|_| url.starts_with('/')) else {
        return url.to_owned();
    };
    if url.starts_with("/uploads/") {
        return format!("{base}{url}");
    }
    let host_end = base
        .find("://")
        .and_then(|s| base[s + 3..].find('/').map(|i| s + 3 + i))
        .unwrap_or(base.len());
    format!("{}{url}", &base[..host_end])
}

/// A comment's body: formatted when `rich` and it has markdown, else the text as written.
/// `key` makes the ids of its links unique among the comments on screen.
/// With `sel`, its text can be selected with the mouse (a drag, a double click for a word, three
/// for a block) and copied.
pub fn body(
    text: &str,
    rich: bool,
    key: impl Into<SharedString>,
    base: Option<&str>,
    sel: Option<Selecting>,
    cx: &App,
) -> AnyElement {
    drawn(text, rich, key.into(), base, sel, None, None, cx)
}

/// `body` of a Markdown file read in Code (The Design's 114): a page's headings, its code on chips as a comment's.
pub fn page_body(
    text: &str,
    key: impl Into<SharedString>,
    sel: Option<Selecting>,
    cx: &App,
) -> AnyElement {
    let mut ctx = Ctx {
        app: cx,
        key: key.into(),
        next: 0,
        base: None,
        sel,
        blocks: 0,
        texts: Rc::default(),
        doc: None,
        titles: true,
        pictures: crate::pictures::get(cx),
        cites: None,
        replaces: None,
        foot: None,
    };
    blocks_of(&markdown::parse(text), &mut ctx).into_any_element()
}

/// The lines a suggested change replaces, given its fence (`suggestion:-2+0`).
pub type Replaces<'a> = dyn Fn(&str) -> Vec<String> + 'a;

/// What stands at a suggested change's foot, given its fence and the lines it puts in: Apply and Add to the batch
/// (Design round 70 D1). None, nothing.
pub type SuggestFoot<'a> = dyn Fn(&str, &str) -> Option<AnyElement> + 'a;

/// `body` of a comment on a diff's line: a suggested change in it shows the lines it replaces (`replaces`, given the
/// fence) over the lines it would put in (Design round 70, D1).
#[allow(clippy::too_many_arguments)]
pub fn body_suggesting(
    text: &str,
    rich: bool,
    key: impl Into<SharedString>,
    base: Option<&str>,
    sel: Option<Selecting>,
    replaces: &Replaces<'_>,
    foot: Option<&SuggestFoot<'_>>,
    cx: &App,
) -> AnyElement {
    drawn(
        text,
        rich,
        key.into(),
        base,
        sel,
        None,
        Some((replaces, foot)),
        cx,
    )
}

/// `text` formatted, each of its top-level blocks — its paragraphs, counted from 1 — drawn as `wrap` has it (#241:
/// a request's description, + on each for a note to the agent). One selection runs across them as in `body`.
pub fn paragraphs(
    text: &str,
    key: impl Into<SharedString>,
    base: Option<&str>,
    sel: Option<Selecting>,
    cx: &App,
    mut wrap: impl FnMut(u32, AnyElement) -> AnyElement,
) -> Div {
    let mut ctx = Ctx {
        app: cx,
        key: key.into(),
        next: 0,
        base: base.map(str::to_owned),
        sel,
        blocks: 0,
        texts: Rc::default(),
        doc: None,
        titles: false,
        pictures: crate::pictures::get(cx),
        cites: None,
        replaces: None,
        foot: None,
    };
    let blocks = markdown::parse(text);
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .children((1..).zip(&blocks).map(|(n, b)| wrap(n, block(b, &mut ctx))))
}

/// An agent's words, formatted, with its cites (links of [`CITE_SCHEME`]) drawn in the text.
pub fn body_cited(text: &str, key: impl Into<SharedString>, cites: Cites, cx: &App) -> AnyElement {
    drawn(text, true, key.into(), None, None, Some(cites), None, cx)
}

/// `body` with `cites` in its sentences.
pub fn body_citing(
    text: &str,
    rich: bool,
    key: impl Into<SharedString>,
    sel: Option<Selecting>,
    cites: Cites,
    cx: &App,
) -> AnyElement {
    drawn(text, rich, key.into(), None, sel, Some(cites), None, cx)
}

#[allow(clippy::too_many_arguments)]
fn drawn(
    text: &str,
    rich: bool,
    key: SharedString,
    base: Option<&str>,
    sel: Option<Selecting>,
    cites: Option<Cites>,
    suggesting: Option<(&Replaces<'_>, Option<&SuggestFoot<'_>>)>,
    cx: &App,
) -> AnyElement {
    let (replaces, foot) = suggesting.unzip();
    let mut ctx = Ctx {
        app: cx,
        key,
        next: 0,
        base: base.map(str::to_owned),
        sel,
        blocks: 0,
        texts: Rc::default(),
        doc: None,
        titles: false,
        pictures: crate::pictures::get(cx),
        cites,
        replaces,
        foot: foot.flatten(),
    };
    let blocks = rich.then(|| markdown::parse(text));
    // `:warning:` is its emoji in a comment of plain words too, and in one read Raw (the owner, 2026-12-29).
    let shown = artoo_core::emoji::shortcodes(text);
    let text = shown.as_ref();
    match blocks.filter(|b| markdown::is_rich(b)) {
        Some(blocks) => blocks_of(&blocks, &mut ctx).into_any_element(),
        // As written, its found links alone drawn as links (a commit's message with a `!398`).
        None if !found(text, &[], &ctx).is_empty() => {
            let plain = Inline {
                text: text.to_owned(),
                ..Default::default()
            };
            inline_drawn(&plain, false, &mut ctx)
        }
        None => {
            let styled = StyledText::new(text.to_owned());
            let layout = styled.layout().clone();
            text_block(styled.into_any_element(), layout, text, &mut ctx)
        }
    }
}

/// One block of a changed document (#11): headings as a request's description has them, images from `pictures`,
/// the diff's marks on words and list items.
pub fn doc_block(
    block: &Block,
    key: impl Into<SharedString>,
    pictures: Rc<DocPictures>,
    sel: Selecting,
    cx: &App,
) -> AnyElement {
    self::block(block, &mut doc_ctx(key.into(), pictures, sel, cx))
}

fn doc_ctx<'a>(
    key: SharedString,
    pictures: Rc<DocPictures>,
    sel: Selecting,
    cx: &'a App,
) -> Ctx<'a> {
    Ctx {
        app: cx,
        key,
        next: 0,
        base: None,
        sel: Some(sel),
        blocks: 0,
        texts: Rc::default(),
        doc: Some(pictures),
        titles: true,
        pictures: crate::pictures::get(cx),
        cites: None,
        replaces: None,
        foot: None,
    }
}

/// Does `text` look different as markdown? Only then is the Rich/Raw switch worth showing.
pub fn has_markdown(text: &str) -> bool {
    markdown::is_rich(&markdown::parse(text))
}

/// The scheme of a link that is a `path:line` of the agent's folder (#220): drawn as the file's glyph and the words
/// in a hairline box, in the text. Its label starts with [`CITE_PAD`], the glyph's room.
pub const CITE_SCHEME: &str = "artoo-cite:";
/// What a cite's label starts and ends with: room for the glyph before the name, and the box's end.
pub const CITE_PAD: (&str, &str) = ("\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}", "\u{a0}");

/// What answers a click on a cite, given its address after the scheme.
pub type CiteOpen = Rc<dyn Fn(&str, &mut App)>;
/// The card a cite's hover shows, for that address.
pub type CiteHover = Rc<dyn Fn(&str, &mut App) -> gpui::AnyView>;

/// What a cite does.
#[derive(Clone)]
pub struct Cites {
    pub open: CiteOpen,
    pub card: CiteHover,
}

struct Ctx<'a> {
    /// What its links are found with (`Selecting::find`).
    app: &'a App,
    key: SharedString,
    next: usize,
    base: Option<String>,
    sel: Option<Selecting>,
    /// Text blocks drawn so far: the next one's number.
    blocks: usize,
    texts: Rc<RefCell<Vec<String>>>,
    /// Drawn as a page (a changed document), with its images.
    doc: Option<Rc<DocPictures>>,
    /// Its headings a page's: a changed document's, a file read in Code (The Design's 114).
    titles: bool,
    /// Images from the web (the port hosts provides).
    pictures: Option<Arc<dyn Pictures>>,
    cites: Option<Cites>,
    /// The lines a suggested change replaces, given its fence (`suggestion:-2+0`): a comment on a diff's line.
    replaces: Option<&'a Replaces<'a>>,
    /// What stands at a suggested change's foot (Apply, Add to the batch).
    foot: Option<&'a SuggestFoot<'a>>,
}

/// A block of text that can be selected: numbered, its selection painted under it, the mouse
/// turned into presses. Without a `Selecting`, the text alone.
fn text_block(text_el: AnyElement, layout: TextLayout, text: &str, ctx: &mut Ctx) -> AnyElement {
    let Some(sel) = ctx.sel.clone() else {
        return div().child(text_el).into_any_element();
    };
    let block = ctx.blocks;
    ctx.blocks += 1;
    {
        let mut texts = ctx.texts.borrow_mut();
        if texts.len() <= block {
            texts.resize(block + 1, String::new());
        }
        texts[block] = text.to_owned();
    }
    line_block(
        text_el,
        layout,
        ctx.key.clone(),
        block,
        ctx.texts.clone(),
        sel,
    )
}

/// Block `block` of the text named `note`, whose blocks' texts are `texts`, selectable: the
/// selection painted under it, the mouse turned into presses. A text drawn a row at a time (a
/// file in Code) makes each line one, so a selection runs across rows.
pub fn line_block(
    text_el: AnyElement,
    layout: TextLayout,
    note: SharedString,
    block: usize,
    texts: Rc<RefCell<Vec<String>>>,
    sel: Selecting,
) -> AnyElement {
    let len = texts.borrow().get(block).map_or(0, String::len);
    let range = sel
        .current
        .as_ref()
        .filter(|s| s.note == note)
        .and_then(|s| s.in_block(block, len));
    let (for_paint, for_down, for_move) = (layout.clone(), layout.clone(), layout);
    let (on_down, on_move) = (sel.on.clone(), sel.on);
    let (note_down, note_move) = (note.clone(), note);
    div()
        .relative()
        .cursor_text()
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    if let Some(r) = range.clone() {
                        paint_selection(&for_paint, r, window);
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(text_el)
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            let at = crate::input::nearest_index(&for_down, event.position).min(len);
            on_down(
                Press::Down {
                    note: note_down.clone(),
                    block,
                    at,
                    clicks: event.click_count,
                    shift: event.modifiers.shift,
                    texts: texts.clone(),
                },
                cx,
            );
        })
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button == Some(MouseButton::Left) {
                let at = crate::input::nearest_index(&for_move, event.position).min(len);
                on_move(
                    Press::Drag {
                        note: note_move.clone(),
                        block,
                        at,
                    },
                    cx,
                );
            }
        })
        .into_any_element()
}

/// The selection's tint over `range` of a laid-out text, line by line as it wraps.
fn paint_selection(layout: &TextLayout, range: Range<usize>, window: &mut gpui::Window) {
    use gpui::{Bounds, fill, point};
    let (Some(start), Some(end)) = (
        layout.position_for_index(range.start),
        layout.position_for_index(range.end),
    ) else {
        return;
    };
    let height = layout.line_height();
    let bounds = layout.bounds();
    let tint = theme::selection();
    let mut rect = |x0: gpui::Pixels, x1: gpui::Pixels, y: gpui::Pixels| {
        if x1 > x0 {
            window.paint_quad(fill(
                Bounds::from_corners(point(x0, y), point(x1, y + height)),
                tint,
            ));
        }
    };
    if start.y == end.y {
        rect(start.x, end.x, start.y);
        return;
    }
    rect(start.x, bounds.right(), start.y);
    let mut y = start.y + height;
    while y < end.y {
        rect(bounds.left(), bounds.right(), y);
        y += height;
    }
    rect(bounds.left(), end.x, end.y);
}

fn blocks_of(blocks: &[Block], ctx: &mut Ctx) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(if ctx.titles { 10. } else { 6. }))
        .children(blocks.iter().map(|b| block(b, ctx)))
}

/// A paragraph or a table's cell with images: the images drawn, at most as wide as the room — alone, or under the
/// words when it has some. In a comment, once every image of it has come in from the
/// web (`crate::pictures`); until then its links, as written.
fn pictures(i: &Inline, ctx: &mut Ctx) -> Option<AnyElement> {
    let images: Vec<Written> = i
        .spans
        .iter()
        .filter(|s| s.style.image)
        .map(|s| Written {
            src: s.link.clone().unwrap_or_default(),
            alt: i.text[s.range.clone()].trim().to_owned(),
            size: s.size,
        })
        .collect();
    if images.is_empty()
        || ctx.doc.is_none()
            && images
                .iter()
                .any(|image| web_picture(&image.src, ctx).is_none())
    {
        return None;
    }
    // Drawn, an image needs no link to it among the words.
    let words = i.without_images();
    let row = picture_row(&images, ctx)?;
    Some(if !words.text.trim().is_empty() {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(inline(&words, ctx))
            .child(row)
            .into_any_element()
    } else {
        row
    })
}

/// An image from the web, once it is in: an address, or an upload of the comment's project as
/// GitLab writes it (`/uploads/…`, asked with the host's token).
fn web_picture(src: &str, ctx: &Ctx) -> Option<Picture> {
    let pictures = ctx.pictures.as_ref()?;
    match ctx.base.as_deref() {
        Some(project) if src.starts_with("/uploads/") => pictures.upload(project, src),
        _ => pictures.image(src),
    }
}

/// An image as its document writes it.
struct Written {
    src: String,
    alt: String,
    size: Option<ImageSize>,
}

/// The width an image is drawn at, and its shape (width over height): as written, else its own within 560 × 320. The
/// room it stands in narrows it further, its shape kept.
fn drawn_size(own: Option<(u32, u32)>, written: Option<ImageSize>) -> (gpui::DefiniteLength, f32) {
    let own = own.map(|(w, h)| (w.max(1) as f32, h.max(1) as f32));
    let ImageSize { width, height } = written.unwrap_or_default();
    let shape = match (own, width, height) {
        (Some((w, h)), ..) => w / h,
        (None, Some(Extent::Px(w)), Some(Extent::Px(h))) => w / h,
        _ => 480. / 270.,
    };
    let width = match (width, height) {
        (Some(Extent::Px(w)), _) => px(w).into(),
        (Some(Extent::Share(share)), _) => gpui::relative(share),
        (None, Some(Extent::Px(h))) => px(h * shape).into(),
        _ => px(own.map_or(480., |(w, h)| w * (560. / w).min(320. / h).min(1.))).into(),
    };
    (width, shape)
}

/// A document's images from its pictures, else from the web once they are in (a click opens the address); one not in
/// is named.
fn picture_row(images: &[Written], ctx: &mut Ctx) -> Option<AnyElement> {
    let mut row = div().w_full().flex().flex_wrap().gap(px(8.));
    for Written {
        src,
        alt,
        size: written,
    } in images
    {
        let kept = ctx.doc.as_ref().and_then(|p| p.get(src).cloned());
        let web = kept.is_none().then(|| web_picture(src, ctx)).flatten();
        let Some((image, size)) = kept.or_else(|| web.clone()) else {
            // Not in the repository, not in from the web (yet): its name.
            row = row.child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme::island_border())
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(format!("{alt} · {src}")),
            );
            continue;
        };
        let (width, shape) = drawn_size(size, *written);
        let boxed = div().flex_none().w(width).max_w_full().aspect_ratio(shape);
        let picture = gpui::img(image).size_full().rounded(px(4.));
        if web.is_none() {
            row = row.child(boxed.child(picture));
            continue;
        }
        ctx.next += 1;
        let url = resolve(src, ctx.base.as_deref());
        let opens = ctx.sel.as_ref().and_then(|s| s.image.clone());
        let marked = (ctx.sel.as_ref()).is_some_and(|s| s.shown.as_deref() == Some(src.as_str()));
        let written = src.clone();
        row = row.child(
            boxed
                .id(ElementId::NamedInteger(ctx.key.clone(), ctx.next as u64))
                .relative()
                .cursor_pointer()
                .on_click(move |_, window, cx| match &opens {
                    Some(open) => open(&written, window, cx),
                    None => cx.open_url(&url),
                })
                .child(picture)
                // The one open whole stays marked while it is (#211), a ring that moves nothing.
                .when(marked, |s| {
                    s.child(
                        div()
                            .absolute()
                            .top(px(-3.))
                            .left(px(-3.))
                            .right(px(-3.))
                            .bottom(px(-3.))
                            .rounded(px(6.))
                            .border_2()
                            .border_color(theme::accent_mark()),
                    )
                }),
        );
    }
    Some(row.into_any_element())
}

fn block(block: &Block, ctx: &mut Ctx) -> AnyElement {
    match block {
        Block::Paragraph(i) => pictures(i, ctx).unwrap_or_else(|| inline(i, ctx)),
        // A document's as The Design's rendered page has them (`.md2`): its title 20, a section's 15, no README's rules
        // under them.
        Block::Heading(level, i) => {
            let (weight, size, line) = match (ctx.titles, level) {
                (true, 1) => (FontWeight::SEMIBOLD, 20., 24.),
                (true, 2) => (FontWeight::SEMIBOLD, 15., 20.),
                (true, _) => (FontWeight::SEMIBOLD, 13., 20.),
                (false, 1) => (FontWeight::BOLD, 16., 22.),
                (false, 2) => (FontWeight::BOLD, 14., 20.),
                (false, _) => (FontWeight::BOLD, 13., 18.),
            };
            div()
                .font_weight(weight)
                .text_size(px(size))
                .line_height(px(line))
                .when(ctx.titles, |s| s.text_color(theme::text()))
                .child(inline(i, ctx))
                .into_any_element()
        }
        Block::Code { lang, text, marks } if crate::diagrams::is_diagram(lang) => {
            diagram(Ask::new(text.clone()), lang, marks, ctx)
        }
        Block::Code { lang, text, marks } => code_block(lang, text, marks, None, ctx),
        Block::Quote(blocks) => blocks_of(blocks, ctx)
            .pl(px(10.))
            .border_l_2()
            .border_color(theme::faint())
            .text_color(theme::muted())
            .into_any_element(),
        Block::List { start, items } => div()
            .flex()
            .flex_col()
            .gap(px(if items.iter().any(|i| i.task.is_some()) {
                0.
            } else {
                2.
            }))
            .children(items.iter().enumerate().map(|(n, item)| {
                // A task as The Design draws one (`.task`): its square, 15, the done one green, 8 from the words, 26
                // high, the words in the body's ink, done or not.
                let marker = match (item.task, start) {
                    (Some(done), _) => {
                        crate::icons::icon(if done { "check-square" } else { "square" })
                            .size(px(15.))
                            .text_color(if done { theme::added() } else { theme::muted() })
                            .into_any_element()
                    }
                    (None, Some(s)) => format!("{}.", s + n as u64).into_any_element(),
                    (None, None) => "•".into_any_element(),
                };
                let task = item.task.is_some();
                div()
                    .flex()
                    .gap(px(if task { 8. } else { 6. }))
                    .when(task, |s| s.min_h(px(26.)).items_center())
                    .when(item.mark == Some(Mark::Added), |s| {
                        s.bg(theme::added_line()).rounded(px(3.))
                    })
                    .when(item.mark == Some(Mark::Removed), |s| {
                        s.bg(theme::removed_line())
                            .rounded(px(3.))
                            .opacity(0.7)
                            .line_through()
                    })
                    .child(
                        div()
                            .flex_none()
                            .when(!task, |s| s.min_w(px(14.)))
                            .text_color(theme::faint())
                            .child(marker),
                    )
                    .child(blocks_of(&item.blocks, ctx).flex_1().min_w_0().gap(px(2.)))
            }))
            .into_any_element(),
        Block::Table { head, rows } => {
            let row = |cells: &[Inline], header: bool, ctx: &mut Ctx| {
                div()
                    .flex()
                    .when(header, |s| {
                        s.font_weight(FontWeight::SEMIBOLD).bg(theme::hover())
                    })
                    .children(cells.iter().map(|c| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(6.))
                            .py(px(2.))
                            .border_r_1()
                            .border_color(theme::island_border())
                            .child(pictures(c, ctx).unwrap_or_else(|| inline(c, ctx)))
                    }))
            };
            let header = row(head, true, ctx);
            let body: Vec<Div> = rows
                .iter()
                .map(|r| {
                    row(r, false, ctx)
                        .border_t_1()
                        .border_color(theme::island_border())
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .rounded(px(4.))
                .border_1()
                .border_color(theme::island_border())
                .overflow_hidden()
                .child(header)
                .children(body)
                .into_any_element()
        }
        Block::Rule => div()
            .h(px(1.))
            .my(px(2.))
            .bg(theme::island_border())
            .into_any_element(),
        // HTML's `<details>` (#231): the markdown here is drawn without state of its own, so there
        // is no fold to click: the summary in bold, its body under it.
        Block::Details { summary, body } => div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(inline(summary, ctx)),
            )
            .child(blocks_of(body, ctx).pl(px(10.)))
            .into_any_element(),
        // HTML's `align="center"` (#231).
        Block::Centered(blocks) => blocks_of(blocks, ctx)
            .items_center()
            .text_center()
            .into_any_element(),
    }
}

/// A fenced block: highlighted by its language; GitLab's and GitHub's `suggestion` blocks as a suggested change —
/// the lines it replaces, when the comment knows them, over the lines it would put in (Design round 70, D1).
/// `bad`: the line at fault, where the block is one that could not be drawn.
fn code_block(
    lang: &str,
    text: &str,
    marks: &[(usize, Mark)],
    bad: Option<usize>,
    ctx: &mut Ctx,
) -> AnyElement {
    let suggestion = lang.starts_with("suggestion");
    // A document's, as The Design's rendered page has it (`.md2 pre`).
    let doc = ctx.doc.is_some() && !suggestion;
    // A diagram's source stands in the diagram's own frame (`framed`), and a document's beside its text.
    let source = crate::diagrams::is_diagram(lang);
    let page = doc || source;
    let spans = if suggestion {
        vec![Vec::new(); text.lines().count()]
    } else {
        highlight::highlight_lang(lang, text)
    };
    let replaced: Vec<String> = match ctx.replaces {
        Some(replaces) if suggestion => replaces(lang),
        _ => Vec::new(),
    };
    // A suggested change's lines carry their sign, as a diff's do.
    let sign = |sign: &'static str, color: gpui::Rgba| {
        div().flex_none().w(px(18.)).text_color(color).child(sign)
    };
    let replaced_rows: Vec<Div> = (replaced.iter())
        .map(|line| {
            div()
                .px(px(10.))
                .flex()
                .bg(theme::removed_line())
                .child(sign("-", theme::removed()))
                .child(div().min_w_0().child(if line.is_empty() {
                    " ".to_owned()
                } else {
                    line.clone()
                }))
        })
        .collect();
    let lines: Vec<Div> = text
        .split('\n')
        .enumerate()
        .map(|(n, line)| {
            let runs = spans.get(n).cloned().unwrap_or_default();
            let styled = StyledText::new(if line.is_empty() {
                " ".to_owned()
            } else {
                line.to_owned()
            })
            .with_highlights(
                runs.into_iter()
                    .filter(|s| s.range.end <= line.len())
                    .map(|s| {
                        (
                            s.range,
                            HighlightStyle {
                                color: Some(theme::code(s.color)),
                                font_style: s.italic.then_some(FontStyle::Italic),
                                font_weight: s.bold.then_some(gpui::FontWeight::SEMIBOLD),
                                ..Default::default()
                            },
                        )
                    }),
            );
            let layout = styled.layout().clone();
            // In a changed document, a line added or removed (#11).
            let mark = marks.iter().find(|(at, _)| *at == n).map(|(_, m)| *m);
            div()
                .px(px(match (source && !doc, suggestion || doc) {
                    (true, _) => 14.,
                    (_, true) => 10.,
                    _ => 8.,
                }))
                .when(suggestion, |s| {
                    s.flex()
                        .bg(theme::added_line())
                        .text_color(theme::added())
                        .child(sign("+", theme::added()))
                })
                .when(mark == Some(Mark::Added), |s| s.bg(theme::added_line()))
                .when(mark == Some(Mark::Removed), |s| {
                    s.bg(theme::removed_line()).opacity(0.7).line_through()
                })
                .when(bad == Some(n), |s| s.bg(theme::removed_line()))
                .child(div().min_w_0().child(text_block(
                    styled.into_any_element(),
                    layout,
                    line,
                    ctx,
                )))
        })
        .collect();
    // Under a suggested change: Apply and Add to the batch, where the comment can be applied (Design round 70 D1).
    let foot = ctx
        .foot
        .filter(|_| suggestion)
        .and_then(|foot| foot(lang, text));
    div()
        .flex()
        .flex_col()
        .rounded(px(match (suggestion || source, doc) {
            (true, _) => 8.,
            (_, true) => 6.,
            _ => 4.,
        }))
        .border_1()
        .border_color(theme::island_border())
        .when(!suggestion && !page, |s| s.bg(theme::editor()))
        .when(page, |s| s.bg(theme::overlay(3)))
        .overflow_hidden()
        .children(suggestion.then(|| {
            div()
                .px(px(10.))
                .h(px(30.))
                .flex()
                .items_center()
                .gap(px(6.))
                .bg(theme::overlay(2))
                .border_b_1()
                .border_color(theme::island_border())
                .font_family(theme::ui_font())
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(
                    icons::icon("pencil")
                        .size(px(12.))
                        .text_color(theme::muted()),
                )
                .child("Suggested change")
        }))
        .child(
            div()
                .py(px(match (suggestion, doc) {
                    (true, _) => 0.,
                    (_, true) => 5.,
                    _ if source => 10.,
                    _ => 4.,
                }))
                .font_family(theme::code_font())
                .text_size(px(if suggestion || page { 12. } else { 11.5 }))
                .line_height(px(match (suggestion, page) {
                    (true, _) => 22.,
                    (_, true) => 20.,
                    _ => 16.,
                }))
                .text_color(if page {
                    theme::text()
                } else {
                    theme::code_text()
                })
                .children(replaced_rows)
                .children(lines),
        )
        .children(foot)
        .into_any_element()
}

/// The most a diagram is tall in its text; opened, it takes the window.
const DIAGRAM_TALL: f32 = 520.;

/// A diagram in a frame (Design round 100, B1): a click opens it over the window, two buttons under the pointer show
/// its source and copy it as an image. One that cannot be drawn is its source, the line at fault marked, and why
/// (B4).
fn diagram(ask: Ask, lang: &str, marks: &[(usize, Mark)], ctx: &mut Ctx) -> AnyElement {
    let Some(diagrams) = crate::diagrams::get(ctx.app) else {
        return code_block(lang, &ask.source, marks, None, ctx);
    };
    ctx.next += 1;
    let at: SharedString = format!("{}-diagram-{}", ctx.key, ctx.next).into();
    let source = crate::diagrams::shows_source(&at, ctx.app);
    let drawn = diagrams.draw(&ask, ctx.app);
    if let Drawn::Not { line, why } = drawn {
        let source = code_block(lang, &ask.source, marks, line, ctx);
        return div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(source)
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(theme::muted())
                    .child(
                        icons::icon("alert")
                            .size(px(14.))
                            .mt(px(1.))
                            .flex_none()
                            .text_color(theme::warning()),
                    )
                    .child(div().min_w_0().child(format!("Not drawn: {why}"))),
            )
            .into_any_element();
    }
    let tool = |id: &str, icon: &'static str| {
        crate::components::icon_button(
            SharedString::from(format!("{at}-{id}")),
            icon,
            crate::components::Size::Inner,
        )
    };
    let (group, turned) = (SharedString::from(format!("{at}-group")), at.clone());
    let (copies, copied) = (diagrams.clone(), ask.clone());
    let tools = div()
        .absolute()
        .top(px(8.))
        .right(px(8.))
        .p(px(2.))
        .flex()
        .gap(px(2.))
        .rounded(px(6.))
        .bg(theme::floating())
        .border_1()
        .border_color(theme::island_border())
        .invisible()
        .group_hover(group.clone(), |s| s.visible())
        .child(
            // An id for each: turned under the pointer, the hover's words are the new button's.
            match source {
                true => tool("drawing", "image"),
                false => tool("source", "code"),
            }
            .tip(if source {
                "Show the diagram"
            } else {
                "Show its source"
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                crate::diagrams::toggle_source(turned.clone(), cx)
            }),
        )
        .child(
            tool("copy", "copy")
                .tip("Copy as an image")
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    copies.copy(&copied, window, cx)
                }),
        );
    let body = match drawn {
        _ if source => code_block(lang, &ask.source, marks, None, ctx),
        Drawn::Picture(image, (w, h)) => {
            let k = (DIAGRAM_TALL / h).min(1.);
            let place = (ctx.sel.as_ref())
                .and_then(|s| s.place.clone())
                .unwrap_or_default();
            framed()
                .id(at)
                .cursor_pointer()
                // Its click is its own: a description's under it writes in it.
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    diagrams.open(&ask, place.clone(), window, cx)
                })
                .child(
                    gpui::img(image)
                        .w(px(w * k))
                        .max_w_full()
                        .aspect_ratio(w / h),
                )
                .into_any_element()
        }
        _ => framed()
            .id(at)
            .on_click(|_, _, cx| cx.stop_propagation())
            .h(px(120.))
            .text_size(px(12.))
            .text_color(theme::faint())
            .child("Drawing the diagram…")
            .into_any_element(),
    };
    div()
        .group(group)
        .relative()
        .child(body)
        .child(tools)
        .into_any_element()
}

fn framed() -> Div {
    div()
        .w_full()
        .px(px(14.))
        .py(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::overlay(3))
}

/// Which side of a changed document a diagram is drawn for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Before,
    Now,
    /// The two beside each other: a page that shows one column.
    Both,
}

/// A diagram a commit changed (Design round 100, B3): before with what went in red, now with what is new in green.
/// `None` when the two blocks are not a diagram's.
pub fn changed_diagram(
    (old, new): (&Block, &Block),
    side: Side,
    key: impl Into<SharedString>,
    pictures: Rc<DocPictures>,
    sel: Selecting,
    cx: &App,
) -> Option<AnyElement> {
    let (
        Block::Code {
            lang,
            text: was,
            marks: gone,
        },
        Block::Code {
            lang: to,
            text: now,
            marks: come,
        },
    ) = (old, new)
    else {
        return None;
    };
    if !crate::diagrams::is_diagram(lang) || !crate::diagrams::is_diagram(to) {
        return None;
    }
    let mut ctx = doc_ctx(key.into(), pictures, sel, cx);
    let before = |ctx: &mut Ctx| {
        let ask = Ask::new(was.clone()).against(now.clone(), Mark::Removed);
        diagram(ask, lang, gone, ctx)
    };
    let after = |ctx: &mut Ctx| {
        let ask = Ask::new(now.clone()).against(was.clone(), Mark::Added);
        diagram(ask, to, come, ctx)
    };
    Some(match side {
        Side::Before => before(&mut ctx),
        Side::Now => after(&mut ctx),
        Side::Both => {
            let sides = [before(&mut ctx), after(&mut ctx)];
            div()
                .flex()
                .gap(px(12.))
                .children(sides.map(|d| div().flex_1().min_w_0().child(d)))
                .into_any_element()
        }
    })
}

/// The token's username: a mention of it is drawn on the attention tint (#51). Set each frame.
static ME: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn set_me(login: Option<&str>) {
    if let Ok(mut me) = ME.lock()
        && me.as_str() != login.unwrap_or_default()
    {
        *me = login.unwrap_or_default().to_owned();
    }
}

/// A paragraph's text with its styles; links open in the browser.
/// The links found in `text` (`Selecting::find`) where no span is (`taken`: a written link, code, bold…) and no
/// mention is: what is written wins.
fn found(text: &str, taken: &[Range<usize>], ctx: &Ctx) -> Vec<(Range<usize>, String)> {
    let Some(sel) = ctx.sel.as_ref() else {
        return Vec::new();
    };
    let mentions = markdown::mentions(text);
    (sel.find)(text, ctx.app)
        .into_iter()
        // A document names files all through: its words stay words.
        .filter(|(_, url)| ctx.doc.is_none() || !url.starts_with(FILE_SCHEME))
        .filter(|(r, _)| {
            !taken
                .iter()
                .chain(&mentions)
                .any(|t| t.start < r.end && r.start < t.end)
        })
        .collect()
}

fn inline(i: &Inline, ctx: &mut Ctx) -> AnyElement {
    inline_drawn(i, true, ctx)
}

/// The room inside a piece of code's chip, at each of its ends: about 5.
const CODE_PAD: &str = "\u{202f}\u{202f}";
const CODE_PAD_CHAR: char = '\u{202f}';

/// Inline `i`, its mentions on their tint when `mentions` (a text as written has none); a found link with a mark
/// has it before it (`Selecting::mark`), a piece of code room for its chip around it.
fn inline_drawn(i: &Inline, mentions: bool, ctx: &mut Ctx) -> AnyElement {
    let filed = with_files(i, ctx);
    let i = filed.as_ref().unwrap_or(i);
    let bare = without_schemes(i, ctx);
    let i = bare.as_ref().unwrap_or(i);
    // A document's code is its face alone, no chip (The Design's `.md2 code`).
    let padded = (ctx.doc.is_none()).then(|| with_code_rooms(i)).flatten();
    let i = padded.as_ref().unwrap_or(i);
    match with_marks(i, ctx) {
        Some((roomy, marks)) => inline_marked(&roomy, mentions, marks, ctx),
        None => inline_marked(i, mentions, Vec::new(), ctx),
    }
}

/// `i` with its code and its written links that name a file of this computer leading to it; a link written to one that
/// is not there is its words alone. None when it has neither, and in a document.
fn with_files(i: &Inline, ctx: &Ctx) -> Option<Inline> {
    let sel = ctx.sel.as_ref().filter(|_| ctx.doc.is_none())?;
    let file = |word: &str| {
        (sel.find)(word, ctx.app)
            .into_iter()
            .find(|(r, url)| *r == (0..word.len()) && url.starts_with(FILE_SCHEME))
            .map(|(_, url)| url)
    };
    let mut filed: Option<Inline> = None;
    for (at, span) in i.spans.iter().enumerate() {
        let link = match &span.link {
            Some(url) if url.contains(['/', '\\']) && !url.starts_with("http") => {
                let written = artoo_core::named::unescape(url).filter(|u| u != url);
                match file(url).or_else(|| file(&written?)) {
                    Some(address) => Some(address),
                    None if artoo_core::named::is_local(url) => None,
                    None => continue,
                }
            }
            None if span.style.code => match file(&i.text[span.range.clone()]) {
                Some(address) => Some(address),
                None => continue,
            },
            _ => continue,
        };
        filed.get_or_insert_with(|| i.clone()).spans[at].link = link;
    }
    filed
}

/// `i` with each web address found in it as The Design writes one: without its `https://`, the link going where it did.
/// None when it has none, and in a changed document, whose marked words stay as written.
fn without_schemes(i: &Inline, ctx: &Ctx) -> Option<Inline> {
    if !i.marks.is_empty() {
        return None;
    }
    let taken: Vec<_> = i.spans.iter().map(|s| s.range.clone()).collect();
    let mut bare: Vec<(Range<usize>, String)> = (found(&i.text, &taken, ctx).into_iter())
        .filter(|(r, _)| scheme_of(i.text.get(r.clone()).unwrap_or_default()) > 0)
        .collect();
    if bare.is_empty() {
        return None;
    }
    bare.sort_by_key(|(r, _)| r.start);
    Some(shorn(i, bare))
}

/// The bytes of a web address's scheme at the start of `text`; 0 when it has none, or nothing after it.
fn scheme_of(text: &str) -> usize {
    ["https://", "http://"]
        .iter()
        .find(|s| text.starts_with(**s) && text.len() > s.len())
        .map_or(0, |s| s.len())
}

/// `i` with the scheme of each address of `bare` (sorted) left out, each a link of its own, its spans moved to match.
fn shorn(i: &Inline, bare: Vec<(Range<usize>, String)>) -> Inline {
    let cuts: Vec<Range<usize>> = (bare.iter())
        .map(|(r, _)| r.start..r.start + scheme_of(&i.text[r.clone()]))
        .collect();
    let moved = |x: usize| {
        x - (cuts.iter())
            .map(|c| x.clamp(c.start, c.end) - c.start)
            .sum::<usize>()
    };
    let mut text = String::with_capacity(i.text.len());
    let mut from = 0;
    for c in &cuts {
        text.push_str(&i.text[from..c.start]);
        from = c.end;
    }
    text.push_str(&i.text[from..]);
    let mut spans: Vec<markdown::Span> = (i.spans.iter())
        .map(|s| markdown::Span {
            range: moved(s.range.start)..moved(s.range.end),
            ..s.clone()
        })
        .collect();
    spans.extend(bare.iter().map(|(r, url)| markdown::Span {
        range: moved(r.start)..moved(r.end),
        style: Default::default(),
        link: Some(url.clone()),
        size: None,
    }));
    spans.sort_by_key(|s| s.range.start);
    Inline {
        text,
        spans,
        marks: Vec::new(),
    }
}

/// `i` with `CODE_PAD` before and after each piece of code in it, its spans and marks moved to match; none when it has
/// no code.
fn with_code_rooms(i: &Inline) -> Option<Inline> {
    let mut at: Vec<usize> = (i.spans.iter())
        .filter(|s| s.style.code && s.range.start < s.range.end)
        .flat_map(|s| [s.range.start, s.range.end])
        .collect();
    if at.is_empty() {
        return None;
    }
    at.sort_unstable();
    Some(with_rooms(i, &at, CODE_PAD))
}

/// `i` with `pad` put in at each byte of `at`, sorted. A range's start at a room moves past it, its end there stays.
fn with_rooms(i: &Inline, at: &[usize], pad: &str) -> Inline {
    let n = pad.len();
    let start = |x: usize| x + n * at.iter().filter(|p| **p <= x).count();
    let end = |x: usize| x + n * at.iter().filter(|p| **p < x).count();
    let mut text = String::with_capacity(i.text.len() + n * at.len());
    let mut from = 0;
    for p in at {
        text.push_str(&i.text[from..*p]);
        text.push_str(pad);
        from = *p;
    }
    text.push_str(&i.text[from..]);
    Inline {
        text,
        spans: (i.spans.iter())
            .map(|s| markdown::Span {
                range: start(s.range.start)..end(s.range.end),
                ..s.clone()
            })
            .collect(),
        marks: (i.marks.iter())
            .map(|(r, m)| (start(r.start)..end(r.end), *m))
            .collect(),
    }
}

/// `i` with `MARK_PAD` before each found link that has a mark, its spans and marks moved to match, and where each
/// mark's room starts in it; none when no link has one.
fn with_marks(i: &Inline, ctx: &Ctx) -> Option<(Inline, Vec<(usize, LinkMark)>)> {
    let mark_of = ctx.sel.as_ref()?.mark.clone()?;
    let taken: Vec<_> = (i.spans.iter().map(|s| s.range.clone()))
        .chain(i.marks.iter().map(|(r, _)| r.clone()))
        .collect();
    let mut at: Vec<(usize, LinkMark)> = (found(&i.text, &taken, ctx).into_iter())
        .filter_map(|(r, url)| Some((r.start, mark_of(&url, ctx.app)?)))
        .collect();
    if at.is_empty() {
        return None;
    }
    at.sort_by_key(|(start, _)| *start);
    let rooms: Vec<usize> = at.iter().map(|(p, _)| *p).collect();
    let roomy = with_rooms(i, &rooms, MARK_PAD);
    let n = MARK_PAD.len();
    let marks = (at.into_iter().enumerate())
        .map(|(k, (p, mark))| (p + n * k, mark))
        .collect();
    Some((roomy, marks))
}

/// `inline_drawn`'s work, `marks` drawn in the rooms at their bytes.
fn inline_marked(
    i: &Inline,
    mentions: bool,
    marks: Vec<(usize, LinkMark)>,
    ctx: &mut Ctx,
) -> AnyElement {
    let accent: gpui::Hsla = theme::link().into();
    let highlights: Vec<_> = i
        .spans
        .iter()
        .map(|s| {
            let st = s.style;
            let cite = ctx.cites.is_some()
                && s.link
                    .as_deref()
                    .is_some_and(|l| l.starts_with(CITE_SCHEME));
            let link = s.link.is_some() && !cite;
            (
                s.range.clone(),
                HighlightStyle {
                    font_weight: st.bold.then_some(FontWeight::BOLD),
                    font_style: st.italic.then_some(FontStyle::Italic),
                    strikethrough: st.strike.then_some(StrikethroughStyle {
                        thickness: px(1.),
                        color: None,
                    }),
                    color: link.then_some(accent),
                    ..Default::default()
                },
            )
        })
        .collect();
    // The links found in the text, where nothing is written over it (not in a changed document's marked words).
    let taken: Vec<_> = i
        .spans
        .iter()
        .map(|s| s.range.clone())
        .chain(i.marks.iter().map(|(r, _)| r.clone()))
        .collect();
    let found = found(&i.text, &taken, ctx);
    let mut highlights = highlights;
    // A SHA found in the text is in the code's face and the link's colour, with no chip (The Design's `.lk.sha`).
    let sha = |r: &std::ops::Range<usize>| {
        let word = i.text.get(r.clone()).unwrap_or_default();
        (7..=40).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_hexdigit())
    };
    for (r, _) in &found {
        highlights.push((
            r.clone(),
            HighlightStyle {
                color: Some(accent),
                ..Default::default()
            },
        ));
    }
    // Mentions on their tint, where no other style already covers the text.
    let me = ME.lock().map(|m| m.clone()).unwrap_or_default();
    let mentioned = if mentions {
        markdown::mentions(&i.text)
    } else {
        Vec::new()
    };
    for r in mentioned {
        if i.spans
            .iter()
            .any(|s| s.range.start < r.end && r.start < s.range.end)
        {
            continue;
        }
        let mine = !me.is_empty() && i.text[r.start + 1..r.end].eq_ignore_ascii_case(&me);
        let (ink, tint) = if mine {
            (theme::warning(), theme::warning_bg())
        } else {
            (theme::link(), gpui::transparent_black().into())
        };
        highlights.push((
            r,
            HighlightStyle {
                color: Some(ink.into()),
                background_color: Some(tint.into()),
                font_weight: Some(FontWeight::MEDIUM),
                ..Default::default()
            },
        ));
    }
    // A changed document's words: added on the added tint, removed struck on the removed one. They
    // take the place of any style over the same text.
    if !i.marks.is_empty() {
        let mut cut: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
        for (r, h) in highlights {
            let mut pieces = vec![r];
            for (m, _) in &i.marks {
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| {
                        [p.start..p.end.min(m.start), p.start.max(m.end)..p.end]
                            .into_iter()
                            .filter(|q| q.start < q.end)
                    })
                    .collect();
            }
            cut.extend(pieces.into_iter().map(|p| (p, h)));
        }
        for (r, mark) in &i.marks {
            let (bg, strike) = match mark {
                Mark::Added => (theme::added_word(), false),
                Mark::Removed => (theme::removed_word(), true),
            };
            cut.push((
                r.clone(),
                HighlightStyle {
                    background_color: Some(bg.into()),
                    strikethrough: strike.then_some(StrikethroughStyle {
                        thickness: px(1.),
                        color: Some(theme::removed().into()),
                    }),
                    ..Default::default()
                },
            ));
        }
        highlights = cut;
    }
    highlights.sort_by_key(|(r, _)| r.start);
    let mut fonts: Vec<_> = i
        .spans
        .iter()
        .filter(|s| s.style.code)
        .map(|s| (s.range.clone(), theme::code_font()))
        .chain(
            (found.iter())
                .filter(|(r, _)| sha(r))
                .map(|(r, _)| (r.clone(), theme::code_font())),
        )
        .collect();
    fonts.sort_by_key(|(r, _)| r.start);
    let styled = StyledText::new(i.text.clone())
        .with_highlights(highlights)
        .with_font_family_overrides(fonts);
    let mut links: Vec<_> = i
        .spans
        .iter()
        .filter_map(|s| {
            let url = s.link.as_deref()?;
            Some((s.range.clone(), resolve(url, ctx.base.as_deref())))
        })
        .chain(found)
        .collect();
    links.sort_by_key(|(r, _)| r.start);
    let layout = styled.layout().clone();
    // Each piece of code on its chip, behind the words.
    let chips: Vec<Range<usize>> = (i.spans.iter())
        .filter(|s| ctx.doc.is_none() && s.style.code && s.range.start < s.range.end)
        .map(|s| s.range.clone())
        .collect();
    let chipped = {
        let under = layout.clone();
        move |text: AnyElement| -> AnyElement {
            if chips.is_empty() {
                return text;
            }
            div()
                .relative()
                .child(
                    gpui::canvas(
                        |_, _, _| (),
                        move |_, _, window, _| {
                            for r in &chips {
                                paint_code(&under, r.clone(), window);
                            }
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .child(text)
                .into_any_element()
        }
    };
    // The cites among the links: boxed under the text, opened and carded by their address.
    let cites = ctx.cites.clone();
    let boxed: Vec<(Range<usize>, String)> = match cites {
        Some(_) => links
            .iter()
            .filter_map(|(r, url)| Some((r.clone(), url.strip_prefix(CITE_SCHEME)?.to_owned())))
            .collect(),
        None => Vec::new(),
    };
    // The mentions a card can be shown for: (range, login).
    let mut tagged: Vec<(Range<usize>, String)> = match ctx.sel.as_ref() {
        Some(_) if mentions => markdown::mentions(&i.text)
            .into_iter()
            .map(|r| (r.clone(), i.text[r.start + 1..r.end].to_owned()))
            .collect(),
        _ => Vec::new(),
    };
    // A link's card (a tracker's key, a web address): asked for by the link's address.
    if ctx.sel.is_some() {
        tagged.extend(links.iter().filter(|(_, url)| has_card(url)).cloned());
    }
    if links.is_empty() && tagged.is_empty() {
        return text_block(chipped(styled.into_any_element()), layout, &i.text, ctx);
    }
    ctx.next += 1;
    let id = ElementId::NamedInteger(ctx.key.clone(), ctx.next as u64);
    let (ranges, urls): (Vec<_>, Vec<_>) = links.into_iter().unzip();
    let here = ctx.sel.as_ref().map(|s| s.link.clone());
    let browser_url = ctx.sel.as_ref().and_then(|s| s.browser.clone());
    let link_menu = ctx.sel.as_ref().and_then(|s| s.link_menu.clone());
    // Where each link is, for a right click and the ⌘ mark (`InteractiveText` has neither).
    let (menu_ranges, menu_urls) = (ranges.clone(), urls.clone());
    let pressed = layout.clone();
    // The links ⌘ held marks (not an agent's cites), each at a spot of its own.
    let spots: Vec<(Range<usize>, SharedString, SharedString)> = (ranges.iter().zip(&urls))
        .enumerate()
        .filter(|(_, (_, url))| !url.starts_with(CITE_SCHEME))
        .map(|(ix, (r, url))| {
            let spot = format!("{}-{}-{ix}", ctx.key, ctx.next);
            (r.clone(), spot.into(), url.clone().into())
        })
        .collect();
    let card = ctx.sel.as_ref().map(|s| s.mention.clone());
    let spot = layout.clone();
    let opens = cites.clone();
    let carded = boxed.clone();
    let linked = InteractiveText::new(id, styled)
        .on_click(ranges, move |ix, window, cx| {
            // What is behind the words (a description a click edits) does not take it too.
            window.prevent_default();
            if let Some(url) = urls.get(ix) {
                if let (Some(at), Some(cites)) = (url.strip_prefix(CITE_SCHEME), opens.as_ref()) {
                    return (cites.open)(at, cx);
                }
                let browser = window.modifiers().secondary();
                // The app's own to follow, never the browser's.
                let key = url.starts_with(ISSUE_SCHEME) || url.starts_with(FILE_SCHEME);
                // ⌘/Ctrl on a key: its issue in the browser, when its tracker has an address for it.
                if key
                    && browser
                    && let Some(address) = browser_url.as_ref().and_then(|b| b(url, cx))
                {
                    return cx.open_url(&address);
                }
                if key && !here.as_ref().is_some_and(|open| open(url, cx)) {
                    return;
                }
                if !key && (browser || !here.as_ref().is_some_and(|open| open(url, cx))) {
                    cx.open_url(url);
                }
            }
        })
        .on_hover(move |at, event, _, cx| {
            let Some(card) = card.as_ref() else {
                return;
            };
            let hit = at
                .and_then(|at| tagged.iter().find(|(r, _)| r.contains(&at)))
                .map(|(r, login)| {
                    let around = gpui::Bounds::new(
                        event.position - gpui::point(gpui::px(8.), gpui::px(8.)),
                        gpui::size(gpui::px(16.), gpui::px(16.)),
                    );
                    (login.clone(), mention_spot(&spot, r).unwrap_or(around))
                });
            card(hit, cx);
        });
    let link_marks = Rc::new(marks);
    // A link right-clicked: its menu; any other right click goes on to what is behind the text.
    let selecting = ctx.sel.is_some();
    let with_menu = move |text: AnyElement| -> AnyElement {
        if !selecting {
            return text;
        }
        let under = pressed.clone();
        let at = Rc::new(move |position| {
            let at = pressed.index_for_position(position).ok()?;
            menu_ranges.iter().position(|r| r.contains(&at))
        });
        let (over, moved) = (at.clone(), at.clone());
        let marks = spots.clone();
        let urls = menu_urls.clone();
        let sources = link_marks.clone();
        div()
            .relative()
            // Behind the words: the tint of the link ⌘ held marks, and each link's mark in its room.
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        for (r, spot, url) in &marks {
                            if crate::marked::is(spot) {
                                paint_mark(&under, r.clone(), LinkLook::Line, window);
                            }
                            if mention_spot(&under, r)
                                .is_some_and(|at| crate::marked::is_open(url, at))
                            {
                                // A mark before it is the link's own: under the one tint.
                                let room = (sources.iter())
                                    .map(|(room, _)| *room)
                                    .find(|room| room + MARK_PAD.len() == r.start);
                                let whole = room.unwrap_or(r.start)..r.end;
                                paint_mark(&under, whole, LinkLook::Tint, window);
                            }
                        }
                        for (room, mark) in sources.iter() {
                            paint_link_mark(&under, *room, mark, window, cx);
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_mouse_move(move |e, window, _| {
                if let Some((_, spot, url)) = moved(e.position).and_then(|ix| spots.get(ix)) {
                    crate::marked::over(window, spot.clone(), url.clone());
                }
            })
            // The text's click is any button's: a right one on a link is the menu's alone and follows nothing.
            .capture_any_mouse_up(move |e, _, cx| {
                if e.button == gpui::MouseButton::Right && over(e.position).is_some() {
                    cx.stop_propagation();
                }
            })
            .on_mouse_down(
                gpui::MouseButton::Right,
                move |e: &gpui::MouseDownEvent, _, cx| {
                    if let Some(menu) = &link_menu
                        && let Some(url) = at(e.position).and_then(|ix| urls.get(ix))
                        && menu(url, e.position, cx)
                    {
                        cx.stop_propagation();
                    }
                },
            )
            .child(text)
            .into_any_element()
    };
    let Some(cites) = cites.filter(|_| !boxed.is_empty()) else {
        let text = chipped(with_menu(linked.into_any_element()));
        return text_block(text, layout, &i.text, ctx);
    };
    // delay: a card of a text's range has none to set.
    let linked = linked.tooltip(move |at, _, cx| {
        let (_, address) = carded.iter().find(|(r, _)| r.contains(&at))?;
        Some((cites.card)(address, cx))
    });
    let under = layout.clone();
    let boxes = div()
        .relative()
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |_, _, window, cx| {
                    for (r, _) in &boxed {
                        paint_cite(&under, r.clone(), window, cx);
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(linked)
        .into_any_element();
    text_block(chipped(with_menu(boxes)), layout, &i.text, ctx)
}

/// The chip of the code at `range` (Design's `code`: the faintest lift, its corner 4, 5 in at each end), one on each
/// line it wraps over.
fn paint_code(layout: &TextLayout, range: Range<usize>, window: &mut gpui::Window) {
    use gpui::{Bounds, point};
    let height = layout.line_height();
    let area = layout.bounds();
    // Where its letters stand, line by line: a place between two lines belongs to the upper one.
    let mut lines: Vec<(gpui::Pixels, gpui::Pixels, gpui::Pixels)> = Vec::new();
    for at in layout_steps(layout, &range) {
        match lines.last_mut() {
            Some((y, _, right)) if *y == at.y => *right = at.x,
            // Wrapped on: it starts at the line's own start.
            Some(_) => lines.push((at.y, area.left(), at.x)),
            None => lines.push((at.y, at.x, at.x)),
        }
    }
    for (y, left, right) in lines {
        if right <= left {
            continue;
        }
        window.paint_quad(
            gpui::fill(
                Bounds::from_corners(
                    point((left - px(5.)).max(area.left()), y + px(1.)),
                    point(right + px(5.), y + height - px(1.)),
                ),
                theme::overlay(6),
            )
            .corner_radii(px(4.)),
        );
    }
}

/// Where each place in `range` is drawn, in order.
fn layout_steps(layout: &TextLayout, range: &Range<usize>) -> Vec<gpui::Point<gpui::Pixels>> {
    let text = layout.text();
    let inside = text.get(range.clone()).unwrap_or_default();
    (inside.char_indices().map(|(ix, _)| range.start + ix))
        .chain(std::iter::once(range.end))
        .filter_map(|ix| layout.position_for_index(ix))
        .collect()
}

/// A cite's hairline box under `range`, line by line as it wraps, with the file's glyph at its start.
fn paint_cite(layout: &TextLayout, range: Range<usize>, window: &mut gpui::Window, cx: &mut App) {
    use gpui::{Bounds, point, size};
    let (Some(start), Some(end)) = (
        layout.position_for_index(range.start),
        layout.position_for_index(range.end),
    ) else {
        return;
    };
    let height = layout.line_height();
    let area = layout.bounds();
    // A cite that starts a line is placed at the end of the one above: where its second letter is says so.
    let second = range.start + CITE_PAD.0.chars().next().map_or(0, char::len_utf8);
    let start = match layout.position_for_index(second) {
        Some(next) if next.y > start.y => gpui::point(area.left(), next.y),
        _ => start,
    };
    let edge = gpui::Rgba {
        a: 0.18,
        ..theme::text()
    };
    let fill = gpui::Rgba {
        a: 0.5,
        ..theme::base()
    };
    let mut y = start.y;
    while y <= end.y {
        let left = if y == start.y { start.x } else { area.left() };
        let right = if y == end.y { end.x } else { area.right() };
        if right > left {
            window.paint_quad(gpui::quad(
                Bounds::from_corners(point(left, y + px(1.)), point(right, y + height - px(1.))),
                px(4.),
                fill,
                px(1.),
                edge,
                gpui::BorderStyle::Solid,
            ));
        }
        y += height;
    }
    let side = px(12.);
    let glyph = Bounds::new(
        point(start.x + px(4.), start.y + (height - side) / 2.),
        size(side, side),
    );
    // A glyph that fails to draw leaves its room empty.
    let _ = window.paint_svg(
        glyph,
        "icons/file.svg".into(),
        None,
        gpui::TransformationMatrix::unit(),
        theme::faint().into(),
        cx,
    );
}

/// Where text range `r` is drawn: the box from its start to its end, a line high.
fn mention_spot(layout: &gpui::TextLayout, r: &Range<usize>) -> Option<gpui::Bounds<gpui::Pixels>> {
    let (a, b) = (
        layout.position_for_index(r.start)?,
        layout.position_for_index(r.end)?,
    );
    Some(gpui::Bounds::from_corners(
        gpui::point(a.x.min(b.x), a.y.min(b.y)),
        gpui::point(a.x.max(b.x), a.y.max(b.y) + layout.line_height()),
    ))
}

/// A link's mark in its room at byte `room` (`MARK_PAD`), 4 before the link: a square of a faint tint, its glyph
/// or its letters in the middle (Design's `.pm`, 14 in a line of text).
fn paint_link_mark(
    layout: &TextLayout,
    room: usize,
    mark: &LinkMark,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    use gpui::{Bounds, point, size};
    let (Some(start), Some(end)) = (
        layout.position_for_index(room),
        layout.position_for_index(room + MARK_PAD.len()),
    ) else {
        return;
    };
    let side = px(MARK_SIDE);
    let height = layout.line_height();
    // The room and its link are one word: they wrap together, so both ends are on one line.
    let left = if end.y == start.y {
        (end.x - px(4.) - side).max(start.x)
    } else {
        start.x
    };
    let square = Bounds::new(
        point(left, start.y + (height - side) / 2.),
        size(side, side),
    );
    let (tint, ink) = match mark {
        LinkMark::Glyph(_) => (theme::hover(), theme::muted()),
        LinkMark::Letters(_, hue) => (crate::monogram::tint(*hue), *hue),
    };
    window.paint_quad(gpui::fill(square, tint).corner_radii(px(crate::tokens::RADIUS_XS)));
    match mark {
        LinkMark::Glyph(glyph) => {
            let inner = px(10.);
            let at = Bounds::new(
                point(
                    left + (side - inner) / 2.,
                    square.top() + (side - inner) / 2.,
                ),
                size(inner, inner),
            );
            // A glyph that fails to draw leaves its square empty.
            let _ = window.paint_svg(
                at,
                format!("icons/{glyph}.svg").into(),
                None,
                gpui::TransformationMatrix::unit(),
                ink.into(),
                cx,
            );
        }
        LinkMark::Letters(letters, _) => {
            let font = gpui::Font {
                weight: FontWeight::SEMIBOLD,
                ..gpui::font(theme::ui_font())
            };
            let run = gpui::TextRun {
                len: letters.len(),
                font,
                color: ink.into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(
                SharedString::from(letters.clone()),
                px(9.),
                &[run],
                None,
            );
            let origin = point(left + (side - line.width) / 2., square.top());
            let _ = line.paint(origin, side, gpui::TextAlign::Left, None, window, cx);
        }
    }
}

/// How a link is marked: the line under it while ⌘ does, the tint behind it while its card or its menu is open.
#[derive(Clone, Copy, PartialEq)]
enum LinkLook {
    Line,
    Tint,
}

/// The mark of the link at `range`, a line at a time.
fn paint_mark(layout: &TextLayout, range: Range<usize>, look: LinkLook, window: &mut gpui::Window) {
    use gpui::{Bounds, point};
    let (Some(start), Some(end)) = (
        layout.position_for_index(range.start),
        layout.position_for_index(range.end),
    ) else {
        return;
    };
    let (height, area) = (layout.line_height(), layout.bounds());
    let mut y = start.y;
    while y <= end.y {
        let left = if y == start.y { start.x } else { area.left() };
        let right = if y == end.y { end.x } else { area.right() };
        if right > left {
            let quad = match look {
                LinkLook::Tint => gpui::fill(
                    Bounds::from_corners(
                        point(left - px(2.), y),
                        point(right + px(2.), y + height),
                    ),
                    crate::marked::tint(),
                )
                .corner_radii(px(4.)),
                // The Design's `text-underline-offset: 3px`, under the line's letters.
                LinkLook::Line => {
                    let under = y + height * 0.5 + px(8.);
                    gpui::fill(
                        Bounds::from_corners(point(left, under), point(right, under + px(1.))),
                        theme::link(),
                    )
                }
            };
            window.paint_quad(quad);
        }
        y += height;
    }
}

/// The icon and the name (with its key, if it has one) of a composer helper.
pub fn helper_look(h: Helper) -> (&'static str, &'static str) {
    match h {
        Helper::Bold => ("bold", "Bold  ⌘B"),
        Helper::Italic => ("italic", "Italic  ⌘I"),
        Helper::Strike => ("strikethrough", "Strikethrough  ⌘⇧X"),
        Helper::Code => ("code", "Code  ⌘⇧E"),
        Helper::Link => ("link", "Link — text, then again for the address  ⌘⇧K"),
        Helper::Quote => ("quote", "Quote"),
        Helper::Bullet => ("list", "Bulleted list"),
        Helper::Numbered => ("list-ordered", "Numbered list"),
        Helper::CodeBlock => ("code-block", "Code block — again to close it"),
        Helper::Mention => ("at-sign", "Mention someone  @"),
    }
}

/// A line's `code`: the text without its backticks, and where what stood between them is. An odd backtick keeps the
/// line as written.
fn ticked(text: &str) -> (String, Vec<Range<usize>>) {
    let pieces: Vec<&str> = text.split('`').collect();
    if pieces.len().is_multiple_of(2) {
        return (text.to_owned(), Vec::new());
    }
    let mut out = String::with_capacity(text.len());
    let mut code = Vec::new();
    for (n, piece) in pieces.iter().enumerate() {
        let start = out.len();
        out.push_str(piece);
        if n % 2 == 1 && !piece.is_empty() {
            code.push(start..out.len());
        }
    }
    (out, code)
}

/// A line with its `code` as chips, the backticks dropped (an agent's form's option, Design round 90, A5).
pub fn line_with_code(text: &str) -> AnyElement {
    let (text, code) = ticked(text);
    if code.is_empty() {
        return SharedString::from(text).into_any_element();
    }
    let chip = |words: &str| {
        div()
            .px(px(5.))
            .rounded(px(4.))
            .bg(theme::overlay(6))
            .font_family(theme::code_font())
            .text_size(px(11.7))
            .child(words.to_owned())
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(3.6))
        .children(words_of(&text, &code).into_iter().map(|word| {
            (div().flex().items_center()).children(word.into_iter().map(|part| match part {
                (words, true) => chip(words),
                (words, false) => div().child(words.to_owned()),
            }))
        }))
        .into_any_element()
}

/// The words of `text`, each its parts in order and whether they are code: what `code` covers is one part, its spaces
/// its own, and a word beside it with no space between stays with it.
fn words_of<'a>(text: &'a str, code: &[Range<usize>]) -> Vec<Vec<(&'a str, bool)>> {
    let mut words: Vec<Vec<(&str, bool)>> = vec![Vec::new()];
    let plain = |from: usize, to: usize, words: &mut Vec<Vec<(&'a str, bool)>>| {
        for (n, part) in text[from..to].split(char::is_whitespace).enumerate() {
            if n > 0 {
                words.push(Vec::new());
            }
            if let Some(word) = words.last_mut().filter(|_| !part.is_empty()) {
                word.push((part, false));
            }
        }
    };
    let mut at = 0;
    for r in code {
        plain(at, r.start, &mut words);
        if let Some(word) = words.last_mut() {
            word.push((&text[r.clone()], true));
        }
        at = r.end;
    }
    plain(at, text.len(), &mut words);
    words.retain(|w| !w.is_empty());
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_code_goes_by_words_its_code_one_of_them() {
        let (text, code) = ticked("Set `last form` in `submit`, then go");
        let word = |w: &'static str| vec![(w, false)];
        assert_eq!(
            words_of(&text, &code),
            [
                word("Set"),
                vec![("last form", true)],
                word("in"),
                vec![("submit", true), (",", false)],
                word("then"),
                word("go"),
            ]
        );
    }

    #[test]
    fn an_image_is_drawn_as_large_as_it_is_written() {
        let of = |width, height| Some(ImageSize { width, height });
        use Extent::*;
        // Its own size, within 560 × 320.
        assert_eq!(drawn_size(Some((200, 100)), None), (px(200.).into(), 2.));
        assert_eq!(drawn_size(Some((1120, 560)), None), (px(560.).into(), 2.));
        assert_eq!(drawn_size(Some((640, 640)), None), (px(320.).into(), 1.));
        // As written, in its own shape.
        assert_eq!(
            drawn_size(Some((1000, 500)), of(Some(Px(700.)), Some(Px(100.)))),
            (px(700.).into(), 2.)
        );
        assert_eq!(
            drawn_size(Some((1000, 500)), of(Some(Share(0.5)), None)),
            (gpui::relative(0.5), 2.)
        );
        assert_eq!(
            drawn_size(Some((1000, 500)), of(None, Some(Px(100.)))),
            (px(200.).into(), 2.)
        );
        // A shape its file does not say is the writer's.
        assert_eq!(
            drawn_size(None, of(Some(Px(300.)), Some(Px(100.)))),
            (px(300.).into(), 3.)
        );
    }

    #[test]
    fn a_bare_address_is_written_without_its_scheme() {
        let text = "at https://x.io/a and http://y.io, **b**";
        let i = Inline {
            text: text.to_owned(),
            spans: vec![markdown::Span {
                range: 35..40,
                style: Default::default(),
                link: None,
                size: None,
            }],
            marks: Vec::new(),
        };
        let bare = vec![
            (3..17, "https://x.io/a".to_owned()),
            (22..33, "http://y.io".to_owned()),
        ];
        let out = shorn(&i, bare);
        assert_eq!(out.text, "at x.io/a and y.io, **b**");
        let words: Vec<_> = (out.spans.iter())
            .map(|s| (&out.text[s.range.clone()], s.link.as_deref()))
            .collect();
        assert_eq!(
            words,
            [
                ("x.io/a", Some("https://x.io/a")),
                ("y.io", Some("http://y.io")),
                ("**b**", None)
            ]
        );
        assert_eq!(scheme_of("https://"), 0);
    }

    #[test]
    fn a_lines_code_loses_its_backticks_and_keeps_its_place() {
        let (text, code) = super::ticked("Set `lastForm` in `submit`");
        assert_eq!(text, "Set lastForm in submit");
        assert_eq!(code, [4..12, 16..22]);
        assert_eq!(super::ticked("an odd ` stays").0, "an odd ` stays");
        assert!(super::ticked("plain").1.is_empty());
    }

    #[test]
    fn relative_links_point_into_the_project_or_the_host() {
        let base = Some("https://gitlab.x.io/group/app");
        assert_eq!(
            resolve("/uploads/ab/shot.png", base),
            "https://gitlab.x.io/group/app/uploads/ab/shot.png"
        );
        assert_eq!(
            resolve("/group/app/-/issues/3", base),
            "https://gitlab.x.io/group/app/-/issues/3"
        );
        assert_eq!(resolve("https://a.b/c", base), "https://a.b/c");
        assert_eq!(resolve("/x", None), "/x");
    }

    fn sel(anchor: (usize, usize), head: (usize, usize)) -> TextSel {
        TextSel {
            note: "n".into(),
            anchor,
            head,
            texts: Rc::new(RefCell::new(vec![
                "first para".into(),
                "second one".into(),
                "third".into(),
            ])),
        }
    }

    #[test]
    fn a_selection_copies_across_blocks_in_reading_order() {
        // Dragged upwards: the head is before the anchor.
        assert_eq!(
            sel((2, 3), (0, 6)).text().as_deref(),
            Some("para\nsecond one\nthi")
        );
        assert_eq!(sel((1, 0), (1, 6)).text().as_deref(), Some("second"));
        assert_eq!(sel((1, 4), (1, 4)).text(), None);
    }

    #[test]
    fn a_copy_leaves_a_marks_room_out() {
        let text = format!("Refs {MARK_PAD}PAY-412 and more");
        let s = TextSel {
            note: "n".into(),
            anchor: (0, 0),
            head: (0, text.len()),
            texts: Rc::new(RefCell::new(vec![text])),
        };
        assert_eq!(s.text().as_deref(), Some("Refs PAY-412 and more"));
    }

    #[test]
    fn a_block_shows_only_its_part() {
        let s = sel((0, 6), (2, 3));
        assert_eq!(s.in_block(0, 10), Some(6..10));
        assert_eq!(s.in_block(1, 10), Some(0..10));
        assert_eq!(s.in_block(2, 5), Some(0..3));
        assert_eq!(s.in_block(3, 5), None);
    }
}
