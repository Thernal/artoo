//! What folds, one component everywhere (the owner, 2026-12-30: a section folded had its rounded ground on one page
//! and none on another, one moved and another jumped): its head — a band with a chevron that turns, its name, its
//! count, a rounded ground while it is folded — and what is under it, growing and going in size and alpha. A page
//! draws no chevron, ground or motion of its own for a fold.

use crate::{icons, motion, px, room::Heights, theme, tokens};
use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, SharedString, Window, div, prelude::*,
};
use std::{cell::Cell, rc::Rc, time::Instant};

/// The height of a fold's head.
pub const BAND: f32 = 28.;

/// A fold's chevron: down while `open`, turning a quarter to the right as it folds.
pub fn chevron(id: impl Into<ElementId>, open: bool) -> impl IntoElement {
    motion::toward(
        icons::icon("chevron")
            .flex_none()
            .size(px(14.))
            .text_color(theme::faint()),
        id,
        open,
        false,
        motion::FAST,
        |chevron, v| {
            chevron.with_transformation(gpui::Transformation::rotate(gpui::radians(
                -std::f32::consts::FRAC_PI_2 * (1. - v),
            )))
        },
    )
}

/// A head's band, its chevron in it: the caller adds its words after it. `shut`: folded, on its ground; none when it
/// does not fold, no chevron then. `id` is one among its siblings.
pub fn band(id: impl Into<ElementId>, shut: Option<bool>) -> Div {
    let id = id.into();
    ground(id.clone(), shut == Some(true))
        .children(shut.map(|shut| chevron((id, "chevron"), !shut)))
        .when(shut.is_some(), |s| {
            s.cursor_pointer().hover(|s| s.bg(theme::hover()))
        })
}

/// The band without its chevron, for a head whose chevron alone folds it, on its ground while `on`: the ground comes
/// and goes as the chevron turns.
pub fn ground(id: impl Into<ElementId>, on: bool) -> Div {
    let id = id.into();
    div()
        .relative()
        .min_w_0()
        .h(px(BAND))
        .pl(px(6.))
        .pr(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(tokens::RADIUS_SM))
        .child(motion::toward(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(px(tokens::RADIUS_SM))
                .bg(theme::overlay(3)),
            (id, "ground"),
            on,
            false,
            motion::FAST,
            |ground, v| ground.opacity(v),
        ))
}

/// How many a fold holds, after its name.
pub fn count(n: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::faint())
        .child(n.into())
}

/// What is under a fold's head: it grows from nothing to its height, fading in, and goes the same way. It keeps how it
/// moves itself, by its place in the page (`id`): the caller says only whether it is `open`. Shut and still, `content`
/// is not drawn.
pub fn content<E: IntoElement + 'static>(
    id: impl Into<ElementId>,
    open: bool,
    content: impl FnOnce() -> E + 'static,
) -> impl IntoElement {
    Content {
        id: id.into(),
        open,
        content: Some(Box::new(|| content().into_any_element())),
    }
}

struct Content {
    id: ElementId,
    open: bool,
    content: Option<Box<dyn FnOnce() -> AnyElement>>,
}

/// What a fold's content keeps between frames.
#[derive(Clone)]
struct Kept {
    folds: Rc<motion::Folds>,
    heights: Heights,
    open: Rc<Cell<bool>>,
    turned: Rc<Cell<Option<Instant>>>,
}

impl Kept {
    fn new(open: bool) -> Self {
        Kept {
            folds: Rc::default(),
            heights: Heights::default(),
            open: Rc::new(Cell::new(open)),
            turned: Rc::default(),
        }
    }

    /// Drawn `open` now: whether it is on its way there.
    fn moving(&self, open: bool) -> bool {
        if self.open.replace(open) != open {
            self.turned.set(Some(Instant::now()));
        }
        self.turned.get().is_some_and(motion::on_its_way)
    }
}

impl IntoElement for Content {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Content {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let open = self.open;
        let kept = window.with_element_state(id.expect("it has an id"), |was: Option<Kept>, _| {
            let kept = was.unwrap_or_else(|| Kept::new(open));
            (kept.clone(), kept)
        });
        let moving = kept.moving(open);
        let mut drawn = (open || moving)
            .then(|| self.content.take().expect("drawn once")())
            .and_then(|content| {
                motion::folding(&kept.folds, &kept.heights, moving, "it", open, content)
            })
            .unwrap_or_else(|| {
                // It learns it is shut, to move as it opens.
                kept.folds.shutting("it", open);
                div().into_any_element()
            });
        (drawn.request_layout(window, cx), drawn)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        drawn: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        drawn.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        drawn: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        drawn.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::Kept;

    #[test]
    fn a_fold_moves_when_turned_not_when_first_drawn() {
        let kept = Kept::new(false);
        assert!(!kept.moving(false), "first drawn");
        assert!(kept.moving(true), "opened");
        assert!(kept.moving(true), "on its way");
        let kept = Kept::new(true);
        assert!(!kept.moving(true));
        assert!(kept.moving(false), "shut");
    }
}
