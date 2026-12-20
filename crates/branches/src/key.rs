//! A branch's name with its issue key as its own words (`feature/PAY-398-login-state`, #217): a link with the issue's
//! card on a long hover, as the page bar's crumb draws it; in the page's own title (`title`) after the tracker's
//! mark. With no tracker, or no key in the name, the name stays one cut name (`hover::name`).

use artoo_shell_api::issues;
use artoo_shell_api::links::ShowLinkMenu;
use artoo_ui_kit::hover::{self, Hover};
use artoo_ui_kit::marked::Marked;
use artoo_ui_kit::{monogram, px, theme, tokens};
use gpui::{
    App, Context, Div, IntoElement, ParentElement, Render, RenderOnce, SharedString, Stateful,
    Styled, Window, div, prelude::*,
};

/// The name `text`, its key (if a tracker names one) apart: cut in its middle to its room, or whole (`title`).
#[derive(IntoElement)]
pub struct KeyedName {
    id: SharedString,
    text: SharedString,
    title: bool,
}

/// A branch's name for a fact; style it through its parent (the text style is inherited).
pub fn name(id: impl Into<SharedString>, text: impl Into<SharedString>) -> KeyedName {
    KeyedName {
        id: id.into(),
        text: text.into(),
        title: false,
    }
}

/// A branch's name as its page's title (Design round 89, A1): whole, on as many lines as it needs, broken after a
/// `/` or a `-`; its key after the tracker's mark, in the link's colour.
pub fn title(id: impl Into<SharedString>, text: impl Into<SharedString>) -> KeyedName {
    KeyedName {
        title: true,
        ..name(id, text)
    }
}

/// `text` where a line of it may break: after each `/` and `-`.
fn pieces(text: &str) -> Vec<String> {
    text.split_inclusive(['/', '-'])
        .map(str::to_owned)
        .collect()
}

/// The key as a link: its card on a long hover, the issue in the browser on ⌘/Ctrl-click, its menu on a right click.
fn link(id: &SharedString, key: &str) -> Stateful<Div> {
    let (key, card_of) = (key.to_owned(), key.to_owned());
    let address = format!("{}{key}", issues::SCHEME);
    div()
        .id(SharedString::from(format!("{id}-1")))
        .flex_none()
        .whitespace_nowrap()
        .link_mark(format!("{id}-key"), address.clone())
        // ⌘/Ctrl-click: the issue in the browser; a plain click stays the row's.
        .on_click(move |e: &gpui::ClickEvent, _, cx| {
            if e.modifiers().secondary()
                && let Some(url) = issues::url(cx, &key)
            {
                cx.stop_propagation();
                cx.open_url(&url);
            }
        })
        // Right-clicked: the key's menu.
        .on_mouse_down(gpui::MouseButton::Right, move |e, window, cx| {
            cx.stop_propagation();
            let show = ShowLinkMenu {
                address: address.clone(),
                at: e.position,
            };
            window.dispatch_action(Box::new(show), cx);
        })
        .card(move |_, cx| match issues::card(cx, &card_of) {
            Some(card) => cx.new(|_| Card(card)).into(),
            None => cx.new(|_| gpui::Empty).into(),
        })
}

/// The issue's card, drawn by the kit.
struct Card(hover::IssueCard);

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        issues::drawn(&self.0)
    }
}

impl RenderOnce for KeyedName {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = issues::in_name(cx, &self.text)
            .into_iter()
            .next()
            .filter(|k| self.text.is_char_boundary(k.start) && self.text.is_char_boundary(k.end));
        let Some(k) = key else {
            return match self.title {
                true => div()
                    .flex()
                    .flex_wrap()
                    .children(pieces(&self.text))
                    .into_any_element(),
                false => hover::name(self.id, self.text).into_any_element(),
            };
        };
        let (before, key, after) = (
            &self.text[..k.start],
            self.text[k.clone()].to_owned(),
            &self.text[k.end..],
        );
        let linked = link(&self.id, &key);
        if self.title {
            let mark = issues::card(cx, &key).and_then(|card| {
                let letter = card.source.chars().next()?.to_uppercase().to_string();
                Some(
                    monogram::monogram(&letter, monogram::hue(&card.source), 14.)
                        .text_size(px(9.))
                        .line_height(px(14.))
                        .font_family(theme::ui_font()),
                )
            });
            return div()
                .flex()
                .flex_wrap()
                .children(pieces(before))
                .child(
                    linked
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .rounded(px(tokens::RADIUS_XS))
                        .text_color(theme::link())
                        .hover(|s| s.bg(theme::tint(theme::T::Accent, 16)))
                        .children(mark)
                        .child(key),
                )
                .children(pieces(after))
                .into_any_element();
        }
        let part = |part: &str, text: &str| {
            (!text.is_empty()).then(|| {
                hover::name(
                    SharedString::from(format!("{}-{part}", self.id)),
                    text.to_owned(),
                )
            })
        };
        div()
            .min_w_0()
            .flex()
            .items_center()
            .children(part("0", before))
            .child(linked.underline().child(key))
            .children(part("2", after))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::pieces;

    #[test]
    fn a_name_breaks_after_its_slashes_and_dashes_and_loses_nothing() {
        let parts = pieces("feature/PAY-398-login_state");
        assert_eq!(parts, ["feature/", "PAY-", "398-", "login_state"]);
        assert!(pieces("").is_empty());
    }
}
