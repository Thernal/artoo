//! The Pipelines tool window (#257): the CI runs of the branch on screen — a request's source branch, a branch's own
//! (`RunsHost`) — newest first, one unfolded to its jobs by stage; a run or a job retried or cancelled, a manual job
//! played, a new run started on the branch (GitLab's pipeline; on GitHub each workflow that may be started by hand).
//! Read through the host (`artoo_hosts_api::Pipelines`) off the window's thread when it opens or the branch changes,
//! and every 10 s while a run is not done and the window is open.

use crate::job_log::{self, LogEnd};
use crate::requests::{Act, Requests};
use artoo_hosts_api::{Host, Job, Run, RunAct, Starter};
use artoo_requests_api::{PIPELINES, RunsHost};
use artoo_shell_api::Tool;
use artoo_ui_kit::components::{self, Kind, Size};
use artoo_ui_kit::controls::{self, glyph_button, row_icon_button};
use artoo_ui_kit::hover::{self, Hover};
use artoo_ui_kit::{format, icons, px, row, theme, tokens};
use gpui::{App, ClickEvent, Context, Entity, Rgba, SharedString, Task, Window, div, prelude::*};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// How often runs not done are read again while the window is open.
const POLL: Duration = Duration::from_secs(10);

/// `Pipelines::unfolded` when the one open was folded: no run is opened again by itself.
const FOLDED: u64 = 0;

pub(crate) fn tool(
    requests: Entity<Requests>,
    host: Rc<dyn RunsHost>,
    services: Rc<artoo_shell_api::Services>,
    cx: &mut App,
) -> Tool {
    let open = Rc::new(Cell::new(false));
    let view = cx.new(|_| Pipelines {
        requests,
        host,
        open: open.clone(),
        branch: None,
        runs: None,
        starters: None,
        jobs: HashMap::new(),
        services,
        log: None,
        unfolded: None,
        leaving: None,
        said: None,
        doing: None,
        reading: None,
        polling: None,
        acting: None,
    });
    let (opens, closes) = (view.clone(), view.clone());
    let shut = open.clone();
    Tool {
        id: PIPELINES,
        icon: "workflow",
        tip: "Pipelines",
        title: "Pipelines",
        heading: None,
        spaces: &[artoo_branches_api::SPACE, artoo_requests_api::SPACE],
        not_in: &[],
        on_pages: true,
        stripe: true,
        // About the page, after its Discussions.
        order: 12,
        badge: None,
        count: None,
        view: view.into(),
        opened: Rc::new(move |cx| {
            open.set(true);
            // Read afresh each time it opens: what ran meanwhile.
            opens.update(cx, |p, cx| {
                p.branch = None;
                cx.notify();
            });
        }),
        closed: Rc::new(move |cx| {
            shut.set(false);
            closes.update(cx, |p, _| p.polling = None);
        }),
        typing: Rc::new(Cell::new(false)),
        key: Rc::new(|_, _, _| {}),
        list_key: None,
        level: None,
        actions: None,
        head: None,
    }
}

type Read<T> = Option<Result<T, String>>;
/// The end of a job's log, and the file it names as this repository has it.
type Log = (LogEnd, Option<String>);

struct Pipelines {
    requests: Entity<Requests>,
    host: Rc<dyn RunsHost>,
    open: Rc<Cell<bool>>,
    /// The branch the runs are of: read again when the page's changes.
    branch: Option<String>,
    runs: Read<Vec<Run>>,
    starters: Read<Vec<Starter>>,
    jobs: HashMap<u64, Result<Vec<Job>, String>>,
    /// The tab's: what its requests' views ask of it (`Acts`).
    services: Rc<artoo_shell_api::Services>,
    /// The failed job open to the end of its log, and that end once it is read.
    log: Option<(u64, Read<Log>)>,
    /// The run open to its jobs: the newest, until another is clicked.
    unfolded: Option<u64>,
    /// The run last folded: its jobs are drawn while they go.
    leaving: Option<u64>,
    /// What was last asked, and whether it went wrong.
    said: Option<(String, bool)>,
    /// What is being asked of the host now.
    doing: Option<String>,
    reading: Option<Task<()>>,
    polling: Option<Task<()>>,
    acting: Option<Task<()>>,
}

/// A run's or a job's state as a glyph and its colour.
pub fn status_icon(status: &str) -> (&'static str, Rgba) {
    match status {
        "success" => ("circle-check", theme::added()),
        "failed" => ("circle-x", theme::removed()),
        // The loading indicator in Code's colour: running waits on no one (Design round 69 A5).
        "running" => ("morph", theme::area(theme::Area::Code)),
        "pending" | "created" | "waiting_for_resource" | "preparing" | "scheduled" => {
            ("circle", theme::muted())
        }
        "canceled" => ("circle-slash", theme::muted()),
        "manual" => ("play", theme::accent()),
        "skipped" => ("circle-dashed", theme::faint()),
        _ => ("dot", theme::muted()),
    }
}

/// Not done yet: read again while the window is open.
fn not_done(status: &str) -> bool {
    matches!(
        status,
        "running" | "pending" | "created" | "waiting_for_resource" | "preparing" | "scheduled"
    )
}

/// What may be retried: a run or a job that ended.
fn ended(status: &str) -> bool {
    matches!(status, "failed" | "canceled" | "success" | "skipped")
}

/// `95` → `1m 35s`.
pub(crate) fn took(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m {}s", seconds / 60, seconds % 60),
        _ => format!("{}h {}m", seconds / 3600, seconds % 3600 / 60),
    }
}

/// A run as its row names it: its workflow on GitHub, its number on GitLab.
fn run_name(run: &Run) -> String {
    if run.name.is_empty() {
        format!("#{}", run.id)
    } else {
        run.name.clone()
    }
}

impl Pipelines {
    fn api(&self, cx: &App) -> Option<Arc<dyn Host>> {
        self.requests.read(cx).host(cx)
    }

    /// The branch's runs, what may be started (once), and the jobs of the run unfolded.
    fn read(&mut self, cx: &mut Context<Self>) {
        let (Some(branch), Some(host)) = (self.branch.clone(), self.api(cx)) else {
            return;
        };
        let want_starters = self.starters.is_none();
        let unfolded = self.unfolded;
        let work = cx.background_executor().spawn(async move {
            let runs = host.runs(&branch).map_err(|e| format!("{e:#}"));
            let starters = want_starters.then(|| host.starters().map_err(|e| format!("{e:#}")));
            // None open yet: the newest; every one folded (`FOLDED`): none.
            let open = match unfolded {
                Some(FOLDED) => None,
                Some(id) => Some(id),
                None => runs.as_ref().ok().and_then(|r| r.first()).map(|r| r.id),
            };
            let jobs = open.map(|id| (id, host.jobs(id).map_err(|e| format!("{e:#}"))));
            (branch, runs, starters, jobs)
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let (branch, runs, starters, jobs) = work.await;
            this.update(cx, |this, cx| {
                this.reading = None;
                if this.branch.as_ref() != Some(&branch) {
                    return;
                }
                this.runs = Some(runs);
                if let Some(starters) = starters {
                    this.starters = Some(starters);
                }
                if let Some((id, jobs)) = jobs {
                    this.unfolded.get_or_insert(id);
                    this.jobs.insert(id, jobs);
                }
                this.poll(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// Read again in a while when a run, or a job of the one unfolded, is not done.
    fn poll(&mut self, cx: &mut Context<Self>) {
        let runs = self.runs.as_ref().and_then(|r| r.as_ref().ok());
        let jobs = (self.unfolded)
            .and_then(|id| self.jobs.get(&id))
            .and_then(|j| j.as_ref().ok());
        let waiting = runs.is_some_and(|r| r.iter().any(|r| not_done(&r.status)))
            || jobs.is_some_and(|j| j.iter().any(|j| not_done(&j.status)));
        if !waiting || !self.open.get() {
            self.polling = None;
            return;
        }
        self.later(POLL, cx);
    }

    /// Read again after `wait`.
    fn later(&mut self, wait: Duration, cx: &mut Context<Self>) {
        self.polling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                this.polling = None;
                if this.open.get() {
                    this.read(cx);
                }
            })
            .ok();
        }));
    }

    /// Run `id` opened to its jobs, or folded when it was open.
    fn unfold(&mut self, id: u64, cx: &mut Context<Self>) {
        // The one folded, or shut by another's opening, goes with its jobs still drawn.
        self.leaving = self.unfolded;
        if self.unfolded == Some(id) {
            self.unfolded = Some(FOLDED);
            return cx.notify();
        }
        self.unfolded = Some(id);
        if !self.jobs.contains_key(&id) {
            self.read(cx);
        }
        cx.notify();
    }

    /// Failed job `id` opened to the end of its log, or folded.
    fn open_log(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.log.as_ref().is_some_and(|(open, _)| *open == id) {
            self.log = None;
            return cx.notify();
        }
        let Some(host) = self.api(cx) else {
            return;
        };
        self.log = Some((id, None));
        let root = self.requests.read(cx).root.clone();
        let work = cx.background_executor().spawn(async move {
            let end = job_log::end_of(&host.job_log(id).map_err(|e| format!("{e:#}"))?);
            // The file it names, as this repository has it.
            let file = end.place.as_ref().and_then(|(said, _)| {
                let files = artoo_core::git::Repo::open(&root?).ok()?.index_files();
                job_log::file_of(said, &files)
            });
            Ok((end, file))
        });
        cx.spawn(async move |this, cx| {
            let read = work.await;
            this.update(cx, |this, cx| {
                if let Some((open, end)) = this.log.as_mut().filter(|(open, _)| *open == id) {
                    let _ = open;
                    *end = Some(read);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// The end of the log under failed job `name`: a link to the line it names, and the agent (Design round 96, W1).
    fn log_card(&self, name: &str, end: &Read<Log>) -> gpui::AnyElement {
        let card = div()
            .mx(px(8.))
            .mt(px(6.))
            .mb(px(8.))
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::base())
            .text_size(px(12.));
        let note = |said: String| {
            div()
                .px(px(12.))
                .py(px(10.))
                .text_color(theme::muted())
                .child(said)
        };
        let (end, file) = match end {
            None => {
                return card
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(10.))
                            .child(artoo_ui_kit::fresh::busy(
                                "pipelines-log-read",
                                "Reading its log…",
                            )),
                    )
                    .into_any_element();
            }
            Some(Err(e)) => return card.child(note(e.clone())).into_any_element(),
            Some(Ok((end, _))) if end.lines.is_empty() => {
                return card
                    .child(note("Its log is empty".into()))
                    .into_any_element();
            }
            Some(Ok(read)) => read,
        };
        let acts = self.services.get::<artoo_requests_api::Acts>();
        let link = file
            .clone()
            .zip(end.place.as_ref())
            .map(|(path, (_, line))| {
                let line = *line;
                let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
                let acts = acts.clone();
                div()
                    .id("job-log-line")
                    .min_w_0()
                    .cursor_pointer()
                    .text_color(theme::link())
                    .hover(|s| s.underline())
                    .child(hover::cut("job-log-at", format!("{name}:{line}")))
                    .tip(path.clone())
                    .on_click(move |_: &ClickEvent, _, cx| {
                        if let Some(acts) = &acts {
                            let path = path.clone();
                            acts(Act::LogLine { path, line }, cx);
                        }
                    })
            });
        let (job, log) = (name.to_owned(), end.sent.clone());
        card.child(
            div()
                .px(px(12.))
                .py(px(10.))
                .overflow_hidden()
                .font_family(theme::code_font())
                .line_height(px(20.))
                .children(end.lines.iter().enumerate().map(|(ix, (line, bad))| {
                    hover::cut(("job-log", ix), line.clone())
                        .h(px(20.))
                        .text_color(if *bad {
                            theme::danger_text()
                        } else {
                            theme::muted()
                        })
                })),
        )
        .child(
            div()
                .pl(px(12.))
                .pr(px(8.))
                .py(px(8.))
                .border_t_1()
                .border_color(theme::island_border())
                .flex()
                .items_center()
                .gap(px(8.))
                .children(link)
                .child(div().flex_1())
                .child(
                    components::button_with(
                        "job-log-agent",
                        Kind::Agent,
                        Size::Row,
                        Some("bot"),
                        "Ask your agent",
                    )
                    .on_click(move |_: &ClickEvent, _, cx| {
                        if let Some(acts) = &acts {
                            let (job, log) = (job.clone(), log.clone());
                            acts(Act::LogToAgent { job, log }, cx);
                        }
                    }),
                ),
        )
        .into_any_element()
    }

    /// Asks the host to do something — start a run, act on one —, says how it went, and reads again a little later.
    fn ask(
        &mut self,
        what: String,
        work: impl FnOnce(&dyn Host) -> anyhow::Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(host) = self.api(cx) else {
            return;
        };
        self.doing = Some(what.clone());
        self.said = None;
        let asked = cx
            .background_executor()
            .spawn(async move { work(&*host).map_err(|e| format!("{e:#}")) });
        self.acting = Some(cx.spawn(async move |this, cx| {
            let answer = asked.await;
            this.update(cx, |this, cx| {
                this.doing = None;
                this.acting = None;
                this.said = Some(match answer {
                    Ok(()) => (what, false),
                    Err(e) => (e, true),
                });
                // The host takes a moment to list a new run.
                this.later(Duration::from_secs(3), cx);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn act(&mut self, act: RunAct, what: String, cx: &mut Context<Self>) {
        self.ask(what, move |host| host.act_on_run(act), cx);
    }

    fn start(&mut self, starter: &Starter, cx: &mut Context<Self>) {
        let Some(branch) = self.branch.clone() else {
            return;
        };
        let id = starter.id.clone();
        let what = match &starter.id {
            None => format!("Pipeline started on {branch}"),
            Some(_) => format!("{} started on {branch}", starter.name),
        };
        self.ask(what, move |host| host.start(&branch, id.as_deref()), cx);
    }

    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let branch = self.branch.clone().unwrap_or_default();
        let buttons = self.starter_buttons(false, cx);
        let none = matches!(&self.starters, Some(Ok(s)) if s.is_empty());
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(8.))
            .pt(px(4.))
            .pb(px(8.))
            .child(self.branch_line(&branch))
            .child(div().flex().flex_wrap().gap(px(6.)).children(buttons))
            .when(none, |s| {
                s.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child("No workflow here may be started by hand (workflow_dispatch)."),
                )
            })
            .children(self.progress())
    }

    /// The branch the pipelines are of, its glyph before it, in the code font.
    fn branch_line(&self, branch: &str) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .max_w_full()
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(
                icons::icon("branch")
                    .size(px(13.))
                    .text_color(theme::muted()),
            )
            .child(
                hover::cut("pipelines-branch", branch.to_owned()).font_family(theme::code_font()),
            )
    }

    /// No pipeline on the branch yet (Design round 68, B3): the tool's glyph on its tile, `No pipeline yet`, the branch,
    /// how one comes, and the ways to start one filled; how one comes alone where none may be started by hand.
    fn no_runs(&self, branch: &str, cx: &mut Context<Self>) -> gpui::Div {
        let buttons = self.starter_buttons(true, cx);
        let how = if buttons.is_empty() {
            "One runs when you push to it."
        } else {
            "One runs when you push to it; or start one now."
        };
        let mut under = vec![
            self.branch_line(branch).into_any_element(),
            controls::empty_line(how).into_any_element(),
        ];
        if !buttons.is_empty() {
            under.push(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(6.))
                    .children(buttons)
                    .into_any_element(),
            );
        }
        under.extend(
            self.progress()
                .into_iter()
                .map(IntoElement::into_any_element),
        );
        controls::tool_empty("workflow", "No pipeline yet", under)
    }

    /// What is being done, and what came of the last start.
    fn progress(&self) -> Vec<gpui::Div> {
        let doing = self.doing.as_ref().map(|what| {
            div()
                .text_size(px(11.))
                .text_color(theme::muted())
                .child(format!("{what}…"))
        });
        let said = self.said.as_ref().map(|(what, wrong)| {
            div()
                .text_size(px(11.))
                .text_color(if *wrong {
                    theme::removed()
                } else {
                    theme::muted()
                })
                .child(what.clone())
        });
        doing.into_iter().chain(said).collect()
    }

    /// The ways to start a pipeline on the branch: GitLab's one Run, or each workflow GitHub lets be started by hand;
    /// `filled` where they are the page's way on (no pipeline yet).
    fn starter_buttons(&self, filled: bool, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let branch = self.branch.clone().unwrap_or_default();
        let busy = self.doing.is_some();
        let starters = match &self.starters {
            Some(Ok(s)) => s.clone(),
            _ => Vec::new(),
        };
        match starters.as_slice() {
            // GitLab's one kind: a Run.
            [one] if one.id.is_none() => {
                let one = one.clone();
                vec![
                    glyph_button("pipelines-start", "play", "Run pipeline", filled)
                        .when(!busy, |b| {
                            b.on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.start(&one, cx)
                                }),
                            )
                        })
                        .when(busy, |b| b.opacity(0.5))
                        .tip(format!("Starts a pipeline on {branch}"))
                        .into_any_element(),
                ]
            }
            many => {
                (many.iter().enumerate())
                    .map(|(n, starter)| {
                        let starter = starter.clone();
                        components::button_with(
                            ("pipelines-start", n),
                            Kind::Outlined,
                            Size::Row,
                            Some("play"),
                            &starter.name,
                        )
                        .when(!busy, |b| {
                            let starter = starter.clone();
                            b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.start(&starter, cx)
                            }))
                        })
                        .tip(format!("Runs {} on {branch}", starter.name))
                        .into_any_element()
                    })
                    .collect()
            }
        }
    }

    fn run_row(&self, run: &Run, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = run.id;
        let open = self.unfolded == Some(id);
        let (glyph, color) = status_icon(&run.status);
        let name = run_name(run);
        let short: String = run.sha.chars().take(8).collect();
        let when = if run.updated > 0 {
            format::ago(run.updated)
        } else {
            String::new()
        };
        let url = run.url.clone();
        let mut acts: Vec<gpui::AnyElement> = Vec::new();
        if ended(&run.status) && run.status != "success" {
            let what = format!("{name} retried");
            acts.push(
                row_icon_button(("pipelines-retry", id), "rotate-ccw")
                    .tip("Retry")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.act(RunAct::Retry(id), what.clone(), cx)
                    }))
                    .into_any_element(),
            );
        }
        if not_done(&run.status) {
            let what = format!("{name} cancelled");
            acts.push(
                row_icon_button(("pipelines-cancel", id), "circle-slash")
                    .tip("Cancel")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.act(RunAct::Cancel(id), what.clone(), cx)
                    }))
                    .into_any_element(),
            );
        }
        if !url.is_empty() {
            acts.push(
                row_icon_button(("pipelines-open", id), "external")
                    .tip("Open it in the browser")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.open_url(&url)
                    })
                    .into_any_element(),
            );
        }
        let tip = format!(
            "{name} · {} · {}{}",
            run.status,
            short,
            if run.by.is_empty() {
                String::new()
            } else {
                format!(" · {}", run.by)
            }
        );
        row(("pipelines-row", id), open)
            .h(px(artoo_ui_kit::height::ROW))
            .gap(px(8.))
            .text_size(px(12.))
            .child(artoo_ui_kit::fold::chevron(("pipelines-fold", id), open))
            .child(icons::icon(glyph).size(px(14.)).text_color(color))
            .child(div().flex_none().child(name))
            .child(
                div()
                    .flex_none()
                    .font_family(theme::code_font())
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(short),
            )
            .child(
                hover::cut(("pipelines-when", id), when)
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(theme::faint()),
            )
            .child(div().flex_none().flex().gap(px(2.)).children(acts))
            .tip(tip)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.unfold(id, cx)))
            .into_any_element()
    }

    fn job_rows(&self, run: u64, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let note = |text: String| {
            div()
                .pl(px(34.))
                .py(px(4.))
                .text_size(px(11.))
                .text_color(theme::muted())
                .child(text)
                .into_any_element()
        };
        let jobs = match self.jobs.get(&run) {
            None => {
                return vec![
                    div()
                        .pl(px(34.))
                        .py(px(4.))
                        .child(artoo_ui_kit::fresh::busy(
                            ("pipelines-jobs-read", run),
                            "Reading its jobs…",
                        ))
                        .into_any_element(),
                ];
            }
            Some(Err(e)) => return vec![note(e.clone())],
            Some(Ok(jobs)) if jobs.is_empty() => return vec![note("No job.".into())],
            Some(Ok(jobs)) => jobs.clone(),
        };
        let mut out = Vec::new();
        let mut stage: Option<String> = None;
        for job in jobs {
            if !job.stage.is_empty() && stage.as_ref() != Some(&job.stage) {
                stage = Some(job.stage.clone());
                out.push(
                    div()
                        .pl(px(34.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child(job.stage.clone())
                        .into_any_element(),
                );
            }
            out.push(self.job_row(&job, cx));
            if let Some((_, end)) = self.log.as_ref().filter(|(id, _)| *id == job.id) {
                out.push(self.log_card(&job.name, end));
            }
        }
        out
    }

    fn job_row(&self, job: &Job, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = job.id;
        let (glyph, color) = status_icon(&job.status);
        let open = (self.log.as_ref()).is_some_and(|(open, _)| *open == id);
        let name = job.name.clone();
        let url = job.url.clone();
        let mut acts: Vec<gpui::AnyElement> = Vec::new();
        let button = |icon: &'static str, tip: &'static str, act: RunAct, what: String| {
            row_icon_button((tip, id), icon)
                .tip(tip)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.act(act, what.clone(), cx)
                }))
                .into_any_element()
        };
        if job.status == "manual" {
            acts.push(button(
                "play",
                "Play",
                RunAct::PlayJob(id),
                format!("{name} started"),
            ));
        }
        if ended(&job.status) {
            acts.push(button(
                "rotate-ccw",
                "Retry",
                RunAct::RetryJob(id),
                format!("{name} retried"),
            ));
        }
        if not_done(&job.status) {
            acts.push(button(
                "circle-slash",
                "Cancel",
                RunAct::CancelJob(id),
                format!("{name} cancelled"),
            ));
        }
        if !url.is_empty() {
            acts.push(
                row_icon_button(("pipelines-job-open", id), "external")
                    .tip("Open it in the browser: its log and what it built")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.open_url(&url)
                    })
                    .into_any_element(),
            );
        }
        div()
            .id(("pipelines-job", id))
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(artoo_ui_kit::height::ROW))
            .pl(px(34.))
            .pr(px(8.))
            .rounded(px(artoo_ui_kit::ROW_RADIUS))
            .hover(|s| s.bg(theme::hover()))
            .when(open, |s| s.bg(theme::overlay(5)))
            .text_size(px(12.))
            // Why it failed is a press away.
            .when(job.status == "failed", |s| {
                s.cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_log(id, cx)))
            })
            .child(icons::icon(glyph).size(px(13.)).text_color(color))
            .child(hover::cut(("pipelines-job-name", id), name).flex_1())
            .children(job.took.map(|t| {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(took(t))
            }))
            .child(div().flex_none().flex().gap(px(2.)).children(acts))
            .tip(match job.status.as_str() {
                "failed" if !open => "Failed: the end of its log".to_owned(),
                status => status.to_owned(),
            })
            .into_any_element()
    }
}

impl Render for Pipelines {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let branch = self.host.branch(cx);
        if branch != self.branch {
            self.branch = branch;
            self.runs = None;
            self.jobs.clear();
            self.log = None;
            self.unfolded = None;
            self.said = None;
            self.polling = None;
            self.read(cx);
        }
        let body = div()
            .id("pipelines")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(6.))
            .flex()
            .flex_col();
        let note = |text: SharedString| {
            div()
                .px(px(8.))
                .py(px(6.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(text)
        };
        let Some(branch) = self.branch.clone() else {
            return body.child(note(
                "Open a branch or a merge request to see its pipelines.".into(),
            ));
        };
        // No pipeline yet: the window is its empty state, the branch and the way to start one in it.
        if matches!(&self.runs, Some(Ok(runs)) if runs.is_empty()) {
            return body.child(self.no_runs(&branch, cx));
        }
        let body = body.child(self.header(cx));
        let runs =
            match &self.runs {
                None => {
                    return body.child(div().px(px(12.)).py(px(6.)).child(
                        artoo_ui_kit::fresh::busy("pipelines-read", "Reading the pipelines…"),
                    ));
                }
                Some(Err(e)) => return body.child(note(e.clone().into())),
                Some(Ok(runs)) => runs.clone(),
            };
        let mut rows = Vec::new();
        for run in &runs {
            rows.push(self.run_row(run, cx));
            let open = self.unfolded == Some(run.id);
            // Read while it is open or on its way shut: what the fold draws then.
            let jobs = (open || self.leaving == Some(run.id)).then(|| self.job_rows(run.id, cx));
            rows.push(
                artoo_ui_kit::fold::content(("pipelines-jobs", run.id), open, move || {
                    div().flex().flex_col().children(jobs.into_iter().flatten())
                })
                .into_any_element(),
            );
        }
        body.children(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_says_how_long_and_whether_it_is_done() {
        assert_eq!(took(42), "42s");
        assert_eq!(took(95), "1m 35s");
        assert_eq!(took(3720), "1h 2m");
        assert!(not_done("running") && not_done("pending") && !not_done("manual"));
        assert!(ended("failed") && !ended("running"));
    }
}
