//! Report a problem (#118) in a tab: a tool window on the right, in every space — a title and a
//! description, what goes with them (the version always; the system, the log's last lines and the
//! window's picture ticked to begin with), the issue exactly as it goes, and Send: to the relay,
//! which files it in the project's private reports, or GitHub's new-issue page, filled in. An
//! agent's chat that hit an error drafts one (`report_problem`); it opens here, purple, and goes
//! only when sent. Its top level lists the reports sent from here and what became of them, Sent and Archived, New
//! report in its head; the form and a report sent each open one level down (Design round 68, A1 to A4).

use crate::{Draft, ReportProblem, Scrub, Sent};
use artoo_core::textedit::TextEdit;
use artoo_core::{applog, platform};
use artoo_shell_api::{Frame, Level, MenuItem, Parts, Toast, Tool};
use artoo_ui_kit::controls::{bar_button, chip, group, tool_foot};
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::input::{self, Edit, Lines, Look};
use artoo_ui_kit::{ROW_RADIUS, format, hover, icons, px, theme};
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, KeyDownEvent, MouseButton, SharedString,
    Window, div, prelude::*,
};
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

/// The tool window's id: the layout keeps it open by it.
const ID: &str = "report";

/// How often an agent's draft is looked for (the agents' beat).
const BEAT: Duration = Duration::from_secs(2);

/// What the feature draws in a tab: the tool window, and Report a problem as an action.
pub(crate) fn parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let typing = Rc::new(Cell::new(true));
    let report = cx.new(|cx| Report::new(frame, typing.clone(), cx));
    let (opened, key, run) = (report.clone(), report.clone(), report.clone());
    let (leveled, acting) = (report.clone(), report.clone());
    Parts {
        tool: Some(Tool {
            id: ID,
            icon: "flag",
            tip: "Report a problem  ⌥⌘/",
            title: "Report a problem",
            heading: None,
            spaces: &[],
            not_in: &[],
            on_pages: false,
            // On the stripe after Agents (the owner, 2026-12-03); Help → Report a Problem…, ⌘K and ⌥⌘/ open it too.
            stripe: true,
            order: 25,
            badge: None,
            count: None,
            view: report.into(),
            // The window's picture is taken before the report's window is drawn over it.
            opened: Rc::new(move |cx| {
                opened.update(cx, |r, cx| {
                    r.prepare(cx);
                    r.refresh_states(cx);
                })
            }),
            closed: Rc::new(|_| {}),
            typing,
            key: Rc::new(move |event, _, cx| key.update(cx, |r, cx| r.key(event, cx))),
            list_key: None,
            // The form and a report sent are one level down, under the list (Design round 68, A2 to A4).
            level: Some(Rc::new(move |cx| {
                let name = match leveled.read(cx).shown() {
                    Page::New if !leveled.read(cx).sent.is_empty() => "New report".to_owned(),
                    Page::Sent(id) => id,
                    _ => return None,
                };
                let back = leveled.clone();
                Some(Level {
                    name,
                    icon: None,
                    back: Rc::new(move |cx| back.update(cx, |r, cx| r.go(Page::List, cx))),
                })
            })),
            // New report in the list's head (A1).
            actions: Some(Rc::new(move |cx| {
                // A report sent that is public: ↗ where it is, in the head (A3).
                if let Page::Sent(id) = acting.read(cx).shown() {
                    let url = (acting.read(cx).sent.iter())
                        .find(|s| s.id == id)
                        .map(|s| s.url.clone())
                        .filter(|u| !u.is_empty());
                    return url
                        .map(|url| {
                            use artoo_ui_kit::components::{Size, icon_button};
                            use artoo_ui_kit::hover::Hover as _;
                            icon_button("report-open", "external", Size::Inner)
                                .tip("Open where it is public")
                                .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&url))
                                .into_any_element()
                        })
                        .into_iter()
                        .collect();
                }
                if acting.read(cx).shown() != Page::List {
                    return Vec::new();
                }
                let new = acting.clone();
                vec![
                    bar_button("report-new", "New report", "", false)
                        .on_click(move |_: &ClickEvent, _, cx| new.update(cx, |r, cx| r.write(cx)))
                        .into_any_element(),
                ]
            })),
            head: None,
        }),
        actions: vec![(
            Box::new(ReportProblem),
            Rc::new(move |_, cx| run.update(cx, |r, cx| r.open(cx))),
        )],
        ..Default::default()
    }
}

/// What the window shows (Design round 68): the reports sent, the form one level down, or one report sent.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
enum Page {
    #[default]
    List,
    New,
    Sent(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Focus {
    #[default]
    Title,
    Description,
    /// The answer to the team under a sent report's thread (Design round 68, A3).
    Answer,
}

/// The report being written in a tab, and the reports sent from here.
pub(crate) struct Report {
    frame: Rc<dyn Frame>,
    draft: Draft,
    focus: Focus,
    /// The field with the keyboard: its caret, selection and undo; a wrapped one's layout, a one-line one's
    /// sideways offset.
    edit: TextEdit,
    lines: Lines,
    scroll: Rc<Cell<f32>>,
    /// The window as it was when the report was opened, before the report's window showed.
    picture: Option<Vec<u8>>,
    /// "macOS 15.1 · Mac15,3", read once.
    system: String,
    sending: bool,
    /// What the last send said: the id it was kept as, or why it was not.
    said: Option<Result<String, String>>,
    /// Whether it is being written (nothing sent yet): the shell gives it typed keys then.
    typing: Rc<Cell<bool>>,
    sent: Vec<Sent>,
    /// The extras have been ticked once: a later draft keeps what was unticked.
    ready: bool,
    /// Agents' drafts taken from the agents but not shown yet: the one in hand is never replaced.
    waiting: VecDeque<artoo_agents_api::ReportDraft>,
    /// The issue as it goes, the log's lines in it, unfolded: it starts folded (the owner, 2026-12-03).
    preview_open: bool,
    page: Page,
    /// The list shows the archived ones.
    archived: bool,
    /// Your answer to the team, being written under a sent report's thread; whether it is going, and why the last did
    /// not go.
    answer: String,
    answering: bool,
    answer_failed: Option<String>,
}

/// An extra of a report: its words, whether it goes, and why not when it can't.
struct Extra {
    id: &'static str,
    /// Its name as the report's page says it went (`Device info`).
    name: &'static str,
    what: String,
    why: String,
    on: bool,
    fixed: bool,
}

impl Report {
    /// The report of a tab; it looks for an agent's draft on the agents' beat.
    fn new(frame: Rc<dyn Frame>, typing: Rc<Cell<bool>>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                if this.update(cx, |r, cx| r.take_drafts(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        Self {
            frame,
            draft: Draft::default(),
            focus: Focus::Title,
            edit: TextEdit::default(),
            lines: Rc::default(),
            scroll: Rc::default(),
            picture: None,
            system: String::new(),
            sending: false,
            said: None,
            typing,
            sent: Vec::new(),
            ready: false,
            waiting: VecDeque::new(),
            preview_open: false,
            page: Page::List,
            archived: false,
            answer: String::new(),
            answering: false,
            answer_failed: None,
        }
    }

    /// The page shown (`page_shown`).
    fn shown(&self) -> Page {
        page_shown(&self.page, &self.sent)
    }

    /// `page` shown; typed keys go to the window only on the form.
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        if self.focus == Focus::Answer {
            self.focus = Focus::Title;
        }
        self.typing.set(self.shown() == Page::New);
        // A report sent, opened: its thread read again.
        if matches!(self.shown(), Page::Sent(_)) {
            self.refresh_states(cx);
        }
        cx.notify();
    }

    /// New report: the form, its title with the keyboard.
    fn write(&mut self, cx: &mut Context<Self>) {
        self.say(None);
        self.prepare(cx);
        self.go(Page::New, cx);
        self.set_focus(Focus::Title, cx);
    }

    /// What the last send said; one that went ends the writing.
    fn say(&mut self, said: Option<Result<String, String>>) {
        self.typing.set(!matches!(said, Some(Ok(_))));
        self.said = said;
    }

    /// The field with the keyboard starts over: its caret at the end of its text.
    fn reset_edit(&mut self) {
        self.edit = TextEdit::default();
        self.scroll.set(0.);
    }

    /// The report gets ready to be written: the extras ticked, the system read, the window's
    /// picture taken now — before the report's own window is drawn over it.
    fn prepare(&mut self, cx: &App) {
        if !self.ready {
            self.ready = true;
            self.draft.system = true;
            self.draft.log = true;
            self.draft.picture = true;
            self.sent = crate::sent();
        }
        if self.system.is_empty() {
            self.system = crate::with_plugins(crate::system(), &artoo_plugin_api::loaded(cx));
        }
        if !self.sending && !matches!(self.said, Some(Ok(_))) {
            self.picture = platform::window_picture();
        }
        self.focus = Focus::Title;
        self.reset_edit();
    }

    /// Help → Report a problem, ⌘K: the tool window; with no repository open, GitHub's page.
    fn open(&mut self, cx: &mut Context<Self>) {
        if self.frame.places(cx).root.is_none() {
            self.prepare(cx);
            return self.in_browser(cx);
        }
        self.go(Page::New, cx);
        self.frame.show_tool(Some(ID), cx);
    }

    /// Agents' drafts (`report_problem`): they queue; one opens to be checked when nothing is in hand.
    fn take_drafts(&mut self, cx: &mut Context<Self>) {
        let fresh = artoo_agents_api::get(cx).take();
        let any = !fresh.is_empty();
        self.waiting.extend(fresh);
        if !self.show_next(cx) && any {
            cx.notify();
        }
    }

    /// Whether the writing in hand is the reviewer's to finish: words typed, not sent yet.
    fn in_hand(&self) -> bool {
        in_hand(
            matches!(self.said, Some(Ok(_))),
            &self.draft.title,
            &self.draft.description,
        )
    }

    /// The next waiting draft opens, unless a report is in hand; whether one opened.
    fn show_next(&mut self, cx: &mut Context<Self>) -> bool {
        if self.in_hand() {
            return false;
        }
        let Some(d) = self.waiting.pop_front() else {
            return false;
        };
        self.prepare(cx);
        self.say(None);
        self.draft.title = d.title;
        self.draft.description = d.description;
        self.draft.by = Some(d.by.clone());
        self.reset_edit();
        self.go(Page::New, cx);
        self.frame.toast(
            Toast::new(format!("{} drafted a report", d.by)).about("check it, then send it"),
            cx,
        );
        if self.frame.places(cx).root.is_some() {
            self.frame.show_tool(Some(ID), cx);
        }
        cx.notify();
        true
    }

    /// What a report must not carry here: the hosts of the remotes and of the tokens kept, the
    /// projects' names and paths.
    fn scrub(&self, cx: &App) -> Scrub {
        let places = self.frame.places(cx);
        let mut hosts = Vec::new();
        let mut projects = Vec::new();
        if let Some(web) = &places.web {
            hosts.extend(places.host.clone());
            if let Some((_, path)) = web
                .base
                .split_once("://")
                .and_then(|(_, rest)| rest.split_once('/'))
            {
                projects.push(path.to_owned());
                projects.extend(path.rsplit('/').next().map(str::to_owned));
            }
        }
        if let Some(dir) = std::env::home_dir().map(|h| h.join(".config/artoo/tokens"))
            && let Ok(entries) = std::fs::read_dir(dir)
        {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let host = name
                    .strip_prefix("https___")
                    .or_else(|| name.strip_prefix("http___"))
                    .unwrap_or(&name);
                hosts.push(host.split('_').next().unwrap_or(host).to_owned());
            }
        }
        for path in places
            .root
            .iter()
            .chain(places.project.iter())
            .chain(&places.recent)
        {
            projects.extend(path.file_name().map(|n| n.to_string_lossy().into_owned()));
        }
        Scrub::new(hosts, projects)
    }

    /// The issue's body as it goes.
    fn body(&self, cx: &App) -> String {
        let log = if self.draft.log {
            applog::tail(crate::LOG_LINES)
        } else {
            Vec::new()
        };
        crate::body(&self.draft, &self.scrub(cx), &self.system, &log)
    }

    fn title(&self, cx: &App) -> String {
        self.scrub(cx).apply(self.draft.title.trim())
    }

    /// ⌘↵: to the relay, or GitHub's page when there is none.
    fn send(&mut self, cx: &mut Context<Self>) {
        let title = self.title(cx);
        if title.is_empty() {
            self.say(Some(Err("Give it a title.".to_owned())));
            self.focus = Focus::Title;
            return cx.notify();
        }
        let Some(relay) = crate::relay() else {
            return self.in_browser(cx);
        };
        if self.sending {
            return;
        }
        let body = self.body(cx);
        let picture = self.picture.clone().filter(|_| self.draft.picture);
        let agent = self.draft.by.is_some();
        let description = self.draft.description.trim().to_owned();
        let with: Vec<String> = (self.extras().into_iter())
            .filter(|e| e.on)
            .map(|e| e.name.to_owned())
            .collect();
        self.sending = true;
        self.say(None);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let t = title.clone();
            let result = cx
                .background_executor()
                .spawn(async move { crate::send(&relay, &t, &body, agent, picture.as_deref()) })
                .await;
            this.update(cx, |r, cx| {
                r.sending = false;
                match result {
                    Ok(id) => {
                        r.sent.insert(
                            0,
                            Sent {
                                id: id.clone(),
                                at: now(),
                                title,
                                state: "received".to_owned(),
                                url: String::new(),
                                archived: false,
                                answers: Vec::new(),
                                description,
                                with,
                            },
                        );
                        crate::keep_sent(&r.sent);
                        r.say(None);
                        r.draft.title.clear();
                        r.draft.description.clear();
                        r.draft.by = None;
                        r.picture = None;
                        // Sent, its own page: Received (A3, A4).
                        r.go(Page::Sent(id), cx);
                    }
                    Err(e) => {
                        applog::line(&format!("report: {e:#}"));
                        r.say(Some(Err(format!("{e:#}"))));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// GitHub's new-issue page of the project, filled in; the picture can't go that way, so it
    /// waits in Downloads to be dragged in.
    fn in_browser(&mut self, cx: &mut Context<Self>) {
        let mut body = self.body(cx);
        if self.draft.picture
            && let Some(png) = &self.picture
            && let Some(file) = std::env::home_dir().map(|h| h.join("Downloads/artoo-report.png"))
            && std::fs::write(&file, png).is_ok()
        {
            body.push_str(
                "\n\n_A picture of the window is in Downloads as artoo-report.png — drag it here._",
            );
        }
        let title = self.title(cx);
        cx.open_url(&crate::new_issue_url(&title, &body));
    }

    /// What became of the reports sent from here that are still on their way.
    fn refresh_states(&mut self, cx: &mut Context<Self>) {
        let Some(relay) = crate::relay() else {
            return;
        };
        let open: Vec<String> = self
            .sent
            .iter()
            .filter(|s| s.url.is_empty() && s.state != "closed")
            .map(|s| s.id.clone())
            .take(10)
            .collect();
        if open.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    open.into_iter()
                        .filter_map(|id| crate::status(&relay, &id).ok().map(|s| (id, s)))
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |r, cx| {
                for (id, (state, url, answers)) in read {
                    if let Some(s) = r.sent.iter_mut().find(|s| s.id == id) {
                        s.state = state;
                        s.url = url;
                        // A relay that does not say the thread keeps what was read before.
                        if !answers.is_empty() {
                            s.answers = answers;
                        }
                    }
                }
                crate::keep_sent(&r.sent);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Typing the report: ⇥ between title and description, ↵ from the title to the description
    /// and a new line in it, ⌘↵ sends, esc closes the window (what was written stays). The shell
    /// calls this from its own update: what asks the tab waits until it is over.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if let Page::Sent(id) = self.shown() {
            return self.answer_key(id, event, cx);
        }
        if key.key == "enter" && key.modifiers.secondary() {
            let this = cx.entity().downgrade();
            return cx.defer(move |cx| {
                this.update(cx, |r, cx| r.send(cx)).ok();
            });
        }
        if key.key == "escape" {
            return self.frame.show_tool(None, cx);
        }
        if key.key == "tab" {
            self.focus = match self.focus {
                Focus::Title => Focus::Description,
                Focus::Description | Focus::Answer => Focus::Title,
            };
            self.reset_edit();
            return cx.notify();
        }
        if key.key == "enter" && self.focus == Focus::Description {
            input::sync(&self.draft.description, &mut self.edit);
            self.edit.insert("\n");
            self.draft.description = self.edit.text().to_owned();
            return cx.notify();
        }
        let done = match self.focus {
            Focus::Title | Focus::Answer => {
                input::edit(&mut self.draft.title, &mut self.edit, key, cx)
            }
            Focus::Description => {
                input::edit_area(&mut self.draft.description, &mut self.edit, key, cx)
            }
        };
        if let Edit::Enter { .. } = done {
            self.focus = Focus::Description;
            self.reset_edit();
        }
        if matches!(self.said, Some(Err(_))) {
            self.say(None);
        }
        cx.notify();
    }

    fn set_focus(&mut self, focus: Focus, cx: &mut Context<Self>) {
        if self.focus != focus {
            self.focus = focus;
            self.reset_edit();
        }
        // The answer takes typed keys as the form does.
        self.typing
            .set(self.shown() == Page::New || focus == Focus::Answer);
        self.frame.show_tool(Some(ID), cx);
        cx.notify();
    }

    /// The extras a report can carry, as ticked.
    fn extras(&self) -> Vec<Extra> {
        let lines = applog::tail(crate::LOG_LINES).len();
        vec![
            Extra {
                id: "system",
                name: "Device info",
                what: "Device info".to_owned(),
                why: if self.system.is_empty() {
                    "the system and the machine".to_owned()
                } else {
                    self.system.clone()
                },
                on: self.draft.system,
                fixed: false,
            },
            Extra {
                id: "log",
                name: "The logs",
                what: match lines {
                    0 => "The logs (nothing in them yet)".to_owned(),
                    _ => "The logs".to_owned(),
                },
                why: match lines {
                    n if n < crate::LOG_LINES => {
                        format!("Its {n} lines; paths and hosts taken out")
                    }
                    n => format!("The last {n} lines; paths and hosts taken out"),
                },
                on: self.draft.log && lines > 0,
                fixed: lines == 0,
            },
            Extra {
                id: "picture",
                name: "The screenshot",
                what: if self.picture.is_some() {
                    "The screenshot".to_owned()
                } else {
                    "The screenshot (can't be taken here)".to_owned()
                },
                why: "the window only, as it was when this opened".to_owned(),
                on: self.draft.picture && self.picture.is_some(),
                fixed: self.picture.is_none(),
            },
        ]
    }

    fn toggle_extra(&mut self, id: &str, cx: &mut Context<Self>) {
        let d = &mut self.draft;
        match id {
            "system" => d.system = !d.system,
            "log" => d.log = !d.log,
            "picture" => d.picture = !d.picture,
            _ => {}
        }
        cx.notify();
    }

    /// A field's inside: its text as edited while it has the keyboard, else as it stands.
    fn field_look(
        &self,
        text: &str,
        active: bool,
        placeholder: &'static str,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let look = Look {
            wrap: true,
            ..Default::default()
        };
        input::field(text, active, placeholder, &look, || {
            let this = cx.entity().downgrade();
            let shown = text.to_owned();
            // A click in it places the caret, ⇧ or a drag selecting, a double click taking the word.
            let place: input::Place = Rc::new(move |at, shift, clicks, drag, lower, cx| {
                this.update(cx, |r, cx| {
                    input::sync(&shown, &mut r.edit);
                    r.edit.click(at, clicks, shift || drag);
                    if clicks == 1 && !shift && !drag {
                        r.edit.set_downstream(lower);
                    }
                    cx.notify();
                })
                .ok();
            });
            let look = Look {
                lines: Some(self.lines.clone()),
                ..look.clone()
            };
            input::text_body(text, &self.edit, look, self.scroll.clone(), Some(place))
        })
    }

    /// The issue as it goes, folded to its head until opened: its title, then its body as text, the log in it.
    fn preview(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let picture = self.draft.picture && self.picture.is_some();
        let mut body = self.body(cx);
        if picture {
            body.push_str("\n\n+ the window's picture");
        }
        let open = self.preview_open;
        let head = div()
            .id("report-preview-head")
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .when(open, |s| {
                s.border_b_1().border_color(theme::island_border())
            })
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(
                icons::icon(if open { "chevron" } else { "chevron-right" })
                    .size(px(12.))
                    .text_color(theme::muted()),
            )
            .child("Preview what is sent")
            .tip("Paths, hosts and projects are taken out")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.preview_open = !this.preview_open;
                cx.notify();
            }));
        let panel = div()
            .flex()
            .flex_col()
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::panel())
            .overflow_hidden()
            .child(head);
        if !open {
            return panel;
        }
        panel
            .child(
                div()
                    .px(px(10.))
                    .pt(px(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(match self.title(cx) {
                        t if t.is_empty() => "(no title yet)".to_owned(),
                        t => t,
                    }),
            )
            .child(
                div()
                    .px(px(10.))
                    .pt(px(6.))
                    .pb(px(10.))
                    .font_family(theme::code_font())
                    .text_size(px(11.))
                    .text_color(theme::muted())
                    .children(
                        body.lines()
                            .map(|l| div().min_h(px(15.)).child(SharedString::from(l.to_owned()))),
                    ),
            )
    }

    /// The reports sent from here, newest first, with what became of each.
    /// The top level (Design round 68, A1): Sent · Archived, each report a row — its title and when, then private or
    /// public, its id and what became of it; a click opens it one level down, its menu archives, deletes or copies.
    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let archived = self.archived;
        let count = |a: bool| self.sent.iter().filter(|s| s.archived == a).count();
        let tabs = group()
            .child(
                chip("reports-sent", format!("Sent {}", count(false)), !archived).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.archived = false;
                        cx.notify()
                    }),
                ),
            )
            .child(
                chip(
                    "reports-archived",
                    format!("Archived {}", count(true)),
                    archived,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.archived = true;
                    cx.notify()
                })),
            );
        let rows = (self.sent.iter().enumerate())
            .filter(|(_, s)| s.archived == archived)
            .map(|(n, s)| {
                let (id, open_id, menu_id) = (s.id.clone(), s.id.clone(), s.id.clone());
                let public = !s.url.is_empty();
                let (frame, entity) = (self.frame.clone(), cx.entity().downgrade());
                let menu = move |at: gpui::Point<gpui::Pixels>, cx: &mut App| {
                    let (archive, delete, copy) = (entity.clone(), entity.clone(), menu_id.clone());
                    let (a_id, d_id) = (menu_id.clone(), menu_id.clone());
                    frame.menu(
                        at,
                        vec![
                            vec![
                                MenuItem::new(
                                    if archived {
                                        "Move back to Sent"
                                    } else {
                                        "Archive"
                                    },
                                    move |_, cx| {
                                        archive
                                            .update(cx, |r, cx| r.archive(&a_id, !archived, cx))
                                            .ok();
                                    },
                                ),
                                // Deleted from this list at once: the team keeps theirs (A1's note).
                                MenuItem::new("Delete", move |_, cx| {
                                    delete.update(cx, |r, cx| r.delete(&d_id, cx)).ok();
                                }),
                            ],
                            vec![MenuItem::new(format!("Copy {copy}"), {
                                let copy = copy.clone();
                                move |_, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        copy.clone(),
                                    ))
                                }
                            })],
                        ],
                        cx,
                    );
                };
                let right = menu.clone();
                div()
                    .id(("report-row", n))
                    .group("report-row")
                    .px(px(10.))
                    .py(px(7.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                hover::cut(
                                    SharedString::from(format!("report-title-{id}")),
                                    s.title.clone(),
                                )
                                .flex_1()
                                .min_w_0()
                                .text_color(theme::text()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .text_color(theme::faint())
                                    .child(format::short_ago(s.at)),
                            )
                            .child(
                                artoo_ui_kit::components::icon_button(
                                    ("report-more", n),
                                    "ellipsis",
                                    artoo_ui_kit::components::Size::Inner,
                                )
                                .opacity(0.)
                                .group_hover("report-row", |s| s.opacity(1.))
                                .tip("More")
                                .on_click(
                                    move |e: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        menu(e.position(), cx)
                                    },
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(11.))
                            .text_color(theme::faint())
                            .child(
                                icons::icon(if public { "globe" } else { "lock" })
                                    .flex_none()
                                    .size(px(12.)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font_family(theme::code_font())
                                    .child(id.clone()),
                            )
                            .child(state_chip(&s.state)),
                    )
                    .on_mouse_down(MouseButton::Right, move |e, _, cx| {
                        cx.stop_propagation();
                        right(e.position, cx)
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.go(Page::Sent(open_id.clone()), cx)
                    }))
            });
        div()
            .id("report-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(12.))
            .child(div().pb(px(8.)).flex().child(tabs))
            .children(rows)
            .into_any_element()
    }

    /// A report sent, one level down (Design round 68, A3, A4): what became of it and when, what you wrote, what went
    /// with it; where it is public, the way there. A private one's lock says so.
    fn render_one(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = self.sent.iter().find(|s| s.id == id) else {
            return div().into_any_element();
        };
        let url = s.url.clone();
        div()
            .id("report-one")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .when(url.is_empty(), |d| {
                        d.child(icons::icon("lock").flex_none().size(px(12.)))
                    })
                    .child(state_chip(&said_state(s)))
                    .child(format!("Sent {}", format::ago(s.at))),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(s.title.clone()),
            )
            .when(!s.description.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme::text())
                        .child(s.description.clone()),
                )
            })
            .when(!s.with.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(s.with.iter().map(|w| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .px(px(8.))
                                .h(px(22.))
                                .rounded_full()
                                .border_1()
                                .border_color(theme::island_border())
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(
                                    icons::icon("check")
                                        .size(px(12.))
                                        .text_color(theme::added()),
                                )
                                .child(w.clone())
                        })),
                )
            })
            // Its thread, the team's answers and yours, and yours to write under them (Design round 68, A3).
            .when(!s.answers.is_empty(), |d| {
                d.child(self.render_thread(s, cx))
            })
            .into_any_element()
    }

    /// A report's thread as a card: each answer with its face, who and when; then Answer… with your face.
    fn render_thread(&self, s: &Sent, cx: &mut Context<Self>) -> AnyElement {
        let face = |letter: &str, team: bool| {
            div()
                .flex_none()
                .size(px(18.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(if team {
                    theme::info_bg()
                } else {
                    theme::hover()
                })
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if team {
                    theme::accent_text()
                } else {
                    theme::muted()
                })
                .child(letter.to_owned())
        };
        let rows = s.answers.iter().map(|a| {
            let team = a.from == "team";
            div()
                .flex()
                .gap(px(8.))
                .px(px(12.))
                .py(px(10.))
                .child(face(if team { "A" } else { "Y" }, team))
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
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(13.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text())
                                        .child(if team { "Artoo team" } else { "You" }),
                                )
                                .children((a.at > 0).then(|| {
                                    div()
                                        .text_size(px(12.))
                                        .text_color(theme::faint())
                                        .child(format::ago(a.at))
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(theme::text())
                                .child(a.body.clone()),
                        ),
                )
        });
        let active = self.focus == Focus::Answer;
        let answer = div()
            .id("report-answer")
            .flex()
            .items_start()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .border_t_1()
            .border_color(theme::island_border())
            .cursor_text()
            .child(face("Y", false))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .child(self.field_look(&self.answer, active, "Answer…", cx)),
            )
            .when(self.answering, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child("Sending…"),
                )
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_focus(Focus::Answer, cx)));
        div()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::panel())
            .children(rows)
            .child(answer)
            .children(self.answer_failed.clone().map(|why| {
                div()
                    .px(px(12.))
                    .pb(px(8.))
                    .child(note("warning", theme::removed(), why))
            }))
            .into_any_element()
    }

    /// Typing the answer under a sent report's thread: ↵ or ⌘↵ sends it, ⇧↵ a new line, esc lets it go.
    fn answer_key(&mut self, id: String, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.key == "escape" {
            self.focus = Focus::Title;
            self.typing.set(false);
            return cx.notify();
        }
        if self.focus != Focus::Answer {
            return;
        }
        if key.key == "enter" && !key.modifiers.shift {
            let this = cx.entity().downgrade();
            return cx.defer(move |cx| {
                this.update(cx, |r, cx| r.send_answer(id, cx)).ok();
            });
        }
        if key.key == "enter" {
            input::sync(&self.answer, &mut self.edit);
            self.edit.insert("\n");
            self.answer = self.edit.text().to_owned();
            return cx.notify();
        }
        input::edit_area(&mut self.answer, &mut self.edit, key, cx);
        self.answer_failed = None;
        cx.notify();
    }

    /// The answer written, to the team through the relay; it joins the thread once it went.
    fn send_answer(&mut self, id: String, cx: &mut Context<Self>) {
        let body = self.answer.trim().to_owned();
        let Some(relay) = crate::relay() else {
            return;
        };
        if body.is_empty() || self.answering {
            return;
        }
        self.answering = true;
        self.answer_failed = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let words = body.clone();
            let went = cx
                .background_executor()
                .spawn(async move { crate::answer_team(&relay, &id, &words).map(|_| id) })
                .await;
            this.update(cx, |r, cx| {
                r.answering = false;
                match went {
                    Ok(id) => {
                        if let Some(s) = r.sent.iter_mut().find(|s| s.id == id) {
                            s.answers.push(crate::Answer {
                                from: "you".to_owned(),
                                body,
                                at: now(),
                            });
                        }
                        crate::keep_sent(&r.sent);
                        r.answer.clear();
                        r.reset_edit();
                    }
                    Err(e) => r.answer_failed = Some(e.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Report `id` put under Archived, or back under Sent.
    fn archive(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        if let Some(s) = self.sent.iter_mut().find(|s| s.id == id) {
            s.archived = on;
        }
        crate::keep_sent(&self.sent);
        cx.notify();
    }

    /// Report `id` gone from this list.
    fn delete(&mut self, id: &str, cx: &mut Context<Self>) {
        self.sent.retain(|s| s.id != id);
        crate::keep_sent(&self.sent);
        self.go(Page::List, cx);
    }
}

impl Render for Report {
    /// The tool window under its title: the body, which scrolls, and the foot while it is written.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The list and a report sent are pages of their own; the form is the rest (Design round 68).
        let page = match self.shown() {
            Page::List => Some(self.render_list(cx)),
            Page::Sent(id) => Some(self.render_one(&id, cx)),
            Page::New => None,
        };
        if let Some(page) = page {
            return div().flex_1().min_h_0().flex().flex_col().child(page);
        }
        let typing = self.frame.tool_typing(ID, cx);
        let label = |text: &'static str| {
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted())
                .child(text)
        };
        let field =
            |id: &'static str, focus: Focus, text: &str, placeholder: &'static str, tall: bool| {
                let active = typing && self.focus == focus;
                div()
                    .id(id)
                    .px(px(10.))
                    .py(px(6.))
                    .when(tall, |s| s.min_h(px(120.)))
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
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.set_focus(focus, cx)),
                    )
                    .child(self.field_look(text, active, placeholder, cx))
            };
        let mut body: Vec<AnyElement> = Vec::new();
        if let Some(Ok(id)) = &self.said {
            body.push(note("check", theme::added(), format!("Sent — {id}")).into_any_element());
            body.push(
                div()
                    .child(
                        bar_button("report-another", "Write another", "", false).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.say(None);
                                this.draft.by = None;
                                this.prepare(cx);
                                if !this.show_next(cx) {
                                    this.set_focus(Focus::Title, cx);
                                }
                            }),
                        ),
                    )
                    .into_any_element(),
            );
        } else {
            if let Some(by) = &self.draft.by {
                body.push(
                    note(
                        "bot",
                        theme::agent(),
                        format!("{by} drafted this from an error it hit."),
                    )
                    .into_any_element(),
                );
            }
            if !self.waiting.is_empty() {
                body.push(
                    note(
                        "bot",
                        theme::agent(),
                        format!("{} more drafted, next after this one", self.waiting.len()),
                    )
                    .into_any_element(),
                );
            }
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(label("Title"))
                    .child(field(
                        "report-title",
                        Focus::Title,
                        &self.draft.title,
                        "In a few words",
                        false,
                    ))
                    .into_any_element(),
            );
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(label("What happened"))
                    .child(field(
                        "report-description",
                        Focus::Description,
                        &self.draft.description,
                        "What happened, and what you did just before",
                        true,
                    ))
                    .into_any_element(),
            );
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    // The build always goes, not shown (Design round 68, A2).
                    .child(label("Sent with it"))
                    .children(self.extras().into_iter().map(|e| extra_row(e, cx)))
                    .into_any_element(),
            );
            body.push(self.preview(cx).into_any_element());
            if let Some(Err(e)) = &self.said {
                body.push(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::removed())
                        .child(e.clone())
                        .into_any_element(),
                );
            }
        }
        let writing = !matches!(self.said, Some(Ok(_)));
        let relay = crate::relay().is_some();
        let foot = writing.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(12.))
                .py(px(10.))
                .border_t_1()
                .border_color(theme::island_border())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .when(relay, |s| {
                            s.child(
                                bar_button("report-browser", "Open in the browser", "", false)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.in_browser(cx)
                                    })),
                            )
                        })
                        .child(
                            bar_button(
                                "report-send",
                                match (relay, self.sending) {
                                    (_, true) => "Sending…",
                                    (true, false) => "Send",
                                    (false, false) => "Open in the browser",
                                },
                                "⌘↵",
                                true,
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.send(cx))),
                        ),
                )
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("report-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(12.))
                    .children(body),
            )
            .children(foot.map(|foot| tool_foot().child(foot)))
    }
}

/// The page shown of `page`: with nothing sent yet the form is the top level; a report deleted, the list again.
fn page_shown(page: &Page, sent: &[Sent]) -> Page {
    match page {
        Page::List if sent.is_empty() => Page::New,
        Page::Sent(id) if !sent.iter().any(|s| &s.id == id) => match sent.is_empty() {
            true => Page::New,
            false => Page::List,
        },
        page => page.clone(),
    }
}

/// What became of a report, as its row and its page say it (Design round 68, A1): `Received`, `Fixed in 2.1.1`.
fn state_chip(state: &str) -> gpui::Div {
    let mut words = match state {
        "" => "sent".chars(),
        state => state.chars(),
    };
    let first = words.next().map(|c| c.to_uppercase().collect::<String>());
    div()
        .flex_none()
        .px(px(6.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(theme::island_border())
        .text_size(px(11.))
        .text_color(theme::muted())
        .child(format!("{}{}", first.unwrap_or_default(), words.as_str()))
}

/// What a report's page says of it: `Answered` while the team's answer is the last word on one still received.
fn said_state(s: &Sent) -> String {
    match s.answers.last() {
        Some(a) if a.from == "team" && matches!(s.state.as_str(), "" | "received") => {
            "answered".to_owned()
        }
        _ => s.state.clone(),
    }
}

/// Whether a report is in hand: its sent word still shown, or any words in its fields. A draft an agent
/// made never replaces one.
fn in_hand(sent: bool, title: &str, description: &str) -> bool {
    sent || !title.trim().is_empty() || !description.trim().is_empty()
}

/// Seconds since the epoch: when a report was sent.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// A line of what is said about the report: its icon in `tone`, the text.
fn note(icon: &'static str, tone: gpui::Rgba, text: String) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(ROW_RADIUS))
        .border_l(px(3.))
        .border_color(tone)
        .bg(gpui::Rgba { a: 0.12, ..tone })
        .text_size(px(12.))
        .child(icons::icon(icon).size(px(14.)).mt(px(1.)).text_color(tone))
        .child(div().flex_1().min_w_0().child(text))
}

/// One extra with its box; one that cannot go is greyed.
fn extra_row(e: Extra, cx: &mut Context<Report>) -> impl IntoElement + use<> {
    let id = e.id;
    div()
        .id(SharedString::from(format!("report-extra-{id}")))
        .py(px(4.))
        .flex()
        .items_start()
        .gap(px(8.))
        .text_size(px(12.))
        .when(!e.fixed, |s| {
            s.cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_extra(id, cx)))
        })
        .child(
            artoo_ui_kit::components::checkbox(e.on)
                .mt(px(2.))
                .when(e.fixed, artoo_ui_kit::components::off),
        )
        .child(
            div().flex_1().min_w_0().flex().flex_col().child(
                div()
                    .text_color(if e.fixed && !e.on {
                        theme::faint()
                    } else {
                        theme::text()
                    })
                    .child(e.what),
            ),
        )
        // Why it goes, in its long hover only (the owner, 2026-12-03: less to read).
        .tip(e.why)
}

#[cfg(test)]
mod tests {
    use super::{Page, Sent, in_hand, page_shown};

    #[test]
    fn the_form_is_the_top_level_until_a_report_is_sent() {
        let sent = |id: &str| Sent {
            id: id.into(),
            at: 0,
            title: "t".into(),
            state: String::new(),
            url: String::new(),
            archived: false,
            description: String::new(),
            with: Vec::new(),
            answers: Vec::new(),
        };
        assert_eq!(page_shown(&Page::List, &[]), Page::New);
        assert_eq!(page_shown(&Page::List, &[sent("R-1")]), Page::List);
        let one = Page::Sent("R-1".into());
        assert_eq!(page_shown(&one, &[sent("R-1")]), one);
        assert_eq!(page_shown(&one, &[sent("R-2")]), Page::List);
        assert_eq!(page_shown(&one, &[]), Page::New);
    }

    #[test]
    fn a_report_in_hand_is_never_replaced() {
        assert!(in_hand(false, "Crash", ""));
        assert!(in_hand(false, " ", "steps"));
        assert!(in_hand(true, "", ""));
        assert!(!in_hand(false, "  ", ""));
    }
}
