//! A merge request's page, the requests' side of it (#73): Overview — the title with its author and branches on one
//! line, the facts in a row, what is in the way of merging without a click (#190, Design L4), the description beside
//! headed cards: the description and the discussions (`cards`), with who reviews and the labels (milestone among them) beside — and the request's identity in words for a
//! long hover. Commits and Changes have no line of their own over them: the title is in the page bar (#188).

use crate::bar::{pipeline_icon, pipeline_word};
use crate::freshness::frames;
use crate::list::capital;
use crate::requests::{Act, Acts, Requests};
use crate::waiting::FADED;
use artoo_hosts_api::{Details, Mr, MrState, Thread};
use artoo_requests_api::{OverviewComposer, PickOf, ReviewerSeen};
use artoo_ui_kit::format::{self, plural};
use artoo_ui_kit::fresh;
use artoo_ui_kit::hover::{self, Hover};
use artoo_ui_kit::markdown::{self, Selecting};
use artoo_ui_kit::{discussion, icons, island, px, theme, words};
use gpui::{AnyElement, App, ClickEvent, Div, FontWeight, Rgba, SharedString, div, prelude::*};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

/// The widest the cards grow (round 41, P1: headed cards as on the Tasks issue page).
/// How wide the Overview's text runs at most, its head, description and discussions: up to its side panel, 40 short of
/// it as from the page's edge, in any window short of a very wide one (the owner, 2026-12-22: Design's 760 left a
/// meaningless room before the panel).
const READ_MAX: f32 = 1040.;
/// The Overview's title size (Design round 86: 24).
const TITLE: f32 = 24.;
/// The Overview at least this wide keeps its facts in a column beside the page; narrower, under its head.
const BESIDE: f32 = 720.;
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
    /// The editor files open in, by its name.
    pub editor: Option<&'static str>,
    /// The request's branch is on this Mac: its open discussions can go to an agent.
    pub here: bool,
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
        let editing = edited.is_some();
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
                (look.selecting).map(|s| Selecting {
                    place: (s.place.as_ref()).map(|on| format!("{on} · description").into()),
                    ..s
                }),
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
                    // A click in it edits it: not one on a link, nor the end of a drag that picks its words.
                    .on_click(move |e: &ClickEvent, window, cx| {
                        let still = match e {
                            ClickEvent::Mouse(e) => {
                                let d = e.up.position - e.down.position;
                                f32::from(d.x).abs() < 3. && f32::from(d.y).abs() < 3.
                            }
                            _ => true,
                        };
                        if still && !window.default_prevented() {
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
                .gap(px(22.))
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
                look.here && m.state == MrState::Opened,
                end,
                reply,
                look.base.as_deref(),
                cx,
            ),
        };
        // Design round 86: the page at the left, its facts in a column at the right behind a rule; a page too narrow
        // for both puts them under the head.
        let widths = self.page.widths.clone();
        let room = widths.width("overview");
        let beside = room == 0. || room >= BESIDE;
        let props =
            (!side_loading).then(|| self.overview_props(m, &d, &look.facts, beside, &look.show));
        let (side, under) = match beside {
            true => (props, None),
            false => (None, props),
        };
        let head = self.overview_head(m, title, edit, &look.facts, look.editor, &look.show);
        // The description bare, at the reading size, its pencil at its corner while it is yours to edit: under the
        // pointer a box round it and the pencil lit.
        let edits = can_edit && !editing && !loading;
        const DESCRIPTION: &str = "overview-description-box";
        let description = div()
            .relative()
            .group(DESCRIPTION)
            .max_w(px(READ_MAX))
            // The pencil's height under one line.
            .when(edits, |s| {
                s.min_h(px(32.)).child(
                    div()
                        .absolute()
                        .left(px(-12.))
                        .right(px(-12.))
                        .top(px(-10.))
                        .bottom(px(-10.))
                        .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
                        .border_1()
                        .border_color(theme::border())
                        .bg(theme::card())
                        .invisible()
                        .group_hover(DESCRIPTION, |s| s.visible()),
                )
            })
            .text_size(px(14.))
            .line_height(px(22.))
            .text_color(theme::body())
            .child(description)
            .children(edits.then(|| {
                let show = look.show.clone();
                artoo_ui_kit::components::icon_button(
                    "overview-description-edit",
                    "pencil",
                    artoo_ui_kit::components::Size::Bar,
                )
                .absolute()
                .top(px(-4.))
                .right(px(-7.))
                .group_hover(DESCRIPTION, |s| s.bg(theme::overlay(7)))
                .tip_two("Edit the description", "or click in it")
                .on_click(move |_: &ClickEvent, _, cx| show(Act::EditDescription, cx))
            }));
        let main = div()
            .px(px(40.))
            .pt(px(28.))
            .pb(px(28.))
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(head)
            .children(under)
            .child(description)
            // A rule over them, as Design's section has (round 86).
            .child(
                div()
                    .max_w(px(READ_MAX))
                    .pt(px(18.))
                    .border_t_1()
                    .border_color(theme::island_border())
                    .child(discussions),
            );
        island()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(widths.measure("overview"))
                    .child(
                        div()
                            .id("overview")
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.page.scroll)
                            .when(moving, |s| s.child(frames()))
                            .child(main),
                    )
                    .children(side.map(|side| self.side_column(side))),
            )
            .into_any_element()
    }

    /// The facts beside the page stay while it scrolls; longer than the window they scroll by themselves (the owner,
    /// 2026-12-29). Where they all show, the wheel over them scrolls the page.
    fn side_column(&self, side: AnyElement) -> AnyElement {
        let (page, own) = (self.page.scroll.clone(), self.page.side_scroll.clone());
        div()
            .id("overview-side")
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.page.side_scroll)
            .on_scroll_wheel(move |e: &gpui::ScrollWheelEvent, window, _| {
                if own.max_offset().y > gpui::px(0.) {
                    return;
                }
                let by = e.delta.pixel_delta(window.line_height()).y;
                let at = page.offset();
                let y = (at.y + by).clamp(-page.max_offset().y, gpui::px(0.));
                if y != at.y {
                    page.set_offset(gpui::point(at.x, y));
                    window.refresh();
                }
            })
            .border_l_1()
            .border_color(theme::island_border())
            .child(side)
            .into_any_element()
    }

    /// Overview's head (Design round 86): the title; whose it is, how many commits, from where into what; then its
    /// facts as pills — its state, the approvals, the files you viewed, the version.
    fn overview_head(
        &self,
        m: &Mr,
        title: Title,
        edit: Option<Acts>,
        facts: &Facts,
        editor: Option<&str>,
        acts: &Acts,
    ) -> Div {
        let mine = self.login.as_deref().is_some_and(|me| me == m.author_login);
        let author = if mine { "You" } else { m.author.as_str() };
        let commits = self.size_of(m.iid).map_or(facts.commits, |size| size.3);
        let verb = match (m.state, mine) {
            (MrState::Opened, true) => "want to merge",
            (MrState::Opened, false) => "wants to merge",
            (MrState::Closed, _) => "wanted to merge",
            // Merged, as Design's round 87 B1: who opened it; the line under says into what.
            (MrState::Merged, _) => "opened it,",
        };
        let merged = m.state == MrState::Merged;
        let said = match commits {
            0 => format!("{verb} from"),
            n => format!("{verb} {} from", plural(n, "commit")),
        };
        let summary = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .text_color(theme::muted())
            .child(discussion::avatar(&m.author, mine, 18.))
            .child(
                div()
                    .ml(px(2.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::body())
                    .child(author.to_owned()),
            )
            .child(said)
            .child(hover::ref_chip(
                ("overview-source", m.iid as usize),
                Some("branch"),
                m.source.clone(),
                true,
            ))
            .when(!merged, |s| {
                let chip = hover::ref_chip(
                    ("overview-target", m.iid as usize),
                    None,
                    m.target.clone(),
                    false,
                );
                // Yours to change: a press picks another branch, its list dropped from the chip.
                s.child("into").child(match edit.clone() {
                    Some(show) => {
                        let at: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>> = Rc::default();
                        let drawn = at.clone();
                        chip.relative()
                            .child(
                                gpui::canvas(move |b, _, _| drawn.set(Some(b)), |_, _, _, _| {})
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full(),
                            )
                            .child(
                                icons::icon("chevron-down")
                                    .flex_none()
                                    .size(px(12.))
                                    .text_color(theme::muted()),
                            )
                            .id("overview-target-change")
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover()))
                            .tip("Change the target branch")
                            .on_click(move |_: &ClickEvent, _, cx| {
                                if let Some(at) = at.get() {
                                    show(Act::ChangeTarget(at), cx)
                                }
                            })
                            .into_any_element()
                    }
                    None => chip.into_any_element(),
                })
            });
        let pill = artoo_ui_kit::components::pill;
        let glyph =
            |name: &'static str, color: Rgba| icons::icon(name).size(px(14.)).text_color(color);
        let mut pills = div()
            .mt(px(4.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(state_pill(m, edit.clone()))
            .children(self.clash_pill(m, editor, acts));
        if let Some(a) = &self.approvals {
            let words = if a.required > 0 {
                let done = a.required - a.left.min(a.required);
                Some(format!("{done} of {} approvals", a.required))
            } else if !a.by.is_empty() {
                Some(format!("{} approved", a.by.len()))
            } else {
                None
            };
            if let Some(words) = words {
                let tip = match a.by.is_empty() {
                    true => "Approvals".to_owned(),
                    false => format!("Approved by {}", a.by.join(", ")),
                };
                pills = pills.child(
                    pill("overview-approvals")
                        .when(self.approval_waits(), |s| s.opacity(FADED))
                        .child(glyph("circle-check", theme::muted()))
                        .child(words)
                        .tip(tip),
                );
            }
        }
        // Your own marks, not the team's state (#190); a tint where they will stand while the diff is read.
        match facts.reviewed {
            // Your own draft is not read by you: nothing until you mark a file.
            Some((0, _)) if mine && m.draft => {}
            Some((done, total)) => {
                pills = pills.child(
                    pill("overview-reviewed")
                        .child(glyph("eye", theme::muted()))
                        .child(format!("{done} of {total} viewed"))
                        .tip("Files you viewed"),
                )
            }
            None if facts.diff_reading => {
                pills = pills.child(
                    pill("overview-reviewed")
                        .child(glyph("eye", theme::muted()))
                        .child(fresh::tint(px(56.).into(), 10.)),
                )
            }
            None => {}
        }
        if facts.versions != "\u{2014}" {
            let latest = (self.versions.as_ref())
                .filter(|(iid, _)| *iid == m.iid)
                .and_then(|(_, list)| list.last())
                .map(|v| v.time)
                .filter(|t| *t > 0);
            let words = match latest {
                Some(time) => format!("{} \u{b7} {}", facts.versions, format::when_word(time)),
                None => facts.versions.clone(),
            };
            let said = match facts.versions.split_once(" \u{2192} ") {
                Some((at, latest)) => format!("You viewed {at}; the latest is {latest}"),
                None => format!("The latest version is {}", facts.versions),
            };
            pills = pills.child(
                pill("overview-versions")
                    .child(glyph("layers", theme::muted()))
                    .child(words)
                    .tip(format!("{said} \u{b7} {}", plural(facts.commits, "commit"))),
            );
        }
        div()
            .max_w(px(READ_MAX))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(title_row(title, edit))
            .child(summary)
            // Merged: into what, by whom, when and its commit.
            .children((m.state == MrState::Merged).then(|| {
                let gone = self.rows.preview(m.iid).is_some_and(|p| p.gone);
                crate::list::merged_line(m, mine, gone)
            }))
            .child(pills)
    }

    /// Who reviews, with where each stands: those asked, then whoever approved or asked for changes without being
    /// asked (GitHub drops an approving reviewer from the asked ones).
    pub(crate) fn reviewers_of(&self, d: &Details) -> Vec<ReviewerSeen> {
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

    /// The version `name` approved and the newest, when a newer one came after it.
    fn approved_version(&self, name: &str) -> Option<(usize, usize)> {
        let approvals = self.approvals.as_ref()?;
        let at = approvals.by.iter().position(|n| n == name)?;
        let at = approvals.at.get(at).copied().filter(|at| *at > 0)?;
        let (_, versions) =
            (self.versions.as_ref()).filter(|(iid, _)| self.current == Some(*iid))?;
        older_version(at, versions)
    }

    /// Overview's facts (Design round 86): who reviews and where each stands, the pipeline in a line, the labels, the
    /// milestone and the size, each a section under a small head. `beside`: a column 300 px wide behind a rule at the
    /// page's right; else a band under the head, its sections side by side.
    fn overview_props(
        &self,
        m: &Mr,
        d: &Details,
        facts: &Facts,
        beside: bool,
        show: &Acts,
    ) -> AnyElement {
        // Yours to change (the owner, 2026-12-30): a pencil at the head's end, and a fact it has none of is there to be
        // given one.
        let edits = d.can_edit && m.state == MrState::Opened;
        let section = |title: &'static str, body: Div| {
            let of = match title {
                "Reviewers" => Some(PickOf::Reviewers),
                "Labels" => Some(PickOf::Labels),
                "Milestone" => Some(PickOf::Milestone),
                _ => None,
            };
            let pencil = of.filter(|_| edits).map(|of| {
                let show = show.clone();
                artoo_ui_kit::components::icon_button(
                    ("overview-pick", of as usize),
                    "pencil",
                    artoo_ui_kit::components::Size::Inner,
                )
                .ml_auto()
                .tip(match of {
                    PickOf::Reviewers => "Change who reviews",
                    PickOf::Labels => "Change the labels",
                    PickOf::Milestone => "Change the milestone",
                })
                .on_click(move |e: &ClickEvent, _, cx| show(Act::PickFact(of, e.position()), cx))
            });
            div()
                .py(px(14.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(20.))
                        .text_size(px(12.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::muted())
                        .child(title)
                        .children(pencil),
                )
                .child(
                    body.text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(theme::body()),
                )
        };
        let line = || div().flex().items_center().gap(px(8.)).min_w_0();
        let end = |words: String, color: Rgba| {
            div()
                .ml_auto()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(color)
                // No words: what the caller puts in it alone, no gap before it.
                .when(!words.is_empty(), |d| d.child(words))
        };
        let none = |words: &'static str| div().text_color(theme::faint()).child(words);
        let mut sections: Vec<Div> = Vec::new();
        // Who approved first, then who asked for changes, then who is still to answer (Design round 86).
        let mut reviewers = self.reviewers_of(d);
        reviewers.sort_by_key(|r| match r.said {
            "approved" => 0,
            "requested changes" => 1,
            _ => 2,
        });
        if !reviewers.is_empty() {
            let me = self.login.as_deref();
            sections.push(section(
                "Reviewers",
                div().flex().flex_col().gap(px(6.)).children(
                    reviewers.into_iter().enumerate().map(|(ix, r)| {
                        let (word, color) = match r.said {
                            "approved" => ("Approved", theme::added()),
                            "requested changes" => ("Changes requested", theme::attention_text()),
                            _ => ("Waiting", theme::muted()),
                        };
                        let mine = me.is_some() && r.login.as_deref() == me;
                        // An approval of a version since replaced says which, and asks again (Design round 96, W4).
                        let old = (r.said == "approved" && m.state == MrState::Opened)
                            .then(|| self.approved_version(&r.name))
                            .flatten();
                        let (word, color) = match old {
                            Some((at, _)) => (format!("Approved v{at}"), theme::muted()),
                            None => (word.to_owned(), color),
                        };
                        let again = old.filter(|_| !mine).and_then(|(_, latest)| {
                            let login = r.login.clone().or_else(|| self.login_of(&r.name))?;
                            let show = show.clone();
                            Some(
                                artoo_ui_kit::components::icon_button(
                                    ("ask-again", ix),
                                    "refresh",
                                    artoo_ui_kit::components::Size::Inner,
                                )
                                .tip(format!("Ask to review v{latest}"))
                                .on_click(
                                    move |_: &ClickEvent, _, cx| {
                                        show(Act::AskAgain(login.clone()), cx)
                                    },
                                ),
                            )
                        });
                        line()
                            .child(discussion::avatar(&r.name, mine, 18.))
                            .child(hover::cut(("overview-reviewer", ix), r.name.clone()).min_w_0())
                            // The check before the word (the owner, 2026-12-19).
                            .child(
                                end(String::new(), color)
                                    .children((r.said == "approved").then(|| {
                                        icons::icon("check").size(px(13.)).text_color(color)
                                    }))
                                    .child(word)
                                    .children(again),
                            )
                    }),
                ),
            ));
        } else if edits {
            sections.push(section("Reviewers", none("No one asked yet")));
        }
        if let Some(p) = &self.pipeline {
            let jobs = (self.jobs.as_ref())
                .filter(|(iid, _)| *iid == m.iid)
                .map(|(_, jobs)| jobs.as_slice())
                .unwrap_or_default();
            // One line (the owner, 2026-12-24): how it went and of how many jobs; the jobs are the Pipelines window's,
            // which a click opens.
            let (icon, color) = match p.status.as_str() {
                "running" => ("loader", theme::warning()),
                _ => pipeline_icon(p),
            };
            let of = match (&p.progress, jobs.len()) {
                (Some(g), _) if p.status == "running" => format!("{} of {}", g.done, g.total),
                (_, 0) => String::new(),
                (_, n) => plural(n, "job"),
            };
            let url = p.url.clone();
            let body = div().child(
                line()
                    .id("overview-run")
                    .child(
                        icons::icon(icon)
                            .flex_none()
                            .size(px(14.))
                            .text_color(color),
                    )
                    .child(hover::cut("overview-run-word", run_word(p)).min_w_0())
                    .child(end(of, theme::muted()))
                    .when(!url.is_empty(), |s| {
                        s.cursor_pointer()
                            .on_click(to_runs(url, show))
                            .tip("Show its jobs")
                    }),
            );
            sections.push(section("Pipeline", body));
        }
        if !d.labels.is_empty() {
            sections.push(section(
                "Labels",
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        (d.labels.iter()).map(|l| artoo_ui_kit::components::tag(l.name.clone())),
                    ),
            ));
        } else if edits {
            sections.push(section("Labels", none("None")));
        }
        // Its due date in its hover, as Design has it.
        if let Some((title, due)) = &d.milestone {
            let tip = match due {
                Some(due) => format!("Milestone {title} \u{b7} due {due}"),
                None => format!("Milestone {title}"),
            };
            sections.push(section(
                "Milestone",
                div().child(
                    line()
                        .id("overview-milestone")
                        .child(icons::icon("flag").size(px(14.)).text_color(theme::muted()))
                        .child(title.clone())
                        .tip(tip),
                ),
            ));
        } else if edits {
            sections.push(section("Milestone", none("None")));
        }
        let size = self.size_of(m.iid);
        if size.is_some() || facts.commits > 0 {
            let mut body = div().flex().flex_wrap().items_center().gap(px(8.));
            if let Some((files, added, removed, _)) = size {
                body = body
                    .child(
                        icons::icon("files")
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .child(plural(files, "file"))
                    .child(div().text_color(theme::added()).child(format!("+{added}")))
                    .child(
                        div()
                            .text_color(theme::removed())
                            .child(format!("\u{2212}{removed}")),
                    )
                    .child(div().text_color(theme::faint()).child("\u{b7}"));
            }
            let commits = size.map_or(facts.commits, |size| size.3);
            sections.push(section("Changes", body.child(plural(commits, "commit"))));
        }
        let count = sections.len();
        match beside {
            true => div()
                .w(px(300.))
                .flex_none()
                .px(px(16.))
                .py(px(4.))
                .flex()
                .flex_col()
                .children(sections.into_iter().enumerate().map(|(ix, s)| {
                    s.when(ix + 1 < count, |s| {
                        s.border_b_1().border_color(theme::island_border())
                    })
                }))
                .into_any_element(),
            false => div()
                .max_w(px(READ_MAX))
                .border_t_1()
                .border_b_1()
                .border_color(theme::island_border())
                .flex()
                .flex_wrap()
                .gap_x(px(32.))
                .children(sections.into_iter().map(|s| s.w(px(220.))))
                .into_any_element(),
        }
    }

    /// A request's identity in words, for a long hover: its number and title, whose it is and
    /// where it merges, its state, when it was opened and updated, who reviews it.
    pub fn request_tip(&self, iid: u64) -> Option<String> {
        let m = self.find(iid)?;
        let mut lines = vec![
            format!(
                "{} {}",
                words::number(iid),
                artoo_core::emoji::shown(&m.title)
            ),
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

/// The number of the version `at` fell on and the newest's, when they are not one.
fn older_version(at: i64, versions: &[artoo_core::git::Version]) -> Option<(usize, usize)> {
    let latest = versions.last()?.number;
    let on = (versions.iter().rev().find(|v| v.time <= at))
        .or(versions.first())?
        .number;
    (on < latest).then_some((on, latest))
}

/// The request's state, always the first of the head's pills (Design round 86), in its own colour (`state::mark`);
/// yours to change, a click offers Mark as ready or as a draft.
fn state_pill(m: &Mr, edit: Option<Acts>) -> gpui::Stateful<Div> {
    let pill = crate::state::mark(m, artoo_ui_kit::tokens::CONTROL_HEIGHT).id("overview-state");
    match edit.filter(|_| m.state == MrState::Opened) {
        Some(show) => pill
            .cursor_pointer()
            .tip(if m.draft {
                "Mark as ready"
            } else {
                "Mark as a draft"
            })
            .on_click(move |e: &ClickEvent, _, cx| show(Act::StateMenu(e.position()), cx)),
        None => pill.tip("State"),
    }
}

/// A pipeline in its pill's words: `Failed at lint`, `Pipeline passed`, `Pipeline running`.
pub(crate) fn pipeline_pill_word(p: &artoo_hosts_api::Pipeline) -> String {
    match p.status.as_str() {
        "failed" => match p.failed.first() {
            Some((job, _)) => format!("Failed at {job}"),
            None => "Failed".to_owned(),
        },
        "success" => "Pipeline passed".to_owned(),
        "running" => "Pipeline running".to_owned(),
        _ => capital(&pipeline_word(p).1),
    }
}

/// The same under a head that says Pipeline already: `Passed`, `Failed at lint +1`.
fn run_word(p: &artoo_hosts_api::Pipeline) -> String {
    match (p.status.as_str(), p.failed.len()) {
        ("success", _) => "Passed".to_owned(),
        ("running", _) => "Running".to_owned(),
        ("failed", n) if n > 1 => format!("{} +{}", pipeline_pill_word(p), n - 1),
        _ => pipeline_pill_word(p),
    }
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
                .bg(theme::card())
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

/// A click on a pipeline or a job: the Pipelines window, where it is retried, canceled or started; ⌘/Ctrl-clicked its
/// page `url` on the host.
fn to_runs(
    url: String,
    show: &Acts,
) -> impl Fn(&ClickEvent, &mut gpui::Window, &mut App) + 'static {
    let show = show.clone();
    move |e, _, cx| match e.modifiers().secondary() {
        true => cx.open_url(&url),
        false => show(Act::GoFix(artoo_requests_api::Fix::Page(url.clone())), cx),
    }
}

/// The title as Overview has it: its words, or the field it is edited in.
enum Title {
    Words(AnyElement),
    Field(AnyElement),
}

/// The title with the request's state after it. Where you may edit it (`edit`): a pencil beside the words under
/// the pointer, or a double click, edits it where it stands, and the state is a control — `Draft ▾`.
fn title_row(title: Title, edit: Option<Acts>) -> Div {
    // On as many lines as it takes, never cut (the owner, 2026-12-24); the pencil by its first.
    let row = div().flex().items_start().gap(px(10.));
    let size = |d: Div| d.text_size(px(TITLE)).font_weight(FontWeight::SEMIBOLD);
    let words = match title {
        Title::Field(field) => {
            return row
                .child(size(div().flex_1().min_w_0().flex().line_height(px(30.))).child(field));
        }
        Title::Words(words) => words,
    };
    let words = div()
        .id("overview-title")
        .min_w_0()
        .child(words)
        .text_size(px(TITLE))
        .line_height(px(30.))
        .font_weight(FontWeight::SEMIBOLD);
    let Some(show) = edit else {
        return row.child(words);
    };
    let (twice, pencil) = (show.clone(), show);
    row.group("overview-title-row")
        .child(words.on_click(move |e: &ClickEvent, _, cx| {
            if e.click_count() == 2 {
                twice(Act::EditTitle, cx)
            }
        }))
        .child(
            artoo_ui_kit::components::icon_button(
                "overview-title-edit",
                "pencil",
                artoo_ui_kit::components::Size::Row,
            )
            .invisible()
            .group_hover("overview-title-row", |s| s.visible())
            .tip("Edit the title  ·  double-click")
            .on_click(move |_: &ClickEvent, _, cx| pencil(Act::EditTitle, cx)),
        )
}

/// A paragraph of the description (#241): + beside it, shown under the pointer, for a note to the agent; while
/// `note` is written under it, the paragraph is on the agent's tint (The Design's `.ow-para`, `.ow-plus`).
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
                .ml(px(-34.))
                .pl(px(34.))
                .when(on, |s| {
                    s.child(
                        div()
                            .absolute()
                            .left(px(24.))
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .rounded(px(6.))
                            .bg(theme::tint(theme::T::Agent, 6)),
                    )
                })
                .child(drawn)
                .child(
                    div()
                        .id(("overview-para-add", k as usize))
                        .absolute()
                        .left_0()
                        .top_0()
                        .size(px(22.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme::tint(theme::T::Agent, 10))
                        .hover(|s| s.bg(theme::tint(theme::T::Agent, 16)))
                        .cursor_pointer()
                        .when(!on, |s| s.invisible().group_hover(group, |s| s.visible()))
                        .child(icons::icon("plus").size(px(13.)).text_color(theme::agent()))
                        .tip("A note for your agent on this paragraph")
                        .on_click(move |_: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            show(Act::ParagraphNote(k), cx)
                        }),
                ),
        )
        .children(note)
        .into_any_element()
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
