//! Merge requests of a GitLab project: the open ones with their titles, and the discussions on one.
//! Through `curl` and the token in `~/.config/gitlab-token` (so the VPN routes and proxies of the
//! machine apply, and no HTTP client is linked in). GitLab's side of the hosts' contract (`crate::hosts`):
//! a GitHub remote never reaches here. What both hosts use — the saved tokens, the fixture — is here too
//! until the next step gives it its own module.

use crate::fixture::{fixture, record};
use crate::git::{DiffLine, LineKind, WebRemote};
use crate::json::{epoch, hex_color, parse_labels};
use anyhow::{Context as _, Result, anyhow, bail};
use artoo_core::http;
use artoo_hosts_api::MergeState;
use artoo_hosts_api::{
    Approvals, Award, Details, Draft, Edits, Label, Milestone, Mr, MrState, NewOptions, Note,
    PAST_PAGE, PastPage, Pipeline, Place, Progress, Push, Size, Thread, Todo, Verdict, Whose,
};
use serde_json::Value;

/// GitLab's word for a state in a list's `state=`, and in the fixture's file names.
fn query(state: MrState) -> &'static str {
    match state {
        MrState::Opened => "opened",
        MrState::Merged => "merged",
        MrState::Closed => "closed",
    }
}

/// Open requests, a request's discussions, are read a page of this many at a time, every page.
const OPEN_PAGE: usize = 100;
/// No more than this many pages of one listing.
const OPEN_PAGES: u32 = 10;

/// Where the token for a GitLab host comes from, best first: `GITLAB_TOKEN`, the token saved by this
/// app for that host (pasted, made with the SSH key or copied from an IDE), the way picked for it
/// that borrows one — the GitLab CLI's or what git keeps (#142, #156) — then the shared
/// `~/.config/gitlab-token`. What the window's thread asks: a CLI's token only as read this run
/// (`token` reads it).
pub fn token_source(remote: &WebRemote) -> Option<(String, &'static str)> {
    source(remote, false)
}

/// `token_source`; `run`, a CLI not read yet this run is read now (a process: off the window's
/// thread).
fn source(remote: &WebRemote, run: bool) -> Option<(String, &'static str)> {
    let clean = |t: String| {
        let t = t.trim().to_owned();
        (!t.is_empty()).then_some(t)
    };
    if let Some(t) = std::env::var("GITLAB_TOKEN").ok().and_then(clean) {
        return Some((t, "the GITLAB_TOKEN variable"));
    }
    // The project's own token before its account's (Design round 74 A2); a disabled account's none.
    if let Some(t) = crate::own_token::of(&remote.base, run) {
        return Some((t, "the project's own token"));
    }
    if crate::connect::note(&api_host(remote)).disabled {
        return None;
    }
    let home = crate::tokens::home()?;
    if let Ok((host, _)) = api(remote) {
        if run {
            crate::browser::renew(remote, &host);
        }
        if let Some(t) = crate::tokens::saved(&host).and_then(clean) {
            return Some((t, "Settings"));
        }
    }
    crate::connect::borrowed_token(remote, run).or_else(|| {
        std::fs::read_to_string(home.join(".config/gitlab-token"))
            .ok()
            .and_then(clean)
            .map(|t| (t, "~/.config/gitlab-token"))
    })
}

/// `https://host` of the remote's host: what its tokens are kept by.
pub fn api_host(remote: &WebRemote) -> String {
    api(remote).map(|(h, _)| h).unwrap_or_default()
}

/// The token for the host; a CLI's is read when not read yet this run (a process: off the
/// window's thread — there, `token_now`).
pub fn token(remote: &WebRemote) -> Option<String> {
    source(remote, true).map(|(t, _)| t)
}

/// The token for the host as known now, nothing run: what the window's thread asks.
pub fn token_now(remote: &WebRemote) -> Option<String> {
    source(remote, false).map(|(t, _)| t)
}

/// Keeps `token` for the host of `remote`, readable by the owner only.
pub fn save_token(remote: &WebRemote, token: &str) -> Result<()> {
    let (host, _) = api(remote)?;
    crate::tokens::save(&host, token)
}

/// Removes the token this app saved for the host of `remote` (a wrong one, after a failed test).
pub fn forget_token(remote: &WebRemote) {
    if let Ok((host, _)) = api(remote) {
        crate::tokens::forget(&host);
    }
}

/// Where a token for this host is made, with the name and the scope filled in.
pub fn token_page(remote: &WebRemote) -> String {
    let (host, _) = api(remote).unwrap_or_default();
    format!("{host}/-/user_settings/personal_access_tokens?name=Artoo&scopes=api")
}

/// The host the requests go to, without the scheme.
pub fn host(remote: &WebRemote) -> String {
    api(remote)
        .map(|(h, _)| {
            h.split_once("://")
                .map_or(h.clone(), |(_, rest)| rest.to_owned())
        })
        .unwrap_or_default()
}

/// The name the token belongs to: proof that the host, the token and the network work.
pub fn me(remote: &WebRemote) -> Result<String> {
    if let Some(dir) = fixture() {
        // `refused.txt`: a host that no longer takes the token.
        if dir.join("refused.txt").exists() {
            bail!(REFUSED);
        }
        return Ok("Fixture".to_owned());
    }
    let user = call(remote, "/user", "GET", &[])?;
    Ok(format!(
        "{} (@{})",
        text(&user, "name"),
        text(&user, "username")
    ))
}

/// Who `token` is on the remote's host — its name and username — asked with that token rather
/// than the one in use (#156).
pub fn whois_with(remote: &WebRemote, token: &str) -> Result<(String, String)> {
    let (host, _) = api(remote)?;
    let user = send_with(
        remote,
        token,
        &format!("{host}/api/v4/user"),
        "GET",
        &[],
        None,
    )?;
    Ok((text(&user, "name"), text(&user, "username")))
}

/// What the token can do and until when (GitLab: "api, read_repository · expires 2027-09-01");
/// `None` where GitLab does not say.
pub fn token_info(remote: &WebRemote) -> Option<String> {
    let (scopes, expires) = token_check(remote)?;
    let mut out = scopes.join(", ");
    match expires {
        Some(day) => out.push_str(&format!(" · expires {day}")),
        None => out.push_str(" · never expires"),
    }
    Some(out)
}

/// The token's scopes and the day it ends; `None` where GitLab does not say.
fn token_check(remote: &WebRemote) -> Option<(Vec<String>, Option<String>)> {
    if let Some(dir) = fixture() {
        let scopes = std::fs::read_to_string(dir.join("scopes.txt")).ok()?;
        return Some((scopes.split_whitespace().map(str::to_owned).collect(), None));
    }
    token_check_with(remote, &token(remote)?)
}

/// `token`'s scopes and the day it ends, asked with that token (#156); `None` where GitLab does not
/// say.
pub fn token_check_with(remote: &WebRemote, token: &str) -> Option<(Vec<String>, Option<String>)> {
    let (host, _) = api(remote).ok()?;
    let url = format!("{host}/api/v4/personal_access_tokens/self");
    let me = send_with(remote, token, &url, "GET", &[], None).ok()?;
    let scopes = me["scopes"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    Some((scopes, me["expires_at"].as_str().map(str::to_owned)))
}

/// Revokes the token in use: the one a renewed token replaces (#142).
pub fn revoke_token(remote: &WebRemote) -> Result<()> {
    if fixture().is_some() {
        return Ok(());
    }
    call(remote, "/personal_access_tokens/self", "DELETE", &[]).map(|_| ())
}

/// Whether merge requests can be read for this remote at all, as known now (the window's
/// thread: a CLI's token only as read this run).
pub fn available(remote: &WebRemote) -> bool {
    fixture().is_some() || token_now(remote).is_some()
}

/// Every open request: page after page, until one comes short (#114).
pub fn list(remote: &WebRemote) -> Result<Vec<Mr>> {
    if let Some(dir) = fixture() {
        // `list-error.txt` stands for a host that answers with that error (#72's states).
        if dir.join("list-error.txt").exists() {
            bail!(
                "{}",
                std::fs::read_to_string(dir.join("list-error.txt"))?.trim()
            )
        }
        let value = serde_json::from_str(&std::fs::read_to_string(dir.join("mrs.json"))?)?;
        crate::avatars::harvest(&value);
        return Ok(parse_mrs(&value));
    }
    let value = get_all(remote, "merge_requests?state=opened&order_by=updated_at")?;
    crate::avatars::harvest(&value);
    Ok(parse_mrs(&value))
}

/// Every item of a listing `endpoint`: page after page of `OPEN_PAGE`, until one comes short or
/// `OPEN_PAGES` were read (#114).
fn get_all(remote: &WebRemote, endpoint: &str) -> Result<Value> {
    let join = if endpoint.contains('?') { '&' } else { '?' };
    let mut all = Vec::new();
    for page in 1..=OPEN_PAGES {
        let value = get(
            remote,
            &format!("{endpoint}{join}per_page={OPEN_PAGE}&page={page}"),
        )?;
        let items = match value {
            Value::Array(items) => items,
            other => return Ok(other),
        };
        let last = items.len() < OPEN_PAGE;
        all.extend(items);
        if last {
            break;
        }
    }
    Ok(Value::Array(all))
}

/// The page at `at` (none: the first) of `whose` merged or closed requests, newest first
/// (#114, #169).
pub fn list_past(
    remote: &WebRemote,
    state: MrState,
    whose: &Whose,
    at: Option<&str>,
) -> Result<PastPage> {
    let page: usize = at.and_then(|a| a.parse().ok()).unwrap_or(1).max(1);
    let (value, total) = match fixture() {
        // `mrs-merged.json`, `mrs-closed.json`: every one, picked and cut into pages here.
        Some(dir) => {
            let file = dir.join(format!("mrs-{}.json", query(state)));
            let all: Vec<Value> = std::fs::read_to_string(file)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            let theirs: Vec<Value> = all.into_iter().filter(|m| whose_is(m, whose)).collect();
            let total = Some(theirs.len() as u32);
            let from = (page - 1) * PAST_PAGE;
            let value = Value::Array(theirs.into_iter().skip(from).take(PAST_PAGE).collect());
            (value, total)
        }
        None => {
            let filter = match whose {
                Whose::All => String::new(),
                Whose::Author(login) => format!("&author_username={login}"),
                Whose::Reviewer(login) => format!("&reviewer_username={login}"),
            };
            let value = get(
                remote,
                &format!(
                    "merge_requests?state={}{filter}&order_by=updated_at&per_page={PAST_PAGE}&page={page}",
                    query(state)
                ),
            )?;
            let total = (page == 1)
                .then(|| past_count(remote, state, whose))
                .flatten();
            (value, total)
        }
    };
    crate::avatars::harvest(&value);
    let list = parse_mrs(&value);
    let next = (list.len() == PAST_PAGE).then(|| (page + 1).to_string());
    Ok(PastPage { list, next, total })
}

/// Whether request `m`, as GitLab lists it, is `whose`.
fn whose_is(m: &Value, whose: &Whose) -> bool {
    match whose {
        Whose::All => true,
        Whose::Author(login) => m["author"]["username"].as_str() == Some(login),
        Whose::Reviewer(login) => m["reviewers"]
            .as_array()
            .is_some_and(|r| r.iter().any(|r| r["username"].as_str() == Some(login))),
    }
}

/// How many of `whose` merged or closed requests there are: GitLab's GraphQL counts them, its
/// REST lists do not say; none when it will not (an older GitLab).
fn past_count(remote: &WebRemote, state: MrState, whose: &Whose) -> Option<u32> {
    const COUNT: &str =
        "query($path: ID!, $state: MergeRequestState, $author: String, $reviewer: String) {
  project(fullPath: $path) {
    mergeRequests(state: $state, authorUsername: $author, reviewerUsername: $reviewer) { count }
  }
}";
    let (_, path) = api(remote).ok()?;
    let (author, reviewer) = match whose {
        Whose::All => (None, None),
        Whose::Author(login) => (Some(login), None),
        Whose::Reviewer(login) => (None, Some(login)),
    };
    let value = graphql(
        remote,
        COUNT,
        serde_json::json!({
            "path": path.replace("%2F", "/"),
            "state": query(state),
            "author": author,
            "reviewer": reviewer,
        }),
    )
    .ok()?;
    value["data"]["project"]["mergeRequests"]["count"]
        .as_u64()
        .map(|n| n as u32)
}

/// One request, whatever its state: one that left the open list, to say what became of it.
pub fn one(remote: &WebRemote, iid: u64) -> Result<Mr> {
    let value = match fixture() {
        // The merged and the closed of the fixture.
        Some(dir) => [MrState::Merged, MrState::Closed]
            .iter()
            .filter_map(|s| {
                std::fs::read_to_string(dir.join(format!("mrs-{}.json", query(*s)))).ok()
            })
            .filter_map(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
            .flatten()
            .find(|m| m["iid"].as_u64() == Some(iid))
            .ok_or_else(|| anyhow!("no request {iid} in the fixture"))?,
        None => get(remote, &format!("merge_requests/{iid}"))?,
    };
    parse_mrs(&Value::Array(vec![value]))
        .pop()
        .ok_or_else(|| anyhow!("no request {iid}"))
}

pub fn threads(remote: &WebRemote, iid: u64) -> Result<Vec<Thread>> {
    let value = match fixture() {
        Some(dir) => {
            let file = dir.join(format!("discussions-{iid}.json"));
            match std::fs::read_to_string(file) {
                Ok(text) => serde_json::from_str(&text)?,
                Err(_) => Value::Array(Vec::new()),
            }
        }
        None => get_all(remote, &format!("merge_requests/{iid}/discussions"))?,
    };
    Ok(parse_threads(&value))
}

/// The reactions on `notes` of request `iid`, by note id; a note is `(id, on the conversation)`
/// (GitHub keeps the request's own comments apart from review comments).
pub fn awards(
    remote: &WebRemote,
    iid: u64,
    notes: &[(u64, bool)],
) -> Result<std::collections::HashMap<u64, Vec<Award>>> {
    let parse = |list: &Value| -> Vec<Award> {
        list.as_array()
            .into_iter()
            .flatten()
            .map(|a| Award {
                id: a.get("id").and_then(Value::as_u64).unwrap_or(0),
                name: text(a, "name"),
                user: text(a.get("user").unwrap_or(&Value::Null), "username"),
                who: text(a.get("user").unwrap_or(&Value::Null), "name"),
            })
            .collect()
    };
    if let Some(dir) = fixture() {
        let map: Value = std::fs::read_to_string(dir.join(format!("awards-{iid}.json")))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        return Ok(notes
            .iter()
            .filter_map(|(id, _)| Some((*id, parse(map.get(id.to_string())?))))
            .collect());
    }
    // One GraphQL read of the request's notes with their reactions (pages of 100), not one request per note; a
    // host that will not answer it is asked note by note as before.
    if let Some(all) = awards_graphql(remote, iid) {
        return Ok(notes
            .iter()
            .map(|(id, _)| (*id, all.get(id).cloned().unwrap_or_default()))
            .collect());
    }
    Ok(notes
        .iter()
        .filter_map(|(id, _)| {
            let list = get(
                remote,
                &format!("merge_requests/{iid}/notes/{id}/award_emoji"),
            )
            .ok()?;
            Some((*id, parse(&list)))
        })
        .collect())
}

/// The reactions on every note of request `iid` by note id, from GraphQL; `None` when it cannot be read.
fn awards_graphql(
    remote: &WebRemote,
    iid: u64,
) -> Option<std::collections::HashMap<u64, Vec<Award>>> {
    const QUERY: &str = "query($path: ID!, $iid: String!, $after: String) {
  project(fullPath: $path) { mergeRequest(iid: $iid) {
    notes(first: 100, after: $after) {
      nodes { id awardEmoji { nodes { id name user { username name } } } }
      pageInfo { hasNextPage endCursor }
    }
  } }
}";
    // `gid://gitlab/Note/123` → 123.
    let number = |v: &Value| -> Option<u64> { v.as_str()?.rsplit('/').next()?.parse().ok() };
    let (_, path) = api(remote).ok()?;
    let mut out = std::collections::HashMap::new();
    let mut after = Value::Null;
    for _ in 0..10 {
        let value = graphql(
            remote,
            QUERY,
            serde_json::json!({ "path": path.replace("%2F", "/"), "iid": iid.to_string(), "after": after }),
        )
        .ok()?;
        let notes = &value["data"]["project"]["mergeRequest"]["notes"];
        for n in notes["nodes"].as_array()? {
            let list = n["awardEmoji"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| Award {
                    id: number(&a["id"]).unwrap_or(0),
                    name: text(a, "name"),
                    user: text(a.get("user").unwrap_or(&Value::Null), "username"),
                    who: text(a.get("user").unwrap_or(&Value::Null), "name"),
                })
                .collect();
            out.insert(number(&n["id"])?, list);
        }
        if notes["pageInfo"]["hasNextPage"] != true {
            return Some(out);
        }
        after = notes["pageInfo"]["endCursor"].clone();
    }
    Some(out)
}

/// Gives note `note` the reaction `name`; its id comes back.
pub fn award(remote: &WebRemote, iid: u64, note: u64, name: &str) -> Result<u64> {
    if record(format!("award {iid} {note} {name}"))? {
        return Ok(note * 1000 + 1);
    }
    let value = request(
        remote,
        &format!("merge_requests/{iid}/notes/{note}/award_emoji"),
        &[("name", name.to_owned())],
    )?;
    Ok(value.get("id").and_then(Value::as_u64).unwrap_or(0))
}

/// Takes one's reaction `award` (named `name`) back from note `note`.
pub fn unaward(remote: &WebRemote, iid: u64, note: u64, name: &str, award: u64) -> Result<()> {
    if record(format!("unaward {iid} {note} {name}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/notes/{note}/award_emoji/{award}"),
        "DELETE",
        &[],
    )?;
    Ok(())
}

/// The members as the host lists them, kept per host: `members` and `unreached` read the one answer.
fn members_raw(remote: &WebRemote) -> Result<Value> {
    crate::kept::of(&remote.base, "members", || {
        get(remote, "members/all?per_page=100")
    })
}

/// The project as the host describes it, kept per host: `unreached` and `project_template` read the one answer.
fn project_raw(remote: &WebRemote) -> Result<Value> {
    crate::kept::of(&remote.base, "project", || {
        let (_, project) = api(remote)?;
        get(remote, &format!("/projects/{project}"))
    })
}

/// The project's labels as the host lists them, kept per host: the create form and a page's colours read the one answer.
fn labels_raw(remote: &WebRemote) -> Result<Value> {
    crate::kept::of(&remote.base, "labels", || {
        get(remote, "labels?per_page=100")
    })
}

/// The project's members (#51): username and name, for `@` completion.
pub fn members(remote: &WebRemote) -> Result<Vec<(String, String)>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join("members.json")) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Array(Vec::new()),
        },
        None => members_raw(remote)?,
    };
    Ok(value
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| (text(m, "username"), text(m, "name")))
        .filter(|(u, _)| !u.is_empty())
        .collect())
}

/// Request `iid`'s description, labels in their colours, milestone and assignees.
/// How large request `iid` is as GitLab counts it (#189): its diff's files and lines, and its commits. The fixture's
/// is `size-<iid>.json`, GraphQL's answer.
pub fn size(remote: &WebRemote, iid: u64) -> Result<Option<Size>> {
    const SIZE: &str = "query($path: ID!, $iid: String!) {
  project(fullPath: $path) { mergeRequest(iid: $iid) {
    commitCount diffStatsSummary { additions deletions fileCount }
  } }
}";
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join(format!("size-{iid}.json"))) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => return Ok(None),
        },
        None => {
            let (_, path) = api(remote)?;
            graphql(
                remote,
                SIZE,
                serde_json::json!({ "path": path.replace("%2F", "/"), "iid": iid.to_string() }),
            )?
        }
    };
    Ok(parse_size(&value["data"]["project"]["mergeRequest"]))
}

/// A request's size in GraphQL's answer; none when it counts no file.
fn parse_size(mr: &Value) -> Option<Size> {
    let stats = &mr["diffStatsSummary"];
    let n = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let size = (
        n(&stats["fileCount"]),
        n(&stats["additions"]),
        n(&stats["deletions"]),
        n(&mr["commitCount"]),
    );
    (size.0 > 0).then_some(size)
}

pub fn details(remote: &WebRemote, iid: u64) -> Result<Details> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join(format!("mr-{iid}.json"))) {
            Ok(text) => serde_json::from_str(&text)?,
            // Without its own file, the request's row in the list, the open or the merged and
            // closed.
            Err(_) => ["mrs.json", "mrs-merged.json", "mrs-closed.json"]
                .iter()
                .filter_map(|f| std::fs::read_to_string(dir.join(f)).ok())
                .filter_map(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
                .flatten()
                .find(|m| m.get("iid").and_then(Value::as_u64) == Some(iid))
                .unwrap_or(Value::Null),
        },
        None => get(remote, &format!("merge_requests/{iid}"))?,
    };
    let colors = match fixture() {
        Some(dir) => std::fs::read_to_string(dir.join("labels.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null),
        None => labels_raw(remote).unwrap_or(Value::Null),
    };
    let mut details = parse_details(&value, &colors);
    // Which reviewers asked for changes: their states come from a list of their own.
    let states = match fixture() {
        Some(dir) => std::fs::read_to_string(dir.join(format!("reviewers-{iid}.json")))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null),
        None => get(remote, &format!("merge_requests/{iid}/reviewers")).unwrap_or(Value::Null),
    };
    details.changes_requested = changes_requested(&states);
    details.can_edit = can_edit(remote, &value);
    Ok(details)
}

/// Whether the token's user may edit the request `value`, by GitLab's rule: its author, or Developer and up on
/// the project. Both are read already (kept 15 minutes); not known, no. The fixture's is its author.
fn can_edit(remote: &WebRemote, value: &Value) -> bool {
    let author = value["author"]["username"].as_str();
    if author.is_some() && author == username(remote).ok().as_deref() {
        return true;
    }
    // The fixture's says so on the request itself.
    if fixture().is_some() {
        return value["user"]["can_edit"].as_bool().unwrap_or(false);
    }
    const DEVELOPER: u64 = 30;
    project_raw(remote).is_ok_and(|p| {
        ["project_access", "group_access"].iter().any(|side| {
            p["permissions"][side]["access_level"]
                .as_u64()
                .is_some_and(|level| level >= DEVELOPER)
        })
    })
}

/// `title` said as a draft's, or as one's that is ready: GitLab keeps that in the title.
pub fn draft_title(title: &str, draft: bool) -> String {
    let mut rest = title.trim_start();
    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(prefix) = ["draft:", "[draft]", "(draft)", "wip:", "[wip]"]
            .iter()
            .find(|p| lower.starts_with(**p))
        else {
            break;
        };
        rest = rest[prefix.len()..].trim_start();
    }
    match draft {
        true => format!("Draft: {rest}"),
        false => rest.to_owned(),
    }
}

/// Saves `edits` to request `iid`: one `PUT` of what is given; a draft made or unmade is said in the title, which
/// is read first when no new one is given.
pub fn edit_request(remote: &WebRemote, iid: u64, edits: &Edits) -> Result<Option<String>> {
    let fixed = fixture();
    let title = match (&edits.title, edits.draft) {
        (title, Some(draft)) => {
            let current = match title {
                Some(title) => title.clone(),
                None => {
                    let value = match &fixed {
                        Some(dir) => {
                            let text = std::fs::read_to_string(dir.join("mrs.json"))?;
                            let list: Vec<Value> = serde_json::from_str(&text)?;
                            list.into_iter()
                                .find(|m| m["iid"].as_u64() == Some(iid))
                                .unwrap_or(Value::Null)
                        }
                        None => get(remote, &format!("merge_requests/{iid}"))?,
                    };
                    let current = text(&value, "title");
                    if current.is_empty() {
                        bail!("GitLab gave no title to say the draft in");
                    }
                    current
                }
            };
            Some(draft_title(&current, draft))
        }
        (title, None) => title.clone(),
    };
    let mut form: Vec<(&str, String)> = Vec::new();
    if let Some(title) = &title {
        form.push(("title", title.clone()));
    }
    if let Some(description) = &edits.description {
        form.push(("description", description.clone()));
    }
    if edits.reopen {
        form.push(("state_event", "reopen".to_owned()));
    }
    if edits.close {
        form.push(("state_event", "close".to_owned()));
    }
    if let Some(target) = &edits.target {
        form.push(("target_branch", target.clone()));
    }
    if let Some(labels) = &edits.labels {
        let names: Vec<&str> = labels.iter().map(|l| l.name.as_str()).collect();
        form.push(("labels", names.join(",")));
    }
    // 0 takes the milestone, or the last reviewer, off.
    if let Some(milestone) = &edits.milestone {
        let id = milestone.as_ref().map_or(0, |m| m.id);
        form.push(("milestone_id", id.to_string()));
    }
    match &edits.reviewers {
        Some(people) if people.is_empty() => form.push(("reviewer_ids", "0".to_owned())),
        Some(people) if fixed.is_some() => {
            form.extend((people.iter()).map(|(login, _)| ("reviewer_ids[]", login.clone())));
        }
        Some(people) => {
            for (login, _) in people {
                // One not found is said: leaving them out would take them off the request.
                let ids = user_ids(remote, std::slice::from_ref(login));
                let Some(id) = ids.into_iter().next() else {
                    bail!("GitLab did not find @{login}");
                };
                form.push(("reviewer_ids[]", id));
            }
        }
        None => {}
    }
    if form.is_empty() {
        return Ok(None);
    }
    if fixed.is_some() {
        let said: Vec<String> = form.iter().map(|(k, v)| format!("{k}={v:?}")).collect();
        record(format!("edit {iid} {}", said.join(" ")))?;
        return Ok(title);
    }
    let value = call(remote, &format!("merge_requests/{iid}"), "PUT", &form)?;
    let kept = text(&value, "title");
    Ok((!kept.is_empty()).then_some(kept).or(title))
}

/// The names in GitLab's reviewers list whose state is `requested_changes`.
pub fn changes_requested(states: &Value) -> Vec<String> {
    states
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| text(r, "state") == "requested_changes")
        .map(|r| match text(&r["user"], "name") {
            n if n.is_empty() => text(&r["user"], "username"),
            n => n,
        })
        .collect()
}

/// The project's labels in their colours, for a new request.
pub fn labels(remote: &WebRemote) -> Result<Vec<Label>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join("labels.json")) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Null,
        },
        None => labels_raw(remote)?,
    };
    Ok(parse_labels(&value))
}

/// The project's open milestones, for a new request.
pub fn milestones(remote: &WebRemote) -> Result<Vec<Milestone>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join("milestones.json")) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Null,
        },
        None => crate::kept::of(&remote.base, "milestones", || {
            get(remote, "milestones?state=active&per_page=100")
        })?,
    };
    Ok(value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let due = text(m, "due_date");
            Some(Milestone {
                id: m.get("id")?.as_u64()?,
                title: text(m, "title"),
                due: (!due.is_empty()).then_some(due),
            })
        })
        .collect())
}

/// The members a mention does not reach: in a private project, those below Reporter cannot read
/// its merge requests, so GitLab sends them nothing.
pub fn unreached(remote: &WebRemote) -> Result<Vec<String>> {
    let read = |file: &str| -> Result<Value> {
        Ok(match fixture() {
            Some(dir) => match std::fs::read_to_string(dir.join(file)) {
                Ok(text) => serde_json::from_str(&text)?,
                Err(_) => Value::Null,
            },
            None => match file {
                "project.json" => project_raw(remote)?,
                _ => members_raw(remote)?,
            },
        })
    };
    if text(&read("project.json")?, "visibility") != "private" {
        return Ok(Vec::new());
    }
    Ok(below_reporter(&read("members.json")?))
}

/// The usernames in a members list whose access level is under Reporter (20).
pub fn below_reporter(members: &Value) -> Vec<String> {
    members
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            m.get("access_level")
                .and_then(Value::as_u64)
                .is_some_and(|l| l < 20)
        })
        .map(|m| text(m, "username"))
        .filter(|u| !u.is_empty())
        .collect()
}

/// The description template set in the project's settings (GitLab's `merge_requests_template`).
pub fn project_template(remote: &WebRemote) -> Result<Option<String>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join("project.json")) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Null,
        },
        None => project_raw(remote)?,
    };
    let template = text(&value, "merge_requests_template");
    Ok((!template.trim().is_empty()).then_some(template))
}

pub fn parse_details(m: &Value, labels: &Value) -> Details {
    let color_of = |name: &str| {
        labels
            .as_array()
            .into_iter()
            .flatten()
            .find(|l| l.get("name").and_then(Value::as_str) == Some(name))
            .and_then(|l| hex_color(&text(l, "color")))
    };
    Details {
        can_edit: false,
        description: text(m, "description"),
        labels: m
            .get("labels")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|name| Label {
                name: name.to_owned(),
                color: color_of(name),
            })
            .collect(),
        milestone: m.get("milestone").filter(|v| v.is_object()).map(|ms| {
            let due = text(ms, "due_date");
            (text(ms, "title"), (!due.is_empty()).then_some(due))
        }),
        assignees: people(m, "assignees"),
        reviewers: people(m, "reviewers"),
        changes_requested: Vec::new(),
    }
}

/// The names (else usernames) in the list `key` of `m`.
fn people(m: &Value, key: &str) -> Vec<String> {
    m.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|a| match text(a, "name") {
            n if n.is_empty() => text(a, "username"),
            n => n,
        })
        .collect()
}

/// The merge request's newest pipeline; `None` when it has none.
pub fn pipeline(remote: &WebRemote, iid: u64) -> Result<Option<Pipeline>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join(format!("pipeline-{iid}.json"))) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => return Ok(None),
        },
        None => get(
            remote,
            &format!("merge_requests/{iid}/pipelines?per_page=1"),
        )?,
    };
    let Some(mut pipeline) = parse_pipeline(&value) else {
        return Ok(None);
    };
    // While it runs, how far it is: its jobs read (Design round 69 A5).
    if pipeline.status == "running" && pipeline.progress.is_none() && fixture().is_none() {
        let id = pipeline.id;
        if id > 0
            && let Ok(jobs) = get(remote, &format!("pipelines/{id}/jobs?per_page=100"))
        {
            pipeline.progress = parse_progress(&jobs);
        }
    }
    if pipeline.status == "failed" && fixture().is_none() {
        let id = pipeline.id;
        if id > 0
            && let Ok(jobs) = get(remote, &format!("pipelines/{id}/jobs?scope[]=failed"))
        {
            let jobs = parse_failed_jobs(&jobs);
            if !jobs.is_empty() {
                pipeline.failed = jobs;
            }
        }
    }
    Ok(Some(pipeline))
}

/// The pipeline in an API answer (the newest of a list, or one object).
pub fn parse_pipeline(value: &Value) -> Option<Pipeline> {
    let p = match value {
        Value::Array(list) => list.first()?,
        other => other,
    };
    let status = text(p, "status");
    // A fixture lists its jobs; GitLab's answer is read again for them while it runs.
    let progress = (status == "running")
        .then(|| p.get("jobs").and_then(parse_progress))
        .flatten();
    (!status.is_empty()).then(|| Pipeline {
        status,
        id: p.get("id").and_then(Value::as_u64).unwrap_or(0),
        url: text(p, "web_url"),
        updated: epoch(&text(p, "updated_at")),
        // A fixture names them; GitLab's answer is read again for its jobs.
        failed: match (p.get("failed_jobs"), p.get("failed_job")) {
            (Some(jobs), _) => parse_failed_jobs(jobs),
            (None, Some(job)) => parse_failed_jobs(&Value::Array(vec![job.clone()])),
            (None, None) => Vec::new(),
        },
        progress,
    })
}

/// How far a running pipeline is, from its jobs (`pipelines/:id/jobs`).
fn parse_progress(jobs: &Value) -> Option<Progress> {
    let jobs: Vec<(String, String)> = jobs
        .as_array()?
        .iter()
        .map(|j| (text(j, "status"), text(j, "stage")))
        .collect();
    Progress::of_jobs(jobs.iter().map(|(s, t)| (s.as_str(), t.as_str())))
}

fn parse_failed_jobs(jobs: &Value) -> Vec<(String, String)> {
    jobs.as_array()
        .into_iter()
        .flatten()
        .map(|j| (text(j, "name"), text(j, "web_url")))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// The versions (pushes) of a merge request, oldest first.
pub fn versions(remote: &WebRemote, iid: u64) -> Result<Vec<Push>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join(format!("versions-{iid}.json"))) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Array(Vec::new()),
        },
        None => get(remote, &format!("merge_requests/{iid}/versions"))?,
    };
    Ok(parse_versions(&value))
}

/// `https://host`, and the project path with `/` as `%2F`.
fn api(remote: &WebRemote) -> Result<(String, String)> {
    let rest = remote
        .base
        .strip_prefix("https://")
        .or_else(|| remote.base.strip_prefix("http://"))
        .ok_or_else(|| anyhow!("unsupported remote {}", remote.base))?;
    let (host, path) = rest
        .split_once('/')
        .ok_or_else(|| anyhow!("no project in {}", remote.base))?;
    let scheme = if remote.base.starts_with("http://") {
        "http"
    } else {
        "https"
    };
    Ok((format!("{scheme}://{host}"), path.replace('/', "%2F")))
}

pub(crate) fn get(remote: &WebRemote, endpoint: &str) -> Result<Value> {
    request(remote, endpoint, &[])
}

/// One call to the API: a GET, or a POST of `form` fields when there are any.
fn request(remote: &WebRemote, endpoint: &str, form: &[(&str, String)]) -> Result<Value> {
    call(
        remote,
        endpoint,
        if form.is_empty() { "GET" } else { "POST" },
        form,
    )
}

/// One call with any method. An endpoint starting with `/` is under `/api/v4`; any other is under
/// the project.
pub(crate) fn call(
    remote: &WebRemote,
    endpoint: &str,
    method: &str,
    form: &[(&str, String)],
) -> Result<Value> {
    let (host, project) = api(remote)?;
    let url = match endpoint.strip_prefix('/') {
        Some(rest) => format!("{host}/api/v4/{rest}"),
        None => format!("{host}/api/v4/projects/{project}/{endpoint}"),
    };
    send(remote, &url, method, form, None)
}

/// A GraphQL query or mutation; its `errors` come back as an error.
fn graphql(remote: &WebRemote, query: &str, variables: Value) -> Result<Value> {
    let (host, _) = api(remote)?;
    let body = serde_json::json!({ "query": query, "variables": variables }).to_string();
    let value = send(
        remote,
        &format!("{host}/api/graphql"),
        "POST",
        &[],
        Some(&body),
    )?;
    if let Some(first) = value
        .get("errors")
        .and_then(Value::as_array)
        .and_then(|e| e.first())
    {
        bail!("GitLab would not take that: {}", text(first, "message"));
    }
    Ok(value)
}

/// What a 403 says: a token that only reads, or, of a change, what GitLab says of it — the token is good, the change is
/// not let. A read keeps the refused token's words.
fn forbidden(method: &str, body: &str) -> String {
    let said = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    if said["error"].as_str() == Some("insufficient_scope") {
        return format!("{REFUSED}: it may only read");
    }
    match method {
        "GET" => REFUSED.to_owned(),
        _ => format!("GitLab does not let you do that: {}", message(body)),
    }
}

/// What a refused token's call ends with.
const REFUSED: &str = "GitLab refused the token";

/// Sends a request to `url`: form fields, or a JSON body. The CLI's token refused, the CLI is read
/// again once: glab refreshes its own OAuth token, which lasts two hours (#156).
fn send(
    remote: &WebRemote,
    url: &str,
    method: &str,
    form: &[(&str, String)],
    json: Option<&str>,
) -> Result<Value> {
    let (token, from) = source(remote, true).ok_or_else(|| {
        anyhow!("no GitLab token — add one in Settings, or put it in ~/.config/gitlab-token")
    })?;
    let sent = send_with(remote, &token, url, method, form, json);
    match sent {
        Err(e) if e.to_string() == REFUSED && from.contains("CLI") => {
            match crate::connect::cli_again(remote, &token) {
                Some(fresh) => send_with(remote, &fresh, url, method, form, json),
                None => Err(e),
            }
        }
        sent => sent,
    }
}

/// What `endpoint` of the project answers as text (a job's log).
pub(crate) fn read_text(remote: &WebRemote, endpoint: &str) -> Result<String> {
    let (host, project) = api(remote)?;
    let token = token(remote).ok_or_else(|| anyhow!("no GitLab token — add one in Settings"))?;
    // `Authorization` does not go on to the storage a log is kept in.
    let request = http::Request::get(format!("{host}/api/v4/projects/{project}/{endpoint}"))
        .header("Authorization", format!("Bearer {token}"))
        .follow()
        .max_filesize(crate::runs::LOG_BYTES);
    let answer = http::send(&request)?;
    match answer.status {
        _ if answer.ok() => Ok(answer.text().to_string()),
        401 | 403 => bail!(REFUSED),
        404 => bail!("GitLab has no log of this job"),
        other => bail!("GitLab answered {other}"),
    }
}

/// The header `token` goes in: a personal one's own, or `Authorization` for one of a sign-in (OAuth's 64 hex digits, the
/// GitLab CLI's and the browser's), which GitLab does not read from the other.
pub(crate) fn auth(token: &str) -> (&'static str, String) {
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        ("Authorization", format!("Bearer {token}"))
    } else {
        ("PRIVATE-TOKEN", token.to_owned())
    }
}

/// `send` with `token`.
fn send_with(
    remote: &WebRemote,
    token: &str,
    url: &str,
    method: &str,
    form: &[(&str, String)],
    json: Option<&str>,
) -> Result<Value> {
    api(remote)?;
    let mut request = http::Request::get(url)
        .method(method)
        .header(auth(token).0, auth(token).1)
        .form(form);
    if let Some(json) = json {
        request = request
            .header("Content-Type", "application/json")
            .body(json);
    }
    let answer = http::send(&request)?;
    let body = answer.text();
    let body = body.as_str();
    match answer.status {
        // Every 2xx is done or taken: 202 is a rebase GitLab goes on with in the background (#244). Some answer
        // with nothing, or with what is not JSON.
        _ if answer.ok() => {
            if body.trim().is_empty() {
                return Ok(Value::Null);
            }
            match serde_json::from_str::<Value>(body) {
                Ok(value) => {
                    // The people in it, for their pictures.
                    crate::avatars::harvest(&value);
                    Ok(value)
                }
                Err(_) if !matches!(answer.status, 200 | 201) => Ok(Value::Null),
                Err(e) => Err(e.into()),
            }
        }
        401 => bail!(REFUSED),
        403 => bail!("{}", forbidden(method, body)),
        404 => bail!("GitLab does not know this project (or the token cannot see it)"),
        400 | 422 => bail!("GitLab would not take that: {}", message(body)),
        405 | 409 => bail!("GitLab refused it: {}", message(body)),
        other => bail!("GitLab answered {other}"),
    }
}

/// Fetches an upload of the project into `out` through the API (`<secret>/<file>`, as a comment
/// writes it after `/uploads/`): a private project's uploads are behind sign-in, which the address
/// itself does not take a token for. `false` when there is no token, or the host refused or does
/// not have the call (GitLab before 17.4). The token goes as `Authorization`, which curl does not
/// carry on to another host when the upload is redirected to its storage.
pub fn upload(remote: &WebRemote, path: &str, out: &std::path::Path) -> bool {
    // `ARTOO_MR_FIXTURE`: the upload is `<dir>/uploads/<secret>/<file>`, for a description's pictures in a UI check.
    if let Some(dir) = fixture() {
        return std::fs::copy(dir.join("uploads").join(path), out).is_ok();
    }
    let (Ok((host, project)), Some(token)) = (api(remote), token(remote)) else {
        return false;
    };
    let url = format!("{host}/api/v4/projects/{project}/uploads/{path}");
    let request = http::Request::get(url)
        .header("Authorization", format!("Bearer {token}"))
        .output(out.to_path_buf())
        .follow()
        .max_filesize(25_000_000)
        .timeout(20);
    let fetched = http::send(&request).is_ok_and(|r| r.ok());
    if !fetched {
        let _ = std::fs::remove_file(out);
    }
    fetched
}

/// The `message` GitLab sends with an error, as text.
fn message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("message").map(|m| m.to_string()))
        .unwrap_or_else(|| body.chars().take(160).collect())
}

/// `<old>_<new>..<old>_<new>` of the range, for the fixture's record.
fn range_text(place: &Place<'_>) -> String {
    place
        .range
        .map(|(a, b)| {
            let n =
                |l: DiffLine| format!("{}_{}", l.old_line.unwrap_or(0), l.new_line.unwrap_or(0));
            format!(" range {}..{}", n(a), n(b))
        })
        .unwrap_or_default()
}

/// GitLab's `line_range` fields of a comment on several lines of `path`.
fn line_range(path: &str, (start, end): (DiffLine, DiffLine)) -> Vec<(String, String)> {
    let mut form = Vec::new();
    for (end_name, l) in [("start", start), ("end", end)] {
        let key = |k: &str| format!("position[line_range][{end_name}][{k}]");
        let (old, new) = (l.old_line.unwrap_or(0), l.new_line.unwrap_or(0));
        form.push((
            key("line_code"),
            format!("{}_{old}_{new}", crate::links::path_hash(path)),
        ));
        match l.kind {
            LineKind::Added => {
                form.push((key("type"), "new".to_owned()));
                form.push((key("new_line"), new.to_string()));
            }
            LineKind::Removed => {
                form.push((key("type"), "old".to_owned()));
                form.push((key("old_line"), old.to_string()));
            }
            LineKind::Context => {
                form.push((key("old_line"), old.to_string()));
                form.push((key("new_line"), new.to_string()));
            }
        }
    }
    form
}

/// Posts `body` as a new discussion on a line of merge request `iid`, whose head the reviewer sees
/// as `head`, or keeps it pending (`draft`): then the pending comment's id comes back (#150).
/// Refuses when GitLab's head is another commit: the line numbers would not mean the same thing
/// there.
pub fn post_discussion(
    remote: &WebRemote,
    iid: u64,
    head: &str,
    place: &Place<'_>,
    body: &str,
    draft: bool,
) -> Result<Option<u64>> {
    if let Some(dir) = fixture() {
        // UI checks: record what would have been sent.
        record(format!(
            "{iid} {}{} {:?} {:?}{} {body}",
            if draft { "draft " } else { "" },
            place.path,
            place.new_line,
            place.old_line,
            range_text(place)
        ))?;
        return if draft {
            fixture_draft(&dir, iid, place, body).map(Some)
        } else {
            Ok(None)
        };
    }
    let mr = get(remote, &format!("merge_requests/{iid}"))?;
    let refs = mr.get("diff_refs").filter(|r| !r.is_null());
    let sha = |key: &str| refs.map(|r| text(r, key)).unwrap_or_default();
    let (base, theirs, start) = (sha("base_sha"), sha("head_sha"), sha("start_sha"));
    if theirs.is_empty() {
        bail!("GitLab has no diff for this merge request yet");
    }
    if !theirs.starts_with(head) && !head.starts_with(&theirs) {
        bail!(
            "The branch here is not the version on GitLab ({}) — fetch first",
            &theirs[..7.min(theirs.len())]
        );
    }
    let mut form = vec![
        (if draft { "note" } else { "body" }, body.to_owned()),
        ("position[position_type]", "text".to_owned()),
        ("position[base_sha]", base),
        ("position[head_sha]", theirs),
        ("position[start_sha]", start),
        ("position[new_path]", place.path.to_owned()),
        ("position[old_path]", place.old_path.to_owned()),
    ];
    if let Some(n) = place.new_line {
        form.push(("position[new_line]", n.to_string()));
    }
    if let Some(n) = place.old_line {
        form.push(("position[old_line]", n.to_string()));
    }
    let range = place
        .range
        .map(|r| line_range(place.path, r))
        .unwrap_or_default();
    form.extend(range.iter().map(|(k, v)| (k.as_str(), v.clone())));
    let endpoint = if draft { "draft_notes" } else { "discussions" };
    let made = request(remote, &format!("merge_requests/{iid}/{endpoint}"), &form)?;
    Ok(made.get("id").and_then(Value::as_u64).filter(|_| draft))
}

/// A pending comment kept in the fixture's `drafts-<iid>.json`, as GitLab would list it, so the app
/// shows what was written (#150); its id, after the ones there.
fn fixture_draft(dir: &std::path::Path, iid: u64, place: &Place<'_>, body: &str) -> Result<u64> {
    let mut made = 0;
    fixture_drafts(dir, iid, |drafts| {
        made = next_draft(drafts);
        drafts.push(serde_json::json!({
            "id": made,
            "note": body,
            "position": {
                "new_path": place.path,
                "old_path": place.old_path,
                "new_line": place.new_line,
                "old_line": place.old_line,
            },
        }));
    })?;
    Ok(made)
}

/// Opens a merge request from `source` into `target`. The branch must already be on the remote.
pub fn create(
    remote: &WebRemote,
    source: &str,
    target: &str,
    title: &str,
    description: &str,
    options: &NewOptions,
) -> Result<Mr> {
    let NewOptions {
        draft,
        remove_source,
        squash,
        reviewers,
        labels,
        milestone,
    } = options;
    let (draft, remove_source, squash) = (*draft, *remove_source, *squash);
    let title = if draft && !title.to_lowercase().starts_with("draft:") {
        format!("Draft: {title}")
    } else {
        title.to_owned()
    };
    if record(format!(
        "create {source} {target} {draft} {remove_source} {squash} r={} l={} m={} {title}",
        reviewers.join(","),
        labels.join(","),
        milestone.map(|m| m.to_string()).unwrap_or_default()
    ))? {
        return Ok(Mr {
            iid: 999,
            title,
            author: "You".to_owned(),
            source: source.to_owned(),
            target: target.to_owned(),
            url: String::new(),
            updated: 0,
            created: 0,
            head: String::new(),
            comments: 0,
            draft,
            author_login: String::new(),
            reviewers: Vec::new(),
            description: String::new(),
            ..Default::default()
        });
    }
    let value = request(
        remote,
        "merge_requests",
        &[
            ("source_branch", source.to_owned()),
            ("target_branch", target.to_owned()),
            ("title", title),
            ("description", description.to_owned()),
            ("remove_source_branch", remove_source.to_string()),
            ("squash", squash.to_string()),
            ("labels", labels.join(",")),
        ]
        .into_iter()
        .chain(milestone.map(|id| ("milestone_id", id.to_string())))
        .chain(
            user_ids(remote, reviewers)
                .into_iter()
                .map(|id| ("reviewer_ids[]", id)),
        )
        .collect::<Vec<_>>(),
    )?;
    parse_mrs(&Value::Array(vec![value]))
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("GitLab answered without a merge request"))
}

/// GitLab's ids of the users named, as the API wants reviewers; a name it does not know is left out.
fn user_ids(remote: &WebRemote, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter_map(|name| {
            let users = get(remote, &format!("/users?username={name}")).ok()?;
            users.get(0)?.get("id")?.as_u64().map(|id| id.to_string())
        })
        .collect()
}

/// Marks a discussion resolved or open again.
pub fn resolve(remote: &WebRemote, iid: u64, discussion: &str, resolved: bool) -> Result<()> {
    if record(format!("resolve {iid} {discussion} {resolved}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/discussions/{discussion}"),
        "PUT",
        &[("resolved", resolved.to_string())],
    )?;
    Ok(())
}

/// Adds a reply to a discussion.
pub fn reply(remote: &WebRemote, iid: u64, discussion: &str, body: &str) -> Result<()> {
    if record(format!("reply {iid} {discussion} {body}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/discussions/{discussion}/notes"),
        "POST",
        &[("body", body.to_owned())],
    )?;
    Ok(())
}

/// Changes the text of one's own note `note` in discussion `discussion` of request `iid`.
pub fn edit_note(
    remote: &WebRemote,
    iid: u64,
    discussion: &str,
    note: u64,
    body: &str,
) -> Result<()> {
    if record(format!("edit {iid} {note} {body}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/discussions/{discussion}/notes/{note}"),
        "PUT",
        &[("body", body.to_owned())],
    )?;
    Ok(())
}

/// Deletes one's own note `note` of discussion `discussion` on request `iid` (#76).
pub fn delete_note(remote: &WebRemote, iid: u64, discussion: &str, note: u64) -> Result<()> {
    if record(format!("delete-note {iid} {note}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/discussions/{discussion}/notes/{note}"),
        "DELETE",
        &[],
    )?;
    Ok(())
}

/// `group/project` of a remote.
fn project_path(remote: &WebRemote) -> Option<String> {
    remote
        .base
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .map(|(_, path)| path.to_owned())
}

/// The token's username (`ARTOO_MR_FIXTURE`: `user.json`, else "you").
pub fn username(remote: &WebRemote) -> Result<String> {
    let user = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join("user.json")) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => return Ok("you".to_owned()),
        },
        None => crate::kept::of(&remote.base, "user", || call(remote, "/user", "GET", &[]))?,
    };
    Ok(text(&user, "username"))
}

/// The user's pending to-dos on merge requests of this project, newest first.
pub fn todos(remote: &WebRemote) -> Result<Vec<Todo>> {
    todos_all(remote).map(|(list, _)| list)
}

/// A page of to-dos, and how many pages are followed.
const TODOS_PAGE: usize = 100;
const TODOS_PAGES: usize = 5;

/// The to-dos over up to `TODOS_PAGES` pages; false when the last page read was still full.
pub fn todos_all(remote: &WebRemote) -> Result<(Vec<Todo>, bool)> {
    let project = project_path(remote).unwrap_or_default();
    if let Some(dir) = fixture() {
        let value = match std::fs::read_to_string(dir.join("todos.json")) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Array(Vec::new()),
        };
        return Ok((parse_todos(&value, &project), true));
    }
    // The to-dos are the account's, not the project's: read once per host for every tab, 60 s (audit step 11), and
    // each tab takes its project's out of them.
    let host = crate::kept::host_of(&remote.base);
    let raw = crate::kept::within(&host, "todos", crate::kept::TODOS_TTL, || {
        let mut items = Vec::new();
        for page in 1..=TODOS_PAGES {
            let value = call(
                remote,
                &format!(
                    "/todos?state=pending&type=MergeRequest&per_page={TODOS_PAGE}&page={page}"
                ),
                "GET",
                &[],
            )?;
            let got = value.as_array().map_or(0, Vec::len);
            items.extend(value.as_array().cloned().unwrap_or_default());
            if got < TODOS_PAGE {
                return Ok(serde_json::json!({ "items": items, "all": true }));
            }
        }
        Ok(serde_json::json!({ "items": items, "all": false }))
    })?;
    let all = raw["all"].as_bool().unwrap_or(false);
    Ok((parse_todos(&raw["items"], &project), all))
}

pub fn parse_todos(value: &Value, project: &str) -> Vec<Todo> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| {
            t.get("project")
                .is_some_and(|p| text(p, "path_with_namespace") == project)
        })
        .filter_map(|t| {
            let target = t.get("target")?;
            Some(Todo {
                id: t.get("id")?.as_u64()?,
                action: text(t, "action_name"),
                iid: target.get("iid")?.as_u64()?,
                title: text(target, "title"),
                author: name(t),
                body: text(t, "body"),
                url: text(t, "target_url"),
                created: epoch(&text(t, "created_at")),
            })
        })
        .collect()
}

/// Marks to-do `id` done on GitLab.
pub fn mark_todo_done(remote: &WebRemote, id: u64) -> Result<()> {
    if record(format!("todo-done {id}"))? {
        return Ok(());
    }
    call(remote, &format!("/todos/{id}/mark_as_done"), "POST", &[])?;
    crate::kept::drop_of(&crate::kept::host_of(&remote.base), "todos");
    Ok(())
}

/// Who approved request `iid`, and whether the token's user did or may.
pub fn approvals(remote: &WebRemote, iid: u64) -> Result<Approvals> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join(format!("approvals-{iid}.json"))) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => return Ok(Approvals::default()),
        },
        None => get(remote, &format!("merge_requests/{iid}/approvals"))?,
    };
    let mut approvals = parse_approvals(&value);
    if !approvals.by.is_empty() {
        // GitLab's approvals say who, not when: the system note "approved this merge request" does.
        let notes = match fixture() {
            Some(dir) => std::fs::read_to_string(dir.join(format!("notes-{iid}.json")))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(Value::Null),
            None => get(
                remote,
                &format!("merge_requests/{iid}/notes?sort=desc&order_by=created_at&per_page=100"),
            )
            .unwrap_or(Value::Null),
        };
        if approvals.mine {
            approvals.mine_at = login(remote).and_then(|me| approved_at(&notes, &me));
        }
        approvals.at = (value["approved_by"].as_array().into_iter().flatten())
            .filter_map(|a| a.get("user"))
            .map(|user| approved_at(&notes, &text(user, "username")).unwrap_or(0))
            .collect();
    }
    Ok(approvals)
}

/// The token's user's username on `remote`, asked once a run.
fn login(remote: &WebRemote) -> Option<String> {
    static KNOWN: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, me)) = KNOWN
        .lock()
        .ok()?
        .iter()
        .find(|(base, _)| *base == remote.base)
    {
        return Some(me.clone());
    }
    let me = username(remote).ok().filter(|m| !m.is_empty())?;
    KNOWN.lock().ok()?.push((remote.base.clone(), me.clone()));
    Some(me)
}

/// When `me` last approved, of a request's `notes` (newest first): the latest "approved this merge request" of
/// theirs, unless an "unapproved" came after it.
pub fn approved_at(notes: &Value, me: &str) -> Option<i64> {
    notes
        .as_array()?
        .iter()
        .filter(|n| n.get("system").and_then(Value::as_bool) == Some(true))
        .filter(|n| n["author"]["username"].as_str() == Some(me))
        .find_map(|n| match n["body"].as_str()?.trim() {
            "approved this merge request" => Some(Some(epoch(&text(n, "created_at")))),
            "unapproved this merge request" => Some(None),
            _ => None,
        })
        .flatten()
}

pub fn parse_approvals(value: &Value) -> Approvals {
    let count = |key: &str| value.get(key).and_then(Value::as_u64).unwrap_or(0) as u32;
    let flag = |key: &str| value.get(key).and_then(Value::as_bool).unwrap_or(false);
    Approvals {
        by: value
            .get("approved_by")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| a.get("user"))
            .map(|user| match text(user, "name") {
                n if n.is_empty() => text(user, "username"),
                n => n,
            })
            .collect(),
        at: Vec::new(),
        required: count("approvals_required"),
        left: count("approvals_left"),
        mine: flag("user_has_approved"),
        mine_at: None,
        can: flag("user_can_approve"),
    }
}

/// Asks `login`, who reviewed request `iid` before, to review it again: GitLab has it in GraphQL alone.
pub fn ask_again(remote: &WebRemote, iid: u64, login: &str) -> Result<()> {
    if record(format!("ask again {iid} {login}"))? {
        return Ok(());
    }
    let user = (user_ids(remote, &[login.to_owned()]).pop())
        .ok_or_else(|| anyhow!("GitLab does not know @{login}"))?;
    let (_, path) = api(remote)?;
    let answer = graphql(
        remote,
        "mutation($path: ID!, $iid: String!, $user: UserID!) {
          mergeRequestReviewerRereview(input: { projectPath: $path, iid: $iid, userId: $user }) { errors }
        }",
        serde_json::json!({
            "path": path.replace("%2F", "/"),
            "iid": iid.to_string(),
            "user": format!("gid://gitlab/User/{user}"),
        }),
    )?;
    match answer["mergeRequestReviewerRereview"]["errors"][0].as_str() {
        Some(why) => bail!("GitLab refused it: {why}"),
        None => Ok(()),
    }
}

/// Approves request `iid` as of `head`: GitLab refuses when its head moved on since.
pub fn approve(remote: &WebRemote, iid: u64, head: &str) -> Result<()> {
    if record(format!("approve {iid} {head}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/approve"),
        "POST",
        &[("sha", head.to_owned())],
    )?;
    Ok(())
}

/// What GitLab says of merging request `iid` (#164): its status, the project's rules and its
/// defaults. The fixture's are `merge-<iid>.json` and `project.json`.
pub fn merge_state(remote: &WebRemote, iid: u64) -> Result<MergeState> {
    let (request, project) = match fixture() {
        Some(dir) => {
            let read = |name: &str| {
                std::fs::read_to_string(dir.join(name))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or(Value::Null)
            };
            (read(&format!("merge-{iid}.json")), read("project.json"))
        }
        None => {
            let (_, project) = api(remote)?;
            (
                get(
                    remote,
                    &format!(
                        "merge_requests/{iid}?include_diverged_commits_count=true&include_rebase_in_progress=true"
                    ),
                )?,
                get(remote, &format!("/projects/{project}"))?,
            )
        }
    };
    Ok(parse_merge_state(&request, &project))
}

pub fn parse_merge_state(m: &Value, project: &Value) -> MergeState {
    use artoo_hosts_api::{MergeState, Squash};
    let flag = |v: &Value, key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    // A GitLab before 15.6 says only `merge_status`.
    let status = match text(m, "detailed_merge_status") {
        s if !s.is_empty() => s,
        _ => match text(m, "merge_status").as_str() {
            "can_be_merged" => "mergeable".to_owned(),
            "cannot_be_merged" => "conflict".to_owned(),
            "cannot_be_merged_recheck" => "checking".to_owned(),
            other => other.to_owned(),
        },
    };
    MergeState {
        github: false,
        status,
        can: m
            .get("user")
            .and_then(|u| u.get("can_merge"))
            .and_then(Value::as_bool)
            .unwrap_or(true),
        conflicts: flag(m, "has_conflicts"),
        behind: m
            .get("diverged_commits_count")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
        pipeline_must_pass: flag(project, "only_allow_merge_if_pipeline_succeeds"),
        discussions_must_resolve: flag(project, "only_allow_merge_if_all_discussions_are_resolved"),
        auto_set: flag(m, "merge_when_pipeline_succeeds"),
        auto_allowed: true,
        squash: match text(project, "squash_option").as_str() {
            "always" => Squash::Always,
            "never" => Squash::Never,
            "default_on" => Squash::Choose(true),
            _ => Squash::Choose(flag(m, "squash")),
        },
        delete_branch: flag(m, "force_remove_source_branch")
            || m.get("should_remove_source_branch")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| flag(project, "remove_source_branch_after_merge")),
        deletes_itself: false,
        methods: Vec::new(),
        node: String::new(),
        rebasing: flag(m, "rebase_in_progress"),
        merge_error: text(m, "merge_error"),
    }
}

/// Merges request `iid` as of the head that was reviewed (#164): GitLab refuses when the branch
/// moved on since. Or sets it to merge when the pipeline succeeds.
pub fn merge(remote: &WebRemote, iid: u64, m: &artoo_hosts_api::Merge) -> Result<()> {
    if record(format!(
        "merge {iid} {} squash={} delete={} auto={} {}",
        m.sha,
        m.squash,
        m.delete_branch,
        m.when_pipeline_succeeds,
        m.message.lines().next().unwrap_or_default()
    ))? {
        return Ok(());
    }
    let mut form = vec![
        ("sha", m.sha.clone()),
        ("squash", m.squash.to_string()),
        ("should_remove_source_branch", m.delete_branch.to_string()),
    ];
    if !m.message.trim().is_empty() {
        let key = match m.squash {
            true => "squash_commit_message",
            false => "merge_commit_message",
        };
        form.push((key, m.message.clone()));
    }
    // `auto_merge` from GitLab 17.11; the older word for the ones before.
    if m.when_pipeline_succeeds {
        form.push(("merge_when_pipeline_succeeds", "true".into()));
        form.push(("auto_merge", "true".into()));
    }
    call(remote, &format!("merge_requests/{iid}/merge"), "PUT", &form)?;
    Ok(())
}

/// Request `iid` no longer merges when its pipeline succeeds.
pub fn cancel_auto_merge(remote: &WebRemote, iid: u64) -> Result<()> {
    if record(format!("cancel-auto-merge {iid}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/cancel_merge_when_pipeline_succeeds"),
        "POST",
        &[],
    )?;
    Ok(())
}

/// Revert or Cherry-pick… on a merged request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Undo {
    Revert,
    CherryPick,
}

/// Revert or Cherry-pick… as GitLab's own dialogs make them with "Start a new merge request": branch `revert-<sha>` or
/// `cherry-pick-<sha>` off `from` (`-2`, `-3` … when the name is taken), `commits` reverted or picked onto it by GitLab
/// one after another in their order (a merge commit against its first parent), the last one's SHA in the name; the
/// branch is deleted again when one of them does not apply. Its name.
pub fn undo_on_branch(
    remote: &WebRemote,
    undo: Undo,
    commits: &[&str],
    from: &str,
) -> Result<String> {
    let last = commits.last().context("No commit to make again")?;
    let short = &last[..last.len().min(8)];
    let (stem, call_name) = match undo {
        Undo::Revert => (format!("revert-{short}"), "revert"),
        Undo::CherryPick => (format!("cherry-pick-{short}"), "cherry_pick"),
    };
    if record(format!("{call_name} {} {from}", commits.join(" ")))? {
        return Ok(stem);
    }
    let mut name = stem.clone();
    for n in 2.. {
        let made = call(
            remote,
            "repository/branches",
            "POST",
            &[("branch", name.clone()), ("ref", from.to_owned())],
        );
        match made {
            Ok(_) => break,
            Err(e) if n < 6 && e.to_string().to_lowercase().contains("already exists") => {
                name = format!("{stem}-{n}");
            }
            Err(e) => return Err(e),
        }
    }
    let done = commits.iter().try_for_each(|commit| {
        call(
            remote,
            &format!("repository/commits/{commit}/{call_name}"),
            "POST",
            &[("branch", name.clone())],
        )
        .map(drop)
    });
    if let Err(e) = done {
        let _ = call(
            remote,
            &format!("repository/branches/{name}"),
            "DELETE",
            &[],
        );
        return Err(e);
    }
    Ok(name)
}

/// GitLab puts the request's commits on top of its target, in the background: it answers 202 and the request says
/// `rebase_in_progress` until it is done (#244). The pipeline runs again, unless `skip_ci` (#245).
pub fn rebase(remote: &WebRemote, iid: u64, skip_ci: bool) -> Result<()> {
    let line = match skip_ci {
        true => format!("rebase {iid} skip_ci"),
        false => format!("rebase {iid}"),
    };
    if record(line)? {
        return Ok(());
    }
    let form = match skip_ci {
        true => vec![("skip_ci", "true".to_owned())],
        false => Vec::new(),
    };
    call(
        remote,
        &format!("merge_requests/{iid}/rebase"),
        "PUT",
        &form,
    )?;
    Ok(())
}

/// Takes one's approval of request `iid` back.
pub fn unapprove(remote: &WebRemote, iid: u64) -> Result<()> {
    if record(format!("unapprove {iid}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/unapprove"),
        "POST",
        &[],
    )?;
    Ok(())
}

/// A comment on request `iid` as a whole (a review's summary).
pub fn comment(remote: &WebRemote, iid: u64, body: &str) -> Result<()> {
    if record(format!("note {iid} {body}"))? {
        return Ok(());
    }
    request(
        remote,
        &format!("merge_requests/{iid}/notes"),
        &[("body", body.to_owned())],
    )?;
    Ok(())
}

/// File `path` uploaded to the project for a comment (#214): GitLab's `POST /projects/:id/uploads`, as a form, its
/// progress read off curl's bar as it goes. The Markdown GitLab gives for it (`![shot.png](/uploads/…/shot.png)`),
/// which the image viewer (#211) reads.
pub fn upload_file(
    remote: &WebRemote,
    path: &std::path::Path,
    progress: &(dyn Fn(f32) + Send + Sync),
) -> Result<String> {
    let name = (path.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    if record(format!("upload {name}"))? {
        progress(1.);
        return Ok(format!("![{name}](/uploads/fixture/{name})"));
    }
    let (host, project) = api(remote)?;
    let (token, _) = source(remote, true).ok_or_else(|| {
        anyhow!("no GitLab token — add one in Settings, or put it in ~/.config/gitlab-token")
    })?;
    let request = http::Request::get(format!("{host}/api/v4/projects/{project}/uploads"))
        .method("POST")
        .header(auth(&token).0, auth(&token).1)
        .upload("file", path.to_path_buf())
        .timeout(300);
    let answer = http::send_with_progress(&request, &|p| progress(p))?;
    let body = answer.text();
    let body = body.as_str();
    match answer.status {
        _ if answer.ok() => {
            let value: Value = serde_json::from_str(body)?;
            let markdown = text(&value, "markdown");
            if markdown.is_empty() {
                bail!("GitLab gave no link for the file");
            }
            progress(1.);
            Ok(markdown)
        }
        401 | 403 => bail!(REFUSED),
        413 => bail!("GitLab refused it: the file is too large"),
        400 | 422 => bail!("GitLab would not take that: {}", message(body)),
        other => bail!("GitLab answered {other}"),
    }
}

/// Marks the token's user as asking for changes on request `iid` (GitLab 17 and later; an older
/// one answers with an error that says so).
pub fn request_changes(remote: &WebRemote, iid: u64) -> Result<()> {
    if record(format!("request-changes {iid}"))? {
        return Ok(());
    }
    let user = call(remote, "/user", "GET", &[])?;
    let id = user
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| anyhow!("GitLab did not say who the token belongs to"))?;
    let project = project_path(remote).ok_or_else(|| anyhow!("no project in {}", remote.base))?;
    let answer = graphql(
        remote,
        "mutation($project: ID!, $iid: String!, $user: UserID!) { \
         mergeRequestUpdateReviewerState(input: { projectPath: $project, iid: $iid, \
         userId: $user, state: REQUESTED_CHANGES }) { errors } }",
        serde_json::json!({
            "project": project,
            "iid": iid.to_string(),
            "user": format!("gid://gitlab/User/{id}"),
        }),
    )?;
    let errors = &answer["data"]["mergeRequestUpdateReviewerState"]["errors"];
    if let Some(first) = errors.as_array().and_then(|e| e.first()) {
        bail!(
            "GitLab would not take that: {}",
            first.as_str().unwrap_or("error")
        );
    }
    Ok(())
}

/// Submits a review of request `iid` (whose head the reviewer sees as `head`): one's pending
/// comments when there are, the summary, the verdict, as three calls. `approved` says the reviewer
/// approved already, so approving again is skipped.
pub fn submit(
    remote: &WebRemote,
    iid: u64,
    head: &str,
    drafts: bool,
    summary: &str,
    verdict: Verdict,
    approved: bool,
) -> Result<()> {
    if drafts {
        publish_drafts(remote, iid)?;
    }
    if !summary.is_empty() {
        comment(remote, iid, summary)?;
    }
    match verdict {
        Verdict::Approve if !approved => approve(remote, iid, head),
        Verdict::RequestChanges => request_changes(remote, iid),
        _ => Ok(()),
    }
}

/// The author's own unpublished comments on a request.
pub fn drafts(remote: &WebRemote, iid: u64) -> Result<Vec<Draft>> {
    let value = match fixture() {
        Some(dir) => match std::fs::read_to_string(dir.join(format!("drafts-{iid}.json"))) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(_) => Value::Array(Vec::new()),
        },
        None => get(remote, &format!("merge_requests/{iid}/draft_notes"))?,
    };
    Ok(parse_drafts(&value))
}

/// Publishes every draft of the request at once: the review is submitted.
pub fn publish_drafts(remote: &WebRemote, iid: u64) -> Result<()> {
    if record(format!("publish {iid}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/draft_notes/bulk_publish"),
        "POST",
        &[],
    )?;
    Ok(())
}

/// Publishes draft `id` of the request alone: it becomes a discussion, the others stay pending
/// (#138).
pub fn publish_draft(remote: &WebRemote, iid: u64, id: u64) -> Result<()> {
    if record(format!("publish-draft {iid} {id}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/draft_notes/{id}/publish"),
        "PUT",
        &[],
    )?;
    Ok(())
}

pub fn delete_draft(remote: &WebRemote, iid: u64, id: u64) -> Result<()> {
    if record(format!("delete-draft {iid} {id}"))? {
        return Ok(());
    }
    call(
        remote,
        &format!("merge_requests/{iid}/draft_notes/{id}"),
        "DELETE",
        &[],
    )?;
    Ok(())
}

/// A pending reply in discussion `discussion`, sent with the review (#200); in the fixture, kept in its
/// `drafts-<iid>.json` as GitLab would list it.
pub fn reply_draft(remote: &WebRemote, iid: u64, discussion: &str, body: &str) -> Result<()> {
    if let Some(dir) = fixture() {
        record(format!("reply-draft {iid} {discussion} {body}"))?;
        return fixture_drafts(&dir, iid, |drafts| {
            let id = next_draft(drafts);
            drafts.push(serde_json::json!({ "id": id, "note": body, "discussion_id": discussion }));
        });
    }
    call(
        remote,
        &format!("merge_requests/{iid}/draft_notes"),
        "POST",
        &[
            ("note", body.to_owned()),
            ("in_reply_to_discussion_id", discussion.to_owned()),
        ],
    )?;
    Ok(())
}

/// A pending comment on the request as a whole, sent with the review (#241); in the fixture, kept in its
/// `drafts-<iid>.json` as GitLab would list it.
pub fn comment_draft(remote: &WebRemote, iid: u64, body: &str) -> Result<()> {
    if let Some(dir) = fixture() {
        record(format!("comment-draft {iid} {body}"))?;
        return fixture_drafts(&dir, iid, |drafts| {
            let id = next_draft(drafts);
            drafts.push(serde_json::json!({ "id": id, "note": body }));
        });
    }
    call(
        remote,
        &format!("merge_requests/{iid}/draft_notes"),
        "POST",
        &[("note", body.to_owned())],
    )?;
    Ok(())
}

/// Pending comment `id` written again (#200).
pub fn edit_draft(remote: &WebRemote, iid: u64, id: u64, body: &str) -> Result<()> {
    if let Some(dir) = fixture() {
        record(format!("edit-draft {iid} {id} {body}"))?;
        return fixture_drafts(&dir, iid, |drafts| {
            for d in drafts.iter_mut() {
                if d.get("id").and_then(Value::as_u64) == Some(id) {
                    d["note"] = Value::String(body.to_owned());
                }
            }
        });
    }
    call(
        remote,
        &format!("merge_requests/{iid}/draft_notes/{id}"),
        "PUT",
        &[("note", body.to_owned())],
    )?;
    Ok(())
}

/// The fixture's pending comments of request `iid` changed by `change`, and written back.
fn fixture_drafts(
    dir: &std::path::Path,
    iid: u64,
    change: impl FnOnce(&mut Vec<Value>),
) -> Result<()> {
    let file = dir.join(format!("drafts-{iid}.json"));
    let mut drafts: Vec<Value> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    change(&mut drafts);
    std::fs::write(file, serde_json::to_string_pretty(&drafts)?)?;
    Ok(())
}

/// The id a new pending comment of the fixture takes, after the ones there.
fn next_draft(drafts: &[Value]) -> u64 {
    drafts
        .iter()
        .filter_map(|d| d.get("id").and_then(Value::as_u64))
        .max()
        .unwrap_or(9000)
        + 1
}

pub fn parse_drafts(value: &Value) -> Vec<Draft> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let position = d.get("position").filter(|p| !p.is_null());
            let line = |key: &str| {
                position
                    .and_then(|p| p.get(key))
                    .and_then(Value::as_u64)
                    .map(|n| n as u32)
            };
            Some(Draft {
                id: d.get("id")?.as_u64()?,
                body: text(d, "note"),
                path: position
                    .map(|p| {
                        let new = text(p, "new_path");
                        if new.is_empty() {
                            text(p, "old_path")
                        } else {
                            new
                        }
                    })
                    .filter(|p| !p.is_empty()),
                new_line: line("new_line"),
                old_line: line("old_line"),
                reply_to: d
                    .get("discussion_id")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned),
            })
        })
        .collect()
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn name(value: &Value) -> String {
    let who = value.get("author").unwrap_or(&Value::Null);
    let name = text(who, "name");
    if name.is_empty() {
        text(who, "username")
    } else {
        name
    }
}

pub fn parse_mrs(value: &Value) -> Vec<Mr> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            // Each reviewer's username and, beside it, the name GitLab gives (#189).
            let (reviewers, reviewer_names) = m
                .get("reviewers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|r| (text(r, "username"), text(r, "name")))
                .filter(|(u, _)| !u.is_empty())
                .unzip();
            Some(Mr {
                iid: m.get("iid")?.as_u64()?,
                title: text(m, "title"),
                author: name(m),
                source: text(m, "source_branch"),
                target: text(m, "target_branch"),
                url: text(m, "web_url"),
                updated: epoch(&text(m, "updated_at")),
                created: epoch(&text(m, "created_at")),
                head: text(m, "sha"),
                comments: m
                    .get("user_notes_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize,
                draft: m
                    .get("draft")
                    .or_else(|| m.get("work_in_progress"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                author_login: text(m.get("author").unwrap_or(&Value::Null), "username"),
                reviewers,
                reviewer_names,
                description: text(m, "description"),
                state: match m.get("state").and_then(Value::as_str) {
                    Some("merged") => MrState::Merged,
                    Some("closed" | "locked") => MrState::Closed,
                    _ => MrState::Opened,
                },
                merged_with: ["merge_commit_sha", "squash_commit_sha"]
                    .iter()
                    .find_map(|k| m.get(*k).and_then(Value::as_str))
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
                merged_at: epoch(&text(m, "merged_at")),
                merged_by: ["merge_user", "merged_by"]
                    .iter()
                    .filter_map(|k| m.get(*k))
                    .map(|u| text(u, "name"))
                    .find(|n| !n.is_empty()),
                conflicts: m
                    .get("has_conflicts")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                fork: (m.get("source_project_id").and_then(Value::as_u64))
                    .zip(m.get("target_project_id").and_then(Value::as_u64))
                    .is_some_and(|(from, into)| from != into),
            })
        })
        .collect()
}

/// GitLab lists versions newest first; here they come oldest first.
pub fn parse_versions(value: &Value) -> Vec<Push> {
    let mut out: Vec<Push> = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let head = text(v, "head_commit_sha");
            (!head.is_empty()).then(|| Push {
                id: v["id"].as_u64().unwrap_or(0),
                head,
                base: text(v, "base_commit_sha"),
                created: epoch(&text(v, "created_at")),
            })
        })
        .collect();
    out.reverse();
    out
}

/// Whether note `n` was changed after it was written (#199): its `updated_at` later than its `created_at`, unless
/// that was the discussion resolved, which moves it too.
fn edited(n: &Value) -> bool {
    let (created, updated) = (epoch(&text(n, "created_at")), epoch(&text(n, "updated_at")));
    let resolved = Some(text(n, "resolved_at"))
        .filter(|t| !t.is_empty())
        .map(|t| epoch(&t));
    updated > created + 1 && resolved.is_none_or(|r| (updated - r).abs() > 2)
}

pub fn parse_threads(value: &Value) -> Vec<Thread> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let raw = d.get("notes")?.as_array()?;
            let notes: Vec<&Value> = raw
                .iter()
                .filter(|n| n.get("system").and_then(Value::as_bool) != Some(true))
                .collect();
            let first = notes.first()?;
            let position = first.get("position").filter(|p| !p.is_null());
            let line = |key: &str| {
                position
                    .and_then(|p| p.get(key))
                    .and_then(Value::as_u64)
                    .map(|n| n as u32)
            };
            let resolvable: Vec<bool> = notes
                .iter()
                .filter(|n| n.get("resolvable").and_then(Value::as_bool) == Some(true))
                .map(|n| n.get("resolved").and_then(Value::as_bool) == Some(true))
                .collect();
            Some(Thread {
                id: text(d, "id"),
                resolvable: !resolvable.is_empty(),
                notes: notes
                    .iter()
                    .map(|n| Note {
                        id: n.get("id").and_then(Value::as_u64).unwrap_or(0),
                        author: name(n),
                        login: text(n.get("author").unwrap_or(&Value::Null), "username"),
                        body: text(n, "body"),
                        created: epoch(&text(n, "created_at")),
                        edited: edited(n),
                    })
                    .collect(),
                path: position
                    .map(|p| {
                        let new = text(p, "new_path");
                        if new.is_empty() {
                            text(p, "old_path")
                        } else {
                            new
                        }
                    })
                    .filter(|p| !p.is_empty()),
                new_line: line("new_line"),
                old_line: line("old_line"),
                resolved: !resolvable.is_empty() && resolvable.iter().all(|r| *r),
                // The last note resolved says who closed the discussion.
                resolved_by: notes
                    .iter()
                    .rev()
                    .find_map(|n| n.get("resolved_by").filter(|b| !b.is_null()))
                    .map(|b| (text(b, "name"), text(b, "username"))),
                resolved_at: notes
                    .iter()
                    .map(|n| epoch(&text(n, "resolved_at")))
                    .max()
                    .unwrap_or(0),
                commit: position
                    .map(|p| text(p, "head_sha"))
                    .filter(|s| !s.is_empty()),
                outdated: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::TEST_FIXTURE;
    use serde_json::json;

    #[test]
    fn a_change_that_is_not_let_does_not_blame_the_token() {
        let not_let = r#"{"message":"403 Forbidden"}"#;
        assert_eq!(forbidden("GET", not_let), REFUSED);
        let said = forbidden("POST", not_let);
        assert!(
            !said.contains("token") && said.contains("403 Forbidden"),
            "{said}"
        );
        let reads = r#"{"error":"insufficient_scope","scope":"api"}"#;
        assert!(forbidden("PUT", reads).ends_with("it may only read"));
    }

    #[test]
    fn only_reviewers_who_requested_changes_are_named() {
        let states = json!([
            { "user": { "username": "ember", "name": "Ember Lind" }, "state": "requested_changes" },
            { "user": { "username": "kestrel", "name": "" }, "state": "requested_changes" },
            { "user": { "username": "juniper", "name": "Juniper Hale" }, "state": "approved" },
            { "user": { "username": "wren", "name": "Wren" }, "state": "unreviewed" }
        ]);
        assert_eq!(changes_requested(&states), ["Ember Lind", "kestrel"]);
        assert!(changes_requested(&Value::Null).is_empty());
    }

    #[test]
    fn a_request_says_its_state_and_what_it_was_merged_as() {
        let mrs = parse_mrs(&json!([
            { "iid": 1, "state": "opened", "merge_commit_sha": null },
            { "iid": 2, "state": "merged", "merge_commit_sha": "abc", "squash_commit_sha": "def" },
            { "iid": 3, "state": "merged", "merge_commit_sha": null, "squash_commit_sha": "def" },
            { "iid": 4, "state": "closed" },
            { "iid": 5, "state": "locked" }
        ]));
        let got: Vec<_> = mrs
            .iter()
            .map(|m| (m.iid, m.state, m.merged_with.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                (1, MrState::Opened, None),
                (2, MrState::Merged, Some("abc")),
                (3, MrState::Merged, Some("def")),
                (4, MrState::Closed, None),
                (5, MrState::Closed, None),
            ]
        );
    }

    #[test]
    fn a_requests_size_is_read_from_graphql() {
        let mr = json!({ "commitCount": 3, "diffStatsSummary": { "additions": 120, "deletions": 34, "fileCount": 7 } });
        assert_eq!(parse_size(&mr), Some((7, 120, 34, 3)));
        let empty = json!({ "commitCount": 1, "diffStatsSummary": { "additions": 0, "deletions": 0, "fileCount": 0 } });
        assert_eq!(parse_size(&empty), None);
        assert_eq!(parse_size(&Value::Null), None);
    }

    #[test]
    fn a_reviewer_keeps_the_name_gitlab_gives() {
        let mrs = parse_mrs(&json!([{ "iid": 1, "reviewers": [
            { "username": "ember", "name": "Ember Lind" },
            { "username": "", "name": "Nobody" },
            { "username": "kestrel", "name": "" }
        ] }]));
        let m = &mrs[0];
        assert_eq!(m.reviewers, ["ember", "kestrel"]);
        assert_eq!(m.reviewer_name("ember"), Some("Ember Lind"));
        assert_eq!(m.reviewer_name("kestrel"), None);
    }

    #[test]
    fn only_guests_and_below_go_unreached() {
        let members = json!([
            { "username": "wren", "access_level": 10 },
            { "username": "ember", "access_level": 30 },
            { "username": "kestrel" }
        ]);
        assert_eq!(below_reporter(&members), ["wren"]);
    }

    #[test]
    fn a_pipeline_is_read_from_a_list_or_an_object() {
        let list = json!([{"id": 9, "status": "failed", "web_url": "https://g/p/9", "updated_at": "2026-10-08T00:00:00Z"}, {"id": 8, "status": "success"}]);
        let p = parse_pipeline(&list).expect("a pipeline");
        assert_eq!(
            (p.status.as_str(), p.url.as_str()),
            ("failed", "https://g/p/9")
        );
        let one = json!({"status": "failed", "web_url": "u", "failed_job": {"name": "test:unit", "web_url": "j"}});
        assert_eq!(
            parse_pipeline(&one).map(|p| p.failed),
            Some(vec![("test:unit".to_owned(), "j".to_owned())])
        );
        let two = json!({"status": "failed", "failed_jobs": [{"name": "lint", "web_url": "a"}, {"name": "test", "web_url": "b"}]});
        assert_eq!(parse_pipeline(&two).map(|p| p.failed.len()), Some(2));
        // A running one's jobs say how far it is (Design round 69 A5); a finished one's say nothing.
        let jobs = json!([{"stage": "build", "status": "success"}, {"stage": "test", "status": "running"}]);
        let running = json!({"status": "running", "jobs": jobs});
        assert_eq!(
            parse_pipeline(&running)
                .and_then(|p| p.progress)
                .map(|g| (g.done, g.total, g.now)),
            Some((1, 2, "test".to_owned()))
        );
        let passed = json!({"status": "success", "jobs": jobs});
        assert_eq!(parse_pipeline(&passed).and_then(|p| p.progress), None);
        assert!(parse_pipeline(&json!([])).is_none());
    }

    #[test]
    fn drafts_are_read_with_their_lines() {
        let value = json!([
            {"id": 7, "note": "Rename?", "position": {"new_path": "a.rs", "old_path": "a.rs", "new_line": 3, "old_line": null}},
            {"id": 8, "note": "General"},
            {"note": "no id"},
            // A reply in a discussion: no place of its own (#166).
            {"id": 9, "note": "And this breaks", "discussion_id": "d1",
             "position": {"new_path": null, "old_path": null, "new_line": null, "old_line": null}}
        ]);
        let drafts = parse_drafts(&value);
        assert_eq!(drafts.len(), 3);
        assert_eq!((drafts[0].id, drafts[0].new_line), (7, Some(3)));
        assert_eq!(drafts[0].path.as_deref(), Some("a.rs"));
        assert_eq!(
            (drafts[0].reply_to.as_deref(), drafts[1].path.as_deref()),
            (None, None)
        );
        assert_eq!(
            (drafts[2].path.as_deref(), drafts[2].reply_to.as_deref()),
            (None, Some("d1"))
        );
    }

    #[test]
    fn versions_come_oldest_first() {
        let value = json!([
            {"id": 12, "head_commit_sha": "bbb", "base_commit_sha": "000", "created_at": "2026-10-08T01:00:00Z"},
            {"id": 11, "head_commit_sha": "aaa", "base_commit_sha": "000", "created_at": "2026-10-08T00:00:00Z"},
            {"id": 3}
        ]);
        let pushes = parse_versions(&value);
        assert_eq!(
            pushes.iter().map(|p| p.head.as_str()).collect::<Vec<_>>(),
            ["aaa", "bbb"]
        );
        // A link to two versions compared names the newer by its id (#162).
        assert_eq!(pushes.iter().map(|p| p.id).collect::<Vec<_>>(), [11, 12]);
    }

    #[test]
    fn details_carry_labels_in_their_colours_and_the_milestone() {
        let m = json!({
            "description": "Moves the state.",
            "labels": ["auth", "odd"],
            "milestone": { "title": "2.5", "due_date": "2026-10-31" },
            "assignees": [{ "username": "juniper", "name": "Juniper Hale" }],
            "reviewers": [{ "username": "ember", "name": "" }]
        });
        let labels = json!([{ "name": "auth", "color": "#61afef" }]);
        let d = parse_details(&m, &labels);
        assert_eq!(d.description, "Moves the state.");
        assert_eq!(d.labels[0].color, Some(0x61afef));
        assert_eq!(d.labels[1].color, None);
        assert_eq!(d.milestone, Some(("2.5".into(), Some("2026-10-31".into()))));
        assert_eq!(d.assignees, ["Juniper Hale"]);
        assert_eq!(d.reviewers, ["ember"]);
        assert_eq!(parse_details(&json!({}), &Value::Null), Details::default());
    }

    #[test]
    fn merge_requests_are_read_with_their_titles() {
        let value = json!([{
            "iid": 412, "title": "Payment retry backoff", "source_branch": "feat/backoff",
            "target_branch": "main", "web_url": "https://git.example/g/p/-/merge_requests/412",
            "updated_at": "2026-10-08T00:00:00Z", "user_notes_count": 3, "draft": true,
            "author": {"name": "Anna", "username": "anna"}
        }, {"title": "no iid"}]);
        let mrs = parse_mrs(&value);
        assert_eq!(mrs.len(), 1);
        assert_eq!(mrs[0].iid, 412);
        assert_eq!(mrs[0].author, "Anna");
        assert_eq!((mrs[0].comments, mrs[0].draft), (3, true));
        assert_eq!(mrs[0].source, "feat/backoff");
    }

    #[test]
    fn discussions_become_threads_without_system_notes() {
        let value = json!([
            {"notes": [{"system": true, "body": "added 1 commit"}]},
            {"notes": [
                {"system": false, "body": "Why a loop?", "author": {"name": "Boris"},
                 "created_at": "2026-10-08T00:00:00Z", "resolvable": true, "resolved": false,
                 "position": {"new_path": "src/a.rs", "old_path": "src/a.rs", "new_line": 12, "old_line": null}},
                {"system": false, "body": "Fixed", "author": {"name": "Anna"},
                 "created_at": "2026-10-08T01:00:00Z", "resolvable": true, "resolved": false}
            ]},
            {"notes": [{"system": false, "body": "LGTM", "author": {"name": "Carl"},
                 "resolvable": false, "position": null}]}
        ]);
        let threads = parse_threads(&value);
        assert_eq!(threads.len(), 2);
        assert_eq!(threads[0].path.as_deref(), Some("src/a.rs"));
        assert_eq!(threads[0].new_line, Some(12));
        assert_eq!(threads[0].notes.len(), 2);
        assert!(!threads[0].resolved);
        assert_eq!(threads[1].path, None);
    }

    #[test]
    fn a_note_changed_after_it_was_written_is_edited_but_a_resolve_is_not() {
        let note = |updated: &str, resolved: Option<&str>| json!({"created_at": "2026-10-08T00:00:00Z", "updated_at": updated, "resolved_at": resolved});
        assert!(edited(&note("2026-10-08T00:05:00Z", None)));
        assert!(!edited(&note("2026-10-08T00:00:00Z", None)));
        assert!(!edited(&note(
            "2026-10-08T00:05:00Z",
            Some("2026-10-08T00:05:00Z")
        )));
        assert!(edited(&note(
            "2026-10-08T00:09:00Z",
            Some("2026-10-08T00:05:00Z")
        )));
    }

    #[test]
    fn approvals_read_who_approved_and_where_the_reviewer_stands() {
        let value: Value = serde_json::from_str(
            r#"{"approvals_required": 2, "approvals_left": 1, "user_has_approved": false,
                "user_can_approve": true,
                "approved_by": [{"user": {"name": "Anna", "username": "anna"}}]}"#,
        )
        .unwrap();
        let a = parse_approvals(&value);
        assert_eq!(a.by, vec!["Anna".to_owned()]);
        assert_eq!((a.required, a.left, a.mine, a.can), (2, 1, false, true));
        assert_eq!(parse_approvals(&Value::Null), Approvals::default());
    }

    #[test]
    fn when_you_approved_is_your_latest_approval_note() {
        let notes: Value = serde_json::from_str(
            r#"[{"system": true, "body": "added 1 commit", "author": {"username": "you"},
                 "created_at": "2026-11-10T12:00:00Z"},
                {"system": true, "body": "approved this merge request", "author": {"username": "anna"},
                 "created_at": "2026-11-10T11:00:00Z"},
                {"system": true, "body": "approved this merge request", "author": {"username": "you"},
                 "created_at": "2026-11-10T10:00:00Z"},
                {"system": true, "body": "approved this merge request", "author": {"username": "you"},
                 "created_at": "2026-11-09T10:00:00Z"}]"#,
        )
        .unwrap();
        assert_eq!(
            approved_at(&notes, "you"),
            Some(epoch("2026-11-10T10:00:00Z"))
        );
        assert_eq!(approved_at(&notes, "boris"), None);
        let unapproved: Value = serde_json::from_str(
            r#"[{"system": true, "body": "unapproved this merge request", "author": {"username": "you"}},
                {"system": true, "body": "approved this merge request", "author": {"username": "you"},
                 "created_at": "2026-11-09T10:00:00Z"}]"#,
        )
        .unwrap();
        assert_eq!(approved_at(&unapproved, "you"), None);
    }

    #[test]
    fn to_dos_are_kept_for_this_project_only() {
        let value: Value = serde_json::from_str(
            r#"[{"id": 1, "action_name": "mentioned", "body": "@you look",
                 "target_url": "https://g/x/app/-/merge_requests/7#note_9",
                 "created_at": "2026-10-13T10:00:00Z", "author": {"name": "Anna"},
                 "project": {"path_with_namespace": "x/app"},
                 "target": {"iid": 7, "title": "Clamp"}},
                {"id": 2, "action_name": "mentioned", "project": {"path_with_namespace": "x/other"},
                 "target": {"iid": 3, "title": "Elsewhere"}}]"#,
        )
        .unwrap();
        let todos = parse_todos(&value, "x/app");
        assert_eq!(todos.len(), 1);
        assert_eq!((todos[0].iid, todos[0].author.as_str()), (7, "Anna"));
    }

    #[test]
    fn a_comment_is_recorded_in_the_fixture() {
        let dir = std::env::temp_dir().join(format!("artoo-mr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TEST_FIXTURE.with(|f| *f.borrow_mut() = Some(dir.clone()));
        let remote = WebRemote {
            base: "https://git.example.com/g/p".into(),
            github: false,
        };
        let place = Place {
            path: "a.rs",
            old_path: "a.rs",
            new_line: Some(3),
            old_line: None,
            range: None,
        };
        post_discussion(&remote, 412, "abc", &place, "Why?", false).unwrap();
        // One's own note deleted (#76).
        delete_note(&remote, 412, "d1", 7).unwrap();
        // One pending comment sent alone (#138).
        publish_draft(&remote, 412, 9001).unwrap();
        let posted = std::fs::read_to_string(dir.join("posted.txt")).unwrap();
        assert!(posted.contains("412 a.rs Some(3) None Why?"));
        assert!(posted.contains("delete-note 412 7"));
        assert!(posted.contains("publish-draft 412 9001"));
        TEST_FIXTURE.with(|f| *f.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_persons_merged_list_ends_at_their_own_last_page() {
        let dir = tempfile::TempDir::new().unwrap();
        // 35 merged: the 3 first by "me", every one but the last 4 reviewed by "me".
        let merged: Vec<Value> = (1..=35)
            .map(|iid| {
                let author = if iid <= 3 { "me" } else { "ann" };
                let reviewers = if iid <= 31 {
                    vec![json!({"username": "me"})]
                } else {
                    vec![]
                };
                json!({"iid": iid, "author": {"username": author}, "reviewers": reviewers})
            })
            .collect();
        std::fs::write(
            dir.path().join("mrs-merged.json"),
            Value::Array(merged).to_string(),
        )
        .unwrap();
        TEST_FIXTURE.with(|f| *f.borrow_mut() = Some(dir.path().to_owned()));
        let remote = WebRemote {
            base: "https://git.example.com/g/p".into(),
            github: false,
        };
        let read = |whose: Whose, at: Option<&str>| {
            let page = list_past(&remote, MrState::Merged, &whose, at).unwrap();
            (page.list.len(), page.next, page.total)
        };
        let mine = Whose::Author("me".into());
        assert_eq!(read(mine, None), (3, None, Some(3)));
        let theirs = Whose::Reviewer("me".into());
        assert_eq!(read(theirs.clone(), None), (30, Some("2".into()), Some(31)));
        assert_eq!(read(theirs, Some("2")), (1, None, Some(31)));
        assert_eq!(read(Whose::All, Some("2")), (5, None, Some(35)));
        TEST_FIXTURE.with(|f| *f.borrow_mut() = None);
    }

    #[test]
    fn a_merge_reads_the_projects_rules_and_sends_the_head_reviewed() {
        use artoo_hosts_api::{Merge, Squash};
        let request = json!({
            "detailed_merge_status": "mergeable", "user": {"can_merge": false},
            "diverged_commits_count": 3,
        });
        let project = json!({
            "squash_option": "default_on", "remove_source_branch_after_merge": true,
            "only_allow_merge_if_pipeline_succeeds": true,
        });
        let host = parse_merge_state(&request, &project);
        assert_eq!(
            (host.can, host.behind, host.squash, host.delete_branch),
            (false, 3, Squash::Choose(true), true)
        );
        assert!(host.pipeline_must_pass && !host.discussions_must_resolve);
        // A GitLab before 15.6 says only `merge_status`.
        let old = parse_merge_state(&json!({"merge_status": "cannot_be_merged"}), &Value::Null);
        assert_eq!(old.status, "conflict");
        let dir = tempfile::TempDir::new().unwrap();
        TEST_FIXTURE.with(|f| *f.borrow_mut() = Some(dir.path().to_owned()));
        let remote = WebRemote {
            base: "https://git.example.com/g/p".into(),
            github: false,
        };
        let m = Merge::defaults(&host, "abc123", "Title (!7)\n\nWhy".into(), false);
        merge(&remote, 7, &m).unwrap();
        let posted = std::fs::read_to_string(dir.path().join("posted.txt")).unwrap();
        assert_eq!(
            posted,
            "merge 7 abc123 squash=true delete=true auto=false Title (!7)\n"
        );
        TEST_FIXTURE.with(|f| *f.borrow_mut() = None);
    }

    #[test]
    fn a_range_names_its_first_and_last_lines_as_gitlab_does() {
        let l = |kind, old_line, new_line| DiffLine {
            kind,
            old_line,
            new_line,
        };
        let form = line_range(
            "a.rs",
            (
                l(LineKind::Context, Some(4), Some(4)),
                l(LineKind::Added, Some(7), Some(5)),
            ),
        );
        let get = |k: &str| {
            form.iter()
                .find(|(key, _)| key == &format!("position[line_range]{k}"))
                .map(|(_, v)| v.as_str())
        };
        let hash = crate::links::path_hash("a.rs");
        assert_eq!(
            get("[start][line_code]"),
            Some(format!("{hash}_4_4").as_str())
        );
        assert_eq!(get("[start][type]"), None);
        assert_eq!(get("[start][old_line]"), Some("4"));
        assert_eq!(
            get("[end][line_code]"),
            Some(format!("{hash}_7_5").as_str())
        );
        assert_eq!(get("[end][type]"), Some("new"));
        assert_eq!(get("[end][new_line]"), Some("5"));
        assert_eq!(get("[end][old_line]"), None);
    }

    #[test]
    fn the_api_address_is_the_host_and_an_encoded_project() {
        let remote = WebRemote {
            base: "https://git.example.com/group/sub/project".into(),
            github: false,
        };
        assert_eq!(
            api(&remote).unwrap(),
            (
                "https://git.example.com".into(),
                "group%2Fsub%2Fproject".into()
            )
        );
    }
}
