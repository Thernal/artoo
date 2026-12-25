//! Design's components, one source each (#277), with their states (#278: round 94, approved 2026-12-10; Design's
//! `system/linear/ui.css` and `states.html`). A page places a component and never draws one of its own: a button, a
//! checkbox or a radio, a switch, a keycap, a label's tag, a colour's dot, a count, a tab, a segmented switch, a select.
//!
//! The states: under the pointer a quiet or outlined control lifts one step of the overlay scale from its resting fill,
//! and one more pressed; a filled one lightens (`STATE_FILL_HOVER`) and darkens pressed (`STATE_FILL_PRESS`). What is
//! chosen keeps its own fill. A switch shows its result at once, with no pressed look. Off is `STATE_OFF_OPACITY`, and
//! the pointer passes it: an off control is drawn by `*_off`, with no hover and no press.

use crate::{focus, icons, theme, tokens, words};
use gpui::prelude::FluentBuilder;
use gpui::{
    Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, px,
};

/// A button's kind (Design's `.btn.pri`, `.out`, `.gh`, `.go`, `.agentb`, `.bad`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one thing a place is for: the accent's fill.
    Primary,
    /// The rest of a bar's: an edge on the faintest fill.
    Outlined,
    /// A glyph or words alone, filled only under the pointer.
    Quiet,
    /// What lets a change in (Merge): the success fill.
    Go,
    /// What hands work to an agent: the agent's fill.
    Agent,
    /// What cannot be undone (Delete, Remove): the danger's fill.
    Destroys,
}

impl Kind {
    /// A filled kind's fill.
    pub fn fill(self) -> Option<Rgba> {
        match self {
            Kind::Primary => Some(theme::accent()),
            Kind::Go => Some(theme::go_fill()),
            Kind::Agent => Some(theme::agent_fill()),
            Kind::Destroys => Some(theme::danger_fill()),
            Kind::Outlined | Kind::Quiet => None,
        }
    }

    /// Its ink: the words, a glyph, a keycap's.
    pub fn ink(self) -> Rgba {
        match self {
            _ if self.fill().is_some() => theme::on_accent(),
            Kind::Outlined => theme::body(),
            _ => theme::muted(),
        }
    }
}

/// A control's height (`tokens`): a bar's 28, a row's own 24, a glyph inside a row 22.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Bar,
    Row,
    Inner,
}

impl Size {
    pub fn height(self) -> f32 {
        match self {
            Size::Bar => tokens::CONTROL_HEIGHT,
            Size::Row => tokens::CONTROL_HEIGHT_SM,
            Size::Inner => tokens::CONTROL_HEIGHT_XS,
        }
    }
}

/// `color` at `factor` of its brightness, as CSS's `filter: brightness()` draws it: its alpha kept.
pub fn brightness(color: Rgba, factor: f32) -> Rgba {
    Rgba {
        r: (color.r * factor).clamp(0., 1.),
        g: (color.g * factor).clamp(0., 1.),
        b: (color.b * factor).clamp(0., 1.),
        a: color.a,
    }
}

/// A filled button's light along its top and its drop (`.btn.pri`'s shadow).
fn filled_shadow() -> Vec<gpui::BoxShadow> {
    vec![
        gpui::BoxShadow {
            color: theme::overlay(15).into(),
            offset: gpui::point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
        gpui::BoxShadow {
            color: gpui::hsla(0., 0., 0., 0.3),
            offset: gpui::point(px(0.), px(1.)),
            blur_radius: px(1.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// A button's look at rest: its height, its sides, its corner, its type, its kind's fill and ink.
fn look(kind: Kind, size: Size) -> Div {
    let frame = div()
        .flex_none()
        .h(px(size.height()))
        .px(px(if size == Size::Bar {
            tokens::SPACE_10
        } else {
            tokens::SPACE_8
        }))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_6))
        .rounded(px(tokens::RADIUS_SM))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(kind.ink());
    match kind.fill() {
        Some(fill) => frame.bg(fill).shadow(filled_shadow()),
        None if kind == Kind::Outlined => frame
            .border_1()
            .border_color(theme::border())
            .bg(theme::overlay(3))
            .shadow(theme::shadow(1)),
        None => frame,
    }
}

/// The look under the pointer (a quiet one a step, an outlined one two; a filled one lighter).
fn hovered(kind: Kind, frame: Div) -> Div {
    match kind.fill() {
        Some(fill) => frame.hover(move |s| s.bg(brightness(fill, tokens::STATE_FILL_HOVER))),
        None if kind == Kind::Outlined => {
            frame.hover(|s| s.bg(theme::overlay(6)).text_color(theme::text()))
        }
        None => frame.hover(|s| s.bg(theme::overlay(5)).text_color(theme::text())),
    }
}

/// The look pressed (a quiet or outlined one `overlay-08`; a filled one darker).
fn pressed(kind: Kind, frame: Stateful<Div>) -> Stateful<Div> {
    match kind.fill() {
        Some(fill) => frame.active(move |s| s.bg(brightness(fill, tokens::STATE_FILL_PRESS))),
        None => frame.active(|s| s.bg(theme::overlay(8))),
    }
}

/// A filled button in a colour of its own (a source's, a tone's): a filled one's look and states on `fill`.
pub fn button_fill(id: impl Into<ElementId>, fill: Rgba, size: Size) -> Stateful<Div> {
    focus::stop(
        look(Kind::Primary, size)
            .bg(fill)
            .hover(move |s| s.bg(brightness(fill, tokens::STATE_FILL_HOVER)))
            .cursor_pointer()
            .id(id)
            .active(move |s| s.bg(brightness(fill, tokens::STATE_FILL_PRESS))),
    )
}

/// A button's frame, of its kind and height, with its states: the caller adds its glyph and words (`button_with`) and
/// what a click does. ⇥ reaches it while macOS's Keyboard navigation is on (`focus::stop`).
pub fn button(id: impl Into<ElementId>, kind: Kind, size: Size) -> Stateful<Div> {
    focus::stop(pressed(
        kind,
        hovered(kind, look(kind, size)).cursor_pointer().id(id),
    ))
}

/// A button with no id: under the pointer only, never pressed (a part of a row that the row's click takes).
pub fn button_plain(kind: Kind, size: Size) -> Div {
    hovered(kind, look(kind, size)).cursor_pointer()
}

/// A button that cannot be used now: its look at 45 %, no hover, no press, the pointer passing it.
pub fn button_off(id: impl Into<ElementId>, kind: Kind, size: Size) -> Stateful<Div> {
    look(kind, size).opacity(tokens::STATE_OFF_OPACITY).id(id)
}

/// A glyph in a button's ink, at the icon size.
pub fn glyph(name: &'static str, kind: Kind) -> gpui::Svg {
    icons::icon(name)
        .flex_none()
        .size(px(tokens::ICON_SIZE))
        .text_color(kind.ink())
}

/// A button with its glyph before its words (either may be left out).
pub fn button_with(
    id: impl Into<ElementId>,
    kind: Kind,
    size: Size,
    icon: Option<&'static str>,
    label: &str,
) -> Stateful<Div> {
    button(id, kind, size)
        .children(icon.map(|g| glyph(g, kind)))
        .when(!label.is_empty(), |b| {
            b.child(words::say(label).into_owned())
        })
}

/// What takes a thing away, beside its other buttons: the bin in the danger's ink, no words (Design round 95).
pub fn bin_button(id: impl Into<ElementId>, size: Size) -> Stateful<Div> {
    button(id, Kind::Quiet, size)
        .w(px(size.height()))
        .px(px(0.))
        .child(
            icons::icon("trash")
                .flex_none()
                .size(px(16.))
                .text_color(theme::danger_text()),
        )
}

/// A square button with one glyph, quiet: a bar's (28), a row's (24) or inside a row (22).
pub fn icon_button(id: impl Into<ElementId>, icon: &'static str, size: Size) -> Stateful<Div> {
    button(id, Kind::Quiet, size)
        .w(px(size.height()))
        .px(px(0.))
        // A glyph alone is 16; beside words, 14 (Design's `.btn.ico`).
        .child(glyph(icon, Kind::Quiet).size(px(16.)))
}

/// A split button's ▾, its left corners square: set beside a button whose right corners are (`rounded_r` 0).
pub fn split_end(id: impl Into<ElementId>, kind: Kind, size: Size) -> Stateful<Div> {
    button(id, kind, size)
        .w(px(26.))
        .px(px(0.))
        .rounded_l(px(0.))
        .child(
            icons::icon("chevron")
                .size(px(tokens::ICON_SIZE))
                .text_color(kind.ink()),
        )
}

/// The ▾ that ends a split button of a fill of its own (`button_fill`), a hairline after it: 24, its chevron 12.
pub fn fill_end(id: impl Into<ElementId>, fill: Rgba, size: Size) -> Stateful<Div> {
    button_fill(id, fill, size)
        .w(px(24.))
        .px(px(0.))
        .rounded_l(px(0.))
        .child(
            icons::icon("chevron")
                .size(px(12.))
                .text_color(theme::on_accent()),
        )
}

/// A checkbox: 14, a 1 px edge, the accent and a tick when on; empty, its edge brightens on the faintest fill under
/// the pointer.
pub fn checkbox(on: bool) -> Div {
    let frame = div()
        .flex_none()
        .size(px(14.))
        .rounded(px(tokens::RADIUS_XS))
        .flex()
        .items_center()
        .justify_center();
    if on {
        frame.bg(theme::accent()).child(
            icons::icon("check")
                .size(px(10.))
                .text_color(theme::on_accent()),
        )
    } else {
        frame
            .border_1()
            .border_color(theme::overlay(25))
            .hover(|s| s.border_color(theme::overlay(40)).bg(theme::overlay(4)))
    }
}

/// A radio: 14, a 1 px edge; on, a 4 px ring of the accent.
pub fn radio(on: bool) -> Div {
    let frame = div().flex_none().size(px(14.)).rounded_full();
    if on {
        frame.border_4().border_color(theme::accent())
    } else {
        frame
            .border_1()
            .border_color(theme::overlay(25))
            .hover(|s| s.border_color(theme::overlay(40)).bg(theme::overlay(4)))
    }
}

/// An on/off switch's look, 28 by 16: the accent when on.
fn switch_look(on: bool) -> Div {
    div()
        .flex_none()
        .w(px(28.))
        .h(px(16.))
        .px(px(2.))
        .rounded_full()
        .flex()
        .items_center()
        .when(on, |s| s.justify_end())
        .bg(switch_ground(on))
        .child(div().size(px(12.)).rounded_full().bg(if on {
            theme::on_accent()
        } else {
            theme::text()
        }))
}

fn switch_ground(on: bool) -> Rgba {
    if on {
        theme::accent()
    } else {
        theme::overlay(12)
    }
}

/// An on/off switch: it lightens under the pointer and has no pressed look.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let ground = switch_ground(on);
    focus::stop(
        switch_look(on)
            .cursor_pointer()
            .hover(move |s| s.bg(brightness(ground, tokens::STATE_SWITCH_HOVER)))
            .id(id),
    )
}

/// `switch` that cannot be turned now: at 45 %, the pointer passing it.
pub fn switch_off(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    switch_look(on).opacity(tokens::STATE_OFF_OPACITY).id(id)
}

/// Where a keycap stands: on its own (`Plain`), in a button, or in a filled button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Plain,
    InButton,
    InFilled,
}

/// A keycap (Design's `h.kbd`): caption type on a 16 px line, 4 px each side, the xs corner, a faint fill. In a button
/// it takes the button's ink on a step more; in a filled button the ink on the accent.
pub fn keycap(key: impl Into<SharedString>, on: Cap) -> Div {
    let (fill, ink) = match on {
        Cap::Plain => (theme::overlay(6), theme::secondary()),
        Cap::InButton => (theme::overlay(10), theme::body()),
        Cap::InFilled => (theme::overlay(15), theme::on_accent()),
    };
    div()
        .flex_none()
        .h(px(tokens::LINE_HEIGHT_SMALL))
        .px(px(tokens::SPACE_4))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(tokens::RADIUS_XS))
        .bg(fill)
        .text_size(px(tokens::FONT_SIZE_CAPTION))
        .line_height(px(tokens::LINE_HEIGHT_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(key.into())
}

/// A keycap where the keys are what is said (Settings → Keyboard, a clash, a recording, a hint): the 18 px line, at
/// least 20 wide.
pub fn keycap_large(key: impl Into<SharedString>) -> Div {
    keycap(key, Cap::Plain)
        .h(px(18.))
        .line_height(px(18.))
        .min_w(px(20.))
        .px(px(5.))
}

/// A label (Design's tag): a dot in the hue of its name, the name in body text, a hairline round it; 20 high.
pub fn tag(name: impl Into<SharedString>) -> Div {
    let name: SharedString = name.into();
    let (hue, _) = theme::identity(&name);
    div()
        .flex_none()
        .min_w_0()
        .h(px(20.))
        .px(px(tokens::SPACE_8))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_6))
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(theme::float_ring())
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::body())
        .whitespace_nowrap()
        .child(div().flex_none().size(px(7.)).rounded_full().bg(hue))
        .child(name)
}

/// A colour's dot alone: 8, the hue of `name`.
pub fn dot(name: &str) -> Div {
    dot_in(theme::identity(name).0)
}

/// A colour's dot alone, 8, in `color`: a state's, a call's, a status's (Design's `h.dot`, merged from the 7, 8 and 9 px
/// dots).
pub fn dot_in(color: impl Into<gpui::Hsla>) -> Div {
    div()
        .flex_none()
        .size(px(8.))
        .rounded_full()
        .bg(color.into())
}

/// A count: caption type, medium, its figures even, on a round faint fill at least 18 wide.
pub fn count(n: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::overlay(6))
        .text_size(px(tokens::FONT_SIZE_CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::muted())
        .child(n.into())
}

/// A page's tabs, side by side (Design's `.tabs`): no frame of their own.
pub fn tabs() -> Div {
    div().flex_none().flex().items_center().gap(px(4.))
}

/// A tab's words with how many it holds, the count quieter than the name (Design's `.tab .cnt`).
pub fn tab_words(name: impl Into<SharedString>, count: Option<usize>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(name.into())
        .children(count.map(|n| div().text_color(theme::muted()).child(n.to_string())))
}

/// A view's tab: 24, small type; chosen, a fill and an edge; else its words brighten on the faintest fill under the
/// pointer. A tab shows its result at once: no pressed look.
pub fn tab(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let frame = focus::stop(div().id(id))
        .flex_none()
        .h(px(tokens::CONTROL_HEIGHT_SM))
        .px(px(tokens::SPACE_8))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer();
    if on {
        frame
            .bg(theme::overlay(6))
            .border_color(theme::border())
            .text_color(theme::text())
    } else {
        frame
            .border_color(gpui::transparent_black())
            .text_color(theme::muted())
            .hover(|s| s.bg(theme::overlay(3)).text_color(theme::text()))
    }
}

/// A segmented switch's frame: an edge on the faintest fill, 1 px inside; its segments are `segment`.
pub fn segments() -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .p(px(1.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(theme::border())
        .bg(theme::overlay(2))
}

/// A segment's look, its height the caller's: the chosen one filled; another's words brighten on a fill under the
/// pointer. A switch shows its result at once: no pressed look.
pub fn segment_look(on: bool) -> Div {
    let frame = segment_frame().cursor_pointer();
    if on {
        frame.bg(theme::overlay(8)).text_color(theme::text())
    } else {
        frame
            .text_color(theme::muted())
            .hover(|s| s.bg(theme::overlay(4)).text_color(theme::text()))
    }
}

/// A segment whose place is kept while there is nothing it would show: quiet, the pointer passing it, the reason its
/// tooltip, which the caller sets.
pub fn segment_off(id: impl Into<ElementId>, words: &'static str) -> Stateful<Div> {
    segment_frame()
        .h(px(tokens::CONTROL_HEIGHT_SM))
        .text_color(theme::muted())
        .child(words)
        .id(id)
}

fn segment_frame() -> Div {
    div()
        .flex_none()
        .px(px(tokens::SPACE_8))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_4))
        .rounded(px(tokens::RADIUS_XS))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
}

/// One segment of `segments`, 24 high: in its 1 px frame the switch is a bar's 28.
pub fn segment(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    focus::stop(segment_look(on).h(px(tokens::CONTROL_HEIGHT_SM)).id(id))
}

/// A segment that is a glyph alone (round 76 B, DESIGN-RULES 2.2): the app's own words of a view switch (Split,
/// Unified, Rendered, Source, Tree, List) drawn as their glyph, 30 wide, the words its tooltip, which the caller sets.
pub fn segment_glyph(id: impl Into<ElementId>, icon: &'static str, on: bool) -> Stateful<Div> {
    segment(id, on)
        .w(px(30.))
        .px(px(0.))
        .child(icons::icon(icon).size(px(16.)).text_color(if on {
            theme::text()
        } else {
            theme::muted()
        }))
}

/// Rendered · Source as Design draws them (round 89 C4): an eye and a code glyph in one switch, the one shown lit, each
/// named in its tooltip; `pick(&rendered)` on a click (a listener fits).
pub fn rendered_source(
    id: &'static str,
    rendered: bool,
    pick: impl Fn(&bool, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    use crate::hover::Hover;
    let pick = std::rc::Rc::new(pick);
    let (to_rendered, to_source) = (pick.clone(), pick);
    segments()
        .child(
            segment_glyph((id, 0usize), "eye", rendered)
                .tip_two("Rendered", "M shows its source")
                .on_click(move |_, window, cx| to_rendered(&true, window, cx)),
        )
        .child(
            segment_glyph((id, 1usize), "code", !rendered)
                .tip_two("Source", "M shows it rendered")
                .on_click(move |_, window, cx| to_source(&false, window, cx)),
        )
}

/// A select: its value and a chevron, an edge on a faint fill, 28; under the pointer a step brighter.
pub fn select(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Stateful<Div> {
    focus::stop(div().id(id))
        .flex_none()
        .h(px(tokens::CONTROL_HEIGHT))
        .pl(px(tokens::SPACE_10))
        .pr(px(tokens::SPACE_8))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_8))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(theme::border())
        .bg(theme::overlay(3))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::text())
        .cursor_pointer()
        .hover(|s| s.bg(theme::overlay(6)))
        .child(crate::hover::cut("select-value", value).flex_1().min_w_0())
        .child(
            icons::icon("chevron")
                .flex_none()
                .size(px(tokens::ICON_SIZE_SM))
                .text_color(theme::muted()),
        )
}

/// A row focused from the keyboard (a list is one stop, the arrows inside): the hover's fill and the focus ring inside
/// its edge, so it does not reach the rows beside it.
pub fn focused_row<E: Styled>(row: E) -> E {
    focus_ring(row.bg(theme::hover()))
}

/// The focus ring inside a row's edge, 1 px, its fill its own: a chosen row the keys are on keeps the chosen fill
/// (`focus::ringed` says when).
pub fn focus_ring<E: Styled>(row: E) -> E {
    row.shadow(vec![gpui::BoxShadow {
        color: theme::focus().into(),
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: true,
    }])
}

/// A field's frame, `height` high (a bar's 28, a form's 32): an edge on the faintest fill, its search glyph or its
/// words the caller's. Under the pointer its edge is a step brighter (`overlay-18`); while it has the keyboard, the
/// accent's edge and a soft ring of the accent round it (`.inp.focus`).
pub fn field_frame(id: impl Into<ElementId>, focused: bool, height: f32) -> Stateful<Div> {
    let frame = div()
        .id(id)
        .flex_none()
        .h(px(height))
        .px(px(tokens::SPACE_10))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_8))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .bg(theme::overlay(2))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .cursor_text();
    if focused {
        // A ring of its own round the frame, not a shadow: a shadow is drawn under the fill too, and tinted the field.
        frame.relative().border_color(theme::accent_mark()).child(
            div()
                .absolute()
                .inset(px(-4.))
                .rounded(px(tokens::RADIUS_SM + 3.))
                .border(px(3.))
                .border_color(theme::tint(theme::T::Accent, 24)),
        )
    } else {
        frame
            .border_color(theme::border())
            .hover(|s| s.border_color(theme::overlay(18)))
    }
}

/// Anything drawn as off: at 45 %.
pub fn off<E: Styled>(el: E) -> E {
    el.opacity(tokens::STATE_OFF_OPACITY)
}

/// A list's row as an item (Design's `.lrow`, the approved Linear list, rounds 66 and 72 A1): a hairline round it, the
/// md corner, the card's fill, padded 9 12 9 14; the picked one on overlay 06 with the control's edge, another a step
/// lighter under the pointer (rows: 04). Its rows stand 6 apart (`LIST_ITEM_GAP`), 10 in from the list's sides.
pub fn list_item(row: Stateful<Div>, picked: bool) -> Stateful<Div> {
    let row = row
        .pl(px(14.))
        .pr(px(12.))
        .py(px(9.))
        .rounded(px(tokens::RADIUS_MD))
        .border_1();
    if picked {
        row.bg(theme::overlay(6)).border_color(theme::border())
    } else {
        row.bg(theme::card())
            .border_color(theme::island_border())
            .hover(|s| s.bg(theme::overlay(4)))
    }
}

/// One of several items picked: in the accent, its edge too (Design round 95).
pub fn many_picked(row: Stateful<Div>) -> Stateful<Div> {
    row.bg(theme::tint(theme::T::Accent, 16))
        .border_color(theme::tint(theme::T::Accent, 60))
}

/// The room between a list's items (`list_item`).
pub const LIST_ITEM_GAP: f32 = 6.;

/// A list's sides: its items 10 in.
pub const LIST_SIDE: f32 = 10.;

/// A list's group head (Design's `.lgh` in the approved list): 34 high, no fill — its chevron while it folds (`shut`:
/// down open, right shut), its name as `group_head` says it, its count faint after it.
pub fn fold_head(name: impl Into<SharedString>, count: Option<String>, shut: Option<bool>) -> Div {
    let name: SharedString = name.into();
    let id = SharedString::from(format!("fold-head-{name}"));
    div()
        .h(px(34.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_8))
        .children(shut.map(|shut| {
            icons::icon(if shut { "chevron-right" } else { "chevron" })
                .flex_none()
                .size(px(12.))
                .text_color(theme::faint())
        }))
        // Cut, a long name is whole in its tooltip.
        .child(
            crate::hover::cut(id, name)
                .min_w_0()
                .text_size(px(tokens::FONT_SIZE_BODY))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::body()),
        )
        .children(count.map(|n| {
            div()
                .flex_none()
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::faint())
                .child(n)
        }))
}

/// A group's head in a list (Design's `.lgh`, round 69): what the rows under it share, said once, in sentence case,
/// body type at medium weight. Its fold, count and tools are the caller's children.
pub fn group_head(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_8))
        .text_size(px(tokens::FONT_SIZE_BODY))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::body())
        .child(text.into())
}

/// A fact as a labelled row (Design's `h.fact`, round 69 A1): its name in the third text, `key` wide, its value in
/// body text after it, at least 32 high, body type. A notice's facts (`.ip-facts`) are 38 with a rule under each and
/// a 130 key: the caller adds the rule and the height.
pub fn fact(label: impl Into<SharedString>, key: f32, value: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .min_h(px(32.))
        .text_size(px(tokens::FONT_SIZE_BODY))
        .child(
            div()
                .w(px(key))
                .flex_none()
                .text_color(theme::quiet())
                .child(label.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_6))
                .text_color(theme::body())
                .child(value),
        )
}

/// A fact's key, as Design draws it in a preview: 120.
pub const FACT_KEY: f32 = 120.;

/// A section's quiet name (Design's `.sh`): a pane's, a page's part, Recent, Pinned; small type in the secondary
/// text, sentence case.
pub fn section_head(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::secondary())
        .child(text.into())
}

/// A tooltip's box (round 67, 85): one line in small type on the floating surface, its hairline and depth 4.
pub fn tooltip_box() -> Div {
    div()
        .px(px(8.))
        .py(px(5.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow(theme::shadow(4))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .line_height(px(tokens::LINE_HEIGHT_SMALL))
        .text_color(theme::muted())
}

/// Done in a pane's head: its tick with the word, the tick alone (`tight`) where the head has no room for it (Design
/// round 95, the Inbox beside a tool window).
pub fn done_button(id: &'static str, tight: bool) -> Stateful<Div> {
    match tight {
        true => button(id, Kind::Outlined, Size::Row)
            .w(px(Size::Row.height()))
            .px(px(0.))
            .child(
                crate::icons::icon("check")
                    .size(px(14.))
                    .text_color(theme::text()),
            ),
        false => button_with(id, Kind::Outlined, Size::Row, Some("check"), "Done"),
    }
}

/// A field's mistake, right under its field (Design round 95, `.st-ferr`).
pub fn mistake(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::danger_text())
        .child(
            crate::icons::icon("triangle-alert")
                .flex_none()
                .size(px(12.))
                .text_color(theme::danger_text()),
        )
        .child(div().min_w_0().child(text.into()))
}

/// News that needs nothing (a version that arrived, new commits): a quiet band, `icon` and `text` at its start, the
/// caller's buttons after them; amber stays for what failed or waits (Design round 95, `.st-notice`).
pub fn news_band(icon: &'static str, text: String) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(tokens::RADIUS_MD))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::hover())
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::secondary())
        .child(
            crate::icons::icon(icon)
                .flex_none()
                .size(px(14.))
                .text_color(theme::muted()),
        )
        .child(div().flex_1().min_w_0().child(text))
}

/// A card that floats over the page (a toast, rounds 40, 63, 68): the lg corner on the floating surface, its hairline
/// and depth 5.
pub fn floating_card() -> Div {
    div()
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow(theme::shadow(5))
}

/// What a plain question or an alert lies on (Design round 95, E2): the whole window, dimmed, the pointer kept from what
/// is under it, its card in the middle. A press on it closes the dialog: the caller's. A dialog with more in it than a
/// sentence and its buttons (a form, a list, choices) is on `raised_ground`.
pub fn dialog_ground(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::scrim())
}

/// What every other dialog lies on (the owner, 2026-12-25): as `dialog_ground`, its card where ⌘K is, 96 from the top, so
/// its head stays in place whatever its height.
pub fn raised_ground(id: impl Into<ElementId>) -> Stateful<Div> {
    dialog_ground(id).items_start().pt(px(96.)).pb(px(24.))
}

/// The card of a dialog, on `dialog_ground` or `raised_ground`: the xl corner on the floating surface, 16 in, its parts in a column; never
/// taller than the window.
pub fn dialog_card(width: f32) -> Div {
    div()
        .occlude()
        .w(px(width))
        .max_h(gpui::relative(0.86))
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .rounded(px(tokens::RADIUS_XL))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow(theme::shadow(5))
        .text_size(px(13.))
        .text_color(theme::body())
}

/// A dialog's title.
pub fn dialog_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(tokens::FONT_SIZE_LEAD))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text())
        .child(text.into())
}

/// A fact as a pill (Design's `h.pill`): 28 high, 9 in, the small size at medium weight on a faint fill inside a
/// hairline, its glyph or dot first: a request's state, its pipeline, approvals, the files you viewed, its version.
pub fn pill(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(tokens::CONTROL_HEIGHT))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_6))
        .rounded(px(tokens::RADIUS_SM))
        .bg(theme::overlay(3))
        .border_1()
        .border_color(theme::float_ring())
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::body())
        .whitespace_nowrap()
}

/// A wavy line of progress, Material 3 Expressive's form for work whose end is known (Design round 69 A5: a running
/// pipeline's jobs): the part `done` (0 to 1) of `width` waves in `color`, the rest a flat track, a dot at its end.
pub fn wave(width: f32, done: f32, color: Rgba) -> impl IntoElement {
    let done = done.clamp(0., 1.);
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |x: f32, y: f32| {
                gpui::point(
                    bounds.origin.x + crate::px(x),
                    bounds.origin.y + crate::px(y),
                )
            };
            let (mid, end) = (6., width * done);
            let line = |from: f32, to: f32, wavy: bool| {
                let mut path = gpui::PathBuilder::stroke(crate::px(2.2));
                path.move_to(at(from, mid));
                let mut x = from;
                while x < to {
                    x = (x + 1.).min(to);
                    let y = if wavy {
                        mid + 2.4 * ((x - from) / 3.2).sin()
                    } else {
                        mid
                    };
                    path.line_to(at(x, y));
                }
                path.build().ok()
            };
            if end > 3.
                && let Some(path) = line(2., end, true)
            {
                window.paint_path(path, color);
            }
            if width - 6. > end + 5.
                && let Some(path) = line(end + 5., width - 6., false)
            {
                window.paint_path(path, theme::overlay(14));
            }
            window.paint_quad(
                gpui::fill(
                    gpui::Bounds::new(
                        at(width - 4., mid - 2.),
                        gpui::size(crate::px(4.), crate::px(4.)),
                    ),
                    color,
                )
                .corner_radii(crate::px(2.)),
            );
        },
    )
    .flex_none()
    .w(crate::px(width))
    .h(crate::px(12.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_scales_the_colour_and_keeps_its_alpha() {
        let c = Rgba {
            r: 0.5,
            g: 0.2,
            b: 0.95,
            a: 0.4,
        };
        let up = brightness(c, tokens::STATE_FILL_HOVER);
        assert!((up.r - 0.55).abs() < 1e-6 && (up.g - 0.22).abs() < 1e-6);
        assert_eq!((up.b, up.a), (1., 0.4));
        let down = brightness(c, tokens::STATE_FILL_PRESS);
        assert!(down.r < c.r && down.a == c.a);
    }

    #[test]
    fn a_filled_kind_draws_on_its_fill_in_the_accents_ink() {
        for kind in [Kind::Primary, Kind::Go, Kind::Agent, Kind::Destroys] {
            assert!(kind.fill().is_some());
            assert_eq!(kind.ink(), theme::on_accent());
        }
        assert!(Kind::Outlined.fill().is_none() && Kind::Quiet.fill().is_none());
        assert_eq!(
            [Size::Bar, Size::Row, Size::Inner].map(Size::height),
            [28., 24., 22.]
        );
    }
}
