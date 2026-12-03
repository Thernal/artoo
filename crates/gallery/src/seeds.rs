//! What a case finds in the app's data folder, written as the app keeps it: the reviewer's comments for agents (their
//! drafts among them), the Inbox's done notifications, the menu's groups. `{repo}` and `{repo_key}` stand for the
//! case's repository (`run::draw`).

use crate::scene::Case;
use crate::world::{HOUR, MIN, NOW};

use artoo_agents_api::comment::{Comment, State};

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
