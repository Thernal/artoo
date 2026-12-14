//! What a case finds in the app's data folder, written as the app keeps it: the reviewer's comments for agents (their
//! drafts among them), the Inbox's done notifications, the menu's groups. `{repo}` and `{repo_key}` stand for the
//! case's repository (`run::draw`).

use crate::scene::Case;
use crate::world::{HOUR, MIN, NOW};

use artoo_agents_api::comment::{
    Answered, Comment, Form, FormKind, FormOption, Reply, Sent, State,
};

pub const VM: &str = "app/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt";

#[allow(clippy::too_many_arguments)]
fn comment(
    id: u64,
    path: &str,
    line: u32,
    code: &str,
    body: &str,
    ago: i64,
    state: State,
    branch: &str,
    page: &str,
) -> Comment {
    Comment {
        id,
        path: path.into(),
        line,
        code: code.into(),
        body: body.into(),
        at: "main".into(),
        written: NOW - ago,
        state,
        branch: Some(branch.into()),
        page: Some(page.into()),
        ..Comment::default()
    }
}

/// The reviewer's comments for agents on the project: two drafts not sent (one in Code, one under Branches), one
/// sent and waiting, one the agent addressed.
pub fn agent_comments(c: &mut Case) {
    let list = vec![
        comment(
            1,
            VM,
            12,
            "            is Result.Err -> LoginState.Failed(result.error.message ?: \"Sign-in failed\")",
            "Take the message from `LoginStrings.ERROR`, not a literal.",
            2 * HOUR,
            State::Draft,
            "main",
            "code",
        ),
        comment(
            2,
            "README.md",
            7,
            "    ./gradlew build",
            "Say which JDK the build needs.",
            40 * MIN,
            State::Draft,
            "feature/login-state",
            "branches",
        ),
        comment(
            3,
            "app/src/main/kotlin/com/acme/payments/network/Retry.kt",
            7,
            "        delay(500)",
            "Back off: 0.5 s, then 1 s, then 2 s.",
            5 * HOUR,
            State::Sent,
            "main",
            "code",
        ),
        comment(
            4,
            "docs/architecture.md",
            3,
            "Screens hold a view model; view models call repositories; repositories call the network.",
            "Add the use cases between view models and repositories.",
            26 * HOUR,
            State::Addressed,
            "main",
            "code",
        ),
    ];
    c.data(
        "comments/{repo_key}.json",
        serde_json::to_string_pretty(&list).unwrap_or_default(),
    );
}

/// A note for your agent on Code's `network/` folder, not sent: the folder's page heads with it (Design round 89, C6).
pub fn folder_note(c: &mut Case) {
    let list = vec![comment(
        21,
        "app/src/main/kotlin/com/acme/payments/network/",
        0,
        "",
        "Every call in `network/` retries by hand with `delay(500)`. Move them onto one backoff and delete the loops.",
        10 * MIN,
        State::Draft,
        "main",
        "code",
    )];
    c.data(
        "comments/{repo_key}.json",
        serde_json::to_string_pretty(&list).unwrap_or_default(),
    );
}

/// A Claude Code session listening on the project's `feature/login-state`, with what is between you: a question with
/// its form open and a comment it says it did (Needs you), one it works on, a draft for it, two done (round 75).
pub fn agent_session(c: &mut Case) {
    let chat = serde_json::json!({
        "session": "s1",
        "agent": "Claude Code",
        "repo": "{repo}",
        "project": "{repo}",
        "branch": "feature/login-state",
        "title": "login-state",
        "pid": 1,
        "watcher": 1,
        "beat": NOW,
    });
    c.data("agents/chats/s1.json", chat.to_string());
    let sent = |at: i64| {
        Some(Sent {
            session: "s1".into(),
            title: "login-state".into(),
            batch: format!("b{at}"),
            delivered: true,
            at,
        })
    };
    let reply = |uid: &str, body: &str, at: i64, form: Option<Form>| Reply {
        uid: uid.into(),
        body: body.into(),
        form,
        at,
        answered: None,
    };
    let option = |label: &str, on: bool| FormOption {
        label: label.into(),
        on,
        ..FormOption::default()
    };
    let mut asks = comment(
        11,
        VM,
        12,
        "        state = when (val result = auth.signIn(email, password)) {",
        "Keep the last form so Retry can resend it.",
        30 * MIN,
        State::Sent,
        "feature/login-state",
        "code",
    );
    asks.sent = sent(NOW - 25 * MIN);
    // A question answered before it, the pick and a word with it (Design round 70, C2).
    let mut first = reply(
        "r10",
        "Retry from the toast, or from the form?",
        NOW - 20 * MIN,
        Some(Form {
            kind: FormKind::One,
            options: vec![
                option("From the toast", false),
                option("From the form", false),
            ],
        }),
    );
    first.answered = Some(Answered {
        picks: vec![0],
        note: "keep the toast short.".into(),
        ..Answered::default()
    });
    asks.replies = vec![
        first,
        reply(
            "r11",
            "That touches three places. Which should I do?",
            NOW - 5 * MIN,
            Some(Form {
                kind: FormKind::Many,
                options: vec![
                    option("Set `lastForm` in `submit`", true),
                    option("Clear it on success", true),
                    option("Add a test: retry after a failure", true),
                    option("Rename `Done` to `Signed`", false),
                ],
            }),
        ),
    ];
    let mut did = comment(
        12,
        "README.md",
        7,
        "    ./gradlew build",
        "Say which JDK the build needs.",
        50 * MIN,
        State::Addressed,
        "feature/login-state",
        "branches",
    );
    did.sent = sent(NOW - 45 * MIN);
    did.replies = vec![reply(
        "r12",
        "README says JDK 17 now, and `gradle.properties` pins it.",
        NOW - 2 * MIN,
        None,
    )];
    let mut working = comment(
        13,
        "app/src/main/kotlin/com/acme/payments/network/Retry.kt",
        7,
        "        delay(500)",
        "Back off: 0.5 s, then 1 s, then 2 s.",
        HOUR,
        State::Sent,
        "feature/login-state",
        "code",
    );
    working.sent = sent(NOW - 40 * MIN);
    let draft = comment(
        14,
        VM,
        20,
        "        _state.value = LoginState.Loading",
        "Show the spinner only after 300 ms.",
        10 * MIN,
        State::Draft,
        "feature/login-state",
        "code",
    );
    let done = |id: u64, path: &str, line: u32, body: &str, ago: i64| {
        let mut c = comment(
            id,
            path,
            line,
            "",
            body,
            ago,
            State::Resolved,
            "feature/login-state",
            "code",
        );
        c.sent = sent(NOW - ago + MIN);
        c
    };
    let list = vec![
        asks,
        did,
        working,
        draft,
        done(15, VM, 30, "Name the error state `Failed`.", 3 * HOUR),
        done(16, "README.md", 3, "Link the architecture page.", 4 * HOUR),
    ];
    c.data(
        "comments/{repo_key}.json",
        serde_json::to_string_pretty(&list).unwrap_or_default(),
    );
}

/// The project's chats (Design round 75 D1): `agent_session`'s, a Codex one listening on main, and two that ended
/// yesterday with nothing waiting — the quiet ones; the list is on screen, more than one being here.
pub fn agent_chats(c: &mut Case) {
    agent_session(c);
    let chat = |session: &str, agent: &str, branch: &str, title: &str, ago: i64| {
        serde_json::json!({
            "session": session,
            "agent": agent,
            "repo": "{repo}",
            "project": "{repo}",
            "branch": branch,
            "title": title,
            "pid": 1,
            "watcher": if agent == "Codex" { 0 } else { 1 },
            "beat": NOW - ago,
        })
        .to_string()
    };
    c.data(
        "agents/chats/s2.json",
        chat("s2", "Codex", "main", "Round money half-even", 0),
    );
    c.data(
        "agents/chats/s3.json",
        chat(
            "s3",
            "Claude Code",
            "feature/retry-backoff",
            "Payment retry with backoff",
            5 * HOUR,
        ),
    );
    c.data(
        "agents/chats/s4.json",
        chat(
            "s4",
            "Claude Code",
            "main",
            "Explain the README's build",
            7 * HOUR,
        ),
    );
}

/// Six requests open under Merge requests (`nav.txt`, #246), on request 398's page, in groups three deep: Refunds
/// holding a page and Ledger, Ledger holding a page and Rates; Docs folded; 398 and 405 in no group.
pub fn groups(c: &mut Case) {
    let page = |n: u64| format!("requests.request{{\"number\":{n}}}");
    let tree = serde_json::json!({
        "tabs": [["requests", [
            {"name": "Refunds", "kids": [
                page(412),
                {"name": "Ledger", "kids": [page(390), {"name": "Rates", "kids": [page(386)]}]},
            ]},
            {"name": "Docs", "shut": true, "kids": [page(399)]},
        ]]],
        "shared": [],
    });
    let open: Vec<String> = [398, 412, 390, 386, 399, 405].map(page).to_vec();
    // The project, the space on screen (Merge requests, the fourth kept), each kept space's page, the open pages,
    // their groups.
    c.data(
        "nav.txt",
        format!(
            "{{repo_key}}\t3\t-\t-\t-\t{}\t{}\ttree={tree}\n",
            page(398),
            open.join(" ")
        ),
    );
}

/// Pages in groups as `groups` has them, 398 and 405 in Release 2.5, a group of the Groups tab, and 390 and 386
/// pinned to every project (`pinned.json`): Pinned after the places, Groups after Open (Design round 77).
pub fn groups_shared(c: &mut Case) {
    let page = |n: u64| format!("requests.request{{\"number\":{n}}}");
    let tree = serde_json::json!({
        "tabs": [["requests", [
            {"name": "Refunds", "kids": [page(412), {"name": "Ledger", "kids": []}]},
            {"name": "Docs", "shut": true, "kids": [page(399)]},
        ]]],
        "shared": [{"name": "Release 2.5", "kids": [page(405), page(398)]}],
    });
    let open: Vec<String> = [398, 412, 399, 405, 390, 386].map(page).to_vec();
    c.data(
        "nav.txt",
        format!(
            "{{repo_key}}\t3\t-\t-\t-\t{}\t{}\ttree={tree}\n",
            page(398),
            open.join(" ")
        ),
    );
    let pin = |n: u64, label: &str| serde_json::json!({"project": "{repo}", "item": page(n), "label": label});
    c.data(
        "pinned.json",
        serde_json::json!({"pins": [
            pin(390, "!390 Round money half-even"),
            pin(386, "!386 Cache the rates"),
        ]})
        .to_string(),
    );
}

/// A newer release than the app, as GitHub lists it (`ARTOO_RELEASES_FIXTURE`): its notes, then its commits.
pub fn releases(c: &mut Case) {
    let body = "Pages remember where you left them, and the Agents window lists the drafts no session has taken.\n\n\
                ### Commits\n\n\
                - feat(pages): a page reopens where it was left\n\
                - feat(agents): the drafts not sent, listed first\n\
                - fix(requests): an approval box no longer aborts the debug build\n";
    let list = serde_json::json!([{
        "tag_name": "release/v99.0.0",
        "body": body,
        "html_url": "https://github.example.com/acme/artoo/releases/tag/release/v99.0.0",
        "draft": false,
        "prerelease": false,
        "published_at": crate::host::when(2 * HOUR),
    }]);
    c.home.push((
        "releases.json".to_owned(),
        serde_json::to_string_pretty(&list).unwrap_or_default(),
    ));
    c.set("ARTOO_RELEASES_FIXTURE", "{home}/releases.json");
}

/// Reports sent from here (Design round 68, A1 to A4): one received and private, one answered and one fixed, both
/// public, one archived.
pub fn reports(c: &mut Case) {
    let report = |id: &str, ago: i64, title: &str, state: &str, public: bool, archived: bool| {
        let mut r = serde_json::json!({
            "id": id,
            "at": NOW - ago,
            "title": title,
            "state": state,
            "url": if public { format!("https://reports.example.com/{id}") } else { String::new() },
        });
        if archived {
            r["archived"] = true.into();
        }
        r
    };
    let mut scrolled = report(
        "R-214",
        2 * 24 * HOUR,
        "Changes forgets where I scrolled",
        "answered",
        true,
        false,
    );
    scrolled["description"] =
        "I scroll to a file in Changes, open Overview, come back: the list is at the top again."
            .into();
    scrolled["with"] = serde_json::json!(["Device info", "The logs", "The screenshot"]);
    // The team's answer, as its thread (Design round 68, A3).
    scrolled["answers"] = serde_json::json!([{
        "from": "team",
        "body": "Thanks: it is the Changes tab losing its list on a tab switch. Fixed for 2.1.2; it keeps the file \
                 and the scroll.",
        "at": NOW - 24 * HOUR,
    }]);
    let list = serde_json::json!([
        report(
            "R-231",
            3 * HOUR,
            "Search misses the comments' text",
            "received",
            false,
            false
        ),
        scrolled,
        report(
            "R-187",
            14 * 24 * HOUR,
            "A crash when a branch is deleted remotely",
            "fixed in 2.1.1",
            true,
            false,
        ),
        report(
            "R-160",
            30 * 24 * HOUR,
            "The palette opens behind the window",
            "closed",
            true,
            true
        ),
    ]);
    c.data("reports.json", list.to_string());
}

/// Claude Code's notes on `feature/login-state`, as `open_changes` leaves them (Design round 90, B1): a summary of the
/// whole and three notes on the branch's lines — the guard, the error's words, where the words live.
pub fn agent_notes(c: &mut Case) {
    let strings = "app/src/main/kotlin/com/acme/payments/login/LoginStrings.kt";
    let note = |id: u64, path: &str, line: u32, code: &str, body: &str| serde_json::json!({ "id": id, "path": path, "line": line, "code": code, "body": body });
    let notes = serde_json::json!([{
        "uid": "n1",
        "agent": "Claude Code",
        "at": NOW - 10 * MIN,
        "on": { "kind": "head", "name": "feature/login-state", "commit": "" },
        "summary": "Sign-in now stops on a blank field before it calls the server, and the error's fallback words live \
                    in `LoginStrings`, so the screen and its toast say the same.",
        "notes": [
            note(
                1,
                VM,
                10,
                "        if (email.isBlank() || password.isBlank()) return",
                "A blank field no longer reaches the server: the guard returns before `Loading`.",
            ),
            note(
                2,
                VM,
                14,
                "            is Result.Err -> LoginState.Failed(result.error.message ?: LoginStrings.ERROR)",
                "The fallback moved to `LoginStrings`; the server's message still wins when it sends one.",
            ),
            note(
                3,
                strings,
                4,
                "    const val ERROR = \"Sign-in failed\"",
                "One place for the words. `RETRY` is for the button the next change adds.",
            ),
        ],
    }]);
    c.data(
        "notes/{repo_key}.json",
        serde_json::to_string_pretty(&notes).unwrap_or_default(),
    );
}
