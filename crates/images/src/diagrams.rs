//! What draws the kit's diagrams (`artoo_ui_kit::diagrams`): each laid out once off the window's thread, in the
//! colours of the theme in force, and kept; opened and copied through the tab's viewer, which it tells by an action.

use crate::mermaid::{self, Look, Made};
use artoo_ui_kit::diagrams::{Ask, Diagrams, Drawn};
use artoo_ui_kit::{theme, ui_zoom};
use gpui::{App, Image, ImageFormat, RenderImage, Rgba, SharedString, SvgRenderer, Window};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

gpui::actions!(
    artoo,
    [
        /// The diagram clicked, over the window.
        OpenDiagram,
        /// The diagram whose copy button was pressed, copied as an image.
        CopyDiagram
    ]
);

/// Diagrams kept drawn; past it the one drawn longest ago goes.
const KEPT: usize = 64;

/// A diagram's text, scaled, and its own size.
#[derive(Clone)]
pub(crate) struct Sheet {
    svg: Arc<str>,
    pub size: (f32, f32),
}

impl Sheet {
    /// The picture drawn anew `scale` times its size, so it is sharp there.
    pub fn at(&self, scale: f32, svgs: &SvgRenderer) -> Option<Arc<RenderImage>> {
        let (w, h) = (self.size.0 * scale, self.size.1 * scale);
        let svg = mermaid::sized(&self.svg, w, h, None);
        svgs.render_single_frame(svg.as_bytes(), 1.).ok()
    }

    /// The picture as a PNG, twice its size, on `ground`: what it is pasted into may be of any colour.
    fn png(&self, ground: Rgba, cx: &App) -> Option<Image> {
        let (w, h) = self.size;
        let svg = mermaid::sized(&self.svg, w, h, Some(&hex(ground)));
        // The renderer doubles what it is given.
        let drawn = (cx.svg_renderer())
            .render_single_frame(svg.as_bytes(), 1.)
            .ok()?;
        let side = |n: gpui::DevicePixels| u32::try_from(i32::from(n)).ok();
        let size = drawn.size(0);
        let (w, h) = (side(size.width)?, side(size.height)?);
        let mut pixels = drawn.as_bytes(0)?.to_vec();
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_raw(w, h, pixels)?
            .write_to(&mut png, image::ImageFormat::Png)
            .ok()?;
        Some(Image::from_bytes(ImageFormat::Png, png.into_inner()))
    }
}

/// One asked for, by what it says, the colours it is in and the interface's size.
#[derive(Clone)]
enum Kept {
    Going,
    Sheet(Sheet, Arc<RenderImage>),
    Not { line: Option<usize>, why: String },
}

#[derive(Default)]
struct Shelf {
    kept: HashMap<u64, (Kept, u64)>,
    /// Counts the asks, so the one asked for longest ago is known.
    turn: u64,
}

#[derive(Default)]
pub(crate) struct Mermaid {
    shelf: Arc<Mutex<Shelf>>,
    /// The one an action is about, for the tab that takes it.
    at_hand: Mutex<Option<(Ask, SharedString)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Mermaid {
    pub fn at_hand(&self) -> Option<(Ask, SharedString)> {
        lock(&self.at_hand).clone()
    }

    fn kept(&self, ask: &Ask, cx: &App) -> Kept {
        let (look, zoom) = (look(), ui_zoom());
        let mut key = DefaultHasher::new();
        (ask, &look, zoom.to_bits()).hash(&mut key);
        let key = key.finish();
        {
            let mut shelf = lock(&self.shelf);
            shelf.turn += 1;
            let turn = shelf.turn;
            if let Some((kept, last)) = shelf.kept.get_mut(&key) {
                *last = turn;
                return kept.clone();
            }
            shelf.kept.insert(key, (Kept::Going, turn));
        }
        let (shelf, ask, svgs) = (self.shelf.clone(), ask.clone(), cx.svg_renderer());
        let drawing = cx.background_executor().spawn(async move {
            let against = (ask.against.as_ref()).map(|(other, mark)| (other.as_str(), *mark));
            match mermaid::draw(&ask.source, against, &look) {
                Made::Svg { svg, size } => {
                    let sheet = Sheet {
                        svg: svg.into(),
                        size,
                    };
                    match sheet.at(zoom, &svgs) {
                        Some(image) => Kept::Sheet(sheet, image),
                        None => Kept::Not {
                            line: None,
                            why: "its picture could not be made".to_owned(),
                        },
                    }
                }
                Made::Not { line, why } => Kept::Not { line, why },
            }
        });
        cx.spawn(async move |cx| {
            let done = drawing.await;
            let gone = {
                let mut shelf = lock(&shelf);
                let turn = shelf.turn;
                shelf.kept.insert(key, (done, turn));
                let old = (shelf.kept.len() > KEPT)
                    .then(|| shelf.kept.iter().min_by_key(|(_, (_, last))| *last))
                    .flatten()
                    .map(|(k, _)| *k);
                old.and_then(|k| shelf.kept.remove(&k))
            };
            cx.update(|cx| {
                if let Some((Kept::Sheet(_, image), _)) = gone {
                    cx.drop_image(image, None);
                }
                cx.refresh_windows();
            });
        })
        .detach();
        Kept::Going
    }

    /// The diagram to be drawn at any size, once it is laid out.
    pub fn sheet(&self, ask: &Ask, cx: &App) -> Option<Sheet> {
        match self.kept(ask, cx) {
            Kept::Sheet(sheet, _) => Some(sheet),
            _ => None,
        }
    }

    /// The diagram as a PNG, once it is laid out.
    pub fn png(&self, ask: &Ask, cx: &App) -> Option<Image> {
        self.sheet(ask, cx)?.png(theme::card(), cx)
    }
}

impl Diagrams for Mermaid {
    fn draw(&self, ask: &Ask, cx: &App) -> Drawn {
        match self.kept(ask, cx) {
            Kept::Going => Drawn::Going,
            Kept::Sheet(sheet, image) => Drawn::Picture(image, sheet.size),
            Kept::Not { line, why } => Drawn::Not { line, why },
        }
    }

    fn open(&self, ask: &Ask, place: SharedString, window: &mut Window, cx: &mut App) {
        *lock(&self.at_hand) = Some((ask.clone(), place));
        window.dispatch_action(Box::new(OpenDiagram), cx);
    }

    fn copy(&self, ask: &Ask, window: &mut Window, cx: &mut App) {
        *lock(&self.at_hand) = Some((ask.clone(), SharedString::default()));
        window.dispatch_action(Box::new(CopyDiagram), cx);
    }
}

/// `over` laid on `under`: SVG here takes no see-through colour, a line crossing it would show.
fn on(over: Rgba, under: Rgba) -> Rgba {
    let mix = |o: f32, u: f32| o * over.a + u * (1. - over.a);
    Rgba {
        r: mix(over.r, under.r),
        g: mix(over.g, under.g),
        b: mix(over.b, under.b),
        a: 1.,
    }
}

fn hex(c: Rgba) -> String {
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

/// The theme in force as a diagram takes it (Design round 100: Artoo's own colours and face).
fn look() -> Look {
    let ground = on(theme::overlay(3), theme::card());
    let ink = |c: Rgba| hex(on(c, ground));
    let faded = |c: Rgba, a: f32| hex(on(Rgba { a, ..c }, ground));
    let hues = [
        theme::accent(),
        theme::added(),
        theme::warning(),
        theme::agent(),
        theme::info(),
        theme::removed(),
    ];
    Look {
        // The system's own face has no name an SVG can ask for: Inter stands in for it.
        face: match theme::ui_font() {
            face if face.starts_with('.') => "Inter".to_owned(),
            face => face.to_string(),
        },
        back: hex(ground),
        text: ink(theme::text()),
        node: ink(theme::overlay(5)),
        edge_of_node: faded(theme::text(), 0.22),
        ask: faded(theme::accent(), 0.14),
        edge_of_ask: faded(theme::accent(), 0.6),
        line: ink(theme::muted()),
        group: ink(theme::overlay(2)),
        note: faded(theme::warning(), 0.12),
        edge_of_note: faded(theme::warning(), 0.4),
        added: ink(theme::added()),
        added_ground: faded(theme::added(), 0.12),
        removed: ink(theme::removed()),
        removed_ground: faded(theme::removed(), 0.12),
        hues: hues.map(ink).to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_laid_on_another_is_whole() {
        let (white, black) = (gpui::rgb(0xffffff), gpui::rgb(0x000000));
        assert_eq!(hex(on(Rgba { a: 0.5, ..white }, black)), "#808080");
        assert_eq!(hex(on(white, black)), "#ffffff");
    }
}
