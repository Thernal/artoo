//! A diagram over the window (Design round 100, B2), in the viewer an image opens in: where it is said in the head,
//! its source a press away, copied as an image; − + and Fit at the foot, drawn anew at each size so it stays sharp.

use crate::diagrams::{Mermaid, Sheet};
use crate::viewer::{HEAD, PAD, State, head_button, scrim};
use artoo_shell_api::Toast;
use artoo_ui_kit::components::{Kind, Size, button, icon_button};
use artoo_ui_kit::diagrams::Ask;
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{hover, icons, px, theme, ui_zoom};
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, RenderImage, SharedString, Window,
    div, img, prelude::*,
};
use std::sync::Arc;

/// The sizes − and + go through, in percent.
const STEPS: [u32; 11] = [25, 50, 75, 100, 125, 150, 200, 250, 300, 350, 400];
/// The most Fit makes of a small one.
const FIT_MOST: f32 = 1.5;
/// Room kept for the sizes at the foot.
const FOOT: f32 = 72.;

/// The diagram open.
pub(crate) struct Whole {
    ask: Ask,
    place: SharedString,
    /// Its size in percent; none fits the window.
    size: Option<u32>,
    source: bool,
    /// Fingers on it: the picture drawn is stretched, and drawn anew once they let go.
    pinching: bool,
    /// Its size while they are, a fraction of a percent kept.
    live: Option<f32>,
    /// The picture last drawn, and the percent it was drawn at.
    drawn: Option<(u32, Arc<RenderImage>)>,
}

impl Whole {
    pub fn new(ask: Ask, place: SharedString) -> Self {
        Self {
            ask,
            place,
            size: None,
            source: false,
            pinching: false,
            live: None,
            drawn: None,
        }
    }
}

/// The percent a `w` × `h` diagram fits `room` at.
fn fit((w, h): (f32, f32), (rw, rh): (f32, f32)) -> u32 {
    let k = (rw / w.max(1.)).min(rh / h.max(1.)).min(FIT_MOST);
    ((k * 100.).floor() as u32).max(5)
}

/// The size after `now`, or before it; the ends stay.
fn step(now: u32, more: bool) -> u32 {
    match more {
        true => STEPS.into_iter().find(|s| *s > now),
        false => STEPS.into_iter().rev().find(|s| *s < now),
    }
    .unwrap_or(now)
}

/// The room a diagram has in the window, in the interface's pixels.
fn room(window: &Window) -> (f32, f32) {
    let (view, zoom) = (window.viewport_size(), ui_zoom());
    (
        f32::from(view.width) / zoom - 2. * PAD,
        f32::from(view.height) / zoom - HEAD - PAD - FOOT,
    )
}

impl State {
    pub fn copy_diagram(&mut self, ask: &Ask, mermaid: &Mermaid, cx: &mut Context<Self>) {
        match mermaid.png(ask, cx) {
            Some(png) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_image(&png));
                self.frame
                    .toast(Toast::new("Copied the diagram as an image").success(), cx);
            }
            None => self.frame.toast(
                Toast::new("The diagram could not be copied as an image"),
                cx,
            ),
        }
    }

    fn turn_source(&mut self, cx: &mut Context<Self>) {
        if let Some(whole) = &mut self.whole {
            whole.source = !whole.source;
            cx.notify();
        }
    }

    /// − or +, from the size it is drawn at.
    pub fn resize(&mut self, more: bool, cx: &mut Context<Self>) {
        if let Some(whole) = &mut self.whole {
            let now = whole.drawn.as_ref().map_or(100, |(at, _)| *at);
            whole.size = Some(step(now, more));
            cx.notify();
        }
    }

    /// The diagram `k` times as large as it is, what is at `at` staying there; `done` as the fingers let go.
    pub fn pinch_diagram(
        &mut self,
        k: f32,
        at: gpui::Point<gpui::Pixels>,
        done: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(whole) = self.whole.as_mut().filter(|w| !w.source) else {
            return;
        };
        let Some((drawn, _)) = whole.drawn else {
            return;
        };
        let was = whole.live.unwrap_or(drawn as f32);
        let now = (was * k).clamp(STEPS[0] as f32, STEPS[STEPS.len() - 1] as f32);
        whole.live = (!done).then_some(now);
        whole.pinching = !done;
        whole.size = Some(now.round() as u32);
        self.keep_place(now / was, Some(at));
        cx.notify();
    }

    pub fn fit_diagram(&mut self, cx: &mut Context<Self>) {
        if let Some(whole) = &mut self.whole {
            whole.size = None;
            cx.notify();
        }
    }

    pub fn copy_whole(&mut self, cx: &mut Context<Self>) {
        if let Some(ask) = self.whole.as_ref().map(|w| w.ask.clone()) {
            let mermaid = self.mermaid.clone();
            self.copy_diagram(&ask, &mermaid, cx);
        }
    }

    /// The diagram's picture at the size asked for, the one drawn before let go.
    fn picture_of(
        &mut self,
        sheet: &Sheet,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<(u32, Arc<RenderImage>)> {
        let whole = self.whole.as_mut()?;
        let at = whole.size.unwrap_or_else(|| fit(sheet.size, room(window)));
        if let Some((_, image)) = whole.drawn.as_ref().filter(|_| whole.pinching) {
            return Some((at, image.clone()));
        }
        if whole.drawn.as_ref().is_none_or(|(was, _)| *was != at) {
            let image = sheet.at(at as f32 / 100. * ui_zoom(), &cx.svg_renderer())?;
            if let Some((_, old)) = whole.drawn.replace((at, image)) {
                cx.drop_image(old, None);
            }
        }
        whole.drawn.clone()
    }

    pub fn draw_whole(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (ask, place, source) =
            (self.whole.as_ref()).map(|w| (w.ask.clone(), w.place.clone(), w.source))?;
        let sheet = self.mermaid.sheet(&ask, cx);
        let shown = sheet.and_then(|s| Some((s.size, self.picture_of(&s, window, cx)?)));
        let head = div()
            .id("diagram-head")
            .occlude()
            .flex_none()
            .h(px(HEAD))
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
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Diagram"),
            )
            .child(
                hover::cut("diagram-place", place)
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(theme::muted()),
            )
            .child(
                head_button(
                    "diagram-source",
                    Some(if source { "image" } else { "code" }),
                    if source {
                        "Show diagram"
                    } else {
                        "Show source"
                    }
                    .to_owned(),
                    "What it is written as, or the diagram".to_owned(),
                )
                .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.turn_source(cx))),
            )
            .child(
                head_button(
                    "diagram-copy",
                    Some("copy"),
                    "Copy as an image".to_owned(),
                    "Copy as an image  ⌘C".to_owned(),
                )
                .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.copy_whole(cx))),
            )
            .child(
                icon_button("diagram-close", "x", Size::Bar)
                    .tip("Close  esc")
                    .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.hide(cx))),
            );
        let percent = shown.as_ref().map(|(_, (at, _))| *at);
        let body = match shown {
            _ if source => div()
                .id("diagram-text")
                .occlude()
                .max_w_full()
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::card())
                .font_family(theme::code_font())
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(theme::code_text())
                .child(ask.source.trim_end().to_owned())
                .into_any_element(),
            Some(((w, h), (at, image))) => {
                let k = at as f32 / 100.;
                div()
                    .id("diagram-picture")
                    // Scrolled over it too, once larger than the window.
                    .block_mouse_except_scroll()
                    .flex_none()
                    .child(img(image).w(px(w * k)).h(px(h * k)))
                    .into_any_element()
            }
            None => div()
                .text_size(px(13.))
                .text_color(theme::muted())
                .child("Drawing the diagram…")
                .into_any_element(),
        };
        let sizes = percent.filter(|_| !source).map(|at| {
            div()
                .absolute()
                .bottom(px(20.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("diagram-sizes")
                        .occlude()
                        .p(px(3.))
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .rounded(px(8.))
                        .bg(theme::floating())
                        .border_1()
                        .border_color(theme::float_ring())
                        .shadow(theme::shadow(2))
                        .child(
                            icon_button("diagram-less", "minus", Size::Row)
                                .tip("Smaller  −")
                                .on_click(
                                    cx.listener(|s, _: &ClickEvent, _, cx| s.resize(false, cx)),
                                ),
                        )
                        .child(
                            div()
                                .w(px(48.))
                                .flex()
                                .justify_center()
                                .text_size(px(12.))
                                .text_color(theme::secondary())
                                .child(format!("{at} %")),
                        )
                        .child(
                            icon_button("diagram-more", "plus", Size::Row)
                                .tip("Larger  +")
                                .on_click(
                                    cx.listener(|s, _: &ClickEvent, _, cx| s.resize(true, cx)),
                                ),
                        )
                        .child(
                            button("diagram-fit", Kind::Outlined, Size::Row)
                                .ml(px(4.))
                                .child("Fit")
                                .tip("Fit the window  0")
                                .on_click(
                                    cx.listener(|s, _: &ClickEvent, _, cx| s.fit_diagram(cx)),
                                ),
                        ),
                )
        });
        Some(
            div()
                .id("diagram-whole")
                .absolute()
                .size_full()
                .flex()
                .flex_col()
                .bg(scrim())
                .on_mouse_down(MouseButton::Left, cx.listener(|s, _, _, cx| s.hide(cx)))
                .capture_pinch(cx.listener(|s, e, _, cx| s.pinched(e, cx)))
                .child(head)
                .child(
                    div()
                        .id("diagram-room")
                        .flex_1()
                        .min_h_0()
                        .overflow_scroll()
                        .track_scroll(&self.scroll)
                        .child(
                            // As large as the diagram, and never less than the room: small, it is in the middle;
                            // large, scrolled from its corner.
                            div()
                                .min_w_full()
                                .min_h_full()
                                .w(gpui::Length::Auto)
                                .pt(px(PAD))
                                .px(px(PAD))
                                .pb(px(FOOT))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(body),
                        ),
                )
                .children(sizes)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagram_fits_its_room_and_a_small_one_is_not_blown_up() {
        assert_eq!(fit((800., 200.), (1200., 700.)), 150);
        assert_eq!(fit((100., 100.), (1200., 700.)), 150);
        assert_eq!(fit((4000., 100.), (1000., 700.)), 25);
    }

    #[test]
    fn the_sizes_step_from_any_size_and_stop_at_the_ends() {
        assert_eq!((step(137, true), step(137, false)), (150, 125));
        assert_eq!((step(400, true), step(25, false)), (400, 25));
    }
}
