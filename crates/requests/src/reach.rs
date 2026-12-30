//! A host that does not answer, said once and the same way everywhere (Design rounds 95 and 96): over what was kept,
//! one amber band under the bar — the host, when what is shown was read, Try again —, the bar itself saying nothing of
//! it; with nothing kept, the middle of the empty list: what could not be read, why, Try again.

use crate::requests::{Act, Acts, Requests};
use artoo_shell_api::{Frame, Piece, Slot};
use artoo_ui_kit::controls::{empty_state, outline_button};
use artoo_ui_kit::{format, hover, icons, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, FontWeight, SharedString, Stateful, div, prelude::*,
};
use std::rc::Rc;

/// The band: `Can't reach` and the host in bold, or the error's own words; at its end the time what is shown was read
/// `at` and Try again. No margin of its own: whoever places it gives it.
pub(crate) fn band(
    id: &'static str,
    error: &str,
    at: Option<i64>,
    retry: impl Fn(&mut App) + 'static,
) -> Stateful<Div> {
    band_of(id, "cloud-off", words(error), at, "Try again", retry)
}

/// The same where the host no longer takes the token (the owner, 2026-12-30: a glyph in the bar went unseen): reading
/// again would be refused again, so its button is another sign-in.
pub(crate) fn expired(
    id: &'static str,
    host: &str,
    at: Option<i64>,
    sign_in: impl Fn(&mut App) + 'static,
) -> Stateful<Div> {
    let whole = format!("{host} no longer takes the token in use: it ended, or was revoked");
    let said = (
        "Token expired for ".to_owned(),
        host.to_owned(),
        whole.into(),
    );
    band_of(id, "key", said, at, "Sign in", sign_in)
}

/// A band: `glyph`, what is said (`words`), when what is shown was read, its button `word`.
fn band_of(
    id: &'static str,
    glyph: &'static str,
    (lead, host, whole): (String, String, SharedString),
    at: Option<i64>,
    word: &'static str,
    act: impl Fn(&mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(40.))
        .pl(px(10.))
        .pr(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::tint(theme::T::Warning, 22))
        .bg(theme::tint(theme::T::Warning, 8))
        .text_size(px(12.5))
        .text_color(theme::attention_text())
        .child(
            icons::icon(glyph)
                .flex_none()
                .size(px(14.))
                .text_color(theme::attention_text()),
        )
        .child(match host.is_empty() {
            true => hover::cut("why", lead).flex_1().min_w_0(),
            false => div()
                .id("why")
                .flex_1()
                .min_w_0()
                .flex()
                .child(div().flex_none().child(lead))
                .child(
                    hover::cut("host", host)
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM),
                )
                // Its question too (is the VPN on?), on the hover.
                .tooltip_show_delay(hover::LONG)
                .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(whole.clone())).into()),
        })
        .children(at.map(|at| {
            let read: SharedString = format!("Read {}", hover::full_date(at)).into();
            div()
                .id("read-at")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(theme::quiet())
                .child(
                    icons::icon("clock")
                        .size(px(12.))
                        .text_color(theme::quiet()),
                )
                .child(format::clock(at))
                .tooltip_show_delay(hover::LONG)
                .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(read.clone())).into())
        }))
        .child(
            outline_button(word)
                .flex_none()
                .id("try-again")
                .on_click(move |_: &ClickEvent, _, cx| act(cx)),
        )
}

/// An error as the band says it: `Can't reach ` and the host, its question left to the hover; an error in other words,
/// whole.
fn words(error: &str) -> (String, String, SharedString) {
    let error = error.trim_end_matches('.');
    let whole = SharedString::from(error.replace(" — ", " · "));
    match error.strip_prefix("Can't reach ") {
        Some(after) => {
            let host = after.split_once(' ').map_or(after, |(host, _)| host);
            ("Can't reach ".to_owned(), host.to_owned(), whole)
        }
        None => (error.to_owned(), String::new(), whole),
    }
}

/// The band over the open list kept, while its host does not answer.
pub(crate) fn over_list(rq: &Requests, acts: &Acts) -> Option<AnyElement> {
    let error = rq.error.as_deref()?;
    let acts = acts.clone();
    let band = match rq.refused {
        true => expired("requests-expired", &host_of(rq), rq.listed_at, move |cx| {
            acts(Act::RenewToken, cx)
        }),
        false => band("requests-offline", error, rq.listed_at, move |cx| {
            acts(Act::Relist, cx)
        }),
    };
    Some(
        // Design's `.mq-off`, 12 from the bar's rule too (the owner, 2026-12-20).
        band.m(px(12.)).into_any_element(),
    )
}

/// The host the requests are on, as its band names it.
pub(crate) fn host_of(rq: &Requests) -> String {
    (rq.web.as_ref()).map_or_else(|| "the host".to_owned(), |web| web.host().to_owned())
}

/// The band over the open request's page kept, while its host does not answer: over its Overview and Commits.
pub(crate) fn over_page(rq: &Requests, acts: &Acts) -> Option<AnyElement> {
    let acts = acts.clone();
    let band = match rq.page_refused() {
        true => expired(
            "request-expired",
            &host_of(rq),
            rq.page_read_at(),
            move |cx| acts(Act::RenewToken, cx),
        ),
        false => {
            let error = rq.page_offline()?;
            band("request-offline", error, rq.page_read_at(), move |cx| {
                acts(Act::Relist, cx)
            })
        }
    };
    Some(band.mx(px(24.)).mt(px(12.)).into_any_element())
}

/// The same band over the request's diffs (`Slot::OverDiff`).
pub(crate) fn piece(requests: Entity<Requests>, frame: Rc<dyn Frame>) -> Piece {
    let services = frame.services();
    Piece {
        id: "requests.offline",
        slot: Slot::OverDiff,
        draw: Rc::new(move |route, _, cx| {
            crate::pieces::request_of(route)?;
            over_page(requests.read(cx), &services.get::<Acts>()?)
        }),
    }
}

/// Nothing kept and the read failed: `Can't read <what>`, why, and Try again, in the middle of where it would be.
pub(crate) fn not_read(what: &str, error: &str, retry: impl Fn(&mut App) + 'static) -> Div {
    cannot_read(what, error, "Try again", retry)
}

/// Whether an error is the host's refusal of the token.
pub(crate) fn is_refused(why: &str) -> bool {
    why.contains("refused the token")
}

/// The same where the host refused the token: reading again would be refused again, so it is another sign-in.
pub(crate) fn signed_out(what: &str, sign_in: impl Fn(&mut App) + 'static) -> Div {
    cannot_read(what, "Token expired", "Sign in", sign_in)
}

fn cannot_read(
    what: &str,
    error: &str,
    word: &'static str,
    act: impl Fn(&mut App) + 'static,
) -> Div {
    empty_state(
        "cloud-off",
        format!("Can't read {what}"),
        why(error),
        Some(
            outline_button(word)
                .id("read-again")
                .on_click(move |_: &ClickEvent, _, cx| act(cx))
                .into_any_element(),
        ),
    )
}

/// Why, under a title that already says it could not be read: `gitlab.example.com did not answer · is the VPN on?`.
fn why(error: &str) -> String {
    let error = error.trim_end_matches('.');
    let Some(after) = error.strip_prefix("Can't reach ") else {
        return error.replace(" — ", " · ");
    };
    match after.split_once(" — ") {
        Some((host, question)) => format!("{host} did not answer · {question}"),
        None => format!("{after} did not answer"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_names_the_host_and_leaves_its_question_to_the_hover() {
        let (lead, host, whole) = words("Can't reach gitlab.example.com — is the VPN on?");
        assert_eq!((&*lead, &*host), ("Can't reach ", "gitlab.example.com"));
        assert_eq!(whole, "Can't reach gitlab.example.com · is the VPN on?");
        let (lead, host, _) = words("Timed out.");
        assert_eq!((&*lead, &*host), ("Timed out", ""));
    }

    #[test]
    fn an_empty_list_says_who_did_not_answer() {
        assert_eq!(
            why("Can't reach gitlab.example.com — is the VPN on?"),
            "gitlab.example.com did not answer · is the VPN on?"
        );
        assert_eq!(why("Can't reach origin"), "origin did not answer");
        assert_eq!(why("Token expired."), "Token expired");
    }
}
