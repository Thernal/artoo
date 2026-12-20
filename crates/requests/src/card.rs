//! A request's card on a long hover over a link to it (Design round 85, A2): its glyph, number and state and the link's
//! glyphs in the head; its title; who wrote it and when it changed; its branches as chips; a foot with its pipeline
//! said, its open discussions and its approvals — each when it is known.

use crate::requests::Requests;
use artoo_core::mr::{Approvals, Mr, MrState, Pipeline};
use artoo_shell_api::links::{self, Claim};
use artoo_ui_kit::discussion::avatar;
use artoo_ui_kit::hover::{card_frame, card_glyph, card_head, card_title, cut, ref_chip};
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
        let line = || div().flex().items_center().gap(px(8.)).min_w_0();
        // Its glyph, its number, its state; the link's glyphs at the end (Design round 85, A2).
        let state = match m.state {
            MrState::Merged => "Merged",
            MrState::Closed => "Closed",
            MrState::Opened if m.draft => "Draft",
            MrState::Opened => "Open",
        };
        let head = card_head()
            .child(card_glyph(self.claim.icon))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(self.claim.name.clone()),
            )
            // Its state, a word in an outline (The Design's `.bdg`): the card has no colour of its own.
            .child(
                div()
                    .flex_none()
                    .h(px(20.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .border_color(theme::border())
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(state),
            )
            .child(div().flex_1())
            .child(links::glyphs(&self.address, &self.claim));
        let who = line().child(avatar(&m.author, false, 18.)).child(
            cut(
                "request-card-author",
                format!("{} · {}", m.author, format::short_ago(m.updated)),
            )
            .min_w_0(),
        );
        // Its branches as the page writes them: each a chip, `into` between.
        let quiet = || div().flex_none().text_color(theme::quiet_on_card());
        let branches = line()
            .child(
                ref_chip(
                    "request-card-source",
                    Some("branch"),
                    m.source.clone(),
                    true,
                )
                .max_w(px(200.)),
            )
            .child(quiet().child("into"))
            .child(ref_chip("request-card-target", None, m.target.clone(), true).max_w(px(200.)));
        // Its foot, apart: the pipeline said, the open discussions, the approvals.
        let said = (self.pipeline.as_ref()).map(|p| {
            let (glyph, colour) = crate::bar::pipeline_icon(p);
            // A colour is for what went wrong or goes on; a passed one is quiet.
            let colour = match p.status.as_str() {
                "success" => theme::quiet(),
                _ => colour,
            };
            let (_, word, _) = crate::bar::pipeline_word(p);
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .child(
                    icons::icon(glyph)
                        .size(px(14.))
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
                .pt(px(8.))
                .border_t_1()
                .border_color(theme::overlay(6))
                .children(said)
                .child(div().flex_1())
                .children((open > 0).then(|| {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_color(theme::quiet_on_card())
                        .child(
                            icons::icon("message")
                                .size(px(12.))
                                .text_color(theme::quiet_on_card()),
                        )
                        .child(open.to_string())
                }))
                .children(approvals.map(|said| quiet().child(said)))
        });
        motion::appear(
            card_frame()
                .child(head)
                .child(card_title("request-card-title", m.title.clone()))
                .child(who)
                .child(branches)
                .children(foot),
            "card-in",
            motion::FAST,
            |c, v| c.opacity(v),
        )
    }
}
