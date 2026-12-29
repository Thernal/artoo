//! What an agent does with the review itself, the reviewer asking for it in a chat (the owner, 2026-12-29: an agent can
//! do in Artoo what the reviewer can): the comments for agents read across chats, moved to another, archived, resolved
//! or deleted; files marked viewed; a discussion of the request on screen answered or resolved; the Inbox read and its
//! rows done. The tools of `agent_tools`, which finds the project's tab. What others see on the host asks for `asked`.

use super::Workspace;
use crate::comment::{Comment, State};
use artoo_requests_api::{Change, InboxRow};
use artoo_review_api::ReviewState;
use gpui::{App, Context, Window};
use serde_json::Value;

pub(super) const CHATS: &str = r#"{"type": "object", "properties": {}}"#;
pub(super) const COMMENTS: &str = r#"{"type": "object", "properties": {
  "chat": {"type": "string", "description": "Only those of this chat, by its id as artoo_chats lists it."},
  "archived": {"type": "boolean", "description": "The archived ones instead."}}}"#;
pub(super) const EDIT_COMMENTS: &str = r#"{"type": "object", "required": ["ids"], "properties": {
  "ids": {"type": "array", "items": {"type": "integer"}, "description": "The comments, by their ids as artoo_comments lists them."},
  "chat": {"type": "string", "description": "Send or move them to this chat, by its id as artoo_chats lists it: its agent gets them as review comments."},
  "resolved": {"type": "boolean", "description": "Resolved, or opened again as drafts."},
  "archived": {"type": "boolean", "description": "Archived, or back from the archive."},
  "delete": {"type": "boolean", "description": "Deleted; the reviewer can undo it from the toast."}}}"#;
pub(super) const VIEWED: &str = r#"{"type": "object", "required": ["viewed"], "properties": {
  "paths": {"type": "array", "items": {"type": "string"}, "description": "Files or folders of the diff on screen, from the repository's root; none means every file of it."},
  "viewed": {"type": "boolean"}}}"#;
pub(super) const DISCUSSION: &str = r#"{"type": "object", "required": ["request", "comment", "asked"], "properties": {
  "request": {"type": "integer", "description": "The merge request's number; its page is on screen (artoo_open_page)."},
  "comment": {"type": "integer", "description": "The id of any comment of the discussion, as get_request lists it."},
  "reply": {"type": "string", "description": "A reply posted there in the reviewer's name, in markdown."},
  "resolved": {"type": "boolean", "description": "The discussion resolved, or opened again."},
  "asked": {"type": "boolean", "description": "true: the reviewer asked for exactly this in the chat. Everyone on the request sees it."}}}"#;
pub(super) const INBOX: &str = r#"{"type": "object", "properties": {}}"#;
pub(super) const INBOX_DONE: &str = r#"{"type": "object", "required": ["rows"], "properties": {
  "rows": {"type": "array", "items": {"type": "string"}, "description": "The rows, by their keys as artoo_inbox lists them."}}}"#;

type Said = Result<String, String>;

fn state_word(s: State) -> &'static str {
    match s {
        State::Draft => "draft",
        State::Sent => "sent",
        State::Addressed => "addressed",
        State::Resolved => "resolved",
    }
}

/// The strings of `args[key]`.
fn texts(args: &Value, key: &str) -> Vec<String> {
    (args[key].as_array().into_iter().flatten())
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// What speaks in the reviewer's name to others is done only when they asked for it.
pub(super) fn asked(args: &Value) -> Result<(), String> {
    match args["asked"].as_bool() {
        Some(true) => Ok(()),
        _ => Err("this speaks for the reviewer: do it only when they asked for exactly this in the chat, with `asked` true".into()),
    }
}

pub(super) fn chats(
    ws: &mut Workspace,
    _: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    ws.refresh_chats(cx);
    let listening = ws.agents.listening(cx);
    let lines: Vec<String> = (ws.agents.chats(cx).iter())
        .map(|c| {
            let title = crate::labels::chat(&c.session).unwrap_or_else(|| c.title.clone());
            let on = match listening.contains(&c.session) {
                true => "listening",
                false => "not listening",
            };
            format!(
                "{} — {} “{title}” · {} · {on}",
                c.session, c.agent, c.branch
            )
        })
        .collect();
    Ok(match lines.is_empty() {
        true => "No agent's chat is known on this project.".into(),
        false => lines.join("\n"),
    })
}

/// A comment as the tool lists it: its id, how it stands, whose it is, where, and what was said.
fn comment_words(c: &Comment) -> String {
    let mut out = format!("#{} [{}", c.id, state_word(c.state));
    if c.archived {
        out.push_str(", archived");
    }
    out.push(']');
    match c.sent.as_ref() {
        Some(s) => out.push_str(&format!(" · chat {} “{}”", s.session, s.title)),
        None => out.push_str(" · no chat yet"),
    }
    out.push_str(&format!(" · {}", c.reads_whole()));
    if !c.body.trim().is_empty() {
        out.push_str(&format!("\n  reviewer: {}", c.body.trim()));
    }
    for r in &c.replies {
        out.push_str(&format!("\n  agent: {}", r.body.trim()));
    }
    for y in &c.yours {
        out.push_str(&format!("\n  reviewer: {}", y.body.trim()));
    }
    out
}

pub(super) fn comments(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    let archived = args["archived"].as_bool() == Some(true);
    let chat = args["chat"].as_str();
    let lines: Vec<String> = (ws.comments(cx).iter())
        .filter(|c| c.archived == archived)
        .filter(|c| chat.is_none_or(|s| c.sent.as_ref().is_some_and(|x| x.session == s)))
        .map(comment_words)
        .collect();
    Ok(match lines.is_empty() {
        true => "No such comment here.".into(),
        false => lines.join("\n\n"),
    })
}

pub(super) fn edit_comments(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    let ids: Vec<u64> = (args["ids"].as_array().into_iter().flatten())
        .filter_map(Value::as_u64)
        .collect();
    if ids.is_empty() {
        return Err("say which comments: their ids, as artoo_comments lists them".into());
    }
    let known = |id: &u64| ws.comments(cx).iter().any(|c| c.id == *id);
    if let Some(id) = ids.iter().find(|id| !known(id)) {
        return Err(format!("no comment #{id} here: artoo_comments lists them"));
    }
    // Everything asked is known to be possible before anything changes.
    let to = match args["chat"].as_str() {
        Some(session) => {
            ws.refresh_chats(cx);
            let chat = (ws.agents.chats(cx).iter())
                .find(|c| c.session == session)
                .cloned()
                .ok_or_else(|| format!("no chat `{session}`: artoo_chats lists them"))?;
            Some(chat)
        }
        None => None,
    };
    let mut done = Vec::new();
    if args["delete"].as_bool() == Some(true) {
        for &id in &ids {
            ws.delete_draft(id, cx);
        }
        ws.refresh_rows(cx);
        cx.notify();
        return Ok(format!("Deleted {}.", super::plural(ids.len(), "comment")));
    }
    if let Some(chat) = to {
        let title = crate::labels::chat(&chat.session).unwrap_or_else(|| chat.title.clone());
        done.push(format!("sent to {} “{title}”", chat.agent));
        ws.send_to(ids.clone(), chat.session, title, cx);
    }
    match args["resolved"].as_bool() {
        Some(true) => {
            for &id in &ids {
                ws.resolve_agent_comment(id, cx);
            }
            done.push("resolved".into());
        }
        Some(false) => {
            for &id in &ids {
                ws.agents.withdraw(id, cx);
            }
            done.push("open again as drafts".into());
        }
        None => {}
    }
    if let Some(on) = args["archived"].as_bool() {
        for &id in &ids {
            ws.agents.archive(id, on, cx);
        }
        done.push(
            if on {
                "archived"
            } else {
                "back from the archive"
            }
            .into(),
        );
    }
    if done.is_empty() {
        return Err("say what to do with them: chat, resolved, archived or delete".into());
    }
    ws.refresh_rows(cx);
    cx.notify();
    Ok(format!(
        "{}: {}.",
        super::plural(ids.len(), "comment"),
        done.join(", ")
    ))
}

pub(super) fn viewed(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    let on = args["viewed"]
        .as_bool()
        .ok_or("say `viewed`: true or false")?;
    if ws.rv().review_scope(cx).is_none() || !ws.diff_on_screen(cx) {
        return Err(
            "no diff whose files are marked is on screen: artoo_open_page opens one".into(),
        );
    }
    let paths = texts(args, "paths");
    let mut ixs = Vec::new();
    if paths.is_empty() {
        ixs = ws.rv().file_order_all(cx);
    }
    for path in &paths {
        let path = path.trim_end_matches('/');
        let file = (ws.shown_diff(cx)).and_then(|d| d.files.iter().position(|f| f.path() == path));
        let found = match file {
            Some(ix) => vec![ix],
            None => ws.rv().files_under(path, cx),
        };
        if found.is_empty() {
            return Err(format!("{path} is no file or folder of the diff on screen"));
        }
        ixs.extend(found);
    }
    ixs.sort_unstable();
    ixs.dedup();
    ws.set_reviewed_many(&ixs, on, cx);
    let left = (ws.rv().file_order_all(cx).into_iter())
        .filter(|&ix| ws.rv().review_state(ix, cx) != Some(ReviewState::Done))
        .count();
    Ok(format!(
        "{} {}; {left} left to view.",
        super::plural(ixs.len(), "file"),
        if on {
            "marked viewed"
        } else {
            "no longer viewed"
        }
    ))
}

pub(super) fn discussion(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    asked(args)?;
    let iid = args["request"].as_u64().ok_or("say which request")?;
    let note = args["comment"].as_u64().ok_or("say which comment")?;
    if ws.current_request(cx) != Some(iid) || !ws.showing_request(cx) {
        return Err(format!("!{iid} is not on screen: artoo_open_page opens it"));
    }
    if ws.request_target(cx).is_none() {
        return Err("no token for this host: the reviewer connects it in Artoo".into());
    }
    let thread = (ws.request_threads(cx).into_iter())
        .find(|t| t.notes.iter().any(|n| n.id == note))
        .ok_or_else(|| format!("no comment {note} in !{iid}'s discussions as Artoo read them"))?;
    let reply = (args["reply"].as_str().map(str::trim)).filter(|r| !r.is_empty());
    let resolved = args["resolved"].as_bool();
    let mut changes = Vec::new();
    let mut done = Vec::new();
    if let Some(body) = reply {
        changes.push(Change::Reply {
            thread: thread.id.clone(),
            body: body.to_owned(),
        });
        done.push("a reply");
    }
    if let Some(on) = resolved {
        changes.push(Change::Resolve {
            thread: thread.id.clone(),
            resolved: on,
        });
        done.push(if on {
            "resolving it"
        } else {
            "opening it again"
        });
    }
    let mut changes = changes.into_iter();
    let Some(first) = changes.next() else {
        return Err("say what to do there: reply or resolved".into());
    };
    ws.send_then(iid, first, changes.next(), Workspace::say_refused, cx);
    ws.refresh_rows(cx);
    cx.notify();
    Ok(format!(
        "On its way to the host: {}. Artoo tells the reviewer if it is refused.",
        done.join(" and ")
    ))
}

/// The Inbox's row as the tool names it: a notice's own key, an agent's comment's, a plugin's row's.
fn row_key(ws: &Workspace, row: InboxRow, cx: &App) -> Option<String> {
    Some(match row {
        InboxRow::Notice(ix) => ws.requests_api()?.notice_key(ix, cx)?,
        InboxRow::Agent(id) => format!("agent:{id}"),
        InboxRow::Part(id) => format!("part:{id}"),
    })
}

pub(super) fn inbox(
    ws: &mut Workspace,
    _: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    let mut lines = Vec::new();
    for row in ws.inbox_rows(cx) {
        let Some(key) = row_key(ws, row, cx) else {
            continue;
        };
        let says = match row {
            InboxRow::Notice(ix) => ws.requests_api().and_then(|r| r.notice_says(ix, cx)),
            InboxRow::Agent(id) => (ws.comments(cx).iter())
                .find(|c| c.id == id)
                .map(|c| format!("an agent {} · {}", crate::comment::verb(c), c.reads())),
            InboxRow::Part(id) => {
                (ws.inbox_part(id, cx)).map(|(_, r)| format!("{} {}", r.says, r.about))
            }
        };
        lines.push(format!("{key} — {}", says.unwrap_or_default()));
    }
    Ok(match lines.is_empty() {
        true => "The Inbox is empty.".into(),
        false => lines.join("\n"),
    })
}

pub(super) fn inbox_done(
    ws: &mut Workspace,
    args: &Value,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Said {
    let keys = texts(args, "rows");
    if keys.is_empty() {
        return Err("say which rows: their keys, as artoo_inbox lists them".into());
    }
    let mut missing = Vec::new();
    for key in &keys {
        // Found again for each: a row done moves the places of those after it.
        let row = (ws.inbox_rows(cx).into_iter())
            .find(|&r| row_key(ws, r, cx).as_deref() == Some(key.as_str()));
        match row {
            Some(InboxRow::Notice(ix)) => ws.dismiss_notice(ix, cx),
            Some(InboxRow::Agent(id)) => ws.done_agent_row(id, cx),
            Some(InboxRow::Part(id)) => ws.done_part(id, cx),
            None => missing.push(key.clone()),
        }
    }
    cx.notify();
    let mut said = format!(
        "Done with {}.",
        super::plural(keys.len() - missing.len(), "row")
    );
    if !missing.is_empty() {
        said.push_str(&format!(" Not in the Inbox: {}.", missing.join(", ")));
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_speaks_for_the_reviewer_waits_to_be_asked_for() {
        assert!(asked(&json!({})).is_err());
        assert!(asked(&json!({"asked": false})).is_err());
        assert!(asked(&json!({"asked": true})).is_ok());
    }

    #[test]
    fn a_comment_says_its_id_how_it_stands_and_who_said_what() {
        let mut c = Comment {
            id: 7,
            path: "src/a.rs".into(),
            line: 12,
            body: "Why this?".into(),
            state: State::Addressed,
            ..Default::default()
        };
        c.replies.push(crate::comment::Reply {
            body: "Kept for the old callers.".into(),
            ..Default::default()
        });
        let said = comment_words(&c);
        assert!(said.starts_with("#7 [addressed] · no chat yet"), "{said}");
        assert!(said.contains("reviewer: Why this?"), "{said}");
        assert!(said.contains("agent: Kept for the old callers."), "{said}");
    }
}
