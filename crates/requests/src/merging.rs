//! Merge's card (#164 B): From → Into, what the host allows, the message, before a merge goes. What goes is
//! the head the page shows, so a push nobody has seen is refused (`merge`). The card keeps its message's caret
//! itself; the tab gives it the keyboard and answers what it asks (`Act`), and hears the host merged
//! (`Event::Merged`).

use crate::merge::{self, Merge, MergeChoice, Method, Squash};
use crate::requests::{Act, Acts, Event, Requests};
use crate::waiting::FADED;
use artoo_hosts_api::Host;
use artoo_ui_kit::discussion::{Kind, button};
use artoo_ui_kit::format::plural;
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::input::Area;
use artoo_ui_kit::input::{self, Edit};
use artoo_ui_kit::{ROW_RADIUS, icons, keys, px, theme, tokens};
use gpui::{
    ClickEvent, Context, FontWeight, KeyDownEvent, MouseButton, SharedString, div, prelude::*,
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

/// Where Merge's menu stands: under the bar, its right edge at Merge ▾'s.
const MENU_TOP: f32 = 84.;
const MENU_RIGHT: f32 = 96.;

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
        let Some(card) = self.merging.as_mut().filter(|c| !c.busy) else {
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
        // Its menu's head (Design round 86 C1): nothing in the way, a tick; or that it waits for the pipeline.
        let waits = merge.when_pipeline_succeeds;
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .pt(px(10.))
            .pb(px(2.))
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(if waits {
                icons::icon("clock")
                    .size(px(14.))
                    .text_color(theme::added())
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(theme::added())
                    .child(icons::icon("check").size(px(11.)).text_color(theme::base()))
                    .into_any_element()
            })
            .child(if waits {
                "It merges when the pipeline succeeds"
            } else {
                "Nothing holds it"
            });
        // The route, then its two facts as glyphs with their sentences in tooltips (Design M2).
        let fact = |id: &'static str, icon: &'static str, text: String, tip: String| {
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(icons::icon(icon).size(px(14.)).text_color(theme::muted()))
                .child(text)
                .tip(tip)
        };
        // Each branch in its chip, as the page's are (Design round 86 C1).
        let chip = |name: &str, branch: bool| {
            div()
                .flex_none()
                .min_w_0()
                .h(px(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(tokens::RADIUS_XS))
                .bg(theme::overlay(6))
                .when(branch, |s| {
                    s.child(
                        icons::icon("branch")
                            .size(px(12.))
                            .text_color(theme::faint()),
                    )
                })
                .child(
                    artoo_ui_kit::hover::cut(
                        SharedString::from(format!("merge-chip-{name}")),
                        name.to_owned(),
                    )
                    .min_w_0()
                    .font_family(theme::code_font())
                    .text_size(px(12.)),
                )
        };
        let route = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(chip(&m.source, true))
            .child(
                icons::icon("arrow-right")
                    .flex_none()
                    .size(px(13.))
                    .text_color(theme::faint()),
            )
            .child(chip(&m.target, false))
            .child(div().flex_1())
            .child(fact(
                "merge-commits",
                "commit",
                commits.to_string(),
                plural(commits, "commit"),
            ))
            .children(version.clone().map(|v| {
                div().ml(px(8.)).child(fact(
                    "merge-version",
                    "layers",
                    v.clone(),
                    format!("{v}, the latest you have"),
                ))
            }));
        let label = |text: &'static str| {
            div()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(text)
        };
        let field_row = || div().flex().flex_col().gap(px(6.));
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
                    check(
                        "merge-squash",
                        on,
                        fixed,
                        format!("Squash the {n} into one"),
                        sub,
                    )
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
        if !checks.is_empty() {
            options.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(checks)
                    .into_any_element(),
            );
        }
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
            let field = card.area.field(
                &card.merge.message,
                active,
                "Empty: the project's own message",
                true,
                |rq| rq.merging.as_mut().map(|c| &mut c.area),
                cx,
            );
            field_row().child(label("Commit message")).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .py(px(5.))
                    .min_h(px(84.))
                    .flex()
                    .items_start()
                    .rounded(px(ROW_RADIUS))
                    .border_2()
                    .border_color(if active {
                        theme::focus()
                    } else {
                        theme::island_border()
                    })
                    .bg(theme::base())
                    .cursor_text()
                    .child(field),
            )
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(12.))
            .pt(px(6.))
            .pb(px(12.))
            .child(route)
            .child(div().h(px(1.)).mx(px(-12.)).bg(theme::island_border()))
            .children(options)
            .child(message)
            .children(card.error.clone().map(|e| {
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ROW_RADIUS))
                    .border_1()
                    .border_color(theme::removed())
                    .text_size(px(12.))
                    .text_color(theme::removed())
                    .child(div().flex_1().min_w_0().child(e))
                    .when(card.moved, |s| {
                        s.child(
                            button(
                                "merge-new-version",
                                "Show the new version",
                                None,
                                Kind::Plain,
                            )
                            .on_click({
                                let acts = acts.clone();
                                move |_: &ClickEvent, _, cx| acts(Act::ShowNewVersion, cx)
                            }),
                        )
                    })
            }));
        let after = version.unwrap_or_else(|| "this version".to_owned());
        let go = match (card.busy, merge.when_pipeline_succeeds) {
            (true, _) => "Merging…",
            (false, true) => "Merge when it succeeds",
            (false, false) => "Merge",
        };
        // The sentence beside the buttons is Merge's tooltip: what it does, and when it refuses.
        let into = format!(
            "Merges {after} into {}\nEveryone sees it, and it cannot be undone.\nA push after {after} makes it refuse.",
            m.target
        );
        // Merge is its menu's last row, what it does in its tooltip (Design round 86 C1).
        let foot = div()
            .p(px(4.))
            .border_t_1()
            .border_color(theme::island_border())
            .child(
                div()
                    .id("merge-go")
                    .h(px(32.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    .when(card.busy, |s| s.opacity(FADED))
                    .child(
                        icons::icon("merge")
                            .size(px(14.))
                            .text_color(theme::added()),
                    )
                    .child(div().flex_1().text_color(theme::text()).child(go))
                    .children((!card.busy).then(|| keys::caps("⌘↵", keys::On::Plain)))
                    .tip(into)
                    .on_click(move |_: &ClickEvent, _, cx| acts(Act::RunMerge, cx)),
            );
        Some(
            // A menu under the bar's Merge ▾ (Design round 86 C1); a press beside it closes it.
            div()
                .id("merge-backdrop")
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
                        .top(px(MENU_TOP))
                        .right(px(MENU_RIGHT))
                        .w(px(372.))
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
                        .child(foot),
                ),
        )
    }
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
    let ink = if fixed {
        theme::faint()
    } else {
        theme::accent()
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .when(!fixed, |s| s.cursor_pointer())
        .child(
            div()
                .flex_none()
                .size(px(14.))
                .rounded(px(3.))
                .border_2()
                .border_color(if on { ink } else { theme::faint() })
                .when(on, |s| s.bg(ink))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.))
                .text_color(theme::base())
                .child(if on { "✓" } else { "" }),
        )
        .child(div().child(keys::text(&text).into_owned()))
        // What it is — the project's default, the host's rule — is a gear after it, said in the tooltip.
        .when(!sub.is_empty(), |s| {
            let mut tip = sub.clone();
            tip[..1].make_ascii_uppercase();
            s.child(
                icons::icon("settings")
                    .size(px(13.))
                    .text_color(theme::faint()),
            )
            .tip(tip)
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
