//! Where the first window was left — its size and place, full screen or not, on which display — kept in `window.txt` as
//! it changes and given to the next start (the owner, 2026-12-30). A display gone since, or a place off it, is the
//! middle of the one there is, at the size kept.

use artoo_core::storage;
use gpui::{App, Bounds, Context, Pixels, Task, Window, WindowBounds, point, px, size};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const FILE: &str = "window.txt";
/// A drag of the window's edge is written once it rests.
const REST: Duration = Duration::from_millis(300);
/// The least of the window's top that must be on the display for its place to be kept.
const SEEN: f32 = 120.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Windowed,
    Maximized,
    Fullscreen,
}

/// What is kept: the shape, the place it goes back to from full screen, the display.
#[derive(Clone, Debug, PartialEq)]
struct Kept {
    shape: Shape,
    bounds: Bounds<Pixels>,
    display: String,
}

impl Kept {
    fn of(window: &Window, cx: &App) -> Self {
        let (shape, bounds) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (Shape::Windowed, b),
            WindowBounds::Maximized(b) => (Shape::Maximized, b),
            WindowBounds::Fullscreen(b) => (Shape::Fullscreen, b),
        };
        let display = (window.display(cx))
            .and_then(|d| d.uuid().ok())
            .map(|id| id.to_string())
            .unwrap_or_default();
        Self {
            shape,
            bounds,
            display,
        }
    }

    fn text(&self) -> String {
        let shape = match self.shape {
            Shape::Windowed => "windowed",
            Shape::Maximized => "maximized",
            Shape::Fullscreen => "fullscreen",
        };
        let b = self.bounds;
        let [x, y, w, h] = [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
        format!("{shape} {x} {y} {w} {h} {}\n", self.display)
    }

    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let shape = match words.next()? {
            "windowed" => Shape::Windowed,
            "maximized" => Shape::Maximized,
            "fullscreen" => Shape::Fullscreen,
            _ => return None,
        };
        let mut number = || {
            let n = words.next()?.parse::<f32>().ok()?;
            n.is_finite().then_some(px(n))
        };
        let origin = point(number()?, number()?);
        let size = size(number()?, number()?);
        Some(Self {
            shape,
            bounds: Bounds::new(origin, size),
            display: words.next().unwrap_or_default().to_owned(),
        })
    }

    /// Its place on `display`, no larger than it: where it was while its top is there to be taken hold of, else the
    /// middle.
    fn on(&self, display: Bounds<Pixels>, least: gpui::Size<Pixels>) -> Bounds<Pixels> {
        let size = self.bounds.size.max(&least).min(&display.size);
        let at = self.bounds.origin;
        let seen = at.x + size.width >= display.left() + px(SEEN)
            && at.x <= display.right() - px(SEEN)
            && at.y >= display.top()
            && at.y <= display.bottom() - px(SEEN);
        match seen {
            true => Bounds::new(at, size),
            false => Bounds::centered_at(display.center(), size),
        }
    }
}

/// The first window as it was left, and its display; none the first time.
pub(super) fn kept(
    least: gpui::Size<Pixels>,
    cx: &App,
) -> Option<(WindowBounds, Option<gpui::DisplayId>)> {
    let kept = Kept::parse(&storage::read(FILE))?;
    let same = cx.displays().into_iter().find(|d| {
        d.uuid()
            .is_ok_and(|id| !kept.display.is_empty() && id.to_string() == kept.display)
    });
    let display = same.clone().or_else(|| cx.primary_display())?;
    let bounds = match same {
        Some(_) => kept.on(display.bounds(), least),
        // Its display is not here: the size alone is kept.
        None => {
            let size = kept.bounds.size.max(&least).min(&display.bounds().size);
            Bounds::centered_at(display.bounds().center(), size)
        }
    };
    let bounds = match kept.shape {
        Shape::Windowed => WindowBounds::Windowed(bounds),
        Shape::Maximized => WindowBounds::Maximized(bounds),
        Shape::Fullscreen => WindowBounds::Fullscreen(bounds),
    };
    Some((bounds, Some(display.id())))
}

/// Keeps `window`'s place as it changes, once it rests.
pub(super) fn keep<T: 'static>(window: &mut Window, cx: &mut Context<T>) {
    let writing: Rc<RefCell<Option<Task<()>>>> = Rc::default();
    cx.observe_window_bounds(window, move |_, window, cx| {
        let task = cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(REST).await;
            cx.update(|window, cx| storage::save(FILE, Kept::of(window, cx).text()))
                .ok();
        });
        *writing.borrow_mut() = Some(task);
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn at(bounds: Bounds<Pixels>) -> Kept {
        Kept {
            shape: Shape::Fullscreen,
            bounds,
            display: "37d8832a-2d66-02ca-b9f7-8f30a301b230".into(),
        }
    }

    #[test]
    fn what_is_kept_reads_back_and_a_broken_file_is_nothing() {
        let kept = at(rect(12.5, 40., 1480., 920.));
        assert_eq!(Kept::parse(&kept.text()), Some(kept));
        for broken in [
            "",
            "windowed",
            "windowed 1 2 3",
            "windowed 1 2 NaN 4",
            "x 1 2 3 4",
        ] {
            assert_eq!(Kept::parse(broken), None, "{broken}");
        }
    }

    #[test]
    fn a_window_comes_back_where_it_was_and_never_off_its_display() {
        let (display, least) = (rect(0., 0., 1728., 1117.), size(px(900.), px(500.)));
        let there = rect(100., 60., 1200., 800.);
        assert_eq!(at(there).on(display, least), there);
        // Off to the side, or under the edge: the middle, at its size.
        for gone in [
            rect(4000., 60., 1200., 800.),
            rect(100., 1100., 1200., 800.),
        ] {
            assert_eq!(at(gone).on(display, least), rect(264., 158.5, 1200., 800.));
        }
        // Larger than the display it is on now: no larger than it.
        let large = at(rect(0., 0., 3000., 2000.)).on(display, least);
        assert_eq!(large, display);
    }
}
