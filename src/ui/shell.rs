//! A window's repository tabs, the tab's side: the tabs are the window's (`tabs.rs`); a tab is a
//! workspace, and the window says to agents that it is there and what it has open (#153).

use super::Workspace;
use super::address::Goal;
use super::tabs::{Tab, Tabs};
use crate::address::Address;
pub(super) use artoo_shell_api::tabs::{TabInfo, TabModel};
use gpui::{App, Context, FocusHandle, WeakEntity, Window};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// A window: its tabs.
pub type Shell = Tabs<Workspace>;

impl Tab for Workspace {
    fn make(
        path: Option<PathBuf>,
        first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Workspace::new(path, first, window, cx)
    }

    fn join(&mut self, tabs: WeakEntity<Shell>, model: TabModel) -> Rc<Cell<bool>> {
        self.shell = Some(tabs);
        *self.model_cell.borrow_mut() = model.clone();
        self.tabs = model;
        self.on_screen.clone()
    }

    fn root(&self) -> Option<PathBuf> {
        self.root.clone()
    }

    fn project(&self) -> Option<PathBuf> {
        self.project.clone()
    }

    fn host(&self) -> Option<String> {
        self.web.as_ref().map(|web| web.host().to_owned())
    }

    fn info(&self, cx: &App) -> (String, bool, usize) {
        (self.tab_title(), self.has_news(cx), self.inbox_unread(cx))
    }

    fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }
}

/// A window's tabs (`primary`: the first window, which keeps the session and opens what agents ask for).
pub(super) fn new(
    path: Option<PathBuf>,
    primary: bool,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Shell {
    let shell = Tabs::new(path, primary, window, cx);
    // Agents read whether this window is there and what it has open; the first window opens
    // what they ask for (#153).
    let beat = Rc::new(RefCell::new(Beat::default()));
    cx.spawn_in(window, async move |this, cx| {
        loop {
            // An agent that called a tool calls the next one soon: it is not kept for a beat each time.
            for _ in 0..20 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let calls = beat.clone();
                let busy = this.update(cx, |this, cx| {
                    let mut beat = calls.borrow_mut();
                    if this.primary() && beat.busy() {
                        beat.answer_calls(cx);
                    }
                });
                if busy.is_err() {
                    return;
                }
            }
            let beat = beat.clone();
            if this
                .update_in(cx, |this, window, cx| {
                    beat.borrow_mut().beat(this, window, cx)
                })
                .is_err()
            {
                return;
            }
        }
    })
    .detach();
    // `artoo://` links come sooner than the beat: someone has just clicked one.
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(400))
                .await;
            let links = cx
                .background_executor()
                .spawn(async { artoo_agents::addresses() })
                .await;
            if links.is_empty() {
                continue;
            }
            let open = this.update_in(cx, |this, window, cx| {
                open_addresses(this, links, window, cx);
            });
            if open.is_err() {
                return;
            }
        }
    })
    .detach();
    let key = cx.entity_id().as_u64();
    let folder = crate::bus::folder(cx);
    cx.on_release(move |_, _| {
        folder.absent(std::process::id(), key);
        super::system_notes::set_front(key, false);
    })
    .detach();
    // While a window is in front, news is not sent to the system's notifications (#26).
    super::system_notes::set_front(key, window.is_window_active());
    cx.observe_window_activation(window, move |_, window, _| {
        super::system_notes::set_front(key, window.is_window_active());
    })
    .detach();
    // The first start: Set up over the welcome (#143); a release that adds a part, that part. A snapshot draws it only
    // when asked.
    let snapshot = cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some();
    if primary && !snapshot {
        super::window_state::keep(window, cx);
        shell.active().update(cx, |w, cx| w.open_setup_due(cx));
    }
    shell
}

/// Opens each of `links` this window is to: the one with the project's tab, else the first; a link that is no address
/// is let go.
fn open_addresses(
    shell: &mut Shell,
    links: Vec<(String, String)>,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    for (name, link) in links {
        let Some(address) = Address::parse(&link) else {
            artoo_agents::take_address(&name);
            continue;
        };
        let folder = shell.active().read(cx).folder_of(&address.project);
        let has = |shell: &Shell| folder.as_ref().is_some_and(|at| shell.tab_of(at).is_some());
        let here = has(shell);
        let elsewhere = || {
            cx.windows().into_iter().any(|w| {
                (w.downcast::<Shell>())
                    .and_then(|w| w.read(cx).ok())
                    .is_some_and(has)
            })
        };
        if !here && (!shell.primary() || elsewhere()) || !artoo_agents::take_address(&name) {
            continue;
        }
        (shell.active()).update(cx, |ws, cx| ws.open_address(address, cx));
        window.activate_window();
        cx.activate(true);
    }
}

/// What a window last said to agents.
#[derive(Default)]
struct Beat {
    /// The projects it said it has open, and when.
    said: Vec<PathBuf>,
    said_at: i64,
    /// The plugins' tools it said it has (#213).
    tools: Vec<crate::bus::PluginTool>,
    /// The events whose project a tab had while they waited: closed since, that tab is not opened again for them
    /// (#254). Only those still waiting are kept.
    had: std::collections::HashSet<String>,
    /// When an agent last called a tool.
    called: Option<std::time::Instant>,
}

impl Beat {
    /// Whether an agent called a tool in the last half minute.
    fn busy(&self) -> bool {
        (self.called).is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(30))
    }

    /// Runs the tools agents called since the last time.
    fn answer_calls(&mut self, cx: &mut Context<Shell>) {
        let folder = crate::bus::folder(cx);
        for call in folder.calls(std::process::id()) {
            self.called = Some(std::time::Instant::now());
            let folder = folder.clone();
            match artoo_plugin_sdk::tools::call(cx, &call.tool, call.args) {
                Some(task) => cx
                    .spawn(async move |_, _| folder.answer_call(&call.uid, task.await))
                    .detach(),
                None => folder.answer_call(
                    &call.uid,
                    Err(format!("{} is not here: its plugin is off", call.tool)),
                ),
            }
        }
    }

    /// Every 2 s: the window says it is there and what it has open (#153); the first window also
    /// opens a project an agent asked for, or acted on, that no window has, as a tab behind the one
    /// on screen — its workspace then takes the agent's event.
    fn beat(&mut self, shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
        let folder = crate::bus::folder(cx);
        let mut projects = shell.projects(cx);
        let now = crate::bus::now();
        // The plugins' tools, said by the first window, which runs agents' calls of them (#213).
        let tools: Vec<crate::bus::PluginTool> = if shell.primary() {
            (artoo_plugin_sdk::tools::listed(cx).into_iter())
                .map(|t| crate::bus::PluginTool {
                    name: t.name,
                    description: t.description,
                    input: t.input,
                    plugin: t.plugin,
                })
                .collect()
        } else {
            Vec::new()
        };
        // Said again when it changes, and every 10 s so it stays fresh.
        if projects != self.said || tools != self.tools || now - self.said_at >= 10 {
            let presence = crate::bus::Presence {
                pid: std::process::id(),
                projects: projects.clone(),
                beat: now,
                tools: tools.clone(),
            };
            if folder.present(cx.entity_id().as_u64(), &presence) {
                self.said = projects.clone();
                self.tools = tools;
                self.said_at = now;
            }
        }
        self.show_asked(shell, window, cx);
        if !shell.primary() {
            return;
        }
        let pid = std::process::id();
        self.answer_calls(cx);
        // A tab still loading counts as open on its folder (`Tabs::projects`).
        let elsewhere: Vec<PathBuf> = folder
            .running()
            .into_iter()
            .filter(|p| p.pid == pid)
            .flat_map(|p| p.projects)
            .collect();
        let events = folder.events();
        self.had.retain(|uid| events.iter().any(|e| e.uid == *uid));
        for event in events {
            let project = event.project.clone();
            // `show_asked`'s, another window's that has it.
            if matches!(event.what, crate::bus::What::Show { .. }) {
                continue;
            }
            if !projects.contains(&project) && !elsewhere.contains(&project) {
                if !project.is_dir() {
                    folder.take_event(&event.uid);
                    continue;
                }
                // Its tab was closed before it came on screen: the reviewer said no; it waits for the project's
                // next tab, and opens none (#254).
                if self.had.contains(&event.uid) {
                    continue;
                }
                shell.open_behind(project.clone(), window, cx);
                projects.push(project.clone());
                let said = format!(
                    "{} opened {} in a tab",
                    event.agent,
                    crate::labels::project_name(&project)
                );
                shell
                    .active()
                    .update(cx, |w, cx| w.toast_info(said.into(), cx));
            }
            if event.what == crate::bus::What::Open {
                folder.take_event(&event.uid);
            } else {
                self.had.insert(event.uid.clone());
            }
        }
    }
}

impl Beat {
    /// What `artoo` in a terminal asked for (`What::Show`): the window that has the folder open comes to the front on it,
    /// the first window opens it when none has.
    fn show_asked(&mut self, shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
        let folder = crate::bus::folder(cx);
        for event in folder.events() {
            let crate::bus::What::Show { changes } = &event.what else {
                continue;
            };
            let project = &event.project;
            let here = shell.tab_of(project).is_some();
            let elsewhere = || {
                let windows: Vec<_> = cx.windows();
                windows.into_iter().any(|w| {
                    // This one is being updated: it cannot be read here, and has not got it.
                    (w.downcast::<Shell>())
                        .and_then(|w| w.read(cx).ok())
                        .is_some_and(|s| s.tab_of(project).is_some())
                })
            };
            if !here && (!shell.primary() || elsewhere()) || !folder.take_event(&event.uid) {
                continue;
            }
            if !project.is_dir() {
                continue;
            }
            let page = (changes.as_deref())
                .and_then(super::agent_events::changes_page)
                .map(|(page, _)| page.route());
            let tab = shell.open_tab(project.clone(), window, cx);
            tab.update(cx, |ws, cx| {
                ws.pending_link = page.map(|page| Goal::At(page, None));
                ws.follow_pending_link(cx);
            });
            window.activate_window();
            cx.activate(true);
        }
    }
}

impl Workspace {
    pub(super) fn tab_title(&self) -> String {
        // Its own name when it has one (the developer, 2026-10-23), else its folder's.
        self.root
            .as_deref()
            .map_or_else(|| "New tab".to_owned(), crate::labels::project_name)
    }

    pub(super) fn has_news(&self, cx: &gpui::App) -> bool {
        self.branches().is_some_and(|b| b.has_news(cx))
    }

    /// Runs `f` on the shell this workspace is a tab of.
    pub(super) fn with_shell(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    ) {
        // After the event: the shell reads its tabs' workspaces (closing one reads its path), and
        // this workspace is still being updated now — reading it then panics.
        if let Some(shell) = self.shell.as_ref().and_then(WeakEntity::upgrade) {
            window.defer(cx, move |window, cx| {
                shell.update(cx, |s, cx| f(s, window, cx));
            });
        }
    }
}
