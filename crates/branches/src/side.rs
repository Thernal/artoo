//! The history's sections of the side panel (#49): the versions, newest first, the commits' list and a commit's
//! row, the chips on the Commits label and a comparison's commits. The tab draws the panel around them; a click
//! asks it an `Act`.

use crate::card::{CommitCard, deco_tags};
use crate::compare::CompareCommits;
use crate::find::summary_text;
use crate::history::{Act, Acts, History, Selection};
use artoo_core::git::WebRemote;
use artoo_ui_kit::controls::skeleton;
use artoo_ui_kit::controls::{badge_look, section_chip, tag};
use artoo_ui_kit::format::{self, plural};
use artoo_ui_kit::hover::{self, CutInTip, Hover, RowTip};
use artoo_ui_kit::room::{Room, Widths};
use artoo_ui_kit::{icons, px, row, theme};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Stateful,
    UniformList, div, prelude::*, uniform_list,
};

/// Rows of a comparison's commits before they scroll.
const COMPARE_ROWS: usize = 8;
/// A version's row.
const VERSION_ROW: f32 = 28.;
/// A row's height in a comparison's commits, as the history's: two lines (Design round 89, B2), 2 between two.
const COMPARE_ROW: f32 = crate::panel::COMMIT_ROW + 2.;

/// The versions, newest first, for the side panel's Versions section; those from `new_from` on arrived since the
/// user last looked, `read` the one you read when a push came after it (#187).
pub fn version_rows(h: &History, new_from: Option<usize>, read: Option<usize>, acts: &Acts) -> Div {
    let latest = h.versions.len() - 1;
    let (from, to) = match h.selection {
        Selection::Versions { from, to } => (Some(from), Some(to)),
        _ => (None, None),
    };
    // What changed since the version you read: its two ends say what they are, not from and to (Design A1).
    let since = read.is_some() && from == read && to == Some(latest);
    // All changes is the latest version whole: its row lit (The Design's 13 and 14, `.crow.on`).
    let all = matches!(h.selection, Selection::None);
    // The Design's `.cs-sec`: its rows 2 apart.
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children(h.versions.iter().enumerate().rev().map(|(ix, v)| {
            let role = if since {
                None
            } else if Some(ix) == from {
                Some("from")
            } else if Some(ix) == to {
                Some("to")
            } else {
                None
            };
            // In a since-view the row picked is the one it ends at; the other says `you read`.
            let chosen = role.is_some() || (since && Some(ix) == to) || (all && ix == latest);
            let kind = match format::reason(&v.reason) {
                "fetch" => "fetched",
                "unknown" => "version",
                k => k,
            };
            let mut detail: Vec<String> = Vec::new();
            match ix.checked_sub(1).and_then(|p| h.versions.get(p)) {
                None => detail.push(plural(v.commits, "commit")),
                Some(prev) => {
                    if prev.base != v.base {
                        detail.push(format!(
                            "onto {}",
                            v.base.map(format::short).unwrap_or_default()
                        ));
                    }
                    detail.push(match v.commits.cmp(&prev.commits) {
                        std::cmp::Ordering::Greater => {
                            format!("+{}", plural(v.commits - prev.commits, "commit"))
                        }
                        std::cmp::Ordering::Less => {
                            format!("−{}", plural(prev.commits - v.commits, "commit"))
                        }
                        std::cmp::Ordering::Equal => {
                            format!("same {}", plural(v.commits, "commit"))
                        }
                    });
                }
            }
            let acts = acts.clone();
            let item = row(("version", ix), chosen)
                // A long hover (#53): what the row does not say (#202) — who pushed it, exactly when, its tip,
                // what moved the branch when it says more than the row's word, and how it differs from the last.
                .row_tip(chosen, {
                    let mut tip = vec![
                        v.author.clone(),
                        hover::full_date(v.time),
                        format::short(v.tip),
                    ];
                    if !v.reason.is_empty() && v.reason != kind {
                        tip.push(v.reason.clone());
                    }
                    tip.extend(detail);
                    tip.join(" · ")
                })
                .h(px(VERSION_ROW))
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .w(px(22.))
                        .font_weight(FontWeight::MEDIUM)
                        // The body's ink, as Design's `.crow .vid`: the row's lit fill says which is chosen.
                        .text_color(theme::text())
                        .child(format!("v{}", v.number)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .cut_in_tip()
                        // One ink, as The Design's `.crow .nl`: `push · today`.
                        .child(format!("{kind} · {}", format::when_word(v.time))),
                )
                .children(role.map(|r| tag(r, theme::accent())))
                .when(ix == latest && role.is_none(), |s| {
                    // A quiet badge (Design's `bdg('latest', 'info xs')`).
                    s.child(badge_look("latest", None).text_color(theme::body()))
                })
                .when(Some(ix) == read && role.is_none(), |s| {
                    s.child(you_viewed())
                })
                .when(new_from.is_some_and(|from| ix >= from), |s| {
                    s.child(tag("new", theme::accent()))
                })
                .on_click(move |event: &ClickEvent, _, cx| {
                    let more = event.modifiers().secondary();
                    acts(Act::Version { ix, more }, cx)
                });
            div().w_full().px(px(8.)).child(item)
        }))
}

/// `you viewed` on the version you read: an accent pill (Design round 87, D1).
fn you_viewed() -> Div {
    div()
        .flex_none()
        .h(px(22.))
        .px(px(7.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .bg(theme::tint(theme::T::Accent, 18))
        .text_size(px(11.))
        .text_color(theme::accent_text().blend(theme::overlay(50)))
        .child("you viewed")
}

impl History {
    /// What the Commits section shows under its field: the commits found (all while nothing is searched), a
    /// skeleton while the branch is read, or the words when nothing matches, older history read on for it (#25).
    /// A row has the parts the list's width leaves it (`widths`, measured as `side-commits` where the section is
    /// drawn); its card links to its page on `web`.
    pub fn render_commits(
        &self,
        widths: Widths,
        web: Option<WebRemote>,
        acts: Acts,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.find.shown.as_ref().is_some_and(Vec::is_empty) {
            self.want_older(cx);
            return crate::find::no_match(self).into_any_element();
        }
        if self.commits.is_empty() && self.task.is_some() {
            // The branch's commits are being read.
            return div()
                .px(px(14.))
                .py(px(10.))
                .child(skeleton("commits-loading", 5))
                .into_any_element();
        }
        uniform_list(
            "commits",
            self.commit_rows(),
            cx.processor(move |h, range: std::ops::Range<usize>, _, cx| {
                // Near the end: the next page of history (#25).
                if range.end + 100 >= h.commit_rows() {
                    h.want_older(cx);
                }
                // Its anatomy (#79): the parts its list has room for.
                let room = widths.room("side-commits");
                range
                    .map(|row| {
                        let ix = h.commit_at(row);
                        let card = h.commits.get(ix).map(|c| h.card(c.clone(), web.as_ref()));
                        commit_row(h, ix, room, card, &acts)
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.commit_scroll)
        .flex_1()
        .pb(px(6.))
        .into_any_element()
    }

    /// A comparison's own commits (#21), a row each — its card linking to its page on `web` —, as many as there
    /// are room for before the list scrolls; `None` until they are read. `newest` lights the newest: a request being
    /// written starts from it (Design round 71).
    pub fn render_compare_commits(
        &self,
        newest: bool,
        whole: bool,
        web: Option<WebRemote>,
        acts: Acts,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let n = self.compare.as_ref()?.list.as_ref()?.len();
        let list = uniform_list(
            "compare-commits",
            n,
            cx.processor(move |h, range: std::ops::Range<usize>, _, _| {
                let compare = h.compare.as_ref();
                range
                    .map(|ix| {
                        let card = compare
                            .and_then(|c| c.list.as_ref()?.get(ix))
                            .map(|info| h.card(info.clone(), web.as_ref()));
                        compare_row(compare, ix, newest && ix == 0, card, &acts)
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.compare_scroll);
        Some(compare_commits(list, n, whole))
    }

    /// A page more of history read once this frame is drawn, unless one is on its way or none is left.
    pub fn want_older(&self, cx: &mut Context<Self>) {
        if self.older.as_ref().is_none_or(|o| o.task.is_some()) {
            return;
        }
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            this.update(cx, |h, cx| h.read_older(cx)).ok();
        });
    }
}

/// Commit `ix`'s row in the Commits section, the parts `room` leaves it; `card` on a long hover.
pub fn commit_row(
    h: &History,
    ix: usize,
    room: Room,
    card: Option<CommitCard>,
    acts: &Acts,
) -> Div {
    let commit = &h.commits[ix];
    let selected = h.selection == Selection::Commit(ix);
    // In a run picked as one diff (round 72 B1): lit in the added colour with its edge, the run one block.
    let picked = matches!(h.selection, Selection::Commits { newest, oldest } if (newest..=oldest).contains(&ix));
    // Its anatomy (#79): the title and sha always; who and when while the panel has 260 px;
    // its labels under 360 px leave first. Its card holds them all.
    let (menu, pick) = (acts.clone(), acts.clone());
    let item = row(("commit", ix), selected || picked)
        // The keys on it: Design's focus ring inside its edge, until the pointer moves.
        .when(
            selected && artoo_ui_kit::focus::ringed(artoo_ui_kit::focus::COMMITS),
            artoo_ui_kit::components::focus_ring,
        )
        .when(picked, |s| {
            let Selection::Commits { newest, oldest } = h.selection else {
                return s;
            };
            // One block: its corners at its two ends, a line down its side.
            let (top, bottom) = (ix == newest, ix == oldest);
            let corner = |on: bool| px(if on { artoo_ui_kit::ROW_RADIUS } else { 0. });
            s.relative()
                .rounded_none()
                .rounded_t(corner(top))
                .rounded_b(corner(bottom))
                .bg(theme::tint(theme::T::Success, 8))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_tl(corner(top))
                        .rounded_bl(corner(bottom))
                        .border_l_2()
                        .border_color(theme::added()),
                )
        })
        // Its card on a long hover; F1 opens its whole message (#184).
        .row_whole(selected, artoo_core::emoji::shown(commit.message.trim()))
        .h(px(crate::panel::COMMIT_ROW))
        .flex_col()
        .items_start()
        .justify_center()
        .gap(px(1.))
        // Two lines as Design's (round 89): the message and when, how much of it you viewed beside; the SHA, its
        // labels and who.
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(selected || picked, |s| s.font_weight(FontWeight::MEDIUM))
                        .when(!selected && !picked, |s| s.text_color(theme::body()))
                        .cut_in_tip()
                        .child(summary_text(
                            artoo_core::emoji::shown(&commit.summary).into(),
                            h.find.query.words(),
                        )),
                )
                .when(room.second(), |s| {
                    // How much of it you viewed (#209).
                    s.children(
                        h.viewed
                            .get(&commit.id)
                            .and_then(|&(done, total)| viewed_word(done, total)),
                    )
                    .child(
                        format::time_cell(commit.time)
                            .text_size(px(12.))
                            .text_color(theme::faint()),
                    )
                }),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(12.))
                .text_color(theme::faint())
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::code_font())
                        .text_size(px(11.5))
                        .text_color(theme::muted())
                        .child(format::short(commit.id)),
                )
                .when(room.third(), |s| {
                    s.child(
                        div().flex().min_w_0().flex_shrink(1.).gap_2().children(
                            h.decor
                                .get(&commit.id)
                                // The first label and "+N" for the rest; the card names them all.
                                .map(|d| deco_tags(d))
                                .unwrap_or_default(),
                        ),
                    )
                })
                // A branch of one's own still has commits by others under it. The labels give
                // way first; the card has the whole name.
                .when(room.second(), |s| {
                    s.child(
                        div()
                            .flex_none()
                            .max_w(px(160.))
                            .cut_in_tip()
                            .child(commit.author.clone()),
                    )
                }),
        )
        .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
            menu(
                Act::CommitMenu {
                    ix,
                    at: event.position,
                },
                cx,
            )
        })
        .on_click(move |_, _, cx| pick(Act::Commit(ix), cx));
    // A long hover: the commit's card (#53) — its whole message start, author, date, id, labels.
    let item = match card {
        Some(card) => {
            let card = std::rc::Rc::new(card);
            item.card(move |_, cx| CommitCard::show(&card, cx))
        }
        None => item,
    };
    div()
        .w_full()
        .h(px(crate::panel::COMMIT_ROW + 2.))
        .px(px(8.))
        .pb(px(2.))
        .child(item)
}

/// What a commit's row says of how much of it you viewed (#209): an eye and `1/3`, a tick when every file is, its
/// sentence the tooltip; nothing before the first.
pub fn viewed_word(done: usize, total: usize) -> Option<gpui::Stateful<Div>> {
    (done > 0 && total > 0).then(|| {
        let all = done >= total;
        let cell = div()
            .id("commit-viewed")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(3.))
            .whitespace_nowrap();
        if all {
            cell.text_color(theme::muted())
                .child(icons::icon("check").size(px(13.)))
                .tip("Every file of this commit viewed")
        } else {
            cell.text_color(theme::muted())
                .child(icons::icon("eye").size(px(13.)))
                .child(format!("{done}/{total}"))
                .tip(format!("{done} of {total} files of this commit viewed"))
        }
    })
}

/// A comparison's commits (#21, B): its `n` rows in `list`, at most `COMPARE_ROWS` before it scrolls or,
/// `whole`, all the room there is, and how they are picked.
pub fn compare_commits(list: UniformList, n: usize, whole: bool) -> Div {
    let rows = div().flex().flex_col();
    if whole {
        return rows
            .flex_1()
            .min_h_0()
            .child(list.flex_1().min_h_0().pb(px(6.)));
    }
    rows.child(list.h(px(n.min(COMPARE_ROWS) as f32 * COMPARE_ROW)))
}

/// Commit `ix` of the comparison's commits `c`: its id, subject and age, `card` on a long hover; `lit` beside those picked.
pub fn compare_row(
    c: Option<&CompareCommits>,
    ix: usize,
    lit: bool,
    card: Option<CommitCard>,
    acts: &Acts,
) -> AnyElement {
    let Some((c, info)) = c.and_then(|c| Some((c, c.list.as_ref()?.get(ix)?))) else {
        return div().h(px(COMPARE_ROW)).into_any_element();
    };
    let picked = c
        .picked
        .is_some_and(|(newest, oldest)| (newest..=oldest).contains(&ix));
    let acts = acts.clone();
    // Two lines as a branch's commits (Design round 89, B2): its message and when, its SHA and who; what a click does
    // in its tooltip while it has no card.
    let on = picked || lit;
    let item = row(("compare-commit", ix), on)
        .when(
            picked && artoo_ui_kit::focus::ringed(artoo_ui_kit::focus::COMMITS),
            artoo_ui_kit::components::focus_ring,
        )
        .h(px(COMPARE_ROW - 2.))
        .flex_col()
        .items_start()
        .justify_center()
        .gap(px(2.))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(on, |s| s.font_weight(FontWeight::MEDIUM))
                        .when(!on, |s| s.text_color(theme::body()))
                        .cut_in_tip()
                        .child(artoo_core::emoji::shown(&info.summary)),
                )
                .child(
                    format::time_cell(info.time)
                        .text_size(px(12.))
                        .text_color(theme::faint()),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(12.))
                .text_color(theme::faint())
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::code_font())
                        .text_size(px(11.5))
                        .text_color(theme::muted())
                        .child(format::short(info.id)),
                )
                .child(
                    hover::cut(("compare-commit-author", ix), info.author.clone())
                        .flex_1()
                        .min_w_0(),
                ),
        )
        .on_click(move |e: &ClickEvent, _, cx| {
            let span = e.modifiers().shift;
            acts(Act::PickCompare { ix, span }, cx)
        });
    let item = match card {
        Some(card) => {
            let card = std::rc::Rc::new(card);
            item.card(move |_, cx| CommitCard::show(&card, cx))
        }
        None => item.tip("Click: this commit alone · ⇧-click: a range"),
    };
    div()
        .w_full()
        .h(px(COMPARE_ROW))
        .px(px(8.))
        .pb(px(2.))
        .child(item)
        .into_any_element()
}

/// The working tree as a chip on the Commits label, its `count` changes; one click opens it.
pub fn working_chip(count: usize, selected: bool, acts: &Acts) -> Option<Stateful<Div>> {
    (count > 0 || selected).then(|| {
        let acts = acts.clone();
        section_chip("working-tree", selected)
            .child("WT")
            .tooltip_show_delay(hover::LONG)
            .tooltip(|_, cx| cx.new(|_| hover::Tip("Working tree against HEAD")).into())
            .child(div().text_color(theme::warning()).child(count.to_string()))
            // In the Commits heading: picking it does not fold the section.
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                acts(Act::WorkingTree, cx)
            })
    })
}

/// The commits' search as a chip on the Commits label, lit while it is open (`on`).
pub fn search_chip(on: bool, acts: &Acts) -> Stateful<Div> {
    let acts = acts.clone();
    section_chip("commit-search", on)
        .px(px(5.))
        .child(icons::icon("search").size(px(15.)).text_color(if on {
            theme::text()
        } else {
            theme::muted()
        }))
        .tooltip_show_delay(hover::LONG)
        .tooltip(|_, cx| cx.new(|_| hover::Tip("Search commits  ⌘⇧F")).into())
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            acts(Act::FindCommits, cx)
        })
}
