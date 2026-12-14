//! How images are looked at in a diff — 2-up, swipe or onion skin —, each decoded once, and the words on what
//! changed between the sides. A changed image is shown as an image, as GitLab does: the two sides next to each
//! other with their sizes (2-up), the new one wiped over the old (Swipe), or laid over it (Onion skin). An SVG can
//! switch to its source, the text diff. A click goes to the host (`PaneEvent`).

use crate::review::{FileEvent, Host, PaneEvent, Review};
use artoo_core::git::{ChangeKind, FileDiff, ImageKind, ImageSide};
use artoo_images_api::{Image as ViewedImage, Picture, Viewer as ImageViewer};
use artoo_review_api::viewers::{Drawing, Viewer};
use artoo_ui_kit::components;
use artoo_ui_kit::controls::{chip, group};
use artoo_ui_kit::hover::Hover as _;
use artoo_ui_kit::{px, theme};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, FontWeight, ImageFormat, MouseButton, ObjectFit, Pixels,
    div, img, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// The box an image is drawn in at most, before the interface zoom.
pub use artoo_ui_kit::format::bytes;

pub const MAX_W: f32 = 720.;
pub const MAX_H: f32 = 520.;

/// How a changed image is looked at.
pub use artoo_review_api::ImageMode as Mode;

/// How images are being looked at, and the decoded images kept between frames.
pub struct Images {
    pub mode: Mode,
    /// Where the swipe is, or how opaque the new image is: 0 … 1.
    pub mix: f32,
    /// Where the swipe or onion box was drawn, for the mouse.
    pub area: Rc<Cell<Option<Bounds<Pixels>>>>,
    cache: RefCell<HashMap<usize, Arc<gpui::Image>>>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            mix: 0.5,
            area: Rc::default(),
            cache: RefCell::default(),
        }
    }
}

impl Images {
    /// The image of one side, decoded once per set of bytes.
    pub fn image(&self, side: &ImageSide) -> Arc<gpui::Image> {
        let key = Arc::as_ptr(&side.bytes) as *const u8 as usize;
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 24 {
            cache.clear();
        }
        cache
            .entry(key)
            .or_insert_with(|| {
                Arc::new(gpui::Image::from_bytes(
                    format(side.kind),
                    side.bytes.to_vec(),
                ))
            })
            .clone()
    }
}

pub fn format(kind: ImageKind) -> ImageFormat {
    match kind {
        ImageKind::Png => ImageFormat::Png,
        ImageKind::Jpeg => ImageFormat::Jpeg,
        ImageKind::Gif => ImageFormat::Gif,
        ImageKind::Webp => ImageFormat::Webp,
        ImageKind::Bmp => ImageFormat::Bmp,
        ImageKind::Ico => ImageFormat::Ico,
        ImageKind::Tiff => ImageFormat::Tiff,
        ImageKind::Svg => ImageFormat::Svg,
    }
}

/// `PNG · 640 × 480 · 12.3 KB`.
pub fn describe(side: &ImageSide) -> String {
    let size = side
        .size
        .map(|(w, h)| format!(" · {w} × {h}"))
        .unwrap_or_default();
    format!("{}{size} · {}", side.kind.label(), bytes(side.bytes.len()))
}

/// What changed between the sides: `640 × 480 → 800 × 600 · +1.8 KB`.
pub fn change(old: &ImageSide, new: &ImageSide) -> String {
    let size = match (old.size, new.size) {
        (Some(a), Some(b)) if a != b => format!("{} × {} → {} × {}", a.0, a.1, b.0, b.1),
        (Some(_), Some(_)) => "same size".to_owned(),
        _ => String::new(),
    };
    let delta = new.bytes.len() as i64 - old.bytes.len() as i64;
    let weight = match delta {
        0 => "same weight".to_owned(),
        d if d > 0 => format!("+{}", bytes(d as usize)),
        d => format!("−{}", bytes((-d) as usize)),
    };
    [size, weight]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The size to draw an image of `size` at: as it is, or scaled down into the box.
pub fn fit(size: Option<(u32, u32)>, max_w: f32, max_h: f32) -> (f32, f32) {
    let (w, h) = size.map_or((max_w, max_h), |(w, h)| (w.max(1) as f32, h.max(1) as f32));
    let scale = (max_w / w).min(max_h / h).min(1.);
    (w * scale, h * scale)
}

/// Whether either side of `file` is an SVG.
pub fn is_svg(file: &FileDiff) -> bool {
    [&file.old_image, &file.new_image]
        .into_iter()
        .flatten()
        .any(|s| s.kind == ImageKind::Svg)
}

/// The border an image sits in, in its side's colour.
pub fn frame(tone: gpui::Rgba) -> gpui::Div {
    div()
        .p(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(tone)
        .bg(theme::panel())
}

/// The images' id among the viewers.
pub const ID: &str = "review.image";

/// A changed image: alone, its sides with the way they are looked at; among every file, a line that opens it alone.
pub fn viewer() -> Viewer {
    Viewer {
        id: ID,
        order: 20,
        claims: Rc::new(|f: &FileDiff| f.old_image.is_some() || f.new_image.is_some()),
        draw: Rc::new(|d: &Drawing, cx: &App| {
            let ix = d.ix;
            match d.review.downcast_ref::<Review>() {
                Some(review) if d.alone => review.render_image(d.file, d.host.clone(), cx),
                _ => {
                    let host = d.host.clone();
                    crate::stack::note_line("An image.".to_owned())
                        .child(
                            crate::stack::note_action("image-alone", ix, "View it on its own")
                                .on_click(move |_: &ClickEvent, _, cx| {
                                    host.file(FileEvent::Alone(ix), cx)
                                }),
                        )
                        .into_any_element()
                }
            }
        }),
    }
}

/// What the viewer knows a side by: its file's path and which side.
fn side_key(file: &FileDiff, old: bool) -> String {
    let path = if old {
        file.old_path.as_deref().or(file.new_path.as_deref())
    } else {
        file.new_path.as_deref().or(file.old_path.as_deref())
    };
    format!(
        "{}#{}",
        path.unwrap_or_default(),
        if old { "old" } else { "new" }
    )
}

impl Review {
    /// The diff's images as the viewer steps through them (#211): each image file's sides in the diff's order, its
    /// old one first; who and when, the commit's when the diff is one.
    pub fn diff_images(&self) -> Vec<ViewedImage> {
        let Some(diff) = &self.diff else {
            return Vec::new();
        };
        let added = match &diff.header {
            artoo_review_api::diff::Header::Commit(c) => Some((c.author.clone(), c.time)),
            _ => None,
        };
        let mut images = Vec::new();
        for file in diff.files.iter() {
            let both = file.old_image.is_some() && file.new_image.is_some();
            for (old, side) in [(true, &file.old_image), (false, &file.new_image)] {
                let Some(side) = side else { continue };
                let path = if old { &file.old_path } else { &file.new_path };
                let path = path
                    .as_deref()
                    .or(file.new_path.as_deref())
                    .unwrap_or_default();
                let name = path.rsplit('/').next().unwrap_or(path);
                images.push(ViewedImage {
                    key: side_key(file, old),
                    name: match (both, old) {
                        (true, true) => format!("{name} (before)"),
                        (true, false) => format!("{name} (after)"),
                        _ => name.to_owned(),
                    },
                    picture: Picture::Decoded(self.images.image(side)),
                    added: added.clone(),
                    source: None,
                });
            }
        }
        images
    }

    /// The tab's viewer, through the frame the review was made in.
    fn viewer(&self) -> Option<Rc<dyn ImageViewer>> {
        let frame = self.frame.as_ref()?.upgrade()?;
        frame.services().get::<Rc<dyn ImageViewer>>()
    }

    /// The sides next to each other, each with its kind, size and weight; a click opens a side whole (#211).
    pub fn render_two_up(&self, file: &FileDiff, cx: &App) -> impl IntoElement + use<> {
        let half = MAX_W / 2. + 40.;
        let viewer = self.viewer();
        let shown = viewer.as_ref().and_then(|v| v.shown(cx));
        let images = Rc::new(self.diff_images());
        let side = |image: Option<&ImageSide>, before: bool| {
            let key = side_key(file, before);
            let marked = shown.as_deref() == Some(key.as_str());
            let opens = viewer.clone().map(|viewer| {
                let images = images.clone();
                move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut App| {
                    let at = images.iter().position(|i| i.key == key).unwrap_or(0);
                    viewer.open(images.to_vec(), at, cx);
                }
            });
            let tone = if before {
                theme::removed()
            } else {
                theme::added()
            };
            let label = match (before, file.change) {
                (true, _) => "Before",
                (false, _) => "After",
            };
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .w(px(half))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tone)
                        .child(label),
                )
                .child(match image {
                    Some(s) => {
                        let (w, h) = fit(s.size, half - 16., MAX_H);
                        frame(if marked { theme::accent() } else { tone })
                            .id(if before {
                                "image-before"
                            } else {
                                "image-after"
                            })
                            .when(marked, |f| f.border_2())
                            .child(
                                img(self.images.image(s))
                                    .w(px(w))
                                    .h(px(h))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .when_some(opens, |f, opens| f.cursor_pointer().on_click(opens))
                            .into_any_element()
                    }
                    None => div()
                        .w(px(half - 16.))
                        .h(px(120.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .border_1()
                        .border_dashed()
                        .border_color(theme::island_border())
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(if before {
                            "Not there before"
                        } else {
                            "Deleted"
                        })
                        .into_any_element(),
                })
                .children(image.map(|s| {
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(describe(s))
                }))
        };
        let added = file.change == ChangeKind::Added;
        let deleted = file.change == ChangeKind::Deleted;
        div()
            .flex()
            .items_start()
            .gap_4()
            .when(!added, |s| s.child(side(file.old_image.as_ref(), true)))
            .when(!deleted, |s| s.child(side(file.new_image.as_ref(), false)))
    }
}

impl Review {
    /// Changed image `file` with its toolbar: how it is looked at, an SVG's Image | Source, what changed.
    pub fn render_image(&self, file: &FileDiff, host: Rc<dyn Host>, cx: &App) -> AnyElement {
        let both = file.old_image.is_some() && file.new_image.is_some();
        let mode = if both { self.images.mode } else { Mode::TwoUp };
        let event = |event: PaneEvent| {
            let host = host.clone();
            move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                host.pane(event.clone(), cx)
            }
        };
        let modes = group().children(Mode::ALL.map(|m| {
            chip(m.label(), m.label(), mode == m)
                .when(!both && m != Mode::TwoUp, |s| s.opacity(0.4))
                .on_click(event(PaneEvent::ImageMode(m)))
        }));
        let summary = match (&file.old_image, &file.new_image) {
            (Some(old), Some(new)) => change(old, new),
            (None, Some(new)) => format!("Added · {}", describe(new)),
            (Some(old), None) => format!("Deleted · {}", describe(old)),
            (None, None) => String::new(),
        };
        let toolbar = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py(px(8.))
            .border_b_1()
            .border_color(theme::island_border())
            .child(modes)
            .children(is_svg(file).then(|| {
                // Image · Source as glyphs, each named in its tooltip (Design: a view switch is glyphs).
                components::segments()
                    .child(
                        components::segment_glyph("svg-image", "image", true)
                            .tip("Image")
                            .on_click(event(PaneEvent::SvgSource(false))),
                    )
                    .child(
                        components::segment_glyph("svg-source", "code", false)
                            .tip("Source")
                            .on_click(event(PaneEvent::SvgSource(true))),
                    )
            }))
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(summary),
            );
        let body = match (mode, &file.old_image, &file.new_image) {
            (Mode::Swipe | Mode::Onion, Some(old), Some(new)) => self
                .render_overlay(mode, old, new, host.clone())
                .into_any_element(),
            _ => self.render_two_up(file, cx).into_any_element(),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(
                div()
                    .id("image-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .flex()
                    .justify_center()
                    .child(body),
            )
            .into_any_element()
    }

    /// The new side over the old: wiped in from the left up to the handle (Swipe), or faded in (Onion skin). A
    /// drag in the box or on the bar moves it.
    fn render_overlay(
        &self,
        mode: Mode,
        old: &ImageSide,
        new: &ImageSide,
        host: Rc<dyn Host>,
    ) -> impl IntoElement + use<> {
        // One box for both, sized by the larger side.
        let size = match (old.size, new.size) {
            (Some(a), Some(b)) => Some((a.0.max(b.0), a.1.max(b.1))),
            (a, b) => a.or(b),
        };
        let (w, h) = fit(size, MAX_W, MAX_H);
        let mix = self.images.mix;
        let picture = |side: &ImageSide| {
            img(self.images.image(side))
                .absolute()
                .top_0()
                .left_0()
                .w(px(w))
                .h(px(h))
                .object_fit(ObjectFit::Contain)
        };
        let area = self.images.area.clone();
        let set = {
            let area = area.clone();
            move |x: Pixels, cx: &mut gpui::App| {
                if let Some(b) = area.get() {
                    let at = f32::from(x - b.origin.x) / f32::from(b.size.width).max(1.);
                    host.pane(PaneEvent::ImageMix(at.clamp(0., 1.)), cx);
                }
            }
        };
        let (down, drag) = (set.clone(), set);
        let stage = div()
            .relative()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .rounded(px(4.))
            .overflow_hidden()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::island_border())
            .child(picture(old))
            .child(match mode {
                Mode::Swipe => div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h(px(h))
                    .w(px(w * mix))
                    .overflow_hidden()
                    .child(picture(new))
                    .into_any_element(),
                _ => picture(new).opacity(mix).into_any_element(),
            })
            .when(mode == Mode::Swipe, |s| {
                s.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(w * mix - 1.))
                        .w(px(2.))
                        .h(px(h))
                        .bg(theme::accent()),
                )
            })
            .child(
                gpui::canvas(move |bounds, _, _| area.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .cursor_col_resize()
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                down(event.position.x, cx)
            })
            .on_mouse_move(move |event, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    drag(event.position.x, cx)
                }
            });
        let (left, right) = match mode {
            Mode::Swipe => ("After ←", "→ Before"),
            _ => ("Before", "After"),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .child(stage)
            .child(
                div()
                    .w(px(w.max(240.)))
                    .flex()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(left)
                    .child(format!("{}%", (mix * 100.).round()))
                    .child(right),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .child("Drag across the image to move it"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(size: (u32, u32), len: usize) -> ImageSide {
        ImageSide {
            kind: ImageKind::Png,
            bytes: vec![0; len].into(),
            size: Some(size),
        }
    }

    #[test]
    fn the_change_says_size_and_weight() {
        assert_eq!(
            change(&side((640, 480), 2048), &side((800, 600), 4096)),
            "640 × 480 → 800 × 600 · +2.0 KB"
        );
        assert_eq!(
            change(&side((16, 16), 300), &side((16, 16), 200)),
            "same size · −100 B"
        );
    }

    #[test]
    fn a_large_image_is_scaled_down_a_small_one_kept() {
        assert_eq!(fit(Some((1440, 520)), 720., 520.), (720., 260.));
        assert_eq!(fit(Some((32, 32)), 720., 520.), (32., 32.));
    }
}
