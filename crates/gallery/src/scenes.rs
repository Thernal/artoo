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
            "requests/list",
            "Merge requests' list, grouped by whose turn it is.",
            |c| c.view("requests"),
        )
        .cross(data()),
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
            "agents/window",
            "The Agents window: no session, and the reviewer's drafts not sent yet listed first.",
            |c| c.view("tool-agents"),
        )
        .cross(
            Axis::new("comments")
                .value("none", |_| {})
                .value("drafts", crate::seeds::agent_comments),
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
