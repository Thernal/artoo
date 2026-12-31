//! What an agent does in Artoo besides the review (#258): reads the pages open on its project and their groups, opens
//! or closes a page, makes or changes a group, runs a command ⌘K offers. Each is an `artoo.` tool of the app's own
//! (`artoo_plugin_sdk::tools`), listed and called as the plugins' are; the MCP server gives each the agent's project
//! (`project`), and the tool acts in the tab that has it open, in whichever window. The review's own — comments moved,
//! archived, resolved, files marked viewed, the Inbox — are in `agent_acts`. What speaks for the reviewer (sends,
//! approves, merges) runs only with `asked`, when they asked for it (the owner, 2026-12-29: an agent does what they can).

use super::Workspace;
use super::agent_acts;
use super::grouping::list_of;
use super::groups::{At, Group, Groups, List, Row, Target, Unit};
use super::shell::Shell;
use super::spaces::GROUPS;
use crate::address::Address;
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
  "branch": {"type": "string", "description": "A branch's name."},
  "address": {"type": "string", "description": "Any place, as a link: `artoo://<host>/<owner>/<repo>/-/<kind>?<its fields>#file=<path>&line=<n>`, `&old` for the removed side. A page's kind and fields are its route's, as artoo_pages lists it: `requests.request{\"number\":398}` is `requests.request?number=398`."}}}"#;
const CLOSE: &str = r#"{"type": "object", "properties": {
  "route": {"type": "string", "description": "The page, as artoo_pages lists it."},
  "routes": {"type": "array", "items": {"type": "string"}, "description": "Several pages at once."}}}"#;
const NEW_GROUP: &str = r#"{"type": "object", "required": ["name"], "properties": {
  "name": {"type": "string"},
  "pages": {"type": "array", "items": {"type": "string"}, "description": "Pages open already, by their route as artoo_pages lists them; none makes an empty group."},
  "inside": {"type": "integer", "description": "A group's id: the new one is a subgroup at its bottom."},
  "in": {"type": "string", "description": "The list it goes in, by its id as artoo_pages heads it (`requests`, `branches`, `groups`). By default the pages' own list when they are all of one, else `groups`."}}}"#;
const EDIT_GROUP: &str = r#"{"type": "object", "required": ["group"], "properties": {
  "group": {"type": "integer", "description": "The group's id, as artoo_pages lists it."},
  "name": {"type": "string", "description": "Its new name."},
  "add": {"type": "array", "items": {"type": "string"}, "description": "Open pages, by their route, moved into it at its bottom."},
  "remove": {"type": "array", "items": {"type": "string"}, "description": "Its pages, by their route, taken out of it: each back in its own list, still open."},
  "folded": {"type": "boolean", "description": "Folded to its head, or open."},
  "pin": {"type": "boolean", "description": "true: pinned to every project with its pages, under Pinned."},
  "ungroup": {"type": "boolean", "description": "The group taken away, what it holds standing where it stood."},
  "close_pages": {"type": "boolean", "description": "Its pages closed, and the group with them."}}}"#;
const MOVE: &str = r#"{"type": "object", "properties": {
  "pages": {"type": "array", "items": {"type": "string"}, "description": "Open pages, by their route, of any kind, in the order they are to stand."},
  "groups": {"type": "array", "items": {"type": "integer"}, "description": "Groups, by their id, each with all it holds; after the pages."},
  "into_group": {"type": "integer", "description": "To the bottom of this group."},
  "into": {"type": "string", "description": "`own`: each page out of its group, or unpinned, to the bottom of its own list; `groups`: a group to the bottom of Groups; `pinned`: pinned to every project."},
  "before": {"type": "string", "description": "Right before this row: a page's route or a group's id."},
  "after": {"type": "string", "description": "Right after this row: a page's route or a group's id."}}}"#;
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
        "Open a page in Artoo on this project, on screen in its tab: a page open already (`route`), a merge request (`request`), a commit (`commit`), a branch (`branch`), or any place by its `artoo://` link (`address`). To point the reviewer at a line or a comment, use show.",
        OPEN,
        Run::Tab(open_page),
    ),
    (
        "artoo.close_page",
        "Close a page open in Artoo on this project, or several; the reviewer can reopen them.",
        CLOSE,
        Run::Tab(close_page),
    ),
    (
        "artoo.new_group",
        "Make a group of pages in Artoo's menu on this project, with a name: of pages open already, of any kind, or empty for pages to come; or a subgroup of one. Answers its id.",
        NEW_GROUP,
        Run::Tab(new_group),
    ),
    (
        "artoo.edit_group",
        "Change a group of Artoo's menu on this project: rename it, move open pages into it or take some out, fold or open it, pin it to every project, ungroup it (its pages stay; an empty one is deleted), or close its pages. artoo_move orders rows and moves whole groups.",
        EDIT_GROUP,
        Run::Tab(edit_group),
    ),
    (
        "artoo.move",
        "Move rows of Artoo's menu on this project, as the reviewer drags them: pages and whole groups into a group, before or after another row (their order), back to their own lists, or into Pinned. Say one place.",
        MOVE,
        Run::Tab(move_rows),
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
    "branches.amend",
    "requests.approve",
    "requests.change-target",
    "requests.close",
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

/// Commands an agent never runs: they write the branch, the files or the computer the moment they are run, which is the
/// person's own press alone (the owner, 2026-12-25).
const NEVER: &[&str] = &[
    "branches.pull",
    "branches.undo-commit",
    "shell.install-command",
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
    action.words.is_some() && !NEVER.contains(&action.id)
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
    let pinned: Vec<&super::nav::Opened> = (ws.nav.open.iter())
        .filter(|o| ws.nav.pinned.contains(&o.item))
        .collect();
    if !pinned.is_empty() {
        out.push_str("Pinned (`pinned`), in every project\n");
        for open in pinned {
            let label = ws.item_row(open, cx).label;
            out.push_str(&format!("  {} — {label}\n", open.item.text()));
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
    if let Some(text) = args["address"].as_str() {
        let address = Address::parse(text).ok_or("that is no `artoo://` address")?;
        ws.open_address(address, cx);
        return match ws.error.take() {
            Some(why) => Err(why.to_string()),
            None => Ok("Opened.".to_owned()),
        };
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
        return Err("say which page: route, request, commit, branch or address".into());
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
    let mut items = open_pages(ws, args, "routes")?;
    if let Some(text) = args["route"].as_str() {
        items.push(open_page_of(ws, text)?);
    }
    if items.is_empty() {
        return Err("say which page: route, or routes".into());
    }
    for item in &items {
        ws.close_open(item, cx);
    }
    // One that asks the reviewer first (a terminal at work) is still open.
    let (left, closed): (Vec<_>, Vec<_>) =
        (items.iter()).partition(|item| ws.nav.opened(item).is_some());
    let mut said = Vec::new();
    if !closed.is_empty() {
        said.push(format!("Closed {}.", routes(closed)));
    }
    if !left.is_empty() {
        said.push(format!(
            "Left open, the reviewer is asked: {}.",
            routes(left)
        ));
    }
    Ok(said.join(" "))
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
    if let Some(parent) = args["inside"].as_u64() {
        return new_subgroup(ws, parent, name, &items, cx);
    }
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

/// A group named `name` at the bottom of group `parent`, `items` in it.
fn new_subgroup(
    ws: &mut Workspace,
    parent: u64,
    name: String,
    items: &[Route],
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let groups = ws.synced_groups();
    if groups.get(parent).is_none() {
        return Err(no_group(parent));
    }
    if !groups.takes_subgroup(parent) {
        return Err(format!("group {parent} is as deep as groups go"));
    }
    let made = ws.regroup(cx, |groups, tabs| {
        let id = groups.subgroup(parent)?;
        if let Some(group) = groups.get_mut(id) {
            group.name = name.clone();
        }
        for item in items {
            place(
                groups,
                &|i| tabs.of(i),
                &Unit::Page(item.clone()),
                Target::List(List::Group(id)),
            );
        }
        Some(id)
    });
    ws.save_nav();
    cx.notify();
    let id = made.ok_or_else(|| no_group(parent))?;
    Ok(format!("Made group {id} “{name}” in group {parent}."))
}

fn no_group(id: u64) -> String {
    format!("no group {id}: artoo_pages lists them")
}

fn routes<'a>(items: impl IntoIterator<Item = &'a Route>) -> String {
    let words: Vec<String> = items.into_iter().map(Route::text).collect();
    words.join(", ")
}

/// `unit` put at `to`; whether it stands there now, one that did before too.
fn place(groups: &mut Groups, tab_of: &dyn Fn(&Route) -> String, unit: &Unit, to: Target) -> bool {
    match groups.plan(unit, to.clone(), tab_of) {
        Some(plan) => {
            groups.apply(unit, &plan);
            true
        }
        None => {
            matches!(to, Target::List(list) if groups.find(unit).is_some_and(|(l, _)| l == list))
        }
    }
}

/// `units` put at `to` in their order; those that may not go there stay, named.
fn put_all(
    groups: &mut Groups,
    tab_of: &dyn Fn(&Route) -> String,
    units: &[Unit],
    to: &Place,
) -> Vec<String> {
    let mut refused = Vec::new();
    // Put after a row, each goes after the one before it: they stand in the order asked.
    let mut last: Option<Unit> = None;
    for unit in units {
        let target = match (to, &last, unit) {
            (Place::Own, _, Unit::Page(item)) => Target::List(List::Tab(tab_of(item))),
            (Place::Own | Place::Pinned, ..) => Target::List(List::Groups),
            (Place::At(Target::Row(_, At::After)), Some(before), _) => {
                Target::Row(before.clone(), At::After)
            }
            (Place::At(target), ..) => target.clone(),
        };
        match place(groups, tab_of, unit, target) {
            true => last = Some(unit.clone()),
            false => refused.push(unit_text(unit)),
        }
    }
    refused
}

fn unit_text(unit: &Unit) -> String {
    match unit {
        Unit::Page(item) => item.text(),
        Unit::Group(id) => format!("group {id}"),
    }
}

/// The row `text` names: a group by its id, a page by its route.
fn row_named(ws: &Workspace, groups: &Groups, text: &str) -> Result<Unit, String> {
    match text.trim().trim_start_matches("group ").parse::<u64>() {
        Ok(id) => match groups.get(id) {
            Some(_) => Ok(Unit::Group(id)),
            None => Err(no_group(id)),
        },
        Err(_) => open_page_of(ws, text).map(Unit::Page),
    }
}

/// Where `move_rows` puts the rows.
enum Place {
    /// Each page to its own list, unpinned when it was pinned.
    Own,
    Pinned,
    At(Target),
}

fn move_rows(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let groups = ws.synced_groups();
    let mut units: Vec<Unit> = (open_pages(ws, args, "pages")?.into_iter())
        .map(Unit::Page)
        .collect();
    for id in args["groups"].as_array().into_iter().flatten() {
        let id = id.as_u64().ok_or("a group is named by its id")?;
        if groups.get(id).is_none() {
            return Err(no_group(id));
        }
        units.push(Unit::Group(id));
    }
    if units.is_empty() {
        return Err("say what to move: pages, groups".into());
    }
    let mut places = Vec::new();
    if let Some(id) = args["into_group"].as_u64() {
        if groups.get(id).is_none() {
            return Err(no_group(id));
        }
        places.push(Place::At(Target::List(List::Group(id))));
    }
    match args["into"].as_str() {
        Some("own") => places.push(Place::Own),
        Some("pinned") => places.push(Place::Pinned),
        Some(name) => places.push(Place::At(Target::List(named_list(ws, name, cx)?))),
        None => {}
    }
    for (key, at) in [("before", At::Before), ("after", At::After)] {
        if let Some(text) = args[key].as_str() {
            let row = row_named(ws, &groups, text)?;
            places.push(Place::At(Target::Row(row, at)));
        }
    }
    let Ok([to]) = <[Place; 1]>::try_from(places) else {
        return Err("say one place: into_group, into, before or after".into());
    };
    let mut refused = Vec::new();
    if matches!(to, Place::Pinned) {
        for unit in &units {
            match unit {
                Unit::Page(item) => ws.pin_page(item, cx),
                Unit::Group(id) => ws.pin_group(*id, cx),
            }
        }
    } else {
        if let (Place::Own, Some(root)) = (&to, ws.root.clone()) {
            for unit in &units {
                if let Unit::Page(item) = unit
                    && ws.nav.pinned.contains(item)
                {
                    ws.unpin(&super::pinned::key(&root, item), cx);
                }
            }
        }
        refused = ws.regroup(cx, |groups, tabs| {
            put_all(groups, &|item| tabs.of(item), &units, &to)
        });
        ws.save_nav();
        cx.notify();
    }
    if refused.len() == units.len() {
        return Err(format!("it may not go there: {}", refused.join(", ")));
    }
    let mut said = format!("Moved {} row(s).", units.len() - refused.len());
    if !refused.is_empty() {
        said.push_str(&format!(
            " Not moved (it may not go there): {}.",
            refused.join(", ")
        ));
    }
    Ok(said)
}

fn edit_group(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<String, String> {
    let id = args["group"].as_u64().ok_or("say which group: its id")?;
    if ws.synced_groups().get(id).is_none() {
        return Err(no_group(id));
    }
    let items = open_pages(ws, args, "add")?;
    let out = open_pages(ws, args, "remove")?;
    let held = ws.synced_groups().pages(id);
    if let Some(other) = out.iter().find(|item| !held.contains(item)) {
        return Err(format!("{} is not in group {id}", other.text()));
    }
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
            if !place(
                groups,
                &|i| tabs.of(i),
                &unit,
                Target::List(List::Group(id)),
            ) {
                refused.push(item.text());
            }
        }
        for item in &out {
            let own = Target::List(List::Tab(tabs.of(item)));
            place(groups, &|i| tabs.of(i), &Unit::Page(item.clone()), own);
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
    if !out.is_empty() {
        done.push(format!("{} page(s) taken out", out.len()));
    }
    match folded {
        Some(true) => done.push("folded".into()),
        Some(false) => done.push("opened".into()),
        None => {}
    }
    if ungroup {
        done.push("ungrouped".into());
    } else if args["pin"].as_bool() == Some(true) {
        ws.pin_group(id, cx);
        done.push("pinned to every project".into());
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

    #[test]
    fn rows_are_moved_in_the_order_asked_and_one_that_may_not_go_is_named() {
        let page = |n: u32| Route {
            kind: "requests.request".into(),
            args: format!("{{\"number\":{n}}}"),
        };
        let tab_of = |_: &Route| "requests".to_owned();
        let own = List::Tab("requests".into());
        let mut groups = Groups::default();
        let open: Vec<_> = (1..=4).map(|n| (page(n), "requests".to_owned())).collect();
        groups.sync(&open);
        let id = groups.start(&List::Groups, &[page(1)]);
        // After a row, two side by side as asked; in a group already, still there.
        let units = [Unit::Page(page(4)), Unit::Page(page(3))];
        let after = Place::At(Target::Row(Unit::Page(page(1)), At::After));
        assert!(put_all(&mut groups, &tab_of, &units, &after).is_empty());
        assert_eq!(groups.pages(id), [page(1), page(4), page(3)]);
        let into = Place::At(Target::List(List::Group(id)));
        assert!(put_all(&mut groups, &tab_of, &units[1..], &into).is_empty());
        // Back to their own list; a group is of Groups alone.
        assert!(put_all(&mut groups, &tab_of, &units, &Place::Own).is_empty());
        assert_eq!(groups.pages(id), [page(1)]);
        let to_own = Place::At(Target::List(own));
        let refused = put_all(&mut groups, &tab_of, &[Unit::Group(id)], &to_own);
        assert_eq!(refused, [format!("group {id}")]);
    }
}
