//! Merge requests (#165 stage 4): what the tab keeps of them — the lists and their groups, the request open, the
//! changes sent to its host and not yet read back (`waiting`), what became of an outdated discussion's line
//! (`outdated`), a request's number in the tab's texts a link (`numbers`), the reactions on its notes, where merging it stands (`merge`), the notifications (`notices`) and the Inbox's (`inbox`) — and what they read from their host
//! (`reading`). The space's own page is theirs (`root`); the app's other views read and draw them for now.

mod bar;
mod card;
mod cards;
mod clash;
mod coded;
mod complete;
mod create;
mod description;
mod discussions;
mod disk;
mod freshness;
mod group;
mod held;
mod images;
mod inbox;
mod inbox_page;
mod inbox_view;
mod job_log;
mod link;
mod list;
mod merge;
mod merging;
mod notices;
mod numbers;
mod outdated;
mod page;
mod pagefresh;
mod parts_done;
mod pieces;
mod pipelines;
mod reach;
mod reactions;
mod reading;
mod requests;
mod root;
mod search;
mod seen;
mod snoozed;
mod state;
mod submit;
mod tabs;
mod thread;
mod turn;
mod unsent;
mod waiting;

use artoo_shell_api::spaces::{self, Space, SpaceInfo};
use artoo_shell_api::{Action, Frame, Heading, Menu, Parts, when};
use gpui::{App, AppContext, Entity, Window};
use std::rc::Rc;

gpui::actions!(
    artoo,
    [
        /// ⇧⌘D: the Discussions window shown or hidden.
        ToggleComments,
        /// The Pipelines window shown or hidden (#257).
        TogglePipelines,
        /// ⌃⌘1: the Inbox.
        GoToInbox,
        /// ⌃⌘4: Merge requests.
        GoToMergeRequests,
    ]
);

/// The requests' spaces, the Inbox first in the menu and Merge requests last, and the keys that go to them; their
/// parts in every tab: a request being written's header and a request's line on the item page, the space's own
/// page, a request's Overview and Commits among the tab's services (`tabs`); and the Inbox's (`inbox_parts`).
pub fn install(cx: &mut App) {
    artoo_shell_api::notices::add_source(cx, notices::source());
    spaces::add(
        cx,
        SpaceInfo {
            space: Space(artoo_requests_api::INBOX),
            label: "Inbox",
            icon: "inbox",
            order: 10,
            go: "requests.inbox",
        },
    );
    spaces::add(
        cx,
        SpaceInfo {
            space: Space(artoo_requests_api::SPACE),
            label: "Merge requests",
            icon: "pull-request",
            order: 40,
            go: "requests.space",
        },
    );
    // First in ⌘K and in the Go menu, as the spaces always were.
    artoo_shell_api::add_action(
        cx,
        Action::new("requests.inbox", GoToInbox)
            .heading(Heading::Move)
            .words("Inbox")
            .order(0)
            .key("ctrl-cmd-1", when::TAB)
            .menu(Menu::Go, "Inbox")
            .at(0, 0),
    );
    artoo_shell_api::add_action(
        cx,
        Action::new("requests.space", GoToMergeRequests)
            .heading(Heading::Move)
            .words("Merge requests")
            .order(30)
            .key("ctrl-cmd-4", when::TAB)
            .menu(Menu::Go, "Merge Requests")
            .at(0, 3),
    );
    artoo_shell_api::add_action(
        cx,
        Action::new("requests.discussions", ToggleComments)
            .heading(Heading::View)
            .words("Show or hide the Discussions window")
            // Its place in ⌘K among Artoo's own, as it always had.
            .order(150)
            .key("cmd-shift-d", when::NOT_TYPING),
    );
    artoo_shell_api::add_action(
        cx,
        Action::new("requests.pipelines", TogglePipelines)
            .heading(Heading::View)
            .words("Show or hide the Pipelines window")
            .order(151),
    );
    description::declare(cx);
    artoo_shell_api::add_parts(cx, parts);
    artoo_shell_api::add_parts(cx, pipelines_parts);
    artoo_shell_api::add_parts(cx, inbox_parts);
}

/// The Pipelines window (#257), in a tab whose requests are made and that says which branch is on screen.
fn pipelines_parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let services = frame.services();
    let (Some(requests), Some(host)) = (
        services.get::<Entity<requests::Requests>>(),
        services.get::<Rc<dyn artoo_requests_api::RunsHost>>(),
    ) else {
        return Parts::default();
    };
    let toggles = frame.clone();
    Parts {
        tool: Some(pipelines::tool(requests, host, services.clone(), cx)),
        actions: vec![(
            Box::new(TogglePipelines),
            Rc::new(move |_, cx| toggles.toggle_tool(artoo_requests_api::PIPELINES, cx)),
        )],
        ..Default::default()
    }
}

/// The parts of a tab that answers the requests' acts (`TabActs`): their state made — the requests, the
/// notifications, what the Inbox selected —, `Requests` offered and their own `Acts`; none in another tab.
fn parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let services = frame.services();
    let Some(tab) = services.get::<artoo_requests_api::TabActs>() else {
        return Parts::default();
    };
    let requests = cx.new(|cx| {
        // A new request's form open at quit is kept as its draft (#222).
        cx.on_app_quit(|requests: &mut requests::Requests, cx| {
            requests.keep_create(cx);
            async {}
        })
        .detach();
        requests::Requests {
            // The viewer an image opens in is read from them as it is clicked (#211).
            services: Rc::downgrade(&services),
            ..Default::default()
        }
    });
    services.set(requests.clone());
    let notices = cx.new(|_| notices::Notices::default());
    // The plugins' rows done in the Inbox, kept for the app (#263).
    parts_done::load(cx);
    snoozed::load(cx);
    services.set(notices.clone());
    services.set(cx.new(|_| inbox::InboxView::default()));
    // What this tab lists for the other projects' All projects.
    let weak = Rc::downgrade(&services);
    services.set(artoo_shell_api::notices::ListedHere(Rc::new(
        move |project, tab, cx| {
            let Some(services) = weak.upgrade() else {
                return Vec::new();
            };
            let answers = (services.get::<Rc<dyn artoo_agents_api::tab::Agents>>())
                .map(|a| a.inbox_answers(cx))
                .unwrap_or_default();
            let parts = parts_done::not_done(
                artoo_shell_api::notices::Listers::of(&services).rows(cx),
                cx,
            );
            inbox::listed_for(project, tab, notices.read(cx), &answers, &parts, cx)
        },
    )));
    services.set(requests::handle(&requests, &services));
    let acts = requests::acts(&requests, tab);
    services.set(acts.clone());
    services.set(tabs::view(requests.clone(), &frame, cx));
    // The Discussions window, in a tab that says what it is drawn with.
    let tool = services
        .get::<Rc<dyn artoo_requests_api::DiscussionsHost>>()
        .map(|host| discussions::tool(requests.clone(), host, Rc::downgrade(&services), acts, cx));
    let (shows, goes) = (frame.clone(), frame.clone());
    let (numbers, link_kind) = numbers::links(&requests, cx);
    Parts {
        tool,
        actions: vec![
            (
                Box::new(ToggleComments),
                Rc::new(move |_, cx| shows.toggle_tool(artoo_requests_api::DISCUSSIONS, cx)),
            ),
            (
                Box::new(GoToMergeRequests),
                Rc::new(move |_, cx| goes.go_space(artoo_requests_api::SPACE, cx)),
            ),
        ],
        inputs: vec![create::input(requests.clone(), services.clone())],
        // The request being written first: it is over whatever page it was opened on.
        pieces: vec![
            pieces::create_form(requests.clone(), frame.clone()),
            outdated::since_piece(requests.clone(), services.clone()),
            pieces::done(requests.clone(), services),
            reach::piece(requests.clone(), frame.clone()),
        ],
        links: vec![numbers],
        link_kinds: vec![link_kind],
        searches: vec![search::scope(Rc::downgrade(&frame.services()))],
        pages: Some(root::pages(requests, frame, cx)),
        ..Default::default()
    }
}

/// The Inbox's part in a tab that keeps its notifications: its page, and the key that goes to it.
fn inbox_parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let services = frame.services();
    let (Some(notices), Some(view), Some(requests)) = (
        services.get::<Entity<notices::Notices>>(),
        services.get::<Entity<inbox::InboxView>>(),
        services.get::<Entity<requests::Requests>>(),
    ) else {
        return Parts::default();
    };
    let goes = frame.clone();
    // Source ▾ takes the keyboard and opens its menus through the frame (#197).
    view.update(cx, |v, _| v.frame = Some(Rc::downgrade(&frame)));
    Parts {
        actions: vec![(
            Box::new(GoToInbox),
            Rc::new(move |_, cx| goes.go_space(artoo_requests_api::INBOX, cx)),
        )],
        inputs: vec![inbox::sources_input(view.clone(), Rc::downgrade(&services))],
        pages: Some(inbox_page::pages(notices, view, requests, frame, cx)),
        ..Default::default()
    }
}
