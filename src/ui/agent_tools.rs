//! What an agent does in Artoo besides the review (#258): reads the pages open on its project and their groups, opens
//! or closes a page, makes or changes a group, runs a command ⌘K offers. Each is an `artoo.` tool of the app's own
//! (`artoo_plugin_sdk::tools`), listed and called as the plugins' are; the MCP server gives each the agent's project
//! (`project`), and the tool acts in the tab that has it open, in whichever window. The review's own — comments moved,
//! archived, resolved, files marked viewed, the Inbox — are in `agent_acts`. What speaks for the reviewer (sends,
//! approves, merges) runs only with `asked`, when they asked for it (the owner, 2026-12-29: an agent does what they can).

use super::Workspace;
use super::agent_acts;
use super::grouping::list_of;
use super::groups::{Group, List, Row, Target, Unit};
use super::shell::Shell;
use super::spaces::GROUPS;
use artoo_core::links::Target as Link;
use artoo_core::route::Route;
use artoo_plugin_sdk::tools::{self, Tool};
use gpui::{App, Context, Task, Window, WindowHandle};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// A tool's work in the project's tab: its answer, or why not.
type InTab =
    fn(&mut Workspace, &Value, &mut Window, &mut Context<Workspace>) -> Result<String, String>;

#[derive(Clone, Copy)]
enum Run {
    Tab(InTab),
    /// A ⌘K command, run with its tab on screen.
    Command,
}

const PAGES: &str = r#"{"type": "object", "properties": {}}"#;
const OPEN: &str = r#"{"type": "object", "properties": {
  "route": {"type": "string", "description": "A page open already, as artoo_pages lists it."},
  "request": {"type": "integer", "description": "A merge request's number."},
  "commit": {"type": "string", "description": "A commit's sha, or its start."},
  "branch": {"type": "string", "description": "A branch's name."}}}"#;
const CLOSE: &str = r#"{"type": "object", "required": ["route"], "properties": {
  "route": {"type": "string", "description": "The page, as artoo_pages lists it."}}}"#;
const NEW_GROUP: &str = r#"{"type": "object", "required": ["name"], "properties": {
  "name": {"type": "string"},
  "pages": {"type": "array", "items": {"type": "string"}, "description": "Pages open already, by their route as artoo_pages lists them; none makes an empty group."},
  "in": {"type": "string", "description": "The list it goes in, by its id as artoo_pages heads it (`requests`, `branches`, `groups`). By default the pages' own list when they are all of one, else `groups`."}}}"#;
const EDIT_GROUP: &str = r#"{"type": "object", "required": ["group"], "properties": {
  "group": {"type": "integer", "description": "The group's id, as artoo_pages lists it."},
  "name": {"type": "string", "description": "Its new name."},
  "add": {"type": "array", "items": {"type": "string"}, "description": "Open pages, by their route, moved into it at its bottom."},
  "folded": {"type": "boolean", "description": "Folded to its head, or open."},
  "ungroup": {"type": "boolean", "description": "The group taken away, what it holds standing where it stood."},
  "close_pages": {"type": "boolean", "description": "Its pages closed, and the group with them."}}}"#;
const REQUESTS: &str = r#"{"type": "object", "properties": {
  "words": {"type": "string", "description": "Only those whose title, number, branch or author hold this, as the list's filter finds them."}}}"#;
const COMMANDS: &str = r#"{"type": "object", "properties": {
  "words": {"type": "string", "description": "Only the commands whose words hold this."}}}"#;
const RUN: &str = r#"{"type": "object", "required": ["id"], "properties": {
  "asked": {"type": "boolean", "description": "true for a command marked (asked): the reviewer asked for exactly this in the chat."},
  "id": {"type": "string", "description": "The command's id, as artoo_commands lists it."}}}"#;

/// Each tool: its name, what it does, what it takes, how it runs.
const TOOLS: &[(&str, &str, &str, Run)] = &[
    (
        "artoo.pages",
        "The pages open in Artoo on this project, as its menu lists them: each list (a space's, and Groups'), the groups in it with their id and name, and each page with its route (what the other artoo_ tools take) and its words; the page on screen is marked.",
        PAGES,
        Run::Tab(pages),
    ),
    (
        "artoo.open_page",
        "Open a page in Artoo on this project, on screen in its tab: a page open already (`route`), a merge request (`request`), a commit (`commit`) or a branch (`branch`). To point the reviewer at a line or a comment, use show.",
        OPEN,
        Run::Tab(open_page),
    ),
    (
        "artoo.close_page",
        "Close a page open in Artoo on this project; the reviewer can reopen it.",
        CLOSE,
        Run::Tab(close_page),
    ),
    (
        "artoo.new_group",
        "Make a group of pages in Artoo's menu on this project, with a name: of pages open already, or empty for pages to come. Answers its id.",
        NEW_GROUP,
        Run::Tab(new_group),
    ),
    (
        "artoo.edit_group",
        "Change a group of Artoo's menu on this project: rename it, move open pages into it, fold or open it, ungroup it (its pages stay), or close its pages.",
        EDIT_GROUP,
        Run::Tab(edit_group),
    ),
    (
        "artoo.requests",
        "The merge requests Artoo's list has on this project, as it groups them (yours to review first): each one's number, title, author, branches, whether it is a draft or has conflicts, and its comments. get_request reads one whole; artoo_open_page opens it.",
        REQUESTS,
        Run::Tab(requests),
    ),
    (
        "artoo.commands",
        "The commands Artoo's ⌘K offers, each with its id and words: what artoo_run_command runs. Those marked (asked) speak for the reviewer — send, approve, merge —: run one only when the reviewer asked for exactly that in the chat.",
        COMMANDS,
        Run::Tab(commands),
    ),
    (
        "artoo.run_command",
        "Run a command of Artoo's ⌘K (artoo_commands) in this project's tab, which comes on screen: it acts on the page there, as the reviewer's ⌘K would. One that opens a form or a picker leaves it to the reviewer.",
        RUN,
        Run::Command,
    ),
    (
        "artoo.chats",
        "The agents' chats Artoo knows on this project, yours among them: each one's id, agent, title, branch and whether it listens for review comments.",
        agent_acts::CHATS,
        Run::Tab(agent_acts::chats),
    ),
    (
        "artoo.comments",
        "Every comment for agents on this project, of all chats, with its id, how it stands (draft, sent, addressed, resolved), its chat, its place and the whole thread. Your own chat's new ones come with list_comments.",
        agent_acts::COMMENTS,
        Run::Tab(agent_acts::comments),
    ),
    (
        "artoo.edit_comments",
        "Change comments for agents as the reviewer can, when they ask for it: send or move them to another chat, resolve or reopen them, archive them or bring them back, delete them.",
        agent_acts::EDIT_COMMENTS,
        Run::Tab(agent_acts::edit_comments),
    ),
    (
        "artoo.mark_viewed",
        "Mark files or whole folders of the diff on screen viewed, or no longer, when the reviewer asks for it.",
        agent_acts::VIEWED,
        Run::Tab(agent_acts::viewed),
    ),
    (
        "artoo.discussion",
        "Reply in a discussion of the merge request on screen in the reviewer's name, resolve it or open it again: only what the reviewer asked for in the chat. For remarks of your own use add_pending_comment.",
        agent_acts::DISCUSSION,
        Run::Tab(agent_acts::discussion),
    ),
    (
        "artoo.inbox",
        "The rows of Artoo's Inbox on this project, each with its key and what happened.",
        agent_acts::INBOX,
        Run::Tab(agent_acts::inbox),
    ),
    (
        "artoo.inbox_done",
        "Mark rows of the Inbox done when the reviewer asks for it, as E does; the reviewer can undo it from the toast.",
        agent_acts::INBOX_DONE,
        Run::Tab(agent_acts::inbox_done),
    ),
];

/// Commands an agent runs only when the reviewer asked for them (`asked`): what speaks for them — sends, approves,
/// merges — or leaves what they work in.
const THE_REVIEWERS: &[&str] = &[
    "agents.send",
    "requests.approve",
    "requests.delete-draft",
    "requests.leave",
    "requests.mark-ready",
    "requests.merge",
    "requests.rebase",
    "requests.react",
    "requests.send-now",
    "requests.since-read",
    "requests.submit",
    "requests.resolve",
    "shell.quit",
];

/// The app's tools offered with the plugins' (before them: the `artoo` namespace is the app's).
pub(super) fn install(cx: &mut App) {
    for &(name, description, input, run) in TOOLS {
        let call: tools::Call = Rc::new(move |args, cx| call(run, &args, cx));
        let tool = Tool {
            name,
            description,
            input,
            call,
        };
        // Refused only for a name taken: the app's are added first, so that is a mistake here, which the test sees.
        let _ = tools::add(cx, tool);
    }
}

/// A command an agent may run: offered in ⌘K, not the reviewer's.
fn offered(action: &artoo_shell_api::Action) -> bool {
    action.words.is_some()
}

fn call(run: Run, args: &str, cx: &mut App) -> Task<Result<String, String>> {
    let args: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let Some(project) = args["project"].as_str().map(PathBuf::from) else {
        return Task::ready(Err("no project: the MCP server gives it".into()));
    };
    // After the window that runs the calls is done with its frame: the project's window may be that one.
    cx.spawn(async move |cx| {
        // The project, else the worktree the agent is in when that is what a tab has open.
        let here = args["here"].as_str().map(PathBuf::from);
        let held = cx
            .update(|cx| {
                holding(&project, cx).or_else(|| here.as_deref().and_then(|h| holding(h, cx)))
            })
            .ok_or_else(|| not_open(&project))?;
        let (window, ix) = held;
        match run {
            Run::Tab(work) => window
                .update(cx, |shell, window, cx| {
                    let ws = shell.tab(ix).ok_or_else(|| not_open(&project))?;
                    ws.update(cx, |ws, cx| work(ws, &args, window, cx))
                })
                .map_err(|e| e.to_string())?,
            Run::Command => {
                let id = args["id"].as_str().unwrap_or_default().to_owned();
                let found = cx.update(|cx| {
                    (artoo_shell_api::actions(cx).iter())
                        .find(|a| a.id == id && offered(a))
                        .map(|a| (a.act.boxed_clone(), a.words.unwrap_or_default()))
                });
                if THE_REVIEWERS.contains(&id.as_str()) {
                    agent_acts::asked(&args)?;
                }
                let Some((act, words)) = found else {
                    return Err(format!(
                        "no command `{id}` here: artoo_commands lists those an agent may run"
                    ));
                };
                window
                    .update(cx, |shell, window, cx| {
                        if shell.active_ix() != ix {
                            shell.select(ix, window, cx);
                        }
                    })
                    .map_err(|e| e.to_string())?;
                // Its tab drawn once, so the command reaches the page there.
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                window
                    .update(cx, |_, window, cx| window.dispatch_action(act, cx))
                    .map_err(|e| e.to_string())?;
                Ok(format!("Ran “{words}”."))
            }
        }
    })
}

fn not_open(project: &Path) -> String {
    format!(
        "{} is not open in Artoo: open_artoo opens it",
        project.display()
    )
}

/// The window and the tab that have `project` open.
fn holding(project: &Path, cx: &mut App) -> Option<(WindowHandle<Shell>, usize)> {
    cx.windows().into_iter().find_map(|window| {
        let shell = window.downcast::<Shell>()?;
        let ix = shell.read(cx).ok()?.tab_with(project, cx)?;
        Some((shell, ix))
    })
}

/// A list of routes in `args[key]`, each a page open in `ws`; why not when one is not.
fn open_pages(ws: &Workspace, args: &Value, key: &str) -> Result<Vec<Route>, String> {
    let mut out = Vec::new();
    for text in args[key].as_array().into_iter().flatten() {
        let text = text.as_str().unwrap_or_default();
        out.push(open_page_of(ws, text)?);
    }
    Ok(out)
}

fn open_page_of(ws: &Workspace, text: &str) -> Result<Route, String> {
    Route::parse(text)
        .filter(|r| ws.nav.opened(r).is_some())
        .ok_or_else(|| format!("`{text}` is no page open here: artoo_pages lists them"))
}

/// The requests the list has, by its groups, the filter's words applied.
fn requests(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let api = ws.requests_api().ok_or(
        "This project has no merge requests in Artoo: no remote, or no token for its host",
    )?;
    let words = args["words"].as_str().unwrap_or_default();
    let shown = api.shown(words, cx);
    if shown.is_empty() {
        return Ok(match words.is_empty() {
            true => "No merge request is listed".into(),
            false => format!("No merge request holds {words}"),
        });
    }
    let mut out = String::new();
    let mut last = None;
    for m in &shown {
        let group = api.group_of(m, cx);
        if last.as_ref() != Some(&group) {
            out.push_str(&format!("{}\n", group_words(&group)));
            last = Some(group);
        }
        let mut facts = vec![
            format!("by {}", m.author),
            format!("{} → {}", m.source, m.target),
        ];
        if m.draft {
            facts.push("draft".into());
        }
        if m.conflicts {
            facts.push("conflicts".into());
        }
        if m.comments > 0 {
            facts.push(format!("{} comments", m.comments));
        }
        out.push_str(&format!(
            "  !{} {} — {}\n",
            m.iid,
            m.title,
            facts.join(" · ")
        ));
    }
    Ok(out.trim_end().to_owned())
}

/// A group of the requests' list, as its head says it.
fn group_words(group: &artoo_requests_api::Group) -> String {
    use artoo_requests_api::Group as G;
    match group {
        G::You => "Your turn".into(),
        G::Updated => "Your turn again".into(),
        G::Reviewed => "Reviewed".into(),
        G::Others => "Others'".into(),
        G::Yours => "Yours".into(),
        G::Author(who) => who.clone(),
        other => format!("{other:?}"),
    }
}

fn pages(
    ws: &mut Workspace,
    _: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let groups = ws.synced_groups();
    let mut out = String::new();
    for space in ws.offered_spaces(cx) {
        let list = list_of(space.space);
        let rows = groups.rows(&list);
        if rows.is_empty() && space.space == GROUPS {
            continue;
        }
        out.push_str(&format!("{} (`{}`)\n", space.label, space.space.name()));
        for (depth, row) in rows {
            let indent = "  ".repeat(depth + 1);
            match row {
                Row::Head(group) => out.push_str(&format!("{indent}{}\n", head(group))),
                Row::Page(item) => {
                    let Some(open) = ws.nav.opened(item) else {
                        continue;
                    };
                    let row = ws.item_row(open, cx);
                    let on = if row.on { " · on screen" } else { "" };
                    out.push_str(&format!("{indent}{} — {}{on}\n", item.text(), row.label));
                }
            }
        }
    }
    if out.is_empty() {
        out.push_str("No page is open.");
    }
    Ok(out)
}

fn head(group: &Group) -> String {
    let folded = if group.shut { " · folded" } else { "" };
    let empty = if group.kids.is_empty() {
        " · empty"
    } else {
        ""
    };
    format!("group {} “{}”{folded}{empty}", group.id, group.name)
}

fn open_page(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    if let Some(text) = args["route"].as_str() {
        let item = open_page_of(ws, text)?;
        ws.nav.picked.clear();
        ws.show_open(&item, cx);
        return Ok(format!("Opened {text}."));
    }
    let target = if let Some(iid) = args["request"].as_u64() {
        Link::Request {
            iid,
            note: None,
            line: None,
        }
    } else if let Some(sha) = args["commit"].as_str() {
        Link::Commit(sha.to_owned())
    } else if let Some(name) = args["branch"].as_str() {
        Link::Branch(name.to_owned())
    } else {
        return Err("say which page: route, request, commit or branch".into());
    };
    ws.go_to(target, cx);
    if let Some(why) = ws.error.take() {
        return Err(why.to_string());
    }
    // A request not read yet opens once it is (`pending_link`).
    Ok(if ws.pending_link.is_some() {
        "Asked for: it opens once Artoo has read it.".to_owned()
    } else {
        "Opened.".to_owned()
    })
}

fn close_page(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let text = args["route"].as_str().unwrap_or_default();
    let item = open_page_of(ws, text)?;
    ws.close_open(&item, cx);
    Ok(format!("Closed {text}."))
}

/// The list `args["in"]` names: a space's by its id, or Groups'.
fn named_list(ws: &Workspace, name: &str, cx: &App) -> Result<List, String> {
    if name == GROUPS.name() {
        return Ok(List::Groups);
    }
    (ws.offered_spaces(cx).into_iter())
        .find(|s| s.space.name() == name)
        .map(|s| list_of(s.space))
        .ok_or_else(|| format!("no list `{name}`: artoo_pages heads each with its id"))
}

fn new_group(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let name = (args["name"].as_str().map(str::trim))
        .filter(|n| !n.is_empty())
        .ok_or("a group needs a name")?
        .to_owned();
    let items = open_pages(ws, args, "pages")?;
    let tabs = ws.open_tabs();
    let own: Vec<String> = items.iter().map(|i| tabs.of(i)).collect();
    let list = match args["in"].as_str() {
        Some(name) => named_list(ws, name, cx)?,
        None => match own.first() {
            Some(tab) if own.iter().all(|t| t == tab) && !tab.is_empty() => List::Tab(tab.clone()),
            _ => List::Groups,
        },
    };
    // A space's list holds its own pages alone; Groups' holds any.
    if let List::Tab(tab) = &list
        && let Some(other) = items.iter().zip(&own).find(|(_, t)| *t != tab)
    {
        return Err(format!(
            "{} is not of `{tab}`: put it in `groups`",
            other.0.text()
        ));
    }
    let id = ws.regroup(cx, |groups, _| {
        let id = groups.start(&list, &items);
        if let Some(group) = groups.get_mut(id) {
            group.name = name.clone();
        }
        id
    });
    ws.save_nav();
    cx.notify();
    Ok(format!("Made group {id} “{name}”."))
}

fn edit_group(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let id = args["group"].as_u64().ok_or("say which group: its id")?;
    if ws.synced_groups().get(id).is_none() {
        return Err(format!("no group {id}: artoo_pages lists them"));
    }
    let items = open_pages(ws, args, "add")?;
    let mut done = Vec::new();
    if args["close_pages"].as_bool() == Some(true) {
        ws.close_group(id, cx);
        return Ok(format!("Closed the pages of group {id}."));
    }
    let name = args["name"]
        .as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    let folded = args["folded"].as_bool();
    let ungroup = args["ungroup"].as_bool() == Some(true);
    let refused = ws.regroup(cx, |groups, tabs| {
        let mut refused = Vec::new();
        for item in &items {
            let unit = Unit::Page(item.clone());
            match groups.plan(&unit, Target::List(List::Group(id)), &|i| tabs.of(i)) {
                Some(plan) => {
                    groups.apply(&unit, &plan);
                }
                None => refused.push(item.text()),
            }
        }
        if let Some(group) = groups.get_mut(id) {
            if let Some(name) = name {
                group.name = name.to_owned();
            }
            if let Some(folded) = folded {
                group.shut = folded;
            }
        }
        if ungroup {
            groups.ungroup(id, &|item| tabs.of(item));
        }
        refused
    });
    ws.save_nav();
    cx.notify();
    if let Some(name) = name {
        done.push(format!("named “{name}”"));
    }
    if items.len() > refused.len() {
        done.push(format!("{} page(s) moved in", items.len() - refused.len()));
    }
    match folded {
        Some(true) => done.push("folded".into()),
        Some(false) => done.push("opened".into()),
        None => {}
    }
    if ungroup {
        done.push("ungrouped".into());
    }
    let mut said = format!("Group {id}: {}.", done.join(", "));
    if !refused.is_empty() {
        said.push_str(&format!(
            " Not moved in (it may not go there): {}.",
            refused.join(", ")
        ));
    }
    Ok(said)
}

fn commands(
    _: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let words = args["words"].as_str().unwrap_or_default().to_lowercase();
    let mut offered: Vec<&artoo_shell_api::Action> = (artoo_shell_api::actions(cx).iter())
        .filter(|a| offered(a))
        .filter(|a| a.words.unwrap_or_default().to_lowercase().contains(&words))
        .collect();
    offered.sort_by_key(|a| a.order);
    let lines: Vec<String> = (offered.iter())
        .map(|a| {
            let asked = match THE_REVIEWERS.contains(&a.id) {
                true => " (asked)",
                false => "",
            };
            format!("{}{asked} — {}", a.id, a.words.unwrap_or_default())
        })
        .collect();
    Ok(if lines.is_empty() {
        "No command has those words.".to_owned()
    } else {
        lines.join("\n")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_named_and_takes_an_object() {
        for (name, _, input, _) in TOOLS {
            assert!(name.starts_with("artoo."), "{name}");
            let schema: Value = serde_json::from_str(input).expect(name);
            assert_eq!(schema["type"], "object", "{name}");
        }
    }
}
