//! The window with no repository open drawn (#54), as The Design's 224 has it: the app's own frame, the menu heading
//! Artoo with the repositories opened lately and Settings at its foot, the page an empty state — No repository open,
//! then Open and the parts' ways (clone one, connect GitLab or GitHub) as buttons. A way's card stands in the buttons'
//! place (219, 223); a folder dropped anywhere opens. Opening a folder is the tab's; a way and its card's fields are its
//! owner's, the card's frame drawn here.

use artoo_shell_api::Frame;
use artoo_shell_api::welcome::{Card, Foot, Page, Shown, Tone, WelcomeHost, WelcomeRenderer};
use artoo_ui_kit::components::{Kind, Size, button_with};
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{GAP, ISLAND_RADIUS, ROW_RADIUS, icons, monogram, px, theme, tokens};
use gpui::{AnyElement, ClickEvent, Div, FontWeight, div, prelude::*};
use std::rc::Rc;

/// The renderer, installed by `install`.
pub(crate) struct Renderer;

impl WelcomeRenderer for Renderer {
    fn page(&self, page: Page, host: Rc<dyn WelcomeHost>, frame: Rc<dyn Frame>) -> AnyElement {
        self::page(page, host, frame)
    }

    fn menu(&self, page: Page, host: Rc<dyn WelcomeHost>) -> AnyElement {
        side(page.head, page.menu, page.recent, page.feet, host).into_any_element()
    }
}

/// The menu beside the page, the page an empty state with the ways or the card one of them opened.
fn page(page: Page, host: Rc<dyn WelcomeHost>, frame: Rc<dyn Frame>) -> AnyElement {
    let Page {
        ways,
        card,
        recent,
        head,
        menu,
        feet,
    } = page;
    let open = host.clone();
    // Open, then each way, its title's first word (Clone, Connect); a card in their place while one is open.
    let acts = match card {
        Some((glyph, Shown::Card(card))) => self::card(glyph, card, &frame),
        Some((_, Shown::Own(own))) => own,
        None => div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                button_with(
                    "welcome-open",
                    Kind::Primary,
                    Size::Row,
                    Some("folder"),
                    "Open",
                )
                .tip("Open a repository: a folder with a .git inside")
                .on_click(move |_: &ClickEvent, window, cx| open.open(window, cx)),
            )
            .children(ways.into_iter().map(|way| {
                let go = way.go.clone();
                let word = way.title.split(' ').next().unwrap_or(way.title);
                button_with(way.id, Kind::Outlined, Size::Row, Some(way.icon), word)
                    .tip(way.title)
                    .on_click(move |_: &ClickEvent, window, cx| go(window, cx))
            }))
            .into_any_element(),
    };
    let empty = div()
        .flex()
        .flex_col()
        .items_center()
        // A little over the middle, as The Design sets it.
        .mt(px(-60.))
        .child(
            div()
                .size(px(52.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .border_1()
                .border_color(theme::overlay(10))
                .bg(theme::overlay(2))
                .child(
                    icons::icon("folders")
                        .size(px(24.))
                        .text_color(theme::faint()),
                ),
        )
        .child(
            div()
                .mt(px(18.))
                .mb(px(20.))
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted())
                .child("No repository open"),
        )
        .child(acts);
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(side(head, menu, recent, feet, host))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .m(px(GAP))
                .mt_0()
                .ml_0()
                .rounded(px(ISLAND_RADIUS))
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::editor())
                .child(empty),
        )
        .into_any_element()
}

/// The menu with no repository: Artoo heading it, Recent, and the foot's rows (Plugins, Settings), as the menu's own
/// rows.
fn side(
    head: Option<AnyElement>,
    menu: f32,
    recent: Vec<(std::path::PathBuf, Option<i64>)>,
    feet: Vec<Foot>,
    host: Rc<dyn WelcomeHost>,
) -> Div {
    let row = |id: gpui::ElementId| {
        div()
            .id(id)
            .h(px(28.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .rounded(px(ROW_RADIUS))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::body())
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
    };
    let rows = recent.into_iter().enumerate().map(|(ix, (path, at))| {
        let go = host.clone();
        let name = (path.file_name()).map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        // Where it is and when it was last opened, on a hover: the row has room for its name alone.
        let mut tip = artoo_ui_kit::format::home_relative(&path);
        if let Some(at) = at {
            tip = format!("{tip} · {}", day_word(at));
        }
        row(("recent", ix).into())
            .child(monogram::monogram(
                &monogram::initials(&name),
                monogram::hue(&name),
                20.,
            ))
            .child(artoo_ui_kit::hover::cut(("recent-name", ix), name).flex_1())
            .tip(tip)
            .on_click(move |_, window, cx| go.recent(path.clone(), window, cx))
    });
    div()
        .flex_none()
        .w(px(menu))
        .h_full()
        .flex()
        .flex_col()
        .children(head)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .pl(px(2.))
                .pr(px(8.))
                .child(
                    div()
                        .h(px(28.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child("Recent"),
                )
                .children(rows),
        )
        // The foot as the menu's.
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(1.))
                .pl(px(2.))
                .pr(px(8.))
                .py(px(4.))
                .children(feet.into_iter().map(|foot| {
                    let go = foot.go.clone();
                    row(foot.id.into())
                        .when(foot.on, |r| {
                            r.bg(theme::selected()).text_color(theme::text())
                        })
                        .child(icons::icon(foot.icon).size(px(15.)).text_color(if foot.on {
                            theme::text()
                        } else {
                            theme::muted()
                        }))
                        .child(foot.label)
                        .on_click(move |_: &ClickEvent, window, cx| go(window, cx))
                })),
        )
}

/// A way's card where the buttons stood (The Design's 224 card): its glyph and title, a word on it, each field (under
/// its label when it has one, a link beside it), what it said, then what stands first on its last line, Back and its
/// button.
fn card(glyph: &'static str, card: Card, frame: &Rc<dyn Frame>) -> AnyElement {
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
            .h(px(tokens::CONTROL_HEIGHT_LG))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(if field.active {
                theme::focus()
            } else {
                theme::island_border()
            })
            .bg(theme::overlay(2))
            .cursor_text()
            .children(
                field
                    .glyph
                    .map(|g| icons::icon(g).size(px(14.)).text_color(theme::faint())),
            )
            .child(div().flex_1().min_w_0().child(field.inside));
        fields = fields.child(artoo_shell_api::input_box(el, field.input, frame));
    }
    let (back, (go_id, go_label, go), foot) = (card.back, card.go, card.foot);
    div()
        .w(px(420.))
        .px(px(18.))
        .pt(px(16.))
        .pb(px(20.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .rounded(px(tokens::RADIUS_XL))
        .border_1()
        .border_color(theme::float_ring())
        .bg(theme::floating())
        .shadow(theme::shadow(6))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icons::icon(glyph).size(px(16.)).text_color(theme::text()))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(card.title),
                        ),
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
                    button_with("welcome-back", Kind::Outlined, Size::Row, None, "Back")
                        .tip("Back to the ways in · esc")
                        .on_click(move |_: &ClickEvent, window, cx| back(window, cx)),
                )
                .child(
                    button_with(go_id, Kind::Primary, Size::Row, None, go_label)
                        .tip("↵")
                        .on_click(move |_: &ClickEvent, window, cx| go(window, cx)),
                ),
        )
        .into_any_element()
}

/// The day of a time for a row that names days (Recent's hover, Design round 73): `Today`, `Yesterday`, then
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
