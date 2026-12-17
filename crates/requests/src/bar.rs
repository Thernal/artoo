//! What the request open shows in the tab's bar and on its page's line (#165 R5d): its pipeline's pill, Approve or
//! who approved, Merge as it stands. A click asks the tab through `Acts`.

use crate::merge::Stand;
use crate::requests::{Act, Acts, Requests};
use crate::waiting::FADED;
use artoo_hosts_api::{Mr, Pipeline};
use artoo_requests_api::rebase_way;
use artoo_ui_kit::controls::{bar_button, drop_button, glyph_button};
use artoo_ui_kit::format::plural;
use artoo_ui_kit::hover::{self, TipOwned};
use artoo_ui_kit::{icons, px, theme, words};
use gpui::{AnyElement, ClickEvent, Point, SharedString, div, prelude::*};

/// Merge's word while the host merges; its box is the same as the button's and `Merged`'s (round 41).
pub(crate) const MERGING: &str = "Merging…";
/// What the bar says while GitLab rebases the request (#244), asked here or elsewhere.
pub(crate) const REBASING: &str = "Rebasing…";
const MERGE_BOX: f32 = 118.;
/// About Approve's width, held by a tint until the host says how the approvals stand.
const APPROVAL_BOX: f32 = 96.;

impl Requests {
    /// The request's page is in its first read and the host has not said yet how it stands (round 41).
    fn bar_first_reading(&self) -> bool {
        self.current.is_some()
            && self.page.of == self.current
            && self.page.read_at.is_none()
            && self.page.reading
            && !self.page.side_in
    }

    /// The pipeline on the request's bar (#188): its glyph and the job that failed, `✗ lint`, or its state; when, and
    /// every job that failed, in its long hover; a click opens it.
    pub fn render_pipeline_chip(&self) -> Option<impl IntoElement + use<>> {
        // Your draft keeps the bar for Mark as ready: its pipeline is on the page (Design round 69 B3).
        if self.your_draft() {
            return None;
        }
        let p = self.pipeline.clone()?;
        let (_, word, _) = pipeline_word(&p);
        let (glyph, short, color) = pipeline_short(&p);
        let url = pipeline_page(&p);
        let host = words::say("GitLab").into_owned();
        let when = if p.updated > 0 {
            format!(" · {}", hover::full_date(p.updated))
        } else {
            String::new()
        };
        let tip: SharedString = format!("Pipeline {word}{when}\nClick opens it on {host}").into();
        Some(
            div()
                .id("bar-pipeline")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .h(px(22.))
                .rounded_full()
                .border_1()
                .border_color(color)
                .text_size(px(12.))
                .text_color(color)
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()))
                .child(format!("{glyph} {short}"))
                .tooltip_show_delay(hover::LONG)
                .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
                .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&url)),
        )
    }

    /// Approve, or who approved: `a` toggles one's approval; `compact`, its key in the tip alone (#186).
    pub fn render_approval_chip(&self, compact: bool, acts: Acts) -> Option<AnyElement> {
        if self.approvals.is_none() && self.bar_first_reading() {
            return Some(standing_tint("approval", APPROVAL_BOX));
        }
        let waits = self.approval_waits();
        self.approvals.clone().map(|a| {
            let count = if a.required > 0 {
                format!(" {}/{}", a.required - a.left.min(a.required), a.required)
            } else if !a.by.is_empty() && !a.mine {
                format!(" {}", a.by.len())
            } else {
                String::new()
            };
            let action = match (a.mine, a.can) {
                (true, _) => "a takes yours back",
                (false, true) => "a approves",
                (false, false) => "",
            };
            // A long hover: who approved, who asked for changes, who is still asked (X59).
            let d = self.details.clone().unwrap_or_default();
            let waiting: Vec<&str> = d
                .reviewers
                .iter()
                .filter(|r| !a.by.contains(r) && !d.changes_requested.contains(r))
                .map(String::as_str)
                .collect();
            let mut lines = vec![if a.by.is_empty() {
                "No approvals yet".to_owned()
            } else {
                format!("Approved by {}", a.by.join(", "))
            }];
            if !d.changes_requested.is_empty() {
                lines.push(format!(
                    "Changes requested by {}",
                    d.changes_requested.join(", ")
                ));
            }
            if !waiting.is_empty() {
                lines.push(format!("Still asked: {}", waiting.join(", ")));
            }
            if a.left > 0 {
                lines.push(format!(
                    "{} more needed",
                    plural(a.left as usize, "approval")
                ));
            }
            if !action.is_empty() {
                lines.push(action.to_owned());
            }
            let tip: SharedString = words::say(&lines.join("\n")).into_owned().into();
            // Approve while you may is the filled primary button with its key (round 41, P1), short without it
            // (#187); the other stands stay the quiet chip.
            if a.can && !a.mine {
                return bar_button("approval", "Approve", if compact { "" } else { "a" }, true)
                    .when(waits, |s| s.opacity(FADED))
                    .tooltip_show_delay(hover::LONG)
                    .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
                    .on_click(move |_: &ClickEvent, _, cx| acts(Act::ToggleApproval, cx))
                    .into_any_element();
            }
            // Yours is a button like those beside it, `✓ Approved 1/2` (the owner, 2026-12-01: a tick alone sat
            // badly between two buttons); short, its tick alone in the same box. How many approved and who is the
            // tip's.
            if a.mine {
                let label = format!("Approved{count}");
                let button = match compact {
                    true => bar_button("approval", "", "", false)
                        .child(icons::icon("check").size(px(14.)).text_color(theme::text())),
                    false => glyph_button("approval", "check", &label, false),
                };
                return button
                    // Counted at once, faded until the host answers (#139).
                    .when(waits, |s| s.opacity(FADED))
                    .tooltip_show_delay(hover::LONG)
                    .tooltip(move |_, cx| {
                        let tip = format!("You approved{count}\n{tip}");
                        cx.new(|_| TipOwned(tip.into())).into()
                    })
                    .on_click(move |_: &ClickEvent, _, cx| acts(Act::ToggleApproval, cx))
                    .into_any_element();
            }
            // One you may not approve: who did stands in a button's box, quiet, as Merged does in Merge's.
            artoo_ui_kit::controls::bar_box("approval")
                .text_color(theme::muted())
                .child(
                    icons::icon("check")
                        .size(px(14.))
                        .text_color(theme::muted()),
                )
                .when(!count.is_empty(), |s| s.child(count.trim().to_owned()))
                // Counted at once, faded until the host answers (#139).
                .when(waits, |s| s.opacity(FADED))
                .tooltip_show_delay(hover::LONG)
                .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
                .on_click(move |_: &ClickEvent, _, cx| acts(Act::ToggleApproval, cx))
                .into_any_element()
        })
    }

    /// Merge in the request's bar, as it stands; none while the host has not said. `compact` in a
    /// narrow window; `github` names the host.
    pub fn render_merge_control(
        &self,
        compact: bool,
        github: bool,
        acts: Acts,
    ) -> Option<AnyElement> {
        // Merging and merged stand in the button's own box.
        let sending =
            (self.merging.as_ref()).is_some_and(|c| c.busy && Some(c.iid) == self.current);
        if sending || self.merge_busy == Some(MERGING) {
            return Some(
                bar_button("bar-merge", MERGING, "", true)
                    .min_w(px(MERGE_BOX))
                    .justify_center()
                    .cursor_default()
                    .into_any_element(),
            );
        }
        if self.merged_on_page() {
            let color = theme::accent();
            return Some(
                bar_button("bar-merge", "Merged", "", true)
                    .min_w(px(MERGE_BOX))
                    .justify_center()
                    .cursor_default()
                    .bg(gpui::Rgba { a: 0.15, ..color })
                    .text_color(color)
                    .into_any_element(),
            );
        }
        // Your draft: Mark as ready in Merge's place, filled (Design round 69 B3); as a draft again from its state.
        if self.your_draft() {
            return Some(
                artoo_ui_kit::components::button_with(
                    "bar-ready",
                    artoo_ui_kit::components::Kind::Primary,
                    artoo_ui_kit::components::Size::Bar,
                    Some("check"),
                    "Mark as ready",
                )
                .min_w(px(MERGE_BOX))
                .on_click(move |_: &ClickEvent, _, cx| acts(Act::MarkReady, cx))
                .into_any_element(),
            );
        }
        let Some(stand) = self.merge_stand() else {
            return self
                .bar_first_reading()
                .then(|| standing_tint("bar-merge", MERGE_BOX));
        };
        let m = self.find(self.current?)?;
        let target = m.target.clone();
        let row = || div().flex_none().flex().items_center().gap(px(6.));
        let word = |text: String, color| {
            div()
                .flex_none()
                .text_size(px(12.))
                .text_color(color)
                .child(text)
        };
        let rebasing = (self.merge.as_ref()).is_some_and(|m| m.rebasing);
        if let Some(busy) = self.merge_busy.or(rebasing.then_some(REBASING)) {
            return Some(
                word(busy.to_owned(), theme::muted())
                    .opacity(FADED)
                    .into_any_element(),
            );
        }
        Some(match stand {
            Stand::InTheWay(blocks) => {
                let n = blocks.len();
                let tip: SharedString = blocks
                    .iter()
                    .map(|b| format!("{}: {}", b.what, b.detail))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into();
                // Design round 69 B1: Merge and its ▾ as one split button, outlined; what holds it is its menu's
                // first rows, the sentences its tooltip too.
                let open = |acts: Acts| {
                    move |e: &ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                        let at = e.position();
                        acts(Act::MergeReasons(Point::new(at.x - px(120.), at.y + px(18.))), cx)
                    }
                };
                let said = tip.clone();
                div()
                    .id("bar-merge-split")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(1.))
                    .child(
                        artoo_ui_kit::components::button_with(
                            "bar-merge",
                            artoo_ui_kit::components::Kind::Outlined,
                            artoo_ui_kit::components::Size::Bar,
                            Some("merge"),
                            "Merge",
                        )
                        .rounded_r(px(0.))
                        .tooltip_show_delay(hover::LONG)
                        .tooltip(move |_, cx| cx.new(|_| TipOwned(said.clone())).into())
                        .on_click(open(acts.clone())),
                    )
                    .child(
                        artoo_ui_kit::components::button(
                            "bar-merge-options",
                            artoo_ui_kit::components::Kind::Outlined,
                            artoo_ui_kit::components::Size::Bar,
                        )
                        .rounded_l(px(0.))
                        .w(px(24.))
                        .px(px(0.))
                        .justify_center()
                        .child(icons::icon("chevron").size(px(12.)).text_color(theme::muted()))
                        .tooltip_show_delay(hover::LONG)
                        .tooltip(move |_, cx| {
                            cx.new(|_| TipOwned(format!("Merge options · {n} in the way").into()))
                                .into()
                        })
                        .on_click(open(acts.clone())),
                    )
                    .into_any_element()
            }
            Stand::Checking => word(
                format!(
                    "Merge · {} is checking…",
                    if github { "GitHub" } else { "GitLab" }
                ),
                theme::faint(),
            )
            .into_any_element(),
            Stand::Rebase(behind) => row()
                .child(
                    div()
                        .id("merge-behind")
                        .child(word(format!("{behind} behind {target}"), theme::muted()))
                        .tooltip_show_delay(hover::LONG)
                        .tooltip(move |_, cx| {
                            let tip = format!(
                                "{target} moved on since this branch left it. GitLab puts the commits on top of it."
                            );
                            cx.new(|_| TipOwned(tip.into())).into()
                        }),
                )
                // The way taken last is the button's own, the other under its ▾ (#245, Design `mstate=rebase`).
                .child({
                    let skip_ci = self.rows.skip_ci;
                    let (label, runs) = rebase_way(skip_ci);
                    let tip: SharedString = format!("{label} · {}", runs.to_lowercase()).into();
                    let ways = acts.clone();
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(1.))
                        .child(
                            glyph_button("bar-rebase", "refresh", label, true)
                                .rounded_r(px(0.))
                                .tooltip_show_delay(hover::LONG)
                                .tooltip(move |_, cx| cx.new(|_| TipOwned(tip.clone())).into())
                                .on_click(move |_: &ClickEvent, _, cx| {
                                    acts(Act::Rebase(skip_ci), cx)
                                }),
                        )
                        .child(
                            drop_button("bar-rebase-ways", true)
                                .tooltip_show_delay(hover::LONG)
                                .tooltip(|_, cx| {
                                    cx.new(|_| TipOwned("The other way to rebase".into())).into()
                                })
                                .on_click(move |e: &ClickEvent, _, cx| {
                                    let at = e.position();
                                    ways(Act::RebaseWays(Point::new(at.x - px(280.), at.y + px(18.))), cx)
                                }),
                        )
                })
                .into_any_element(),
            Stand::Auto => row()
                .child(icons::icon("clock").size(px(14.)).text_color(theme::added()))
                .child(word(
                    "Merges when the pipeline succeeds".into(),
                    theme::added(),
                ))
                .child(
                    bar_button("bar-merge-cancel", "Cancel", "", false)
                        .on_click(move |_: &ClickEvent, _, cx| acts(Act::CancelAutoMerge, cx)),
                )
                .into_any_element(),
            Stand::Running | Stand::Ready => {
                let label = match stand {
                    Stand::Running if !compact => "Merge when the pipeline succeeds…",
                    _ => "Merge…",
                };
                // Merge is filled in the success green (Design round 69 B1), its ▾ beside it: both open its menu
                // under them (Design round 86 C1).
                use artoo_ui_kit::components::{Kind, Size, button_with};
                let ways = acts.clone();
                row()
                    .gap(px(1.))
                    .child(
                        button_with("bar-merge", Kind::Go, Size::Bar, Some("merge"), label)
                            .min_w(px(MERGE_BOX - Size::Bar.height() - 1.))
                            .justify_center()
                            .rounded_r(px(0.))
                            .on_click(move |_: &ClickEvent, _, cx| acts(Act::OpenMerge, cx)),
                    )
                    .child(
                        button_with("bar-merge-ways", Kind::Go, Size::Bar, Some("chevron"), "")
                            .w(px(Size::Bar.height()))
                            .px(px(0.))
                            .justify_center()
                            .rounded_l(px(0.))
                            .tooltip_show_delay(hover::LONG)
                            .tooltip(|_, cx| cx.new(|_| TipOwned("Merge options".into())).into())
                            .on_click(move |_: &ClickEvent, _, cx| ways(Act::OpenMerge, cx)),
                    )
                    .into_any_element()
            }
        })
    }
}

impl Requests {
    /// Whether the request open is a draft of yours.
    pub fn your_draft(&self) -> bool {
        let me = self.login.as_deref().unwrap_or_default();
        (self.current.and_then(|iid| self.find(iid)))
            .is_some_and(|m| m.draft && !me.is_empty() && m.author_login == me)
    }
}

/// A request's title as its page shows it: a draft's without the host's "Draft:" (or "[Draft]", "WIP:"), which its
/// state already says.
pub fn bare_title(m: &Mr) -> String {
    let title = m.title.trim_start();
    if !m.draft {
        return title.to_owned();
    }
    let lower = title.to_ascii_lowercase();
    ["draft:", "[draft]", "(draft)", "wip:", "[wip]"]
        .iter()
        .find(|p| lower.starts_with(**p))
        .map_or(title, |p| title[p.len()..].trim_start())
        .to_owned()
}

/// Where a click on a pipeline goes: the first job that failed, else the pipeline.
pub fn pipeline_page(p: &Pipeline) -> String {
    p.failed
        .first()
        .map(|(_, u)| u.clone())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| p.url.clone())
}

/// A pipeline as a bar or a row says it (#188, #189): the job that failed, `✗ lint`, else its state, `✓ passed`.
pub fn pipeline_short(p: &Pipeline) -> (&'static str, String, gpui::Rgba) {
    let (glyph, word, color) = pipeline_word(p);
    let short = match (p.status.as_str(), p.failed.as_slice()) {
        ("failed", [(job, _)]) => job.clone(),
        ("failed", [(job, _), rest @ ..]) => format!("{job} +{}", rest.len()),
        _ => word,
    };
    (glyph, short, color)
}

/// A pipeline as a drawn glyph (a Lucide icon of the kit) and its colour: a request's rows and preview say its
/// state with it, the sentence in a tooltip.
pub fn pipeline_icon(p: &Pipeline) -> (&'static str, gpui::Rgba) {
    crate::pipelines::status_icon(&p.status)
}

/// A pipeline as a glyph, a word and its colour: "✗ lint failed" in red.
pub fn pipeline_word(p: &Pipeline) -> (&'static str, String, gpui::Rgba) {
    match p.status.as_str() {
        "success" => ("✓", "passed".to_owned(), theme::added()),
        "failed" => (
            "✗",
            match p.failed.as_slice() {
                [] => "failed".to_owned(),
                [(job, _)] => format!("{job} failed"),
                [(job, _), rest @ ..] => format!("{job} +{} failed", rest.len()),
            },
            theme::removed(),
        ),
        "running" => ("●", "running".to_owned(), theme::warning()),
        "pending" | "created" | "waiting_for_resource" | "preparing" => {
            ("○", "pending".to_owned(), theme::muted())
        }
        "canceled" => ("⊘", "canceled".to_owned(), theme::muted()),
        other => ("·", other.replace('_', " "), theme::muted()),
    }
}

/// A still tint where a button of the bar will stand, `width` wide, while the host has not said what it holds: the bar
/// keeps its shape as the page is first read (round 41).
fn standing_tint(id: &'static str, width: f32) -> AnyElement {
    div()
        .id(id)
        .flex_none()
        .w(px(width))
        .h(px(28.))
        .flex()
        .items_center()
        .child(artoo_ui_kit::fresh::tint(px(width).into(), 28.))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_drafts_title_drops_its_draft_word_and_a_ready_ones_keeps_it() {
        let mut m = artoo_hosts_api::Mr {
            title: "Draft: Format money".into(),
            draft: true,
            ..Default::default()
        };
        assert_eq!(super::bare_title(&m), "Format money");
        m.title = "[Draft] Format money".into();
        assert_eq!(super::bare_title(&m), "Format money");
        m.title = "Draft: Format money".into();
        m.draft = false;
        assert_eq!(super::bare_title(&m), "Draft: Format money");
    }
}
