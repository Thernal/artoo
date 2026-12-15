//! The catalogue: every state of the app the gallery draws, and the axes each varies on.

use crate::scene::{Axis, Case, Repo, Scene};
use crate::world::World;

const KEYS: &str = "ARTOO_SNAPSHOT_KEYS";

/// The world's size and shape: the everyday project, a new one, a busy one, one where every text is long.
fn data() -> Axis {
    Axis::new("data")
        .value("typical", |_| {})
        .value("empty", |c| c.world = World::empty())
        .value("many", |c| c.world = World::many())
        .value("long", |c| c.world = World::long())
}

/// A choice of views, each its own picture.
fn views(name: &'static str, items: &[&'static str]) -> Axis {
    let mut axis = Axis::new(name);
    for item in items {
        let item = *item;
        axis = axis.value(item, move |c: &mut Case| c.view(item));
    }
    axis
}

fn keys(c: &mut Case, keys: &str) {
    c.set(KEYS, keys);
}

/// Merge request `iid` open on its Overview.
fn request(c: &mut Case, iid: u64) {
    c.set("ARTOO_SNAPSHOT_MR", iid.to_string());
}

/// The login request's changes: its view model, three pushes, discussions on its lines. ⌃⇥ twice: Overview, Commits,
/// Changes.
fn changes(c: &mut Case) {
    request(c, 398);
    keys(c, "ctrl-tab ctrl-tab");
}

const VM: &str = "app/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt";

/// Files open in Code, the last previewed: opening them is going to Code, so no key goes there after.
fn code(c: &mut Case, files: &str) {
    c.set("ARTOO_SNAPSHOT_CODE", files);
    c.env.retain(|(k, _)| k != KEYS);
}

/// A choice of values of one knob, each its own picture.
fn knob(name: &'static str, key: &'static str, items: &[(&'static str, &'static str)]) -> Axis {
    let mut axis = Axis::new(name);
    for (value, set) in items {
        let set = *set;
        axis = axis.value(value, move |c: &mut Case| c.set(key, set));
    }
    axis
}

/// A row of the open pages right-clicked (`request:<number>`, `group:<name>`, at `@x,y` where the seeded row is in
/// window points), then the second menus a pointer
/// resting on each of `path`'s labels opens (`Move to>Refunds`), none when it is empty.
fn row_menu(c: &mut Case, row: &str, path: &str) {
    c.set("ARTOO_SNAPSHOT_MENU", row);
    if !path.is_empty() {
        c.set("ARTOO_SNAPSHOT_SUBMENU", path);
    }
}

/// The Terminal plugin loaded: in a snapshot it runs zsh as "you" in the case's home, whose `.zshrc` (read last) gives
/// a prompt of the folder alone and keeps no history. Its views act 2.5 s after they open: the keys wait for them.
fn terminal(c: &mut Case) {
    c.plugin = Some("terminal");
    c.home.push((
        ".zshrc".into(),
        "PROMPT='%1~ %# '\nRPROMPT=''\nunset HISTFILE\n".into(),
    ));
    keys(c, "wait wait wait");
}

/// A server's last lines as Terminal keeps them at a quit, its colours as escapes: the command, Gradle's tasks, a log.
const SERVER_LINES: &str = "\x1b[32mpayments-service\x1b[0m % ./gradlew :api:run\r
\x1b[2m> Task :core:money:compileKotlin UP-TO-DATE\x1b[0m\r
\x1b[2m> Task :api:run\x1b[0m\r
10:39:00.871 \x1b[34mINFO\x1b[0m  Config   Profile local, database payments_dev on localhost:5432\r
10:39:00.982 \x1b[34mINFO\x1b[0m  Flyway   Schema up to date at version 41\r
10:39:01.284 \x1b[34mINFO\x1b[0m  Server   Listening on http://localhost:8080\r
10:41:07.669 \x1b[33mWARN\x1b[0m  Ledger   Retry 1 of 3 for capture cap_8Lm4 (timeout)\r
10:47:11.903 \x1b[31mERROR\x1b[0m Refunds  Partial refund of 9.99 rounds to 10.00 on a split capture\r
10:47:12.552 \x1b[34mINFO\x1b[0m  Http     GET /health 200 1ms";

/// The Tasks plugin loaded on a copy of its fixture.
fn tasks(c: &mut Case) {
    c.plugin = Some("tasks");
    c.copies.push(("../Tasks/fixtures", "tasks-fixture"));
    c.set("ARTOO_TASKS_FIXTURE", "{work}/tasks-fixture");
    // The project reads the invented Jira, as `projects.txt` links them: the repository, with and without its `/`.
    c.files.push((
        "tasks-fixture/projects.txt".into(),
        "{repo}\tacme.atlassian.net\n{repo}/\tacme.atlassian.net\n".into(),
    ));
}

/// A window as tall as a laptop's screen lets it be, to see more of a long page.
const TALL: (u32, u32) = (1480, 1080);

/// The team's hosts as the hosts' fixture answers them (`team.json`, `crates/hosts/src/team.rs`): GitHub with a
/// private plugin, a GitLab whose token was refused.
const TEAM_HOSTS: &str = r#"{"hosts": [
  {"host": "github.com", "who": "you", "repos": [
    {"full_name": "acme/artoo-acme-jira", "name": "artoo-acme-jira", "owner": "platform",
     "description": "Jira with our own fields and ticket rules", "stars": 0, "private": true,
     "url": "https://github.com/acme/artoo-acme-jira", "license": "MIT", "pushed": 1763000000}
  ]},
  {"host": "gitlab.payments-platform-eng.example.com", "who": "you", "refused": "401: the token was refused"}
]}"#;

/// Two drafts as the Tasks plugin keeps them (`kept.json`, `../Tasks/src/keep.rs`): a task an hour old, a story of
/// yesterday.
const KEPT_DRAFTS: &str = r#"{"drafts": [
  {"id": 1, "site": "acme.atlassian.net", "project": "PAY Payments", "kind_id": "10002", "kind": "Task",
   "summary": "Refund the remainder to the card it came from",
   "description": "After a partial refund the remainder stays on the payment; send it back to the card it came from once the capture settles.",
   "fields": {"epic": "PAY-300"}, "words": "", "said": {"epic": "Refunds that add up"}, "at": 1795163400, "by": ""},
  {"id": 2, "site": "acme.atlassian.net", "project": "LED Ledger", "kind_id": "10001", "kind": "Story",
   "summary": "Ledger: read-your-writes after a refund", "description": "",
   "fields": {}, "words": "", "said": {}, "at": 1795080600, "by": ""}
]}"#;

pub fn all() -> Vec<Scene> {
    vec![
        Scene::new("welcome", "No repository open: the welcome.", |c| {
            c.repo = Repo::None
        }),
        Scene::new("setup", "The first run's setup, step by step.", |_| {})
            .cross(views("step", &["setup", "setup-keys", "setup-look"])),
        Scene::new(
            "inbox",
            "The Inbox: what waits on you across the project — to-dos, notifications.",
            |c| c.view("inbox"),
        )
        .cross(data()),
        Scene::new(
            "inbox/filter",
            "The Inbox's tabs, All · Mentions · Reviews, and Filter's menu open: the sources, each with what is new from \
             it, then Kind (Design round 90, A3).",
            |c| {
                c.view("inbox");
                c.set("ARTOO_SNAPSHOT_CLICK", "490,60");
                c.set("ARTOO_SNAPSHOT_HOVER", "1000,800");
            },
        ),
        Scene::new(
            "agents/notes",
            "Claude Code's notes on feature/login-state (Design round 90, B1): in the Agents window its changes' card — \
             the branch, how many notes on how many files, the summary — and its notes, each its place and words; in \
             the diff each under its line.",
            |c| {
                crate::seeds::agent_notes(c);
                c.checkout = Some("feature/login-state");
                c.set("ARTOO_SNAPSHOT_COMPARE", "main,feature/login-state");
                c.view("tool-agents");
            },
        ),
        Scene::new(
            "inbox/agent",
            "Your agent asks you in the Inbox (Design round 90, A1 and A5): its pane's head with Done and Open at the \
             question, who asks and where, its thread headed by the line with its choices and Send answer.",
            |c| {
                crate::seeds::agent_session(c);
                c.view("inbox");
                c.set("ARTOO_SNAPSHOT_CLICK", "520,212");
                // The pointer off the row, its tooltip gone.
                c.set("ARTOO_SNAPSHOT_HOVER", "480,700");
            },
        ),
        Scene::new(
            "inbox/jira",
            "A Jira issue's news in the Inbox, the Tasks plugin loaded (Design round 90, A4): its row with the \
             tracker's mark before its time, and its pane.",
            |c| {
                tasks(c);
                // Jira alone, as Design draws it: the news' source is `Jira`, its letter `J` (with Trello too it is
                // the plugin's, `Tasks`).
                c.files.push((
                    "tasks-fixture/trackers.txt".into(),
                    "https://acme.atlassian.net you@acme.example\n".into(),
                ));
                c.view("inbox");
            },
        )
        .cross(
            Axis::new("pane")
                .value("list", |c| c.set("ARTOO_SNAPSHOT_HOVER", "480,800"))
                .value("open", |c| {
                    // PAY-412 assigned to you.
                    c.set("ARTOO_SNAPSHOT_CLICK", "520,262");
                    c.set("ARTOO_SNAPSHOT_HOVER", "480,800");
                }),
        ),
        Scene::new(
            "requests/list",
            "Merge requests' list, grouped by whose turn it is.",
            |c| c.view("requests"),
        )
        .cross(data()),
        Scene::new(
            "requests/running",
            "A request whose pipeline runs, picked: its preview's Pipeline a wavy line with the stage running and its \
             jobs done of all (Design round 69 A5).",
            |c| {
                c.view("requests");
                keys(c, "wait j j j");
            },
        ),
        Scene::new(
            "focus/keys",
            "The row the keys moved to, ringed inside its edge until the pointer moves (Design's system, Focus); with \
             macOS's Keyboard navigation on, a button ⇥ went on to.",
            |_| {},
        )
        .cross(
            Axis::new("list")
                .value("requests", |c| {
                    c.view("requests");
                    keys(c, "wait j j");
                })
                .value("inbox", |c| {
                    c.view("inbox");
                    keys(c, "wait j");
                })
                .value("branches", |c| keys(c, "ctrl-cmd-3 wait j j"))
                // macOS's Keyboard navigation on: ⇥ past the list goes on to the buttons, each ringed 2 px outside
                // (the owner, 2026-12-14).
                .value("control", |c| {
                    c.view("requests");
                    c.set("ARTOO_SNAPSHOT_KEYBOARD_NAVIGATION", "1");
                    keys(c, "wait tab tab");
                }),
        ),
        Scene::new(
            "requests/states",
            "Merge requests' list by state: all, merged, closed; the scopes Mine and To review.",
            |_| {},
        )
        .cross(views(
            "list",
            &[
                "all-requests",
                "merged-requests",
                "closed-requests",
                "mine-requests",
                "review-requests",
            ],
        )),
        Scene::new(
            "requests/commits",
            "Request 398's Commits, its versions with the commits each came with (Design round 87, C1).",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_CLICK", "386,59");
            },
        ),
        Scene::new(
            "requests/commits-oldest",
            "Request 398's Commits listed oldest first, from the order's menu at its head (Design round 87, C1).",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_CLICK", "386,59;1353,112;1282,158");
            },
        ),
        Scene::new(
            "requests/commits-unfolded",
            "Request 398's Commits with v2, a replaced version, unfolded at its chevron: its commit read from its tip (Design round 87, C1).",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_CLICK", "386,59;400,230");
            },
        ),
        Scene::new(
            "requests/changes-since",
            "Request 398's Changes since v2, the version you viewed: the line under the toolbar says when and how many of its files changed (Design round 87, D1).",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.data(
                    "reviewed.txt",
                    "{repo}/|mr:398\tapp/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt\t1\t100\t{push:398:2}\n",
                );
                c.set("ARTOO_SNAPSHOT_CLICK", "467,59;730,155");
            },
        ),
        Scene::new(
            "requests/compare",
            "Request 398's Changes with Compare… beside Commits (Design round 87, D1; the owner, 2026-12-13): its menu of \
             the versions' pairs, and v1 → v2 picked.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.data(
                    "reviewed.txt",
                    "{repo}/|mr:398\tapp/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt\t1\t100\t{push:398:2}\n",
                );
            },
        )
        .cross(
            Axis::new("compare")
                .value("menu", |c| c.set("ARTOO_SNAPSHOT_CLICK", "467,59;905,155"))
                .value("picked", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "467,59;905,155;965,238")
                }),
        ),
        Scene::new(
            "agents/answered",
            "An agent's thread in Code on feature/login-state: a question answered, its choices plain and your pick your \
             own note under it, then the question open (Design round 70, C2).",
            |c| {
                crate::seeds::agent_session(c);
                c.checkout = Some("feature/login-state");
                code(c, VM);
            },
        ),
        Scene::new(
            "tools/report",
            "Report a problem with reports sent (Design round 68, A1 to A3): the list, Sent and Archived, New report in \
             its head; the form one level down; a report sent one level down.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.view("tool-report");
                crate::seeds::reports(c);
            },
        )
        .cross(
            Axis::new("page")
                .value("list", |_| {})
                .value("new", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1340,109"))
                .value("sent", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1260,260")),
        ),
        Scene::new(
            "menu/folded",
            "The menu folded (Design round 67, B1): the places, a rule, every page open as its glyph, the one on \
             screen lit; a hover names a page, its place over its whole name, or opens the whole menu over the page \
             (B2).",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_STEPS", "110,126; wait; cmd-b; wait");
            },
        )
        .cross(
            Axis::new("pointer")
                .value("pages", |_| {})
                .value("hover", |c| c.set("ARTOO_SNAPSHOT_HOVER", "74,243"))
                // A hover opens the whole menu over the page (Design round 67, B2).
                .value("peek", |c| {
                    c.data("layout.txt", "peek_menu=true\n");
                    c.set("ARTOO_SNAPSHOT_HOVER", "74,160");
                }),
        ),
        Scene::new(
            "menu/open-order",
            "Open's pages (Design round 67, A2): its ⋯ — Group by space or In the order opened, Close the others, \
             Close all —, and the pages in the order opened, one list with no place's head.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_STEPS", "110,126; wait; 110,92; wait");
            },
        )
        .cross(
            Axis::new("open")
                .value("menu", |c| {
                    c.set("ARTOO_SNAPSHOT_STEPS", "110,126; wait; 110,92; wait; 238,201")
                })
                .value("as-opened", |c| c.data("layout.txt", "opens_flat=true\n")),
        ),
        Scene::new(
            "title/folders",
            "The project's name ⌘-clicked (Design round 67, D2): the project and each folder it lives in, with where \
             it is; one picked opens in Finder.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_CLICK", "cmd:187,19");
            },
        ),
        Scene::new(
            "requests/customize-bar",
            "Customize bar, from a merge request's ⋯ (Design round 67, D1 and D3): a sheet under the header with the \
             state's palette, its default set, the state whose bar it is, Show and Done; the bar as it is set after.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.set("ARTOO_SNAPSHOT_CLICK", "1404,60;1300,134");
            },
        )
        .cross(
            Axis::new("bar")
                .value("open", |_| {})
                .value("merged", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "1404,60;1300,134;1318,112")
                })
                .value("set", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "");
                    c.data(
                        "bar.txt",
                        "request.open=merge,separator,copy-link,ask-agent,host\nshow=icon\n",
                    );
                }),
        ),
        Scene::new(
            "requests/selection-toolbar",
            "Three lines selected on request 398's Changes (Design round 70, D2): under them Ask the agent, Suggest, Copy \
             and ⋯ in a pill, Comment filled beside it, how many lines at the right; Suggest opens the composer on them \
             with the lines as a suggested change.",
            |c| {
                changes(c);
                c.set("ARTOO_SNAPSHOT_STEPS", "wait; drag:1062,271>1300,311; wait");
            },
        )
        .cross(
            Axis::new("lines")
                .value("toolbar", |_| {})
                .value("suggest", |c| {
                    c.set(
                        "ARTOO_SNAPSHOT_STEPS",
                        "wait; drag:1062,271>1300,311; wait; 832,349; wait",
                    )
                }),
        ),
        Scene::new(
            "requests/suggested-change",
            "A suggested change on request 398's strings (Design round 70, D1): the line as it is, red, over the line \
             as it would be, green, under Suggested change.",
            |c| {
                c.world = c.world.clone().with_suggestion();
                changes(c);
            },
        ),
        Scene::new(
            "requests/state-menu",
            "The merged list's State menu open (Design round 87, A1): each state by its glyph and count, Every state \
             with all of them.",
            |c| {
                c.view("merged-requests");
                c.set("ARTOO_SNAPSHOT_CLICK", "315,102");
            },
        ),
        Scene::new(
            "requests/past-menus",
            "The merged list's Group and Sort menus open (Design round 87, A1): Day, Author, None; Merged, Updated.",
            |c| c.view("merged-requests"),
        )
        .cross(
            Axis::new("menu")
                .value("group", |c| c.set("ARTOO_SNAPSHOT_CLICK", "445,103"))
                .value("sort", |c| c.set("ARTOO_SNAPSHOT_CLICK", "563,103")),
        ),
        Scene::new(
            "requests/merged-mine",
            "The merged list under Mine (Design round 87, A2): your own merged request alone, its preview into what and \
             by whom.",
            |c| {
                c.world = World::typical().with_merged_mine();
                c.view("merged-requests");
                c.set("ARTOO_SNAPSHOT_CLICK", "423,59");
            },
        ),
        Scene::new(
            "requests/page",
            "A merge request open on its Overview.",
            |_| {},
        )
        .cross(
            Axis::new("request")
                .value("398-discussions", |c| c.set("ARTOO_SNAPSHOT_MR", "398"))
                .value("412-to-review", |c| c.set("ARTOO_SNAPSHOT_MR", "412"))
                .value("405-your-draft", |c| c.set("ARTOO_SNAPSHOT_MR", "405"))
                .value("399-conflicts", |c| c.set("ARTOO_SNAPSHOT_MR", "399")),
        ),
        Scene::new(
            "requests/merged",
            "A merged request's bar (Design round 46, M4): Revert and Cherry-pick…, and Cherry-pick…'s branches.",
            |c| {
                c.view("merged-requests");
                c.set("ARTOO_SNAPSHOT_MR", "390");
            },
        )
        .cross(
            Axis::new("with")
                .value("bar", |_| {})
                .value("cherry-pick", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1321,60")),
        ),
        Scene::new(
            "requests/links",
            "Request 398's description with a link of each kind (Design round 85): none pointed at, ⌘ held over !412 \
             with where it goes under it, and the cards a long hover opens.",
            |c| {
                c.world = World::linked();
                c.set("ARTOO_SNAPSHOT_MR", "398");
            },
        )
        .cross(
            Axis::new("hover")
                .value("none", |_| {})
                .value("cmd-412", |c| c.set("ARTOO_SNAPSHOT_HOVER", "cmd:599,362"))
                .value("card-412", |c| c.set("ARTOO_SNAPSHOT_HOVER", "599,362"))
                .value("sha", |c| c.set("ARTOO_SNAPSHOT_HOVER", "395,362"))
                .value("person", |c| c.set("ARTOO_SNAPSHOT_HOVER", "340,383"))
                .value("url", |c| c.set("ARTOO_SNAPSHOT_HOVER", "900,362"))
                .value("menu-412", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "right:599,362");
                    c.set("ARTOO_SNAPSHOT_HOVER", "-100,-100");
                }),
        ),
        Scene::new(
            "tracker/keys",
            "The Tasks fixture's PAY-412 where the app writes text, the Tasks plugin loaded: in request 398's \
             description (Design round 85, B1), in a branch's name (round 89, A1) and as Refs in a commit's Overview \
             (round 89, B1), each a link with its card; and ⌘K given the key (round 78, C3).",
            |c| {
                tasks(c);
                c.world = World::keyed();
            },
        )
        .cross(
            Axis::new("where")
                .value("description", |c| {
                    c.set("ARTOO_SNAPSHOT_MR", "398");
                    c.set("ARTOO_SNAPSHOT_HOVER", "700,352");
                })
                .value("branch", |c| {
                    keys(c, "ctrl-cmd-3");
                    c.set("ARTOO_SNAPSHOT_HOVER", "365,583");
                })
                // ⌘K given the key (Design round 78, C3): the issue, the commits that name it, the requests.
                .value("palette", |c| c.set("ARTOO_SNAPSHOT_PALETTE", "PAY-412"))
                .value("commit", |c| {
                    c.set(
                        "ARTOO_SNAPSHOT_COMMIT",
                        "{sha:Round a refund once, on the total}",
                    );
                    c.set("ARTOO_SNAPSHOT_CLICK", "309,59");
                    c.set("ARTOO_SNAPSHOT_HOVER", "653,251");
                }),
        ),
        Scene::new("code", "Code: the project's tree and a file.", |c| {
            keys(c, "ctrl-cmd-2")
        })
        .cross(
            Axis::new("tree")
                .value("clean", |_| {})
                .value("changes", |c| c.world = c.world.clone().with_changes()),
        ),
        Scene::new(
            "branches",
            "Branches: the working tree, the branches and the commits.",
            |c| keys(c, "ctrl-cmd-3"),
        )
        .cross(
            Axis::new("tree")
                .value("clean", |_| {})
                .value("changes", |c| c.world = c.world.clone().with_changes()),
        ),
        Scene::new("settings", "Settings, section by section.", |_| {}).cross(views(
            "section",
            &[
                "settings-general",
                "settings-requests",
                "settings-repository",
                "appearance",
                "keyboard",
                // The account rows (Design's `ac2`): the agents', and a host's as Settings' search finds it.
                "agents",
                "settings-find=github",
            ],
        )),
        Scene::new(
            "tools",
            "The tool windows on the right stripe, beside a merge request.",
            |c| c.set("ARTOO_SNAPSHOT_MR", "398"),
        )
        .cross(views(
            "tool",
            &[
                "tool-discussions",
                "tool-pipelines",
                "tool-agents",
                "tool-report",
            ],
        )),
        Scene::new(
            "requests/discussions-window",
            "The Discussions window beside the login request (Design round 88): Open with its groups folding, Outdated \
             with what became of each line, Resolved quieter.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                c.view("tool-discussions");
            },
        )
        .cross(
            Axis::new("tab")
                .value("open", |_| {})
                .value("outdated", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1215,152"))
                // The general one read whole, long: its middle folded (Design round 88, A3).
                .value("long", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1260,255"))
                .value("resolved", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1293,152"))
                .value("resolved-open", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "1293,152;1250,215")
                })
                // Fold all in the head (Design round 88, A1): the groups folded, its glyph Unfold all.
                .value("folded", |c| c.set("ARTOO_SNAPSHOT_CLICK", "1373,109")),
        ),
        Scene::new(
            "branches/commit-overview",
            "A commit's Overview (Design round 89, B1): its subject, who and when, its message, its files.",
            |c| {
                c.set(
                    "ARTOO_SNAPSHOT_COMMIT",
                    "{sha:Retry transient network failures}",
                );
                c.set("ARTOO_SNAPSHOT_CLICK", "309,59");
            },
        ),
        Scene::new(
            "branches/commit-actions",
            "A commit's bar (Design round 89, B1): Cherry-pick… and Open in GitLab; ⋯ with Copy the sha and Revert; \
             Cherry-pick…'s branches.",
            |c| {
                c.set(
                    "ARTOO_SNAPSHOT_COMMIT",
                    "{sha:Retry transient network failures}",
                )
            },
        )
        .cross(
            Axis::new("open")
                .value("more", |c| c.set("ARTOO_SNAPSHOT_CLICK", "309,59;1405,59"))
                .value("cherry-pick", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "309,59;1223,59")
                }),
        ),
        Scene::new(
            "branches/only-main",
            "Branches in a new project, main alone (Design round 89, A2).",
            |c| {
                keys(c, "ctrl-cmd-3");
                c.world = World::empty();
            },
        ),
        Scene::new(
            "branches/tabs",
            "Branches' Local and Remote tabs (Design round 89, A2): the local branches, and origin's on Remote.",
            |c| {
                keys(c, "ctrl-cmd-3");
                c.world = World::typical().with_fetched();
            },
        )
        .cross(
            Axis::new("tab")
                .value("local", |_| {})
                .value("remote", |c| c.set("ARTOO_SNAPSHOT_CLICK", "366,59")),
        ),
        Scene::new(
            "settings/notifications",
            "Settings → Notifications (Design round 90, A2): each kind's channels as glyphs, a plugin's group.",
            |c| c.view("settings:notifications"),
        ),
        Scene::new(
            "settings/notifications-off",
            "Settings → Notifications with macOS refusing them (Design round 90, A2): said apart, Open System \
             Settings beside it.",
            |c| {
                c.set("ARTOO_SNAPSHOT_NOTICES_REFUSED", "1");
                c.view("settings:notifications");
            },
        ),
        Scene::new(
            "palette/recent",
            "Recent places (⌘E) over the login request (Design round 91, D2): what is open, then the files, commits and \
             requests opened lately.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                keys(c, "cmd-e");
            },
        ),
        Scene::new(
            "requests/line-marker",
            "The line marker in the login request's changes (Design round 91, D3): C, then N to the next change; under it Line \
             and its number, and what the keys do there.",
            |c| {
                c.set("ARTOO_SNAPSHOT_MR", "398");
                keys(c, "ctrl-tab ctrl-tab wait c n");
            },
        ),
        Scene::new(
            "requests/out-of-reach",
            "The open list kept while its host does not answer (Design round 87, A3): the amber band with Try again, \
             the head's slot the list's age.",
            |c| {
                c.view("requests");
                c.set("ARTOO_SNAPSHOT_FRESH", "error");
            },
        ),
        Scene::new(
            "agents/window",
            "The Agents window: no session, the reviewer's drafts not sent yet listed first, and a session with what is \
             between you.",
            |c| c.view("tool-agents"),
        )
        .cross(
            Axis::new("comments")
                .value("none", |_| {})
                .value("drafts", crate::seeds::agent_comments)
                .value("session", crate::seeds::agent_session)
                .value("chats", crate::seeds::agent_chats),
        ),
        Scene::new("toasts", "The toasts, each kind.", |_| {}).cross(
            views(
                "toast",
                &[
                    "toast-info",
                    "toast-success",
                    "toast-connected",
                    "toast-chat",
                ],
            )
            .value("toast-notice", |c| {
                c.view("toast-notice");
                c.set("ARTOO_SNAPSHOT_SOURCES", "1");
            })
            .value("toast-error", |c| {
                c.view("toast-notice");
                c.view("toast-error");
                c.set("ARTOO_SNAPSHOT_SOURCES", "1");
            }),
        ),
        Scene::new(
            "requests/discussions",
            "The login request's Overview whole: discussions on older pushes outdated, one resolved, the cards' actions.",
            |c| {
                request(c, 398);
                c.size = TALL;
            },
        ),
        Scene::new(
            "requests/changes",
            "A merge request's changes, every way the diff is drawn.",
            changes,
        )
        .cross(views("layout", &["split", "unified"]))
        .cross(views("marks", &["lines", "words", "structural", "underlined"])),
        Scene::new(
            "requests/changes-more",
            "A merge request's changes with one more thing: wrapped, whole file, whitespace, one file at a time, the folds, \
             a comment written, the line's menu, a reply sent, between pushes.",
            changes,
        )
        .cross(
            views(
                "with",
                &[
                    "wrap",
                    "all-lines",
                    "whitespace",
                    "one-file",
                    "fold-changes",
                    "linemenu",
                    "hover-note",
                    "reaction-grid",
                    "changes",
                    "interdiff",
                ],
            )
            .value("versions", |c| c.set("ARTOO_SNAPSHOT_VERSIONS", "1"))
            .value("find", |c| c.set("ARTOO_SNAPSHOT_FIND", "password")),
        ),
        Scene::new(
            "branches/commented",
            "A commit's diff with comments being written: a comment, one with a screenshot uploading, an agent asking \
             back with a plan, a notice on the line.",
            |c| c.set("ARTOO_SNAPSHOT_COMMIT", "{sha:Retry transient network failures}"),
        )
        .cross(views(
            "with",
            &["comments", "attachments", "agent-form", "notice"],
        )),
        Scene::new(
            "requests/create",
            "A new merge request for a branch that has none, and each of its lists.",
            |c| c.checkout = Some("fix/money-rounding"),
        )
        .cross({
            let mut form = views("form", &["create"]);
            for list in ["create-templates", "create-labels", "create-milestone"] {
                form = form.value(list, move |c| {
                    c.view("create");
                    c.view(list);
                });
            }
            // Into's menu open (Design round 87, E1).
            form.value("create-into", |c| {
                c.view("create");
                c.set("ARTOO_SNAPSHOT_CLICK", "860,175");
            })
        }),
        Scene::new(
            "requests/merge",
            "Merge's card on a request ready to merge, and on one with conflicts.",
            |c| c.view("merge"),
        )
        .cross(
            Axis::new("request")
                .value("412-ready", |c| request(c, 412))
                .value("399-conflicts", |c| request(c, 399)),
        ),
        Scene::new(
            "branches/more",
            "Branches with one more thing: the working tree, two commits as one diff, the folds, two refs compared, \
             a search, the rendered document's comments.",
            |c| c.world = c.world.clone().with_changes(),
        )
        .cross(
            views(
                "with",
                &[
                    "worktree",
                    "commit-run",
                    "fold-versions",
                    "fold-commits",
                    "page-comment",
                    "page-notes",
                ],
            )
            .value("compare", |c| {
                c.set("ARTOO_SNAPSHOT_COMPARE", "main,feature/login-state")
            })
            // One of its commits alone, its chip over the diff (Design round 89, B2).
            .value("compare-alone", |c| {
                c.set("ARTOO_SNAPSHOT_COMPARE", "main,feature/login-state");
                c.set("ARTOO_SNAPSHOT_CLICK", "380,137");
            })
            // ⌘R keeps a comparison and the working tree on screen as they are (artoo-reports #26, #21).
            .value("compare-refresh", |c| {
                c.set("ARTOO_SNAPSHOT_COMPARE", "main,feature/login-state");
                keys(c, "cmd-r wait");
            })
            .value("worktree-staged", |c| {
                c.view("worktree");
                c.set(
                    "ARTOO_SNAPSHOT_STEPS",
                    "700,40; wait; 301,244; wait; 400,830; shift-r o u n d space h a l f space e v e n",
                );
            })
            .value("worktree-committed", |c| {
                c.view("worktree");
                c.set(
                    "ARTOO_SNAPSHOT_STEPS",
                    "700,40; wait; 301,244; wait; 400,830; shift-r o u n d; cmd-enter; wait; wait",
                );
            })
            // An agent's commit, drafted for you to check, stage and make (`draft_commit`).
            .value("worktree-drafted", |c| {
                c.view("worktree");
                c.view("commit-drafted");
            })
            .value("worktree-stashed", |c| {
                c.view("worktree");
                c.set("ARTOO_SNAPSHOT_STEPS", "700,40; wait; 1355,59; wait; wait");
            })
            .value("worktree-unstashed", |c| {
                c.view("worktree");
                c.set("ARTOO_SNAPSHOT_STEPS", "700,40; wait; 1355,59; wait; wait; cmd-z; wait; wait");
            })
            .value("worktree-refresh", |c| {
                c.view("worktree");
                keys(c, "cmd-r wait");
            })
            .value("search", |c| c.set("ARTOO_SNAPSHOT_SEARCH", "login")),
        ),
        Scene::new(
            "code/more",
            "Code with one more thing: its tabs, what is beside a folder, the outline, the repository's search in its side \
             panel, the keys a held ⌘ shows.",
            |c| keys(c, "ctrl-cmd-2"),
        )
        .cross(
            Axis::new("with")
                .value("code-tabs", |c| code(c, &format!("README.md,{VM}")))
                .value("code-beside", |c| {
                    code(c, VM);
                    c.view("code-beside");
                })
                .value("tool-outline", |c| {
                    code(c, VM);
                    c.view("tool-outline");
                })
                // Recent under the files, two of the tree's files clicked (Design round 89, C4).
                .value("recent", |c| {
                    code(c, VM);
                    c.set("ARTOO_SNAPSHOT_CLICK", "390,304;390,486");
                })
                .value("fold-places", |c| c.view("fold-places"))
                // The repository's search in the side panel, the tree's place (Design round 89, C2).
                .value("search-files", |c| {
                    code(c, VM);
                    c.view("find-files=LoginState");
                })
                .value("held-cmd", |c| c.set("ARTOO_SNAPSHOT_HELD", "cmd"))
                .value("held-ctrl-cmd", |c| c.set("ARTOO_SNAPSHOT_HELD", "ctrl-cmd"))
                // A folder's page with a note for your agent on it, opened from its crumb (Design round 89, C6).
                .value("folder-note", |c| {
                    crate::seeds::folder_note(c);
                    code(c, "app/src/main/kotlin/com/acme/payments/network/Retry.kt");
                    c.set("ARTOO_SNAPSHOT_CLICK", "792,18;838,96");
                }),
        ),
        Scene::new(
            "frame/projects",
            "The project's mark with more projects open (Design round 66): a click lists the window's projects \
             with their hosts (B2), a long name cut in its middle (round 77 D1); ⌃ held over it shows the neighbours \
             ⌃ + scroll steps to (B1).",
            |c| {
                // Two more repositories, empty, kept on GitHub and GitLab, one with a long name: their tabs opened,
                // then the first one's again.
                for (path, body) in [
                    ("ledger-api/.git/HEAD", "ref: refs/heads/main\n"),
                    (
                        "ledger-api/.git/config",
                        "[core]\n\trepositoryformatversion = 0\n\tbare = false\n[remote \"origin\"]\n\turl = \
                         https://github.com/acme/ledger-api.git\n",
                    ),
                    ("ledger-api/.git/objects/.keep", ""),
                    ("ledger-api/.git/refs/heads/.keep", ""),
                    ("payments-reconciliation-batch-worker/.git/HEAD", "ref: refs/heads/main\n"),
                    (
                        "payments-reconciliation-batch-worker/.git/config",
                        "[core]\n\trepositoryformatversion = 0\n\tbare = false\n[remote \"origin\"]\n\turl = \
                         https://gitlab.example.com/acme/payments-reconciliation-batch-worker.git\n",
                    ),
                    ("payments-reconciliation-batch-worker/.git/objects/.keep", ""),
                    ("payments-reconciliation-batch-worker/.git/refs/heads/.keep", ""),
                ] {
                    c.files.push((path.to_owned(), body.to_owned()));
                }
                c.set(
                    "ARTOO_SNAPSHOT_TABS",
                    "{work}/ledger-api;{work}/payments-reconciliation-batch-worker",
                );
                keys(c, "cmd-1 wait");
            },
        )
        .cross(
            Axis::new("mark")
                .value("menu", |c| c.set("ARTOO_SNAPSHOT_CLICK", "180,18"))
                .value("ctrl", |c| c.set("ARTOO_SNAPSHOT_HOVER", "ctrl:180,18")),
        ),
        Scene::new(
            "look",
            "The window's look: projects as tabs, flat panes, every space's pages unfolded, a page renamed.",
            |_| {},
        )
        .cross(
            views("look", &["rail-tabs", "flat", "opens"])
                .value("rename-edit", |c| {
                    c.view("opens");
                    c.view("rename-edit");
                })
                .value("renamed", |c| {
                    c.view("opens");
                    c.view("renamed");
                }),
        ),
        Scene::new(
            "settings/more",
            "Settings' other sections and states: Review and Appearance as their groups' cards, agents, about, keys \
             by a key, the ways to the host, the accounts, a theme edited, the theme's palette, the faces, the search's \
             hits and none.",
            |_| {},
        )
        .cross(
            views(
                "section",
                &[
                    "settings:review",
                    "settings:appearance",
                    "settings-find=theme",
                    "settings-find=zebra",
                    "agents",
                    "settings:about",
                    "keys-by",
                    "ways-settings",
                    "theme-palette",
                ],
            )
            .value("theme-edit", |c| c.view("theme-edit:night"))
            .value("faces", |c| {
                c.view("appearance");
                c.set("ARTOO_SNAPSHOT_MENU", "faces");
            }),
        ),
        Scene::new(
            "palette",
            "The palette: everything, a query typed, two refs to compare.",
            |_| {},
        )
        .cross(knob(
            "query",
            "ARTOO_SNAPSHOT_PALETTE",
            &[("empty", ""), ("login", "login"), ("compare", "compare:main")],
        )
        // A plugin's name typed: Plugins first, a star count or a lock at a row's end (Design round 91, C1).
        .value("plugins", |c| {
            c.files.push(("fixture/team.json".into(), TEAM_HOSTS.into()));
            c.view("plugins:team");
            c.set("ARTOO_SNAPSHOT_PALETTE", "jira");
        })),
        Scene::new(
            "cards",
            "The cards over the window: an update, a plugin that crashed, an image whole, the agent to send to.",
            |_| {},
        )
        .cross(
            views("card", &["plugin-crash", "image-viewer"])
                .value("update", |c| {
                    crate::seeds::releases(c);
                    c.view("update");
                })
                .value("update-commits", |c| {
                    crate::seeds::releases(c);
                    c.view("update-commits");
                })
                .value("send", |c| {
                    crate::seeds::agent_comments(c);
                    c.view("send");
                }),
        ),
        Scene::new(
            "plugins",
            "The plugins' page: the market, those installed, local ones, offline, loading, one waiting for a restart.",
            |_| {},
        )
        .cross(views(
            "tab",
            &[
                "plugins:",
                "plugins:installed",
                "plugins:local",
                "plugins:offline",
                "plugins:loading",
                "plugins:team",
                // Jira installed this run, Jira picked: the bar asking for a restart, the restart glyph on its row
                // and in its head (Design round 91, C4).
                "plugins:pending+pick=0",
            ],
        )),
        Scene::new(
            "plugins/sources",
            "The plugins' Discover with a team's hosts (Design round 91): a host whose token was refused, a band over \
             the list (C3); Sources' menu, each host with a switch (C2).",
            |c| {
                c.files.push(("fixture/team.json".into(), TEAM_HOSTS.into()));
                c.view("plugins:team");
            },
        )
        .cross(
            Axis::new("open")
                .value("miss", |_| {})
                // Sources' glyph clicked: its menu (C2), a red bin in each host's switch's place.
                .value("menu", |c| {
                    c.set("ARTOO_SNAPSHOT_CLICK", "524,60");
                    c.set("ARTOO_SNAPSHOT_HOVER", "-100,-100");
                }),
        ),
        Scene::new(
            "welcome/more",
            "The welcome's own pages: clone a repository, connect a host.",
            |c| c.repo = Repo::None,
        )
        .cross(views("page", &["welcome-clone", "welcome-connect"])),
        Scene::new(
            "plugin/tasks",
            "The Tasks plugin on its fixture (an invented Jira and Trello, `../Tasks/fixtures`): the space (the open work \
             on every board, as a list and as a board), the boards, a board, its columns, an issue, its workflow, the drafts, the connect card, \
             the tracker's own search.",
            tasks,
        )
        .cross(
            views(
                "page",
                &[
                    "tasks:",
                    "tasks:own=columns",
                    "tasks:own=columns+state",
                    "tasks:boards",
                    "tasks:new",
                    "tasks:board",
                    "tasks:group=epic",
                    "tasks:columns",
                    "tasks:issue=PAY-412",
                    "tasks:workflow=PAY-412",
                    "tasks:drafts",
                ],
            )
            // The connect card shows on a project that reads no tracker yet.
            // Two drafts, the first picked: a row a draft under Drafts, its preview (Design round 78, C2).
            .value("tasks:drafts-kept", |c| {
                c.data("plugins/artoo-tasks/kept.json", KEPT_DRAFTS);
                c.view("tasks:drafts");
            })
            .value("tasks:connect", |c| {
                c.files.clear();
                c.view("tasks:connect");
            })
            .value("tasks:connect-jira", |c| {
                c.files.clear();
                c.view("tasks:connect-jira");
            })
            .value("search-jira", |c| {
                c.set("ARTOO_SNAPSHOT_PALETTE", "refund");
                c.set("ARTOO_SNAPSHOT_MOTION", "3000");
            })
            // ⌥S on an issue (Design round 79, A1): Change state…, the states in the workflow's order, its own ticked.
            .value("tasks:move", |c| {
                c.view("tasks:issue=PAY-412");
                keys(c, "alt-s");
            })
            .value("tasks:move-filter", |c| {
                c.view("tasks:issue=PAY-412");
                keys(c, "alt-s wait r e");
            }),
        ),
        Scene::new(
            "plugin/terminal",
            "The Terminal plugin in the project's folder, zsh as \"you\" in the case's own home: a shell at its prompt, a \
             command's output, find in it, the list of terminals, saving a command, a comment on its output, closing \
             one that runs, a page of three terminals as its tabs, closing a page of two, one brought back after a restart, a \
             path under ⌘, lines picked and their menu.",
            terminal,
        )
        .cross({
            const LOG: &str = "terminal:new=git+--no-pager+log+--oneline";
            Axis::new("page")
                .value("shell", |c| c.view("terminal:new="))
                .value("log", |c| c.view(LOG))
                .value("status", |c| c.view("terminal:new=git+status"))
                .value("find", |c| c.view(format!("{LOG}&find=retry")))
                .value("list", |c| c.view(format!("{LOG}&list")))
                .value("save", |c| c.view(format!("{LOG}&save")))
                .value("comment", |c| c.view(format!("{LOG}&comment")))
                .value("close-running", |c| {
                    c.view("terminal:new=sleep+600&close")
                })
                .value("tabs", |c| {
                    c.view(format!("{LOG}&tab=git+status&tab=false"))
                })
                .value("close-page", |c| {
                    c.view("terminal:new=sleep+600&tab=git+status&close")
                })
                // After a restart (Design round 82, A5): a server kept from the last run as Artoo quit while it ran,
                // the space bringing it back — its last lines over the band of what stopped, Run again, the new
                // shell.
                .value("restored", |c| {
                    c.data(
                        "plugins/artoo-terminal/terminals.json",
                        r#"{"next": 2, "terminals": [{"id": 1, "page": 1, "root": "{repo}", "name": "server",
                            "folder": "{repo}", "opened": 1797000000, "stopped": "./gradlew :api:run",
                            "quit": 1797040920}]}"#,
                    );
                    c.data("plugins/artoo-terminal/lines/1.txt", SERVER_LINES);
                    c.view("terminal:");
                })
                // ⌘ over a path:line (B1): underlined, where it goes in its tooltip.
                .value("link", |c| {
                    c.view(
                        "terminal:new=echo+at+app/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt:58",
                    );
                    c.set("ARTOO_SNAPSHOT_HOVER", "cmd:460,168");
                })
                // Lines picked and the menu a right click opens on them (B2): Copy, Paste, Select all, Find…, Clear.
                .value("select", |c| {
                    c.view(LOG);
                    c.set(
                        "ARTOO_SNAPSHOT_STEPS",
                        "wait; drag:292,168>640,208; wait; right:520,190; wait",
                    );
                })
        }),
        Scene::new(
            "motion",
            "Each motion held at a share of its way (`ARTOO_SNAPSHOT_MOTION_AT`), on request 398: what the keys or \
             the menu start once the views are drawn at rest (or from the keys' `hold`), as a strip from 0 to 1.",
            |c| request(c, 398),
        )
        .cross(
            Axis::new("moving")
                // On Changes, where the side panel is: ⌃⇥ twice, at rest.
                .value("side-shuts", |c| keys(c, "ctrl-tab ctrl-tab wait hold cmd-j"))
                .value("side-opens", |c| {
                    c.data("layout.txt", "side=requests:false\n");
                    keys(c, "ctrl-tab ctrl-tab wait hold cmd-j");
                })
                .value("menu-folds", |c| keys(c, "cmd-b"))
                .value("zen", |c| keys(c, "cmd-."))
                // The Discussions window, ⇧⌘D on Changes.
                .value("tool-opens", |c| {
                    keys(c, "ctrl-tab ctrl-tab wait hold cmd-shift-d")
                })
                // The open request's row right-clicked.
                .value("menu-opens", |c| {
                    c.set("ARTOO_SNAPSHOT_MENU", "request:398@170,192")
                })
                .value("toast", |c| c.view("toast-success")),
        )
        .cross(knob(
            "at",
            "ARTOO_SNAPSHOT_MOTION_AT",
            &[
                ("0", "0"),
                ("0.25", "0.25"),
                ("0.5", "0.5"),
                ("0.75", "0.75"),
                ("1", "1"),
            ],
        )),
        Scene::new(
            "groups",
            "Pages in groups three deep, from `nav.txt` (Refunds ▸ Ledger ▸ Rates, Docs folded): the menu of open \
             pages, a page's and a group's right click, and Move to ▸ a group ▸ its subgroups, each second menu \
             opened as a pointer resting on its row would open it.",
            crate::seeds::groups,
        )
        .cross(
            Axis::new("menu")
                .value("none", |_| {})
                .value("page", |c| row_menu(c, "request:405@180,432", ""))
                .value("page-move-to", |c| row_menu(c, "request:405@180,432", "Move to"))
                .value("page-into-refunds", |c| {
                    row_menu(c, "request:405@180,432", "Move to>Refunds")
                })
                .value("page-into-ledger", |c| {
                    row_menu(c, "request:405@180,432", "Move to>Refunds>Ledger")
                })
                .value("grouped-page", |c| {
                    row_menu(c, "request:386@200,342", "Move to>Refunds>Ledger")
                })
                .value("group", |c| row_menu(c, "group:Ledger@170,252", ""))
                .value("group-move-to", |c| row_menu(c, "group:Rates@190,312", "Move to"))
                .value("group-into-refunds", |c| {
                    row_menu(c, "group:Rates@190,312", "Move to>Refunds")
                }),
        ),
        Scene::new(
            "groups/shared",
            "The menu in its sections (Design round 77): the places, Pinned with two pages of the project, Open by \
             place, and Groups with Release 2.5, a group of two pages taken from Merge requests.",
            crate::seeds::groups_shared,
        )
        .cross(Axis::new("menu").value("none", |_| {}).value("pinned-menu", |c| {
            // A pinned page's right click (Design round 77, A3).
            c.set("ARTOO_SNAPSHOT_CLICK", "right:150,233");
        })),
        Scene::new("menus", "The menus a click opens.", |_| {}).cross(views(
            "menu",
            &[
                "menu",
                "viewmenu",
                "branchmenu",
                "commitmenu",
                "requestmenu",
            ],
        )),
    ]
}
