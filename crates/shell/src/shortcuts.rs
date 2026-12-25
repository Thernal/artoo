//! The keyboard card: every key of the app in one place, grouped by what one is doing (the app gives the groups).
//! `?` opens it; esc or a click closes it. Designed in round 2 of the review (`../Design/review/round-2.html`, A29).

use artoo_shell_api::Hook;
use artoo_shell_api::shortcuts::{Group, Keys, OnPreset, ShortcutsRenderer};
use artoo_ui_kit::components::{
    Kind, Size, button_with, dialog_card, dialog_title, icon_button, keycap_large, raised_ground,
};
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{ROW_RADIUS, keys, px, theme, words};
use gpui::{AnyElement, ClickEvent, MouseButton, div, prelude::*};

/// The renderer, installed by `install`.
pub(crate) struct Renderer;

impl ShortcutsRenderer for Renderer {
    fn card(
        &self,
        groups: &'static [Group],
        keys: Keys,
        close: Hook,
        change: Hook,
        pick: OnPreset,
    ) -> AnyElement {
        self::card(groups, keys, close, change, pick).into_any_element()
    }
}

/// The card over the window: `close` closes it (a click beside it, its ✕), `change` opens Settings → Keyboard, `pick`
/// picks a preset.
fn card(
    groups: &'static [Group],
    keys: Keys,
    close: Hook,
    change: Hook,
    pick: OnPreset,
) -> impl IntoElement + use<> {
    let groups = groups.iter().map(|(title, rows)| {
        div()
            .w(px(344.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(artoo_ui_kit::components::section_head(*title))
            .children(rows.iter().map(|(keys, what)| {
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .w(px(132.))
                            .flex_none()
                            .flex()
                            .flex_wrap()
                            .gap(px(3.))
                            .children(caps_of(keys)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(theme::muted())
                            .child(words::say(what).into_owned()),
                    )
            }))
    });
    let shut = close.clone();
    raised_ground("shortcuts-backdrop")
        .on_mouse_down(MouseButton::Left, move |_, _, cx| shut(cx))
        .child(
            dialog_card(760.)
                .max_h(gpui::relative(1.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(dialog_title("Keyboard"))
                        .child(div().flex_1())
                        .child(
                            button_with(
                                "shortcuts-change",
                                Kind::Outlined,
                                Size::Row,
                                None,
                                "Change keys",
                            )
                            .on_click(move |_: &ClickEvent, _, cx| change(cx)),
                        )
                        .child(
                            icon_button("shortcuts-close", "x", Size::Row)
                                .tip("Close  esc")
                                .on_click(move |_: &ClickEvent, _, cx| close(cx)),
                        ),
                )
                .child(presets(keys.presets, pick))
                .children(changed_keys(keys.changes))
                .child(
                    div()
                        .id("shortcut-groups")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(24.))
                        .gap_y(px(16.))
                        .children(groups),
                ),
        )
}

/// The keys of a row as caps (Design round 95, S3): one cap a shortcut; where they hold ("in the box") is left to the
/// words.
fn caps_of(keys: &str) -> Vec<gpui::Div> {
    let held = keys
        .trim_end_matches(" in the box")
        .trim_end_matches(" in it");
    held.split_whitespace()
        .map(|key| match key.ends_with("click") {
            true => keycap_large(keys::text(key).into_owned()),
            false => keys::cap_one(key),
        })
        .collect()
}

/// Which keys yours start from — Artoo's, Android Studio's or VS Code's (#54): chosen here when the card greets the
/// first launch, as Settings → Keyboard does later.
fn presets(presets: Vec<(&'static str, bool)>, pick: OnPreset) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child("Your keys start from")
        .child(
            artoo_ui_kit::controls::group().children(presets.into_iter().enumerate().map(
                |(i, (label, on))| {
                    let pick = pick.clone();
                    artoo_ui_kit::controls::chip(("card-preset", i), label, on)
                        .on_click(move |_: &ClickEvent, _, cx| pick(i, cx))
                },
            )),
        )
}

/// The keys changed in Settings → Keyboard, above the shipped ones the card lists.
fn changed_keys(changes: Vec<(String, Vec<String>)>) -> Option<impl IntoElement + use<>> {
    (!changes.is_empty()).then(|| {
        div()
            .px_3()
            .py_2()
            .rounded(px(ROW_RADIUS))
            .bg(theme::hover())
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(format!(
                "Changed by you: {} — the list below shows the shipped keys.",
                changes
                    .iter()
                    .map(|(label, keys)| {
                        if keys.is_empty() {
                            format!("{label} (no key)")
                        } else {
                            format!("{label} {}", keys::text(&keys.join(" ")))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            ))
    })
}
