//! Merge's card (#164 B): From → Into, what the host allows, the message, before a merge goes. What goes is
//! the head the page shows, so a push nobody has seen is refused (`merge`). The card keeps its message's caret
//! itself; the tab gives it the keyboard and answers what it asks (`Act`), and hears the host merged
//! (`Event::Merged`).

use crate::merge::{self, Block, Fix, Merge, MergeChoice, Method, Squash, Stand};
use crate::requests::{Act, Acts, Event, Requests};
use crate::waiting::FADED;
use artoo_hosts_api::{Host, Mr};
use artoo_ui_kit::controls::{band_link, outline_button};
use artoo_ui_kit::format::plural;
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::input::Area;
use artoo_ui_kit::input::{self, Edit};
use artoo_ui_kit::{ROW_RADIUS, icons, keys, px, theme, tokens};
use gpui::{
    ClickEvent, Context, FontWeight, KeyDownEvent, MouseButton, Rgba, SharedString, div, prelude::*,
};
use std::sync::Arc;

/// The card before a merge goes.
pub struct MergeCard {
    /// The request it merges: never another one that came on the page meanwhile.
    pub iid: u64,
    pub merge: Merge,
    pub error: Option<String>,
    /// Refused for a push after the version on the page: the card offers the new one.
    pub moved: bool,
    /// Sent, and the host has not answered yet.
    pub busy: bool,
    /// The message's caret, selection and undo, its layout as drawn and its scroll.
    area: Area,
}

pub use artoo_requests_api::CardLook;

/// Where Merge's menu stands before the bar's Merge was drawn: under the bar, its right edge at Merge ▾'s.
const MENU_TOP: f32 = 82.;
const MENU_RIGHT: f32 = 88.;
/// Its width while something holds the merge, and with the message, when nothing does.
const HELD_WIDTH: f32 = 340.;
const READY_WIDTH: f32 = 372.;

/// How a line of what holds a merge stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    /// It failed: someone has to change something.
    Broken,
    /// Someone is still to act.
    Waits,
    Met,
}

/// One line of Merge's menu while something holds it: how it stands, the sentence, and the words that go where it is
/// fixed.
struct Held {
    tone: Tone,
    said: String,
    way: Option<(&'static str, Fix)>,
}

/// A request's number as its host writes it: `!12` on GitLab, `#12` on GitHub.
pub fn reference(iid: u64, github: bool) -> String {
    format!("{}{iid}", if github { '#' } else { '!' })
}

impl Requests {
    /// Opens Merge's card on the request open, the project's defaults filled in; `when` merges
    /// when the pipeline succeeds. `false` when the host has not said how it merges.
    pub fn open_merge_card(&mut self, when: bool, github: bool) -> bool {
        let (Some(iid), Some(host)) = (self.current, self.merge.as_ref()) else {
            return false;
        };
        let Some(m) = self.find(iid) else {
            return false;
        };
        let message = format!("{} ({})", m.title, reference(iid, github));
        let mut merge = Merge::defaults(host, &m.head, message.clone(), when);
        // The options this project last merged with, where the host lets them be chosen (artoo-reports #38).
        if let Some(choice) = self.choice_key().and_then(|key| kept_choice(&key)) {
            merge = merge.with_choice(host, choice);
        }
        self.merging = Some(MergeCard {
            iid,
            merge,
            error: None,
            moved: false,
            busy: false,
            area: Area::new(message),
        });
        true
    }

    /// The project its merge options are kept under: its place on the host, else its folder.
    fn choice_key(&self) -> Option<String> {
        (self.web.as_ref().map(|w| w.base.clone()))
            .or_else(|| self.root.as_ref().map(|r| r.display().to_string()))
    }

    /// Esc, Cancel or ×; not while the merge is on its way.
    pub fn close_merge(&mut self, cx: &mut Context<Self>) {
        if self.merging.as_ref().is_some_and(|c| !c.busy) {
            self.merging = None;
            cx.notify();
        }
    }

    /// The card's keys: the message takes them, ↵ a new line. `true` for ⌘↵: the tab sends the
    /// merge.
    pub fn merge_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let key = &event.keystroke;
        let Some(card) = self.merging.as_mut().filter(|c| !c.busy && !c.moved) else {
            return false;
        };
        if key.key == "enter" && key.modifiers.secondary() {
            return true;
        }
        if key.key == "enter" {
            input::sync(&card.merge.message, &mut card.area.edit);
            card.area.edit.insert("\n");
            card.merge.message = card.area.edit.text().to_owned();
        } else {
            match input::edit_area(&mut card.merge.message, &mut card.area.edit, key, cx) {
                Edit::Escape => self.close_merge(cx),
                Edit::Changed => card.error = None,
                Edit::Selected | Edit::Enter { .. } | Edit::Ignored => {}
            }
        }
        cx.notify();
        false
    }

    /// Sends the merge; the card stays until the host answers, and says why it refused.
    /// `Event::Merged` tells the tab it went.
    pub fn run_merge(&mut self, host: Arc<dyn Host>, cx: &mut Context<Self>) {
        let Some(card) = self.merging.as_mut().filter(|c| !c.busy) else {
            return;
        };
        let iid = card.iid;
        card.busy = true;
        card.error = None;
        let merge = card.merge.clone();
        let key = self.choice_key();
        self.page_reads();
        self.merge_task = Some(cx.spawn(async move |this, cx| {
            let sent = merge.clone();
            let result = cx
                .background_executor()
                .spawn(async move { host.merge(iid, &sent) })
                .await;
            this.update(cx, |rq, cx| {
                match result {
                    Ok(()) => {
                        rq.merging = None;
                        // Kept once it went, not as it is toggled: a card cancelled changes nothing.
                        if let Some(key) = &key {
                            keep_choice(key, merge.choice());
                        }
                        cx.emit(Event::Merged { iid, merge });
                    }
                    Err(e) => {
                        rq.page.reading = false;
                        rq.page.fresh.end(std::time::Instant::now());
                        if let Some(card) = rq.merging.as_mut() {
                            let e = format!("{e:#}");
                            card.busy = false;
                            card.moved = merge::moved_on(&e);
                            card.error = Some(merge::refusal(&e));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The card before a merge goes, over everything; a click on Merge or Show the new version
    /// asks the tab.
    pub fn render_merge_card(
        &self,
        look: CardLook,
        acts: Acts,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let card = self.merging.as_ref()?;
        let iid = card.iid;
        let m = self.find(iid)?;
        let host = self.merge.clone().unwrap_or_default();
        let merge = &card.merge;
        let version = self
            .versions
            .as_ref()
            .filter(|(of, _)| *of == iid)
            .and_then(|(_, v)| v.iter().find(|v| v.tip.to_string() == m.head))
            .map(|v| format!("v{}", v.number));
        let commits = look.commits;
        // What still holds it (Design round 69 B1), else that nothing does (round 86 C1).
        let stand = self.merge_stand();
        let held = match &stand {
            Some(stand) => self.held_rows(stand, m),
            None => Vec::new(),
        };
        let holds = held.iter().filter(|h| h.tone != Tone::Met).count();
        let head = div()
            .h(px(30.))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .pb(px(2.))
            .text_size(px(12.));
        // Refused: the head says what holds it, not that nothing does (Design round 95, R2).
        let refused = card.error.is_some() && holds == 0;
        let head = if refused {
            head.font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(
                    icons::icon("alert")
                        .flex_none()
                        .size(px(16.))
                        .text_color(theme::attention_text()),
                )
                .child(match card.moved {
                    true => "The branch moved on",
                    false => "The host refused it",
                })
        } else if holds > 0 {
            head.text_color(theme::quiet()).child(match holds {
                1 => "1 thing holds it".to_owned(),
                n => format!("{n} things hold it"),
            })
        } else {
            head.font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(
                    div()
                        .flex_none()
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme::added())
                        .child(icons::icon("check").size(px(11.)).text_color(theme::base())),
                )
                .child("Nothing holds it")
        };
        // The route, each branch in its chip, then its facts as glyphs with their sentences in tooltips.
        let fact = |id: &'static str, icon: &'static str, ink: Rgba, text: String, tip: String| {
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(ink)
                .child(icons::icon(icon).size(px(12.)).text_color(ink))
                .child(text)
                .tip(tip)
        };
        let quiet = theme::quiet_on_card();
        let chip = |id: &'static str, icon, name: &str, from| {
            artoo_ui_kit::hover::ref_chip((id, iid as usize), icon, name.to_owned(), from)
        };
        let approved = (self.approvals.as_ref()).map_or(0, |a| match a.required {
            0 => a.by.len(),
            required => (required - a.left.min(required)) as usize,
        });
        let route = div()
            .h(px(34.))
            .px(px(10.))
            .pb(px(4.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(chip("merge-source", Some("branch"), &m.source, true))
                    .child(
                        icons::icon("arrow-right")
                            .flex_none()
                            .size(px(12.))
                            .text_color(quiet),
                    )
                    .child(chip("merge-target", None, &m.target, false).flex_none()),
            )
            .child(fact(
                "merge-commits",
                "git-commit",
                quiet,
                commits.to_string(),
                plural(commits, "commit"),
            ))
            .children(version.clone().map(|v| {
                let tip = format!("{v}, the latest you have");
                fact("merge-version", "layers", quiet, v, tip)
            }))
            .children((approved > 0).then(|| {
                fact(
                    "merge-approved",
                    "check",
                    theme::added(),
                    approved.to_string(),
                    plural(approved, "approval"),
                )
            }));
        let label = |text: &'static str| {
            div()
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(theme::quiet_on_card())
                .child(text)
        };
        let field_row = || div().px(px(10.)).pt(px(6.)).flex().flex_col().gap(px(4.));
        let mut options = Vec::new();
        if host.github {
            let default = host.methods.first().copied();
            let chips = host.methods.iter().map(|&way| {
                let on = merge.method == way;
                div()
                    .id(SharedString::from(format!("merge-way-{}", way.key())))
                    .px(px(10.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .when(on, |s| {
                        s.bg(theme::selected())
                            .text_color(theme::text())
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .when(!on, |s| {
                        s.text_color(theme::muted()).hover(|s| s.bg(theme::hover()))
                    })
                    .child(way.label())
                    .on_click(cx.listener(move |rq, _: &ClickEvent, _, cx| {
                        if let Some(card) = rq.merging.as_mut() {
                            card.merge.method = way;
                            cx.notify();
                        }
                    }))
            });
            options.push(
                field_row()
                    .child(label("How"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(2.))
                                    .p(px(2.))
                                    .rounded(px(ROW_RADIUS + 2.))
                                    .border_1()
                                    .border_color(theme::island_border())
                                    .children(chips),
                            )
                            .children(default.map(|way| {
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme::faint())
                                    .child(format!(
                                        "The ways this repository allows; {} is first",
                                        way.label()
                                    ))
                            })),
                    )
                    .into_any_element(),
            );
        }
        let mut checks = Vec::new();
        if !host.github {
            let n = plural(commits.max(1), "commit");
            let squash = match host.squash {
                Squash::Never => None,
                Squash::Always => Some((true, true, "the project always squashes".to_owned())),
                Squash::Choose(default) => Some((
                    merge.squash,
                    false,
                    if merge.squash == default {
                        "the project's default".to_owned()
                    } else {
                        String::new()
                    },
                )),
            };
            if let Some((on, fixed, sub)) = squash {
                checks.push(
                    check("merge-squash", on, fixed, format!("Squash {n}"), sub)
                        .when(!fixed, |s| {
                            s.on_click(cx.listener(|rq, _: &ClickEvent, _, cx| {
                                if let Some(card) = rq.merging.as_mut() {
                                    card.merge.squash = !card.merge.squash;
                                    cx.notify();
                                }
                            }))
                        })
                        .into_any_element(),
                );
            }
        }
        // GitHub's auto-merge deletes nothing unless the repository does.
        if !(host.github && merge.when_pipeline_succeeds && !host.deletes_itself) {
            let fixed = host.deletes_itself;
            let on = merge.delete_branch || fixed;
            let sub = if fixed {
                "the repository deletes it".to_owned()
            } else if !host.github && merge.delete_branch == host.delete_branch {
                "the project's default".to_owned()
            } else {
                String::new()
            };
            checks.push(
                check(
                    "merge-delete",
                    on,
                    fixed,
                    format!("Delete {} after", m.source),
                    sub,
                )
                .when(!fixed, |s| {
                    s.on_click(cx.listener(|rq, _: &ClickEvent, _, cx| {
                        if let Some(card) = rq.merging.as_mut() {
                            card.merge.delete_branch = !card.merge.delete_branch;
                            cx.notify();
                        }
                    }))
                })
                .into_any_element(),
            );
        }
        options.extend(checks);
        let active = look.active;
        let message = if host.github && merge.method == Method::Rebase {
            field_row().child(label("Commit message")).child(
                div()
                    .flex_1()
                    .pt(px(2.))
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .child("A rebase keeps each commit and its message: none to write."),
            )
        } else {
            let look = input::Look {
                wrap: true,
                lead: true,
                ..Default::default()
            };
            let field = card.area.field_look_of(
                &card.merge.message,
                active,
                "Empty: the project's own message",
                look,
                |rq: &mut Requests| rq.merging.as_mut().map(|c| &mut c.area),
                cx.entity().downgrade(),
            );
            field_row().child(label("Commit message")).child(
                div()
                    .min_w_0()
                    .px(px(10.))
                    .py(px(8.))
                    .min_h(px(78.))
                    .flex()
                    .items_start()
                    .rounded(px(tokens::RADIUS_SM))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::overlay(3))
                    .text_size(px(12.5))
                    .line_height(px(20.))
                    .text_color(theme::body())
                    .cursor_text()
                    .child(field),
            )
        };
        let rule = || {
            div()
                .flex_none()
                .h(px(1.))
                .my(px(6.))
                .bg(theme::island_border())
        };
        let rows = held
            .into_iter()
            .enumerate()
            .map(|(ix, h)| held_row(ix, h, &acts));
        let body = div()
            .flex()
            .flex_col()
            .map(|s| match holds {
                // Its message waits with it: written when nothing holds it.
                0 => (s.child(route).child(rule()).children(options)).child(message),
                _ => s.children(rows).child(rule()).children(options),
            })
            .children(card.error.clone().map(|e| {
                let acts = acts.clone();
                artoo_ui_kit::controls::band(
                    "merge-refused",
                    artoo_ui_kit::controls::Tone::Warning,
                    "alert",
                    div().min_w_0().child(e),
                    card.moved.then(|| {
                        outline_button("Show it")
                            .flex_none()
                            .id("merge-new-version")
                            .on_click(move |_: &ClickEvent, _, cx| acts(Act::ShowNewVersion, cx))
                            .into_any_element()
                    }),
                )
                .mx(px(8.))
                .mt(px(6.))
            }));
        let after = version.unwrap_or_else(|| "this version".to_owned());
        let go = match (card.busy, merge.when_pipeline_succeeds) {
            (true, _) => "Merging…",
            (false, true) => "Merge when ready",
            (false, false) => "Merge",
        };
        // The sentence beside the buttons is Merge's tooltip: what it does, and when it refuses.
        let into = format!(
            "Merges {after} into {}\nEveryone sees it, and it cannot be undone.\nA push after {after} makes it refuse.  ⌘↵",
            m.target
        );
        // Merge is its menu's last row, what it does and its key in its tooltip (Design round 86 C1).
        let foot = div()
            .id("merge-go")
            .flex_none()
            .h(px(28.))
            .mt(px(2.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(ROW_RADIUS))
            // Waits until the new version was seen: the host would refuse it again.
            .when(!card.moved, |s| {
                s.cursor_pointer().hover(|s| s.bg(theme::hover()))
            })
            .when(card.busy || card.moved, |s| s.opacity(FADED))
            .child(
                icons::icon("merge")
                    .size(px(14.))
                    // Green only when it merges now.
                    .text_color(match holds {
                        0 => theme::added(),
                        _ => theme::muted(),
                    }),
            )
            .child(div().flex_1().text_color(theme::text()).child(go))
            .tip(into)
            .when(!card.moved, |s| {
                s.on_click(move |_: &ClickEvent, _, cx| acts(Act::RunMerge, cx))
            });
        // Where the host can set it to merge by itself; else there is nothing to press until it is ready.
        let foot = (holds == 0 || (host.can && host.auto_allowed)).then_some(foot);
        let (right, top) = look.at.unwrap_or((MENU_RIGHT, MENU_TOP));
        let width = if holds > 0 { HELD_WIDTH } else { READY_WIDTH };
        Some(
            // A menu under the bar's Merge ▾ (Design round 86 C1); a press beside it closes it.
            div()
                .id("merge-backdrop")
                // The press that closes it is its own: on Merge or its ▾ it would open it again.
                .occlude()
                .absolute()
                .size_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|rq, _, _, cx| rq.close_merge(cx)),
                )
                .child(
                    artoo_ui_kit::components::floating_card()
                        .id("merge-card")
                        .occlude()
                        .absolute()
                        .top(px(top))
                        .right(px(right))
                        .w(px(width))
                        .p(px(5.))
                        .max_h(gpui::relative(0.86))
                        .flex()
                        .flex_col()
                        .text_size(px(13.))
                        .child(head)
                        .child(
                            div()
                                .id("merge-body")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .child(body),
                        )
                        .when(foot.is_some(), |s| s.child(rule()))
                        .children(foot),
                ),
        )
    }
}

impl Requests {
    /// What Merge's menu lists while `stand` holds request `m`, as sentences (Design round 69 B1): what failed first,
    /// then who is waited for, then what is met already; nothing when it can merge now.
    fn held_rows(&self, stand: &Stand, m: &Mr) -> Vec<Held> {
        let mut rows: Vec<Held> = match stand {
            Stand::InTheWay(blocks) => blocks.iter().map(|b| self.held(b)).collect(),
            Stand::Running => {
                let url = (self.pipeline.as_ref()).map(|p| p.url.clone());
                vec![Held {
                    tone: Tone::Waits,
                    said: "The pipeline is running".to_owned(),
                    way: (url.filter(|u| !u.is_empty())).map(|u| ("Show it", Fix::Page(u))),
                }]
            }
            _ => return Vec::new(),
        };
        let host = self.merge.as_ref();
        if !m.conflicts && host.is_some_and(|h| !h.conflicts && h.status != "conflict") {
            rows.push(Held {
                tone: Tone::Met,
                said: format!("No conflicts with {}", m.target),
                way: None,
            });
        }
        rows.sort_by_key(|h| match h.tone {
            Tone::Broken => 0,
            Tone::Waits => 1,
            Tone::Met => 2,
        });
        rows
    }

    /// One reason as its line.
    fn held(&self, block: &Block) -> Held {
        let target = (self.current.and_then(|iid| self.find(iid)))
            .map_or_else(|| "its target".to_owned(), |m| m.target.clone());
        let open = |words: &'static str| match &block.fix {
            Fix::Nowhere => None,
            fix => Some((words, fix.clone())),
        };
        match block.what {
            "Pipeline" => {
                let failed = (self.pipeline.as_ref()).and_then(|p| p.failed.first());
                match failed {
                    Some((job, _)) => Held {
                        tone: Tone::Broken,
                        said: format!("The pipeline failed at {job}"),
                        way: open("The job"),
                    },
                    None => Held {
                        tone: Tone::Broken,
                        said: format!("The pipeline: {}", block.detail),
                        way: open("Show it"),
                    },
                }
            }
            "Approvals" => {
                let (have, required) = (self.approvals.as_ref())
                    .map_or((0, 0), |a| (a.required.saturating_sub(a.left), a.required));
                let waiting: Vec<_> = (self.details.as_ref())
                    .map(|d| self.reviewers_of(d))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|r| r.said == "reviewing")
                    .collect();
                let names: Vec<&str> = waiting.iter().map(|r| r.name.as_str()).collect();
                let who = match names.as_slice() {
                    [] => String::new(),
                    [one] => format!(": {one} has not reviewed"),
                    [first, second] => format!(": {first} and {second} have not reviewed"),
                    [first, rest @ ..] => {
                        format!(": {first} and {} more have not reviewed", rest.len())
                    }
                };
                let me = self.login.as_deref();
                let logins: Vec<String> = (waiting.iter())
                    .filter_map(|r| r.login.clone().or_else(|| self.login_of(&r.name)))
                    .filter(|l| Some(l.as_str()) != me)
                    .collect();
                Held {
                    tone: Tone::Waits,
                    said: format!("{have} of {required} approvals{who}"),
                    way: (!logins.is_empty()).then_some(("Remind", Fix::Remind(logins))),
                }
            }
            "Discussions" => {
                let n = self.open_threads();
                Held {
                    tone: Tone::Waits,
                    said: match n {
                        1 => "1 discussion is open".to_owned(),
                        n => format!("{n} discussions are open"),
                    },
                    way: open(if n == 1 { "Show it" } else { "Show them" }),
                }
            }
            "Conflicts" => Held {
                tone: Tone::Broken,
                said: format!("It conflicts with {target}"),
                way: open("Resolve"),
            },
            "Draft" => Held {
                tone: Tone::Waits,
                said: "It is still a draft".to_owned(),
                way: open("Open it"),
            },
            what => Held {
                tone: Tone::Waits,
                said: format!("{what}: {}", block.detail),
                way: open("Open it"),
            },
        }
    }
}

/// A line of what holds a merge: its glyph in its tone, the sentence whole on as many lines as it takes, and at its end
/// the words that go where it is fixed.
fn held_row(ix: usize, held: Held, acts: &Acts) -> impl IntoElement + use<> {
    let (icon, ink) = match held.tone {
        Tone::Broken => ("circle-x", theme::removed()),
        Tone::Waits => ("clock", theme::attention_text()),
        Tone::Met => ("circle-check", theme::added()),
    };
    div()
        .min_h(px(30.))
        .flex_none()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_color(theme::body())
        .line_height(px(20.))
        .child(icons::icon(icon).flex_none().size(px(15.)).text_color(ink))
        .child(div().flex_1().min_w_0().child(held.said))
        .children(held.way.map(|(words, fix)| {
            let acts = acts.clone();
            // What acts is a button; a way to another place is a link (Design round 96, A1).
            match &fix {
                Fix::Remind(_) => outline_button(words).flex_none().id(("merge-fix", ix)),
                _ => band_link(("merge-fix", ix), words).text_size(px(12.)),
            }
            .on_click(move |_: &ClickEvent, _, cx| acts(Act::GoFix(fix.clone()), cx))
        }))
}

/// A checkbox with its label and, faint, what it is (`the project's default`); `fixed` the host's
/// rule, taking no click.
fn check(
    id: &'static str,
    on: bool,
    fixed: bool,
    text: String,
    sub: String,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(ROW_RADIUS))
        .text_color(theme::body())
        .when(!fixed, |s| s.cursor_pointer())
        .child(artoo_ui_kit::components::checkbox(on).when(fixed, |s| s.opacity(FADED)))
        .child(div().child(keys::text(&text).into_owned()))
        // What it is — the project's default, the host's rule — is in its tooltip.
        .when(!sub.is_empty(), |s| {
            let mut tip = sub.clone();
            tip[..1].make_ascii_uppercase();
            s.tip(tip)
        })
}

/// Where the options each project last merged with are kept.
const CHOICES: &str = "merge-choices.json";

/// The options project `key` last merged with.
fn kept_choice(key: &str) -> Option<MergeChoice> {
    let mut all: std::collections::HashMap<String, MergeChoice> =
        serde_json::from_str(&artoo_core::storage::read(CHOICES)).ok()?;
    all.remove(key)
}

/// Keeps `choice` as the options project `key` last merged with.
fn keep_choice(key: &str, choice: MergeChoice) {
    let mut all: std::collections::HashMap<String, MergeChoice> =
        serde_json::from_str(&artoo_core::storage::read(CHOICES)).unwrap_or_default();
    all.insert(key.to_owned(), choice);
    if let Ok(body) = serde_json::to_string(&all) {
        artoo_core::storage::save(CHOICES, body);
    }
}
