//! A merge request's page, the requests' side of it (#73): Overview — the title with its author and branches on one
//! line, the facts in a row, what is in the way of merging without a click (#190, Design L4), the description beside
//! headed cards: the description and the discussions (`cards`), with who reviews and the labels (milestone among them) beside — and the request's identity in words for a
//! long hover. Commits and Changes have no line of their own over them: the title is in the page bar (#188).

use crate::bar::{pipeline_icon, pipeline_short, pipeline_word};
use crate::freshness::frames;
use crate::requests::{Act, Acts, Requests};
use crate::waiting::FADED;
use artoo_hosts_api::{Details, Mr, MrState, Thread};
use artoo_requests_api::{OverviewComposer, ReviewerSeen};
use artoo_ui_kit::format::{self, plural};
use artoo_ui_kit::fresh;
use artoo_ui_kit::hover::{self, Hover};
use artoo_ui_kit::markdown::{self, Selecting};
use artoo_ui_kit::{discussion, icons, island, px, theme, words};
use gpui::{AnyElement, App, ClickEvent, Div, FontWeight, Rgba, SharedString, div, prelude::*};
use std::rc::Rc;
use std::time::Instant;

/// Details' column beside the cards, and the widest the cards' column grows (round 41, P1: headed cards as on
/// the Tasks issue page).
const SIDE: f32 = 264.;
/// The widest the cards grow, Details beside them.
const MAIN_MAX: f32 = 960.;
/// A card's header, as the Tasks page draws its sections.
const CARD_HEAD: f32 = 40.;

/// What Overview is drawn with that the tab knows.
pub struct OverviewLook {
    /// The composers on it, the tab's (#241).
    pub composer: OverviewComposer,
    /// The title, selectable as the tab makes it.
    pub title: AnyElement,
    /// The project's web address, which relative links in the description are relative to.
    pub base: Option<String>,
    /// The description's text selection.
    pub selecting: Option<Selecting>,
    pub facts: Facts,
    /// Opens the Discussions window: where an unresolved discussion in the way is fixed.
    pub discussions: Rc<dyn Fn(&mut App)>,
    /// What a click on a discussion on a line of the diff asks the tab (#242).
    pub show: crate::requests::Acts,
}

/// Overview's facts the tab keeps: the commits, how far your review is, the versions.
pub struct Facts {
    pub commits: usize,
    /// How far your own marks are: files done of the total.
    pub reviewed: Option<(u32, u32)>,
    /// The request's diff is still read: `reviewed` is a tint where it will stand (round 41).
    pub diff_reading: bool,
    /// "v2 → v3", "v3", or "—".
    pub versions: String,
}

impl Requests {
    /// Overview: the identity and its facts, then the description beside the facts column.
    pub fn render_overview(&self, m: &Mr, look: OverviewLook, cx: &App) -> AnyElement {
        let OverviewComposer {
            end,
            paragraph,
            reply,
            title: title_field,
            description: edited,
            proposal,
        } = look.composer;
        let d = self.details.clone().unwrap_or_default();
        let text = self.description_of(m);
        let description = if text.trim().is_empty() {
            div()
                .text_color(theme::muted())
                .child("No description.")
                .into_any_element()
        } else {
            // Each paragraph with + on its edge for a note to the agent, the note written under it (#241).
            let mut under = paragraph;
            let show = look.show.clone();
            markdown::paragraphs(
                text,
                format!("overview-{}", m.iid),
                look.base.as_deref(),
                look.selecting,
                cx,
                |k, drawn| {
                    let note = under.take_if(|(at, _)| *at == k).map(|(_, e)| e);
                    paragraph_row(k, drawn, note, show.clone())
                },
            )
            .into_any_element()
        };
        // Yours to edit: an open request the host lets you write to (Design round 46).
        let can_edit = d.can_edit && m.state == MrState::Opened;
        let description = match edited {
            Some(edited) => edited,
            None if can_edit => {
                let show = look.show.clone();
                div()
                    .id("overview-description")
                    .on_click(move |e: &ClickEvent, _, cx| {
                        if e.click_count() == 2 {
                            show(Act::EditDescription, cx)
                        }
                    })
                    .child(description)
                    .into_any_element()
            }
            None => description,
        };
        let description = match proposal {
            Some(bar) => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(bar)
                .child(description)
                .into_any_element(),
            None => description,
        };
        let title = match title_field {
            Some(field) => Title::Field(field),
            None => Title::Words(look.title),
        };
        let edit = can_edit.then(|| look.show.clone());
        // Until the first read answers, a card's body is tints (round 41), after a moment of nothing.
        let now = Instant::now();
        let phase = self.page.fresh.phase(now);
        let loading = self.page.read_at.is_none() && (self.page.reading || phase.content < 1.);
        let moving = self.page.fresh.skeleton_moves(now);
        let side_loading = loading || (!self.page.side_in && self.page.reading);
        let tinted = |widths: &[f32]| skeleton_lines(widths, phase.skeleton);
        let description = match loading {
            true => tinted(&[520., 470., 560., 300.]).into_any_element(),
            false => description,
        };
        let discussions = match loading {
            true => card("Discussions", None, tinted(&[140., 430., 160., 380.])).into_any_element(),
            false => self.overview_discussions(
                look.discussions.clone(),
                look.show.clone(),
                end,
                reply,
                look.base.as_deref(),
                cx,
            ),
        };
        let details = match side_loading {
            true => Some(
                card("Details", None, tinted(&[70., 130., 120., 60., 100.])).into_any_element(),
            ),
            false => self.overview_details(&d),
        };
        island()
            .flex_1()
            .min_w_0()
            .bg(theme::editor())
            .child(
                div()
                    .id("overview")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.page.scroll)
                    .when(moving, |s| s.child(frames()))
                    .child(self.overview_identity(
                        m,
                        title,
                        edit,
                        &look.facts,
                        (!side_loading).then(|| self.reviewers_of(&d)),
                        look.show.clone(),
                    ))
                    .child(div().h(px(1.)).bg(theme::island_border()))
                    // The page scrolls as a whole: Description and Discussions as headed cards in the main
                    // column, Details beside them (round 41, P1).
                    // Details right beside the cards, never across an empty strip (the owner, 2026-11-26): the
                    // cards take the room up to the side's, the two together no wider than they read well.
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(24.))
                            .max_w(px(MAIN_MAX + 24. + SIDE + 48.))
                            .px(px(24.))
                            .pt(px(20.))
                            .pb(px(24.))
                            .child(
                                div().flex_1().min_w_0().child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(16.))
                                        .child(card(
                                            "Description",
                                            None,
                                            div().text_size(px(13.)).child(description),
                                        ))
                                        .child(discussions),
                                ),
                            )
                            .children(details.map(|d| div().flex_none().w(px(SIDE)).child(d))),
                    ),
            )
            .into_any_element()
    }

    /// Overview's head (Design M2): the title and its state on a line of their own; the branches on the next; then
    /// the facts as glyphs, each with its sentence in its tooltip — pipeline, approvals, how far your own review is,
    /// the versions — the author last, the one that changes (#190).
    fn overview_identity(
        &self,
        m: &Mr,
        title: Title,
        edit: Option<Acts>,
        facts: &Facts,
        reviewers: Option<Vec<ReviewerSeen>>,
        show: Acts,
    ) -> Div {
        let mine = self.login.as_deref().is_some_and(|me| me == m.author_login);
        let author = if mine { "You" } else { m.author.as_str() };
        let glyph = |id: &'static str, icon: &'static str, color, text: String, tip: String| {
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_color(color)
                .child(icons::icon(icon).size(px(14.)).text_color(color))
                .child(text)
                .tip(tip)
        };
        let divider = || {
            div()
                .flex_none()
                .w(px(1.))
                .h(px(14.))
                .bg(theme::island_border())
        };
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .text_size(px(13.))
            .text_color(theme::muted());
        if let Some(p) = &self.pipeline {
            let (icon, color) = pipeline_icon(p);
            let (_, said, _) = pipeline_word(p);
            let (_, short, _) = pipeline_short(p);
            row = row.child(glyph(
                "overview-pipeline",
                icon,
                color,
                short,
                format!("Pipeline {said}"),
            ));
        }
        let approvals = self.approvals.as_ref().and_then(|a| {
            let (count, said) = if a.required > 0 {
                let done = a.required - a.left.min(a.required);
                (
                    format!("{done}/{}", a.required),
                    format!("{done} of {} approvals", a.required),
                )
            } else if !a.by.is_empty() {
                (a.by.len().to_string(), format!("{} approved", a.by.len()))
            } else {
                return None;
            };
            Some(match a.by.is_empty() {
                true => (count, said),
                false => (count, format!("{said} · {}", a.by.join(", "))),
            })
        });
        if let Some((count, said)) = approvals {
            row = row.child(divider()).child(
                div()
                    .when(self.approval_waits(), |s| s.opacity(FADED))
                    .child(glyph(
                        "overview-approvals",
                        "circle-check",
                        theme::muted(),
                        count,
                        said,
                    )),
            );
        }
        // Your own marks, not the team's state (#190); a tint where they will stand while the diff is read.
        if facts.reviewed.is_none() && facts.diff_reading {
            row = row.child(divider()).child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icons::icon("eye").size(px(14.)).text_color(theme::muted()))
                    .child(fresh::tint(px(24.).into(), 10.)),
            );
        }
        if let Some((done, total)) = facts.reviewed {
            row = row.child(divider()).child(glyph(
                "overview-reviewed",
                "eye",
                theme::muted(),
                format!("{done}/{total}"),
                format!(
                    "Reviewed by you: {done} of {}",
                    plural(total as usize, "file")
                ),
            ));
        }
        if facts.versions != "\u{2014}" {
            let said = match facts.versions.split_once(" \u{2192} ") {
                Some((at, latest)) => format!("You reviewed {at}; the latest is {latest}"),
                None => format!("The latest version is {}", facts.versions),
            };
            row = row.child(divider()).child(glyph(
                "overview-versions",
                "layers",
                theme::muted(),
                facts.versions.clone(),
                format!("{said} · {}", plural(facts.commits, "commit")),
            ));
        }
        let row = row.child(divider()).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(discussion::avatar(&m.author, mine, 16.))
                .child(hover::cut(("page-author", m.iid), author.to_owned()).min_w_0()),
        );
        // Who reviews, in the head, one line high (the owner, 2026-12-03: the Details column stood empty under
        // them): the first faces, the rest behind `+N` (#256).
        let row = match reviewers.filter(|r| !r.is_empty()) {
            Some(reviewers) => row.child(divider()).child(reviewer_faces(reviewers, show)),
            None => row,
        };
        div()
            .px(px(24.))
            .pt(px(20.))
            .pb(px(18.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(title_row(m, title, edit))
            // The branches, a line of their own: a long one is the subject.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(theme::accent())
                    .child(
                        icons::icon("branch")
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .child(
                        hover::branches("overview-branches", &m.source, &m.target)
                            .min_w_0()
                            .font_family(theme::code_font()),
                    ),
            )
            // Merged: into what, by whom, when and its commit.
            .children((m.state == MrState::Merged).then(|| crate::list::merged_line(m)))
            .child(div().pt(px(4.)).child(row))
    }

    /// Who reviews, with where each stands: those asked, then whoever approved or asked for changes without being
    /// asked (GitHub drops an approving reviewer from the asked ones).
    fn reviewers_of(&self, d: &Details) -> Vec<ReviewerSeen> {
        let approved = self
            .approvals
            .as_ref()
            .map(|a| a.by.clone())
            .unwrap_or_default();
        let mut reviewers = d.reviewers.clone();
        for name in approved.iter().chain(&d.changes_requested) {
            if !reviewers.contains(name) {
                reviewers.push(name.clone());
            }
        }
        reviewers
            .into_iter()
            .map(|name| {
                let (icon, said) = if approved.contains(&name) {
                    ("circle-check", "approved")
                } else if d.changes_requested.contains(&name) {
                    ("circle-x", "requested changes")
                } else {
                    ("eye", "reviewing")
                };
                let login = self.login_of(&name).filter(|l| *l != name);
                ReviewerSeen {
                    name,
                    login,
                    said,
                    icon,
                }
            })
            .collect()
    }

    /// Details, the card at the right (round 41, P1): the labels with the milestone as a flag chip among them; who
    /// reviews is in the head (#256). With nothing to say it is left out, and the cards take its room.
    fn overview_details(&self, d: &Details) -> Option<AnyElement> {
        let mut blocks = Vec::new();
        if !d.labels.is_empty() || d.milestone.is_some() {
            let chip = |c: Rgba| {
                div()
                    .px(px(8.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded_full()
                    .border_1()
                    .border_color(Rgba { a: 0.5, ..c })
                    .bg(Rgba { a: 0.12, ..c })
                    .text_size(px(11.))
                    .text_color(theme::text())
            };
            blocks.push(block(
                "Labels",
                [div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(d.labels.iter().map(|l| {
                        chip(l.color.map_or_else(theme::muted, gpui::rgb)).child(l.name.clone())
                    }))
                    // The milestone is a flag chip among them; its due date in the long hover.
                    .children(d.milestone.as_ref().map(|(title, due)| {
                        let tip = match due {
                            Some(due) => format!("Milestone {title} · due {due}"),
                            None => format!("Milestone {title}"),
                        };
                        chip(theme::muted())
                            .id("overview-milestone")
                            .child(icons::icon("flag").size(px(12.)).text_color(theme::muted()))
                            .child(title.clone())
                            .tip(tip)
                    }))
                    .into_any_element()],
            ));
        }
        if blocks.is_empty() {
            return None;
        }
        Some(
            card(
                "Details",
                None,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .text_size(px(12.))
                    .children(blocks),
            )
            .into_any_element(),
        )
    }

    /// A request's identity in words, for a long hover: its number and title, whose it is and
    /// where it merges, its state, when it was opened and updated, who reviews it.
    pub fn request_tip(&self, iid: u64) -> Option<String> {
        let m = self.find(iid)?;
        let mut lines = vec![
            format!("{} {}", words::number(iid), m.title),
            format!("{} wants to merge {} → {}", m.author, m.source, m.target),
        ];
        let mut facts = Vec::new();
        if m.draft {
            facts.push("Draft".to_owned());
        }
        if m.comments > 0 {
            facts.push(plural(m.comments, "comment"));
        }
        facts.push(format!("updated {}", format::ago(m.updated)));
        lines.push(facts.join(" · "));
        if m.created > 0 {
            lines.push(format!("opened {}", hover::full_date(m.created)));
        }
        if !m.reviewers.is_empty() {
            // By name where it is known — the host's (#189), else a member's — you as you.
            let me = self.login.as_deref();
            let names: Vec<String> = m
                .reviewers
                .iter()
                .map(|login| {
                    let member = || self.members.iter().find(|(l, _)| l == login);
                    match m.reviewer_name(login) {
                        _ if Some(login.as_str()) == me => "you".to_owned(),
                        Some(name) => name.to_owned(),
                        None => match member() {
                            Some((_, name)) if !name.is_empty() => name.clone(),
                            _ => format!("@{login}"),
                        },
                    }
                })
                .collect();
            lines.push(format!("Reviewers: {}", names.join(", ")));
        }
        Some(lines.join("\n"))
    }
}

/// The request's state as a chip: open, a draft, merged or closed (#114).
fn state_chip(m: &Mr) -> Div {
    let (word, color) = match m.state {
        MrState::Merged => ("Merged", theme::accent()),
        MrState::Closed => ("Closed", theme::removed()),
        MrState::Opened if m.draft => ("Draft", theme::warning()),
        MrState::Opened => ("Open", theme::added()),
    };
    div()
        .flex_none()
        .px(px(6.))
        .rounded(px(4.))
        .bg(Rgba { a: 0.15, ..color })
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(word)
}

/// The discussions of a request that are still open, in the host's order: what the Discussions card lists and counts.
pub(crate) fn open_threads(threads: &[Thread]) -> Vec<&Thread> {
    threads.iter().filter(|t| !t.resolved).collect()
}

/// The open threads in the card's order: those shown, then those that came in whole under the page and were not
/// gone to yet (their first note is new).
pub(crate) fn card_order<'a>(
    threads: &'a [Thread],
    new_notes: &[u64],
) -> (Vec<&'a Thread>, Vec<&'a Thread>) {
    (open_threads(threads).into_iter())
        .partition(|t| !t.notes.first().is_some_and(|n| new_notes.contains(&n.id)))
}

/// A card's body while it is read: still tints where the lines will be.
fn skeleton_lines(widths: &[f32], opacity: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .opacity(opacity)
        .children(widths.iter().map(|w| {
            div()
                .h(px(18.))
                .flex()
                .items_center()
                .child(fresh::tint(px(*w).into(), 10.).max_w_full())
        }))
}

/// A headed card as the Tasks issue page draws its sections: a 40 px header with the title and its count, a
/// hairline, the body.
fn card(title: &str, count: Option<usize>, body: impl IntoElement) -> Div {
    div()
        .min_w_0()
        .rounded(px(6.))
        .border_1()
        .border_color(theme::island_border())
        .child(
            div()
                .h(px(CARD_HEAD))
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(24.))
                .pr(px(8.))
                .rounded_t(px(6.))
                .border_b_1()
                .border_color(theme::island_border())
                .bg(theme::panel())
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned())
                .children(count.map(|n| {
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(theme::faint())
                        .child(n.to_string())
                })),
        )
        .child(
            div()
                .pt(px(12.))
                .pb(px(14.))
                .pl(px(24.))
                .pr(px(20.))
                .child(body),
        )
}

/// The title as Overview has it: its words, or the field it is edited in.
enum Title {
    Words(AnyElement),
    Field(AnyElement),
}

/// The title with the request's state after it. Where you may edit it (`edit`): a pencil beside the words under
/// the pointer, or a double click, edits it where it stands, and the state is a control — `Draft ▾`.
fn title_row(m: &Mr, title: Title, edit: Option<Acts>) -> Div {
    let row = div().flex().items_center().gap(px(10.));
    let size = |d: Div| d.text_size(px(17.)).font_weight(FontWeight::SEMIBOLD);
    let words = match title {
        Title::Field(field) => return row.child(size(div().flex_1().min_w_0()).child(field)),
        Title::Words(words) => words,
    };
    let words = hover::cut_with("overview-title", m.title.clone(), words)
        .min_w_0()
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD);
    let Some(show) = edit else {
        return row.child(words).child(state_chip(m));
    };
    let (twice, pencil, menu) = (show.clone(), show.clone(), show);
    row.group("overview-title-row")
        .child(words.on_click(move |e: &ClickEvent, _, cx| {
            if e.click_count() == 2 {
                twice(Act::EditTitle, cx)
            }
        }))
        .child(
            div()
                .id("overview-title-edit")
                .flex_none()
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .cursor_pointer()
                .invisible()
                .group_hover("overview-title-row", |s| s.visible())
                .hover(|s| s.bg(theme::hover()))
                .child(
                    icons::icon("pencil")
                        .size(px(14.))
                        .text_color(theme::muted()),
                )
                .tip("Edit the title  ·  double-click")
                .on_click(move |_: &ClickEvent, _, cx| pencil(Act::EditTitle, cx)),
        )
        .child(
            state_chip(m)
                .id("overview-state")
                .flex()
                .items_center()
                .gap(px(2.))
                .cursor_pointer()
                .child(
                    icons::icon("chevron-down")
                        .size(px(11.))
                        .text_color(theme::muted()),
                )
                .tip(if m.draft {
                    "Mark as ready"
                } else {
                    "Mark as a draft"
                })
                .on_click(move |e: &ClickEvent, _, cx| menu(Act::StateMenu(e.position()), cx)),
        )
}

/// A paragraph of the description (#241): + on its edge, shown under the pointer, for a note to the agent;
/// while `note` is written under it, the paragraph is marked.
fn paragraph_row(k: u32, drawn: AnyElement, note: Option<AnyElement>, show: Acts) -> AnyElement {
    let group: SharedString = format!("overview-para-{k}").into();
    let on = note.is_some();
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .group(group.clone())
                .relative()
                .ml(px(-22.))
                .pl(px(22.))
                .rounded(px(4.))
                .when(on, |s| s.bg(theme::selected()))
                .child(drawn)
                .child(
                    div()
                        .id(("overview-para-add", k as usize))
                        .absolute()
                        .left(px(1.))
                        .top(px(1.))
                        .size(px(18.))
                        .rounded(px(4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme::agent())
                        .cursor_pointer()
                        .when(!on, |s| s.invisible().group_hover(group, |s| s.visible()))
                        .child(
                            icons::icon("plus")
                                .size(px(12.))
                                .text_color(theme::on_accent()),
                        )
                        .tip("Note for an agent on this paragraph")
                        .on_click(move |_: &ClickEvent, _, cx| show(Act::ParagraphNote(k), cx)),
                ),
        )
        .children(note)
        .into_any_element()
}

/// A block of Details: its heading over its rows.
fn block(title: &str, rows: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::faint())
                .child(title.to_uppercase()),
        )
        .children(rows)
}

/// How many faces the head shows before `+N` takes the rest.
const FACES: usize = 4;

/// A reviewer's state as a colour: approved green, changes asked for in warning, else none (still reviewing).
fn reviewer_color(r: &ReviewerSeen) -> Option<Rgba> {
    match r.said {
        "approved" => Some(theme::added()),
        "requested changes" => Some(theme::warning()),
        _ => None,
    }
}

/// A reviewer as a line of words: the name, the username, where they stand.
fn reviewer_words(r: &ReviewerSeen) -> String {
    match &r.login {
        Some(login) => format!("{} (@{login}) · {}", r.name, r.said),
        None => format!("{} · {}", r.name, r.said),
    }
}

/// The head's reviewers (#256): their faces in a row, one line high, each with where they stand as a badge on
/// its corner and in its tooltip; past `FACES`, the first `FACES - 1` and `+N`, whose tooltip names the rest and
/// whose click lists every one.
fn reviewer_faces(reviewers: Vec<ReviewerSeen>, show: Acts) -> Div {
    let over = reviewers.len() > FACES;
    let shown = if over { FACES - 1 } else { reviewers.len() };
    let face = |ix: usize, r: &ReviewerSeen| {
        div()
            .id(("overview-reviewer", ix))
            .relative()
            .flex_none()
            .child(discussion::avatar(&r.name, false, 18.))
            .children(reviewer_color(r).map(|color| {
                div()
                    .absolute()
                    .right(px(-3.))
                    .bottom(px(-3.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(theme::editor())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::icon(r.icon).size(px(10.)).text_color(color))
            }))
            .tip(reviewer_words(r))
    };
    let rest: Vec<String> = reviewers[shown..].iter().map(reviewer_words).collect();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .child(
            div()
                .id("overview-reviewers")
                .child(
                    icons::icon("users")
                        .size(px(14.))
                        .text_color(theme::muted()),
                )
                .tip(plural(reviewers.len(), "reviewer")),
        )
        .children(
            reviewers
                .iter()
                .take(shown)
                .enumerate()
                .map(|(ix, r)| face(ix, r)),
        )
        .children(over.then(|| {
            let count = reviewers.len() - shown;
            let all = reviewers.clone();
            div()
                .id("overview-reviewers-more")
                .h(px(20.))
                .px(px(6.))
                .flex()
                .items_center()
                .rounded_full()
                .bg(theme::hover())
                .text_size(px(11.))
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|s| s.text_color(theme::text()))
                .child(format!("+{count}"))
                .tip(rest.join("\n"))
                .on_click(move |e: &ClickEvent, _, cx| {
                    let at = e.position();
                    show(
                        Act::ReviewersMenu {
                            at,
                            reviewers: all.clone(),
                        },
                        cx,
                    )
                })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, resolved: bool) -> Thread {
        Thread {
            id: id.to_owned(),
            notes: Vec::new(),
            path: None,
            new_line: None,
            old_line: None,
            resolved,
            resolvable: true,
            resolved_by: None,
            resolved_at: 0,
            commit: None,
            outdated: false,
        }
    }

    #[test]
    fn the_discussions_cards_count_is_the_open_threads() {
        let threads = [
            thread("a", false),
            thread("b", true),
            thread("c", false),
            thread("d", true),
        ];
        let open: Vec<&str> = open_threads(&threads)
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(open, ["a", "c"]);
        assert!(open_threads(&[]).is_empty());
    }
}
