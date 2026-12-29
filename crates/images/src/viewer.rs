//! The viewer over the window (Design `design/explore/tasks/issue.html?att=view`): the page dimmed under it, a head
//! with the image's name, `2 of 2 · 214 KB · Ember Lind, 3 h ago`, `Download`, `Open in Jira ↗` and ✕; the image
//! fitted in the room left, never drawn larger than it is; round ← → beside it while the page has more than one.

use crate::diagrams::{CopyDiagram, Mermaid, OpenDiagram};
use crate::whole::Whole;
use artoo_images_api::{Image, Picture, Viewer};
use artoo_shell_api::{Frame, Overlay, Parts, Snap, Toast};
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{format, hover, icons, px, theme, ui_zoom};
use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, Entity, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, Pixels, Point, Render, Rgba, SharedString, Window, div, img, point, prelude::*,
};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

gpui::actions!(
    artoo,
    [
        /// The image just saved, shown in Finder (the toast's button).
        ShowSavedImage
    ]
);

/// The head's height.
pub(crate) const HEAD: f32 = 48.;
/// Room kept around the image, and a step button's width.
pub(crate) const PAD: f32 = 24.;
const STEP: f32 = 36.;
/// The largest an image is pinched, times its fitted size.
const ZOOM_MOST: f32 = 8.;

pub(crate) fn parts(frame: Rc<dyn Frame>, mermaid: Arc<Mermaid>, cx: &mut App) -> Parts {
    let open = Rc::new(Cell::new(false));
    let state = cx.new(|_| State {
        frame: frame.clone(),
        open: open.clone(),
        images: Vec::new(),
        at: 0,
        saved: None,
        mermaid: mermaid.clone(),
        whole: None,
        zoom: 1.,
        pan: Default::default(),
        room: Default::default(),
        drag: None,
        scroll: Default::default(),
    });
    frame
        .services()
        .set::<Rc<dyn Viewer>>(Rc::new(Handle(state.clone())));
    let (key, close, shot, reveal) = (state.clone(), state.clone(), state.clone(), state.clone());
    let (opens, copies, copied) = (state.clone(), state.clone(), mermaid.clone());
    let sample: Snap = Rc::new(move |_, cx| {
        let images = sample();
        shot.update(cx, |s, cx| s.show(images, 1, cx));
    });
    Parts {
        overlay: Some(Overlay {
            view: state.into(),
            open,
            key: Rc::new(move |event, _, cx| key.update(cx, |s, cx| s.key(event, cx))),
            close: Rc::new(move |cx| close.update(cx, |s, cx| s.hide(cx))),
            poll: None,
        }),
        actions: vec![
            (
                Box::new(ShowSavedImage),
                Rc::new(move |_, cx| {
                    if let Some(path) = reveal.read(cx).saved.clone() {
                        cx.reveal_path(&path);
                    }
                }),
            ),
            (
                Box::new(OpenDiagram),
                Rc::new(move |_, cx| {
                    if let Some((ask, place)) = mermaid.at_hand() {
                        opens.update(cx, |s, cx| s.show_whole(Whole::new(ask, place), cx));
                    }
                }),
            ),
            (
                Box::new(CopyDiagram),
                Rc::new(move |_, cx| {
                    if let Some((ask, _)) = copied.at_hand() {
                        copies.update(cx, |s, cx| s.copy_diagram(&ask, &copied, cx));
                    }
                }),
            ),
        ],
        snapshots: vec![("image-viewer", sample)],
        ..Default::default()
    }
}

/// The tab's viewer as its features ask it.
struct Handle(Entity<State>);

impl Viewer for Handle {
    fn open(&self, images: Vec<Image>, at: usize, cx: &mut App) {
        self.0.update(cx, |s, cx| s.show(images, at, cx));
    }

    fn shown(&self, cx: &App) -> Option<String> {
        let s = self.0.read(cx);
        (s.open.get() && s.whole.is_none())
            .then(|| s.images.get(s.at))
            .flatten()
            .map(|i| i.key.clone())
    }
}

pub(crate) struct State {
    pub frame: Rc<dyn Frame>,
    /// Whether it is up; the shell reads it.
    open: Rc<Cell<bool>>,
    images: Vec<Image>,
    /// The one shown.
    at: usize,
    /// The file last saved to Downloads, for the toast's Show in Finder.
    saved: Option<PathBuf>,
    pub mermaid: Arc<Mermaid>,
    /// The image pinched larger, times its fitted size; 1 as it fits.
    zoom: f32,
    /// How far what is shown is from the middle of its room: two fingers or a drag move it either way (the owner,
    /// 2026-12-29), as far as its edges.
    pan: Point<Pixels>,
    /// The room it is in, as last drawn.
    room: Rc<Cell<Bounds<Pixels>>>,
    /// The button held on it or beside it.
    drag: Option<Drag>,
    /// Where a diagram's source is scrolled to.
    pub scroll: gpui::ScrollHandle,
    /// A diagram open in place of the images.
    pub whole: Option<Whole>,
}

/// The button held: where it went down, how far what is shown was then, and whether it has moved it.
struct Drag {
    from: Point<Pixels>,
    pan: Point<Pixels>,
    moved: bool,
    /// It went down beside the picture: let go in place, it closes the viewer.
    beside: bool,
}

/// A press that goes no further than this is a click.
const STILL: f32 = 3.;

impl State {
    fn show(&mut self, images: Vec<Image>, at: usize, cx: &mut Context<Self>) {
        if images.is_empty() {
            return;
        }
        self.at = at.min(images.len() - 1);
        self.images = images;
        self.fit();
        self.whole = None;
        self.open.set(true);
        cx.notify();
        self.frame.redraw(cx);
    }

    fn show_whole(&mut self, whole: Whole, cx: &mut Context<Self>) {
        self.whole = Some(whole);
        self.fit();
        self.open.set(true);
        cx.notify();
        self.frame.redraw(cx);
    }

    pub fn hide(&mut self, cx: &mut Context<Self>) {
        self.open.set(false);
        cx.notify();
        self.frame.redraw(cx);
    }

    fn fit(&mut self) {
        self.zoom = 1.;
        self.drag = None;
        self.middle();
        self.scroll.set_offset(Default::default());
    }

    /// The image drawn `zoom` times its fitted size, what is at `at` (the middle without one) staying there.
    fn zoom_to(
        &mut self,
        zoom: f32,
        at: Option<gpui::Point<gpui::Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let zoom = zoom.clamp(1., ZOOM_MOST);
        self.keep_place(zoom / self.zoom, at);
        self.zoom = zoom;
        cx.notify();
    }

    /// What is shown back in the middle of its room.
    pub fn middle(&mut self) {
        self.pan = Default::default();
    }

    /// What is shown grows `k` times: moved so that what is at `at` stays under it.
    pub fn keep_place(&mut self, k: f32, at: Option<Point<Pixels>>) {
        let middle = self.room.get().center();
        let at = at.unwrap_or(middle) - middle;
        self.pan = point(kept(at.x, self.pan.x, k), kept(at.y, self.pan.y, k));
    }

    fn press(&mut self, at: Point<Pixels>, beside: bool) {
        self.drag = Some(Drag {
            from: at,
            pan: self.pan,
            moved: false,
            beside,
        });
    }

    fn dragged(&mut self, e: &gpui::MouseMoveEvent, cx: &mut Context<Self>) {
        // Let go outside the window.
        if e.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            return;
        }
        let Some(drag) = &mut self.drag else { return };
        let by = e.position - drag.from;
        drag.moved |= by.x.abs() > gpui::px(STILL) || by.y.abs() > gpui::px(STILL);
        if drag.moved {
            self.pan = drag.pan + by;
            cx.notify();
        }
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(drag) if drag.beside && !drag.moved => self.hide(cx),
            _ => cx.notify(),
        }
    }

    /// `picture`, `size` large, where it was moved to in its room, `foot` of the room's end kept clear while it fits.
    pub fn movable(
        &mut self,
        picture: gpui::AnyElement,
        size: gpui::Size<Pixels>,
        foot: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (room, foot) = (self.room.get().size, px(foot));
        self.pan = point(
            within(self.pan.x, size.width + px(2. * PAD), room.width),
            within(self.pan.y, size.height + px(PAD) + foot, room.height),
        );
        let held = self.drag.as_ref().is_some_and(|d| d.moved);
        let moves =
            size.width + px(2. * PAD) > room.width || size.height + px(PAD) + foot > room.height;
        div()
            .id("viewer-picture")
            .absolute()
            .left((room.width - size.width) / 2. + self.pan.x)
            .top((room.height + px(PAD) - foot - size.height) / 2. + self.pan.y)
            .when(moves && !held, |s| s.cursor_grab())
            .when(held, |s| s.cursor_grabbing())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    s.press(e.position, false);
                }),
            )
            .child(picture)
            .into_any_element()
    }

    /// The viewer over the window, `head` over the room `shown` is in: nothing under it is scrolled or pressed; two
    /// fingers and a drag move what is shown, a press beside it closes.
    pub fn over_all(
        &self,
        id: &'static str,
        head: impl IntoElement,
        shown: Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (room, seen) = (self.room.clone(), cx.entity().downgrade());
        div()
            .id(id)
            .absolute()
            .size_full()
            .occlude()
            .flex()
            .flex_col()
            .bg(scrim())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &gpui::MouseDownEvent, _, _| s.press(e.position, true)),
            )
            .on_mouse_move(cx.listener(|s, e, _, cx| {
                if s.drag.is_some() {
                    s.dragged(e, cx)
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.let_go(cx)))
            .on_scroll_wheel(cx.listener(|s, e: &gpui::ScrollWheelEvent, _, cx| {
                cx.stop_propagation();
                s.pan += e.delta.pixel_delta(px(20.));
                cx.notify();
            }))
            .capture_pinch(cx.listener(|s, e, _, cx| s.pinched(e, cx)))
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        gpui::canvas(
                            move |bounds, _, cx| {
                                if room.replace(bounds) != bounds {
                                    // Where things are in it is known from the next frame on.
                                    cx.defer(move |cx| {
                                        seen.update(cx, |_, cx| cx.notify()).ok();
                                    });
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .children(shown),
            )
    }

    /// Two fingers on the trackpad: the image or the diagram larger or smaller, round the pointer (the owner,
    /// 2026-12-29).
    pub fn pinched(&mut self, e: &gpui::PinchEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let k = (1. + e.delta).clamp(0.5, 2.);
        match self.whole.is_some() {
            true => self.pinch_diagram(k, e.position, e.phase == gpui::TouchPhase::Ended, cx),
            false => self.zoom_to(self.zoom * k, Some(e.position), cx),
        }
    }

    /// The next image, or the one before; round past the ends.
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.at = stepped(self.at, self.images.len(), forward);
        self.fit();
        cx.notify();
        self.frame.redraw(cx);
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = &event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "escape" => self.hide(cx),
            "c" if self.whole.is_some() && m.secondary() => self.copy_whole(cx),
            "=" | "+" if self.whole.is_some() => self.resize(true, cx),
            "-" if self.whole.is_some() => self.resize(false, cx),
            "0" if self.whole.is_some() => self.fit_diagram(cx),
            _ if self.whole.is_some() => {}
            "=" | "+" => self.zoom_to(self.zoom * 1.25, None, cx),
            "-" => self.zoom_to(self.zoom / 1.25, None, cx),
            "0" => self.zoom_to(1., None, cx),
            "left" if !m.modified() => self.step(false, cx),
            "right" if !m.modified() => self.step(true, cx),
            "s" if m.platform && !m.alt && !m.shift => self.download(cx),
            "j" if m.platform && m.alt => self.open_source(cx),
            _ => {}
        }
    }

    /// The image shown, written to Downloads under a name not taken; the toast says where.
    fn download(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.images.get(self.at) else {
            return;
        };
        let Some((picture, _)) = picture(&image.picture, cx) else {
            self.frame
                .toast(Toast::new(format!("{} is still loading", image.name)), cx);
            return;
        };
        let Some(dir) = std::env::home_dir().map(|h| h.join("Downloads")) else {
            return;
        };
        let name = with_extension(&image.name, &picture);
        let path = free_path(&dir, &name);
        match std::fs::write(&path, picture.bytes()) {
            Ok(()) => {
                let saved = path
                    .file_name()
                    .map_or(name, |n| n.to_string_lossy().into_owned());
                self.saved = Some(path);
                self.frame.toast(
                    Toast::new(format!("Saved {saved} to Downloads"))
                        .success()
                        .button("Show in Finder", ShowSavedImage),
                    cx,
                );
            }
            Err(e) => self
                .frame
                .error(format!("Could not save {name}: {e}").into(), cx),
        }
    }

    fn open_source(&mut self, cx: &mut Context<Self>) {
        if let Some(source) = self.images.get(self.at).and_then(|i| i.source.as_ref()) {
            cx.open_url(&source.url);
        }
    }
}

/// How far from the middle what is shown is after it grew `k` times, `at` (from the middle too) staying on what it is
/// on.
fn kept(at: Pixels, was: Pixels, k: f32) -> Pixels {
    at - (at - was) * k
}

/// `pan` as far as the edges of what takes `size` of `room`; what fits stays in the middle.
fn within(pan: Pixels, size: Pixels, room: Pixels) -> Pixels {
    let most = ((size - room) / 2.).max(gpui::px(0.));
    pan.clamp(-most, most)
}

/// `at` moved one step in `n` images, round past the ends.
fn stepped(at: usize, n: usize, forward: bool) -> usize {
    match n {
        0 | 1 => 0,
        _ if forward => (at + 1) % n,
        _ => (at + n - 1) % n,
    }
}

/// The picture of `picture`, once it is in: decoded already, or from the web through the kit's pictures.
fn picture(picture: &Picture, cx: &App) -> Option<artoo_ui_kit::pictures::Picture> {
    match picture {
        Picture::Decoded(image) => {
            let size = imagesize::blob_size(image.bytes())
                .ok()
                .map(|s| (s.width as u32, s.height as u32));
            Some((image.clone(), size))
        }
        Picture::Web { src, project } => {
            let pictures = artoo_ui_kit::pictures::get(cx)?;
            match project {
                Some(project) if src.starts_with("/uploads/") => pictures.upload(project, src),
                _ => pictures.image(src),
            }
        }
    }
}

/// `name` with the extension its bytes say, when it has none.
fn with_extension(name: &str, image: &gpui::Image) -> String {
    if Path::new(name).extension().is_some() {
        return name.to_owned();
    }
    let ext = match image.format() {
        gpui::ImageFormat::Png => "png",
        gpui::ImageFormat::Jpeg => "jpg",
        gpui::ImageFormat::Webp => "webp",
        gpui::ImageFormat::Gif => "gif",
        gpui::ImageFormat::Svg => "svg",
        gpui::ImageFormat::Bmp => "bmp",
        gpui::ImageFormat::Tiff => "tiff",
        gpui::ImageFormat::Ico => "ico",
        gpui::ImageFormat::Pnm => "pnm",
    };
    let name = if name.trim().is_empty() {
        "image"
    } else {
        name
    };
    format!("{name}.{ext}")
}

/// `dir/name`, or `name (2).ext`, `(3)`… when it is taken.
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map_or(name.into(), |s| s.to_string_lossy());
    let ext = path.extension().map(|e| e.to_string_lossy());
    (2..)
        .map(|n| {
            dir.join(match &ext {
                Some(ext) => format!("{stem} ({n}).{ext}"),
                None => format!("{stem} ({n})"),
            })
        })
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// `w` × `h` fitted in `room`, never larger than it is.
fn fitted((w, h): (f32, f32), (rw, rh): (f32, f32)) -> (f32, f32) {
    let (w, h) = (w.max(1.), h.max(1.));
    let k = (rw.max(1.) / w).min(rh.max(1.) / h).min(1.);
    (w * k, h * k)
}

/// What the head says after the name: `2 of 2 · 214 KB · Ember Lind, 3 h ago`.
fn facts(at: usize, n: usize, bytes: Option<usize>, added: Option<&(String, i64)>) -> String {
    let mut facts = Vec::new();
    if n > 1 {
        facts.push(format!("{} of {n}", at + 1));
    }
    if let Some(bytes) = bytes {
        facts.push(format::bytes(bytes));
    }
    if let Some((who, when)) = added {
        facts.push(if who.is_empty() {
            format::ago(*when)
        } else {
            format!("{who}, {}", format::ago(*when))
        });
    }
    facts.join(" · ")
}

pub(crate) fn scrim() -> Rgba {
    Rgba {
        a: 0.94,
        ..theme::base()
    }
}

/// A button of the head: its icon, its words, its key on a long hover.
pub(crate) fn head_button(
    id: &'static str,
    icon: Option<&'static str>,
    label: String,
    tip: String,
) -> gpui::Stateful<gpui::Div> {
    use artoo_ui_kit::components::{self, Kind, Size};
    components::button_with(id, Kind::Outlined, Size::Bar, icon, &label).tip(tip)
}

/// A round step button beside the image.
fn step_button(id: &'static str, forward: bool, cx: &mut Context<State>) -> gpui::AnyElement {
    div()
        .id(id)
        .occlude()
        .flex_none()
        .size(px(STEP))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::hover())
        .cursor_pointer()
        .hover(|s| s.bg(theme::selected()))
        .child(
            icons::icon(if forward { "forward" } else { "back" })
                .size(px(18.))
                .text_color(theme::muted()),
        )
        .tip(if forward {
            "Next  →"
        } else {
            "Previous  ←"
        })
        .on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.step(forward, cx)))
        .into_any_element()
}

impl Render for State {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open.get() {
            return div().into_any_element();
        }
        if let Some(whole) = self.draw_whole(window, cx) {
            return whole;
        }
        let Some(image) = self.images.get(self.at).cloned() else {
            return div().into_any_element();
        };
        let n = self.images.len();
        let large = self.zoom > 1.;
        let shown = picture(&image.picture, cx);
        let bytes = shown.as_ref().map(|(p, _)| p.bytes().len());
        let zoom = ui_zoom();
        let view = window.viewport_size();
        let room = (
            f32::from(view.width) / zoom - 2. * (PAD + STEP + PAD),
            f32::from(view.height) / zoom - HEAD - 2. * PAD,
        );

        let head = div()
            .id("image-viewer-head")
            .occlude()
            .flex_none()
            .h(px(HEAD))
            // Clear of the window's buttons where the title bar is the app's (macOS).
            .pl(px(artoo_core::platform::TITLEBAR_INSET.max(20.)))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .bg(theme::panel())
            .border_b_1()
            .border_color(theme::island_border())
            .text_size(px(13.))
            .text_color(theme::text())
            .child(
                icons::icon("image")
                    .size(px(16.))
                    .text_color(theme::faint()),
            )
            .child(
                hover::cut("image-viewer-name", image.name.clone())
                    .flex_shrink(1.)
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(facts(self.at, n, bytes, image.added.as_ref())),
            )
            .child(div().flex_1())
            .child(
                head_button(
                    "image-viewer-download",
                    Some("download"),
                    "Download".to_owned(),
                    "Download  ⌘S".to_owned(),
                )
                .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.download(cx))),
            )
            .children(image.source.as_ref().map(|source| {
                head_button(
                    "image-viewer-source",
                    None,
                    format!("Open in {} ↗", source.name),
                    format!("Open in {}  ⌥⌘J", source.name),
                )
                .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.open_source(cx)))
            }))
            .child(
                artoo_ui_kit::components::icon_button(
                    "image-viewer-close",
                    "x",
                    artoo_ui_kit::components::Size::Bar,
                )
                .tip("Close  esc")
                .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.hide(cx))),
            );

        let (picture, (w, h)) = match shown {
            Some((picture, size)) => {
                // A size its header does not say (an SVG draws at any): a box of a page's picture.
                let natural = size.map_or((640., 480.), |(w, h)| (w as f32, h as f32));
                let (w, h) = fitted(natural, room);
                let (w, h) = (w * self.zoom, h * self.zoom);
                let picture = div()
                    .child(
                        img(picture)
                            .w(px(w))
                            .h(px(h))
                            .object_fit(gpui::ObjectFit::Contain)
                            .rounded(px(4.)),
                    )
                    .into_any_element();
                (picture, (w, h))
            }
            None => {
                let waits = div()
                    .w(px(480.))
                    .h(px(270.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme::island_border())
                    .text_size(px(13.))
                    .text_color(theme::muted())
                    .child(SharedString::from("Loading…"))
                    .into_any_element();
                (waits, (480., 270.))
            }
        };
        let picture = self.movable(picture, gpui::size(px(w), px(h)), PAD, cx);
        // Beside a picture that fits; larger, it has the window alone, ← → still step.
        let steps = (!large && n > 1).then(|| {
            div()
                .absolute()
                .size_full()
                .px(px(PAD))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(w + 2. * PAD))
                .child(step_button("image-viewer-back", false, cx))
                .child(step_button("image-viewer-next", true, cx))
                .into_any_element()
        });
        let shown = std::iter::once(picture).chain(steps).collect();
        self.over_all("image-viewer", head, shown, cx)
            .into_any_element()
    }
}

/// Two pictures a snapshot opens the viewer on, the second shown: what a page with two screenshots hands it.
fn sample() -> Vec<Image> {
    let shot = |w: u32, h: u32, accent: [u8; 3]| -> Arc<gpui::Image> {
        let picture = image::RgbaImage::from_fn(w, h, |x, y| {
            let row = y / 28;
            let bar = 24 + (row * 37 % 9) * 40;
            if y < 30 {
                image::Rgba([48, 52, 62, 255])
            } else if y % 28 < 14 && x > 24 && x < bar + 24 && row % 5 != 0 {
                let [r, g, b] = if row % 3 == 0 {
                    accent
                } else {
                    [150, 160, 176]
                };
                image::Rgba([r, g, b, 255])
            } else {
                image::Rgba([30, 33, 40, 255])
            }
        });
        let mut png = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut png, image::ImageFormat::Png)
            .expect("a PNG in memory");
        Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            png.into_inner(),
        ))
    };
    let day = format::now() - 3 * 3600;
    vec![
        Image {
            key: "refund-replay.png".to_owned(),
            name: "refund-replay.png".to_owned(),
            picture: Picture::Decoded(shot(960, 540, [97, 175, 239])),
            added: Some(("Juniper Hale".to_owned(), day - 6 * 86400)),
            source: None,
        }
        .source("Jira", "https://example.atlassian.net/browse/PAY-412"),
        Image {
            key: "ledger-remainders.png".to_owned(),
            name: "ledger-remainders.png".to_owned(),
            picture: Picture::Decoded(shot(1280, 720, [224, 108, 117])),
            added: Some(("Ember Lind".to_owned(), day)),
            source: None,
        }
        .source("Jira", "https://example.atlassian.net/browse/PAY-412"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_round_the_page() {
        assert_eq!(stepped(1, 2, true), 0);
        assert_eq!(stepped(0, 2, false), 1);
        assert_eq!(stepped(0, 3, true), 1);
        assert_eq!(stepped(0, 1, true), 0);
    }

    #[test]
    fn what_is_under_the_fingers_stays_under_them() {
        let p = |v| gpui::px(v);
        // 100 off the middle, moved by -50: on 150 of it; twice as large that is 300, so it is moved by -200.
        assert_eq!(kept(p(100.), p(-50.), 2.), p(-200.));
        assert_eq!(kept(p(100.), p(-200.), 0.5), p(-50.));
    }

    #[test]
    fn a_picture_moves_to_its_edges_and_one_that_fits_stays_in_the_middle() {
        let p = |v| gpui::px(v);
        assert_eq!(within(p(900.), p(1500.), p(1000.)), p(250.));
        assert_eq!(within(p(-900.), p(1500.), p(1000.)), p(-250.));
        assert_eq!(within(p(-100.), p(1500.), p(1000.)), p(-100.));
        assert_eq!(within(p(40.), p(800.), p(1000.)), p(0.));
    }

    #[test]
    fn an_image_is_never_drawn_larger_than_it_is() {
        assert_eq!(fitted((400., 300.), (1000., 800.)), (400., 300.));
        assert_eq!(fitted((2000., 1000.), (1000., 800.)), (1000., 500.));
        assert_eq!(fitted((1000., 2000.), (1000., 800.)), (400., 800.));
    }

    #[test]
    fn the_head_says_which_size_and_who() {
        let at = format::now() - 3 * 3600;
        assert_eq!(
            facts(1, 2, Some(219_136), Some(&("Ember Lind".to_owned(), at))),
            "2 of 2 · 214.0 KB · Ember Lind, 3 h ago"
        );
        assert_eq!(facts(0, 1, None, None), "");
    }

    #[test]
    fn a_saved_image_takes_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(free_path(dir.path(), "a.png"), dir.path().join("a.png"));
        std::fs::write(dir.path().join("a.png"), b"x").unwrap();
        std::fs::write(dir.path().join("a (2).png"), b"x").unwrap();
        assert_eq!(free_path(dir.path(), "a.png"), dir.path().join("a (3).png"));
    }
}
