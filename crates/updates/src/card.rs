//! A newer Artoo, said in the window (#135): a card over the window the first time a check finds a version —
//! what is new in it and in every release in between, each one's commits folded under it, Download (its page) or Update,
//! Skip this version, Later —, then a mark in the title bar that opens it again. The releases scroll between the
//! card's head and its buttons, a fade at their foot while more is below; ↑ ↓ (j k), space, ⇧space, Home and End
//! scroll them. Artoo → Check for Updates…, ⌘K and Settings → General ask at once. Where Artoo can replace itself
//! (`own`) Download is Update: the download's progress, then Restart to update. Each tab has its own card, mark and Settings line (`parts`), drawn by the shell (#165).

use crate::own::{self, State};
use crate::{CheckForUpdates, Release};
use artoo_hosts_api::connect::Connect;
use artoo_shell_api::{Frame, Overlay, Parts, TitleItem};
use artoo_ui_kit::components::{dialog_card, dialog_title, raised_ground};
use artoo_ui_kit::motion::{self, Folds, Marks};
use artoo_ui_kit::room::Heights;
use artoo_ui_kit::{
    ROW_RADIUS, components, controls, format, hover, icons, keys, markdown, px, theme,
};
use gpui::{
    App, ClickEvent, Context, Entity, FontWeight, KeyDownEvent, MouseButton, ScrollHandle,
    SharedString, Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*,
};
use std::cell::Cell;
use std::rc::Rc;

/// How far ↑ ↓ scroll the releases.
const STEP: f32 = 48.;

/// What the feature draws in a tab: the card, the title bar's mark, Settings' line, the check as an action.
pub(crate) fn parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let open = Rc::new(Cell::new(false));
    let card = cx.new(|_| Card {
        frame,
        open: open.clone(),
        checking: false,
        unfolded: Vec::new(),
        motion: Marks::default(),
        folds: Folds::default(),
        heights: Heights::default(),
        scroll: ScrollHandle::new(),
        more: Rc::default(),
    });
    let mark = cx.new(|cx| Mark::new(card.clone(), cx));
    let status = cx.new(|cx| Status::new(card.clone(), cx));
    let on = |card: &Entity<Card>| card.clone();
    let (key, close, poll, check) = (on(&card), on(&card), on(&card), on(&card));
    let (shot, shot_commits) = (on(&card), on(&card));
    let under = |at| under_way(card.clone(), at);
    let (getting, ready, failed) = (
        under(Under::Getting),
        under(Under::Ready),
        under(Under::Failed),
    );
    Parts {
        title: Some(TitleItem {
            id: "updates",
            name: "A newer version",
            view: mark.into(),
            shown: Rc::new(|_| crate::newest().is_some()),
        }),
        overlay: Some(Overlay {
            view: card.into(),
            open,
            key: Rc::new(move |event, _, cx| key.update(cx, |card, cx| card.key(event, cx))),
            close: Rc::new(move |cx| close.update(cx, |card, cx| card.hide(cx))),
            // A version a check found and no card showed yet opens the card.
            poll: Some(Rc::new(move |cx| {
                if crate::take_news().is_some() {
                    poll.update(cx, |card, cx| card.show(cx));
                }
            })),
        }),
        tool: None,
        tools: Vec::new(),
        // Under the window root's General.
        settings: vec![artoo_shell_api::settings::Rows::new(
            artoo_shell_api::settings::ABOUT,
            10,
            status,
        )],
        actions: vec![(
            Box::new(CheckForUpdates),
            Rc::new(move |_, cx| check.update(cx, |card, cx| card.check_now(cx))),
        )],
        // A newer release's card, from ARTOO_RELEASES_FIXTURE; with its newest release's commits unfolded.
        snapshots: vec![
            (
                "update",
                Rc::new(move |_, cx| {
                    crate::check(None);
                    shot.update(cx, |card, cx| card.show(cx));
                }),
            ),
            // GitHub's limit used up at the last check (Design round 103, B1).
            (
                "update-limit",
                Rc::new(|_, _| crate::sample_limit(format::now() + 25 * 60)),
            ),
            ("update-getting", Rc::new(getting)),
            ("update-ready", Rc::new(ready)),
            ("update-failed", Rc::new(failed)),
            (
                "update-commits",
                Rc::new(move |_, cx| {
                    crate::check(None);
                    shot_commits.update(cx, |card, cx| {
                        card.show(cx);
                        card.unfolded.extend(
                            crate::last().and_then(|c| c.newer.first().map(|r| r.version.clone())),
                        );
                    });
                }),
            ),
        ],
        pages: None,
        inputs: Vec::new(),
        pieces: Vec::new(),
        links: Vec::new(),
        link_kinds: Vec::new(),
        searches: Vec::new(),
        lists: Vec::new(),
        ways: Vec::new(),
        setup: Vec::new(),
        every_key: Vec::new(),
        closing: None,
        row_mark: None,
    }
}

/// Where a picture's update is.
#[derive(Clone, Copy)]
enum Under {
    Getting,
    Ready,
    Failed,
}

/// The card with its newest release's update under way, for a snapshot.
fn under_way(card: Entity<Card>, at: Under) -> impl Fn(&str, &mut App) + use<> {
    move |_, cx| {
        let Some(version) = crate::check(None).newer.first().map(|r| r.version.clone()) else {
            return;
        };
        own::sample(match at {
            Under::Getting => State::Getting { version, size: 0 },
            Under::Ready => State::Ready {
                version,
                app: Default::default(),
            },
            Under::Failed => State::Failed {
                version,
                why: "the download failed: offline".to_owned(),
            },
        });
        card.update(cx, |card, cx| card.show(cx));
    }
}

/// The card: whether it is open, the releases whose commits are unfolded and how they fold, and their scroll;
/// whether a check asked from here is under way.
pub(crate) struct Card {
    frame: Rc<dyn Frame>,
    open: Rc<Cell<bool>>,
    checking: bool,
    unfolded: Vec<semver::Version>,
    /// A release's commits fold in size and alpha (#110): its toggle's mark, what each fold was last drawn as, its
    /// height then.
    motion: Marks,
    folds: Folds,
    heights: Heights,
    scroll: ScrollHandle,
    /// More of the releases below what shows: the fade at their foot. Set as they are drawn.
    more: Rc<Cell<bool>>,
}

impl Card {
    /// Opens it afresh: folded, at the top. The tab is not asked to draw (the caller may be the tab).
    fn show(&mut self, cx: &mut Context<Self>) {
        self.open.set(true);
        self.unfolded.clear();
        self.folds = Folds::default();
        self.scroll = ScrollHandle::new();
        self.more.set(false);
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.open.set(false);
        cx.notify();
    }

    /// Opened or closed by the card itself: the tab draws it or stops.
    fn show_here(&mut self, cx: &mut Context<Self>) {
        self.show(cx);
        self.frame.redraw(cx);
    }

    fn hide_here(&mut self, cx: &mut Context<Self>) {
        self.hide(cx);
        self.frame.redraw(cx);
    }

    /// The card's keys: esc closes it, the rest scroll the releases.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let s = &self.scroll;
        let (y, max) = (f32::from(s.offset().y), f32::from(s.max_offset().y));
        let page = f32::from(s.bounds().size.height) * 0.85;
        let shift = event.keystroke.modifiers.shift;
        let to = match event.keystroke.key.as_str() {
            "escape" => return self.hide(cx),
            "down" | "j" => y - f32::from(px(STEP)),
            "up" | "k" => y + f32::from(px(STEP)),
            "space" if shift => y + page,
            "space" | "pagedown" => y - page,
            "pageup" => y + page,
            "home" => 0.,
            "end" => -max,
            _ => return,
        };
        s.set_offset(point(s.offset().x, gpui::px(to.clamp(-max, 0.))));
        cx.notify();
    }

    /// Artoo → Check for Updates…, ⌘K, Settings' Check now: asks GitHub now and opens the card,
    /// a skipped version too, or says this one is the newest.
    fn check_now(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        cx.notify();
        let team = artoo_hosts_api::team::get(cx);
        cx.spawn(async move |this, cx| {
            let check = cx
                .background_executor()
                .spawn(async move { crate::check(team.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                this.checking = false;
                match (&check.error, check.newer.is_empty()) {
                    (_, false) => this.show_here(cx),
                    // GitHub's limit: signing in lifts it, and the check goes on (Design round 103).
                    (Some(_), true) if check.limit.is_some_and(|l| l.lifts) => {
                        let again = cx.entity().downgrade();
                        this.sign_in(
                            Rc::new(move |cx| {
                                again.update(cx, |card, cx| card.check_now(cx)).ok();
                            }),
                            cx,
                        );
                    }
                    (Some(e), true) => this
                        .frame
                        .error(format!("Could not ask GitHub for releases: {e}").into(), cx),
                    (None, true) => this.frame.toast(
                        format!("Artoo {} is the newest", crate::current()).into(),
                        cx,
                    ),
                }
                cx.notify();
                cx.refresh_windows();
            })
            .ok();
        })
        .detach();
    }

    /// Signing in on GitHub, over the page; `then` once it is done.
    fn sign_in(&self, then: Rc<dyn Fn(&mut App)>, cx: &mut Context<Self>) {
        if let Some(connect) = self.frame.services().get::<Rc<dyn Connect>>() {
            cx.defer(move |cx| connect.lift(then, cx));
        }
    }

    /// Skip this version on the left; Later and what gets it on the right; why the last try failed over them.
    fn render_buttons(&self, newest: &Release, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let skipped = newest.version.clone();
        let state = match own::can(newest) {
            true => own::state(&newest.version),
            false => State::Idle,
        };
        let under_way = matches!(state, State::Getting { .. } | State::Ready { .. });
        let failed = match &state {
            State::Failed { why, .. } => Some(why.clone()),
            _ => None,
        };
        let acts: Vec<gpui::AnyElement> = match &state {
            _ if !own::can(newest) => vec![self.download(newest, true, cx).into_any_element()],
            State::Idle => vec![self.update_button("Update", newest, cx).into_any_element()],
            State::Failed { .. } => vec![
                self.download(newest, false, cx).into_any_element(),
                self.update_button("Try again", newest, cx)
                    .into_any_element(),
            ],
            State::Getting { version, size } => {
                vec![getting(own::share(version, *size)).into_any_element()]
            }
            State::Ready { .. } => vec![
                button("update-restart", "Restart to update", true)
                    .on_click(|_: &ClickEvent, _, cx| own::restart(cx))
                    .into_any_element(),
            ],
        };
        div()
            .pt(px(10.))
            .border_t_1()
            .border_color(theme::island_border())
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(failed.map(|why| {
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(theme::attention_text())
                    .child(
                        icons::icon("triangle-alert")
                            .mt(px(2.))
                            .flex_none()
                            .size(px(12.))
                            .text_color(theme::attention_text()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(format!("Not updated — {why}.")),
                    )
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .when(!under_way, |s| {
                        s.child(button("update-skip", "Skip this version", false).on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                crate::skip(&skipped);
                                this.hide_here(cx);
                            }),
                        ))
                    })
                    .child(div().flex_1())
                    .child(
                        button("update-later", "Later", false)
                            .child(keys::caps("esc", keys::On::Plain))
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.hide_here(cx)),
                            ),
                    )
                    .children(acts),
            )
    }

    /// Its page on GitHub.
    fn download(
        &self,
        newest: &Release,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let url = newest.url.clone();
        let ink = match primary {
            true => theme::on_accent(),
            false => theme::muted(),
        };
        button("update-download", "Download", primary)
            .child(icons::icon("external").size(px(13.)).text_color(ink))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.open_url(&url);
                this.hide_here(cx);
            }))
    }

    fn update_button(
        &self,
        label: &'static str,
        newest: &Release,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let release = newest.clone();
        button("update-now", label, true).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            own::start(&release, cx);
            cx.notify();
        }))
    }
}

/// The download on its way; all of it here, its signature is checked and it is unpacked.
fn getting(share: f32) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(6.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(if share < 1. {
            format!("Downloading {:.0}%", (share * 100.).floor())
        } else {
            "Checking…".to_owned()
        })
        .child(components::wave(120., share, theme::accent()))
}

impl Render for Card {
    /// The newest version, then what is new in each release newer than this build.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let newer = crate::last().map(|c| c.newer).unwrap_or_default();
        let Some(newest) = newer.first().filter(|_| self.open.get()).cloned() else {
            return div().into_any_element();
        };
        let current = crate::current();
        let selecting = self.frame.selecting(cx);
        let releases = newer.iter().map(|r| {
            let open = self.unfolded.contains(&r.version);
            let version = r.version.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .pb(px(14.))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(r.version.to_string()),
                        )
                        .children(r.published.map(|t| {
                            div()
                                .text_size(px(11.))
                                .text_color(theme::faint())
                                .child(format::ago(t))
                        })),
                )
                .child(if r.notes.is_empty() {
                    div()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child("No notes for this release.")
                        .into_any_element()
                } else {
                    markdown::body(
                        &r.notes,
                        true,
                        format!("update-notes-{}", r.version),
                        None,
                        selecting.clone(),
                        cx,
                    )
                })
                .when(r.count > 0, |s| {
                    let key = format!("update-commits-{}", r.version);
                    let moving = self.motion.recent(&key);
                    // The commits fold in size and alpha, the space above them inside, so none is left once they
                    // are shut (#110); the chevron turns as they do. Shut and still, they are not drawn.
                    let commits =
                        (open || moving).then(|| {
                            motion::folding(
                                &self.folds,
                                &self.heights,
                                moving,
                                key.clone(),
                                open,
                                div().pt(px(6.)).pl(px(18.)).text_size(px(12.)).child(
                                    markdown::body(
                                        &r.commits,
                                        true,
                                        key.clone(),
                                        None,
                                        selecting.clone(),
                                        cx,
                                    ),
                                ),
                            )
                        });
                    let mark = key.clone();
                    s.child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                artoo_ui_kit::components::fold_head(
                                    format::plural(r.count, "commit"),
                                    None,
                                    Some(!open),
                                )
                                .id(SharedString::from(key.clone()))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        if let Some(ix) =
                                            this.unfolded.iter().position(|v| *v == version)
                                        {
                                            this.unfolded.remove(ix);
                                        } else {
                                            this.unfolded.push(version.clone());
                                        }
                                        this.motion.mark(mark.clone());
                                        motion::redraw_after(cx);
                                        cx.notify();
                                    },
                                )),
                            )
                            .children(commits.flatten()),
                    )
                })
        });
        let since = newest
            .published
            .map(|t| format!(" · out {}", format::ago(t)))
            .unwrap_or_default();
        raised_ground("update-backdrop")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.hide_here(cx)),
            )
            .child(
                dialog_card(620.)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(dialog_title(format!("Artoo {} is out", newest.version)))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme::muted())
                                    .child(format!("You have {current}{since}")),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .border_t_1()
                            .border_color(theme::island_border())
                            .child(
                                div()
                                    .id("update-releases")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .pt(px(12.))
                                    .children(releases),
                            )
                            .children(self.more.get().then(fade))
                            .child(watch_more(self.scroll.clone(), self.more.clone())),
                    )
                    .child(self.render_buttons(&newest, cx)),
            )
            .into_any_element()
    }
}

/// The title bar's mark of a newer version (not one skipped): a click opens the card.
struct Mark {
    card: Entity<Card>,
}

impl Mark {
    fn new(card: Entity<Card>, cx: &mut Context<Self>) -> Self {
        cx.observe(&card, |_, _, cx| cx.notify()).detach();
        Self { card }
    }
}

impl Render for Mark {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(release) = crate::newest() else {
            return div().into_any_element();
        };
        // Closed while it came: the mark says it is here.
        let ready = matches!(own::state(&release.version), State::Ready { .. });
        let (tip, label): (SharedString, String) = if ready {
            (
                format!("Artoo {} is ready — restart to update", release.version).into(),
                format!("Restart for {}", release.version),
            )
        } else {
            (
                format!(
                    "Artoo {} is out — what is new, and the update",
                    release.version
                )
                .into(),
                release.version.to_string(),
            )
        };
        div()
            .id("update-mark")
            .flex_none()
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(5.))
            .px_2()
            .rounded(px(ROW_RADIUS))
            .text_size(px(11.))
            .text_color(theme::accent_text())
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .tooltip_show_delay(hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
            .child(
                icons::icon("update")
                    .size(px(14.))
                    .text_color(theme::accent_text()),
            )
            .child(label)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.card.update(cx, |card, cx| card.show_here(cx));
            }))
            .into_any_element()
    }
}

/// Settings → General, under Check for updates: this build, what the last check said, and Check now.
struct Status {
    card: Entity<Card>,
}

impl Status {
    fn new(card: Entity<Card>, cx: &mut Context<Self>) -> Self {
        cx.observe(&card, |_, _, cx| cx.notify()).detach();
        Self { card }
    }
}

impl Render for Status {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let check = crate::last();
        let checking = self.card.read(cx).checking;
        let said = if checking {
            "checking…".to_owned()
        } else {
            match &check {
                None => "not checked yet".to_owned(),
                Some(c) => {
                    let when =
                        c.at.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| format::ago(d.as_secs() as i64))
                            .unwrap_or_default();
                    match (c.newer.first(), &c.error) {
                        (Some(r), _) => format!("{} is out · checked {when}", r.version),
                        (None, Some(e)) => format!("{e} · {when}"),
                        (None, None) => format!("the newest · checked {when}"),
                    }
                }
            }
        };
        let newer = check.as_ref().is_some_and(|c| !c.newer.is_empty());
        // GitHub's limit, while it holds: what happened and until when, and the one way on (Design round 103, B1).
        let limit = (check.and_then(|c| c.limit))
            .filter(|l| !newer && !checking && l.until > format::now());
        // About's first row (Design round 74 A1): the release, then what the last check said and the build under it;
        // Check now at its end.
        let said = format!(
            "{}{} · build {}",
            said[..1].to_uppercase(),
            &said[1..],
            artoo_core::commit()
        );
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme::text())
                            .child(format!("Artoo {}", artoo_core::release())),
                    )
                    .child(match limit {
                        Some(limit) => limit_line(limit.until).into_any_element(),
                        None => hover::cut("version-line", said)
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .into_any_element(),
                    }),
            )
            .when(newer, |s| {
                s.child(
                    text_button("update-whats-new", "What's new").on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.card.update(cx, |card, cx| card.show_here(cx));
                        },
                    )),
                )
            })
            .child(match limit {
                Some(limit) if limit.lifts => outlined("update-sign-in", "Sign in")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.card
                            .update(cx, |card, cx| card.sign_in(Rc::new(|_| {}), cx));
                    }))
                    .into_any_element(),
                // The account's own limit: nothing but to wait, and the check is made by itself then.
                Some(_) => components::button_off(
                    "update-check-now",
                    components::Kind::Outlined,
                    components::Size::Row,
                )
                .child("Check now")
                .into_any_element(),
                None => outlined("update-check-now", "Check now")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.card.update(cx, |card, cx| card.check_now(cx));
                    }))
                    .into_any_element(),
            })
    }
}

fn outlined(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    components::button_with(
        id,
        components::Kind::Outlined,
        components::Size::Row,
        None,
        label,
    )
}

/// GitHub's limit under the version, as a plugin's fault stands under its name, and until when.
fn limit_line(until: i64) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_color(theme::attention_text())
                .child(
                    icons::icon("triangle-alert")
                        .size(px(12.))
                        .text_color(theme::attention_text()),
                )
                .child("GitHub's limit is used up"),
        )
        .child(controls::back_at(until))
}

/// The fade at the foot of the releases while more is below.
fn fade() -> impl IntoElement {
    let ground = theme::panel();
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(40.))
        .bg(linear_gradient(
            180.,
            linear_color_stop(gpui::Rgba { a: 0., ..ground }, 0.),
            linear_color_stop(ground, 1.),
        ))
}

/// Laid over the releases (their parent `relative`): whether more of them is below, kept in `more`
/// as they are drawn; a change draws the window again, so the fade comes or goes.
fn watch_more(scroll: ScrollHandle, more: Rc<Cell<bool>>) -> impl IntoElement {
    canvas(
        move |_, window, _| {
            let max = f32::from(scroll.max_offset().y);
            let below = max > 1. && f32::from(scroll.offset().y) > 1. - max;
            if more.replace(below) != below {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A button of the card, as the naming card's.
fn button(id: &'static str, label: &'static str, primary: bool) -> gpui::Stateful<gpui::Div> {
    use artoo_ui_kit::components::{self, Kind, Size};
    let kind = if primary {
        Kind::Primary
    } else {
        Kind::Outlined
    };
    components::button_with(id, kind, Size::Row, None, label)
}

/// A quiet word that acts, in a settings line.
fn text_button(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    use artoo_ui_kit::components::{self, Kind, Size};
    components::button_with(id, Kind::Quiet, Size::Row, None, label).text_color(theme::link())
}
