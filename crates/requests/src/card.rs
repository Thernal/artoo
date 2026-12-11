//! A request's card on a long hover over a link to it (Design round 85, A2): its glyph, number and state and the link's
//! glyphs in the head; its title; who wrote it and when it changed; its branches as chips; a foot with its pipeline
//! said, its open discussions and its approvals — each when it is known.

use crate::requests::Requests;
use artoo_core::mr::{Approvals, Mr, Pipeline};
use artoo_shell_api::links::{self, Claim};
use artoo_ui_kit::discussion::avatar;
use artoo_ui_kit::hover::{card_frame, cut, cut_to, name};
use artoo_ui_kit::{format, icons, motion, px, theme};
use gpui::{Context, FontWeight, IntoElement, Render, Window, div, prelude::*};

/// What the card shows, as the requests held it when it opened.
pub(crate) struct Card {
    address: String,
    claim: Claim,
    request: Mr,
    pipeline: Option<Pipeline>,
    approvals: Option<Approvals>,
    /// Its open discussions.
    open: usize,
}

/// Request `iid`'s card for its link at `address`; none when the requests have not read it.
pub(crate) fn of(requests: &Requests, iid: u64, address: &str, claim: Claim) -> Option<Card> {
    let request = requests.find(iid)?.clone();
    // The open request's own reads are newer than its row's.
    let current = requests.current == Some(iid);
    let facts = requests.rows.facts(iid);
    let pipeline = (requests.pipeline.clone().filter(|_| current))
        .or_else(|| facts.and_then(|f| f.pipeline.clone()));
    let approvals = (requests.approvals.clone().filter(|_| current))
        .or_else(|| facts.and_then(|f| f.approvals.clone()));
    let threads = match current {
        true => Some(requests.threads.as_slice()),
        false => facts.map(|f| f.threads.as_slice()),
    };
    let open = threads.map_or(0, |t| crate::list::discussions(t).0);
    Some(Card {
        address: address.to_owned(),
        claim,
        request,
        pipeline,
        approvals,
        open,
    })
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let m = &self.request;
        let line = || {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_color(theme::muted())
        };
        // Its glyph, its number, its state; the link's glyphs at the end (Design round 85, A2).
        let head = line()
            .child(
                icons::icon(self.claim.icon)
                    .size(px(14.))
                    .flex_none()
                    .text_color(theme::faint()),
            )
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(self.claim.name.clone()),
            )
            .child(crate::page::state_chip(m))
            .child(div().flex_1())
            .child(links::glyphs(&self.address, &self.claim));
        let who = line().child(avatar(&m.author, false, 16.)).child(
            cut(
                "request-card-author",
                format!("{} · {}", m.author, format::short_ago(m.updated)),
            )
            .min_w_0(),
        );
        // Its branches as the page writes them: each a chip, `into` between.
        let chip = |id: &'static str, branch: String, glyph: bool| {
            div()
                .flex_none()
                .max_w(px(200.))
                .px(px(6.))
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(4.))
                .bg(theme::hover())
                .font_family(theme::code_font())
                .text_size(px(11.))
                .text_color(theme::text())
                .when(glyph, |s| {
                    s.child(
                        icons::icon("branch")
                            .size(px(11.))
                            .flex_none()
                            .text_color(theme::faint()),
                    )
                })
                .child(name(id, branch).min_w_0())
        };
        let branches = line()
            .child(chip("request-card-source", m.source.clone(), true))
            .child(div().flex_none().child("into"))
            .child(chip("request-card-target", m.target.clone(), false));
        // Its foot, apart: the pipeline said, the open discussions, the approvals.
        let said = (self.pipeline.as_ref()).map(|p| {
            let (glyph, colour) = crate::bar::pipeline_icon(p);
            let (_, word, _) = crate::bar::pipeline_word(p);
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .child(
                    icons::icon(glyph)
                        .size(px(13.))
                        .flex_none()
                        .text_color(colour),
                )
                .child(cut("request-card-pipeline", format!("Pipeline {word}")).min_w_0())
        });
        let approvals = self.approvals.as_ref().and_then(|a| {
            (a.required > 0)
                .then(|| {
                    let got = a.required - a.left.min(a.required);
                    format!("{got} of {} approvals", a.required)
                })
                .or_else(|| match a.by.len() {
                    0 => None,
                    1 => Some("1 approval".to_owned()),
                    n => Some(format!("{n} approvals")),
                })
        });
        let open = self.open;
        let foot = (said.is_some() || approvals.is_some() || open > 0).then(|| {
            line()
                .mt(px(2.))
                .pt(px(8.))
                .border_t_1()
                .border_color(theme::island_border())
                .text_size(px(12.))
                .children(said)
                .child(div().flex_1())
                .children((open > 0).then(|| {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            icons::icon("message")
                                .size(px(13.))
                                .text_color(theme::muted()),
                        )
                        .child(open.to_string())
                }))
                .children(approvals.map(|said| div().flex_none().child(said)))
        });
        motion::appear(
            card_frame()
                .w(px(340.))
                .child(head)
                .child(
                    cut_to("request-card-title", m.title.clone(), 2)
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(who)
                .child(branches)
                .children(foot),
            "card-in",
            motion::FAST,
            |c, v| c.opacity(v),
        )
    }
}
