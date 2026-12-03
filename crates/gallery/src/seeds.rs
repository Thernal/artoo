//! What a case finds in the app's data folder, written as the app keeps it: the reviewer's comments for agents (their
//! drafts among them), the Inbox's done notifications, the menu's groups. `{repo}` and `{repo_key}` stand for the
//! case's repository (`run::draw`).

use crate::scene::Case;
use crate::world::{HOUR, MIN, NOW};

use artoo_agents_api::comment::{Comment, State};

const VM: &str = "app/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt";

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
