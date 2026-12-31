//! Coding agents and Artoo (#165): the chats it knows (a tab's: `chats`, and the reviewer's comments to them:
//! `comments`), the MCP server an agent runs (`mcp`), `agent-watch`, the
//! comments sent to a chat and their answers, notes, the kinds of agent (Claude Code's `claude`, Codex's `codex`); how a chat's badge and the notes are drawn (`view`), an
//! agent's form under its question (`form`),
//! the notes' summary over the diff a piece of the item page (`summary`), the Agents window a tool window
//! (`window`), the card asking which chat a card over the window (`pick`), Set up's Agents a part of Set up (`setup`).
//! It reads requests through the hosts' contract (`artoo_hosts_api`), the hosts it is handed.
//! The app reaches it through its contract (`artoo_agents_api`) and the functions below: the wiring and the commands
//! an agent runs.

mod agents;
mod antigravity;
mod chats;
mod cites;
mod claude;
mod codex;
mod comments;
mod connect;
mod contract;
mod drafts;
mod form;
mod hook;
mod inbox;
mod mcp;
mod pick;
mod review;
mod sessions;
mod setup;
mod tab;
mod talk;
mod targets;
mod threads;
mod view;
mod watch;
mod window;

use artoo_agents_api::aim::{Aim, bind};
use artoo_agents_api::bus::Chat;
use artoo_agents_api::comment::Comment;
use artoo_agents_api::tab::Agents;
use artoo_core::{applog, generated, git, labels, platform, storage};
use artoo_hosts_api::Hosts;

use gpui::App;
use std::rc::Rc;
use std::sync::Arc;

gpui::actions!(
    artoo,
    [
        /// ⇧⌘A: the Agents window shown or hidden.
        ToggleAgents,
        /// ⌘⇧J: the chats' list, Find a chat taking the keys (Design round 75 D1).
        ShowChats
    ]
);

/// Where a comment written on `page` (its route, none where the page is no item) of `branch` goes.
pub fn aim(agents: &Rc<dyn Agents>, page: Option<&str>, branch: Option<&str>, cx: &App) -> Aim {
    tab::of(agents).map_or(Aim::Ask, |a| a.chats.read(cx).aim(page, branch))
}

/// Where a comment being written for `chat` goes: there still, or it ended meanwhile.
pub fn aim_still(agents: &Rc<dyn Agents>, chat: &Chat, cx: &App) -> Aim {
    tab::of(agents).map_or(Aim::Ask, |a| {
        targets::Targets::still(chat, &a.chats.read(cx).list)
    })
}

/// Where `comment`, a draft, goes: the chat it was written for, else its branch's.
pub fn aim_of(agents: &Rc<dyn Agents>, comment: &Comment, cx: &App) -> Aim {
    tab::of(agents).map_or(Aim::Ask, |a| {
        let chats = a.chats.read(cx);
        chats.targets.aim_of(comment, &chats.list)
    })
}

/// The chats a comment can go to, each always at its own place in the list.
pub fn offered(agents: &Rc<dyn Agents>, cx: &App) -> Vec<Chat> {
    tab::of(agents).map_or_else(Vec::new, |a| {
        let chats = a.chats.read(cx);
        chats.targets.offered(&chats.list)
    })
}

/// The reviewer picked `chat` for `page`'s comments (for `branch`'s where the page is no item).
pub fn aim_at(
    agents: &Rc<dyn Agents>,
    page: Option<&str>,
    branch: Option<&str>,
    chat: &Chat,
    cx: &mut App,
) {
    let by_branch = branch.map(targets::branch_key);
    if let Some(a) = tab::of(agents) {
        a.chats.update(cx, |c, cx| {
            c.targets.set(page.or(by_branch.as_deref()), chat);
            cx.notify();
        });
    }
}

/// Chat `session` opened `page`: its comments go back to it. `over`, whatever was picked there before.
pub fn opened(agents: &Rc<dyn Agents>, page: &str, session: &str, over: bool, cx: &mut App) {
    if let Some(a) = tab::of(agents) {
        a.chats.update(cx, |c, _| {
            if let Some(chat) = targets::follow(session, 0, &c.list).cloned() {
                c.targets.opened(page, &chat, over);
            }
        });
    }
}

/// Draft `id` goes to `chat` instead.
pub fn retarget(agents: &Rc<dyn Agents>, id: u64, chat: &Chat, cx: &mut App) {
    if let Some(a) = tab::of(agents) {
        a.change(cx, |c| c.change(id, |c| c.sent = Some(bind(chat))));
        a.chats.update(cx, |c, _| c.targets.set(None, chat));
    }
}

/// `artoo://` link `link` left for the window to open.
pub fn ask_address(link: &str) -> Result<(), String> {
    let bus = agents::Bus::new().ok_or("Artoo has no folder of its own here")?;
    bus.ask_address(link).map_err(|e| e.to_string())
}

/// `link` opened in the window that runs, or in one started for it.
pub fn show_address(link: &str) -> Result<(), String> {
    let runs = agents::Bus::new().is_some_and(|bus| !bus.running().is_empty());
    ask_address(link)?;
    if runs {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // On no folder: the window comes back as it was left.
    artoo_core::platform::launch(&exe, std::path::Path::new(""))
        .map_err(|e| format!("Artoo could not be started: {e}"))
}

/// The links left and not opened yet, each with its name for `take_address`.
pub fn addresses() -> Vec<(String, String)> {
    agents::Bus::new().map_or_else(Vec::new, |bus| bus.addresses())
}

/// Takes link `name`: true for the one taker only.
pub fn take_address(name: &str) -> bool {
    agents::Bus::new().is_some_and(|bus| bus.take_address(name))
}

/// The chat event `uid`, taken, is from.
pub fn opener(uid: &str) -> Option<String> {
    agents::Bus::new()?.take_opener(uid)
}

/// Wires the agents in: the contract other features read them through (`artoo_agents_api`) — the kinds of agent,
/// Claude Code, Codex and Antigravity, the reports chats drafted, the folder the windows read, how a tab's agents are made and
/// drawn — and their parts in every tab: the notes'
/// summary over the diff, the Agents window, the card asking which chat, Settings → Agents, Set up's Agents.
pub fn install(cx: &mut gpui::App) {
    {
        use artoo_agents_api::notices::{ASKS, DONE, PRESENCE, SHOWS};
        use artoo_shell_api::notices::{Kind, Source, Why, add_source};
        add_source(
            cx,
            Source::new(
                "agents",
                "Agents",
                vec![
                    // What waits on you sounds by default (Design round 90, A2).
                    Kind::listed(ASKS, "An agent asks you")
                        .toast()
                        .system()
                        .sound()
                        .why(Why::Asks),
                    Kind::listed(DONE, "An agent finished").system(),
                    Kind::homed(SHOWS, "An agent shows you something")
                        .toast()
                        .system(),
                    Kind::homed(PRESENCE, "An agent comes or goes").toast(),
                ],
            )
            .order(20),
        );
    }
    for (order, provider) in agents::providers() {
        artoo_agents_api::provider::add(cx, order, provider);
    }
    artoo_agents_api::provide(cx, Arc::new(contract::ReportDraftsImpl));
    artoo_agents_api::bus::provide(cx, Arc::new(contract::FolderImpl));
    artoo_agents_api::tab::provide(cx, std::rc::Rc::new(tab::make));
    artoo_agents_api::view::provide(cx, std::rc::Rc::new(contract::RendererImpl));
    use artoo_shell_api::{Action, Heading, Menu, when};
    artoo_shell_api::add_action(
        cx,
        Action::new("agents.window", ToggleAgents)
            .heading(Heading::View)
            .words("Show or hide the Agents window")
            // Its places in ⌘K and the View menu among Artoo's own, as it always had.
            .order(100)
            // ⇧⌘A as Design gives it; ⌥⌘A sends to an agent (D12, X3).
            .key("cmd-shift-a", when::NOT_TYPING)
            .menu(Menu::View, "Agents")
            .at(0, 4),
    );
    artoo_shell_api::add_action(
        cx,
        Action::new("agents.chats", ShowChats)
            .heading(Heading::View)
            .words("Find a chat")
            .order(101)
            .key("cmd-shift-j", when::NOT_TYPING),
    );
    // After Accounts (#203).
    artoo_shell_api::add_settings_section(
        cx,
        artoo_shell_api::settings::Section {
            id: artoo_agents_api::view::SETTINGS,
            title: "Agents",
            icon: "bot",
            order: 60,
        },
    );
    for named in [
        artoo_shell_api::settings::Named::new(artoo_agents_api::view::SETTINGS, "Claude Code")
            .words("mcp agent chat connect"),
        artoo_shell_api::settings::Named::new(artoo_agents_api::view::SETTINGS, "Codex")
            .words("mcp agent chat connect"),
        artoo_shell_api::settings::Named::new(artoo_agents_api::view::SETTINGS, "Antigravity")
            .words("mcp agent chat connect gemini google agy"),
    ] {
        artoo_shell_api::add_setting(cx, named);
    }
    artoo_shell_api::add_parts(cx, parts);
}

/// What an agent runs in its chat (`claude mcp add artoo -- <this> mcp`): the MCP server, reading requests through
/// `hosts`; no window.
pub fn serve_mcp(hosts: Arc<dyn Hosts>) {
    mcp::run(hosts)
}

/// `project` shown in the window that runs, or in one started for it, with `changes` on it when there are some: what
/// `artoo` in a terminal does.
pub fn show(
    project: std::path::PathBuf,
    changes: Option<artoo_agents_api::bus::What>,
) -> Result<(), String> {
    let bus = agents::Bus::new().ok_or("Artoo has no folder of its own here")?;
    let changes = changes.map(Box::new);
    let runs = !bus.running().is_empty();
    bus.event(&agents::event(
        project.clone(),
        artoo_agents_api::bus::What::Show { changes },
    ))
    .map_err(|e| e.to_string())?;
    if runs {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    artoo_core::platform::launch(&exe, &project)
        .map_err(|e| format!("Artoo could not be started: {e}"))
}

/// A chat's watcher (`agent-watch`, `--hook` from Claude Code's hook): its chat's comments handed over, then it exits
/// so the agent wakes. With `--antigravity` it is that agent's hook, which says whether the chat should start one.
pub fn watch() {
    let told = |word: &str| std::env::args().skip(2).any(|a| a == word);
    if told(antigravity::HOOK_ARG) {
        return antigravity::hooked();
    }
    watch::run(told("--hook"))
}

/// The parts of a tab that offers its agents' notes, its chats and its comments to them; none in one that does not.
fn parts(
    frame: std::rc::Rc<dyn artoo_shell_api::Frame>,
    _: &mut gpui::Window,
    cx: &mut gpui::App,
) -> artoo_shell_api::Parts {
    let Some(agents) = frame
        .services()
        .get::<std::rc::Rc<dyn artoo_agents_api::tab::Agents>>()
    else {
        return Default::default();
    };
    let Some(tab) = tab::of(&agents) else {
        return Default::default();
    };
    let tool = window::tool(tab.chats.clone(), tab.comments.clone(), frame.clone(), cx);
    let chats_window = (tool.view.clone())
        .downcast::<window::AgentsWindow>()
        .ok()
        .map(|w| w.downgrade());
    let chats_frame = frame.clone();
    artoo_shell_api::Parts {
        settings: vec![connect::settings(tab.connect.clone(), cx)],
        setup: vec![setup::part(tab.connect.clone(), frame.clone(), cx)],
        overlay: Some(pick::overlay(tab.card.clone(), frame.clone(), cx)),
        tool: Some(tool),
        actions: vec![
            (
                Box::new(ToggleAgents),
                std::rc::Rc::new(move |_, cx| {
                    frame.toggle_tool(artoo_agents_api::view::WINDOW, cx)
                }),
            ),
            (
                Box::new(ShowChats),
                std::rc::Rc::new(move |_, cx| {
                    chats_frame.show_tool(Some(artoo_agents_api::view::WINDOW), cx);
                    if let Some(window) = chats_window.as_ref().and_then(|w| w.upgrade()) {
                        window.update(cx, |w, cx| w.open_chats(cx));
                    }
                }),
            ),
        ],
        ..Default::default()
    }
}

/// An agent's words, each `path:line` of `folder` in them drawn in its sentence: hovered, the lines around; a click
/// opens it in Code, as `host` does it.
pub fn words(
    text: &str,
    key: String,
    rich: bool,
    folder: &std::path::Path,
    host: Rc<dyn artoo_agents_api::view::AgentsHost>,
    sel: Option<artoo_ui_kit::markdown::Selecting>,
    cx: &App,
) -> gpui::AnyElement {
    talk::words(text, key, rich, folder, Some(host), sel, cx)
}

/// Whether comment `c`'s answer went to its agent after its last question: its choices then take no key.
pub fn answer_sent(c: &artoo_agents_api::comment::Comment) -> bool {
    form::answer_sent(c)
}
