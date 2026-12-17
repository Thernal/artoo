//! The window with no repository open drawn (#54): the ways in — open one (⌘O), the parts' ways (connect GitLab or
//! GitHub, clone one), drop a folder —, a way's card in their place, and the repositories opened lately under them.
//! Opening a folder is the tab's; a way and its card's fields are its owner's, the card's frame drawn here.

use artoo_shell_api::Frame;
use artoo_shell_api::welcome::{Card, Page, Tone, WelcomeHost, WelcomeRenderer};
use artoo_ui_kit::controls::bar_button;
use artoo_ui_kit::{
    GAP, ISLAND_RADIUS, ROW_RADIUS, hover, icons, keys, monogram, px, theme, tokens,
};
use gpui::{AnyElement, ClickEvent, Div, FontWeight, div, prelude::*};
use std::rc::Rc;

/// The renderer, installed by `install`.
pub(crate) struct Renderer;

impl WelcomeRenderer for Renderer {
    fn page(&self, page: Page, host: Rc<dyn WelcomeHost>, frame: Rc<dyn Frame>) -> AnyElement {
        self::page(page, host, frame)
    }
}

/// The page as Design draws it (round 73 B1): Artoo's mark beside its name and what it is; Start, the ways in, and
/// Recent, the repositories opened lately, two columns; the drop target under them. A way's card stands in the
/// columns' place.
fn page(page: Page, host: Rc<dyn WelcomeHost>, frame: Rc<dyn Frame>) -> AnyElement {
    let open = host.clone();
    let caption = |text: &'static str| {
        div()
            .h(px(20.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::faint())
            .child(text)
    };
    let two = page.card.is_none() && !page.recent.is_empty();
    let body = match page.card {
        Some(card) => self::card(card, &frame),
        None => {
            let start = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(caption("Start"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            choice(
                                "welcome-open",
                                "folder",
                                "Open a repository",
                                "A folder with a .git inside",
                            )
                            .child(keys::caps("⌘O", keys::On::Plain))
                            .on_click(move |_: &ClickEvent, window, cx| open.open(window, cx)),
                        )
                        .children(page.ways.into_iter().map(|way| {
                            let go = way.go.clone();
                            choice(way.id, way.icon, way.title, way.text)
                                .on_click(move |_: &ClickEvent, window, cx| go(window, cx))
                        })),
                );
            let recent = two.then(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(caption("Recent"))
                    .child(div().flex().flex_col().gap(px(4.)).children(
                        page.recent.into_iter().enumerate().map(|(ix, (path, at))| {
                            let go = host.clone();
                            let name = (path.file_name()).map_or_else(
                                || path.display().to_string(),
                                |n| n.to_string_lossy().into_owned(),
                            );
                            let mark = monogram::monogram(
                                &monogram::initials(&name),
                                monogram::hue(&name),
                                28.,
                            );
                            way_row(("recent", ix))
                                .child(mark)
                                .child(two_lines(
                                    ("recent-name", ix),
                                    name,
                                    artoo_ui_kit::format::home_relative(&path),
                                ))
                                // When it was last opened (Design: Today, Yesterday, Nov 28).
                                .children(at.map(|at| {
                                    div()
                                        .flex_none()
                                        .text_size(px(12.))
                                        .text_color(theme::faint())
                                        .child(day_word(at))
                                }))
                                .on_click(move |_, window, cx| go.recent(path.clone(), window, cx))
                        }),
                    ))
            });
            div()
                .flex()
                .flex_col()
                .gap(px(22.))
                .child(div().flex().gap(px(28.)).child(start).children(recent))
                .child(
                    div()
                        .h(px(64.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .rounded(px(tokens::RADIUS_MD))
                        .border_1()
                        .border_dashed()
                        .border_color(theme::overlay(14))
                        .text_size(px(12.5))
                        .text_color(theme::faint())
                        .child(
                            icons::icon("folder")
                                .size(px(14.))
                                .text_color(theme::faint()),
                        )
                        .child("Or drop a repository's folder here"),
                )
                .into_any_element()
        }
    };
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .m(px(GAP))
        .mt_0()
        .rounded(px(ISLAND_RADIUS))
        .bg(theme::editor())
        .child(
            div()
                .w(px(if two { 860. } else { 560. }))
                .flex()
                .flex_col()
                .gap(px(28.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(mark())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(22.))
                                        .line_height(px(24.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Artoo"),
                                )
                                .child(div().text_size(px(14.)).text_color(theme::muted()).child(
                                    "Work with your coding agents: see what they change, review it line by line, and \
                                     answer them where they work.",
                                )),
                        ),
                )
                .child(body),
        )
        .into_any_element()
}

/// Artoo's mark, 48 with its rounding, the accent's tile darkening downwards and the compare glyph on it.
fn mark() -> Div {
    use gpui::{linear_color_stop as stop, linear_gradient};
    let top = theme::accent();
    let bottom = gpui::Rgba {
        r: top.r * 0.72,
        g: top.g * 0.72,
        b: top.b * 0.8,
        a: 1.,
    };
    div()
        .flex_none()
        .size(px(48.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.))
        .bg(linear_gradient(180., stop(top, 0.), stop(bottom, 1.)))
        .child(
            icons::icon("git-compare")
                .size(px(24.))
                .text_color(theme::on_accent()),
        )
}

/// A row of the welcome's columns, 52 tall on a faint fill.
fn way_row(id: impl Into<gpui::ElementId>) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(52.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(tokens::RADIUS_MD))
        .bg(theme::overlay(2))
        .cursor_pointer()
        .hover(|s| s.bg(theme::overlay(5)))
}

/// A row's two lines: its name, then a word on it.
fn two_lines(id: impl Into<gpui::ElementId>, title: String, text: String) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(13.5))
                .line_height(px(20.))
                .font_weight(FontWeight::MEDIUM)
                .child(title),
        )
        .child(
            hover::cut(id, text)
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(theme::faint()),
        )
}

/// A way's card: its title and word, each field under its label (a link beside it), what it said, Back and its
/// button.
fn card(card: Card, frame: &Rc<dyn Frame>) -> AnyElement {
    let label = |text: &'static str| {
        div()
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(text)
    };
    let mut fields = div().flex().flex_col().gap(px(6.));
    for (ix, field) in card.fields.into_iter().enumerate() {
        fields = if field.label.is_empty() && field.link.is_none() {
            fields
        } else if ix == 0 && field.link.is_none() {
            fields.child(label(field.label))
        } else {
            fields.child(
                div()
                    .when(ix > 0, |d| d.pt(px(4.)))
                    .flex()
                    .items_center()
                    .child(div().flex_1().child(label(field.label)))
                    .children(field.link.map(|(id, words, press)| {
                        div()
                            .id(id)
                            .text_size(px(12.))
                            .text_color(theme::accent_text())
                            .cursor_pointer()
                            .child(words)
                            .on_click(move |_: &ClickEvent, window, cx| press(window, cx))
                    })),
            )
        };
        let el = div()
            .id(field.id)
            .h(px(32.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(ROW_RADIUS))
            .border_2()
            .border_color(if field.active {
                theme::focus()
            } else {
                theme::island_border()
            })
            .bg(theme::base())
            .cursor_text()
            .child(field.inside);
        fields = fields.child(artoo_shell_api::input_box(el, field.input, frame));
    }
    let (back, (go_id, go_label, go), foot) = (card.back, card.go, card.foot);
    div()
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .rounded(px(ISLAND_RADIUS))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::panel())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(card.title),
                )
                .children((!card.text.is_empty()).then(|| {
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(card.text)
                })),
        )
        .child(fields)
        .children(card.said.map(|(text, tone)| {
            let color = match tone {
                Tone::Muted => theme::muted(),
                Tone::Good => theme::added(),
                Tone::Bad => theme::removed(),
            };
            div().text_size(px(12.)).text_color(color).child(text)
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(foot)
                .child(div().flex_1())
                .child(
                    bar_button("welcome-back", "Back", "esc", false)
                        .on_click(move |_: &ClickEvent, window, cx| back(window, cx)),
                )
                .child(
                    bar_button(go_id, go_label, "↵", true)
                        .on_click(move |_: &ClickEvent, window, cx| go(window, cx)),
                ),
        )
        .into_any_element()
}

/// One of the welcome's ways in: its glyph on a tile, what it does and a word on it.
fn choice(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    text: &'static str,
) -> gpui::Stateful<Div> {
    way_row(id)
        .child(
            div()
                .flex_none()
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_MD))
                .bg(theme::overlay(5))
                .child(icons::icon(icon).size(px(15.)).text_color(theme::muted())),
        )
        .child(two_lines((id, 0usize), title.to_owned(), text.to_owned()))
}

/// The day of a time for a row that names days (Welcome's Recent, Design round 73): `Today`, `Yesterday`, then
/// `Nov 28` within the year and the year alone.
fn day_word(time: i64) -> String {
    day_word_at(artoo_ui_kit::format::now(), time)
}

fn day_word_at(now: i64, time: i64) -> String {
    use artoo_ui_kit::format::{date, local_offset, month_day};
    let day = |t: i64| (t + local_offset(t)).div_euclid(86400);
    match day(now) - day(time) {
        ..=0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        _ if now - time < 31_536_000 => month_day(&date(time)).unwrap_or_default(),
        _ => date(time)[..4].to_owned(),
    }
}

#[cfg(test)]
mod day_tests {
    use super::day_word_at;
    use artoo_ui_kit::format::local_offset;

    #[test]
    fn a_day_word_says_today_yesterday_then_the_date() {
        // Noon of day 20 000 (2024-10-04) in local time.
        let noon = 20_000 * 86400 + 43200;
        let now = noon - local_offset(noon);
        assert_eq!(day_word_at(now, now - 5 * 3600), "Today");
        assert_eq!(day_word_at(now, now - 86400), "Yesterday");
        assert_eq!(day_word_at(now, now - 9 * 86400), "Sep 25");
        assert_eq!(day_word_at(now, now - 400 * 86400), "2023");
    }
}
