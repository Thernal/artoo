//! System notifications (#26): what the Inbox and the agents bring while no Artoo window is in
//! front goes to the system's notifications as well — Settings → General, off by default. GPUI
//! posts them (Notification Center on macOS, a toast on Windows, the freedesktop service on
//! Linux) and hands a click back; the click brings Artoo forward with that item open. Where the
//! system has none, or refuses, nothing happens: the Inbox stays the source.

use super::Workspace;
use super::shell::Shell;
use super::toast::Press;
use gpui::{App, Context, Global, SharedString, SystemNotification, WeakEntity};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// What Artoo is to the system: the macOS bundle id, the Windows AppUserModelID.
pub const IDENTITY: &str = "io.github.thernal.artoo";

/// More than this many at once are said as one: "5 new in payments-service".
const MOST_APART: usize = 3;

/// Open on a notice's toast (#198): the Inbox's notice with this key, its request at its comment.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = notices, no_json, no_register)]
pub(super) struct OpenNotice {
    pub key: String,
}

/// What a click on one opens.
#[derive(Clone, Debug)]
pub(super) enum Open {
    /// The Inbox's notice with this key, its request at its comment.
    Notice(String),
    /// The Inbox.
    Inbox,
    /// What the toast of the same news does (an agent's).
    Act(Press),
    /// The Agents window, its answers in it.
    Agents,
    /// The tab alone: a notice with no button (a plugin's).
    Here,
}

/// The notifications posted, by tag: the tab each is about and what a click opens there.
#[derive(Default)]
struct Posted(HashMap<SharedString, (WeakEntity<Workspace>, Open)>);

impl Global for Posted {}

thread_local! {
    /// The windows in front, by the shell's id: while there is one, nothing goes to the system.
    static FRONT: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

/// Window `id` came to the front, or left it.
pub(super) fn set_front(id: u64, front: bool) {
    FRONT.with(|f| {
        let mut f = f.borrow_mut();
        if front {
            f.insert(id);
        } else {
            f.remove(&id);
        }
    });
}

fn in_front() -> bool {
    FRONT.with(|f| !f.borrow().is_empty())
}

/// At launch: what a click does, and who Artoo is when Settings sends notifications.
pub fn install(cx: &mut App) {
    if crate::storage::Settings::load().system_notifications {
        identify(cx);
    }
    cx.on_system_notification_response(|response, cx| clicked(&response.tag, cx));
}

/// Who Artoo is to the system's notifications. Only once they are on: on Windows it is also the
/// taskbar's id for its windows, which a Artoo pinned before would no longer group with.
pub(super) fn identify(cx: &mut App) {
    cx.set_app_identity(IDENTITY, "Artoo");
}

/// A click: the tab it is about comes forward in its window, then what it opens.
fn clicked(tag: &str, cx: &mut App) {
    let Some((ws, open)) = cx.default_global::<Posted>().0.remove(tag) else {
        return;
    };
    let Some(ws) = ws.upgrade() else {
        return;
    };
    cx.activate(true);
    for window in cx.windows() {
        let Some(shell) = window.downcast::<Shell>() else {
            continue;
        };
        let shown = shell.update(cx, |shell, window, cx| {
            let ix = shell.tab_ix(ws.entity_id())?;
            window.activate_window();
            shell.select(ix, window, cx);
            Some(())
        });
        if matches!(shown, Ok(Some(()))) {
            break;
        }
    }
    ws.update(cx, |ws, cx| ws.open_system_note(open, cx));
}

/// A notification's tag: the project and the item. Two windows of one project, or two tabs, give the same tag, so
/// what is told twice is one notification that replaces itself (audit step 11).
pub(super) fn system_tag(project: &str, item: &str) -> String {
    format!("{project}:{item}")
}

impl Workspace {
    /// What names this tab's project to the system: its web project, else its folder, else the tab itself.
    fn project_key(&self, cx: &Context<Self>) -> String {
        if let Some(web) = &self.web {
            return web.base.clone();
        }
        match &self.root {
            Some(root) => root.display().to_string(),
            None => cx.entity_id().to_string(),
        }
    }

    /// `title` and `body` to the system's notifications, when Settings says so and no Artoo
    /// window is in front; `tag` the same again replaces it there. A click opens `open` here.
    pub(super) fn notify_system(
        &mut self,
        tag: String,
        title: String,
        body: String,
        open: Open,
        cx: &mut Context<Self>,
    ) {
        let snapshot = cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some();
        if !self.settings.system_notifications || in_front() || snapshot {
            return;
        }
        let tag = SharedString::from(system_tag(&self.project_key(cx), &tag));
        let ws = cx.entity().downgrade();
        cx.default_global::<Posted>()
            .0
            .insert(tag.clone(), (ws, open));
        cx.show_system_notification(SystemNotification {
            tag,
            title: title.into(),
            body: body.into(),
            actions: Vec::new(),
        });
    }

    /// New notices in the Inbox (#26): each said apart, or many as one — those of a kind whose
    /// System is on; a toast for those whose Toast is (#196).
    pub(super) fn notify_notices(
        &mut self,
        fresh: &[artoo_requests_api::News],
        cx: &mut Context<Self>,
    ) {
        use artoo_shell_api::notices::{Channel, on};
        // Each as its toast (#198): `GitLab · Ember Lind mentioned you`, the request under it, Open.
        for n in fresh {
            let toast = artoo_shell_api::Toast::new(n.says.clone())
                .kind(n.kind)
                .about(format!(
                    "{} {}",
                    super::words::number(n.iid),
                    artoo_core::emoji::shown(&n.title)
                ))
                .button("Open", OpenNotice { key: n.key.clone() });
            self.show_notice_toast(toast, cx);
        }
        let fresh: Vec<_> = fresh
            .iter()
            .filter(|n| on(cx, n.kind, Channel::System))
            .collect();
        if fresh.is_empty() {
            return;
        }
        let project = self.tab_title();
        if fresh.len() > MOST_APART {
            let title = format!("{} new in {project}", fresh.len());
            let body = fresh
                .iter()
                .take(MOST_APART)
                .map(|n| n.says.clone())
                .collect::<Vec<_>>()
                .join(" · ");
            return self.notify_system("inbox".to_owned(), title, body, Open::Inbox, cx);
        }
        for n in fresh {
            let title = format!("{} · {}", n.says, super::words::number(n.iid));
            let body = format!("{}\n{project}", artoo_core::emoji::shown(&n.title));
            self.notify_system(n.key.clone(), title, body, Open::Notice(n.key.clone()), cx);
        }
    }

    /// An agent's answers (#26): comments it addressed or replied to since `before` (each one's
    /// id, state and replies then), said by the agent that took them — one it finished
    /// (`agents.done`) and one it asks on (`agents.asks`) each as its kind's switches say (#196).
    pub(super) fn notify_answers(
        &mut self,
        before: &[(u64, crate::comment::State, usize)],
        cx: &mut Context<Self>,
    ) {
        use crate::comment::State;
        use artoo_agents_api::notices::{ASKS, DONE};
        use artoo_shell_api::notices::{Channel, on};
        let mut by: HashMap<(String, &'static str), usize> = HashMap::new();
        for c in self.comments(cx) {
            let Some(&(_, state, replies)) = before.iter().find(|(id, ..)| *id == c.id) else {
                continue;
            };
            let addressed = c.state == State::Addressed && state != State::Addressed;
            if !addressed && c.replies.len() <= replies {
                continue;
            }
            // Its file turns to look at again before you: nothing more to say (the owner, 2026-12-29).
            if self.is_before_you(c, cx) {
                continue;
            }
            let session = c.sent.as_ref().map_or("", |s| s.session.as_str());
            let agent = self
                .agents
                .chats(cx)
                .iter()
                .find(|chat| chat.session == session)
                .map_or_else(|| "An agent".to_owned(), |chat| chat.agent.clone());
            let kind = if addressed { DONE } else { ASKS };
            *by.entry((agent.to_owned(), kind)).or_default() += 1;
        }
        let project = self.tab_title();
        for ((agent, kind), n) in by {
            let title = match (kind == DONE, n) {
                (true, 1) => format!("{agent} finished your comment"),
                (true, n) => format!("{agent} finished {n} of your comments"),
                // What it says is what you owe (#201): `Claude asks you`, the project under it.
                (false, 1) => format!("{agent} asks you"),
                (false, n) => format!("{agent} asks you about {n} comments"),
            };
            // Its toast (#198): `Agents · Claude finished your comment`, the project under it.
            let toast = artoo_shell_api::Toast::new(title.clone())
                .kind(kind)
                .about(project.clone());
            self.show_notice_toast(toast, cx);
            if on(cx, kind, Channel::System) {
                let tag = format!("answers:{agent}:{kind}");
                self.notify_system(tag, title, project.clone(), Open::Agents, cx);
            }
        }
    }

    /// A notice's toast's Open, answered; false for another's.
    pub(super) fn answer_notice(&mut self, act: &dyn gpui::Action, cx: &mut Context<Self>) -> bool {
        let Some(open) = act.as_any().downcast_ref::<OpenNotice>() else {
            return false;
        };
        self.open_system_note(Open::Notice(open.key.clone()), cx);
        true
    }

    /// What a click on one opens, its tab on screen.
    fn open_system_note(&mut self, open: Open, cx: &mut Context<Self>) {
        match open {
            Open::Notice(key) => {
                match self.requests_api().and_then(|r| r.notice_by_key(&key, cx)) {
                    Some(ix) => self.open_notice(ix, cx),
                    None => self.go_space(super::spaces::INBOX, cx),
                }
            }
            Open::Inbox => self.go_space(super::spaces::INBOX, cx),
            Open::Act(press) => self.press(&*press.act, cx),
            Open::Agents => {
                let agents = artoo_agents_api::view::WINDOW;
                if self.tool() != Some(agents) {
                    self.toggle_tool(agents, cx);
                }
            }
            Open::Here => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::system_tag;

    #[test]
    fn two_windows_of_one_project_tell_one_tag_and_two_projects_two() {
        let (first, second) = (
            system_tag("https://gitlab.x/g/a", "note:7"),
            system_tag("https://gitlab.x/g/a", "note:7"),
        );
        assert_eq!(first, second);
        assert_ne!(first, system_tag("https://gitlab.x/g/b", "note:7"));
        assert_ne!(first, system_tag("https://gitlab.x/g/a", "note:8"));
    }
}
