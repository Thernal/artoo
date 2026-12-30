//! The Inbox, a place of the menu (#49), as the requests' page (Design L4, STYLE.md: "notifications listed, the
//! selected one previewed and answerable"): the notifications on the left, New then Read (round 16), each with a face,
//! its source's mark before the time (#197), the one selected on the right (`inbox_view`), its freshness in the head's slot (round 41);
//! Source ▾'s list over it while open. Among them your notes an
//! agent answered (#116): which they are the agents say (`Agents::inbox_answers`, in the tab's services); their rows
//! and previews, the composer and the answers to the clicks come through the tab's `InboxHost`.

use crate::inbox::{InboxRow, InboxView};
use crate::inbox_view::{self, NoticeLook, OnInbox, RowLook, notice_preview, notice_row};
use crate::notices::{Notice, Notices};
use crate::requests::Requests;
use artoo_agents_api::tab::Agents;
use artoo_shell_api::{Frame, Pages, Screen};
use artoo_ui_kit::menu::OwnMenu;
use artoo_ui_kit::room::Heights;
use artoo_ui_kit::room::Widths;
use artoo_ui_kit::{island, motion, px, theme};
use gpui::{
    AnyElement, App, Context, Entity, MouseButton, Render, SharedString, Window, anchored,
    deferred, div, point, prelude::*,
};
use std::rc::Rc;
use std::time::Instant;

pub use artoo_requests_api::InboxHost;

/// Under this the preview's pane is `tight`: its head keeps Done as a tick and Open as one word.
const TIGHT: f32 = 480.;

/// The Inbox in one tab.
pub struct InboxPage {
    notices: Entity<Notices>,
    view: Entity<InboxView>,
    requests: Entity<Requests>,
    frame: Rc<dyn Frame>,
    /// The list's width as last drawn: the room its rows have (#79).
    widths: Widths,
    /// The heights of rows just done, as last drawn: what their gaps close from.
    heights: Heights,
    /// Earlier folded by its band's chevron (Design round 73, A1).
    earlier_shut: Rc<std::cell::Cell<bool>>,
}

/// The Inbox's page in a tab.
pub fn pages(
    notices: Entity<Notices>,
    view: Entity<InboxView>,
    requests: Entity<Requests>,
    frame: Rc<dyn Frame>,
    cx: &mut App,
) -> Pages {
    let services = Rc::downgrade(&frame.services());
    let page = cx.new(|cx| {
        cx.observe(&notices, |_, _, cx| cx.notify()).detach();
        cx.observe(&view, |_, _, cx| cx.notify()).detach();
        cx.observe(&requests, |_, _, cx| cx.notify()).detach();
        InboxPage {
            notices,
            view,
            requests,
            frame,
            widths: Widths::default(),
            heights: Heights::default(),
            earlier_shut: Rc::default(),
        }
    });
    Pages {
        space: artoo_requests_api::INBOX,
        kinds: &[],
        parent: |_| None,
        item: |_| None,
        path: Rc::new(|_, _, _| None),
        screen: |_| Screen::Own,
        row: Rc::new(|_, _, _| None),
        called: |_| "this merge request",
        // The request of the notice picked.
        link: Rc::new(move |_, web, _, cx| {
            let services = services
                .upgrade()
                .ok_or_else(|| "Nothing here has a link".to_owned())?;
            crate::link::inbox_link(web, &services, cx)
        }),
        view: page.into(),
        side: None,
        show: Rc::new(|_, _, _| {}),
        keys: None,
        here: None,
        bar: None,
    }
}

impl Render for InboxPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A row done is drawn until its gap has closed, and the page once more without it.
        if !self.notices.read(cx).leaving(Instant::now()).is_empty() {
            window.request_animation_frame();
        }
        // A column: the page is stretched across to its width, whatever its content's least width.
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.page(cx))
            .children(self.sources(window, cx))
    }
}

impl InboxPage {
    /// Its panes, or the first read's tints over them, or one message when nothing is listed. A read that failed is
    /// said by the head's slot (round 41); with nothing listed, by the message too.
    fn page(&self, cx: &mut Context<Self>) -> AnyElement {
        let services = self.frame.services();
        let Some(host) = services.get::<Rc<dyn InboxHost>>() else {
            return div().into_any_element();
        };
        let on: OnInbox = {
            let host = host.clone();
            Rc::new(move |event, cx| host.act(event, cx))
        };
        // The list's handle first: the tab draws it in its own update.
        let handle = (!host.narrow(cx)).then(|| self.frame.list_handle(cx));
        // The page's header as the list's head (Design round 72 A2), in every state: a filter that leaves nothing,
        // Done, a read that failed keep it the list's width, its Filter and Display where they were (the owner,
        // 2026-12-23).
        let list_head = (!host.narrow(cx))
            .then(|| self.frame.list_head(cx))
            .flatten();
        // Done: the notices marked done in this project, in place of the list.
        if self.view.read(cx).done {
            let base = (self.requests.read(cx).web.as_ref()).map(|w| w.base.clone());
            let done: Vec<Notice> = match base {
                Some(base) => self.notices.update(cx, |ns, _| ns.archived(&base).to_vec()),
                None => Vec::new(),
            };
            let list = done_list(done, crate::parts_done::all(cx), &on);
            return self.beside(list_head, list, handle, cx);
        }
        let cx: &App = cx;
        let answers = (services.get::<Rc<dyn Agents>>())
            .map(|a| a.inbox_answers(cx))
            .unwrap_or_default();
        let parts = crate::inbox::shown_parts(&services, self.view.read(cx).all, cx);
        let (notices, view) = (self.notices.read(cx), self.view.read(cx));
        // The text in the bar's Filter (#197).
        let query = self.frame.filter(cx);
        let rows = view.rows(notices, &answers, &parts, &query, cx);
        // Nothing listed because a read failed is never "nothing" (#185): the message says why.
        let requests = self.requests.read(cx);
        let failed = (requests.error.clone())
            .or_else(|| (notices.failed).then(|| notices.current.why.clone()));
        // Only a host is waited for: without one (no remote, no token, no git) the Inbox has its plugins' and
        // agents' news alone, at once.
        let waiting = requests.available && !notices.loaded;
        let alone = if waiting && rows.is_empty() && (notices.reading() || failed.is_none()) {
            Some(div().flex_1().into_any_element())
        } else if let Some(why) = failed.as_ref().filter(|_| rows.is_empty()) {
            let acts = services.get::<crate::requests::Acts>();
            Some(
                match acts.filter(|_| requests.refused || crate::reach::is_refused(why)) {
                    Some(acts) => island()
                        .flex_1()
                        .child(crate::reach::signed_out("the Inbox", move |cx| {
                            acts(artoo_requests_api::Act::RenewToken, cx)
                        }))
                        .into_any_element(),
                    None => inbox_view::failed(why, &on),
                },
            )
        } else if rows.is_empty() && notices.leaving(Instant::now()).is_empty() {
            let others = !notices.list.is_empty() || !answers.is_empty() || !parts.is_empty();
            let source = (view.filter.source)
                .and_then(|id| {
                    (artoo_shell_api::notices::sources(cx).into_iter()).find(|s| s.id == id)
                })
                .map(|s| crate::inbox::source_name(&s, self.host(cx)));
            Some(inbox_view::empty(
                view.filter,
                source.as_deref(),
                &query,
                others,
                &on,
            ))
        } else {
            None
        };
        // What was kept stays under one band that says its host is away, how old it is and Try again (`reach`).
        let list_head = match failed.filter(|_| alone.is_none() && !notices.reading()) {
            None => list_head,
            Some(why) => {
                let on = on.clone();
                let at = notices.current.read_at;
                let acts = (services.get::<crate::requests::Acts>())
                    .filter(|_| requests.refused || crate::reach::is_refused(&why));
                let band = match acts {
                    Some(acts) => {
                        let host = crate::reach::host_of(requests);
                        crate::reach::expired("inbox-expired", &host, at, move |cx| {
                            acts(artoo_requests_api::Act::RenewToken, cx)
                        })
                    }
                    None => crate::reach::band("inbox-offline", &why, at, move |cx| {
                        on(artoo_requests_api::InboxEvent::Retry, cx)
                    }),
                };
                Some(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .children(list_head)
                        .child(band.m(px(12.)))
                        .into_any_element(),
                )
            }
        };
        let body = match alone {
            Some(alone) => self.beside(list_head, alone, handle, cx),
            None => self.panes(&rows, &answers, &parts, &host, &on, handle, list_head, cx),
        };
        // The first read's tints, over the panes' places; a plugin's rows already there stay in sight.
        let now = Instant::now();
        let clock = &notices.current.clock;
        let phase = clock.phase(now);
        let first = requests.available && !(waiting && !rows.is_empty());
        let tints = (first && phase.skeleton > 0.).then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .flex_col()
                .opacity(phase.skeleton)
                .child(inbox_view::loading(self.frame.list_width(cx)))
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when(first && phase.content < 1., |s| s.opacity(phase.content))
                    .child(body),
            )
            .children(tints)
            .when(first && clock.skeleton_moves(now), |s| {
                s.child(crate::freshness::frames())
            })
            .into_any_element()
    }

    /// The host's name, the requests' notices' source: `GitLab`.
    fn host(&self, cx: &App) -> Option<&'static str> {
        self.requests.read(cx).web.as_ref().map(|w| w.name())
    }

    /// Source ▾'s list while it is open, under it (#197), over a backdrop a press on closes it.
    fn sources(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let services = self.frame.services();
        let Some(host) = services.get::<Rc<dyn InboxHost>>() else {
            return Vec::new();
        };
        let cx: &App = cx;
        let view = self.view.read(cx);
        let (Some(pick), Some(at)) = (view.sources.as_ref(), view.source_at.get()) else {
            return Vec::new();
        };
        let on: OnInbox = Rc::new(move |event, cx| host.act(event, cx));
        let answers = (services.get::<Rc<dyn Agents>>())
            .map(|a| a.inbox_answers(cx))
            .unwrap_or_default();
        let parts = crate::inbox::shown_parts(&services, self.view.read(cx).all, cx);
        let counts = view.counts(self.notices.read(cx), &answers, &parts, cx);
        let sources = crate::inbox::sources(self.host(cx), &counts, cx);
        let card = inbox_view::source_picker(&self.view, pick, &sources, view.filter, &counts, &on);
        let size = window.viewport_size();
        let close = self.view.clone();
        vec![
            deferred(
                anchored()
                    .position(point(gpui::px(0.), gpui::px(0.)))
                    .child(
                        div()
                            .id("inbox-sources-backdrop")
                            .w(size.width)
                            .h(size.height)
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                inbox_view::close_sources(&close, cx)
                            }),
                    ),
            )
            .into_any_element(),
            deferred(
                // Its right end under the button's, over the list, as The Design's 215 opens it.
                anchored()
                    .anchor(gpui::Anchor::TopRight)
                    .position(point(at.right(), at.bottom() + px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(artoo_shell_api::input_box(
                        div().occlude().child(card),
                        crate::inbox::SOURCES,
                        &self.frame,
                    )),
            )
            .with_priority(1)
            .into_any_element(),
        ]
    }

    /// What stands in the list's place — nothing listed, Done, a read that failed — under the list's head, its
    /// width, the preview's pane beside it empty; narrow (no `handle`), the page.
    fn beside(
        &self,
        head: Option<AnyElement>,
        list: AnyElement,
        handle: Option<AnyElement>,
        cx: &App,
    ) -> AnyElement {
        let Some(handle) = handle else {
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(head)
                .child(list)
                .into_any_element();
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                island()
                    .w(px(self.frame.list_width(cx)))
                    .flex_none()
                    .relative()
                    .child(self.widths.measure("inbox"))
                    .children(head)
                    .child(list),
            )
            .child(handle)
            .child(island().flex_1().min_w_0())
            .into_any_element()
    }

    /// The list, and the row selected previewed and answerable.
    #[allow(clippy::too_many_arguments)]
    fn panes(
        &self,
        rows: &[InboxRow],
        answers: &[artoo_core::notice::Answer],
        parts: &[artoo_shell_api::notices::Listed],
        host: &Rc<dyn InboxHost>,
        on: &OnInbox,
        handle: Option<AnyElement>,
        list_head: Option<AnyElement>,
        cx: &App,
    ) -> AnyElement {
        let (notices, view) = (self.notices.read(cx), self.view.read(cx));
        let current = view.current(notices, answers, parts, cx);
        let part =
            |id: u64| (parts.iter()).find(|r| artoo_shell_api::notices::row_id(&r.key) == id);
        // A part's row names its source (`Jira`), as the registry has it.
        let source = |r: &artoo_shell_api::notices::Listed| {
            artoo_shell_api::notices::kind(cx, r.kind).map_or("", |(_, s)| s.name)
        };
        // Its letter (the row's face), its icon (a plugin's tab's, for a preview's face with nobody named) and its kind's
        // badge.
        let marked = |r: &artoo_shell_api::notices::Listed| {
            artoo_shell_api::notices::kind(cx, r.kind)
                .map(|(k, s)| (inbox_view::source_mark(s.name, s.mark), s.icon, k.badge))
                .unwrap_or_default()
        };
        let wide = self.widths.room("inbox").second();
        // The requests' notices' source is their host (`GitLab`).
        let named = self.host(cx).unwrap_or("Merge requests");
        let mut list: Vec<AnyElement> = Vec::new();
        let now = Instant::now();
        // The rows just done, each drawn before the first row older than it.
        let mut leaving: Vec<(bool, &Notice)> = (notices.leaving(now).into_iter())
            .map(|n| (notices.under_new(&n.key), n))
            .collect();
        leaving.sort_by_key(|&(new, n)| std::cmp::Reverse((new, n.created)));
        let mut gone = leaving.into_iter().peekable();
        let gone_row = |n| inbox_view::gone_row(n, named, wide, &self.heights);
        let unread = (rows.iter())
            .filter(|&&r| view.is_fresh(r, notices, answers, parts))
            .count();
        // The rows read before the Inbox was opened, under Earlier.
        let earlier = (rows.iter())
            .filter(|&&r| !view.is_new(r, notices, answers, parts))
            .count();
        // New, then Earlier (Design round 73 A1): `2 unread · Read all` over the new rows, a band over the rest that
        // folds them by its chevron.
        let mut headed = None;
        let shut = self.earlier_shut.get();
        let fold = {
            let (shut, view) = (self.earlier_shut.clone(), self.view.clone());
            Rc::new(move |cx: &mut App| {
                shut.set(!shut.get());
                view.update(cx, |_, cx| cx.notify());
            })
        };
        let mut place = |list: &mut Vec<AnyElement>, new: bool, row: AnyElement| {
            if headed.replace(new) != Some(new) {
                list.push(if new {
                    inbox_view::unread_row(unread, on)
                } else {
                    inbox_view::earlier_band(earlier, shut, fold.clone())
                });
            }
            if new {
                list.push(row);
            } else {
                // Each folds with Earlier, as a requests' group does: every row a child of its own.
                let id = ("inbox-earlier-row", list.len());
                list.push(artoo_ui_kit::fold::content(id, !shut, move || row).into_any_element());
            }
        };
        for &row in rows {
            let at = match row {
                InboxRow::Notice(ix) => notices.list.get(ix).map(|n| n.created),
                InboxRow::Agent(id) => (answers.iter()).find(|a| a.id == id).map(|a| a.at),
                InboxRow::Part(id) => part(id).map(|r| r.at),
            };
            let new = view.is_new(row, notices, answers, parts);
            while let Some((was, n)) =
                gone.next_if(|&(was, n)| at.is_some_and(|at| (was, n.created) >= (new, at)))
            {
                place(&mut list, was, gone_row(n));
            }
            // Several picked: those lit, the one selected among them or not.
            let several = view.picks.many() && view.picks.contains(&row);
            let picked = if view.picks.is_empty() {
                current == Some(row)
            } else {
                view.picks.contains(&row)
            };
            let drawn = match row {
                InboxRow::Notice(ix) => {
                    let look = RowLook {
                        fresh: notices.unread_at(ix),
                        on: picked,
                        picked: several,
                        wide,
                    };
                    let n = &notices.list[ix];
                    let row = notice_row(n, ix, named, look, on);
                    // A notice that just landed fades in where it is.
                    if notices.landed(&n.key, now) {
                        motion::appear(
                            row,
                            SharedString::from(format!("inbox-landed-{}", n.key)),
                            motion::SLOT_FADE,
                            |row, t| row.opacity(t),
                        )
                        .into_any_element()
                    } else {
                        row.into_any_element()
                    }
                }
                InboxRow::Agent(id) => {
                    let look = RowLook {
                        fresh: (answers.iter()).any(|a| a.id == id && !notices.is_read(&a.key)),
                        on: picked,
                        picked: several,
                        wide,
                    };
                    host.answer_row(id, look, cx)
                }
                InboxRow::Part(id) => match part(id) {
                    Some(r) => {
                        let look = RowLook {
                            fresh: notices.part_fresh(r),
                            on: picked,
                            picked: several,
                            wide,
                        };
                        let (mark, _, badge) = marked(r);
                        inbox_view::part_row(r, source(r), &mark, badge, look, on)
                            .into_any_element()
                    }
                    None => div().into_any_element(),
                },
            };
            place(&mut list, new, drawn);
        }
        for (was, n) in gone {
            place(&mut list, was, gone_row(n));
        }
        // Several picked: how many, and what is done to them, in place of one's preview.
        let many = view.picks.many().then(|| {
            let none = inbox_view::picked(view.picks.set().len(), on);
            (None, none)
        });
        // Beside a tool window the pane's head has no room for its words.
        let pane = self.widths.width("inbox-pane");
        let tight = pane > 0. && pane < TIGHT;
        let preview = many
            .or_else(|| {
                current.filter(|r| rows.contains(r)).and_then(|r| match r {
                    InboxRow::Notice(ix) => {
                        let n = notices.list.get(ix)?;
                        // A review request has nothing to answer: no composer is drawn for it.
                        let answerable = n.kind.answerable();
                        let rq = self.requests.read(cx);
                        let look = NoticeLook {
                            request: rq.find(n.iid),
                            facts: rq.rows.facts(n.iid),
                            thread: n.note.and_then(|note| notices.thread_of(n.iid, note)),
                            view,
                            waiting: &rq.waiting,
                            me: rq.login.as_deref().unwrap_or_default(),
                            rich: host.rich(cx),
                            selecting: host.selecting(cx)?,
                            writing: answerable.then(|| host.writing(cx)).flatten(),
                            heights: &rq.page.folding.heights,
                        };
                        // The notice's header stays over its pane as it scrolls (Design round 73 A2).
                        let head = inbox_view::notice_head(n, notices.at, tight, on);
                        Some((
                            Some(head),
                            notice_preview(n, look, on, cx).into_any_element(),
                        ))
                    }
                    // Its head over its pane too, Done and the way to its line in it (Design round 90, A1).
                    InboxRow::Agent(id) => host
                        .answer_preview(id, tight, cx)
                        .map(|(head, p)| (Some(head), p)),
                    // Its head over its pane as a notice's (Design round 90, A4).
                    InboxRow::Part(id) => part(id).map(|r| {
                        let (mark, icon, _) = marked(r);
                        (
                            Some(inbox_view::part_head(r, source(r), &mark, tight, on)),
                            inbox_view::part_preview(r, source(r), (&mark, icon)),
                        )
                    }),
                })
            })
            .unwrap_or_else(|| {
                let none = div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(theme::muted())
                    .child("Choose a notification.")
                    .into_any_element();
                (None, none)
            });
        let (head, preview) = preview;
        let narrow = handle.is_none();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                if narrow {
                    island().flex_1().min_w_0()
                } else {
                    island().w(px(self.frame.list_width(cx))).flex_none()
                }
                .relative()
                .child(self.widths.measure("inbox"))
                .children(list_head)
                .child(
                    div()
                        .id("inbox-list")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb(px(6.))
                        .children(list),
                ),
            )
            // Narrow, the list is the page and a notice opens where it points (#80). Its handle widens or narrows
            // the list, kept for every list page (the developer, 2026-10-23); a double click sets it back.
            .children(handle)
            .children((!narrow).then(|| {
                let own = on.clone();
                island()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    // The menu of what is open; `More`'s place is a button's, 18 over where its menu hangs.
                    .own_menu(move |at, _, cx| {
                        let at = gpui::point(at.x, at.y - px(18.));
                        own(artoo_requests_api::InboxEvent::More(at), cx)
                    })
                    .child(self.widths.measure("inbox-pane"))
                    .children(head)
                    .child(
                        div()
                            .id("inbox-preview")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(preview),
                    )
            }))
            .into_any_element()
    }
}

/// Done (the owner, 2026-12-03): the notices marked done in this project, newest first — what happened, the request,
/// when —; a click opens the request.
fn done_list(
    done: Vec<Notice>,
    parts: Vec<crate::parts_done::DonePart>,
    on: &OnInbox,
) -> AnyElement {
    use artoo_ui_kit::{ROW_RADIUS, controls, format, icons};
    use gpui::{ClickEvent, FontWeight};
    if done.is_empty() && parts.is_empty() {
        return island()
            .flex_1()
            .child(controls::empty_state(
                "archive",
                "Nothing done yet".to_owned(),
                "A notification you mark done (E) is kept here.".to_owned(),
                None,
            ))
            .into_any_element();
    }
    let rows = done.into_iter().rev().enumerate().map(|(n, d)| {
        let on = on.clone();
        let iid = d.iid;
        div()
            .id(("inbox-done-row", n))
            .mx(px(6.))
            .px(px(10.))
            .py(px(8.))
            .flex()
            .items_start()
            .gap(px(10.))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .child(
                icons::icon("circle-check")
                    .mt(px(2.))
                    .size(px(15.))
                    .text_color(theme::added()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .min_w_0()
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::muted())
                                    .child(artoo_ui_kit::words::number(iid)),
                            )
                            .child(
                                artoo_ui_kit::hover::cut(
                                    ("inbox-done-title", n),
                                    artoo_core::emoji::shown(&d.title),
                                )
                                .min_w_0()
                                .font_weight(FontWeight::MEDIUM),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(d.says()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(format::short_ago(d.created)),
            )
            .on_click(move |_: &ClickEvent, _, cx| {
                on(artoo_requests_api::InboxEvent::OpenRequest(iid), cx)
            })
    });
    // A plugin's rows done (#263), each as its own row says it, opened by its plugin while it still lists it.
    let parts = parts.into_iter().rev().enumerate().map(|(n, d)| {
        let on = on.clone();
        let id = artoo_shell_api::notices::row_id(&d.key);
        div()
            .id(("inbox-done-part", n))
            .mx(px(6.))
            .px(px(10.))
            .py(px(8.))
            .flex()
            .items_start()
            .gap(px(10.))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .child(
                icons::icon("circle-check")
                    .mt(px(2.))
                    .size(px(15.))
                    .text_color(theme::added()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        artoo_ui_kit::hover::cut(("inbox-done-part-about", n), d.about)
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(d.says),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(format::short_ago(d.done)),
            )
            .on_click(move |_: &ClickEvent, _, cx| {
                on(artoo_requests_api::InboxEvent::OpenPart(id), cx)
            })
    });
    island()
        .flex_1()
        .child(
            div()
                .id("inbox-done-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .py(px(6.))
                .flex()
                .flex_col()
                .children(rows)
                .children(parts),
        )
        .into_any_element()
}
