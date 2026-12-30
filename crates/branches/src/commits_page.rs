//! A branch's or a request's Commits (#73, #74): its commits, newest first, with the version each came with when it
//! has versions; a branch's as a view with its line over them (`BranchCommits`). One is picked — the one esc came back from, else the newest —, ↑ ↓ or a click pick another, shift
//! and a click a run of them; ↵ or a second click opens one as a level (`Act::Commit`), the run as one diff.

use crate::history::{Act, Acts, History};
use artoo_core::git::Repo;
use artoo_core::route::Route;
use artoo_shell_api::Frame;
use artoo_ui_kit::format;
use artoo_ui_kit::hover::{self, Hover, RowTip};
use artoo_ui_kit::{island, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, MouseButton, MouseDownEvent, Render,
    SharedString, Window, div, prelude::*,
};
use std::rc::{Rc, Weak};

/// Commits whose +/− one read takes; the rest follow in the next.
const STATS_AT_ONCE: usize = 100;

/// A branch's Commits off the main line (#74), a view the tab puts under the branch's bar: its line over its
/// commits.
pub struct BranchCommits {
    history: Entity<History>,
    frame: Weak<dyn Frame>,
    /// The route on screen.
    pub route: Option<Route>,
}

/// The tab's view of it, made with its parts, among its services.
pub fn view(
    history: Entity<History>,
    frame: &Rc<dyn Frame>,
    cx: &mut App,
) -> Entity<BranchCommits> {
    let frame = Rc::downgrade(frame);
    cx.new(|_| BranchCommits {
        history,
        frame,
        route: None,
    })
}

impl Render for BranchCommits {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (Some(frame), Some(route)) = (self.frame.upgrade(), self.route.as_ref()) else {
            return div().flex_1();
        };
        let services = frame.services();
        let line = crate::facts::line_of(&self.history, &services, route, cx)
            .unwrap_or_else(|| div().into_any_element());
        let acts = services.get::<Acts>().unwrap_or_else(|| Rc::new(|_, _| {}));
        crate::panel::fill_viewed(&self.history, &services, true, cx);
        let commits = self
            .history
            .update(cx, |h, cx| h.commits_page(false, &acts, cx));
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(line)
            .child(artoo_ui_kit::pane_rule(false))
            .child(commits)
    }
}

impl History {
    /// The commit picked: the one esc came back from, else the newest.
    pub fn picked(&self) -> Option<usize> {
        let at = self
            .pick
            .and_then(|id| self.commits.iter().position(|c| c.id == id));
        at.or((!self.commits.is_empty()).then_some(0))
    }

    /// The run of commits picked with shift: the newest's index and the oldest's.
    pub fn picked_run(&self) -> Option<(usize, usize)> {
        let at = |id: git2::Oid| self.commits.iter().position(|c| c.id == id);
        let a = at(self.pick?)?;
        let b = at(self.pick_to?)?;
        (a != b).then_some((a.min(b), a.max(b)))
    }

    /// Commit `id` picked, a run to `to` with it: a commit's page or a run's on screen, esc comes back to it.
    pub fn pick_commits(&mut self, id: git2::Oid, to: Option<git2::Oid>) {
        self.pick = Some(id);
        self.pick_to = to;
    }

    /// ↑ ↓: another commit picked, nothing opened.
    pub fn step_pick(&mut self, down: bool) {
        // Listed oldest first, ↓ goes to a newer one.
        let down = down != self.oldest_first;
        let n = self.commits.len();
        let to = match (self.picked(), down) {
            (Some(at), true) => (at + 1).min(n.saturating_sub(1)),
            (Some(at), false) => at.saturating_sub(1),
            (None, _) => return,
        };
        self.pick = self.commits.get(to).map(|c| c.id);
        self.pick_to = None;
        // In view in the page's list (drawn lazily: nothing scrolls it there but this).
        let row = if self.oldest_first { n - 1 - to } else { to };
        (self.page_scroll).scroll_to_item(row, gpui::ScrollStrategy::Nearest);
    }

    /// ⇧↑ ⇧↓: the run's moving end one row on, from the commit picked (where the run began); in view.
    pub fn extend_pick(&mut self, down: bool) {
        let n = self.commits.len();
        let Some(from) = self.picked() else {
            return;
        };
        // The pick kept may be another branch's: the run begins at the one shown as picked.
        self.pick = self.commits.get(from).map(|c| c.id);
        let end = (self.pick_to)
            .and_then(|id| self.commits.iter().position(|c| c.id == id))
            .unwrap_or(from);
        // Listed oldest first, ↓ goes to a newer one.
        let to = if down != self.oldest_first {
            (end + 1).min(n.saturating_sub(1))
        } else {
            end.saturating_sub(1)
        };
        self.pick_to = self.commits.get(to).map(|c| c.id);
        let row = if self.oldest_first { n - 1 - to } else { to };
        (self.page_scroll).scroll_to_item(row, gpui::ScrollStrategy::Nearest);
    }

    /// ⌘A: every commit, one run from the newest to the oldest.
    pub fn pick_all_commits(&mut self) {
        self.pick = self.commits.first().map(|c| c.id);
        self.pick_to = self.commits.last().map(|c| c.id);
    }

    /// Commit `ix` clicked, with shift or not: picked, or the run from the one picked to it. Whether it opens:
    /// clicked again.
    fn click_pick(&mut self, ix: usize, shift: bool, clicks: usize) -> bool {
        let id = self.commits.get(ix).map(|c| c.id);
        if shift {
            self.pick = self
                .picked()
                .and_then(|at| self.commits.get(at).map(|c| c.id));
            self.pick_to = id;
            return false;
        }
        if self.picked() == Some(ix) && clicks > 1 {
            return true;
        }
        self.pick = id;
        self.pick_to = None;
        false
    }

    /// Commit `ix`'s row on the page: picked when it is `picked` or in `run`; a click picks it (with shift a run), a
    /// second opens it. The tooltip holds what the row cuts (#202): its whole message, its why, who, exactly when.
    fn page_row(
        &self,
        ix: usize,
        picked: Option<usize>,
        run: Option<(usize, usize)>,
        acts: &Acts,
        this: gpui::WeakEntity<History>,
    ) -> gpui::Stateful<gpui::Div> {
        let Some(c) = self.commits.get(ix) else {
            return commit_row(("request-commit", ix), false);
        };
        let selected = match run {
            Some((newest, oldest)) => (newest..=oldest).contains(&ix),
            None => picked == Some(ix),
        };
        let (menu, open) = (acts.clone(), acts.clone());
        // The subject and the author are cut to their room; the tip says them only when they were.
        let [summary_cut, author_cut] = [(); 2].map(|_| hover::WasCut::default());
        let mut tip: Vec<(Option<hover::WasCut>, SharedString)> = vec![(
            Some(summary_cut.clone()),
            artoo_core::emoji::shown(&c.summary).into(),
        )];
        // The why, its body's first line (#188, Design A5): the row has one line.
        tip.extend(
            first_line_of_body(&artoo_core::emoji::shown(&c.message))
                .map(|line| (None, line.into())),
        );
        tip.push((Some(author_cut.clone()), c.author.clone().into()));
        tip.push((None, hover::full_date(c.time).into()));
        // Two lines (Design round 87, C1): its SHA and message, who under them; at the right its size over
        // its time.
        let stat = self.stats.get(&c.id).copied().flatten();
        // Under its author, how many files it touches (Design round 87, C1).
        let files = stat.map(|(files, ..)| match files {
            1 => " · 1 file".to_owned(),
            n => format!(" · {n} files"),
        });
        let stats = stat.map(|(_, added, removed)| {
            div()
                .flex()
                .gap(px(6.))
                .line_height(px(16.))
                .child(div().text_color(theme::added()).child(format!("+{added}")))
                .child(
                    div()
                        .text_color(theme::danger_text())
                        .child(format!("−{removed}")),
                )
        });
        // How much of it you viewed (#209).
        let viewed = (self.viewed.get(&c.id))
            .and_then(|&(done, total)| crate::side::viewed_word(done, total));
        commit_row(("request-commit", ix), selected)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(18.))
                            .line_height(px(20.))
                            .child(sha_of(c.id))
                            .child(
                                hover::cut_in_row(
                                    artoo_core::emoji::shown(&c.summary),
                                    artoo_core::emoji::shown(&c.summary),
                                    &summary_cut,
                                )
                                .flex_1()
                                .min_w_0()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(theme::muted())
                            .child(
                                hover::cut_in_row(c.author.clone(), c.author.clone(), &author_cut)
                                    .min_w_0(),
                            )
                            .children(files.map(|f| div().flex_none().whitespace_nowrap().child(f)))
                            .children(viewed.map(|w| {
                                div()
                                    .flex_none()
                                    .flex()
                                    .whitespace_nowrap()
                                    .child("\u{a0}· ")
                                    .child(w.text_size(px(12.)))
                            })),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .children(stats)
                    .child(
                        format::time_cell(c.time)
                            .line_height(px(20.))
                            .text_color(theme::muted()),
                    ),
            )
            .row_tip_cut(selected, tip)
            // Its SHA, its message, its link (#162).
            .on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
                menu(Act::CommitMenu { ix, at: e.position }, cx)
            })
            .on_click(move |event: &ClickEvent, _, cx| {
                let (shift, clicks) = (event.modifiers().shift, event.click_count());
                let opens = this
                    .update(cx, |h, cx| {
                        let opens = h.click_pick(ix, shift, clicks);
                        cx.notify();
                        opens
                    })
                    .unwrap_or(false);
                if opens {
                    open(Act::Commit(ix), cx)
                }
            })
    }

    /// Reads the +/− of the commits not read yet, off the frame, one read at a time.
    fn want_stats(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.stats_task.is_some() {
            return;
        }
        let ids: Vec<git2::Oid> = (self.commits.iter().map(|c| c.id))
            .filter(|id| !self.stats.contains_key(id))
            .take(STATS_AT_ONCE)
            .collect();
        if ids.is_empty() {
            return;
        }
        self.stats_task = Some(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let repo = Repo::open(&root).ok();
                    ids.into_iter()
                        .map(|id| {
                            let stat = repo.as_ref().and_then(|r| r.commit_stat(id).ok());
                            (id, stat)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |h, cx| {
                h.stats.extend(read);
                h.stats_task = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// The commits as a page of their own, with the version each came with when `versions`.
    pub fn commits_page(
        &mut self,
        versions: bool,
        acts: &Acts,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let came = if versions {
            let tips: Vec<(usize, git2::Oid)> =
                self.versions.iter().map(|v| (v.number, v.tip)).collect();
            let ids: Vec<git2::Oid> = self.commits.iter().map(|c| c.id).collect();
            commit_versions(&ids, &tips)
        } else {
            vec![None; self.commits.len()]
        };
        self.want_stats(cx);
        // Shift picks a run of them, to review as one diff.
        let run = self.picked_run();
        // A branch's are listed flat, as many as a page of history holds (a thousand): only the rows in view are drawn,
        // so a swipe or a scroll over them draws no more than a screen (the owner, 2026-12-23: the swipe froze over a
        // long list). A request's, under their versions, are few.
        let flat = !versions || self.versions.is_empty();
        let rows = if flat {
            Vec::new()
        } else {
            let (picked, this) = (self.picked(), cx.entity().downgrade());
            (0..self.commits.len())
                .map(|ix| self.page_row(ix, picked, run, acts, this.clone()))
                .collect::<Vec<_>>()
        };
        let rows = self.by_version(rows, &came, acts);
        let order = acts.clone();
        let oldest = self.oldest_first;
        // Commits and their count, what is picked, and their order at the end (Design round 87, C1).
        let head = div()
            .flex_none()
            .h(px(44.))
            .pl(px(16.))
            .pr(px(12.))
            .border_b_1()
            .border_color(theme::island_border())
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("commits-count")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .line_height(px(20.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text())
                            .child("Commits"),
                    )
                    .child(count_of(self.commits.len()))
                    .children(run.map(|(newest, oldest)| {
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(format!("{} picked", oldest - newest + 1))
                    }))
                    .tip(
                        "↵ opens one, esc comes back here · shift and a click picks a run of them",
                    ),
            )
            // What ↵ does with them, to press (Design round 95).
            .children(run.map(|_| {
                let acts = acts.clone();
                artoo_ui_kit::components::button_with(
                    "commits-as-one",
                    artoo_ui_kit::components::Kind::Outlined,
                    artoo_ui_kit::components::Size::Row,
                    None,
                    "Review as one",
                )
                .tip("Review as one  ↵")
                .on_click(move |_, _, cx| acts(Act::ReviewPicked, cx))
            }))
            .child(
                artoo_ui_kit::components::select(
                    "commits-order",
                    if oldest {
                        "Oldest first"
                    } else {
                        "Newest first"
                    },
                )
                .on_click(move |e, _, cx| order(Act::CommitsOrder { at: e.position() }, cx)),
            );
        island()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(head)
            // What came on the branch while it is read, as beside the main line's commits.
            .children(
                (!versions)
                    .then(|| self.pill(acts))
                    .flatten()
                    // In line with the rows under it, as far from them as from the head.
                    .map(|pill| pill.mx(px(10.)).mt(px(8.)).mb(px(4.))),
            )
            .child(if flat {
                let (acts, n) = (acts.clone(), self.commits.len());
                let list = gpui::uniform_list(
                    "request-commits",
                    n,
                    cx.processor(move |h, range: std::ops::Range<usize>, _, cx| {
                        let (picked, run, this) =
                            (h.picked(), h.picked_run(), cx.entity().downgrade());
                        range
                            .map(|row| {
                                // Oldest first, the last of the list on top.
                                let ix = if oldest { n - 1 - row } else { row };
                                // The list lays a row out at its own width: it is stretched across.
                                h.page_row(ix, picked, run, &acts, this.clone()).w_full()
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.page_scroll)
                .flex_1()
                .px(px(10.))
                .py(px(4.));
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.widths.measure("commits"))
                    .child(list)
                    .into_any_element()
            } else {
                div()
                    .id("request-commits")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(10.))
                    .py(px(4.))
                    .child(self.widths.measure("commits"))
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }
}

/// A commit's row (The Design's `.lrow.mq-c`): two lines, 64 high with the gap under it, the picked one a card.
fn commit_row(id: impl Into<gpui::ElementId>, on: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .mb(px(4.))
        .h(px(64.))
        .flex_none()
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
        .border_1()
        .cursor_pointer()
        .map(|row| match on {
            true => row.bg(theme::overlay(6)).border_color(theme::border()),
            false => row
                .border_color(gpui::transparent_black())
                .hover(|s| s.bg(theme::overlay(4))),
        })
}

/// A commit's short id in a row.
fn sha_of(id: git2::Oid) -> gpui::Div {
    div()
        .flex_none()
        .font_family(theme::code_font())
        .text_size(px(12.))
        .text_color(theme::secondary())
        .child(format::short(id))
}

/// A count beside its name.
fn count_of(n: usize) -> gpui::Div {
    div()
        .flex_none()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::muted())
        .child(n.to_string())
}

impl History {
    /// The rows under their versions, newest first (Design round 87, C1): each version's head — its number, how it
    /// came and when, its commits counted —, the commits it brought under it; a version whose commits the branch no
    /// longer holds says what replaced it. Without versions, the rows alone.
    fn by_version(
        &self,
        rows: Vec<gpui::Stateful<gpui::Div>>,
        came: &[Option<usize>],
        acts: &Acts,
    ) -> Vec<AnyElement> {
        let oldest = self.oldest_first;
        if self.versions.is_empty() {
            let rows = rows.into_iter().map(IntoElement::into_any_element);
            return if oldest {
                rows.rev().collect()
            } else {
                rows.collect()
            };
        }
        let mut rows: Vec<Option<gpui::Stateful<gpui::Div>>> = rows.into_iter().map(Some).collect();
        let mut out = Vec::new();
        // Newest first: the latest version on top, each one's newest commit first; else the other way round.
        let versions: Vec<_> = if oldest {
            self.versions.iter().collect()
        } else {
            self.versions.iter().rev().collect()
        };
        for v in versions {
            let mut mine: Vec<usize> = (0..rows.len())
                .filter(|&i| came.get(i).copied().flatten() == Some(v.number))
                .collect();
            if oldest {
                mine.reverse();
            }
            let next = self.versions.iter().find(|n| n.number == v.number + 1);
            let replaced = mine.is_empty().then_some(next).flatten();
            // Each version folds at its chevron (Design round 87, C1): one with commits here open at first, a replaced
            // one folded, unfolding to its commits read from its tip, no longer on the branch.
            let here = !mine.is_empty();
            let folds = here || (replaced.is_some() && v.commits > 0);
            let open = folds && (here != self.flipped.contains(&v.tip));
            let (unfold, tip) = (acts.clone(), v.tip);
            // How it came, in a word before when: Pushed today, Amended Thu.
            let kind = match format::reason(&v.reason) {
                "push" => "Pushed",
                "amend" => "Amended",
                "rebase" => "Rebased",
                "fetch" => "Fetched",
                "reset" => "Reset",
                "commit" => "Committed",
                "created" => "Created",
                _ => "Came",
            };
            out.push(
                artoo_ui_kit::fold::ground(("commits-version-ground", v.number), folds && !open)
                    .id(("commits-version", v.number))
                    .my(px(3.))
                    .gap(px(8.))
                    .line_height(px(20.))
                    // A version that does not fold keeps the chevron's room, its badge in line with the others.
                    .child(div().flex_none().size(px(14.)).when(folds, |d| {
                        d.child(artoo_ui_kit::fold::chevron(
                            ("commits-version-fold", v.number as u64),
                            open,
                        ))
                    }))
                    .when(folds, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(theme::hover()))
                            .on_click(move |_, _, cx| unfold(Act::UnfoldVersion(tip), cx))
                    })
                    .child(
                        div()
                            .flex_none()
                            .h(px(16.))
                            .px(px(5.))
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .bg(theme::overlay(6))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::body())
                            .child(format!("v{}", v.number)),
                    )
                    // One no longer on the branch is quieter than one that is.
                    .child(
                        div()
                            .flex_none()
                            .ml(px(2.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(match here {
                                true => theme::body(),
                                false => theme::quiet_on_card(),
                            })
                            .child(format!("{kind} {}", format::when_word(v.time))),
                    )
                    .child(count_of(match mine.len() {
                        0 => v.commits,
                        n => n,
                    }))
                    .children(replaced.map(|n| {
                        let how = match format::reason(&n.reason) {
                            "amend" => "amended",
                            "rebase" => "rebased",
                            "fetch" => "force-pushed",
                            "reset" => "reset",
                            _ => "pushed again",
                        };
                        let said = format!("Replaced by v{}: {how}", n.number);
                        hover::cut(("version-replaced", v.number as u64), said)
                            .flex_1()
                            .min_w_0()
                            .ml(px(10.))
                            .text_size(px(12.))
                            .text_color(theme::quiet_on_card())
                    }))
                    .into_any_element(),
            );
            let was = (!here && folds).then(|| self.replaced_rows(v.tip, acts));
            // Taken either way: a folded version's commits are not left to the ones no version brought.
            let mine: Vec<_> = mine.into_iter().filter_map(|i| rows[i].take()).collect();
            if folds {
                out.push(
                    artoo_ui_kit::fold::content(
                        ("commits-version-rows", v.number as u64),
                        open,
                        move || {
                            div()
                                .flex()
                                .flex_col()
                                .children(was.into_iter().flatten())
                                .children(mine)
                        },
                    )
                    .into_any_element(),
                );
            }
        }
        // A commit no version brought: after them, or before them listed oldest first.
        let rest = rows
            .into_iter()
            .flatten()
            .map(IntoElement::into_any_element);
        if oldest {
            let mut first: Vec<AnyElement> = rest.rev().collect();
            first.append(&mut out);
            return first;
        }
        out.extend(rest);
        out
    }

    /// The commits of replaced version `tip`, as they were read from it: their SHA and message, who and when under
    /// them, quiet, as they are no longer on the branch; a click opens one's page. Reading while they come.
    fn replaced_rows(&self, tip: git2::Oid, acts: &Acts) -> Vec<AnyElement> {
        let Some(commits) = self.replaced.get(&tip) else {
            return vec![
                div()
                    .px(px(10.))
                    .py(px(4.))
                    .child(artoo_ui_kit::fresh::busy(
                        "replaced-read",
                        "Reading its commits…",
                    ))
                    .into_any_element(),
            ];
        };
        (commits.iter().enumerate())
            .map(|(n, c)| {
                let (show, id) = (acts.clone(), c.id);
                commit_row(("replaced-commit", n), false)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(18.))
                                    .line_height(px(20.))
                                    .child(sha_of(c.id))
                                    .child(
                                        hover::cut(
                                            ("replaced-summary", n),
                                            artoo_core::emoji::shown(&c.summary),
                                        )
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(theme::quiet_on_card()),
                                    ),
                            )
                            .child(
                                hover::cut(("replaced-author", n), c.author.clone())
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .text_color(theme::muted()),
                            ),
                    )
                    .child(
                        format::time_cell(c.time)
                            .text_size(px(12.))
                            .text_color(theme::muted()),
                    )
                    .on_click(move |_, _, cx| show(Act::ShowCommit(id), cx))
                    .into_any_element()
            })
            .collect()
    }
}

/// The first line of a commit's body, the explanation under its subject: none when it has none but trailers.
fn first_line_of_body(message: &str) -> Option<String> {
    let (_, body) = message.split_once('\n')?;
    body.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !crate::head::is_trailer(l))
        .map(str::to_owned)
}

/// Each commit's version, the commits newest first: the version whose tip it is, else the one of
/// the commit above it — it came with that push. None above the first tip found (a push rewrote
/// what the versions knew).
fn commit_versions(commits: &[git2::Oid], tips: &[(usize, git2::Oid)]) -> Vec<Option<usize>> {
    let mut at = None;
    commits
        .iter()
        .map(|id| {
            // The first push it was the tip of: when it came.
            if let Some(&(number, _)) = tips.iter().find(|(_, tip)| tip == id) {
                at = Some(number);
            }
            at
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{commit_versions, first_line_of_body};
    use crate::history::History;
    use artoo_core::git::CommitInfo;
    use git2::Oid;

    fn id(n: u8) -> Oid {
        Oid::from_bytes(&[n; 20]).unwrap()
    }

    #[test]
    fn a_commits_why_is_its_bodys_first_line() {
        let message = "Keep the error in state\n\nThe view model threw the message away.\nMore.\n";
        assert_eq!(
            first_line_of_body(message).as_deref(),
            Some("The view model threw the message away.")
        );
        // A subject alone, or trailers alone: none.
        assert_eq!(first_line_of_body("Split the screen"), None);
        assert_eq!(
            first_line_of_body("Split\n\nCo-Authored-By: A <a@b>\n"),
            None
        );
    }

    #[test]
    fn a_commit_is_of_the_push_it_came_with() {
        // Newest first: 3 is v3's tip, 2 v2's, 1 came with v2 too (v1's tip was 0).
        let commits = [id(3), id(2), id(1), id(0)];
        let tips = [(1, id(0)), (2, id(2)), (3, id(3))];
        assert_eq!(
            commit_versions(&commits, &tips),
            [Some(3), Some(2), Some(2), Some(1)]
        );
        // A push rewrote them all: none of the tips is among them but the last.
        let rewritten = [id(9), id(8), id(7)];
        assert_eq!(
            commit_versions(&rewritten, &[(1, id(0)), (2, id(9))]),
            [Some(2), Some(2), Some(2)]
        );
        assert_eq!(commit_versions(&[id(1)], &[]), [None]);
    }

    /// Commits 3, 2, 1, newest first, a commit of another branch's page still the one picked.
    fn after_another_branch() -> History {
        let commit = |n| CommitInfo {
            id: id(n),
            summary: String::new(),
            message: String::new(),
            author: String::new(),
            email: String::new(),
            time: 0,
        };
        History {
            commits: vec![commit(3), commit(2), commit(1)],
            pick: Some(id(9)),
            ..Default::default()
        }
    }

    #[test]
    fn a_run_begins_at_the_commit_shown_as_picked() {
        let mut h = after_another_branch();
        assert_eq!(h.picked(), Some(0));
        h.extend_pick(true);
        assert_eq!(h.picked_run(), Some((0, 1)));
        let mut h = after_another_branch();
        h.click_pick(2, true, 1);
        assert_eq!(h.picked_run(), Some((0, 2)));
    }
}
