//! `Artoo mcp`: the MCP server an agent runs in its chat (stdio, one JSON-RPC message per line).
//! It reads the review comments Artoo sent for the repository the agent works in and records
//! the agent's answers (`crate::agents`); it never writes the comments or the repository. It also
//! reads a merge request and keeps the agent's pending comments on it (`requests`, #150), and opens
//! what the agent changed for the reviewer (`changes`, #149).

mod changes;
mod requests;
mod show;

use crate::agents::{self, Answer, Bus, Kind};
use artoo_hosts_api::Hosts;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PROTOCOL: &str = "2025-06-18";

/// What the agent is told when the server connects.
fn instructions(exe: &str, by_hook: bool, antigravity: bool) -> String {
    // Who starts the chat's watcher, and what the agent does once it brought something: Claude Code's hook, where
    // Connect added it (`crate::hook`); else the agent, never with the Monitor tool, whose half an hour ends in a
    // message in the chat and a new start, all day long.
    let (start, again) = if by_hook {
        (
            format!(
                "So that they reach this chat, Artoo's hook in this Claude Code profile keeps a watcher running in the \
background and wakes you when they arrive: never start `agent-watch` yourself, with any tool. Only when the reviewer \
asks you to listen again, after telling this chat to stop, run `\"{exe}\" agent-watch` once with Bash and \
run_in_background. When it wakes you"
            ),
            "",
        )
    } else if antigravity {
        // Its hook asks for the watcher where none runs (`crate::antigravity`).
        (
            format!(
                "So that they reach this chat, a watcher runs in the background: Artoo's hook tells you when to start it \
(`\"{exe}\" agent-watch`, {}). When it prints",
                crate::antigravity::RUN
            ),
            "",
        )
    } else {
        (
            format!(
                "So that they reach this chat, start the watcher once, in the background, as soon as you work in a git \
repository: run `\"{exe}\" agent-watch` with Bash and run_in_background, never with the Monitor tool, which ends it \
after half an hour. Do not wait for it. When it prints"
            ),
            " — then start the watcher again the same way",
        )
    };
    format!(
        "Show the reviewer your work in Artoo without being asked, with open_changes, at these moments: after you \
commit; after you make or rewrite a branch (squash, rebase, cherry-pick, reword); after you address review comments; \
and before you ask the reviewer to look or to approve. A local branch not pushed yet counts. Open your branch against \
its base, or the working tree when nothing is committed, with a general comment on the whole and a comment on each file \
whose change the diff alone does not explain: why this way, what you left alone, what to look at closely.

Artoo is the reviewer's diff app. The reviewer writes comments on lines there and sends them to a chat. \
{start} (review comments or messages arrived), call list_comments — it gives the reviewer's messages first, then the comments — change the code for each comment, \
call address_comment with its id and one line on what you did — or reply_comment to ask the reviewer{again}. \
Read each comment for what it wants: a question gets an answer (reply_comment); a clear change gets made \
(then address_comment); a change that is large or unclear is asked about first, with a form (reply_comment with \
`form`: a plan to approve, a confirm, versions of code …); after explaining, you may offer the fix as a confirm. \
Never claim a comment is resolved, nor resolve one unasked: the reviewer confirms each one in Artoo. What you want the reviewer to know that is no \
answer to a comment — what you are starting, what you finished (a status) — you say with say; the reviewer reads the whole conversation in Artoo. \
A file you made for the reviewer to look at — a rendered preview, a screenshot, a report — you name by its whole path, \
or its path in the repository: while it is there, it is a link that shows it in Artoo. \
When Artoo itself fails (one of these tools, or the app), you may draft a report of it with report_problem; it only \
opens in the app for the reviewer to check and send. \
To review a merge request, read it with get_request — its diff as GitLab or GitHub compares it, its discussions \
and the pending comments already there — and leave each remark with add_pending_comment on a line the diff shows. When you have looked at several, \
gather them with gather_requests, each with a line on what you did there, so the reviewer finds them together. \
Your comments can also be left alone, on changes already opened, with comment_changes; the reviewer's replies to them \
come back as review comments. When a branch is ready for a merge request, you may draft its title and description with \
draft_request; the reviewer checks it and creates it in Artoo. When the reviewer wants to make the commits, draft \
one with draft_commit instead of committing: its message and files open in the working tree's commit field. To change the title or description of one that is \
already open, propose it with edit_request; the reviewer saves it or not. When you tell the reviewer where something is — a \
file and a line, a commit, a comment on a merge request — point at it with show, so they can go there. \
When the reviewer asks you to arrange Artoo itself — open or close pages, make or change groups of them, run one of \
its commands —, the artoo_ tools do it while Artoo runs: artoo_pages first, to see what is open. \
They do what the reviewer can too, when the reviewer asks for it: comments for agents moved to another chat, resolved, \
archived or deleted (artoo_comments, artoo_edit_comments), files marked viewed, a discussion answered or resolved, the \
Inbox's rows done. \
Pending comments are seen by the reviewer alone; the reviewer edits, deletes or keeps them and submits the review: \
never submit, approve, merge or publish anything the reviewer did not ask for in the chat. \
Artoo shows the reviewer what you did only while it runs. When your work needs the reviewer to look and a tool \
says Artoo is not running, call open_artoo: it starts Artoo on this repository (or opens it in a tab) and \
answers once it is there. Do not start it for anything else."
    )
}

fn tools() -> Value {
    // The agent's comments on lines of the changes, for comment_changes and open_changes.
    let comments = json!({
        "type": "array",
        "description": "Your comments on lines of the changes: a file they change and a line of its new side (the working tree's, or the head's)",
        "items": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "The file, from the repository's root"},
                "line": {"type": "integer", "description": "The line's number in the file as the changes leave it"},
                "text": {"type": "string", "description": "The comment, in markdown: why, what was left alone, what to check"}
            },
            "required": ["path", "line", "text"]
        }
    });
    let general = json!({"type": "string", "description": "A general comment on the changes as a whole: what they do, in a few sentences"});
    json!([
        {
            "name": "list_comments",
            "description": "The review comments the reviewer sent from Artoo for this repository that are not done yet: file, line in the working tree, the commented code, what to change.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "address_comment",
            "description": "Say a review comment is done, with one line on what you changed. The reviewer then checks and resolves it in Artoo.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "integer", "description": "The comment's id from list_comments"},
                    "note": {"type": "string", "description": "What you changed, in one line"}
                },
                "required": ["id", "note"]
            }
        },
        {
            "name": "reply_comment",
            "description": "Answer a review comment without saying it is done: a question for the reviewer, or why you did not change it. To ask, give a form: the reviewer answers in Artoo with a click, and the answer comes with the comment the next time it is sent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "integer"},
                    "text": {"type": "string", "description": "The question or the reason, in a sentence or two"},
                    "form": {
                        "type": "object",
                        "description": "Optional. How the reviewer answers: one (pick one), many (pick any), confirm (yes / no; options give the two labels), plan (steps to approve, each on or off), code (versions of code to pick from, each with `code` lines), files (files to touch), text (a name, with suggestions), order (put the items in order), scale (how far: this function … everywhere), line (which line). The reviewer can always say \"your call\" or add a note.",
                        "properties": {
                            "kind": {"type": "string", "enum": ["one", "many", "confirm", "plan", "code", "files", "text", "order", "scale", "line"]},
                            "options": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "label": {"type": "string"},
                                        "detail": {"type": "string"},
                                        "code": {"type": "array", "items": {"type": "string"}},
                                        "on": {"type": "boolean", "description": "Checked to begin with (plan, files)"}
                                    },
                                    "required": ["label"]
                                }
                            }
                        },
                        "required": ["kind"]
                    }
                },
                "required": ["id", "text"]
            }
        },
        {
            "name": "say",
            "description": "Tell the reviewer something in the conversation with them, apart from any comment: a remark, what you are about to do, or a status line (`status`: true, e.g. `Done · 3 files changed`). Not for answering a comment: that is address_comment or reply_comment.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {"type": "string", "description": "What to say, in a sentence or two"},
                    "status": {"type": "boolean", "description": "A short status line instead of words"}
                },
                "required": ["text"]
            }
        },
        {
            "name": "get_request",
            "description": "Read a merge request of this repository as Artoo shows it: title, description, source and target, the diff GitLab or GitHub compares (each line with its old and new number), the discussions, and the pending comments already there. A long diff lists the files it leaves out: ask for them with paths.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "iid": {"type": "integer", "description": "The request's number (!123, #123)"},
                    "paths": {"type": "array", "items": {"type": "string"}, "description": "Optional: only these files' diff"}
                },
                "required": ["iid"]
            }
        },
        {
            "name": "add_pending_comment",
            "description": "Leave a pending comment on a line of a merge request's diff, as the reviewer's own pending comments are written. Only the reviewer sees it until they submit the review; they can edit or delete it. A line not in the diff is refused with the lines that are. Answers the comment's id and place.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "iid": {"type": "integer"},
                    "path": {"type": "string", "description": "The file, as get_request names it"},
                    "line": {"type": "integer", "description": "The line's new number; for a removed line its old number, with old: true"},
                    "old": {"type": "boolean", "description": "line is an old number: a removed line"},
                    "start_line": {"type": "integer", "description": "Optional: a range from this line down to line, on the same side"},
                    "body": {"type": "string", "description": "The comment, in markdown"}
                },
                "required": ["iid", "path", "line", "body"]
            }
        },
        {
            "name": "gather_requests",
            "description": "Put the merge requests you worked on under Merge requests in Artoo's menu, in this order, each with a line on what you did there, for the reviewer to read one by one. Answers which are there and which numbers are not merge requests of this project. One gathered again with the same line is not put back for the reviewer: send only what is new or changed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "requests": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "iid": {"type": "integer", "description": "The request's number"},
                                "note": {"type": "string", "description": "What you did there: \"5 pending comments\", \"looked, nothing to say\""}
                            },
                            "required": ["iid"]
                        }
                    }
                },
                "required": ["requests"]
            }
        },
        {
            "name": "open_changes",
            "description": "Open what you changed for the reviewer, as a row under Branches in Artoo: two refs or commits compared (head against base, since their merge base unless direct), or the working tree. Call it without being asked: after a commit; after a branch is made or rewritten (squash, rebase, cherry-pick, reword); after review comments are addressed; before asking the reviewer to look or to approve — a local branch not pushed yet included. Give a general comment on the whole and a comment on each file whose change the diff alone does not explain; they are left as comment_changes leaves them. Nothing on the reviewer's screen moves. Answers what it opened, or why it could not.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "base": {"type": "string", "description": "What the changes are compared against; the project's main line when left out"},
                    "head": {"type": "string", "description": "The changes; the branch checked out here when left out"},
                    "direct": {"type": "boolean", "description": "Compare the two as they are, not since their merge base"},
                    "working_tree": {"type": "boolean", "description": "The uncommitted changes instead of two refs"},
                    "unstaged": {"type": "boolean", "description": "With working_tree: only what is not staged"},
                    "general": general,
                    "comments": comments
                }
            }
        },
        {
            "name": "comment_changes",
            "description": "Explain your changes to the reviewer with comments on their lines — why this way, what you left alone, what to look at closely — and a general comment on the whole. They are comments as the reviewer's are, begun by you: on their lines in the diff and in the Agents window in Artoo; the reviewer replies there, and a reply comes back to you as a review comment. Kept on the reviewer's Mac, never sent to GitLab or GitHub. Name the changes as open_changes does: the working tree, or a head (your branch) against its base.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "base": {"type": "string", "description": "What the changes are compared against; the project's main line when left out"},
                    "head": {"type": "string", "description": "The changes; the branch checked out here when left out"},
                    "direct": {"type": "boolean", "description": "Compare the two as they are, not since their merge base"},
                    "working_tree": {"type": "boolean", "description": "The uncommitted changes instead of two refs"},
                    "unstaged": {"type": "boolean", "description": "With working_tree: only what is not staged"},
                    "general": general,
                    "comments": comments
                }
            }
        },
        {
            "name": "draft_request",
            "description": "Draft a merge request (a pull request on GitHub) for a branch: a title and a description written from what you did and why, with reviewers and labels if you know them. Artoo keeps it with that branch, marked under Branches, and its New merge request card opens filled in when the reviewer opens the branch, to check, edit and create. Nothing is created or sent, and nothing is pushed: a branch, or commits, not on origin yet have to be pushed before the request has them.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": {"type": "string", "description": "The branch to merge; the one checked out here when left out"},
                    "target": {"type": "string", "description": "The branch it merges into; the project's main line when left out"},
                    "title": {"type": "string", "description": "The request's title"},
                    "description": {"type": "string", "description": "The request's description, in markdown: what changed, why, how to check it"},
                    "reviewers": {"type": "array", "items": {"type": "string"}, "description": "Optional: reviewers' usernames"},
                    "labels": {"type": "array", "items": {"type": "string"}, "description": "Optional: labels' names"}
                },
                "required": ["title", "description"]
            }
        },
        {
            "name": "draft_commit",
            "description": "Draft a commit of the working tree for the reviewer: its message, written from what you did and why, and the files it is of. Artoo opens the working tree with the message in its commit field and your files named over it; the reviewer checks it, stages the files (one press) and commits. Use it instead of committing yourself when the reviewer wants to make the commits. Nothing is staged or committed by this tool.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "message": {"type": "string", "description": "The commit message: a subject line, then a blank line and a body if it needs one"},
                    "files": {"type": "array", "items": {"type": "string"}, "description": "Optional: the changed files this commit is of, from the repository's root; left out, it commits what the reviewer stages"}
                },
                "required": ["message"]
            }
        },
        {
            "name": "edit_request",
            "description": "Propose a new title, a new description or both for a merge request (a pull request on GitHub) that is already open. Artoo shows the proposal over the request's description, marked against what is there, for the reviewer to compare, discard or save. Nothing is saved or sent by this tool.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "request": {"type": "integer", "description": "The request's number (!123, #123)"},
                    "title": {"type": "string", "description": "The proposed title; left out, the title stays"},
                    "description": {"type": "string", "description": "The whole proposed description, in markdown; left out, it stays"}
                },
                "required": ["request"]
            }
        },
        {
            "name": "show",
            "description": "Point the reviewer at one place in Artoo when you say where something is (\"the bug is in nav.rs:785\", \"look at commit a1b2c3d\"): a file and a line (in the diff on screen when that file is in it, else in Code), a commit, or a merge request at one of its comments or pending comments. Nothing on the reviewer's screen moves; a note offers to show it. Changes you made go with open_changes instead. Answers what it pointed at, or why it could not.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "A file of this repository, from its root"},
                    "line": {"type": "integer", "description": "With path: the line, from 1"},
                    "commit": {"type": "string", "description": "A commit's id, or a branch or tag for its commit"},
                    "request": {"type": "integer", "description": "A merge request's number (!123, #123)"},
                    "comment": {"type": "integer", "description": "With request: a comment's id, of a discussion or a pending comment, as get_request lists them"}
                }
            }
        },
        {
            "name": "open_artoo",
            "description": "Start Artoo on this repository, or open the repository in a tab when Artoo runs without it. Answers once it is there. Only when your work needs the reviewer to look and Artoo is not showing it.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "report_problem",
            "description": "Draft a report of a problem in Artoo itself (an error from the app or from these tools, something it did wrong) for its developers. Nothing is sent: the report opens in Artoo with your text, and the reviewer checks it and sends it, or not. Only Artoo's own problems, never the reviewer's code.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": {"type": "string", "description": "The problem in a few words"},
                    "description": {"type": "string", "description": "What happened, what was done just before, the error's text"}
                },
                "required": ["title", "description"]
            }
        }
    ])
}

/// The folder the agent works in and its project, named as the app names them
/// (`git::Repo::root`, `main_root`): a worktree's notes are its main working tree's, its lines its
/// own (#77).
fn repo() -> Result<(PathBuf, PathBuf), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    crate::git::Repo::open(&cwd)
        .map(|r| (r.root(), r.main_root()))
        .map_err(|_| format!("{} is not in a git repository", cwd.display()))
}

/// The app's tools, then those the plugins of the windows running give (#213): listed while their window is there,
/// gone with it; one whose name is the app's own, or another window's already, is left out.
fn all_tools(bus: &Bus) -> Value {
    let mut list = tools();
    let Some(own) = list.as_array_mut() else {
        return list;
    };
    let mut names: Vec<String> = (own.iter())
        .filter_map(|t| t["name"].as_str().map(str::to_owned))
        .collect();
    for (_, tool) in plugin_tools(bus) {
        if names.contains(&tool.name) {
            continue;
        }
        let input = serde_json::from_str::<Value>(&tool.input)
            .unwrap_or_else(|_| json!({"type": "object"}));
        // The app's own (`artoo_pages`, #258) say no plugin.
        let description = match tool.plugin.as_str() {
            APP => tool.description,
            plugin => format!("{} (from Artoo's plugin {plugin})", tool.description),
        };
        own.push(json!({
            "name": tool.name,
            "description": description,
            "inputSchema": input,
        }));
        names.push(tool.name);
    }
    list
}

/// The plugins' tools of the windows running, with the process each is in.
fn plugin_tools(bus: &Bus) -> Vec<(u32, crate::agents::PluginTool)> {
    (bus.running().into_iter())
        .flat_map(|p| p.tools.into_iter().map(move |t| (p.pid, t)))
        .collect()
}

/// Who the app's own tools in the windows' list are of (`artoo_plugin_api::tools`): they act on the agent's project.
const APP: &str = "artoo";

/// A plugin's tool `name` called on `args`, in the process whose window has it; None when none has it. One of the
/// app's own is given the agent's project too (`project`), the tab it acts in (#258).
fn call_plugin(bus: &Bus, name: &str, args: &Value) -> Option<Result<String, String>> {
    let (pid, tool) = plugin_tools(bus)
        .into_iter()
        .find(|(_, t)| t.name == name)?;
    let mut args = if args.is_object() {
        args.clone()
    } else {
        json!({})
    };
    if tool.plugin == APP {
        match repo() {
            Ok((here, root)) => {
                args["project"] = json!(root);
                args["here"] = json!(here);
            }
            Err(why) => return Some(Err(why)),
        }
    }
    Some(bus.call_tool(pid, name, &args.to_string(), Duration::from_secs(60)))
}

fn call(
    hosts: &dyn Hosts,
    bus: &Bus,
    exe: &str,
    name: &str,
    args: &Value,
) -> Result<String, String> {
    match name {
        "report_problem" => return draft_report(bus, args),
        "open_artoo" => return open_app(bus, exe, Duration::from_secs(30)),
        _ => {}
    }
    let own = tools()
        .as_array()
        .is_some_and(|t| t.iter().any(|t| t["name"] == name));
    if !own && let Some(answer) = call_plugin(bus, name, args) {
        return answer;
    }
    let (here, root) = repo()?;
    match name {
        "get_request" => return requests::get_request(hosts, bus, &here, &root, args),
        "add_pending_comment" => {
            return requests::add_pending_comment(hosts, bus, &here, &root, args);
        }
        "gather_requests" => return requests::gather_requests(hosts, bus, &here, &root, args),
        "open_changes" => return changes::open_changes(bus, &here, &root, args),
        "comment_changes" => return changes::comment_changes(bus, &here, &root, args),
        "draft_request" => return requests::draft_request(hosts, bus, &here, &root, args),
        "draft_commit" => return changes::draft_commit(bus, &here, &root, args),
        "edit_request" => return requests::edit_request(hosts, bus, &here, &root, args),
        "show" => return show::show(hosts, bus, &here, &root, args),
        "say" => return say(bus, &root, args),
        _ => {}
    }
    let comments = bus.comments(&root);
    // A chat's own notes, and those sent to no chat in particular (#77).
    let mine = my_sessions(bus, &root);
    let open: Vec<_> = comments
        .iter()
        .filter(|c| c.state == crate::review::State::Sent)
        .filter(|c| {
            let to = c.sent.as_ref().map_or("", |s| s.session.as_str());
            mine.is_empty() || to.is_empty() || mine.iter().any(|s| s == to)
        })
        .collect();
    if name == "list_comments" {
        // The reviewer's messages to this chat that it has not read, with the comments: their words come first.
        // To any session of this chat's process (artoo-reports #33).
        let messages = bus.messages(&root);
        let unread: Vec<&agents::Message> = messages
            .iter()
            .filter(|m| !m.read && (m.session.is_empty() || mine.contains(&m.session)))
            .collect();
        for m in &unread {
            let _ = bus.answer(
                &root,
                &Answer {
                    uid: agents::uid(),
                    id: m.id,
                    batch: String::new(),
                    kind: Kind::MessageRead,
                    body: String::new(),
                    form: None,
                    at: agents::now(),
                },
            );
        }
        let brief = agents::brief(&here, &open);
        if unread.is_empty() {
            return Ok(brief);
        }
        let mut out = String::from("Messages from the reviewer, in the order sent:\n");
        for m in &unread {
            out.push_str(&format!(
                "\n{}\n",
                artoo_agents_api::comment::quote(&m.text)
            ));
        }
        return Ok(format!("{out}\n{brief}"));
    }
    let id = args["id"].as_u64().ok_or("id is missing")?;
    let comment = open
        .iter()
        .find(|c| c.id == id)
        .ok_or(format!("comment {id} is not waiting for an agent"))?;
    let (kind, body) = match name {
        "address_comment" => (Kind::Addressed, args["note"].as_str().unwrap_or_default()),
        "reply_comment" => (Kind::Reply, args["text"].as_str().unwrap_or_default()),
        other => return Err(format!("no tool {other}")),
    };
    let answer = Answer {
        uid: agents::uid(),
        id,
        batch: comment
            .sent
            .as_ref()
            .map(|s| s.batch.clone())
            .unwrap_or_default(),
        kind,
        body: body.to_owned(),
        // A reply may ask with a form; one that does not parse is sent as the text alone.
        form: (kind == Kind::Reply)
            .then(|| serde_json::from_value(args["form"].clone()).ok())
            .flatten(),
        at: agents::now(),
    };
    bus.answer(&root, &answer).map_err(|e| e.to_string())?;
    Ok(match kind {
        Kind::Addressed => format!("Comment {id} marked done; the reviewer will check it."),
        _ => format!("Reply to comment {id} sent to the reviewer."),
    })
}

/// This chat's sessions, asked at each call (artoo-reports #33): the MCP server keeps the environment of the agent's
/// first session, and after Claude Code's /clear the same process goes on under a new one, which its watcher
/// registers with the process's pid. The environment's session first, then those of the other chats of its process.
fn my_sessions(bus: &Bus, root: &Path) -> Vec<String> {
    let Some((_, me)) = agents::whoami() else {
        return Vec::new();
    };
    let later = later_of_process(&bus.chats(root), me.pid, &me.session);
    std::iter::once(me.session).chain(later).collect()
}

/// The session this chat speaks under now: the latest its process registered after the first, else the first.
fn my_session(bus: &Bus, root: &Path) -> Option<String> {
    let sessions = my_sessions(bus, root);
    sessions.get(1).or(sessions.first()).cloned()
}

/// `what` left for the app on `project`, with the chat it is from.
fn leave(bus: &Bus, project: &Path, what: agents::What) -> Result<(), String> {
    let event = agents::event(project.to_path_buf(), what);
    if let Some(session) = my_session(bus, project) {
        // Not written, its comments go where the reviewer says.
        let _ = bus.opened_by(&event.uid, &session);
    }
    bus.event(&event).map_err(|e| e.to_string())
}

/// The sessions of `chats` (newest first) that process `pid` registered besides its first, `first`.
fn later_of_process(chats: &[artoo_agents_api::bus::Chat], pid: u32, first: &str) -> Vec<String> {
    (chats.iter())
        .filter(|c| pid != 0 && c.pid == pid && c.session != first)
        .map(|c| c.session.clone())
        .collect()
}

/// `say` (#220): what the agent tells the reviewer of its own accord, kept in Artoo's own record of the
/// conversation (not Claude Code's transcript, so Codex has it too).
fn say(bus: &Bus, root: &Path, args: &Value) -> Result<String, String> {
    let text = args["text"].as_str().unwrap_or_default().trim();
    if text.is_empty() {
        return Err("text is missing".to_owned());
    }
    let session = my_session(bus, root).unwrap_or_default();
    bus.say(
        root,
        &agents::Said {
            uid: agents::uid(),
            session,
            text: text.to_owned(),
            at: agents::now(),
            status: args["status"].as_bool().unwrap_or(false),
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(format!(
        "The reviewer sees it in the conversation.{}",
        unseen(bus)
    ))
}

/// A report of Artoo's own problem, drafted for the reviewer to check in the app (#118).
fn draft_report(bus: &Bus, args: &Value) -> Result<String, String> {
    let text = |key: &str| args[key].as_str().unwrap_or_default().trim().to_owned();
    let (title, description) = (text("title"), text("description"));
    if title.is_empty() {
        return Err("title is missing".to_owned());
    }
    let agent = agents::agent_name();
    let folder = std::env::current_dir()
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()));
    let by = match folder {
        Some(folder) => format!("{agent} · {folder}"),
        None => agent,
    };
    let draft = agents::ReportDraft {
        title,
        description,
        by,
        at: agents::now(),
    };
    let before = bus.waiting_reports();
    bus.draft_report(&draft).map_err(|e| e.to_string())?;
    let queued = if before > 0 {
        format!(
            " {before} earlier draft{} still wait for the reviewer; this one queues behind {}: do not draft more until they are checked.",
            if before == 1 { "" } else { "s" },
            if before == 1 { "it" } else { "them" },
        )
    } else {
        String::new()
    };
    Ok(format!(
        "The report opens in Artoo for the reviewer to check; nothing was sent.{queued}"
    ))
}

/// What a tool adds when the reviewer cannot see its work yet: Artoo is not running (#153).
fn unseen(bus: &Bus) -> &'static str {
    if bus.running().is_empty() {
        "\n\nArtoo is not running, so the reviewer does not see this yet; it waits there. If they should \
         look now, call open_artoo."
    } else {
        ""
    }
}

/// `open_artoo` (#153): Artoo on this project — opened in a tab when the app runs without
/// it, started on it when the app does not run — answered once one of its windows says it is there.
fn open_app(bus: &Bus, exe: &str, wait: Duration) -> Result<String, String> {
    let (_, project) = repo()?;
    let name = crate::labels::project_name(&project);
    let shows = |bus: &Bus| bus.running().iter().any(|p| p.projects.contains(&project));
    if shows(bus) {
        return Ok(format!("Artoo has {name} open."));
    }
    let started = bus.running().is_empty();
    if started {
        crate::platform::launch(Path::new(exe), &project)
            .map_err(|e| format!("Artoo could not be started: {e}"))?;
    } else {
        bus.event(&agents::event(project.clone(), agents::What::Open))
            .map_err(|e| e.to_string())?;
    }
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if shows(bus) {
            return Ok(if started {
                format!("Artoo started on {name}. Call the tool you wanted again.")
            } else {
                format!("Artoo opened {name} in a tab. Call the tool you wanted again.")
            });
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(format!(
        "Artoo did not show {name} within {} s; the reviewer may have to open it.",
        wait.as_secs()
    ))
}

/// The answer to one request, or `None` for a notification.
fn handle(hosts: &dyn Hosts, bus: &Bus, exe: &str, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": {"tools": {"listChanged": true}},
            "serverInfo": {"name": "artoo", "version": env!("CARGO_PKG_VERSION")},
            "instructions": instructions(
                exe,
                agents::watched_by_hook(),
                crate::antigravity::running().is_some(),
            ),
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": all_tools(bus)}),
        "tools/call" => {
            let params = &message["params"];
            let name = params["name"].as_str().unwrap_or_default();
            match call(hosts, bus, exe, name, &params["arguments"]) {
                Ok(text) => json!({"content": [{"type": "text", "text": text}]}),
                Err(text) => json!({"content": [{"type": "text", "text": text}], "isError": true}),
            }
        }
        method => {
            return Some(json!({
                "jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": format!("no method {method}")}
            }));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Every 2 s, whether the plugins' tools changed — a plugin turned off or on, a window gone —: said to the agent,
/// which lists them again (`notifications/tools/list_changed`, #213).
fn watch_tools(bus: Bus) {
    std::thread::spawn(move || {
        let names = |bus: &Bus| {
            let mut names: Vec<String> = (plugin_tools(bus).into_iter())
                .map(|(_, t)| t.name)
                .collect();
            names.sort();
            names
        };
        let mut said = names(&bus);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = names(&bus);
            if now == said {
                continue;
            }
            said = now;
            let note = json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"});
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{note}").and_then(|_| out.flush()).is_err() {
                return;
            }
        }
    });
}

/// The server on stdin and stdout, reading requests through `hosts`.
pub fn run(hosts: Arc<dyn Hosts>) {
    let Some(bus) = Bus::new() else {
        eprintln!("artoo mcp: no home folder");
        return;
    };
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "artoo".into());
    let stdin = std::io::stdin();
    let mut watching = false;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        // Said only once the client is ready for what the server says unasked.
        if !watching && message["method"] == "notifications/initialized" {
            watching = true;
            watch_tools(bus.clone());
        }
        if let Some(reply) = handle(&*hosts, &bus, &exe, &message) {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{reply}");
            let _ = out.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_starts_the_watcher_only_where_no_hook_does_and_never_with_monitor() {
        let by_hand = super::instructions("/x/Artoo", false, false);
        assert!(by_hand.contains(
            "run `\"/x/Artoo\" agent-watch` with Bash and run_in_background, never with the Monitor tool"
        ));
        assert!(by_hand.contains("then start the watcher again the same way. Read each"));
        let hook = super::instructions("/x/Artoo", true, false);
        assert!(hook.contains("never start `agent-watch` yourself, with any tool"));
        assert!(!hook.contains("start the watcher") && !hook.contains("Monitor"));
        assert!(hook.contains(
            "When it wakes you (review comments or messages arrived), call list_comments"
        ));
        assert!(hook.contains("reply_comment to ask the reviewer. Read each"));
    }

    #[test]
    fn a_chat_after_clear_is_the_same_process_under_a_later_session() {
        let chat = |session: &str, pid: u32| artoo_agents_api::bus::Chat {
            session: session.into(),
            pid,
            ..Default::default()
        };
        // Newest first: the session after /clear, the first, another agent's.
        let chats = [chat("new", 7), chat("first", 7), chat("other", 9)];
        assert_eq!(super::later_of_process(&chats, 7, "first"), ["new"]);
        assert!(super::later_of_process(&chats, 9, "other").is_empty());
        // A process that does not say its pid is never matched.
        assert!(super::later_of_process(&[chat("x", 0)], 0, "first").is_empty());
    }

    #[test]
    fn the_apps_own_tools_say_no_plugin_and_are_given_the_project() {
        use crate::agents::{Presence, now};
        let dir = std::env::temp_dir().join(format!("artoo-mcp-app-tools-{}", agents::uid()));
        let bus = Bus::at(dir.clone());
        let pid = std::process::id();
        let presence = Presence {
            pid,
            projects: Vec::new(),
            beat: now(),
            tools: vec![crate::agents::PluginTool {
                name: "artoo_pages".into(),
                description: "The pages open".into(),
                input: r#"{"type":"object","properties":{}}"#.into(),
                plugin: APP.into(),
            }],
        };
        bus.present(1, &presence).unwrap();
        let listed = all_tools(&bus);
        let tool = (listed.as_array().unwrap().iter())
            .find(|t| t["name"] == "artoo_pages")
            .unwrap();
        assert_eq!(tool["description"], "The pages open");
        let window = Bus::at(dir.clone());
        let app = std::thread::spawn(move || {
            for _ in 0..100 {
                if let Some(call) = window.take_calls(pid).pop() {
                    window.answer_call(&call.uid, Ok(call.args));
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        });
        let answer = call_plugin(&bus, "artoo_pages", &json!({}))
            .unwrap()
            .unwrap();
        app.join().unwrap();
        let args: Value = serde_json::from_str(&answer).unwrap();
        let (here, root) = repo().unwrap();
        assert_eq!(args["project"], json!(root));
        assert_eq!(args["here"], json!(here));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_plugins_tools_are_listed_while_its_window_is_there_and_called_in_it() {
        use crate::agents::{Presence, now};
        let dir = std::env::temp_dir().join(format!("artoo-mcp-plugin-{}", agents::uid()));
        let bus = Bus::at(dir.clone());
        let hosts = artoo_hosts::hosts();
        let list = |bus: &Bus| {
            let reply = handle(
                &*hosts,
                bus,
                "/x/Artoo",
                &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            )
            .unwrap();
            (reply["result"]["tools"].as_array().unwrap().iter())
                .map(|t| t["name"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert!(!list(&bus).contains(&"jira_issue".to_owned()));
        let pid = std::process::id();
        let presence = Presence {
            pid,
            projects: Vec::new(),
            beat: now(),
            tools: vec![crate::agents::PluginTool {
                name: "jira_issue".into(),
                description: "An issue of the tracker".into(),
                input: r#"{"type":"object","properties":{"key":{"type":"string"}}}"#.into(),
                plugin: "artoo-tasks".into(),
            }],
        };
        bus.present(1, &presence).unwrap();
        let names = list(&bus);
        assert_eq!(names.len(), 16);
        assert_eq!(names.last().map(String::as_str), Some("jira_issue"));
        // The window takes the call and answers it, as the app's beat does.
        let window = Bus::at(dir.clone());
        let app = std::thread::spawn(move || {
            for _ in 0..100 {
                if let Some(call) = window.take_calls(pid).pop() {
                    window.answer_call(&call.uid, Ok(format!("{} {}", call.tool, call.args)));
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        });
        let reply = handle(
            &*hosts,
            &bus,
            "/x/Artoo",
            &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {"name": "jira_issue", "arguments": {"key": "PAY-412"}}}),
        )
        .unwrap();
        app.join().unwrap();
        assert_eq!(
            reply["result"]["content"][0]["text"],
            r#"jira_issue {"key":"PAY-412"}"#
        );
        assert!(reply["result"].get("isError").is_none());
        // The window gone, its tools are.
        bus.absent(pid, 1);
        assert!(!list(&bus).contains(&"jira_issue".to_owned()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn it_introduces_itself_and_its_tools() {
        let bus = Bus::at(std::env::temp_dir().join("artoo-mcp-test"));
        let hosts = artoo_hosts::hosts();
        let init = handle(
            &*hosts,
            &bus,
            "/x/Artoo",
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {"protocolVersion": "2025-03-26"}}),
        )
        .unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        let said = init["result"]["instructions"].as_str().unwrap();
        assert!(said.contains("\"/x/Artoo\" agent-watch"));
        // When to open the changes comes first, apart from the rest (#158).
        let (first, _) = said.split_once("\n\n").unwrap();
        assert!(first.contains("open_changes") && first.contains("after you commit"));
        let list = handle(&*hosts, &bus, "", &json!({"id": 2, "method": "tools/list"})).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 15);
        assert!(
            handle(
                &*hosts,
                &bus,
                "",
                &json!({"method": "notifications/initialized"})
            )
            .is_none()
        );
        let unknown = handle(&*hosts, &bus, "", &json!({"id": 3, "method": "nope"})).unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[test]
    fn artoo_is_opened_on_this_project_only_when_it_does_not_show_it() {
        let dir = tempfile::TempDir::new().unwrap();
        let bus = Bus::at(dir.path().to_path_buf());
        let (_, project) = repo().unwrap();
        let window = |projects: Vec<PathBuf>| agents::Presence {
            pid: std::process::id(),
            projects,
            beat: agents::now(),
            tools: Vec::new(),
        };
        bus.present(1, &window(vec![project.clone()])).unwrap();
        let shown = open_app(&bus, "", Duration::ZERO).unwrap();
        assert!(shown.contains("has"), "{shown}");
        assert!(bus.events().is_empty());
        // Running without it: the app is asked to open it, and the answer waits for that.
        bus.present(1, &window(Vec::new())).unwrap();
        let waited = open_app(&bus, "", Duration::from_millis(600)).unwrap_err();
        assert!(waited.contains("did not show"), "{waited}");
        let events = bus.events();
        assert_eq!(events.len(), 1);
        assert_eq!(
            (&events[0].project, &events[0].what),
            (&project, &agents::What::Open)
        );
    }

    #[test]
    fn a_report_is_only_drafted() {
        let dir = tempfile::TempDir::new().unwrap();
        let bus = Bus::at(dir.path().to_path_buf());
        let hosts = artoo_hosts::hosts();
        let call = |args: Value| {
            handle(
                &*hosts,
                &bus,
                "",
                &json!({"id": 4, "method": "tools/call",
                        "params": {"name": "report_problem", "arguments": args}}),
            )
            .unwrap()
        };
        let none = call(json!({"title": " ", "description": "x"}));
        assert_eq!(none["result"]["isError"], true);
        let done =
            call(json!({"title": "list_comments failed", "description": "It said: no home."}));
        assert!(
            done["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("nothing was sent")
        );
        let second = call(json!({"title": "show failed", "description": "x"}));
        let said = second["result"]["content"][0]["text"].as_str().unwrap();
        assert!(said.contains("1 earlier draft still wait"), "{said}");
        let drafts = bus.take_reports();
        assert_eq!(drafts.len(), 2);
        assert!(drafts.iter().any(|d| d.title == "list_comments failed"));
        assert!(bus.take_reports().is_empty(), "taken once");
    }

    #[test]
    fn a_message_sent_from_the_tab_reaches_list_comments() {
        let dir = tempfile::TempDir::new().unwrap();
        let bus = Bus::at(dir.path().join("bus"));
        let (_, project) = repo().unwrap();
        let message =
            crate::review::next_message(&[], "", "Do the login first.", agents::now()).unwrap();
        let file = bus.messages_file(&project);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, serde_json::to_string(&[message]).unwrap()).unwrap();
        let hosts = artoo_hosts::hosts();
        let reply = handle(
            &*hosts,
            &bus,
            "",
            &json!({"id": 5, "method": "tools/call",
                    "params": {"name": "list_comments", "arguments": {}}}),
        )
        .unwrap();
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Do the login first."), "{text}");
        // Read once: the next call no longer hands it over.
        let again = handle(
            &*hosts,
            &bus,
            "",
            &json!({"id": 6, "method": "tools/call",
                    "params": {"name": "list_comments", "arguments": {}}}),
        )
        .unwrap();
        assert!(
            !again["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Do the login first.")
        );
    }
}
