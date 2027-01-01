//! Pull requests of a GitHub repository (github.com or GitHub Enterprise), in the hosts' contract's
//! shapes, as `crate::gitlab` gives GitLab's merge requests: GitHub's side of `crate::hosts`. Through `curl` as there, with GitHub's REST API and its GraphQL API where REST has no
//! answer (review threads and their resolving, the pending review, force pushes).
//!
//! GitHub's model differs in three places, and the app says so where it shows: a reviewer's
//! unpublished comments are one pending review, submitted once with a verdict; an approval cannot
//! be taken back, only replaced by a later review; and only comments on lines resolve.

use crate::git::{LineKind, WebRemote};
use anyhow::{Result, anyhow, bail};
use artoo_core::http;
use artoo_hosts_api::{
    Approvals, Award, Details, Draft, Edits, Label, Mr, Note, Pipeline, Place, Progress, Push,
    Size, Thread, Todo, Verdict,
};
use serde_json::{Value, json};

/// `https://api.github.com` (or `https://host/api/v3`), the GraphQL endpoint, and `owner/repo`.
fn api(remote: &WebRemote) -> Result<(String, String, String)> {
    let rest = remote
        .base
        .split_once("://")
        .map(|(_, r)| r)
        .ok_or_else(|| anyhow!("unsupported remote {}", remote.base))?;
    let (host, path) = rest
        .split_once('/')
        .ok_or_else(|| anyhow!("no repository in {}", remote.base))?;
    if host == "github.com" {
        Ok((
            "https://api.github.com".into(),
            "https://api.github.com/graphql".into(),
            path.to_owned(),
        ))
    } else {
        Ok((
            format!("https://{host}/api/v3"),
            format!("https://{host}/api/graphql"),
            path.to_owned(),
        ))
    }
}

/// The web host, without the scheme.
pub fn host(remote: &WebRemote) -> String {
    remote
        .base
        .split_once("://")
        .and_then(|(_, r)| r.split_once('/'))
        .map(|(h, _)| h.to_owned())
        .unwrap_or_default()
}

fn owner_name(remote: &WebRemote) -> Result<(String, String)> {
    let (_, _, path) = api(remote)?;
    let (owner, name) = path
        .split_once('/')
        .ok_or_else(|| anyhow!("no repository in {}", remote.base))?;
    Ok((owner.to_owned(), name.to_owned()))
}

/// Where the token comes from, best first: `GITHUB_TOKEN` / `GH_TOKEN`, the token saved by this app
/// for the host (pasted or copied from an IDE), then the way picked for it that borrows one — the
/// GitHub CLI's (`gh auth token`) or what git keeps (#142, #156). `run`: a CLI not read yet this
/// run is read now (a process: off the window's thread).
pub fn token_source(remote: &WebRemote, run: bool) -> Option<(String, &'static str)> {
    let clean = |t: String| {
        let t = t.trim().to_owned();
        (!t.is_empty()).then_some(t)
    };
    for var in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Some(t) = std::env::var(var).ok().and_then(clean) {
            return Some((
                t,
                if var == "GITHUB_TOKEN" {
                    "the GITHUB_TOKEN variable"
                } else {
                    "the GH_TOKEN variable"
                },
            ));
        }
    }
    // The project's own token before its account's (Design round 74 A2); a disabled account's none.
    if let Some(t) = crate::own_token::of(&remote.base, run) {
        return Some((t, "the project's own token"));
    }
    if crate::connect::note(&format!("https://{}", host(remote))).disabled {
        return None;
    }
    if let Some(t) = crate::tokens::saved(&format!("https://{}", host(remote))).and_then(clean) {
        return Some((t, "Settings"));
    }
    crate::connect::borrowed_token(remote, run)
}

/// Where a token is made: a classic token with the `repo` scope reads and reviews pull requests
/// of every repository the account can see, private ones too.
pub fn token_page(remote: &WebRemote) -> String {
    format!(
        "https://{}/settings/tokens/new?scopes=repo,read:user&description=Artoo",
        host(remote)
    )
}

/// `ARTOO_MR_FIXTURE=<dir>` reads GitHub's answers from `<dir>/github/`.
fn fixture() -> Option<std::path::PathBuf> {
    crate::fixture::fixture().map(|d| d.join("github"))
}

fn read_fixture(name: &str) -> Option<Result<Value>> {
    let dir = fixture()?;
    Some(match std::fs::read_to_string(dir.join(name)) {
        Ok(text) => serde_json::from_str(&text).map_err(Into::into),
        Err(_) => Ok(Value::Null),
    })
}

/// One REST call: `endpoint` under the repository unless it starts with `/`.
pub(crate) fn rest(
    remote: &WebRemote,
    method: &str,
    endpoint: &str,
    body: Option<&Value>,
) -> Result<Value> {
    let (base, _, repo) = api(remote)?;
    let url = match endpoint.strip_prefix('/') {
        Some(rest) => format!("{base}/{rest}"),
        None => format!("{base}/repos/{repo}/{endpoint}"),
    };
    if method != "GET" {
        crate::shared::forget();
    }
    send(remote, &url, method, body)
}

pub(crate) fn get(remote: &WebRemote, endpoint: &str) -> Result<Value> {
    rest(remote, "GET", endpoint, None)
}

/// `get` shared with whoever asks for the same `endpoint` of this repository at the same time (`crate::shared`).
fn get_shared(remote: &WebRemote, endpoint: &str) -> Result<Value> {
    let (base, _, repo) = api(remote)?;
    crate::shared::of(&format!("{base}|{repo}|{endpoint}"), || {
        get(remote, endpoint)
    })
}

/// Pull request `number` itself, read once for its details, size, checks and merge state.
fn pull(remote: &WebRemote, number: u64) -> Result<Value> {
    get_shared(remote, &format!("pulls/{number}"))
}

/// Every item of a listing `endpoint`, page after page of 100, until one comes short (at most 10
/// pages, #114).
fn get_all(remote: &WebRemote, endpoint: &str) -> Result<Value> {
    let join = if endpoint.contains('?') { '&' } else { '?' };
    let mut all = Vec::new();
    for page in 1..=10 {
        let items = match get(remote, &format!("{endpoint}{join}per_page=100&page={page}"))? {
            Value::Array(items) => items,
            other => return Ok(other),
        };
        let last = items.len() < 100;
        all.extend(items);
        if last {
            break;
        }
    }
    Ok(Value::Array(all))
}

/// A GraphQL query or mutation on the repository (`$owner`, `$name` and `$number` are filled in);
/// its `errors` come back as an error.
fn graphql(remote: &WebRemote, query: &str, mut variables: Value) -> Result<Value> {
    let (_, endpoint, _) = api(remote)?;
    let (owner, name) = owner_name(remote)?;
    if let Some(vars) = variables.as_object_mut() {
        vars.entry("owner").or_insert(json!(owner));
        vars.entry("name").or_insert(json!(name));
    }
    if query.trim_start().starts_with("mutation") {
        crate::shared::forget();
    }
    let value = send(
        remote,
        &endpoint,
        "POST",
        Some(&json!({ "query": query, "variables": variables })),
    )?;
    if let Some(first) = value["errors"].as_array().and_then(|e| e.first()) {
        bail!(
            "GitHub would not take that: {}",
            first["message"].as_str().unwrap_or("error")
        );
    }
    Ok(value["data"].clone())
}

/// What a refused token's call ends with.
const REFUSED: &str = "GitHub refused the token";

/// One call with the host's token; the CLI's refused, the CLI is read again once (#156).
fn send(remote: &WebRemote, url: &str, method: &str, body: Option<&Value>) -> Result<Value> {
    let (token, from) = token_source(remote, true).ok_or_else(|| {
        anyhow!(
            "no GitHub token — add one in Settings, or sign in with the GitHub CLI (gh auth login)"
        )
    })?;
    match send_with(&token, url, method, body) {
        Err(e) if e.to_string() == REFUSED && from.contains("CLI") => {
            match crate::connect::cli_again(remote, &token) {
                Some(fresh) => send_with(&fresh, url, method, body),
                None => Err(e),
            }
        }
        sent => sent,
    }
}

/// What `endpoint` of the repository answers as text (a job's log).
pub(crate) fn read_text(remote: &WebRemote, endpoint: &str) -> Result<String> {
    let (base, _, repo) = api(remote)?;
    let (token, _) = token_source(remote, true)
        .ok_or_else(|| anyhow!("no GitHub token — add one in Settings"))?;
    // `Authorization` does not go on to the storage a log is kept in.
    let request = http::Request::get(format!("{base}/repos/{repo}/{endpoint}"))
        .header("Authorization", format!("Bearer {token}"))
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "Artoo")
        .follow()
        .max_filesize(crate::runs::LOG_BYTES);
    let answer = http::send(&request)?;
    match answer.status {
        _ if answer.ok() => Ok(answer.text().to_string()),
        401 => bail!(REFUSED),
        403 => bail!("GitHub refused the log of this job"),
        404 | 410 => bail!("GitHub has no log of this job"),
        other => bail!("GitHub answered {other}"),
    }
}

/// Asks `login`, who reviewed pull request `number` before, to review it again.
pub fn ask_again(remote: &WebRemote, number: u64, login: &str) -> Result<()> {
    if crate::fixture::record(format!("ask again {number} {login}"))? {
        return Ok(());
    }
    rest(
        remote,
        "POST",
        &format!("pulls/{number}/requested_reviewers"),
        Some(&json!({ "reviewers": [login] })),
    )?;
    Ok(())
}

/// `send` with `token`.
fn send_with(token: &str, url: &str, method: &str, body: Option<&Value>) -> Result<Value> {
    let mut request = http::Request::get(url)
        .method(method)
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "Artoo");
    if let Some(body) = body {
        request = request
            .header("Content-Type", "application/json")
            .body(body.to_string());
    }
    let answer = http::send(&request)?;
    let body = answer.text();
    let body = body.as_str();
    let message = || {
        serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|v| {
                let main = v["message"].as_str()?.to_owned();
                let detail = v["errors"]
                    .as_array()
                    .and_then(|e| e.first())
                    .and_then(|e| e["message"].as_str().or(e.as_str()))
                    .map(|d| format!(": {d}"))
                    .unwrap_or_default();
                Some(format!("{main}{detail}"))
            })
            .unwrap_or_else(|| body.chars().take(160).collect())
    };
    match answer.status {
        200 | 201 => {
            let value = serde_json::from_str(body).unwrap_or(Value::Null);
            // The people in it, for their pictures.
            crate::avatars::harvest(&value);
            Ok(value)
        }
        // 205: a notification marked read.
        204 | 205 => Ok(Value::Null),
        401 => bail!(REFUSED),
        403 => bail!("GitHub refused it: {}", message()),
        404 => bail!("GitHub does not know this repository (or the token cannot see it)"),
        422 | 400 => bail!("GitHub would not take that: {}", message()),
        405 | 409 => bail!("GitHub refused it: {}", message()),
        other => bail!("GitHub answered {other}"),
    }
}

/// Seconds since the epoch of GitHub's `2026-10-08T12:34:56Z`.
fn epoch(value: &Value) -> i64 {
    crate::json::epoch(value.as_str().unwrap_or_default())
}

fn s(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// A user's name, else their login.
fn who(user: &Value) -> String {
    match user["name"].as_str().filter(|n| !n.is_empty()) {
        Some(name) => name.to_owned(),
        None => s(&user["login"]),
    }
}

pub fn me(remote: &WebRemote) -> Result<String> {
    if fixture().is_some() {
        return Ok("Fixture".to_owned());
    }
    let user = get(remote, "/user")?;
    Ok(format!("{} (@{})", who(&user), s(&user["login"])))
}

/// Who `token` is — the name and the login — asked with that token rather than the one in use.
pub fn whois_with(remote: &WebRemote, token: &str) -> Result<(String, String)> {
    let (base, _, _) = api(remote)?;
    let user = send_with(token, &format!("{base}/user"), "GET", None)?;
    Ok((who(&user), s(&user["login"])))
}

pub fn username(remote: &WebRemote) -> Result<String> {
    let user = match read_fixture("user.json") {
        Some(v) => v?,
        None => crate::kept::of(&remote.base, "user", || get(remote, "/user"))?,
    };
    Ok(match s(&user["login"]) {
        l if l.is_empty() => "you".to_owned(),
        l => l,
    })
}

/// The open pull requests, the last updated first. Read through GraphQL, which names the author and the reviewers
/// where the REST list gives their logins only (#189); ten pages of a hundred at most, as the REST list was.
pub fn list(remote: &WebRemote) -> Result<Vec<Mr>> {
    let value = match read_fixture("pulls.json") {
        Some(v) => v?,
        None => {
            let mut all = Vec::new();
            let mut after: Option<String> = None;
            for _ in 0..10 {
                let page = graphql(remote, OPEN, json!({ "after": after }))?;
                let found = &page["repository"]["pullRequests"];
                all.extend(
                    found["nodes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(rest_shape),
                );
                after = (found["pageInfo"]["hasNextPage"].as_bool() == Some(true))
                    .then(|| s(&found["pageInfo"]["endCursor"]))
                    .filter(|c| !c.is_empty());
                if after.is_none() {
                    break;
                }
            }
            Value::Array(all)
        }
    };
    Ok(parse_pulls(&value))
}

/// The page at `at` (none: the first) of `whose` merged or closed pull requests, newest first.
/// GitHub lists both as closed; one person's are searched for, so their list ends at its own
/// last page and says how many there are (#169).
pub fn list_past(
    remote: &WebRemote,
    state: artoo_hosts_api::MrState,
    whose: &artoo_hosts_api::Whose,
    at: Option<&str>,
) -> Result<artoo_hosts_api::PastPage> {
    use artoo_hosts_api::{PastPage, Whose};
    let per = artoo_hosts_api::PAST_PAGE;
    let qualifier = match whose {
        Whose::All => None,
        Whose::Author(login) => Some(format!("author:{login}")),
        // Asked for a review that was then given: GitHub no longer lists them as requested.
        Whose::Reviewer(login) => Some(format!("reviewed-by:{login}")),
    };
    let Some(qualifier) = qualifier else {
        let page: usize = at.and_then(|a| a.parse().ok()).unwrap_or(1).max(1);
        let value = match read_fixture("pulls-closed.json") {
            Some(v) => {
                let all: Vec<Value> = v?.as_array().cloned().unwrap_or_default();
                Value::Array(all.into_iter().skip((page - 1) * per).take(per).collect())
            }
            None => get(
                remote,
                &format!(
                    "pulls?state=closed&sort=updated&direction=desc&per_page={per}&page={page}"
                ),
            )?,
        };
        let all = parse_pulls(&value);
        let next = (all.len() == per).then(|| (page + 1).to_string());
        let list = all.into_iter().filter(|m| m.state == state).collect();
        return Ok(PastPage {
            list,
            next,
            total: None,
        });
    };
    let found = match read_fixture("pulls-closed.json") {
        Some(v) => search_fixture(&v?, state, whose, at),
        None => {
            let (owner, name) = owner_name(remote)?;
            let is = match state {
                artoo_hosts_api::MrState::Merged => "is:merged",
                _ => "is:closed is:unmerged",
            };
            let q = format!("repo:{owner}/{name} is:pr {is} {qualifier} sort:updated-desc");
            graphql(remote, SEARCH, json!({ "q": q, "after": at }))?["search"].clone()
        }
    };
    let nodes: Vec<Value> = found["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(rest_shape)
        .collect();
    let list = parse_pulls(&Value::Array(nodes));
    let next = found["pageInfo"]["hasNextPage"]
        .as_bool()
        .unwrap_or(false)
        .then(|| s(&found["pageInfo"]["endCursor"]))
        .filter(|c| !c.is_empty());
    let total = found["issueCount"].as_u64().map(|n| n as u32);
    Ok(PastPage { list, next, total })
}

/// What a pull request read through GraphQL brings, for `rest_shape`.
macro_rules! pull_fields {
    () => {
        "number title url updatedAt createdAt body isDraft state mergedAt
      headRefName headRefOid baseRefName isCrossRepository mergeCommit { oid }
      author { login ... on User { name } }
      comments { totalCount }
      reviewRequests(first: 20) { nodes { requestedReviewer { ... on User { login name } } } }"
    };
}

const SEARCH: &str = concat!(
    "query($q: String!, $after: String) {
  search(query: $q, type: ISSUE, first: 30, after: $after) {
    issueCount pageInfo { hasNextPage endCursor }
    nodes { ... on PullRequest { ",
    pull_fields!(),
    " } }
  }
}"
);

/// The open pull requests, a page of a hundred, the last updated first.
const OPEN: &str = concat!(
    "query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    pullRequests(states: OPEN, first: 100, after: $after, orderBy: { field: UPDATED_AT, direction: DESC }) {
      pageInfo { hasNextPage endCursor }
      nodes { ",
    pull_fields!(),
    " }
    }
  }
}"
);

/// A searched pull request in the shape the REST lists give, for `parse_pull`.
fn rest_shape(n: &Value) -> Value {
    let reviewers: Vec<Value> = n["reviewRequests"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let who = &r["requestedReviewer"];
            json!({ "login": who["login"], "name": who["name"] })
        })
        .collect();
    json!({
        "number": n["number"],
        "title": n["title"],
        "user": n["author"],
        "head": { "ref": n["headRefName"], "sha": n["headRefOid"] },
        "base": { "ref": n["baseRefName"] },
        "html_url": n["url"],
        "updated_at": n["updatedAt"],
        "created_at": n["createdAt"],
        "comments": n["comments"]["totalCount"],
        "draft": n["isDraft"],
        "requested_reviewers": reviewers,
        "body": n["body"],
        "state": n["state"].as_str().unwrap_or_default().to_lowercase(),
        "merged_at": n["mergedAt"],
        "merge_commit_sha": n["mergeCommit"]["oid"],
        "cross": n["isCrossRepository"],
    })
}

/// What the search would find in `pulls-closed.json`: a reviewer is one asked for a review.
fn search_fixture(
    all: &Value,
    state: artoo_hosts_api::MrState,
    whose: &artoo_hosts_api::Whose,
    at: Option<&str>,
) -> Value {
    use artoo_hosts_api::Whose;
    let theirs: Vec<Value> = all
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| parse_pull(p).is_some_and(|m| m.state == state))
        .filter(|p| match whose {
            Whose::All => true,
            Whose::Author(login) => p["user"]["login"].as_str() == Some(login),
            Whose::Reviewer(login) => p["requested_reviewers"]
                .as_array()
                .is_some_and(|r| r.iter().any(|r| r["login"].as_str() == Some(login))),
        })
        .cloned()
        .collect();
    let per = artoo_hosts_api::PAST_PAGE;
    let from: usize = at.and_then(|a| a.parse().ok()).unwrap_or(0);
    let nodes: Vec<Value> = theirs
        .iter()
        .skip(from)
        .take(per)
        .map(|p| {
            json!({
                "number": p["number"], "title": p["title"], "url": p["html_url"],
                "updatedAt": p["updated_at"], "createdAt": p["created_at"], "body": p["body"],
                "isDraft": p["draft"], "state": "CLOSED", "mergedAt": p["merged_at"],
                "headRefName": p["head"]["ref"], "headRefOid": p["head"]["sha"],
                "baseRefName": p["base"]["ref"],
                "mergeCommit": { "oid": p["merge_commit_sha"] },
                "author": p["user"],
                "comments": { "totalCount": p["comments"] },
                "reviewRequests": { "nodes": p["requested_reviewers"].as_array().into_iter()
                    .flatten().map(|r| json!({ "requestedReviewer": r })).collect::<Vec<_>>() },
            })
        })
        .collect();
    let more = from + per < theirs.len();
    json!({
        "issueCount": theirs.len(),
        "pageInfo": { "hasNextPage": more, "endCursor": (from + per).to_string() },
        "nodes": nodes,
    })
}

/// One pull request, whatever its state.
pub fn one(remote: &WebRemote, number: u64) -> Result<Mr> {
    let value = get(remote, &format!("pulls/{number}"))?;
    parse_pull(&value).ok_or_else(|| anyhow!("no pull request {number}"))
}

/// The name of reaction `content`: REST's word, or GraphQL's, which has its own for the two thumbs.
fn reaction_name(content: &str) -> Option<&'static str> {
    crate::emoji::from_github(match content {
        "THUMBS_UP" => "+1",
        "THUMBS_DOWN" => "-1",
        other => other,
    })
}

/// The reactions on comments (review comments, or the conversation's when `issue`), by id, under
/// GitLab's emoji names.
pub fn awards(
    remote: &WebRemote,
    number: u64,
    notes: &[(u64, bool)],
) -> Result<std::collections::HashMap<u64, Vec<Award>>> {
    let parse = |list: &Value| -> Vec<Award> {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| {
                Some(Award {
                    id: r["id"]
                        .as_u64()
                        .or_else(|| r["databaseId"].as_u64())
                        .unwrap_or(0),
                    name: reaction_name(r["content"].as_str()?)?.to_owned(),
                    user: s(&r["user"]["login"]),
                    who: String::new(),
                })
            })
            .collect()
    };
    if let Some(map) = read_fixture(&format!("reactions-{number}.json")) {
        let map = map?;
        return Ok(notes
            .iter()
            .filter_map(|(id, _)| Some((*id, parse(map.get(id.to_string())?))))
            .collect());
    }
    // The comments' node ids come with the threads (shared with the page's); their reactions a hundred comments a
    // request, the conversation's in one more, never a request per note.
    let mut out = std::collections::HashMap::new();
    if notes.iter().any(|(_, issue)| !issue) {
        let data = review_threads(remote, number)?;
        for ids in comment_ids(&data, notes).chunks(100) {
            let data = graphql(remote, REACTIONS, json!({ "ids": ids }))?;
            for c in data["nodes"].as_array().into_iter().flatten() {
                if let Some(id) = c["databaseId"].as_u64() {
                    out.insert(id, parse(&c["reactions"]["nodes"]));
                }
            }
        }
    }
    if notes.iter().any(|(_, issue)| *issue) {
        let data = graphql(remote, ISSUE_REACTIONS, json!({ "number": number }))?;
        for c in data["repository"]["pullRequest"]["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(id) = c["databaseId"].as_u64() {
                out.insert(id, parse(&c["reactions"]["nodes"]));
            }
        }
    }
    out.retain(|id, _| notes.iter().any(|(n, _)| n == id));
    Ok(out)
}

/// Reacts to a comment with GitLab's `name` (one of GitHub's eight).
pub fn react(
    remote: &WebRemote,
    number: u64,
    comment: u64,
    issue: bool,
    name: &str,
) -> Result<u64> {
    if crate::fixture::record(format!("award {number} {comment} {name}"))? {
        return Ok(comment * 1000 + 1);
    }
    let content =
        crate::emoji::github_name(name).ok_or_else(|| anyhow!("GitHub has no {name} reaction"))?;
    let kind = if issue { "issues" } else { "pulls" };
    let value = rest(
        remote,
        "POST",
        &format!("{kind}/comments/{comment}/reactions"),
        Some(&json!({ "content": content })),
    )?;
    Ok(value["id"].as_u64().unwrap_or(0))
}

pub fn unreact(
    remote: &WebRemote,
    number: u64,
    comment: u64,
    issue: bool,
    name: &str,
    reaction: u64,
) -> Result<()> {
    if crate::fixture::record(format!("unaward {number} {comment} {name}"))? {
        return Ok(());
    }
    let kind = if issue { "issues" } else { "pulls" };
    rest(
        remote,
        "DELETE",
        &format!("{kind}/comments/{comment}/reactions/{reaction}"),
        None,
    )?;
    Ok(())
}

/// Who can be mentioned: the collaborators (they need push access to list), else the assignable.
pub fn members(remote: &WebRemote) -> Result<Vec<(String, String)>> {
    let value = match read_fixture("collaborators.json") {
        Some(v) => v?,
        None => crate::kept::of(&remote.base, "members", || {
            get(remote, "collaborators?per_page=100")
                .or_else(|_| get(remote, "assignees?per_page=100"))
        })?,
    };
    Ok(value
        .as_array()
        .into_iter()
        .flatten()
        .map(|u| (s(&u["login"]), who(u)))
        .filter(|(l, _)| !l.is_empty())
        .collect())
}

/// Pull request `number`'s body, labels, milestone and assignees.
pub fn details(remote: &WebRemote, number: u64) -> Result<Details> {
    let value = match read_fixture(&format!("pull-{number}.json")) {
        Some(v) => v?,
        None => pull(remote, number)?,
    };
    let mut details = parse_details(&value);
    details.changes_requested = changes_requested(remote, number);
    details.can_edit = can_edit(remote, &value);
    Ok(details)
}

/// The repository as GitHub describes it to the token's user, one read shared by a page's edit rights and its
/// merge state.
fn repository(remote: &WebRemote) -> Result<Value> {
    crate::shared::of(&format!("{}|repository", remote.base), || {
        let (_, _, repo) = api(remote)?;
        get(remote, &format!("/repos/{repo}"))
    })
}

/// Whether the token's user may edit the pull request `value`: its author, or one who may push to the
/// repository; not known, no. The fixture's is its author.
fn can_edit(remote: &WebRemote, value: &Value) -> bool {
    let author = value["user"]["login"].as_str();
    if author.is_some() && author == username(remote).ok().as_deref() {
        return true;
    }
    if crate::fixture::fixture().is_some() {
        return false;
    }
    repository(remote).is_ok_and(|r| r["permissions"]["push"] == true)
}

/// Saves `edits` to pull request `number`: the title and the description in one `PATCH`, a draft made or unmade
/// by GitHub's mutation for it.
pub fn edit_request(remote: &WebRemote, number: u64, edits: &Edits) -> Result<Option<String>> {
    let mut body = serde_json::Map::new();
    if let Some(title) = &edits.title {
        body.insert("title".to_owned(), json!(title));
    }
    if let Some(description) = &edits.description {
        body.insert("body".to_owned(), json!(description));
    }
    if edits.reopen {
        body.insert("state".to_owned(), json!("open"));
    }
    if edits.close {
        body.insert("state".to_owned(), json!("closed"));
    }
    if let Some(target) = &edits.target {
        body.insert("base".to_owned(), json!(target));
    }
    if !body.is_empty() {
        let body = Value::Object(body);
        if !crate::fixture::record(format!("edit {number} {body}"))? {
            rest(remote, "PATCH", &format!("pulls/{number}"), Some(&body))?;
        }
    }
    // Labels and the milestone belong to the pull request's issue.
    let mut issue = serde_json::Map::new();
    if let Some(labels) = &edits.labels {
        let names: Vec<&str> = labels.iter().map(|l| l.name.as_str()).collect();
        issue.insert("labels".to_owned(), json!(names));
    }
    if let Some(milestone) = &edits.milestone {
        let number = milestone.as_ref().map(|m| m.id);
        issue.insert("milestone".to_owned(), json!(number));
    }
    if !issue.is_empty() {
        let issue = Value::Object(issue);
        if !crate::fixture::record(format!("edit issue {number} {issue}"))? {
            rest(remote, "PATCH", &format!("issues/{number}"), Some(&issue))?;
        }
    }
    if let Some(people) = &edits.reviewers {
        let wanted: Vec<&str> = people.iter().map(|(login, _)| login.as_str()).collect();
        if !crate::fixture::record(format!("reviewers {number} {}", wanted.join(",")))? {
            ask_reviewers(remote, number, &wanted)?;
        }
    }
    if let Some(draft) = edits.draft
        && !crate::fixture::record(format!("draft {number} {draft}"))?
    {
        let pull = get(remote, &format!("pulls/{number}"))?;
        let id = s(&pull["node_id"]);
        if id.is_empty() {
            bail!("GitHub gave no id for this pull request");
        }
        let mutation = if draft {
            "mutation($id: ID!) { convertPullRequestToDraft(input: { pullRequestId: $id }) { pullRequest { isDraft } } }"
        } else {
            "mutation($id: ID!) { markPullRequestReadyForReview(input: { pullRequestId: $id }) { pullRequest { isDraft } } }"
        };
        graphql(remote, mutation, json!({ "id": id }))?;
    }
    Ok(edits.title.clone())
}

/// Exactly `wanted` asked to review pull request `number`: GitHub adds and takes off apart, so who is asked now is read.
fn ask_reviewers(remote: &WebRemote, number: u64, wanted: &[&str]) -> Result<()> {
    let pull = get(remote, &format!("pulls/{number}"))?;
    let asked: Vec<String> = (pull["requested_reviewers"].as_array().into_iter().flatten())
        .map(|u| s(&u["login"]))
        .collect();
    let path = format!("pulls/{number}/requested_reviewers");
    let add: Vec<&str> = (wanted.iter().copied())
        .filter(|w| !asked.iter().any(|a| a == w))
        .collect();
    let gone: Vec<&str> = (asked.iter().map(String::as_str))
        .filter(|a| !wanted.contains(a))
        .collect();
    for (method, who) in [("POST", add), ("DELETE", gone)] {
        if !who.is_empty() {
            rest(remote, method, &path, Some(&json!({ "reviewers": who })))?;
        }
    }
    Ok(())
}

/// How large pull request `number` is as GitHub counts it (#189): its files, lines and commits, from the pull
/// request itself (the fixture's `pull-<n>.json`, the one its details read).
pub fn size(remote: &WebRemote, number: u64) -> Result<Option<Size>> {
    let value = match read_fixture(&format!("pull-{number}.json")) {
        Some(v) => v?,
        None => pull(remote, number)?,
    };
    Ok(parse_size(&value))
}

/// A pull request's size; none when it counts no file.
fn parse_size(p: &Value) -> Option<Size> {
    let n = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let size = (
        n(&p["changed_files"]),
        n(&p["additions"]),
        n(&p["deletions"]),
        n(&p["commits"]),
    );
    (size.0 > 0).then_some(size)
}

pub fn parse_details(p: &Value) -> Details {
    Details {
        can_edit: false,
        description: s(&p["body"]),
        labels: p["labels"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| Label {
                name: s(&l["name"]),
                color: crate::json::hex_color(&s(&l["color"])),
            })
            .collect(),
        milestone: p["milestone"].is_object().then(|| {
            let due = s(&p["milestone"]["due_on"]);
            (
                s(&p["milestone"]["title"]),
                due.get(..10).map(str::to_owned),
            )
        }),
        assignees: p["assignees"]
            .as_array()
            .into_iter()
            .flatten()
            .map(who)
            .collect(),
        reviewers: p["requested_reviewers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(who)
            .collect(),
        changes_requested: Vec::new(),
    }
}

pub fn parse_pulls(value: &Value) -> Vec<Mr> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(parse_pull)
        .collect()
}

fn parse_pull(p: &Value) -> Option<Mr> {
    // Each reviewer's login and, where GraphQL gave it, the name beside it (#189); a team has no login here.
    let (reviewers, reviewer_names) = p["requested_reviewers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| (s(&r["login"]), s(&r["name"])))
        .filter(|(l, _)| !l.is_empty())
        .unzip();
    Some(Mr {
        iid: p["number"].as_u64()?,
        title: s(&p["title"]),
        author: who(&p["user"]),
        source: s(&p["head"]["ref"]),
        target: s(&p["base"]["ref"]),
        url: s(&p["html_url"]),
        updated: epoch(&p["updated_at"]),
        created: epoch(&p["created_at"]),
        head: s(&p["head"]["sha"]),
        comments: (p["comments"].as_u64().unwrap_or(0) + p["review_comments"].as_u64().unwrap_or(0))
            as usize,
        draft: p["draft"].as_bool().unwrap_or(false),
        author_login: s(&p["user"]["login"]),
        reviewers,
        reviewer_names,
        description: s(&p["body"]),
        // GitHub's closed covers merged: `merged_at` tells them apart.
        state: match (s(&p["state"]).as_str(), p["merged_at"].is_string()) {
            (_, true) => artoo_hosts_api::MrState::Merged,
            ("closed", false) => artoo_hosts_api::MrState::Closed,
            _ => artoo_hosts_api::MrState::Opened,
        },
        merged_with: p["merge_commit_sha"]
            .as_str()
            .filter(|s| !s.is_empty() && p["merged_at"].is_string())
            .map(str::to_owned),
        merged_by: p["merged_by"]["login"].as_str().map(str::to_owned),
        merged_at: epoch(&p["merged_at"]),
        conflicts: false,
        // The search says it itself; the lists by whose repository the head is, none for a fork deleted since.
        fork: p["cross"].as_bool().unwrap_or_else(|| {
            p["base"]["repo"]["full_name"].is_string()
                && p["head"]["repo"]["full_name"] != p["base"]["repo"]["full_name"]
        }),
    })
}

const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100) { nodes {
      id isResolved isOutdated path line originalLine diffSide
      resolvedBy { login ... on User { name } }
      comments(first: 100) { nodes {
        id databaseId body createdAt lastEditedAt originalCommit { oid }
        author { login ... on User { name } }
        pullRequestReview { state }
      } }
    } }
  } }
}";

/// The reactions of review comments, at most 100 by their node ids. Not within `THREADS`: 100 threads of 100 comments
/// of 100 reactions are more than GitHub lets one query ask for, and it refuses the whole of it.
const REACTIONS: &str = "query($ids: [ID!]!) {
  nodes(ids: $ids) { ... on PullRequestReviewComment {
    databaseId reactions(first: 100) { nodes { databaseId content user { login } } }
  } }
}";

/// The conversation's comments with their reactions (the review comments' are `REACTIONS`).
const ISSUE_REACTIONS: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    comments(first: 100) { nodes { databaseId reactions(first: 100) { nodes { databaseId content user { login } } } } }
  } }
}";

/// The node ids of those of `notes` that are comments on lines, as `review_threads` answered them.
fn comment_ids(threads: &Value, notes: &[(u64, bool)]) -> Vec<String> {
    threads["repository"]["pullRequest"]["reviewThreads"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|t| t["comments"]["nodes"].as_array().into_iter().flatten())
        .filter(|c| {
            c["databaseId"]
                .as_u64()
                .is_some_and(|id| notes.contains(&(id, false)))
        })
        .map(|c| s(&c["id"]))
        .filter(|id| !id.is_empty())
        .collect()
}

/// The review threads (published and pending comments apart) of pull request `number`.
fn review_threads(remote: &WebRemote, number: u64) -> Result<Value> {
    match read_fixture(&format!("threads-{number}.json")) {
        Some(v) => v,
        None => {
            let (base, _, repo) = api(remote)?;
            crate::shared::of(&format!("{base}|{repo}|threads/{number}"), || {
                graphql(remote, THREADS, json!({ "number": number }))
            })
        }
    }
}

/// Lines and sides of a thread: GitHub's `line` (or, outdated, `originalLine`) on its side.
fn thread_lines(t: &Value) -> (Option<u32>, Option<u32>) {
    let line = t["line"]
        .as_u64()
        .or_else(|| t["originalLine"].as_u64())
        .map(|n| n as u32);
    if t["diffSide"] == "LEFT" {
        (None, line)
    } else {
        (line, None)
    }
}

fn pending(comment: &Value) -> bool {
    comment["pullRequestReview"]["state"] == "PENDING"
}

pub fn threads(remote: &WebRemote, number: u64) -> Result<Vec<Thread>> {
    let data = review_threads(remote, number)?;
    let issue = match read_fixture(&format!("comments-{number}.json")) {
        Some(v) => v?,
        None => get_all(remote, &format!("issues/{number}/comments"))?,
    };
    Ok(parse_threads(&data, &issue))
}

pub fn parse_threads(data: &Value, issue_comments: &Value) -> Vec<Thread> {
    let note = |c: &Value| Note {
        id: c["databaseId"].as_u64().unwrap_or(0),
        author: who(&c["author"]),
        login: s(&c["author"]["login"]),
        body: s(&c["body"]),
        created: epoch(&c["createdAt"]),
        // Changed after it was written (#199).
        edited: !c["lastEditedAt"].is_null(),
    };
    let mut out: Vec<Thread> = data["repository"]["pullRequest"]["reviewThreads"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let notes: Vec<Note> = t["comments"]["nodes"]
                .as_array()?
                .iter()
                .filter(|c| !pending(c))
                .map(note)
                .collect();
            let first = notes.first()?.id;
            let (new_line, old_line) = thread_lines(t);
            let resolved = t["isResolved"].as_bool().unwrap_or(false);
            Some(Thread {
                // The thread's node id resolves it; its first comment's id is what replies answer.
                id: format!("{}|{first}", s(&t["id"])),
                notes,
                path: t["path"].as_str().map(str::to_owned),
                new_line,
                old_line,
                resolved,
                resolvable: true,
                resolved_by: resolved
                    .then(|| &t["resolvedBy"])
                    .filter(|b| !b.is_null())
                    .map(|b| (who(b), s(&b["login"]))),
                resolved_at: 0,
                commit: t["comments"]["nodes"][0]["originalCommit"]["oid"]
                    .as_str()
                    .map(str::to_owned),
                outdated: t["isOutdated"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    out.extend(
        issue_comments
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let id = c["id"].as_u64()?;
                Some(Thread {
                    id: format!("issue|{id}"),
                    notes: vec![Note {
                        id,
                        author: who(&c["user"]),
                        login: s(&c["user"]["login"]),
                        body: s(&c["body"]),
                        created: epoch(&c["created_at"]),
                        edited: epoch(&c["updated_at"]) > epoch(&c["created_at"]) + 1,
                    }],
                    path: None,
                    new_line: None,
                    old_line: None,
                    resolved: false,
                    resolvable: false,
                    resolved_by: None,
                    resolved_at: 0,
                    commit: None,
                    outdated: false,
                })
            }),
    );
    out
}

/// One's own comments in the pending review, not published yet.
pub fn drafts(remote: &WebRemote, number: u64) -> Result<Vec<Draft>> {
    Ok(parse_drafts(&review_threads(remote, number)?))
}

pub fn parse_drafts(data: &Value) -> Vec<Draft> {
    data["repository"]["pullRequest"]["reviewThreads"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|t| {
            let (new_line, old_line) = thread_lines(t);
            let comments = t["comments"]["nodes"].as_array();
            // A pending comment in a thread already published replies to it, under its id (#166).
            let reply_to = comments
                .into_iter()
                .flatten()
                .find(|c| !pending(c))
                .and_then(|c| c["databaseId"].as_u64())
                .map(|first| format!("{}|{first}", s(&t["id"])));
            comments
                .into_iter()
                .flatten()
                .filter(|c| pending(c))
                .filter_map(move |c| {
                    Some(Draft {
                        id: c["databaseId"].as_u64()?,
                        body: s(&c["body"]),
                        path: t["path"].as_str().map(str::to_owned),
                        new_line,
                        old_line,
                        reply_to: reply_to.clone(),
                    })
                })
        })
        .collect()
}

/// The checks of the pull request's head: failed when one failed (named, with its page), running
/// while one runs, passed when all passed; `None` when there are none.
pub fn pipeline(remote: &WebRemote, number: u64) -> Result<Option<Pipeline>> {
    let (runs, statuses, url) = match read_fixture(&format!("checks-{number}.json")) {
        Some(v) => {
            let v = v?;
            (v["check_runs"].clone(), v["statuses"].clone(), s(&v["url"]))
        }
        None => {
            let pull = pull(remote, number)?;
            let sha = s(&pull["head"]["sha"]);
            let runs = get(remote, &format!("commits/{sha}/check-runs?per_page=100"))?;
            let status = get(remote, &format!("commits/{sha}/status"))?;
            (
                runs["check_runs"].clone(),
                status["statuses"].clone(),
                format!("{}/checks", s(&pull["html_url"])),
            )
        }
    };
    Ok(parse_checks(&runs, &statuses, url))
}

/// The checks of the pull request's head as jobs, in the order the host gives them (a request's Overview lists them,
/// Design round 86): a check run has a job's fields.
pub fn check_jobs(remote: &WebRemote, number: u64) -> Result<Vec<artoo_hosts_api::Job>> {
    let runs = match read_fixture(&format!("checks-{number}.json")) {
        Some(v) => v?["check_runs"].clone(),
        None => {
            let pull = pull(remote, number)?;
            let sha = s(&pull["head"]["sha"]);
            get(remote, &format!("commits/{sha}/check-runs?per_page=100"))?["check_runs"].clone()
        }
    };
    Ok(crate::runs::github::parse_jobs(
        &serde_json::json!({ "jobs": runs }),
    ))
}

pub fn parse_checks(runs: &Value, statuses: &Value, url: String) -> Option<Pipeline> {
    // (name, state, page, time): state is passed, failed, running or skipped.
    let mut all: Vec<(String, &str, String, i64)> = Vec::new();
    for r in runs.as_array().into_iter().flatten() {
        let state = match (r["status"].as_str(), r["conclusion"].as_str()) {
            (Some("completed"), Some("success" | "neutral")) => "passed",
            (Some("completed"), Some("skipped")) => "skipped",
            (Some("completed"), _) => "failed",
            _ => "running",
        };
        let time = epoch(&r["completed_at"]).max(epoch(&r["started_at"]));
        all.push((s(&r["name"]), state, s(&r["html_url"]), time));
    }
    for st in statuses.as_array().into_iter().flatten() {
        let state = match st["state"].as_str() {
            Some("success") => "passed",
            Some("pending") => "running",
            _ => "failed",
        };
        all.push((
            s(&st["context"]),
            state,
            s(&st["target_url"]),
            epoch(&st["updated_at"]),
        ));
    }
    if all.is_empty() {
        return None;
    }
    let failed: Vec<(String, String)> = all
        .iter()
        .filter(|c| c.1 == "failed")
        .map(|c| (c.0.clone(), c.2.clone()))
        .collect();
    let status = if !failed.is_empty() {
        "failed"
    } else if all.iter().any(|c| c.1 == "running") {
        "running"
    } else if all.iter().all(|c| c.1 == "skipped") {
        "skipped"
    } else {
        "success"
    };
    // While one runs: the checks finished of all, the first running named (Design round 69 A5).
    let progress = (status == "running").then(|| Progress {
        done: all.iter().filter(|c| c.1 != "running").count(),
        total: all.len(),
        now: (all.iter().find(|c| c.1 == "running"))
            .map(|c| c.0.clone())
            .unwrap_or_default(),
    });
    Some(Pipeline {
        status: status.to_owned(),
        id: 0,
        url,
        updated: all.iter().map(|c| c.3).max().unwrap_or(0),
        failed,
        progress,
    })
}

const VERSIONS: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    createdAt baseRefOid headRefOid
    timelineItems(first: 100, itemTypes: [HEAD_REF_FORCE_PUSHED_EVENT]) { nodes {
      ... on HeadRefForcePushedEvent { createdAt beforeCommit { oid } afterCommit { oid } }
    } }
  } }
}";

/// The versions of a pull request, oldest first: the head before each force push, then the head.
pub fn versions(remote: &WebRemote, number: u64) -> Result<Vec<Push>> {
    let data = match read_fixture(&format!("versions-{number}.json")) {
        Some(v) => v?,
        None => graphql(remote, VERSIONS, json!({ "number": number }))?,
    };
    Ok(parse_versions(&data))
}

pub fn parse_versions(data: &Value) -> Vec<Push> {
    let pr = &data["repository"]["pullRequest"];
    let base = s(&pr["baseRefOid"]);
    let head = s(&pr["headRefOid"]);
    if head.is_empty() {
        return Vec::new();
    }
    let mut since = epoch(&pr["createdAt"]);
    let mut out = Vec::new();
    for e in pr["timelineItems"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let before = s(&e["beforeCommit"]["oid"]);
        if !before.is_empty() {
            out.push(Push {
                id: 0,
                head: before,
                base: base.clone(),
                created: since,
            });
        }
        since = epoch(&e["createdAt"]);
    }
    out.push(Push {
        id: 0,
        head,
        base,
        created: since,
    });
    out
}

const APPROVALS: &str = "query($owner: String!, $name: String!, $number: Int!) {
  viewer { login }
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    author { login }
    latestOpinionatedReviews(first: 50) { nodes { state submittedAt author { login ... on User { name } } } }
  } }
}";

/// Who approved: each reviewer's latest opinion. GitHub's required count lives in branch rules
/// that only admins read, so it is 0 here.
pub fn approvals(remote: &WebRemote, number: u64) -> Result<Approvals> {
    let data = match read_fixture(&format!("approvals-{number}.json")) {
        Some(v) => v?,
        None => approvals_data(remote, number)?,
    };
    Ok(parse_approvals(&data))
}

/// The approvals query, shared with the details' "changes requested" (one request for both).
fn approvals_data(remote: &WebRemote, number: u64) -> Result<Value> {
    let (base, _, repo) = api(remote)?;
    crate::shared::of(&format!("{base}|{repo}|approvals/{number}"), || {
        graphql(remote, APPROVALS, json!({ "number": number }))
    })
}

pub fn parse_approvals(data: &Value) -> Approvals {
    let viewer = s(&data["viewer"]["login"]);
    let pr = &data["repository"]["pullRequest"];
    let approved: Vec<&Value> = pr["latestOpinionatedReviews"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["state"] == "APPROVED")
        .collect();
    Approvals {
        by: approved.iter().map(|r| who(&r["author"])).collect(),
        at: approved.iter().map(|r| epoch(&r["submittedAt"])).collect(),
        required: 0,
        left: 0,
        mine: approved
            .iter()
            .any(|r| r["author"]["login"] == viewer.as_str()),
        mine_at: approved
            .iter()
            .find(|r| r["author"]["login"] == viewer.as_str())
            .map(|r| epoch(&r["submittedAt"]))
            .filter(|at| *at > 0),
        can: !viewer.is_empty() && s(&pr["author"]["login"]) != viewer,
    }
}

const PENDING: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    id
    reviews(states: PENDING, first: 10) { nodes { id viewerDidAuthor } }
  } }
}";

/// The pull request's node id, and one's own pending review, if any.
fn pending_review(remote: &WebRemote, number: u64) -> Result<(String, Option<String>)> {
    let data = graphql(remote, PENDING, json!({ "number": number }))?;
    let pr = &data["repository"]["pullRequest"];
    let review = pr["reviews"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["viewerDidAuthor"] == true)
        .map(|r| s(&r["id"]));
    Ok((s(&pr["id"]), review))
}

/// The head GitHub has for the pull request, refusing when the reviewer sees another one: the
/// line numbers would not mean the same thing there.
fn check_head(remote: &WebRemote, number: u64, head: &str) -> Result<String> {
    let pull = get(remote, &format!("pulls/{number}"))?;
    let theirs = s(&pull["head"]["sha"]);
    if theirs.is_empty() {
        bail!("GitHub has no head for this pull request");
    }
    if !theirs.starts_with(head) && !head.starts_with(&theirs) {
        bail!(
            "The branch here is not the version on GitHub ({}) — fetch first",
            &theirs[..7.min(theirs.len())]
        );
    }
    Ok(theirs)
}

/// A comment on a line: published at once, or added to one's pending review (`draft`).
pub fn post_discussion(
    remote: &WebRemote,
    number: u64,
    head: &str,
    place: &Place<'_>,
    body: &str,
    draft: bool,
) -> Result<Option<u64>> {
    let (line, side) = match (place.new_line, place.old_line) {
        (Some(n), _) => (n, "RIGHT"),
        (None, Some(o)) => (o, "LEFT"),
        (None, None) => bail!("a comment needs a line"),
    };
    // Several lines: the first one's line and side (a removed line is on the left).
    let start = place.range.map(|(first, _)| match first.kind {
        LineKind::Removed => (first.old_line.unwrap_or(0), "LEFT"),
        _ => (first.new_line.unwrap_or(0), "RIGHT"),
    });
    if crate::fixture::record(format!(
        "{number} {}{} {}{line} {side} {body}",
        if draft { "draft " } else { "" },
        place.path,
        start
            .map(|(l, s)| format!("from {l} {s} "))
            .unwrap_or_default()
    ))? {
        return Ok(None);
    }
    let sha = check_head(remote, number, head)?;
    if !draft {
        let mut comment = json!({ "body": body, "commit_id": sha, "path": place.path, "line": line, "side": side });
        if let Some((l, s)) = start {
            comment["start_line"] = json!(l);
            comment["start_side"] = json!(s);
        }
        rest(
            remote,
            "POST",
            &format!("pulls/{number}/comments"),
            Some(&comment),
        )?;
        return Ok(None);
    }
    let (pr, review) = pending_review(remote, number)?;
    let review = match review {
        Some(id) => id,
        None => {
            let data = graphql(
                remote,
                "mutation($pr: ID!, $sha: GitObjectID!) { addPullRequestReview(input: { pullRequestId: $pr, commitOID: $sha }) { pullRequestReview { id } } }",
                json!({ "pr": pr, "sha": sha }),
            )?;
            s(&data["addPullRequestReview"]["pullRequestReview"]["id"])
        }
    };
    let data = graphql(
        remote,
        "mutation($review: ID!, $path: String!, $line: Int!, $side: DiffSide!, $startLine: Int, $startSide: DiffSide, $body: String!) { addPullRequestReviewThread(input: { pullRequestReviewId: $review, path: $path, line: $line, side: $side, startLine: $startLine, startSide: $startSide, body: $body }) { thread { id comments(first: 1) { nodes { databaseId } } } } }",
        json!({ "review": review, "path": place.path, "line": line, "side": side,
                "startLine": start.map(|(l, _)| l), "startSide": start.map(|(_, s)| s), "body": body }),
    )?;
    // The pending comment's id, as `drafts` lists it (#150).
    Ok(data["addPullRequestReviewThread"]["thread"]["comments"]["nodes"][0]["databaseId"].as_u64())
}

/// The thread's node id and its first comment's id (`parse_threads`), or an issue comment's.
fn thread_ids(thread: &str) -> (&str, &str) {
    thread.split_once('|').unwrap_or((thread, ""))
}

pub fn reply(remote: &WebRemote, number: u64, thread: &str, body: &str) -> Result<()> {
    if crate::fixture::record(format!("reply {number} {thread} {body}"))? {
        return Ok(());
    }
    match thread_ids(thread) {
        ("issue", _) => comment(remote, number, body),
        (_, first) => {
            rest(
                remote,
                "POST",
                &format!("pulls/{number}/comments/{first}/replies"),
                Some(&json!({ "body": body })),
            )?;
            Ok(())
        }
    }
}

/// Changes the text of one's own comment `note`: a conversation comment, or one on a line.
pub fn edit_note(
    remote: &WebRemote,
    number: u64,
    thread: &str,
    note: u64,
    body: &str,
) -> Result<()> {
    if crate::fixture::record(format!("edit {number} {note} {body}"))? {
        return Ok(());
    }
    let endpoint = match thread_ids(thread) {
        ("issue", _) => format!("issues/comments/{note}"),
        _ => format!("pulls/comments/{note}"),
    };
    rest(remote, "PATCH", &endpoint, Some(&json!({ "body": body })))?;
    Ok(())
}

/// Deletes one's own comment `note` of thread `thread` (#76).
pub fn delete_note(remote: &WebRemote, number: u64, thread: &str, note: u64) -> Result<()> {
    if crate::fixture::record(format!("delete-note {number} {note}"))? {
        return Ok(());
    }
    let endpoint = match thread_ids(thread) {
        ("issue", _) => format!("issues/comments/{note}"),
        _ => format!("pulls/comments/{note}"),
    };
    rest(remote, "DELETE", &endpoint, None)?;
    Ok(())
}

pub fn resolve(remote: &WebRemote, number: u64, thread: &str, resolved: bool) -> Result<()> {
    if crate::fixture::record(format!("resolve {number} {thread} {resolved}"))? {
        return Ok(());
    }
    let (id, _) = thread_ids(thread);
    if id == "issue" {
        bail!("Only comments on lines resolve on GitHub");
    }
    let mutation = if resolved {
        "mutation($id: ID!) { resolveReviewThread(input: { threadId: $id }) { thread { id } } }"
    } else {
        "mutation($id: ID!) { unresolveReviewThread(input: { threadId: $id }) { thread { id } } }"
    };
    graphql(remote, mutation, json!({ "id": id }))?;
    Ok(())
}

/// A comment on the pull request as a whole.
pub fn comment(remote: &WebRemote, number: u64, body: &str) -> Result<()> {
    if crate::fixture::record(format!("note {number} {body}"))? {
        return Ok(());
    }
    rest(
        remote,
        "POST",
        &format!("issues/{number}/comments"),
        Some(&json!({ "body": body })),
    )?;
    Ok(())
}

/// Submits a review: one's pending comments, if any, with the summary and the verdict, in one go.
pub fn submit(
    remote: &WebRemote,
    number: u64,
    head: &str,
    summary: &str,
    verdict: Verdict,
) -> Result<()> {
    let event = match verdict {
        Verdict::Comment => "COMMENT",
        Verdict::Approve => "APPROVE",
        Verdict::RequestChanges => "REQUEST_CHANGES",
    };
    // GitHub wants words with a request for changes, and with a bare comment.
    let body = match (summary.trim(), verdict) {
        ("", Verdict::RequestChanges) => "Changes requested.".to_owned(),
        (text, _) => text.to_owned(),
    };
    if crate::fixture::record(format!("submit {number} {event} {body}"))? {
        return Ok(());
    }
    let (_, review) = pending_review(remote, number)?;
    match review {
        Some(id) => {
            graphql(
                remote,
                "mutation($id: ID!, $event: PullRequestReviewEvent!, $body: String) { submitPullRequestReview(input: { pullRequestReviewId: $id, event: $event, body: $body }) { pullRequestReview { id } } }",
                json!({ "id": id, "event": event, "body": body }),
            )?;
        }
        None => {
            let sha = check_head(remote, number, head)?;
            if verdict == Verdict::Comment && body.is_empty() {
                bail!("Nothing to submit");
            }
            rest(
                remote,
                "POST",
                &format!("pulls/{number}/reviews"),
                Some(&json!({ "commit_id": sha, "event": event, "body": body })),
            )?;
        }
    }
    Ok(())
}

/// What GitHub says of merging pull request `number` (#164): `mergeable_state`, the ways the
/// repository allows, auto-merge. The fixture's are `github/merge-<n>.json` and `github/repo.json`.
pub fn merge_state(remote: &WebRemote, number: u64) -> Result<artoo_hosts_api::MergeState> {
    let (pull, repo) = match fixture() {
        Some(_) => (
            read_fixture(&format!("merge-{number}.json")).unwrap_or(Ok(Value::Null))?,
            read_fixture("repo.json").unwrap_or(Ok(Value::Null))?,
        ),
        None => (pull(remote, number)?, repository(remote)?),
    };
    Ok(parse_merge_state(&pull, &repo))
}

pub fn parse_merge_state(pull: &Value, repo: &Value) -> artoo_hosts_api::MergeState {
    use artoo_hosts_api::{MergeState, Method, Squash};
    // A token that cannot read the settings is not told them: each way is taken as allowed.
    let allowed = |key: &str| repo[key].as_bool().unwrap_or(true);
    let methods = [
        ("allow_squash_merge", Method::Squash),
        ("allow_merge_commit", Method::Merge),
        ("allow_rebase_merge", Method::Rebase),
    ]
    .into_iter()
    .filter(|(key, _)| allowed(key))
    .map(|(_, m)| m)
    .collect();
    let deletes = repo["delete_branch_on_merge"].as_bool().unwrap_or(false);
    MergeState {
        github: true,
        status: s(&pull["mergeable_state"]),
        can: repo["permissions"]["push"].as_bool().unwrap_or(true),
        conflicts: pull["mergeable"] == false && pull["mergeable_state"] == "dirty",
        behind: 0,
        pipeline_must_pass: false,
        discussions_must_resolve: false,
        auto_set: !pull["auto_merge"].is_null(),
        auto_allowed: repo["allow_auto_merge"].as_bool().unwrap_or(false),
        squash: Squash::Never,
        delete_branch: deletes,
        deletes_itself: deletes,
        methods,
        node: s(&pull["node_id"]),
        rebasing: false,
        merge_error: String::new(),
    }
}

const AUTO_MERGE: &str = "mutation($id: ID!, $method: PullRequestMergeMethod!, $sha: GitObjectID, $title: String, $body: String) {
  enablePullRequestAutoMerge(input: { pullRequestId: $id, mergeMethod: $method, expectedHeadOid: $sha, commitHeadline: $title, commitBody: $body }) { clientMutationId }
}";

/// GitHub's Revert: the pull request that undoes it, opened as a draft.
const REVERT: &str = "mutation($id: ID!) {
  revertPullRequest(input: { pullRequestId: $id, draft: true }) { revertPullRequest { number } }
}";

/// Revert on merged pull request `number`, as GitHub's button makes it: the reverting pull request, a draft; its number.
pub fn revert(remote: &WebRemote, number: u64) -> Result<u64> {
    if crate::fixture::record(format!("revert {number}"))? {
        return Ok(number);
    }
    let pull = get(remote, &format!("pulls/{number}"))?;
    let made = graphql(remote, REVERT, json!({ "id": s(&pull["node_id"]) }))?;
    made["revertPullRequest"]["revertPullRequest"]["number"]
        .as_u64()
        .ok_or_else(|| anyhow!("GitHub did not say which pull request it opened"))
}

/// Merges pull request `number` as of the head that was reviewed, the message's first line its
/// title; or sets it to merge when its checks pass. Its branch goes after, when asked and the
/// repository does not delete it itself.
pub fn merge(remote: &WebRemote, number: u64, m: &artoo_hosts_api::Merge) -> Result<()> {
    let (title, body) = match m.message.trim().split_once('\n') {
        Some((title, body)) => (title.trim().to_owned(), body.trim().to_owned()),
        None => (m.message.trim().to_owned(), String::new()),
    };
    if crate::fixture::record(format!(
        "merge {number} {} {} delete={} auto={} {title}",
        m.sha,
        m.method.key(),
        m.delete_branch,
        m.when_pipeline_succeeds
    ))? {
        return Ok(());
    }
    let pull = get(remote, &format!("pulls/{number}"))?;
    if m.when_pipeline_succeeds {
        graphql(
            remote,
            AUTO_MERGE,
            json!({
                "id": s(&pull["node_id"]),
                "method": m.method.key().to_uppercase(),
                "sha": m.sha,
                "title": title,
                "body": body,
            }),
        )?;
        return Ok(());
    }
    rest(
        remote,
        "PUT",
        &format!("pulls/{number}/merge"),
        Some(&json!({
            "sha": m.sha,
            "merge_method": m.method.key(),
            "commit_title": title,
            "commit_message": body,
        })),
    )?;
    // A fork's branch is not the repository's to delete; one deleted already answers 422.
    let same = pull["head"]["repo"]["full_name"] == pull["base"]["repo"]["full_name"];
    if m.delete_branch && same {
        let _ = rest(
            remote,
            "DELETE",
            &format!("git/refs/heads/{}", s(&pull["head"]["ref"])),
            None,
        );
    }
    Ok(())
}

/// Pull request `number` (node `node`) no longer merges when its checks pass.
pub fn cancel_auto_merge(remote: &WebRemote, number: u64, node: &str) -> Result<()> {
    if crate::fixture::record(format!("cancel-auto-merge {number}"))? {
        return Ok(());
    }
    graphql(
        remote,
        "mutation($id: ID!) { disablePullRequestAutoMerge(input: { pullRequestId: $id }) { clientMutationId } }",
        json!({ "id": node }),
    )?;
    Ok(())
}

/// A pending reply in thread `thread`, sent with the review (#200): the pending review is made when there is none.
/// A conversation comment takes no pending reply on GitHub.
pub fn reply_draft(remote: &WebRemote, number: u64, thread: &str, body: &str) -> Result<()> {
    if crate::fixture::record(format!("reply-draft {number} {thread} {body}"))? {
        return Ok(());
    }
    let node = match thread_ids(thread) {
        ("issue", _) => bail!("GitHub keeps no pending reply to a conversation comment"),
        (node, _) => node.to_owned(),
    };
    let (pr, review) = pending_review(remote, number)?;
    let review = match review {
        Some(id) => id,
        None => {
            let data = graphql(
                remote,
                "mutation($pr: ID!) { addPullRequestReview(input: { pullRequestId: $pr }) { pullRequestReview { id } } }",
                json!({ "pr": pr }),
            )?;
            s(&data["addPullRequestReview"]["pullRequestReview"]["id"])
        }
    };
    graphql(
        remote,
        "mutation($review: ID!, $thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: { pullRequestReviewId: $review, pullRequestReviewThreadId: $thread, body: $body }) { comment { databaseId } } }",
        json!({ "review": review, "thread": node, "body": body }),
    )?;
    Ok(())
}

/// Pending comment `id` written again (#200).
pub fn edit_draft(remote: &WebRemote, number: u64, id: u64, body: &str) -> Result<()> {
    if crate::fixture::record(format!("edit-draft {number} {id} {body}"))? {
        return Ok(());
    }
    // REST does not know a comment that is not sent yet; GraphQL does, by its node id.
    let data = review_threads(remote, number)?;
    let node = (comment_ids(&data, &[(id, false)]).into_iter().next())
        .ok_or_else(|| anyhow!("This pending comment is no longer on GitHub"))?;
    graphql(
        remote,
        "mutation($id: ID!, $body: String!) { updatePullRequestReviewComment(input: { pullRequestReviewCommentId: $id, body: $body }) { pullRequestReviewComment { id } } }",
        json!({ "id": node, "body": body }),
    )?;
    Ok(())
}

pub fn delete_draft(remote: &WebRemote, number: u64, id: u64) -> Result<()> {
    if crate::fixture::record(format!("delete-draft {number} {id}"))? {
        return Ok(());
    }
    rest(remote, "DELETE", &format!("pulls/comments/{id}"), None)?;
    Ok(())
}

/// Opens a pull request from `source` into `target`; the branch must already be on GitHub.
pub fn create(
    remote: &WebRemote,
    source: &str,
    target: &str,
    title: &str,
    description: &str,
    options: &artoo_hosts_api::NewOptions,
) -> Result<Mr> {
    let artoo_hosts_api::NewOptions {
        draft,
        reviewers,
        labels,
        milestone,
        ..
    } = options;
    let draft = *draft;
    if crate::fixture::record(format!(
        "create {source} {target} {draft} r={} l={} m={} {title}",
        reviewers.join(","),
        labels.join(","),
        milestone.map(|m| m.to_string()).unwrap_or_default()
    ))? {
        return Ok(Mr {
            iid: 999,
            title: title.to_owned(),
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
    let value = rest(
        remote,
        "POST",
        "pulls",
        Some(
            &json!({ "title": title, "head": source, "base": target, "body": description, "draft": draft }),
        ),
    )?;
    let pull =
        parse_pull(&value).ok_or_else(|| anyhow!("GitHub answered without a pull request"))?;
    if !reviewers.is_empty() {
        // The request exists either way; a reviewer GitHub refuses is not worth failing it for.
        let _ = rest(
            remote,
            "POST",
            &format!("pulls/{}/requested_reviewers", pull.iid),
            Some(&json!({ "reviewers": reviewers })),
        );
    }
    // Labels and the milestone belong to the pull request's issue.
    if !labels.is_empty() || milestone.is_some() {
        let mut fields = json!({});
        if !labels.is_empty() {
            fields["labels"] = json!(labels);
        }
        if let Some(m) = milestone {
            fields["milestone"] = json!(m);
        }
        let _ = rest(
            remote,
            "PATCH",
            &format!("issues/{}", pull.iid),
            Some(&fields),
        );
    }
    Ok(pull)
}

/// The repository's labels in their colours.
pub fn labels(remote: &WebRemote) -> Result<Vec<Label>> {
    let value = match read_fixture("labels.json") {
        Some(v) => v?,
        None => crate::kept::of(&remote.base, "labels", || {
            get(remote, "labels?per_page=100")
        })?,
    };
    Ok(crate::json::parse_labels(&value))
}

/// The repository's open milestones, by number.
pub fn milestones(remote: &WebRemote) -> Result<Vec<artoo_hosts_api::Milestone>> {
    let value = match read_fixture("milestones.json") {
        Some(v) => v?,
        None => crate::kept::of(&remote.base, "milestones", || {
            get(remote, "milestones?state=open&per_page=100")
        })?,
    };
    Ok(value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let due = s(&m["due_on"]);
            Some(artoo_hosts_api::Milestone {
                id: m["number"].as_u64()?,
                title: s(&m["title"]),
                due: due.get(..10).map(str::to_owned),
            })
        })
        .collect())
}

/// The reviewers whose latest review asked for changes, by name: from the approvals query (each reviewer's latest
/// opinion, comments left out), so no request of its own.
fn changes_requested(remote: &WebRemote, number: u64) -> Vec<String> {
    if let Some(v) = read_fixture(&format!("reviews-{number}.json")) {
        return changes_in(&v.unwrap_or(Value::Null), "user");
    }
    let data = approvals_data(remote, number).unwrap_or(Value::Null);
    changes_in(
        &data["repository"]["pullRequest"]["latestOpinionatedReviews"]["nodes"],
        "author",
    )
}

/// The names in `reviews` (REST's `user`, GraphQL's `author`) whose latest opinion is a request for changes.
fn changes_in(value: &Value, who_key: &str) -> Vec<String> {
    let mut last: Vec<(String, String)> = Vec::new();
    for r in value.as_array().into_iter().flatten() {
        let state = s(&r["state"]);
        // A comment does not change where a reviewer stands.
        if state == "COMMENTED" {
            continue;
        }
        let name = who(&r[who_key]);
        last.retain(|(n, _)| *n != name);
        last.push((name, state));
    }
    last.into_iter()
        .filter(|(_, state)| state == "CHANGES_REQUESTED")
        .map(|(name, _)| name)
        .collect()
}

/// The user's unread notifications on pull requests of this repository, newest first.
pub fn todos(remote: &WebRemote) -> Result<Vec<Todo>> {
    let value = match read_fixture("notifications.json") {
        Some(v) => v?,
        // The account's, read once per host for every tab, 60 s (audit step 11).
        None => crate::kept::within(
            &crate::kept::host_of(&remote.base),
            "todos",
            crate::kept::TODOS_TTL,
            || get(remote, "notifications?participating=true&per_page=50"),
        )?,
    };
    Ok(parse_notifications(&value, &remote.base))
}

pub fn parse_notifications(value: &Value, base: &str) -> Vec<Todo> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["subject"]["type"] == "PullRequest")
        .filter_map(|n| {
            let api_url = s(&n["subject"]["url"]);
            let number: u64 = api_url.rsplit('/').next()?.parse().ok()?;
            Some(Todo {
                id: s(&n["id"]).parse().ok()?,
                // GitHub's reasons in GitLab's words, where they mean the same.
                action: match s(&n["reason"]).as_str() {
                    "mention" | "team_mention" => "mentioned".to_owned(),
                    "review_requested" => "review_requested".to_owned(),
                    "assign" => "assigned".to_owned(),
                    other => other.to_owned(),
                },
                iid: number,
                title: s(&n["subject"]["title"]),
                author: String::new(),
                body: String::new(),
                url: format!("{base}/pull/{number}"),
                created: epoch(&n["updated_at"]),
            })
        })
        .collect()
}

/// Marks a notification read because it was opened; its list is read again.
pub fn mark_todo_read(remote: &WebRemote, id: u64) -> Result<()> {
    if crate::fixture::record(format!("todo-read {id}"))? {
        return Ok(());
    }
    rest(
        remote,
        "PATCH",
        &format!("/notifications/threads/{id}"),
        None,
    )?;
    crate::kept::drop_of(&crate::kept::host_of(&remote.base), "todos");
    Ok(())
}

/// Marks a notification read.
pub fn mark_todo_done(remote: &WebRemote, id: u64) -> Result<()> {
    if crate::fixture::record(format!("todo-done {id}"))? {
        return Ok(());
    }
    rest(
        remote,
        "PATCH",
        &format!("/notifications/threads/{id}"),
        None,
    )?;
    crate::kept::drop_of(&crate::kept::host_of(&remote.base), "todos");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_requests_details_read_its_body_labels_and_milestone() {
        let p = json!({
            "body": "Why",
            "labels": [{ "name": "bug", "color": "d73a4a" }],
            "milestone": { "title": "v2", "due_on": "2026-11-01T07:00:00Z" },
            "assignees": [{ "login": "ada", "name": null }],
            "requested_reviewers": [{ "login": "bo" }]
        });
        let d = parse_details(&p);
        assert_eq!(d.description, "Why");
        assert_eq!(d.labels[0].color, Some(0xd73a4a));
        assert_eq!(d.milestone, Some(("v2".into(), Some("2026-11-01".into()))));
        assert_eq!(d.assignees, ["ada"]);
        assert_eq!(d.reviewers, ["bo"]);
    }

    fn remote(base: &str) -> WebRemote {
        WebRemote {
            base: base.into(),
            github: true,
        }
    }

    #[test]
    fn ones_merged_pull_requests_are_searched_for() {
        use crate::fixture::TEST_FIXTURE;
        use artoo_hosts_api::{MrState, Whose};
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(dir.path().join("github")).unwrap();
        let pull = |number: u64, login: &str, merged: bool| {
            json!({
                "number": number, "title": format!("PR {number}"), "user": {"login": login},
                "head": {"ref": "topic", "sha": "abc"}, "base": {"ref": "main"},
                "state": "closed", "merged_at": merged.then_some("2026-10-01T00:00:00Z"),
                "merge_commit_sha": "def", "requested_reviewers": [{"login": "me"}],
            })
        };
        let all = json!([
            pull(4, "me", true),
            pull(3, "ann", true),
            pull(2, "me", false)
        ]);
        std::fs::write(dir.path().join("github/pulls-closed.json"), all.to_string()).unwrap();
        TEST_FIXTURE.with(|f| *f.borrow_mut() = Some(dir.path().to_owned()));
        let at = remote("https://github.com/o/r");
        let mine = list_past(&at, MrState::Merged, &Whose::Author("me".into()), None).unwrap();
        assert_eq!((mine.list.len(), mine.next, mine.total), (1, None, Some(1)));
        let m = &mine.list[0];
        assert_eq!(
            (m.iid, m.source.as_str(), m.state),
            (4, "topic", MrState::Merged)
        );
        assert_eq!(m.merged_with.as_deref(), Some("def"));
        assert_eq!(m.reviewers, ["me"]);
        let closed = list_past(&at, MrState::Closed, &Whose::Author("me".into()), None).unwrap();
        assert_eq!(closed.list.iter().map(|m| m.iid).collect::<Vec<_>>(), [2]);
        let reviewed = list_past(&at, MrState::Merged, &Whose::Reviewer("me".into()), None);
        assert_eq!(reviewed.unwrap().total, Some(2));
        TEST_FIXTURE.with(|f| *f.borrow_mut() = None);
    }

    #[test]
    fn a_repository_says_the_ways_it_merges() {
        use artoo_hosts_api::Method;
        let pull = json!({
            "mergeable_state": "blocked", "mergeable": true, "node_id": "PR_1",
            "auto_merge": {"merge_method": "squash"},
        });
        let repo = json!({
            "allow_merge_commit": false, "allow_squash_merge": true, "allow_rebase_merge": true,
            "allow_auto_merge": true, "delete_branch_on_merge": true, "permissions": {"push": true},
        });
        let host = parse_merge_state(&pull, &repo);
        assert_eq!(host.methods, [Method::Squash, Method::Rebase]);
        assert!(host.auto_set && host.auto_allowed && host.deletes_itself && host.can);
        assert_eq!(
            (host.status.as_str(), host.node.as_str()),
            ("blocked", "PR_1")
        );
        // A token that cannot read the settings is told every way.
        assert_eq!(parse_merge_state(&pull, &Value::Null).methods.len(), 3);
    }

    #[test]
    fn github_com_and_enterprise_have_their_api() {
        let (rest, graphql, repo) = api(&remote("https://github.com/Thernal/artoo")).unwrap();
        assert_eq!(rest, "https://api.github.com");
        assert_eq!(graphql, "https://api.github.com/graphql");
        assert_eq!(repo, "Thernal/artoo");
        let (rest, graphql, _) = api(&remote("https://git.corp.example/a/b")).unwrap();
        assert_eq!(rest, "https://git.corp.example/api/v3");
        assert_eq!(graphql, "https://git.corp.example/api/graphql");
    }

    #[test]
    fn pulls_read_as_requests() {
        let value = json!([{
            "number": 12, "title": "Add retries", "draft": true,
            "user": {"login": "ann"}, "html_url": "https://github.com/o/r/pull/12",
            "head": {"ref": "retry", "sha": "abc"}, "base": {"ref": "main"},
            "created_at": "2026-10-01T10:00:00Z", "updated_at": "2026-10-02T10:00:00Z",
            "requested_reviewers": [{"login": "bob"}, {"login": "cy", "name": "Cy Moss"}]
        }]);
        let prs = parse_pulls(&value);
        assert_eq!(prs.len(), 1);
        let p = &prs[0];
        assert_eq!(
            (p.iid, p.source.as_str(), p.target.as_str()),
            (12, "retry", "main")
        );
        assert_eq!((p.head.as_str(), p.author_login.as_str()), ("abc", "ann"));
        assert!(p.draft);
        assert_eq!(p.reviewers, ["bob", "cy"]);
        assert_eq!(
            (p.reviewer_name("bob"), p.reviewer_name("cy")),
            (None, Some("Cy Moss"))
        );
    }

    #[test]
    fn a_pulls_size_is_its_files_lines_and_commits() {
        let p = json!({ "changed_files": 4, "additions": 50, "deletions": 9, "commits": 2 });
        assert_eq!(parse_size(&p), Some((4, 50, 9, 2)));
        assert_eq!(parse_size(&json!({ "changed_files": 0 })), None);
    }

    #[test]
    fn a_pull_read_through_graphql_names_its_author_and_reviewers() {
        let node = json!({
            "number": 7, "title": "Retry", "state": "OPEN", "isDraft": false,
            "author": {"login": "ann", "name": "Ann Vale"},
            "headRefName": "retry", "headRefOid": "abc", "baseRefName": "main",
            "comments": {"totalCount": 2},
            "reviewRequests": {"nodes": [
                {"requestedReviewer": {"login": "bob", "name": "Bob Reed"}},
                {"requestedReviewer": {}}
            ]}
        });
        let prs = parse_pulls(&Value::Array(vec![rest_shape(&node)]));
        let p = &prs[0];
        assert_eq!(
            (p.author.as_str(), p.author_login.as_str()),
            ("Ann Vale", "ann")
        );
        assert_eq!(p.reviewers, ["bob"]);
        assert_eq!(p.reviewer_name("bob"), Some("Bob Reed"));
        assert_eq!((p.state, p.comments), (artoo_hosts_api::MrState::Opened, 2));
    }

    /// GitHub refuses a query that could answer more than 500 000 nodes, whatever there is to answer.
    #[test]
    fn no_query_asks_for_more_nodes_than_github_gives() {
        for query in [THREADS, REACTIONS, ISSUE_REACTIONS, APPROVALS, PENDING] {
            let (mut most, mut open, mut asked) = (0u64, vec![1u64], None);
            for (i, c) in query.char_indices() {
                if query[i..].starts_with("first: ") {
                    let n: String = query[i + 7..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect();
                    asked = n.parse::<u64>().ok();
                }
                match c {
                    '{' => {
                        let here = open.last().unwrap() * asked.take().unwrap_or(1);
                        most = most.max(here);
                        open.push(here);
                    }
                    '}' => drop(open.pop()),
                    _ => {}
                }
            }
            // The ids given are a hundred at most.
            let given = if query.contains("$ids") { 100 } else { 1 };
            assert!(most * given < 250_000, "{most} nodes: {query}");
        }
    }

    #[test]
    fn every_reaction_has_its_name_in_both_apis() {
        for (rest, graphql) in [
            ("+1", "THUMBS_UP"),
            ("-1", "THUMBS_DOWN"),
            ("laugh", "LAUGH"),
            ("hooray", "HOORAY"),
            ("confused", "CONFUSED"),
            ("heart", "HEART"),
            ("rocket", "ROCKET"),
            ("eyes", "EYES"),
        ] {
            assert!(reaction_name(rest).is_some(), "{rest}");
            assert_eq!(reaction_name(rest), reaction_name(graphql));
        }
    }

    #[test]
    fn reactions_are_asked_for_by_the_comments_shown() {
        let data = json!({"repository": {"pullRequest": {"reviewThreads": {"nodes": [
            {"comments": {"nodes": [{"id": "A", "databaseId": 1}, {"id": "B", "databaseId": 2}]}},
            {"comments": {"nodes": [{"id": "C", "databaseId": 3}]}}
        ]}}}});
        assert_eq!(
            comment_ids(&data, &[(1, false), (2, true), (3, false)]),
            ["A", "C"]
        );
    }

    fn threads_data() -> Value {
        json!({"repository": {"pullRequest": {"reviewThreads": {"nodes": [
            {"id": "T1", "isResolved": true, "path": "src/a.rs", "line": 7, "diffSide": "RIGHT",
             "resolvedBy": {"login": "bob", "name": "Bob"},
             "comments": {"nodes": [
                {"databaseId": 101, "body": "Clamp it", "createdAt": "2026-10-01T10:00:00Z",
                 "author": {"login": "ann", "name": "Ann"}, "pullRequestReview": {"state": "COMMENTED"}},
                {"databaseId": 102, "body": "Done", "createdAt": "2026-10-01T11:00:00Z",
                 "author": {"login": "bob"}, "pullRequestReview": {"state": "COMMENTED"}},
                {"databaseId": 103, "body": "my reply, unpublished", "createdAt": "2026-10-01T12:30:00Z",
                 "author": {"login": "me"}, "pullRequestReview": {"state": "PENDING"}}
             ]}},
            {"id": "T2", "isResolved": false, "path": "src/b.rs", "line": null, "originalLine": 3,
             "diffSide": "LEFT",
             "comments": {"nodes": [
                {"databaseId": 201, "body": "mine, unpublished", "createdAt": "2026-10-01T12:00:00Z",
                 "author": {"login": "me"}, "pullRequestReview": {"state": "PENDING"}}
             ]}}
        ]}}}})
    }

    #[test]
    fn threads_and_pending_comments_come_apart() {
        let issue = json!([{"id": 9, "body": "LGTM", "user": {"login": "carl"},
                            "created_at": "2026-10-01T09:00:00Z"}]);
        let threads = parse_threads(&threads_data(), &issue);
        assert_eq!(threads.len(), 2);
        let t = &threads[0];
        assert_eq!(t.id, "T1|101");
        assert_eq!((t.new_line, t.old_line), (Some(7), None));
        assert!(t.resolved && t.resolvable);
        assert_eq!(t.resolved_by, Some(("Bob".into(), "bob".into())));
        assert_eq!(t.notes.len(), 2);
        assert_eq!(threads[1].id, "issue|9");
        assert!(!threads[1].resolvable);
        let drafts = parse_drafts(&threads_data());
        assert_eq!(drafts.len(), 2);
        // A pending comment in a published thread replies to it (#166); one alone opens its own.
        assert_eq!(
            (drafts[0].id, drafts[0].reply_to.as_deref()),
            (103, Some("T1|101"))
        );
        assert_eq!(
            (drafts[1].id, drafts[1].new_line, drafts[1].old_line),
            (201, None, Some(3))
        );
        assert_eq!(drafts[1].reply_to, None);
    }

    #[test]
    fn checks_add_up_to_one_state() {
        let runs = json!([
            {"name": "build", "status": "completed", "conclusion": "success", "html_url": "u1"},
            {"name": "test", "status": "completed", "conclusion": "failure", "html_url": "u2"}
        ]);
        let p = parse_checks(&runs, &json!([]), "page".into()).unwrap();
        assert_eq!(p.status, "failed");
        assert_eq!(p.failed, [("test".to_owned(), "u2".to_owned())]);
        let running = json!([
            {"name": "build", "status": "completed", "conclusion": "success"},
            {"name": "test", "status": "in_progress"},
            {"name": "lint", "status": "queued"}
        ]);
        let p = parse_checks(&running, &json!([]), String::new()).unwrap();
        assert_eq!(p.status, "running");
        // How far it is: one of three finished, the first running named (Design round 69 A5).
        assert_eq!(
            p.progress.map(|g| (g.done, g.total, g.now)),
            Some((1, 3, "test".to_owned()))
        );
        assert_eq!(p.failed, []);
        assert!(parse_checks(&json!([]), &json!([]), String::new()).is_none());
    }

    #[test]
    fn force_pushes_make_versions() {
        let data = json!({"repository": {"pullRequest": {
            "createdAt": "2026-10-01T10:00:00Z", "baseRefOid": "base", "headRefOid": "c3",
            "timelineItems": {"nodes": [
                {"createdAt": "2026-10-02T10:00:00Z", "beforeCommit": {"oid": "c1"}, "afterCommit": {"oid": "c2"}},
                {"createdAt": "2026-10-03T10:00:00Z", "beforeCommit": {"oid": "c2"}, "afterCommit": {"oid": "c3"}}
            ]}
        }}});
        let heads: Vec<String> = parse_versions(&data).into_iter().map(|p| p.head).collect();
        assert_eq!(heads, ["c1", "c2", "c3"]);
    }

    #[test]
    fn approvals_are_each_reviewers_latest_opinion() {
        let data = json!({"viewer": {"login": "me"}, "repository": {"pullRequest": {
            "author": {"login": "ann"},
            "latestOpinionatedReviews": {"nodes": [
                {"state": "APPROVED", "author": {"login": "me", "name": "Me"}},
                {"state": "CHANGES_REQUESTED", "author": {"login": "bob"}}
            ]}
        }}});
        let a = parse_approvals(&data);
        assert_eq!(a.by, ["Me"]);
        assert!(a.mine && a.can);
    }

    #[test]
    fn notifications_on_pulls_become_todos() {
        let value = json!([
            {"id": "77", "reason": "review_requested", "updated_at": "2026-10-01T10:00:00Z",
             "subject": {"type": "PullRequest", "title": "Add retries",
                         "url": "https://api.github.com/repos/o/r/pulls/12"}},
            {"id": "78", "reason": "mention",
             "subject": {"type": "Issue", "title": "x", "url": "https://api.github.com/repos/o/r/issues/3"}}
        ]);
        let todos = parse_notifications(&value, "https://github.com/o/r");
        assert_eq!(todos.len(), 1);
        assert_eq!((todos[0].id, todos[0].iid), (77, 12));
        assert_eq!(todos[0].action, "review_requested");
        assert_eq!(todos[0].url, "https://github.com/o/r/pull/12");
    }

    /// Reads a public repository's pull requests from the real GitHub: every query's shape.
    /// `GITHUB_TOKEN=… cargo test live_reads -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_reads() {
        let r = remote("https://github.com/zed-industries/zed");
        let prs = list(&r).unwrap();
        assert!(!prs.is_empty());
        println!(
            "{} open pull requests; first #{} {}",
            prs.len(),
            prs[0].iid,
            prs[0].title
        );
        // Pull requests with fresh comments on lines: the newest line comments say which.
        let recent = get(&r, "pulls/comments?sort=created&direction=desc&per_page=30").unwrap();
        let mut numbers: Vec<u64> = Vec::new();
        for c in recent.as_array().unwrap() {
            let n = s(&c["pull_request_url"])
                .rsplit('/')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            if !numbers.contains(&n) {
                numbers.push(n);
            }
        }
        let mut seen_thread = false;
        for p in prs.iter().filter(|p| numbers.contains(&p.iid)).take(4) {
            let threads = threads(&r, p.iid).unwrap();
            let lines = threads.iter().filter(|t| t.path.is_some()).count();
            let versions = versions(&r, p.iid).unwrap();
            let checks = pipeline(&r, p.iid).unwrap();
            let notes: Vec<(u64, bool)> = threads
                .iter()
                .flat_map(|t| t.notes.iter().map(|n| (n.id, t.path.is_none())))
                .collect();
            let awards = awards(&r, p.iid, &notes).unwrap();
            println!(
                "  {} notes, {} with reactions",
                notes.len(),
                awards.values().filter(|a| !a.is_empty()).count()
            );
            details(&r, p.iid).unwrap();
            size(&r, p.iid).unwrap();
            let approvals = approvals(&r, p.iid).unwrap();
            println!(
                "#{}: {} threads ({lines} on lines), {} versions, checks {:?}, approved by {:?}",
                p.iid,
                threads.len(),
                versions.len(),
                checks.map(|c| c.status),
                approvals.by
            );
            assert_eq!(
                versions.last().map(|v| v.head.as_str()),
                Some(p.head.as_str())
            );
            seen_thread |= lines > 0;
        }
        assert!(
            seen_thread,
            "no review thread on the pull requests with line comments"
        );
        assert!(!username(&r).unwrap().is_empty());
    }
}
