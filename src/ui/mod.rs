//! The Artoo window: branches, versions and commits on the left, the diff on the right.

use artoo_ui_kit::hover::TipOwned;
pub(crate) use artoo_ui_kit::{apply_ui_zoom, px, ui_zoom};
mod hover;
use artoo_ui_kit::format::plural;
use artoo_ui_kit::{
    ISLAND_RADIUS, ROW_RADIUS, discussion, format, icons, island, keys, markdown, room, theme,
    words,
};
mod address;
mod agent;
mod agent_acts;
mod agent_comments;
mod agent_events;
mod agent_tools;
mod aim;
mod annotate;
mod attachments;
mod bar;
mod bar_custom;
mod bookmarks;
mod code;
mod commands;
mod comment_place;
mod compare;
mod complete;
mod composer;
mod create;
mod editing;
mod faces;
mod fetch;
mod file_view;
mod find;
mod findfiles;
mod fonts;
mod frame;
mod goline;
mod goto;
mod grouping;
mod groups;
mod held;
mod inbox;
mod input;
mod keyboard;
mod keymap;
mod labeling;
mod linked;
mod lists;
mod md_page;
mod menu;
mod merging;
mod motion;
mod named;
mod narrow;
mod nav;
mod notice_settings;
mod notifications;
mod open_in;
mod opening;
mod outdated;
mod overview;
mod pages;
mod palette;
mod palette_lists;
mod parts;
mod pinned;
mod pins;
mod rail;
mod reactions;
mod recents;
mod replies;
mod request_facts;
mod request_page;
mod requests;
mod reviewed;
mod rework;
mod roots;
mod routes;
mod select;
mod settings;
mod setup;
mod share;
mod shell;
mod shortcuts;
mod side;
mod since;
mod spaces;
mod stack;
mod submit;
mod swipe;
mod system_notes;
mod tabs;
mod toast;
mod tools;
mod tours;
mod typing;
mod undo_request;
mod waiting;
mod watch;
mod welcome;
mod window_state;
mod working;
mod worktree;
mod zones;

use crate::address::Address;
use crate::git::Repo;
use crate::rows::{self, Row};
use crate::storage::{self, DiffMode, Layout, Settings, ViewOptions};
use artoo_branches_api::{Event as BranchesEvent, Selection};
use artoo_review_api::Event as ReviewEvent;
use artoo_review_api::diff::Header;
use artoo_review_api::{CODE_SIZE, Notice, Opt};
use artoo_shell_api::frame::{Drag, Split};
use artoo_shell_api::title;
use gpui::{
    App, Context, FocusHandle, KeyBinding, KeyDownEvent, MenuItem, MouseButton, MouseDownEvent,
    MouseMoveEvent, PathPromptOptions, Point, SharedString, Task, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, div, font, prelude::*, size,
};
use lists::Field;
use menu::{Act, Entry};
use std::cell::Cell as Shared;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use artoo_hosts_api::Host;

/// The host `remote` is on, from the hosts the app was given (`main.rs`). A worker takes it on the window's
/// thread, before it leaves.
pub(crate) fn host_of(remote: &crate::git::WebRemote, cx: &App) -> Arc<dyn Host> {
    artoo_hosts_api::get(cx).of(remote)
}

actions!(
    artoo,
    [
        Open,
        FoldMenu,
        Refresh,
        PreviousCommit,
        ExtendUp,
        ExtendDown,
        NextCommit,
        PreviousFile,
        NextFile,
        PreviousCommitOrFile,
        NextCommitOrFile,
        ToggleUnified,
        CycleMode,
        SetLines,
        SetWords,
        SetStructural,
        NextMatch,
        PreviousMatch,
        FindCommits,
        SearchHere,
        FilterFiles,
        GoBack,
        GoForward,
        ToggleSidebar,
        ToggleFiles,
        ToggleRequests,
        FocusDiff,
        ZenOneFile,
        SetUp,
        MergeRequest,
        RevertRequest,
        CherryPickRequest,
        RevertCommit,
        CloseRequest,
        InstallCommand,
        AmendCommit,
        UndoCommit,
        ShowStashes,
        PullBranch,
        ChangeTarget,
        CherryPickCommit,
        RebaseRequest,
        RebaseRequestWithoutPipeline,
        CopySelection,
        SelectAll,
        NextChange,
        PreviousChange,
        OpenSettings,
        Find,
        ToggleWrap,
        ToggleFullContext,
        FoldComments,
        ToggleWhitespace,
        ToggleOneFile,
        /// ⌘K: a tour done by the person (`tours`).
        TryKeys,
        TryReview,
        TryAgent,
        TryNext,
        TryPaste,
        TrySearch,
        ToggleExpandAll,
        ToggleRichComments,
        ToggleRendered,
        LeaveRequest,
        ToggleAllReviewed,
        NextRequest,
        PreviousRequest,
        CommentLine,
        SubmitReview,
        ApproveRequest,
        SendDraftNow,
        ToggleSince,
        SwitchTo,
        NextDraft,
        PreviousDraft,
        CreateRequest,
        SendToAgent,
        OpenIn,
        RevealInFinder,
        CopyLink,
        CopyArtooLink,
        OpenToast,
        UndoToast,
        OpenLinkInBrowser,
        CopyFocusedLink,
        LinkMenu,
        PinTab,
        ShowShortcuts,
        NameProject,
        ToggleThread,
        ShowOverview,
        ShowCommits,
        ShowChanges,
        NextSection,
        PreviousSection,
        NextOpenItem,
        PreviousOpenItem,
        MarkReviewed,
        OpenRecent,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ToggleBookmark,
        ShowBookmarks,
        ShowStructure,
        ShowWhole,
        ToggleAnnotate,
        FindInFiles,
        GoToName,
        GoToLine,
        ToggleReviewed,
        NextThread,
        PreviousThread,
        ReplyThread,
        ResolveThread,
        DeleteRequestDraft,
        CommentRequest,
        EditComment,
        SnoozeRow,
        ReactNote,
        NextZone,
        PreviousZone,
        Activate,
        PageUp,
        PageDown,
        DiffStart,
        DiffEnd,
        SwitchBranch,
        FocusCommits,
        FocusFiles,
        FocusDiffZone,
        NewTab,
        CloseItem,
        CloseAllPages,
        CloseTab,
        ReopenTab,
        NextTab,
        PreviousTab,
        Tab1,
        Tab2,
        Tab3,
        Tab4,
        Tab5,
        Tab6,
        Tab7,
        Tab8,
        Tab9,
        SearchEverywhere,
        SearchFiles,
        SearchCommits,
        SearchBranches,
        SearchRequests,
        MarkReady,
        MoveRowUp,
        PinPage,
        MoveRowDown,
        SearchActions,
        Compare,
        PaletteUp,
        PaletteDown,
        Quit
    ]
);

/// How many times settings.txt has changed on disk since the start, by Artoo or by anyone: your agent edits it from a
/// comment on a line in Code, and every tab takes a saved change at once (The Design's 110).
static SETTINGS_WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// When settings.txt was last written.
fn settings_written() -> Option<std::time::SystemTime> {
    let file = artoo_core::platform::data_dir()?.join("settings.txt");
    std::fs::metadata(file).ok()?.modified().ok()
}

/// The window root's own commands and Settings' sections, offered before the features': theirs come after them in
/// the keys and in their places, as they always did.
fn offer_own(cx: &mut App) {
    commands::install(cx);
    settings::install(cx);
    agent_tools::install(cx);
    // The pages pinned to every project: one list for the app (Design round 49).
    cx.set_global(pinned::Pinned::load());
}

/// The window, once `install` has wired the crates in (`main.rs`).
pub fn run(path: Option<PathBuf>, install: impl FnOnce(&mut App) + 'static) {
    crate::scheme::register();
    let app = gpui_platform::application().with_assets(icons::Icons);
    // `artoo://` links macOS hands to the app that runs, the one it starts for them too.
    app.on_open_urls(|urls| {
        for url in urls.iter().filter(|u| Address::parse(u).is_some()) {
            artoo_agents::ask_address(url).ok();
        }
    });
    app.run(move |cx: &mut App| {
        offer_own(cx);
        install(cx);
        let bindings = commands::bindings(artoo_shell_api::actions(cx), crate::platform::keys);
        keymap::install(bindings, cx);
        // Before any window: who Artoo is to the system's notifications (#26).
        system_notes::install(cx);
        faces::add_bundled(cx);
        // The first start's theme is light or dark as the system is; a snapshot's dark, the same on every Mac.
        let pinned = cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some();
        let light = !pinned
            && matches!(
                cx.window_appearance(),
                gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight
            );
        theme::load(light);
        motion::set(Settings::load().animations, cx);
        // The themes folder is read again when it changes, with a repository open or not (X52).
        let mut settings_at = settings_written();
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                // The icons folder too (#95).
                // settings.txt written: each tab reads it again as it draws (`reload_settings`).
                let written = settings_written();
                let settings = written != settings_at;
                if settings {
                    settings_at = written;
                    SETTINGS_WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                if theme::reload_if_changed() | crate::file_icons::reload_if_changed() | settings {
                    cx.update(|cx| cx.refresh_windows());
                }
                // Reduce motion may have been turned on or off in System Settings.
                cx.update(motion::refresh);
            }
        })
        .detach();
        if !cfg!(feature = "snapshot") || std::env::var_os("ARTOO_SNAPSHOT").is_none() {
            crate::platform::set_icon();
        }
        cx.on_action(|_: &Quit, cx| cx.quit());
        commands::set_menus(&ViewOptions::load(&Settings::load()), cx);

        // A snapshot renders offscreen: no window shown, no focus taken.
        let offscreen = cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some();
        let mut options = window_options(offscreen, cx);
        // As it was left: its size and place, full screen or not.
        if !offscreen
            && let Some(least) = options.window_min_size
            && let Some((bounds, display)) = window_state::kept(least, cx)
        {
            options.window_bounds = Some(bounds);
            options.display_id = display;
        }
        let window = cx
            .open_window(options, |window, cx| {
                cx.new(|cx| shell::new(path, true, window, cx))
            })
            .expect("open the window");
        if !offscreen {
            cx.activate(true);
        }
        #[cfg(feature = "snapshot")]
        snapshot(window, cx);
        #[cfg(not(feature = "snapshot"))]
        let _ = window;
    });
}

/// A window of Artoo: its size, title bar and smallest size.
fn window_options(offscreen: bool, cx: &mut App) -> WindowOptions {
    let (width, height) = window_size();
    let bounds = gpui::Bounds::centered(None, size(px(width), px(height)), cx);
    WindowOptions {
        show: !offscreen,
        focus: !offscreen,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Artoo".into()),
            appears_transparent: crate::platform::TRANSPARENT_TITLEBAR,
            traffic_light_position: Some(Point::new(px(12.), px(12.))),
        }),
        window_min_size: Some(size(px(900.), px(500.))),
        app_id: Some("artoo".into()),
        ..Default::default()
    }
}

/// Opens `path` in a window of its own (the rail's "Open in a new window").
fn open_new_window(path: PathBuf, cx: &mut App) {
    let options = window_options(false, cx);
    let opened = cx.open_window(options, |window, cx| {
        cx.new(|cx| shell::new(Some(path), false, window, cx))
    });
    if opened.is_ok() {
        cx.activate(true);
    }
}

/// The window's size when none is kept (`window_state`): 1480 × 920, or `ARTOO_SNAPSHOT_SIZE=WxH` in a snapshot (to check the
/// layout of a small window).
fn window_size() -> (f32, f32) {
    #[cfg(feature = "snapshot")]
    if let Some((w, h)) = std::env::var("ARTOO_SNAPSHOT_SIZE")
        .ok()
        .and_then(|v| v.split_once('x').map(|(w, h)| (w.to_owned(), h.to_owned())))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
    {
        return (w, h);
    }
    (1480., 920.)
}

#[cfg(feature = "snapshot")]
/// A snapshot's click, `x,y` in window points: `cmd:x,y` with ⌘ held, `shift:x,y` with ⇧, `right:x,y` a right click.
/// None: not a click.
fn click_at(
    step: &str,
) -> Option<(
    gpui::Point<gpui::Pixels>,
    gpui::MouseButton,
    gpui::Modifiers,
)> {
    let (at, button) = match step.trim().strip_prefix("right:") {
        Some(at) => (at, gpui::MouseButton::Right),
        None => (step.trim(), gpui::MouseButton::Left),
    };
    let (at, modifiers) = if let Some(at) = at.strip_prefix("cmd:") {
        (at, gpui::Modifiers::command())
    } else if let Some(at) = at.strip_prefix("shift:") {
        (at, gpui::Modifiers::shift())
    } else if let Some(at) = at.strip_prefix("ctrl:") {
        (at, gpui::Modifiers::control())
    } else {
        (at, gpui::Modifiers::default())
    };
    let (x, y) = at.split_once(',')?;
    let (x, y) = (x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?);
    Some((gpui::point(gpui::px(x), gpui::px(y)), button, modifiers))
}

/// A snapshot clicks at `at` (`click_at`): the pointer moved there, pressed and let go, each event drawn after it, as a
/// hidden window draws only by hand. `double:` first, the press is a double click's second (a row's rename), without
/// the first's own click.
#[cfg(feature = "snapshot")]
async fn snapshot_click(window: gpui::AnyWindowHandle, at: &str, cx: &mut gpui::AsyncApp) {
    let (at, clicks) = match at.trim().strip_prefix("double:") {
        Some(at) => (at, 2),
        None => (at, 1),
    };
    let Some((position, button, modifiers)) = click_at(at) else {
        return;
    };
    let executor = cx.background_executor().clone();
    let wait = |ms| executor.timer(std::time::Duration::from_millis(ms));
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
        .ok();
    let come = |x: f32| {
        gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position: position + gpui::point(gpui::px(x), gpui::px(0.)),
            pressed_button: None,
            modifiers: Default::default(),
        })
    };
    // It comes in two moves, as a hand's many: a press right after the pointer's first one is lost on some pages
    // (Settings → Accounts).
    let events = [
        come(-1.),
        come(0.),
        gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
            button,
            position,
            modifiers,
            click_count: clicks,
            first_mouse: false,
        }),
        gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
            button,
            position,
            modifiers,
            click_count: clicks,
        }),
    ];
    for event in events {
        cx.update_window(window, |_, window, cx| {
            window.dispatch_event(event, cx);
            window.draw(cx).clear(cx);
        })
        .ok();
        wait(100).await;
    }
    wait(500).await;
}

/// A snapshot drags from one point to another, `drag:200,310>200,360`, and lets go; `…:hold` keeps it held, to
/// see what the drop would do.
#[cfg(feature = "snapshot")]
async fn snapshot_drag(window: gpui::AnyWindowHandle, step: &str, cx: &mut gpui::AsyncApp) {
    let (step, hold) = match step.strip_suffix(":hold") {
        Some(step) => (step, true),
        None => (step, false),
    };
    let Some(((from, ..), (to, ..))) = step
        .split_once('>')
        .and_then(|(a, b)| Some((click_at(a)?, click_at(b)?)))
    else {
        return;
    };
    let moved = |position, pressed_button| {
        gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position,
            pressed_button,
            modifiers: Default::default(),
        })
    };
    let left = Some(gpui::MouseButton::Left);
    let mut events = vec![
        moved(from, None),
        gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
            button: gpui::MouseButton::Left,
            position: from,
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        }),
        moved(from + gpui::point(gpui::px(8.), gpui::px(8.)), left),
        moved(to, left),
        moved(to, left),
    ];
    if !hold {
        events.push(gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
            button: gpui::MouseButton::Left,
            position: to,
            modifiers: Default::default(),
            click_count: 1,
        }));
    }
    let executor = cx.background_executor().clone();
    for event in events {
        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(event, cx);
            window.draw(cx).clear(cx);
        })
        .ok();
        executor.timer(std::time::Duration::from_millis(100)).await;
    }
}

/// A snapshot turns the wheel over a point, `scroll:700,500>600`: the page under it 600 points down (a negative number
/// up), for what sits below the fold — a page that keys do not scroll. `scroll:ctrl:90,66>40*6` turns it six times at
/// once with ⌃ down, as a hand does over the project's name.
#[cfg(feature = "snapshot")]
async fn snapshot_scroll(window: gpui::AnyWindowHandle, step: &str, cx: &mut gpui::AsyncApp) {
    let Some((at, by)) = step.split_once('>') else {
        return;
    };
    let (by, times) = by.split_once('*').unwrap_or((by, "1"));
    let (Some((position, _, modifiers)), Ok(by), Ok(times)) = (
        click_at(at),
        by.trim().parse::<f32>(),
        times.trim().parse::<usize>(),
    ) else {
        return;
    };
    let turn = gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-by))),
        modifiers,
        touch_phase: gpui::TouchPhase::Moved,
    });
    let mut events = vec![gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
        position,
        pressed_button: None,
        modifiers,
    })];
    events.extend(std::iter::repeat_n(turn, times));
    let executor = cx.background_executor().clone();
    let apart = if times > 1 { 30 } else { 100 };
    for event in events {
        cx.update_window(window, |_, window, cx| {
            window.dispatch_event(event, cx);
            window.draw(cx).clear(cx);
        })
        .ok();
        executor
            .timer(std::time::Duration::from_millis(apart))
            .await;
    }
    if times == 1 {
        executor.timer(std::time::Duration::from_millis(500)).await;
    }
}

/// A snapshot holds ⌃ or ⌥ (`held:ctrl`, `held:alt`) or lets it go (`held:`), as the hand does: what a held key shows
/// and hides, and what two taps do.
#[cfg(feature = "snapshot")]
fn snapshot_held(window: gpui::AnyWindowHandle, held: &str, cx: &mut gpui::AsyncApp) {
    let modifiers = match held.trim() {
        "ctrl" => gpui::Modifiers::control(),
        "alt" => gpui::Modifiers::alt(),
        _ => gpui::Modifiers::default(),
    };
    let event = gpui::PlatformInput::ModifiersChanged(gpui::ModifiersChangedEvent {
        modifiers,
        capslock: Default::default(),
    });
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(event, cx);
        window.draw(cx).clear(cx);
    })
    .ok();
}

/// A snapshot's keystrokes, `right right cmd-t`, each drawn after it; `wait` waits a second.
#[cfg(feature = "snapshot")]
async fn snapshot_keys(window: gpui::AnyWindowHandle, keys: &str, cx: &mut gpui::AsyncApp) {
    let executor = cx.background_executor().clone();
    let wait = |ms| executor.timer(std::time::Duration::from_millis(ms));
    for key in keys.split_whitespace() {
        if key == "wait" {
            wait(1000).await;
            continue;
        }
        if let Ok(keystroke) = gpui::Keystroke::parse(key) {
            cx.update_window(window, |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
                window.draw(cx).clear(cx);
            })
            .ok();
        }
        wait(400).await;
    }
}

/// Waits for loading (`ARTOO_SNAPSHOT_DELAY_MS`, 2500 by default), selects a commit by SHA
/// prefix (`ARTOO_SNAPSHOT_COMMIT`) and a file by path (`ARTOO_SNAPSHOT_FILE`), turns on view options
/// (`ARTOO_SNAPSHOT_VIEW=unified,structural,wrap,all-lines,whitespace`, not saved), optionally
/// compares the first and last versions (`ARTOO_SNAPSHOT_VERSIONS=1`), then writes the frame to
/// `ARTOO_SNAPSHOT` and quits.
#[cfg(feature = "snapshot")]
fn snapshot(window: gpui::WindowHandle<shell::Shell>, cx: &mut App) {
    let Some(out) = std::env::var_os("ARTOO_SNAPSHOT").map(PathBuf::from) else {
        return;
    };
    let versions = std::env::var_os("ARTOO_SNAPSHOT_VERSIONS").is_some();
    let Ok(shell) = window.entity(cx) else {
        return;
    };
    let ws = shell.read(cx).first();
    // The pointer away from the window: GPUI starts it where the screen's is, and a row under it would draw hovered
    // (a diff line's +) in one picture and not the next. A snapshot's hover is asked for (`ARTOO_SNAPSHOT_HOVER`).
    window
        .update(cx, |_, window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position: gpui::point(gpui::px(-1000.), gpui::px(-1000.)),
                    pressed_button: None,
                    modifiers: gpui::Modifiers::default(),
                }),
                cx,
            );
        })
        .ok();
    cx.spawn(async move |cx| {
        let executor = cx.background_executor().clone();
        let wait = |ms| executor.timer(std::time::Duration::from_millis(ms));
        let delay = std::env::var("ARTOO_SNAPSHOT_DELAY_MS")
            .ok()
            .and_then(|d| d.parse().ok())
            .unwrap_or(2500);
        wait(delay).await;
        if let Ok(paths) = std::env::var("ARTOO_SNAPSHOT_TABS") {
            // More repositories, each in a tab of its own, `;` between them.
            for path in paths.split(';').filter(|p| !p.is_empty()) {
                let path = std::path::PathBuf::from(path);
                window
                    .update(cx, |shell, window, cx| shell.open_tab(path, window, cx))
                    .ok();
                wait(2500).await;
            }
        }
        if let Ok(prefix) = std::env::var("ARTOO_SNAPSHOT_COMMIT") {
            ws.update(cx, |this, cx| {
                let found = this.branches().and_then(|b| b.commit_ix(&prefix, cx));
                if let Some(ix) = found {
                    this.select_commit(ix, cx);
                }
            });
            wait(1500).await;
        }
        if let Ok(path) = std::env::var("ARTOO_SNAPSHOT_FILE") {
            ws.update(cx, |this, cx| {
                let found = this
                    .shown_diff(cx)
                    .as_ref()
                    .and_then(|d| d.files.iter().position(|f| f.path() == path));
                if let Some(ix) = found {
                    this.select_file(ix, cx);
                }
            });
            wait(1500).await;
        }
        if let Ok(view) = std::env::var("ARTOO_SNAPSHOT_VIEW") {
            ws.update(cx, |this, cx| {
                // Themes (#12), not kept: `theme:linear-light`, `code-theme:linear-dark`, `theme-edit:linear-dark`.
                let mut tried = theme::choice();
                for name in view.split(',') {
                    if let Some(id) = name.trim().strip_prefix("theme:") {
                        // Chosen, not tried, so Appearance names it; a snapshot writes nothing.
                        tried.window = id.to_owned();
                        theme::choose(tried.clone());
                        continue;
                    }
                    // The fetch mark by the search, no remote asked: `fetch-running`, `-done`, `-offline`, `-failed`.
                    if let Some(state) = name.trim().strip_prefix("fetch-") {
                        this.snapshot_fetch(state, cx);
                        continue;
                    }
                    if let Some(id) = name.trim().strip_prefix("code-theme:") {
                        tried.code = Some(id.to_owned());
                        theme::preview(&tried);
                        continue;
                    }
                    // A theme in Appearance's editor (`theme-edit:night`; then `theme-token:3`, `theme-bases`,
                    // `theme-raise`, the editor's own): on Settings → Appearance.
                    if name.trim().starts_with("theme-edit:") {
                        this.settings_open = true;
                        this.settings_section = settings::APPEARANCE;
                        this.open_part_snapshot(name.trim(), cx);
                        continue;
                    }
                    let opt = match name.trim() {
                        "requests" => {
                            this.show(spaces::REQUESTS, None, cx);
                            continue;
                        }
                        "unified" => Opt::Unified,
                        "split" => {
                            this.set_option_unsaved(Opt::Unified, false, cx);
                            continue;
                        }
                        "lines" => {
                            this.set_mode(DiffMode::Lines, cx);
                            continue;
                        }
                        "words" => {
                            this.set_mode(DiffMode::Words, cx);
                            continue;
                        }
                        "structural" => {
                            this.set_mode(DiffMode::Structural, cx);
                            continue;
                        }
                        "underlined" => {
                            // Not saved either: only this frame.
                            this.settings.mark_style = crate::storage::MarkStyle::Underlined;
                            this.rv().set_settings(this.settings.clone(), cx);
                            continue;
                        }
                        "comments" => {
                            // Unsaved sample comments on the first changed line, one being written.
                            let (Some(data), Some(path)) = (
                                &this.diff_data(cx),
                                this.current_path(cx),
                            ) else {
                                continue;
                            };
                            let target =
                                this.rv().rows(cx).iter().find_map(|row| match row {
                                    Row::Split { right: Some(c), .. }
                                    | Row::Unified {
                                        cell: c,
                                        old: false,
                                        ..
                                    } if c.kind == crate::git::LineKind::Added => Some(c.line),
                                    _ => None,
                                });
                            if let Some(line) = target {
                                let code = data.side(false).line(line).0.to_owned();
                                let comment = crate::comment::Comment {
                                    id: 1,
                                    path: path.clone(),
                                    old: false,
                                    line,
                                    code: code.clone(),
                                    body: "Clamp this value — the API rejects anything else."
                                        .into(),
                                    at: "a10f3cf".into(),
                                    ..Default::default()
                                };
                                this.agents.restore_comment(comment, cx);
                                this.start_comment(false, line + 1, cx);
                                if let Some(c) = this.compose.as_mut() {
                                    c.edit = crate::textedit::TextEdit::new(
                                        "Name this after what it holds.",
                                    );
                                }
                                this.refresh_rows(cx);
                            }
                            continue;
                        }
                        // A comment being written with a screenshot uploading and a file that failed (#214).
                        "attachments" => {
                            let line = this.rv().rows(cx).iter().find_map(|row| match row {
                                Row::Split { right: Some(c), .. }
                                | Row::Unified {
                                    cell: c,
                                    old: false,
                                    ..
                                } if c.kind == crate::git::LineKind::Added => Some(c.line),
                                _ => None,
                            });
                            if let Some(line) = line {
                                this.start_comment(false, line, cx);
                                let shot = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                    .join(".github/readme/review.png");
                                let log = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                    .join("CHANGELOG.md");
                                if let Some(c) = this.compose.as_mut() {
                                    c.edit = crate::textedit::TextEdit::new(
                                        "After the fix, the same replay refunds 10.00:",
                                    );
                                    let id = c.attach(shot);
                                    c.upload_progress(id, 0.6);
                                    let id = c.attach(log);
                                    c.upload_failed(id, "GitLab answered 413".into());
                                }
                                this.refresh_rows(cx);
                            }
                            continue;
                        }
                        // An agent comment sent, and the agent asking back with a plan (#10).
                        "agent-form" => {
                            let (Some(data), Some(path)) = (
                                &this.diff_data(cx),
                                this.current_path(cx),
                            ) else {
                                continue;
                            };
                            let line = this.rv().rows(cx).iter().find_map(|row| match row {
                                Row::Split { right: Some(c), .. }
                                | Row::Unified {
                                    cell: c,
                                    old: false,
                                    ..
                                } if c.kind == crate::git::LineKind::Added => Some(c.line),
                                _ => None,
                            });
                            if let Some(line) = line {
                                use crate::comment::{
                                    Answered, Form, FormKind, FormOption, Reply, Sent, State,
                                };
                                let step = |l: &str, on: bool| FormOption {
                                    label: l.into(),
                                    on,
                                    ..Default::default()
                                };
                                // Times from the snapshot's clock: written an hour ago, answered since.
                                let now = artoo_core::clock::now();
                                let comment = crate::comment::Comment {
                                    id: 7,
                                    path: path.clone(),
                                    line,
                                    code: data.side(false).line(line).0.to_owned(),
                                    body: "Keep the last form so Retry can resend it.".into(),
                                    at: "7c5758f".into(),
                                    written: now - 3600,
                                    state: State::Sent,
                                    sent: Some(Sent {
                                        session: "s".into(),
                                        title: "Claude · payments-service".into(),
                                        batch: "b".into(),
                                        delivered: true,
                                        at: now - 3500,
                                    }),
                                    // An earlier question, answered, before the one asked now.
                                    replies: vec![
                                        Reply {
                                            uid: "r0".into(),
                                            body: "Retry from the toast, or from the form?".into(),
                                            form: Some(Form {
                                                kind: FormKind::One,
                                                options: vec![
                                                    step("From the toast", false),
                                                    step("From the form", false),
                                                ],
                                            }),
                                            at: now - 3000,
                                            answered: Some(Answered {
                                                picks: vec![0],
                                                note: "Keep the toast short.".into(),
                                                ..Default::default()
                                            }),
                                        },
                                        Reply {
                                        uid: "r".into(),
                                        body: "That touches three places. Which should I do?"
                                            .into(),
                                        form: Some(Form {
                                            kind: FormKind::Plan,
                                            options: vec![
                                                step("Set `lastForm` in `submit`", true),
                                                step("Clear it on success", true),
                                                step("Add a test: retry after a failure", true),
                                                step(
                                                    "Rename `Done` to `Signed` across the module",
                                                    false,
                                                ),
                                            ],
                                        }),
                                        at: now - 300,
                                        answered: None,
                                    },
                                    ],
                                    ..Default::default()
                                };
                                this.agents.restore_comment(comment, cx);
                                this.refresh_rows(cx);
                            }
                            continue;
                        }
                        "notice" => {
                            let notice = Notice {
                                text: "v3 arrived · this comparison ends at it".into(),
                                undo: Some(((0, 1), "Back to v2".into())),
                            };
                            this.rv().set_notice(Some(notice), cx);
                            continue;
                        }
                        "viewmenu" => {
                            let at = Point::new(px(1090.), px(78.));
                            this.open_live(at, menu::WIDTH, Rc::new(Workspace::view_menu), cx);
                            continue;
                        }
                        "linemenu" => {
                            let sel = artoo_core::select::Sel {
                                old: false,
                                anchor: artoo_core::select::Pos { line: 66, byte: 4 },
                                head: artoo_core::select::Pos { line: 68, byte: 12 },
                            };
                            this.rv().set_sel(Some(sel), cx);
                            this.line_context(false, 67, Point::new(px(900.), px(520.)), cx);
                            continue;
                        }
                        "menu" => {
                            this.search(palette_lists::PROJECTS, cx);
                            continue;
                        }
                        // The right clicks that copy a link (#162): the branch checked out, the
                        // newest commit, a request.
                        "branchmenu" => {
                            if let Some(ix) = this
                                .branches()
                                .and_then(|b| b.list(cx).iter().position(|b| b.is_head))
                            {
                                this.branch_context(ix, Point::new(px(420.), px(160.)), cx);
                            }
                            continue;
                        }
                        "commitmenu" => {
                            this.commit_context(0, Point::new(px(420.), px(160.)), cx);
                            continue;
                        }
                        // The two newest commits picked as one diff, as shift and a click do.
                        "commit-run" => {
                            this.load_commits(0, 1, None, cx);
                            continue;
                        }
                        "requestmenu" => {
                            this.request_context(398, Point::new(px(420.), px(160.)), cx);
                            continue;
                        }
                        "settings" => {
                            this.open_settings(cx);
                            continue;
                        }
                        // About's Open in Code: Artoo's own folder in a tab of its own, settings.txt open in it (The
                        // Design's 110).
                        "settings-file" => {
                            if let Some(dir) = artoo_core::platform::data_dir() {
                                this.open_settings_file(dir, cx);
                            }
                            continue;
                        }
                        // Any section offered, by its id: `settings:requests`.
                        other if other.starts_with("settings:") => {
                            let id = &other["settings:".len()..];
                            let found = (artoo_shell_api::settings_sections(cx).into_iter())
                                .find(|s| s.id == id);
                            if let Some(section) = found {
                                this.open_settings(cx);
                                this.open_settings_section(section.id, cx);
                            }
                            continue;
                        }
                        // Settings' search with these words typed: its hits in their sections' cards, or none.
                        other if other.starts_with("settings-find=") => {
                            this.open_settings(cx);
                            this.settings_query = other["settings-find=".len()..].replace('+', " ");
                            continue;
                        }
                        "settings-general" => {
                            this.open_settings(cx);
                            this.settings_section = settings::ABOUT;
                            continue;
                        }
                        // The token's source, and one made with the SSH key (#142).
                        "settings-requests" => {
                            this.open_requests_settings(cx);
                            continue;
                        }
                        // Fetch in the background's switch (#141).
                        "settings-repository" => {
                            this.open_settings(cx);
                            this.settings_section = settings::PROJECTS;
                            continue;
                        }
                        "swipe" | "onion" => {
                            let mode = if name.trim() == "swipe" {
                                artoo_review_api::ImageMode::Swipe
                            } else {
                                artoo_review_api::ImageMode::Onion
                            };
                            this.rv().set_image_mode(mode, cx);
                            continue;
                        }
                        "agents" => {
                            this.open_settings(cx);
                            this.settings_section = artoo_agents_api::view::SETTINGS;
                            continue;
                        }
                        "send" => {
                            this.open_agent_pick(cx);
                            continue;
                        }
                        // A comment on the rendered document's third block (#11).
                        "page-comment" => {
                            let ix = this.diff_file(cx);
                            this.page_block_comment(ix, cx);
                            continue;
                        }
                        // The comments of the rendered document's third block, opened.
                        "page-notes" => {
                            let ix = this.diff_file(cx);
                            this.page_block_notes(ix, cx);
                            continue;
                        }
                        "fold-places" => {
                            this.set_fold_places(true);
                            continue;
                        }
                        // Merge requests' root narrowed to the ones you wrote (#72).
                        "mine-requests" => {
                            if let Some(requests) = this.requests_api() {
                                requests.set_scope(requests::Scope::Mine, cx);
                            }
                            this.go_space(spaces::REQUESTS, cx);
                            continue;
                        }
                        // Merge requests' root narrowed to the ones that ask for a review.
                        "review-requests" => {
                            if let Some(requests) = this.requests_api() {
                                requests.set_scope(requests::Scope::ReviewMe, cx);
                            }
                            this.go_space(spaces::REQUESTS, cx);
                            continue;
                        }
                        "appearance" => {
                            this.open_settings(cx);
                            this.settings_section = settings::APPEARANCE;
                            continue;
                        }
                        // Set up on a part (#143).
                        "setup" => {
                            this.open_setup(None, cx);
                            continue;
                        }
                        part if part.starts_with("setup-") => {
                            this.open_setup(Some(&part[6..]), cx);
                            continue;
                        }
                        // Applied last, once the request's discussions are in (below).
                        "hover-note" | "reaction-grid" => continue,
                        "inbox" => {
                            this.go_space(spaces::INBOX, cx);
                            continue;
                        }
                        // Every space's open rows shown, folded at first or not (#160).
                        "opens" => {
                            this.nav.folded.clear();
                            continue;
                        }
                        // The new request for the open branch, and one of its lists open.
                        "create" => {
                            this.open_create(None, cx);
                            continue;
                        }
                        menu if menu.starts_with("create-") => {
                            this.open_create_menu(menu, cx);
                            continue;
                        }
                        "all-requests" => {
                            if let Some(requests) = this.requests_api() {
                                requests.set_scope(requests::Scope::All, cx);
                            }
                            this.go_space(spaces::REQUESTS, cx);
                            continue;
                        }
                        // The merged or the closed listed (#114).
                        "merged-requests" | "closed-requests" => {
                            this.set_request_view(
                                if name.trim().starts_with("merged") {
                                    crate::mr::MrState::Merged
                                } else {
                                    crate::mr::MrState::Closed
                                },
                                cx,
                            );
                            this.go_space(spaces::REQUESTS, cx);
                            continue;
                        }
                        "fold-changes" => {
                            this.rv().set_changes_open(false, cx);
                            continue;
                        }
                        // An agent's commit drafted (`draft_commit`): its message in the working tree's field.
                        "commit-drafted" => {
                            let message = "Round money half to even\n\nHALF_UP drifted a cent on split payments.";
                            let money = "app/src/main/kotlin/com/acme/payments/core/Money.kt";
                            this.agent_committing(
                                "Claude Code".into(),
                                message.into(),
                                vec![money.into()],
                                cx,
                            );
                            continue;
                        }
                        // The repository's search for these words, in Code's side panel (Design round 89, C2).
                        other if other.starts_with("find-files=") => {
                            this.set_dfind(other["find-files=".len()..].to_owned(), cx);
                            this.search_repository(cx);
                            continue;
                        }
                        // A tool window on the right, without saving it as the open one.
                        tool if tool.starts_with("tool-") => {
                            if let Some(t) = this.tool_named(&tool[5..]) {
                                this.set_tool(Some(t), cx);
                            }
                            continue;
                        }
                        "keyboard" => {
                            this.open_settings(cx);
                            this.settings_section = settings::KEYBOARD;
                            this.start_field(Field::Keys, cx);
                            continue;
                        }
                        // A keyboard row recording in place, a key pressed that another command has (round 74 A3).
                        "keys-record" => {
                            this.open_settings(cx);
                            this.settings_section = settings::KEYBOARD;
                            this.keys_sel = Some("GoBack");
                            this.recording = Some("GoBack");
                            this.recorded = Some("cmd-b".to_owned());
                            continue;
                        }
                        // Settings → Keyboard waiting for keys to filter by (X55).
                        "keys-by" => {
                            this.open_settings(cx);
                            this.settings_section = settings::KEYBOARD;
                            this.recording = Some(settings::BY_KEYS);
                            continue;
                        }
                        "wrap" => Opt::Wrap,
                        "all-lines" => Opt::FullContext,
                        "comments-folded" => Opt::Comments,
                        "whitespace" => Opt::Whitespace,
                        "one-file" => Opt::OneFile,
                        // A tour at one of its steps: `tour:review:2`.
                        other if other.starts_with("tour:") => {
                            let mut of = other["tour:".len()..].split(':');
                            let kind = match of.next() {
                                Some("review") => tours::Kind::Review,
                                Some("agent") => tours::Kind::Agent,
                                Some("next") => tours::Kind::Next,
                                Some("paste") => tours::Kind::Paste,
                                Some("search") => tours::Kind::Search,
                                _ => tours::Kind::Keys,
                            };
                            // `tour:review:live` goes on by the keys, as a person's.
                            let at = of.next().unwrap_or("1");
                            let still = at != "live";
                            let step = at.parse::<usize>().unwrap_or(1).max(1) - 1;
                            this.shot_tour = Some((kind, step, still));
                            cx.notify();
                            continue;
                        }
                        // A view a feature's part opens (`artoo_shell_api::Parts::snapshots`).
                        other => {
                            this.open_part_snapshot(other, cx);
                            continue;
                        }
                    };
                    // Not saved: a snapshot must not change the user's settings.
                    this.set_option_unsaved(opt, true, cx);
                }
            });
            wait(1500).await;
        }
        if let Ok(text) = std::env::var("ARTOO_SNAPSHOT_FIND") {
            ws.update(cx, |this, cx| {
                this.start_dfind(cx);
                this.set_dfind(text, cx);
                this.step_change(true, cx);
            });
            wait(800).await;
        }
        if let Ok(text) = std::env::var("ARTOO_SNAPSHOT_SEARCH") {
            ws.update(cx, |this, cx| {
                if let Some(branches) = this.branches() {
                    branches.search(text, cx);
                }
                this.rv().recompute_matches(cx);
                cx.notify();
            });
            wait(800).await;
        }
        if versions {
            ws.update(cx, |this, cx| {
                let count = this.branches().map_or(0, |b| b.versions(cx).len());
                if count > 1 {
                    this.select_versions(0, count - 1, cx);
                }
            });
            wait(1500).await;
        }
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("interdiff")) {
            ws.update(cx, |this, cx| this.select_interdiff(0, cx));
            wait(1500).await;
        }
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("worktree")) {
            ws.update(cx, |this, cx| this.open_working_tree(cx));
            wait(2500).await;
        }
        if let Ok(spec) = std::env::var("ARTOO_SNAPSHOT_COMPARE") {
            ws.update(cx, |this, cx| {
                let repo = this.root.as_ref().and_then(|r| Repo::open(r).ok());
                let mut sides = spec
                    .split(',')
                    .filter_map(|s| Some((s.to_owned(), repo.as_ref()?.resolve(s).ok()?)));
                if let (Some(base), Some(head)) = (sides.next(), sides.next()) {
                    // As ⌥⌘C opens it: a comparison page of Branches.
                    this.arrive(
                        nav::Page::Compare(base.clone(), head.clone(), true).route(),
                        cx,
                    );
                    this.run_compare(base, head, true, None, cx);
                }
            });
            wait(1500).await;
        }
        if let Ok(query) = std::env::var("ARTOO_SNAPSHOT_PALETTE") {
            ws.update(cx, |this, cx| {
                // `faces:` the interface's faces (#24).
                let id = if query.starts_with("compare:") {
                    artoo_branches_api::COMPARE
                } else if query.starts_with("faces:") {
                    palette_lists::faces_of(false)
                } else {
                    artoo_shell_api::search::ALL
                };
                this.search(id, cx);
                this.type_in_palette(
                    query
                        .trim_start_matches("compare:")
                        .trim_start_matches("faces:"),
                    cx,
                );
            });
            wait(500).await;
        }
        // Opening another repository while this one is open: the card asks, or Settings decides.
        if let Ok(path) = std::env::var("ARTOO_SNAPSHOT_OPEN") {
            // Or a place in it, by its `artoo://` link.
            match Address::parse(&path) {
                Some(address) => {
                    ws.update(cx, |this, cx| this.open_address(address, cx));
                    wait(2000).await;
                }
                None => {
                    ws.update(cx, |this, cx| this.request_open(path.into(), None, cx));
                    wait(500).await;
                }
            }
        }
        if let Ok(iid) = std::env::var("ARTOO_SNAPSHOT_MR") {
            ws.update(cx, |this, cx| {
                if let Ok(iid) = iid.parse() {
                    this.open_request(iid, cx);
                }
            });
            wait(2000).await;
        }
        // A state of the requests list, as `requests.html?s=<state>` (round 41), with no host asked. After the request
        // `ARTOO_SNAPSHOT_MR` opened: opening it reads its page, which would answer over the state.
        if let Ok(state) = std::env::var("ARTOO_SNAPSHOT_FRESH") {
            ws.update(cx, |this, cx| {
                if let Some(requests) = this.requests_api() {
                    if this.nav.space == spaces::INBOX {
                        requests.force_inbox_fresh(&state, cx);
                        cx.notify();
                        return;
                    }
                    match this.shown_page() {
                        // One the list does not have: what its page says is the list's own state.
                        Some(crate::ui::nav::Page::Request(iid))
                            if this.find_request(iid, cx).is_some() =>
                        {
                            requests.force_page_fresh(&state, cx)
                        }
                        _ => requests.force_fresh(&state, cx),
                    }
                }
                cx.notify();
            });
            wait(600).await;
        }
        // Places opened lately, newest first, for ⌘E and ⌘K's Recent: `file:<path>@<request>:<line>` (a branch's file
        // without `@`), `request:<iid>`, `commit:<sha>|<summary>`, `;` between them.
        if let Ok(places) = std::env::var("ARTOO_SNAPSHOT_RECENT") {
            ws.update(cx, |this, cx| this.snapshot_recent(&places, cx));
        }
        // Merge's card, or its list of what is in the way, before the keys (#164).
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("merge")) {
            ws.update(cx, |this, cx| this.open_merge(cx));
            wait(500).await;
        }
        // Files open in Code, before the keys: `ARTOO_SNAPSHOT_CODE=README.md,src/main.rs` keeps each and previews the
        // last; `code-tabs` alone is this repository's README and main (#20).
        let code = std::env::var("ARTOO_SNAPSHOT_CODE").ok().or_else(|| {
            std::env::var("ARTOO_SNAPSHOT_VIEW")
                .is_ok_and(|v| v.contains("code-tabs"))
                .then(|| "README.md,src/main.rs".to_owned())
        });
        if let Some(code) = &code {
            let files: Vec<&str> = (code.split(',').map(str::trim))
                .filter(|f| !f.is_empty())
                .collect();
            ws.update(cx, |this, cx| {
                for (ix, file) in files.iter().enumerate() {
                    let preview = files.len() > 1 && ix + 1 == files.len();
                    this.open_code_file((*file).into(), preview, cx);
                }
            });
            wait(1500).await;
        }
        // Every motion held at a share of its way (`ARTOO_SNAPSHOT_MOTION_AT=0.5`, #56): what the views set is drawn
        // at rest first, then what the keys and everything after them start moving stays at that share — or from a
        // `hold` among the keys, the ones before it at rest too (`ctrl-tab ctrl-tab wait hold cmd-j`).
        let hold_key = std::env::var("ARTOO_SNAPSHOT_KEYS")
            .is_ok_and(|k| k.split_whitespace().any(|k| k == "hold"));
        if artoo_ui_kit::motion::held().is_some() && !hold_key {
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .ok();
            artoo_ui_kit::motion::hold();
        }
        if let Ok(keys) = std::env::var("ARTOO_SNAPSHOT_KEYS") {
            // Keystrokes sent to the window itself (not the keyboard), e.g. `right right cmd-t`.
            // `wait` gives a diff a second to load before the next key.
            // Showing motion (#56): a frame right after each key, as a shown window draws one,
            // and none of the usual pause after the last.
            let motion = std::env::var_os("ARTOO_SNAPSHOT_MOTION").is_some();
            if motion {
                // What the keys move must be on screen before them.
                cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                    .ok();
            }
            let keys: Vec<&str> = keys.split_whitespace().collect();
            for (n, key) in keys.iter().enumerate() {
                if *key == "wait" {
                    wait(1000).await;
                    continue;
                }
                if *key == "hold" {
                    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                        .ok();
                    artoo_ui_kit::motion::hold();
                    continue;
                }
                if let Ok(keystroke) = gpui::Keystroke::parse(key) {
                    cx.update_window(window.into(), |_, window, cx| {
                        window.dispatch_keystroke(keystroke, cx);
                        if motion {
                            window.draw(cx).clear(cx);
                        }
                    })
                    .ok();
                }
                if !(motion && n + 1 == keys.len()) {
                    wait(400).await;
                }
            }
        }
        // A plugin's notice as its toast lands (#198), with the sample sources (`ARTOO_SNAPSHOT_SOURCES`): `Jira ·
        // Assigned to you`, the issue under it, Open ⌥↵ and ⋯; and an error under it.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-notice")) {
            ws.update(cx, |this, cx| {
                let open = system_notes::OpenNotice {
                    key: "PAY-412:assigned".to_owned(),
                };
                let toast = artoo_shell_api::Toast::new("Assigned to you")
                    .kind("jira.assigned")
                    .about("PAY-412 Refund rounds down on partial captures")
                    .button("Open", open);
                this.show_toast(toast, cx);
                if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-error")) {
                    this.error = Some("Couldn't save the draft: the disk is full".into());
                    this.take_error(cx);
                }
            });
            wait(1000).await;
        }
        // A tour that cannot be done here says what it is for (`toast-tour`): a title alone, longer than its width.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-tour")) {
            cx.update_window(window.into(), |_, window, cx| {
                ws.update(cx, |this, cx| this.try_tour(tours::Kind::Review, window, cx))
            })
            .ok();
            wait(1000).await;
        }
        // Words longer than its width (`toast-long`): all of them, on as many lines as they take.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-long")) {
            ws.update(cx, |this, cx| {
                let toast = artoo_shell_api::Toast::new(
                    "Mira Oduya asked for your review again after pushing 4 commits",
                )
                .about(
                    "!398 Refactor payment retry backoff so a partial capture is tried again with its own \
                     limit, and the ledger's entry waits for the last of them",
                )
                .button("Open", ToggleWrap);
                this.show_toast(toast, cx);
            });
            wait(1000).await;
        }
        // The type's other shapes: a success with a body and Undo (`toast-success`).
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-success")) {
            ws.update(cx, |this, cx| {
                let words =
                    artoo_ui_kit::toast::Words::new("Moved to AI solutions team Q4 Sprint 4")
                        .tone(artoo_ui_kit::toast::Tone::Success)
                        .about("PFM-412 Retry category suggestions after a timeout");
                this.toasts.update(cx, |t, cx| {
                    t.show_with(words, "Undo", std::rc::Rc::new(|_: &mut gpui::App| {}), cx)
                });
            });
            wait(1000).await;
        }
        // A chat that began listening, as its toast (`toast-chat`): the words, the branch under them, Show and Stop
        // listening.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-chat")) {
            ws.update(cx, |this, cx| {
                let said = artoo_agents_api::tab::Said {
                    text: "Codex started listening".into(),
                    session: "snapshot".into(),
                    branch: "feature/ledger-cache".into(),
                    began: true,
                };
                let mark = this.agents.mark(&said.session, cx);
                this.show_toast(toast::listening(&said, mark), cx);
            });
            wait(1000).await;
        }
        // A host connected, as its toast (`toast-connected`): Connected as, the way in, Settings at the right.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-connected")) {
            ws.update(cx, |this, cx| {
                this.connected(
                    Some("Connected as @you\nArtoo (MacBook) · api · 30 days".into()),
                    cx,
                );
            });
            wait(1000).await;
        }
        // News with one action and no body (`toast-info`): the action under the title. The last of those asked for, so
        // it is in front where several make the deck.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-info")) {
            ws.update(cx, |this, cx| {
                this.toasts.update(cx, |t, cx| {
                    t.show_with(
                        "Comment deleted",
                        "Undo",
                        std::rc::Rc::new(|_: &mut gpui::App| {}),
                        cx,
                    )
                });
            });
            wait(1000).await;
        }
        // Work under way (`toast-working`), and its end in the same toast (`toast-worked`): Design round 68, C4.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-work")) {
            let done = std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("worked"));
            ws.update(cx, |this, cx| {
                use artoo_ui_kit::toast::Words;
                let name = "feature/login-state";
                let words = Words::new(format!("Pushing {name}…")).about("2 commits to origin");
                this.toasts.update(cx, |t, cx| {
                    let nothing: artoo_ui_kit::toast::OnPress = std::rc::Rc::new(|_| {});
                    let id = t.show_working(words.naming(name), Some(nothing.clone()), cx);
                    if done {
                        let words = Words::new(format!("Pushed {name}"))
                            .about("2 commits · origin is up to date")
                            .naming(name);
                        t.settle(id, words, true, Some(("Open a merge request", nothing)), cx);
                    }
                });
            });
            wait(1000).await;
        }
        // The open page called by a name of the reviewer's (`renamed`), as `names.txt` would have it: its row says the
        // name with the number kept.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("renamed")) {
            ws.update(cx, |this, cx| {
                if let Some(item) = this.nav_page().and_then(|p| this.item_of(p))
                    && let Some(root) = this.root.clone()
                {
                    let key = storage::name_key(&root, &item.text());
                    this.page_names.insert(key, "Refund rounding".to_owned());
                    cx.notify();
                }
            });
            wait(500).await;
        }
        // The open page's rename field open in its row (`rename-edit`), its name selected.
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("rename-edit")) {
            ws.update(cx, |this, cx| {
                if let Some(item) = this.nav_page().and_then(|p| this.item_of(p)) {
                    this.start_rename(item, cx);
                }
            });
            wait(500).await;
        }
        // The newest toast's button pressed: where an agent's news leads (#150).
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("toast-act")) {
            ws.update(cx, |this, cx| {
                this.press_toast(cx);
            });
            wait(2500).await;
        }
        // Changes sent on the request open, to see them waiting or refused (#139).
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("changes")) {
            ws.update(cx, |this, cx| this.snapshot_changes(cx));
            wait(1500).await;
        }
        // Make the token pressed on the connect panel's offer, with ARTOO_SSH_FIXTURE (#142): hosts' part makes it
        // once the panel is drawn (`ssh-make`).
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("ssh-make")) {
            wait(1500).await;
        }
        // Settings → Merge requests after the keys, the SSH key picked there by hosts' part (#156).
        if std::env::var("ARTOO_SNAPSHOT_VIEW").is_ok_and(|v| v.contains("ways-settings")) {
            ws.update(cx, |this, cx| this.open_requests_settings(cx));
            wait(1500).await;
        }
        // Open in's ▾ under its button, on the page the keys reached (#78).
        if std::env::var("ARTOO_SNAPSHOT_MENU").as_deref() == Ok("open-in") {
            ws.update(cx, |this, cx| {
                let at = gpui::point(gpui::px(this.win_width), gpui::px(84.));
                this.open_in_menu_here(at, cx)
            });
            wait(600).await;
        }
        // A row's menu in the menu of open pages (#246): `request:<number>`, `group:<name>`.
        if let Ok(row) = std::env::var("ARTOO_SNAPSHOT_MENU")
            && (row.starts_with("request:") || row.starts_with("group:"))
        {
            ws.update(cx, |this, cx| this.snapshot_row_menu(&row, cx));
            wait(600).await;
        }
        // The menus beside the open one, as a pointer resting on each label in turn opens them, with no pointer:
        // `Move to>Refunds>Ledger`.
        if let Ok(path) = std::env::var("ARTOO_SNAPSHOT_SUBMENU") {
            ws.update(cx, |this, cx| {
                let labels: Vec<&str> = path.split('>').map(str::trim).collect();
                this.ctx_menu.update(cx, |m, cx| m.show_subs(&labels, cx));
            });
            wait(600).await;
        }
        // The pointer resting at `x,y` (window points) long enough for a tooltip or a card (#53).
        // A click at a point of the window, after the keys: what only the mouse opens (an image whole, #211).
        // `x,y`, or several clicks one after another: `x,y;x,y` (a menu opened, then an item of it picked); `cmd:x,y`
        // a ⌘-click (a name's declarations, #207); `right:x,y` a right click (a commit's menu, #208).
        let clicks = std::env::var("ARTOO_SNAPSHOT_CLICK").unwrap_or_default();
        for at in clicks.split(';').filter(|c| !c.trim().is_empty()) {
            snapshot_click(window.into(), at, cx).await;
        }
        // Keys after the clicks (`ARTOO_SNAPSHOT_THEN`, as `ARTOO_SNAPSHOT_KEYS`): what a click opened, moved in (a
        // theme's list dropped from its row, #204).
        if let Ok(keys) = std::env::var("ARTOO_SNAPSHOT_THEN") {
            snapshot_keys(window.into(), &keys, cx).await;
        }
        // Clicks and keys in any order (`ARTOO_SNAPSHOT_STEPS`, F61): steps apart by `;`, each a click as
        // `ARTOO_SNAPSHOT_CLICK` takes one, `wait`, or keys as `ARTOO_SNAPSHOT_KEYS` — `620,410; f i x; cmd-enter`
        // clicks a field, types in it and sends it, what keys before clicks could not; `drag:…` drags, `scroll:…`
        // turns the wheel, `hover:x,y` moves the pointer there (a key then acts on what is under it), `git:…` runs git in
        // the project.
        if let Ok(steps) = std::env::var("ARTOO_SNAPSHOT_STEPS") {
            for step in steps.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                // `git:commit --allow-empty -m Later`: git run in the project, as someone else's hand there.
                if let Some(args) = step.strip_prefix("git:") {
                    let root = ws.read_with(cx, |this, _| this.root.clone());
                    if let Some(root) = root {
                        let ran = std::process::Command::new("git")
                            .arg("-C")
                            .arg(&root)
                            .args(args.split_whitespace())
                            // An invented hand's, at the picture's own time: the same picture on every computer.
                            .envs([
                                ("GIT_AUTHOR_NAME", "Kestrel Okafor"),
                                ("GIT_AUTHOR_EMAIL", "kestrel@example.com"),
                                ("GIT_COMMITTER_NAME", "Kestrel Okafor"),
                                ("GIT_COMMITTER_EMAIL", "kestrel@example.com"),
                            ])
                            .envs(["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"].map(|k| (k, format!("{} +0000", artoo_core::clock::now()))))
                            .output();
                        if !ran.is_ok_and(|o| o.status.success()) {
                            eprintln!("snapshot: git {args} did not run");
                        }
                    }
                    continue;
                }
                if let Some((x, y)) = (step.strip_prefix("hover:"))
                    .and_then(|at| at.split_once(','))
                    .and_then(|(x, y)| Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?)))
                {
                    cx.update_window(window.into(), |_, window, cx| {
                        window.dispatch_event(
                            gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                                position: gpui::point(gpui::px(x), gpui::px(y)),
                                pressed_button: None,
                                modifiers: gpui::Modifiers::default(),
                            }),
                            cx,
                        );
                        window.draw(cx).clear(cx);
                    })
                    .ok();
                    wait(200).await;
                } else if let Some(drag) = step.strip_prefix("drag:") {
                    snapshot_drag(window.into(), drag, cx).await;
                } else if let Some(scroll) = step.strip_prefix("scroll:") {
                    snapshot_scroll(window.into(), scroll, cx).await;
                } else if let Some(held) = step.strip_prefix("held:") {
                    snapshot_held(window.into(), held, cx);
                } else if click_at(step.strip_prefix("double:").unwrap_or(step)).is_some() {
                    snapshot_click(window.into(), step, cx).await;
                } else {
                    snapshot_keys(window.into(), step, cx).await;
                }
            }
        }
        // The keyboard helpers as a held ⌘ (`cmd`) or ⌃⌘ (`ctrl-cmd`) shows them (#193): after the
        // keys and clicks, as a key pressed puts them away.
        if let Ok(held) = std::env::var("ARTOO_SNAPSHOT_HELD") {
            use artoo_ui_kit::keys::Held;
            artoo_ui_kit::keys::set_held(Some(if held == "ctrl-cmd" {
                Held::CtrlCmd
            } else {
                Held::Cmd
            }));
            cx.update_window(window.into(), |_, window, _| window.refresh())
                .ok();
        }
        // `x,y`, or `cmd:x,y` with ⌘ held (a name underlined in Code, #207).
        let hover = std::env::var("ARTOO_SNAPSHOT_HOVER").unwrap_or_default();
        let (hover, held) = match hover.trim().strip_prefix("cmd:") {
            Some(at) => (at.to_owned(), gpui::Modifiers::command()),
            None => (hover, gpui::Modifiers::default()),
        };
        if let Some((x, y)) = hover.split_once(',')
            && let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>())
        {
            // The keys' results drawn first: a hover reads the frame on screen.
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .ok();
            for dx in [0., 1.] {
                cx.update_window(window.into(), |_, window, cx| {
                    window.dispatch_event(
                        gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                            position: gpui::point(gpui::px(x + dx), gpui::px(y)),
                            pressed_button: None,
                            modifiers: held,
                        }),
                        cx,
                    );
                    // A hidden window draws only by hand: the hover is known after a frame.
                    window.draw(cx).clear(cx);
                })
                .ok();
                wait(200).await;
            }
            wait(1400).await;
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .ok();
            wait(300).await;
        }
        // The first discussion's first note hovered: its reaction bar, or ☺+ open (#9).
        if let Ok(view) = std::env::var("ARTOO_SNAPSHOT_VIEW")
            && (view.contains("hover-note") || view.contains("reaction-grid"))
        {
            ws.update(cx, |this, cx| {
                let note = this
                    .request_threads(cx)
                    .iter()
                    .find(|t| t.path.is_some())
                    .and_then(|t| t.notes.first())
                    .map(|n| n.id);
                this.hover_note = note;
                if view.contains("reaction-grid")
                    && let Some(note) = note
                    && let Some(requests) = this.requests_api()
                {
                    requests.open_grid(note, cx);
                }
                this.refresh_rows(cx);
                cx.notify();
            });
            wait(500).await;
        }
        // A hidden window gets no display-link frames: draw one by hand. Images start decoding
        // in the background at a draw, so a first draw, a pause, then the one that is saved.
        // `ARTOO_SNAPSHOT_MOTION=<ms>` keeps motion on (#56) and saves the frame that many
        // milliseconds after that first draw, midway through what the keys set moving.
        let midway = std::env::var("ARTOO_SNAPSHOT_MOTION")
            .ok()
            .and_then(|ms| ms.parse().ok());
        if midway.is_none() {
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .ok();
        }
        wait(midway.unwrap_or(800)).await;
        // `update_window` leaves the root view free for the draw to render. What a draw measures is used by the next
        // (the page bar's folds, #186), which a shown window gets on its next frame: two more draws before the saved one.
        let saved = cx.update_window(window.into(), |_, window, cx| {
            for _ in 0..3 {
                window.draw(cx).clear(cx);
            }
            window
                .render_to_image()
                .and_then(|image| Ok(image.save(&out)?))
        });
        if let Err(err) = saved.and_then(|r| r) {
            eprintln!("snapshot failed: {err:#}");
        }
        cx.update(|cx| cx.quit());
        // A window with no project stays after its quit (2026-12-11, cause not found): its picture is saved, so the
        // process ends itself rather than keep the gallery waiting out its timeout.
        wait(3000).await;
        std::process::exit(0);
    })
    .detach();
}

/// What a page's `⋯` holds.
type PageMore = Rc<std::cell::RefCell<Vec<Vec<artoo_shell_api::MenuItem>>>>;

pub struct Workspace {
    focus: FocusHandle,
    layout: Layout,
    drag: Option<Drag>,
    root: Option<PathBuf>,
    /// The repositories opened lately, each with when (`storage::recent_opened`).
    recent: Vec<(PathBuf, Option<i64>)>,
    error: Option<SharedString>,
    /// Errors and news shown as toasts (`toast.rs`).
    toasts: gpui::Entity<artoo_ui_kit::toast::Toasts<toast::Press>>,
    /// A link's target waiting for its repository to load (`goto.rs`).
    pending_link: Option<address::Goal>,
    /// The pinned page of another project this tab shows, by its key (Design round 49, O1): that project's tab is
    /// on screen, drawing this one's title bar, rail and menu around its page.
    visiting: Option<artoo_core::route::Route>,
    /// The tab this one is on screen for, showing its own pinned page with that tab's title bar, rail and menu.
    host_tab: Option<gpui::WeakEntity<Workspace>>,
    /// The pinned page this tab was opened to show for another, waiting for its pages to be read back.
    visit_pending: Option<artoo_core::route::Route>,
    /// The rows of the tab this menu is drawn inside, lent while it is drawn for it (`lend_rows`): its id and them.
    lent: std::cell::RefCell<pinned::Lent>,
    /// The comment or line a link pointed at, waiting for the request's diff and discussions.
    spot: Option<goto::Spot>,
    /// What Settings → Keyboard is filtered by.
    keys_filter: String,
    /// The row of Settings → Keyboard the keyboard is on, by its keymap name (#193): ↑ ↓ from the filter move it,
    /// ↵ changes its key.
    keys_sel: Option<&'static str>,
    /// What Settings' search has typed (#203): its hits stand for the section while it is not empty.
    settings_query: String,
    /// The row of Settings a door led to (⌘K's pick, a hit's Show), by its name: lit until another section, the
    /// search or esc (#203).
    settings_lit: Option<gpui::SharedString>,
    /// The row of Settings the keyboard is on (⇥), by its name (#203).
    settings_focus: Option<gpui::SharedString>,
    /// The filter is a key pressed (By keys): rows with exactly that key.
    keys_exact: bool,
    /// The part of Settings shown.
    /// The section of Settings on, by its id.
    settings_section: &'static str,
    /// A selection in the text of a comment (`markdown::TextSel`).
    note_sel: Option<markdown::TextSel>,
    /// What a double or triple click in a comment's text (or Code's file) took: a drag or ⇧-click from it grows by
    /// words or blocks (#250).
    note_unit: Option<select::NoteUnit>,
    /// The reply being written was begun on Overview, to discussion `0`: drawn under its card there and nowhere
    /// else (#255).
    overview_reply: Option<usize>,
    /// The action whose new key Settings → Keyboard is waiting for.
    recording: Option<&'static str>,
    /// The key pressed while it waits, kept by ↵ (Design round 74 A3).
    recorded: Option<String>,
    /// Zen (⌘.): whether Changes was open before it folded them; the side panel hides while it lasts.
    zen: Option<bool>,
    /// Zen shows one file at a time, at a reading width (⌥⌘., #55).
    zen_one: bool,
    /// The side panel last drawn folded for room, and when that last changed: it slides out as the tool window takes
    /// its room, and back in (the owner, 2026-12-03: it vanished in one frame).
    side_room: std::cell::Cell<(bool, Option<std::time::Instant>)>,
    /// The page drawn last and when it came, which fades in (`page_in`).
    page_came: std::cell::RefCell<(String, Option<std::time::Instant>)>,
    /// Back and forward as a swipe on the page, and back over a tool window (`swipe.rs`).
    swipe: std::rc::Rc<std::cell::RefCell<swipe::Swipe>>,
    tool_swipe: std::rc::Rc<std::cell::RefCell<swipe::Swipe>>,
    /// The pending comment ⌥N / ⌥P is on.
    draft_at: Option<usize>,
    title: String,
    /// The branch open, its commits and versions, what the diff shows of them (`artoo_branches`).
    /// What the tab's features offer one another (`Frame::services`): Code among them (#165).
    services: Rc<artoo_shell_api::Services>,
    /// The project is a plain folder, not a git repository: Code is all it has (#75).
    plain: bool,
    /// The file Code opens once the folder being opened is read: About's settings.txt (The Design's 110).
    pending_file: Option<String>,
    /// The file to pick once a commit's diff is in, and the commit.
    commit_file: Option<(git2::Oid, String)>,
    /// How many writes of settings.txt this tab has taken (`SETTINGS_WRITES`).
    settings_writes: u64,
    /// The project's main working tree: where its notes for the agents are kept, whatever
    /// worktree is open (#77).
    project: Option<PathBuf>,
    zone: zones::Zone,
    fetch: fetch::Fetch,
    shell: Option<gpui::WeakEntity<shell::Shell>>,
    /// The window this workspace is in: a repository can open in a new tab of it from anywhere.
    window: gpui::AnyWindowHandle,
    /// The "this tab or a new tab?" card (`opening.rs`).
    open_ask: Option<opening::OpenAsk>,
    /// Its agents (`artoo_agents_api::tab`): the chats of this repository, read on every beat, the
    /// review comments to them, their notes on the lines of their changes (#151), the "send to which
    /// chat?" card, Settings → Agents' connecting.
    agents: Rc<dyn artoo_agents_api::tab::Agents>,
    /// Requests an agent gathered under Merge requests not opened since: the first open goes to
    /// its comments (#148).
    agent_fresh: HashSet<u64>,
    /// One's own public note asked about before it is deleted (#76).
    confirm_note: Option<u64>,
    /// The Inbox place is shown, and which of its notifications it lists.
    inbox: bool,
    /// The note under the pointer: its reaction bar shows (#9).
    hover_note: Option<u64>,
    /// The note under the pointer on an agent's card: the surface, its comment, which of its notes.
    hover_agent: Option<(agent_comments::Shown, u64, usize)>,
    /// Where the reply on an agent's card, or an edit of it, is written: the comment's card may be on two at once.
    /// What the page's `⋯` holds, as its bar was last drawn: a right click on the page opens it too.
    page_more: PageMore,
    /// The tour that comes at the next frame (`tours`).
    tour_due: Option<tours::Kind>,
    /// The image on the clipboard as the window was left with a comment begun (`paste_before`).
    copied_before: Option<u64>,
    answer_in: agent_comments::Shown,
    /// The agent's comment whose reply ⇥ made a comment for everyone, and the line it is on (path, old, line).
    switched_from: Option<(u64, (String, bool, u32))>,
    /// The comment to go to once the diff of the page it was written on is in.
    wanted: Option<(address::Want, artoo_core::route::Route)>,
    /// The menu's scroll (#146).
    places: spaces::Places,
    /// The card for a new merge request, while it is open.
    /// The keyboard card is open.
    shortcuts: bool,
    zoom_applied: bool,
    bookmarks: bookmarks::Store,
    /// Places opened lately, newest first.
    recents: Vec<recents::Entry>,
    /// A mention in comment text under the pointer, and its card (X62).
    mention_hover: Option<hover::MentionHover>,
    /// The whole text of the row picked last, open at the row (F1, #184).
    whole: Option<hover::Whole>,
    /// When panes last opened or closed, to draw them coming and going (#56).
    motion: motion::Marks,
    /// The page a drop or Move to just took into a group: its row lit a moment (The Design's 24, `.just`).
    moved_lit: Option<artoo_core::route::Route>,
    /// The rows decorators put under the lines laid out last, by their row's id (`Row::Decoration`, `pins.rs`).
    /// Each kept with its file's path, dropped when that file is laid out again.
    decorated: std::cell::RefCell<
        std::collections::HashMap<u64, (String, artoo_review_api::decorations::Under)>,
    >,
    /// The tool window last open, drawn on its way out.
    last_tool: Option<&'static str>,
    /// The menu just closed, drawn fading out.
    /// Open in's choices kept per extension, and the app its button names (#78).
    open_with: std::collections::HashMap<String, open_in::App>,
    open_cache: open_in::Cache,
    /// Whether the request's diff is on screen, as the tab began to draw: what the Discussions window's icon asks
    /// while the tab draws, when the tab cannot be read.
    discussions_showing: Rc<std::cell::Cell<bool>>,
    /// Whether the side panel is on screen, docked or as the drawer, as the tab began to draw: what a part asks
    /// (`Frame::side_shown`) from wherever it is, the tab being drawn or changed included.
    side_shown: Rc<std::cell::Cell<bool>>,
    /// The repository's search while it is open, as the tab began to draw: what Code's side panel draws in its tree's
    /// place (`artoo_code_api::Host::side_search`), asked while the tab draws.
    side_search: Rc<std::cell::RefCell<Option<gpui::AnyView>>>,
    /// The branch Revert or Cherry-pick… made, until the branches are read again with it (`undo_request`).
    undo_waiting: Option<String>,
    /// The search over all files of the diff, while it is open.
    /// The window's width in logical pixels, as of the last frame.
    win_width: f32,
    /// The pages' area as last drawn, in the design's pixels: what the side panel, the page and a docked tool window
    /// share (#195). 0 before it is drawn.
    pages_width: Rc<std::cell::Cell<f32>>,
    /// The pages' area once the menu has folded or opened, while it moves: what the side panel's room is measured
    /// against, so it folds as the menu starts and not half-way (the owner, 2026-12-22).
    pages_aim: Option<f32>,
    /// The file on Code's page a module's or a plugin's opener shows (`artoo_shell_api::openers`): its path, the
    /// revision it is read at and the opener's view, or none when Code shows it; made once while that file is the one shown.
    opened: std::cell::RefCell<Option<file_view::Opened>>,
    /// The files an opener claims that are read as their text until the tab closes.
    opened_as_text: HashSet<String>,
    /// Discussions whose open or folded state differs from the default (a resolved one is folded).
    toggled_mr: HashSet<usize>,
    /// Agent comments the reader folded.
    toggled_agent: HashSet<u64>,
    /// The discussion `r`, `x` and ⇧n / ⇧p act on (an index into the request's threads).
    thread_at: Option<usize>,
    /// ⌥ tapped twice shows the keys of what is on screen (#193): where its taps stand.
    taps: held::Taps,
    /// The tour a snapshot asked for, begun at the next frame: its window is known there.
    shot_tour: Option<(tours::Kind, usize, bool)>,
    /// A notification opened on a comment: once its line's history is in, an outdated one opens
    /// on the diff since it (request, note).
    since_on_open: Option<(u64, u64)>,
    /// A request opened anew: once its diff and versions are in, it shows what changed since the version you read,
    /// when a push came after it (#187).
    since_keep: Option<u64>,
    /// The working tree's files Code's tree was last read at (`WorkingFiles::listing`), while Code shows them.
    code_listing: Option<u64>,
    /// A file as it was at the version you read, picked to be shown in All changes once its diff is in.
    still_wanted: Option<String>,
    /// Merge requests agents drafted (#152), with who did: the last one for each branch, until
    /// the reviewer creates it.
    agent_requests: Vec<(String, crate::bus::RequestDraft)>,
    /// The branch whose drafted request opens once its page is in (Open on its toast).
    create_waiting: Option<String>,
    /// Branches with an agent's drafted request whose card has not opened yet: it opens when the
    /// branch's page is in, however it is opened (#159).
    drafts_unseen: HashSet<String>,
    /// Rows an agent put something on for the reviewer, with what, until opened: an orange dot
    /// (#160).
    agent_calls: std::collections::HashMap<artoo_core::route::Route, String>,
    /// The requests an agent's pending comments opened as rows: closed by the reviewer, the next comments leave
    /// them closed (#254).
    agent_opened: std::collections::HashSet<artoo_core::route::Route>,
    tabs: shell::TabModel,
    /// The window's tabs as the Inbox's All projects reads them (`tabs`, which `join` sets).
    model_cell: Rc<std::cell::RefCell<shell::TabModel>>,
    settings: Settings,
    settings_open: bool,
    /// A row of the menu's foot shown from the welcome (Plugins): its page beside the welcome's menu, no repository
    /// open (the owner, 2026-12-22). Gone as a repository opens or Artoo at the menu's head is clicked.
    welcome_foot: Option<spaces::Space>,
    /// What macOS says of Artoo's notifications (#196): `Some(false)` refused, `None` not known.
    notices_allowed: Option<bool>,
    watch: watch::Watch,
    /// The review comment being written, and the Review island.
    compose: Option<composer::Compose>,
    /// The one just let go, drawn a moment longer as its place closes (`compose_shown`).
    compose_left: Option<(composer::Compose, std::time::Instant)>,
    /// The chat it goes to, held while it is written (`aim`).
    compose_held: Option<aim::Held>,
    /// Who is reviewing (git's `user.name`): the composer's avatar.
    me: String,
    /// A comment to scroll to once its file is laid out.
    jump: Option<u64>,
    /// The comment lit on its line for a moment after a jump to it (#220), and the end of that moment.
    lit: Option<u64>,
    lit_end: Option<gpui::Task<()>>,
    /// "Copied ✓" on the Copy button until something changes.
    copied: bool,
    /// The caret, selection and undo of the field that has the keyboard (`input`).
    field_edit: crate::textedit::TextEdit,
    /// How far the one-line field with the keyboard is scrolled sideways.
    field_scroll: Rc<Shared<f32>>,
    /// The last layout of the composer's text and the x ↑ ↓ keep.
    field_lines: input::Lines,
    field_goal: Option<gpui::Pixels>,
    /// Where the window is: each space's page, back and forward, the open items (#71).
    nav: nav::Nav,
    /// Where the View button was painted, so its menu hangs from it.
    /// The branch filter, and which filter (if any) takes the keyboard.
    bfilter: String,
    field: Option<Field>,
    /// A context menu open at the pointer, and the repository's address on the web.
    ctx_menu: gpui::Entity<artoo_ui_kit::menu::Menu<Act>>,
    /// What the menu open lists, while it is one that stays (`open_live`).
    menu_live: Option<menu::Live>,
    /// The link whose menu `ctx_menu` shows (`linked`): what ↵, ⌥↵ and ⇧⌘C act on while it is open.
    menu_link: Option<(String, gpui::Point<gpui::Pixels>)>,
    web: Option<crate::git::WebRemote>,
    /// The host `web` is on, set with it.
    host: Option<Arc<dyn Host>>,
    /// Each list's width as last drawn: its rows keep what it has room for (#79).
    widths: room::Widths,
    /// What folds, its open height (#110, `folding`).
    heights: room::Heights,
    /// What each fold was last drawn as (`Workspace::folding`).
    folds: motion::Folds,
    /// The card naming a project or a chat (`labeling.rs`), and the name being typed.
    label_edit: Option<labeling::LabelEdit>,
    /// A rewritten branch about to go over its remote's: asked first.
    pushing_over: Option<artoo_branches_api::Unpushed>,
    label_name: String,
    /// The names given to open pages under a space (`storage::NAMES`), and the page being renamed in its row, its
    /// name typed in `label_name` (`Field::Rename`).
    page_names: std::collections::BTreeMap<String, String>,
    renaming: Option<artoo_core::route::Route>,
    /// The request whose title is being edited, its words in `label_name` (`Field::Title`).
    title_editing: Option<u64>,
    /// The request whose edit is on its way to the host.
    saving_edit: Option<u64>,
    /// A request's reviewers, labels or milestone being picked (`request_facts`).
    fact_pick: Option<request_facts::FactPick>,
    /// The repository's stashes, as last read (`rework`).
    stashes: Vec<artoo_core::git::rework::Stash>,
    /// How many commits the branch checked out and its remote's each have that the other has not, as last fetched.
    apart: Option<(usize, usize)>,
    /// Pull is under way: a second press waits for it.
    pulling: bool,
    /// An agent's proposal shown as it would read, not with its words marked.
    proposal_plain: bool,
    /// The proposals read (`editing`), by project and request.
    proposals: std::cell::RefCell<
        std::collections::HashMap<(PathBuf, u64), Option<artoo_core::request_edits::Proposal>>,
    >,
    /// The group of open pages being renamed in its head (#246), its name typed in `label_name` too.
    renaming_group: Option<u64>,
    /// The group renamed is one of Pinned's (Design round 49), not of this project's tree.
    pin_group_rename: bool,
    /// The Pinned row just pinned from here, and when: lit a moment (`pin_lit`).
    pin_lit: Option<(artoo_core::route::Route, std::time::Instant)>,
    /// What features draw in this tab (#165): title-bar items, cards over it, Settings rows.
    parts: Vec<artoo_shell_api::Parts>,
    /// The tab's frame, as its parts see it, held for them — ⌘K's window holds it weakly (its handle is in the
    /// frame's services), so it lives as long as the tab — and handed to the welcome's cards.
    frame: Rc<dyn artoo_shell_api::Frame>,
    /// The chosen editor's name for Branches' working-tree page, set as the tab is drawn.
    editor_name: artoo_branches_api::EditorName,
    /// The trees' folders turned lately: the rows of one just opened fade in (`tree_row`).
    tree_turns: motion::Turns,
    /// What a narrow window folded, for the session (#80).
    narrowed: narrow::Narrowed,
    /// The folded menu opened over the page under the pointer (Design round 67, B2).
    peek: narrow::Peek,
    /// A merge request's bars per state as they are set (Design round 67, D1, D3), and while the sheet is open, the
    /// request it was opened on and the state whose bar it edits.
    bars: bar_custom::Bars,
    customizing: Option<(u64, bar_custom::BarState)>,
    /// The page bar's widths as last drawn: which of its actions fold into `⋯` (#186).
    bar_room: Rc<artoo_shell_api::bar::BarRoom>,
    /// Where the page's panel began, from the window's left edge, as last drawn: the path in the window's header
    /// starts over it (Design round 66, A1).
    page_left: Rc<std::cell::Cell<f32>>,
    /// Where it begins less the menu's width, as it last stood still: what the window's path starts at while the menu
    /// folds.
    page_lead: std::cell::Cell<f32>,
    /// The page's header given to a list as its pane's head this frame (`head_in_list`); left untaken, the next
    /// frame draws it over the page until a list draws again (`list_head_untaken`).
    list_head: std::cell::RefCell<Option<gpui::AnyElement>>,
    list_head_untaken: std::cell::Cell<bool>,
    /// Where the buttons whose menus open under them were drawn.
    placed: menu::Placed,
    /// Which input has the keyboard (#168).
    keyboard: typing::Keyboard,
    /// A file of Code being read and the line to show once it is in (a note from the Agents
    /// window whose file is not in the diff open).
    file_jump: Option<(String, u32)>,
    /// Whether this is the tab on screen: one behind another polls its repository seldom.
    on_screen: Rc<Shared<bool>>,
    /// The face `char_width` was measured in.
    char_face: SharedString,
    // Replacing a task drops, and so cancels, the one it replaces.
    repo_task: Option<Task<()>>,
}

impl Workspace {
    /// `open_recent`: with no `path`, open the most recent repository.
    fn new(
        path: Option<PathBuf>,
        open_recent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let recent = storage::recent_opened();
        let mut settings = Settings::load();
        // The keyboard card greets the very first launch, once (never a check's snapshot).
        let greet = !settings.keys_seen
            && std::env::var_os("ARTOO_SNAPSHOT").is_none()
            && !shortcuts::SHOWN.swap(true, std::sync::atomic::Ordering::Relaxed);
        if greet {
            settings.keys_seen = true;
            settings.save();
        }
        // A snapshot of Welcome with its Recent list reopens nothing (the gallery's `welcome` with recent folders).
        #[cfg(feature = "snapshot")]
        let open_recent = open_recent && std::env::var_os("ARTOO_SNAPSHOT_WELCOME").is_none();
        let start = path.or_else(|| {
            open_recent
                .then(|| recent.first().map(|(p, _)| p.clone()))
                .flatten()
        });
        let services = Rc::new(artoo_shell_api::Services::default());
        let side_shown = Rc::new(std::cell::Cell::new(false));
        let frame: Rc<dyn artoo_shell_api::Frame> = Rc::new(parts::TabFrame(
            cx.weak_entity(),
            services.clone(),
            side_shown.clone(),
        ));
        let mut this = Self {
            focus,
            layout: Layout::load(),
            drag: None,
            root: None,
            recent,
            error: None,
            toasts: toast::toasts(cx),
            draft_at: None,
            zen: None,
            zen_one: false,
            side_room: Default::default(),
            page_came: Default::default(),
            swipe: Default::default(),
            tool_swipe: Default::default(),
            recording: None,
            recorded: None,
            note_sel: None,
            note_unit: None,
            overview_reply: None,
            settings_section: settings::REVIEW,
            keys_filter: String::new(),
            keys_sel: None,
            settings_query: String::new(),
            settings_lit: None,
            settings_focus: None,
            keys_exact: false,
            pending_link: None,
            visiting: None,
            host_tab: None,
            visit_pending: None,
            lent: Default::default(),
            spot: None,
            window: window.window_handle(),
            open_ask: None,
            agents: artoo_agents_api::tab::tab(cx),
            agent_fresh: HashSet::new(),
            confirm_note: None,
            inbox: false,
            hover_note: None,
            hover_agent: None,
            page_more: PageMore::default(),
            tour_due: None,
            copied_before: None,
            answer_in: Default::default(),
            switched_from: None,
            wanted: None,
            title: String::new(),
            services: services.clone(),
            plain: false,
            pending_file: None,
            commit_file: None,
            settings_writes: SETTINGS_WRITES.load(std::sync::atomic::Ordering::Relaxed),
            project: None,
            zone: zones::Zone::default(),
            fetch: fetch::Fetch::default(),
            shell: None,
            places: Default::default(),
            shortcuts: greet,
            zoom_applied: false,
            bookmarks: bookmarks::Store::load(),
            recents: Vec::new(),
            mention_hover: None,
            whole: None,
            open_with: open_in::load(artoo_shell_api::editors(cx)),
            open_cache: Default::default(),
            discussions_showing: Default::default(),
            side_shown,
            side_search: Default::default(),
            undo_waiting: None,
            motion: Default::default(),
            moved_lit: None,
            decorated: Default::default(),
            last_tool: None,
            win_width: 1480.,
            pages_width: Rc::default(),
            pages_aim: None,
            opened: Default::default(),
            opened_as_text: HashSet::new(),
            toggled_mr: HashSet::new(),
            toggled_agent: HashSet::new(),
            thread_at: None,
            taps: Default::default(),
            shot_tour: None,
            since_on_open: None,
            since_keep: None,
            code_listing: None,
            still_wanted: None,
            agent_requests: Vec::new(),
            create_waiting: None,
            drafts_unseen: HashSet::new(),
            agent_calls: Default::default(),
            agent_opened: Default::default(),
            tabs: Default::default(),
            model_cell: Default::default(),
            settings,
            settings_open: false,
            welcome_foot: None,
            notices_allowed: None,
            watch: watch::Watch::default(),
            compose: None,
            compose_left: None,
            compose_held: None,
            me: "You".to_owned(),
            jump: None,
            lit: None,
            lit_end: None,
            copied: false,
            field_edit: Default::default(),
            field_scroll: Rc::default(),
            field_lines: Rc::default(),
            field_goal: None,
            nav: nav::Nav::default(),
            bfilter: String::new(),
            field: None,
            ctx_menu: menu::menu(cx),
            menu_live: None,
            menu_link: None,
            web: None,
            host: None,
            widths: Default::default(),
            heights: Default::default(),
            folds: Default::default(),
            label_edit: None,
            pushing_over: None,
            label_name: String::new(),
            page_names: storage::load_names(),
            renaming: None,
            renaming_group: None,
            pin_group_rename: false,
            pin_lit: None,
            title_editing: None,
            saving_edit: None,
            fact_pick: None,
            stashes: Vec::new(),
            apart: None,
            pulling: false,
            proposal_plain: false,
            proposals: Default::default(),
            parts: Vec::new(),
            frame: frame.clone(),
            editor_name: Default::default(),
            tree_turns: Default::default(),
            narrowed: Default::default(),
            peek: Default::default(),
            bars: bar_custom::Bars::load(),
            customizing: None,
            bar_room: Default::default(),
            page_left: Default::default(),
            page_lead: Default::default(),
            list_head: Default::default(),
            list_head_untaken: Default::default(),
            placed: Default::default(),
            keyboard: Default::default(),
            file_jump: None,
            on_screen: Rc::new(Shared::new(true)),
            char_face: theme::code_font(),
            repo_task: None,
        };
        // Its answers to what the branches' views ask: the branches' parts make their history in a tab that has
        // them.
        services.set(artoo_branches_api::TabActs(this.history_acts(cx)));
        services.set(this.editor_name.clone());
        // Its answers to what the requests' views ask: the requests' parts make their state in a tab that has them.
        services.set(requests::overview_composers(cx.weak_entity()));
        services.set(artoo_requests_api::TabActs(requests::acts_of(
            cx.weak_entity(),
        )));
        // Its agents, which their parts draw — the Agents window, the card, the notes' summary,
        // Settings → Agents — the tab their host.
        services.set(this.agents.clone());
        // The other projects' rows of the window, for the Inbox's All projects: each tab lists its own.
        {
            let (window_id, own) = (
                window.window_handle().window_id().as_u64(),
                cx.entity_id().as_u64(),
            );
            let model = this.model_cell.clone();
            services.set(artoo_shell_api::notices::Elsewhere(Rc::new(move |cx| {
                let model = model.borrow().clone();
                artoo_shell_api::notices::elsewhere(cx, window_id, own, |id| {
                    (model.borrow().iter().find(|t| t.id == id)).map(|t| t.title.clone())
                })
            })));
            artoo_shell_api::notices::join(
                cx,
                artoo_shell_api::notices::Peer {
                    window: window_id,
                    id: own,
                    services: Rc::downgrade(&services),
                },
            );
        }
        services.set::<Rc<dyn artoo_agents_api::view::AgentsHost>>(Rc::new(agent::AgentsHost(
            cx.weak_entity(),
        )));
        // The Inbox's and Merge requests' own page's host.
        services.set::<Rc<dyn artoo_requests_api::InboxHost>>(Rc::new(inbox::InboxHost(
            cx.weak_entity(),
        )));
        services.set::<Rc<dyn artoo_requests_api::RootHost>>(Rc::new(roots::RootHost(
            cx.weak_entity(),
        )));
        services.set::<Rc<dyn artoo_requests_api::DiscussionsHost>>(Rc::new(
            requests::DiscussionsHost(cx.weak_entity(), this.discussions_showing.clone()),
        ));
        services.set::<Rc<dyn artoo_requests_api::RunsHost>>(Rc::new(requests::RunsHost(
            cx.weak_entity(),
        )));
        services.set::<Rc<dyn artoo_code_api::Host>>(Rc::new(code::CodeHost(
            cx.weak_entity(),
            this.side_search.clone(),
        )));
        // The review's host, which its item page draws the column with.
        services.set::<Rc<dyn artoo_review_api::Host>>(Rc::new(TabHost(cx.weak_entity())));
        this.parts = artoo_shell_api::make_parts(frame, window, cx);
        // The lists the tab shows alone in ⌘K's window, offered as the features offer theirs.
        this.parts.push(artoo_shell_api::Parts {
            searches: palette_lists::searches(cx.weak_entity()),
            lists: palette_lists::lists(cx.weak_entity()),
            setup: setup::parts(cx.weak_entity()),
            ..Default::default()
        });
        this.offer_searches(cx);
        this.offer_setup(cx);
        // A way in connected the host (hosts' connect panel): the requests read again, a toast saying with what.
        if let Some(connecting) = this.connecting() {
            let tab = cx.weak_entity();
            connecting.on_connected(
                Rc::new(move |said, cx| {
                    let tab = tab.clone();
                    cx.defer(move |cx| {
                        tab.update(cx, |this, cx| this.connected(said, cx)).ok();
                    });
                }),
                cx,
            );
        }
        if let Some(path) = start {
            this.open_repo(path, None, cx);
        }
        Self::start_watching(this.on_screen.clone(), cx);
        // The review its parts made, its copy of the settings the tab's; what it says heard, any change drawn.
        this.rv().set_settings(this.settings.clone(), cx);
        let tab = cx.weak_entity();
        this.rv().on_change(
            Rc::new(move |cx| {
                tab.update(cx, |_, cx| cx.notify()).ok();
            }),
            cx,
        );
        let tab = cx.weak_entity();
        this.rv().on_event(
            Rc::new(move |event, cx| {
                tab.update(cx, |this, cx| this.review_event(event, cx)).ok();
            }),
            cx,
        );
        // What the branches' reads come to; any change of theirs drawn.
        if let Some(branches) = this.branches() {
            let tab = cx.weak_entity();
            branches.on_change(
                Rc::new(move |cx| {
                    tab.update(cx, |_, cx| cx.notify()).ok();
                }),
                cx,
            );
            let tab = cx.weak_entity();
            branches.on_event(
                Rc::new(move |event, cx| {
                    tab.update(cx, |this, cx| this.history_event(event, cx))
                        .ok();
                }),
                cx,
            );
        }
        // What the requests' reads come to; any change of theirs drawn.
        if let Some(requests) = this.requests_api() {
            let tab = cx.weak_entity();
            requests.on_change(
                Rc::new(move |cx| {
                    tab.update(cx, |_, cx| cx.notify()).ok();
                }),
                cx,
            );
            let tab = cx.weak_entity();
            requests.on_event(
                Rc::new(move |event, cx| {
                    tab.update(cx, |this, cx| this.requests_event(event, cx))
                        .ok();
                }),
                cx,
            );
        }
        // A comment the agents changed themselves (a pick, a send, an archive): its line drawn again.
        let tab = cx.weak_entity();
        this.agents.on_comments(
            Rc::new(move |cx| {
                tab.update(cx, |this, cx| {
                    this.refresh_rows(cx);
                    cx.notify();
                })
                .ok();
            }),
            cx,
        );
        cx.observe_self(|this, cx| this.watch_inbox(cx)).detach();
        // A menu opened from the peek holds it open; once it closes the peek goes too, unless the pointer is on it.
        let menu = this.ctx_menu.clone();
        cx.observe_in(&menu, window, |this, menu, window, cx| {
            if this.peek.held() && !menu.read(cx).is_open() {
                this.peek_menu_closed(window, cx);
            }
        })
        .detach();
        cx.observe_global::<pinned::Pinned>(|this, cx| this.pinned_changed(cx))
            .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            // The window left (⌘⇥): the keys shown and a tap of ⌥ under way go with it (#193).
            this.taps = Default::default();
            artoo_ui_kit::marked::held(false, window);
            if artoo_ui_kit::keys::set_held(None) {
                window.refresh();
            }
            if window.is_window_active() {
                this.window_activated(cx);
                this.offer_paste(cx);
                Self::read_keyboard_navigation(window, cx);
                // Back from System Settings: what macOS now says of Artoo's notifications, so its warning goes once
                // they are allowed there (the owner, 2026-12-22).
                if this.settings.system_notifications {
                    this.read_notices_allowed(cx);
                }
            } else {
                this.window_deactivated();
                this.paste_before(cx);
            }
        })
        .detach();
        Self::read_keyboard_navigation(window, cx);
        // The whole text open at a row hears every key first (#184).
        let tab = cx.weak_entity();
        // So does Settings, walked by keys (#203): what a row does with one is done outside the tab, which it acts on.
        cx.intercept_keystrokes(move |event, window, cx| {
            let press = tab
                .update(cx, |this, cx| {
                    if !held::is_modifier(&event.keystroke) {
                        this.key_ends_taps(window);
                    }
                    if this.menu_key(&event.keystroke, window, cx) {
                        cx.stop_propagation();
                        return None;
                    }
                    this.whole_key(&event.keystroke, cx);
                    this.settings_key(&event.keystroke, window, cx)
                })
                .ok()
                .flatten();
            if let Some((act, key)) = press
                && act(key, window, cx)
            {
                cx.stop_propagation();
            }
        })
        .detach();
        this
    }

    // ---- loading -------------------------------------------------------------------------

    /// Opens `path`; `keep` re-selects a branch (by refname) and a commit after a refresh.
    fn open_repo(
        &mut self,
        path: PathBuf,
        keep: Option<(String, Option<git2::Oid>)>,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        // Artoo's own folder, from About's settings.txt (The Design's 110): a plain folder as it is, never the
        // repository a folder above it may be in.
        let own = artoo_core::platform::data_dir().is_some_and(|dir| dir == path);
        self.repo_task = Some(cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    if own {
                        return anyhow::Ok(Err(path));
                    }
                    let repo = match Repo::open(&path) {
                        Ok(repo) => repo,
                        // A folder that is not a git repository opens too: Code is what it has
                        // (#75).
                        Err(_) if path.is_dir() => {
                            return anyhow::Ok(Err(path.canonicalize().unwrap_or(path)));
                        }
                        Err(err) => return Err(err),
                    };
                    let git_dir = repo.git_dir();
                    let fingerprint = crate::git::fingerprint(&git_dir);
                    let web = repo.web_remote();
                    let decor = repo.decorations();
                    let me = repo.user_name();
                    anyhow::Ok(Ok((
                        repo.root(),
                        repo.branches()?,
                        git_dir,
                        fingerprint,
                        web,
                        (decor, me, repo.main_root()),
                    )))
                })
                .await;
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(Err(folder)) => this.open_plain(folder, cx),
                    Ok(Ok((root, branches, git_dir, fingerprint, web, (decor, me, project)))) => {
                        this.plain = false;
                        this.project = Some(project.clone());
                        this.host = web.as_ref().map(|w| host_of(w, cx));
                        this.web = web;
                        artoo_ui_kit::people::set_me(me.clone());
                        this.me = me.unwrap_or_else(|| "You".to_owned());
                        this.recent = storage::remember(&root);
                        if this.root.as_ref() != Some(&root) {
                            this.agents.load_comments(project.clone(), cx);
                            this.compose = None;
                        }
                        this.watch.watch(git_dir, fingerprint);
                        this.start_working_poll(cx);
                        // The requests' repository is the one being opened: the tab's root is still the last one's.
                        if let Some(requests) = this.requests_api() {
                            requests.set_repository(Some(root.clone()), this.web.clone(), cx);
                        }
                        this.load_requests(cx);
                        // The documents this repository reads as Source (#11).
                        this.rv().load_pages(&crate::comment::key(&root), cx);
                        // Its requests list's folds and the requests opened (#81).
                        let key = crate::comment::key(&root);
                        if let Some(requests) = this.requests_api() {
                            requests.load_rows(&key, cx);
                        }
                        // Code's project, its pinned tabs (#20).
                        if let Some(code) = this.code() {
                            let fresh = this.root.as_ref() != Some(&root);
                            let key = crate::comment::key(&root);
                            code.set_project(root.clone(), false, fresh, &key, cx);
                        }
                        this.rv().set_root(root.clone(), cx);
                        let fresh = this.root.as_ref() != Some(&root);
                        if let Some(branches_api) = this.branches() {
                            branches_api.opened(root.clone(), branches, Some(decor), fresh, cx);
                        }
                        this.root = Some(root);
                        // Once the root is this repository's: it reads whether fetch is off for it (#141).
                        this.start_fetching(cx);
                        let refresh = keep.is_some();
                        let (refname, commit) = keep.unzip();
                        let ix = this
                            .branches()
                            .and_then(|b| b.first_branch(refname.as_deref(), cx));
                        this.clear_branch(cx);
                        if !refresh {
                            // Opened: the space and pages it was left on (#71).
                            this.restore_nav(ix, cx);
                        } else if let Some(page) = this.page_of(spaces::REQUESTS).cloned()
                            && this.nav.space == spaces::REQUESTS
                        {
                            // A request's page loads again as the request it is.
                            this.show(spaces::REQUESTS, Some(page), cx);
                        } else if let Some(page) = this.page_of(spaces::BRANCHES).cloned()
                            && this.nav.space == spaces::BRANCHES
                            && [
                                <artoo_branches_api::CompareRoute as artoo_core::route::Place>::KIND,
                                <artoo_branches_api::WorkingTreeRoute as artoo_core::route::Place>::KIND,
                            ]
                            .contains(&page.kind.as_str())
                        {
                            // A comparison or the working tree loads again as what it is, not as the branch the panel
                            // had (artoo-reports #26, #21: a commit of another branch under their header). A
                            // comparison reads its two sides again by their names, so ⌘R shows where they are now —
                            // the same page would show nothing new (the owner, 2026-12-23).
                            match nav::Page::from_route(&page) {
                                Some(nav::Page::Compare(base, head, since)) => {
                                    let (base, head) = this.sides_now(base, head);
                                    this.run_compare(base, head, since, None, cx);
                                }
                                _ => this.show(spaces::BRANCHES, Some(page), cx),
                            }
                        } else if let Some(ix) = ix {
                            this.select_branch(ix, commit.flatten(), cx);
                        }
                        this.follow_pending_link(cx);
                    }
                    Err(err) => this.error = Some(format!("{err:#}").into()),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// A folder that is not a git repository: its files in Code, the other spaces greyed with
    /// what they need (#75).
    fn open_plain(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        self.plain = true;
        self.web = None;
        self.host = None;
        // Artoo's own folder, opened from About, is no project of the Recent list.
        if artoo_core::platform::data_dir().as_ref() != Some(&root) {
            self.recent = storage::remember(&root);
        }
        self.project = Some(root.clone());
        let fresh = self.root.as_ref() != Some(&root);
        if fresh {
            self.agents.load_comments(root.clone(), cx);
            self.compose = None;
        }
        // Nothing of git's to watch or fetch; the poll only brings the agents' answers.
        self.fetch = Default::default();
        self.start_working_poll(cx);
        if let Some(requests) = self.requests_api() {
            requests.set_repository(Some(root.clone()), None, cx);
        }
        self.load_requests(cx);
        self.rv().load_pages(&crate::comment::key(&root), cx);
        let key = crate::comment::key(&root);
        if let Some(requests) = self.requests_api() {
            requests.load_rows(&key, cx);
        }
        if let Some(code) = self.code() {
            let fresh = self.root.as_ref() != Some(&root);
            code.set_project(root.clone(), true, fresh, &crate::comment::key(&root), cx);
        }
        self.rv().set_root(root.clone(), cx);
        if let Some(branches) = self.branches() {
            branches.opened(root.clone(), Vec::new(), None, fresh, cx);
        }
        self.root = Some(root);
        self.welcome_foot = None;
        self.clear_branch(cx);
        self.nav = nav::Nav::default();
        if let Some(branches) = self.branches() {
            branches.stop_waiting(cx);
        }
        let file = (self.pending_file.take())
            .map(|path| artoo_core::route::Place::route(&artoo_code_api::FileRoute { path }));
        self.show(spaces::CODE, file, cx);
    }

    fn clear_branch(&mut self, cx: &mut App) {
        self.forget_news(cx);
        if let Some(branches) = self.branches() {
            branches.forget(cx);
        }
    }

    fn clear_diff(&mut self, cx: &mut App) {
        if let Some(branches) = self.branches() {
            branches.clear_diff(cx);
        }
    }

    /// Branch `ix` opened at commit `keep` (`History::open_branch`).
    fn select_branch(&mut self, ix: usize, keep: Option<git2::Oid>, cx: &mut Context<Self>) {
        let read = self.branches().is_some_and(|b| b.open_branch(ix, keep, cx));
        self.branch_opened(ix, read, cx);
    }

    /// Branch `ix` opened, `read` anew: the watch starts over on it, and the request on it, if any,
    /// is the one open.
    pub(super) fn branch_opened(&mut self, ix: usize, read: bool, cx: &mut Context<Self>) {
        if read {
            self.forget_news(cx);
        }
        self.sync_request(ix, cx);
        cx.notify();
    }

    /// What the history said: a branch read is shown, more of its history searched, a failed read said.
    fn history_event(&mut self, event: &BranchesEvent, cx: &mut Context<Self>) {
        match event {
            BranchesEvent::Read => {
                self.read_own(cx, |_, _| {});
                self.branch_read(cx)
            }
            BranchesEvent::Older => {
                self.refilter(cx);
                self.index_paths(cx);
            }
            BranchesEvent::Failed(err) => self.error = Some(err.clone().into()),
            BranchesEvent::Picked(ix) => self.pick(Selection::Commit(*ix), cx),
            BranchesEvent::Working => {
                self.read_own(cx, |_, _| {});
                self.working_changed(cx)
            }
            // The beat redraws only what changed on it.
            BranchesEvent::Beat => return self.beat(cx),
            BranchesEvent::Reloaded(reloaded) => {
                self.read_own(cx, |_, _| {});
                self.apply_reload(reloaded.clone(), cx)
            }
        }
        cx.notify();
    }

    /// The branch open was read: its page — the branch against the main line, or the commit asked for —, or a
    /// request on it waiting for its commits (`History::show_read`). The page follows what it shows, its commits
    /// are kept among the places opened lately, and a link or a draft waiting for it goes on.
    fn branch_read(&mut self, cx: &mut Context<Self>) {
        let Some(settled) = self.branches().and_then(|b| b.show_read(cx)) else {
            return;
        };
        if settled.follow {
            self.record(cx);
        }
        self.follow_pending_link(cx);
        self.open_waiting_draft(cx);
        cx.notify();
    }

    fn select_commit(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.load_commit(ix, None, cx);
    }

    /// Shows commit `ix` (`History::show_commit`); `keep` re-selects a file by path. The page follows it.
    fn load_commit(&mut self, ix: usize, keep: Option<String>, cx: &mut Context<Self>) {
        if self.root.is_none() {
            return;
        }
        let Some(commit) = self.branches().and_then(|b| b.show_commit(ix, keep, cx)) else {
            return;
        };
        self.record(cx);
        self.remember_commit(&commit);
        cx.notify();
    }

    /// A run of the list's commits, `newest` to `oldest` (indexes, newest first), as one diff.
    pub(super) fn select_commits(&mut self, newest: usize, oldest: usize, cx: &mut Context<Self>) {
        self.load_commits(newest, oldest, None, cx);
    }

    /// Shows the run as one diff (`History::show_commits`); its marks are kept for that range. The page follows it.
    fn load_commits(
        &mut self,
        newest: usize,
        oldest: usize,
        keep: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if newest == oldest {
            return self.load_commit(newest, keep, cx);
        }
        if self.root.is_none() {
            return;
        }
        if !self
            .branches()
            .is_some_and(|b| b.show_commits(newest, oldest, keep, cx))
        {
            return;
        }
        self.record(cx);
        cx.notify();
    }

    fn select_versions(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.load_versions(from, to, None, cx);
    }

    /// Shows versions `from` and `to` compared (`History::show_versions`). The page follows it.
    fn load_versions(
        &mut self,
        from: usize,
        to: usize,
        keep: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.root.is_none() {
            return;
        }
        if !self
            .branches()
            .is_some_and(|b| b.show_versions(from, to, keep, cx))
        {
            return;
        }
        self.record(cx);
        cx.notify();
    }

    /// The interdiff of one modified commit of the comparison shown (`History::show_interdiff`): a
    /// picture's; a click on a pair is the branches' (`artoo_branches::pairs`).
    #[cfg(feature = "snapshot")]
    fn select_interdiff(&mut self, pair: usize, cx: &mut Context<Self>) {
        if self.root.is_none() {
            return;
        }
        if self.branches().is_some_and(|b| b.show_interdiff(pair, cx)) {
            cx.notify();
        }
    }

    /// What the review said: the tab follows a diff that came (the agents' lines on it, the pages' counts, its
    /// first file, the spot asked for), lays out what was built with what is pinned on it, and draws again.
    fn review_event(&mut self, event: &ReviewEvent, cx: &mut Context<Self>) {
        match event {
            ReviewEvent::Loaded(file) => {
                self.map_agent_comments(cx);
                self.count_files(cx);
                if let Some(ix) = *file {
                    self.select_file(ix, cx);
                }
                self.pick_commit_file(cx);
                self.resolve_spot(false, cx);
                // What changed since the version you read says so on its files (#187); the version is kept for the
                // switch.
                let since = self.since_read(cx);
                self.rv().set_since(since, cx);
                self.keep_since_read(cx);
                self.go_to_still(cx);
                self.land_wanted(cx);
            }
            ReviewEvent::Failed(err) => self.error = Some(err.clone().into()),
            ReviewEvent::FileBuilt => {
                self.relayout(cx);
                self.refresh_annotations(cx);
                self.apply_jump(cx);
                self.rv().restore_file_scroll(cx);
            }
            ReviewEvent::StackBuilt(ix) => self.stack_built(*ix, cx),
            ReviewEvent::Refold => {
                self.relayout_all(cx);
                self.rv().reveal_found(cx);
            }
            ReviewEvent::FileRead => self.file_read(cx),
            ReviewEvent::Changed => {}
            ReviewEvent::Found { file, row } => self.go_found(Some((*file, *row)), cx),
            ReviewEvent::GoLine(done) => self.goline_done(*done, cx),
            ReviewEvent::Go { path, line, keep } => {
                self.open_in_code(path.clone(), *line, !*keep, cx)
            }
            ReviewEvent::Caret(sel) => self.note_sel = Some(sel.clone()),
            ReviewEvent::SearchWord(word) => self.search_word(word.clone(), cx),
            ReviewEvent::InFiles(found) => self.found_in_files(found.clone(), cx),
            ReviewEvent::Page(event) => self.page_event(event.clone(), cx),
        }
        cx.notify();
    }

    fn select_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(file) = (self.shown_diff(cx).as_ref())
            .and_then(|d| d.files.get(ix))
            .cloned()
        else {
            return;
        };
        // One file opened: the ones picked with it let go, as a plain click or step does in any list.
        if !self.rv().file_picks(cx).is_empty() {
            self.rv().set_file_picks(Default::default(), cx);
        }
        if self.wants_stack(cx) {
            return self.stack_select(ix, cx);
        }
        self.rv().show_file(ix, file, cx);
        cx.notify();
    }

    /// Lays the selected file out again (`Review::relayout`) with what is pinned on its lines now.
    fn relayout(&mut self, cx: &mut App) {
        let pins = self.open_pins(cx);
        self.rv().relayout(&pins, cx);
    }

    /// Every file laid out again (`Review::relayout_all`) with what is pinned on their lines now.
    fn relayout_all(&mut self, cx: &mut App) {
        let pins = self.all_pins(cx);
        self.rv().relayout_all(&pins, cx);
    }

    /// Shows the hidden lines of an unchanged run in place (`Review::expand_gap`).
    fn expand_gap(&mut self, segment: usize, cx: &mut Context<Self>) {
        let pins = self.open_pins(cx);
        if self.rv().expand_gap(segment, &pins, cx) {
            cx.notify();
        }
    }

    fn set_option(&mut self, opt: Opt, value: bool, cx: &mut Context<Self>) {
        if self.rv().option(opt, cx) != value {
            self.set_option_unsaved(opt, value, cx);
            self.view_options(cx).save();
        }
    }

    fn set_option_unsaved(&mut self, opt: Opt, value: bool, cx: &mut Context<Self>) {
        if !self.rv().set_option(opt, value, cx) {
            return;
        }
        commands::set_menus(&self.view_options(cx), cx);
        match opt {
            Opt::Unified | Opt::FullContext => self.relayout_all(cx),
            Opt::FoldReviewed => self.refold(cx),
            Opt::OneFile => self.show_files_anew(cx),
            // Same rows, new heights.
            Opt::Wrap => self.diff_list(cx).remeasure(),
            Opt::Whitespace => self.reload_diff(cx),
            // The review lays out what moves, then what stays (`ReviewEvent::Refold`).
            Opt::Comments => {}
            // The list alone.
            Opt::OnlyUnviewed => {}
        }
        cx.notify();
    }

    /// Changes what a diff marks inside changed lines. Not remembered: Settings holds the default.
    fn set_mode(&mut self, mode: DiffMode, cx: &mut Context<Self>) {
        if !self.rv().set_mode(mode, cx) {
            return;
        }
        commands::set_menus(&self.view_options(cx), cx);
        if self.rv().stacked(cx) {
            self.reopen_stack(cx);
        } else {
            self.select_file(self.diff_file(cx), cx);
        }
        cx.notify();
    }

    /// The View menu: the diff mode, then the options that are on or off.
    /// The View ▾ menu (#48 A): one flat list of what the toolbar does not show, in groups.
    fn view_menu(&self, cx: &App) -> Vec<(Option<&'static str>, Vec<Entry>)> {
        let o = self.view_options(cx);
        let tool = self.tool();
        let mut lead = self.view_menu_lead(cx);
        lead.extend([
            (
                Some("Changes"),
                DiffMode::ALL
                    .iter()
                    .map(|&mode| {
                        Entry::new(
                            mode.label(),
                            Act::new(move |this, _, cx| this.set_mode(mode, cx)),
                        )
                        .checked(o.mode == mode)
                    })
                    .collect(),
            ),
            (
                Some("Comments"),
                [("Shown", false), ("Folded", true)]
                    .into_iter()
                    .map(|(name, on)| {
                        Entry::new(
                            name,
                            Act::new(move |this, _, cx| this.set_option(Opt::Comments, on, cx)),
                        )
                        // The key goes to the other one.
                        .key(if o.fold_comments == on { "" } else { "⌥C" })
                        .checked(o.fold_comments == on)
                    })
                    .collect(),
            ),
            (
                Some("Show"),
                vec![
                    Entry::new(
                        "Every line of the file",
                        Act::new(|this, _, cx| this.toggle(Opt::FullContext, cx)),
                    )
                    .key("⌥E")
                    .checked(o.full_context),
                    Entry::new(
                        "Hide whitespace changes",
                        Act::new(|this, _, cx| this.toggle(Opt::Whitespace, cx)),
                    )
                    .key("⌥W")
                    .checked(o.ignore_whitespace),
                    Entry::new(
                        "Wrap long lines",
                        Act::new(|this, _, cx| this.toggle(Opt::Wrap, cx)),
                    )
                    .key("⌥Z")
                    .checked(o.wrap),
                    Entry::new(
                        "Annotate (blame)",
                        Act::new(|this, _, cx| this.toggle_annotate(cx)),
                    )
                    .key("⌥⌘B")
                    .checked(self.rv().annotating(cx)),
                ],
            ),
            (
                Some("Files"),
                vec![
                    Entry::new(
                        "Files as a list",
                        Act::new(|this, _, cx| {
                            let list = this.view_options(cx).list_files;
                            this.set_file_view(!list, cx)
                        }),
                    )
                    .checked(o.list_files),
                    Entry::new(
                        "One file at a time",
                        Act::new(|this, _, cx| this.toggle(Opt::OneFile, cx)),
                    )
                    .key("⌥A")
                    .checked(o.one_file),
                    Entry::new(
                        "Fold viewed files",
                        Act::new(|this, _, cx| this.toggle(Opt::FoldReviewed, cx)),
                    )
                    .checked(o.fold_reviewed),
                    Entry::new(
                        "Only files not viewed",
                        Act::new(|this, _, cx| this.toggle(Opt::OnlyUnviewed, cx)),
                    )
                    .checked(o.only_unviewed),
                    Entry::new(
                        "Mark viewed as I scroll past",
                        Act::new(|this, _, cx| {
                            this.settings.auto_reviewed = !this.settings.auto_reviewed;
                            this.save_settings(cx);
                        }),
                    )
                    .checked(self.settings.auto_reviewed),
                ],
            ),
            (
                Some("Panels"),
                vec![
                    Entry::new(
                        "Fold the menu to icons",
                        Act::new(|this, _, cx| this.toggle_menu(cx)),
                    )
                    .key("⌘B")
                    .checked(self.menu_folded()),
                    Entry::new(
                        "Discussions",
                        Act::new(|this, _, cx| {
                            this.toggle_tool(artoo_requests_api::DISCUSSIONS, cx)
                        }),
                    )
                    .key("⌘⇧D")
                    .checked(tool == Some(artoo_requests_api::DISCUSSIONS)),
                    Entry::new(
                        "Agents",
                        Act::new(|this, _, cx| {
                            this.toggle_tool(artoo_agents_api::view::WINDOW, cx)
                        }),
                    )
                    .key("⇧⌘A")
                    .checked(tool == Some(artoo_agents_api::view::WINDOW)),
                ],
            ),
        ]);
        lead
    }

    /// What View ▾ holds first (#187): what the toolbar folded into it for want of room — Collapse all, then Split
    /// and Unified —, and a comparison's sides, which a request's range took the toolbar's place of.
    fn view_menu_lead(&self, cx: &App) -> Vec<(Option<&'static str>, Vec<Entry>)> {
        use artoo_review_api::ToolbarFold;
        let fold = self.rv().toolbar_fold(cx);
        let o = self.view_options(cx);
        let mut lead = Vec::new();
        if fold >= ToolbarFold::Collapse && self.rv().stacked(cx) {
            let open = self.rv().any_folded(cx);
            lead.push((
                None,
                vec![
                    Entry::new(
                        if open { "Expand all" } else { "Collapse all" },
                        Act::new(move |this, _, cx| this.expand_all(open, cx)),
                    )
                    .key("⌥⇧A"),
                ],
            ));
        }
        if fold >= ToolbarFold::Layout {
            let unified = o.unified || self.rv().narrow(cx);
            lead.push((
                Some("Layout"),
                vec![
                    Entry::new(
                        "Split",
                        Act::new(|this, _, cx| this.set_option(Opt::Unified, false, cx)),
                    )
                    .checked(!unified),
                    Entry::new(
                        "Unified",
                        Act::new(|this, _, cx| this.set_option(Opt::Unified, true, cx)),
                    )
                    .checked(unified),
                ],
            ));
        }
        let sides = self.shown_diff(cx).and_then(|d| match &d.header {
            Header::Compare {
                base,
                head,
                since_merge_base,
                request: request @ Some(_),
                ..
            } => Some((base.clone(), head.clone(), *since_merge_base, *request)),
            _ => None,
        });
        if let Some((base, head, since_merge_base, request)) = sides {
            let compare = move |base: &(String, git2::Oid),
                                head: &(String, git2::Oid),
                                since: bool,
                                request: Option<u64>| {
                let (base, head) = (base.clone(), head.clone());
                Act::new(move |this, _, cx| {
                    this.run_compare(base.clone(), head.clone(), since, request, cx)
                })
            };
            lead.push((
                Some("Compare"),
                vec![
                    Entry::new("Since merge base", compare(&base, &head, true, request))
                        .checked(since_merge_base),
                    Entry::new("Direct", compare(&base, &head, false, request))
                        .checked(!since_merge_base),
                    Entry::new(
                        "Swap the sides",
                        compare(&head, &base, since_merge_base, None),
                    ),
                ],
            ));
        }
        lead
    }

    // ---- selecting and context menus ---------------------------------------------------

    /// The lines selected on side `old` when they are more than one and hold `line`: what the gutter's + and a right
    /// click there act on, first and last (the owner, 2026-12-21: the selection's own toolbar is gone).
    pub(super) fn range_at(&self, old: bool, line: u32, cx: &App) -> Option<(u32, u32)> {
        let (side, first, last) = self.rv().selected_lines(cx)?;
        (side == old && last > first && (first..=last).contains(&line)).then_some((first, last))
    }

    /// A right click on a diff line: copy it (or the selection), comment on it, open it, share where it is. On lines
    /// selected, each acts on them all: Comment on lines 3–5, Suggest a change, the link and `path:3-5` to them, the
    /// editor at the first (Design's 57; the owner, 2026-12-21: what a reviewer needs on a range, in its menu).
    fn line_context(
        &mut self,
        old: bool,
        line: u32,
        at: Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(data) = &self.diff_data(cx) else {
            return;
        };
        let range = self.range_at(old, line, cx);
        let in_selection = self.rv().sel(cx).is_some_and(|s| {
            let (start, end) = s.ends();
            !s.is_empty() && s.old == old && (start.line..=end.line).contains(&line)
        });
        let copy = match self.rv().selected_text(cx) {
            Some(text) if in_selection => Entry::new("Copy selection", Act::copy(text)).key("⌘C"),
            _ => Entry::new(
                "Copy line",
                Act::copy(data.side(old).line(line).0.to_owned()),
            ),
        };
        let (first, last) = range.unwrap_or((line, line));
        let lines = match range {
            Some(_) => format!("lines {first}–{last}"),
            None => format!("line {line}"),
        };
        let mut second = vec![Entry::new(
            format!("Comment on {lines}"),
            Act::new(move |this, _, cx| {
                this.zone = zones::Zone::Diff;
                this.start_comment_on(old, Some(first), last, cx);
            }),
        )];
        // A change to them, suggested to the request's author: on its new side, for everyone on it.
        if !old && self.request_target(cx).is_some() {
            second.push(Entry::new(
                "Suggest a change",
                Act::new(move |this, _, cx| {
                    this.zone = zones::Zone::Diff;
                    this.start_comment_on(old, Some(first), last, cx);
                    this.suggest_lines(cx);
                }),
            ));
        }
        if let (false, Some(path), Some(editor)) = (old, self.current_path(cx), self.editor(cx)) {
            second.push(Entry::new(
                format!("Open in {} at line {first}", editor.label),
                Act::new(move |this, _, cx| this.open_in_editor(&path, first, cx)),
            ));
        }
        // What a reviewer pastes into a chat: a link to the lines, their place, the command.
        let mut share = Vec::new();
        if let (Some(path), Some(rev)) = (self.current_path(cx), self.rv().viewed_rev(cx)) {
            if let (false, Some(web)) = (old, &self.web) {
                let one = web.blob(&rev.to_string(), &path, first);
                let link = match (range.is_some(), web.github) {
                    (false, _) => one,
                    (true, true) => format!("{one}-L{last}"),
                    (true, false) => format!("{one}-{last}"),
                };
                share.push(
                    Entry::new(
                        format!("Copy link to {lines} · {}", web.name()),
                        Act::copy(link),
                    )
                    .key("↗"),
                );
            }
            let at = crate::address::Spot::Line {
                path: path.clone(),
                line: Some(first),
                old,
            };
            if let Some(page) = self.nav_page()
                && let Some(address) = self.address_of(page, Some(at))
            {
                share.push(Entry::new(
                    format!("Copy Artoo link to {lines}"),
                    Act::copy(address.text()),
                ));
            }
            let place = match range {
                Some(_) => format!("{path}:{first}-{last}"),
                None => format!("{path}:{line}"),
            };
            let words = match range {
                Some(_) => "Copy path:lines",
                None => "Copy path:line",
            };
            share.push(Entry::new(words, Act::copy(place)));
            if matches!(
                self.branches().map(|b| b.selection(cx)),
                Some(Selection::Commit(_))
            ) {
                share.push(Entry::new(
                    format!("Copy git show {}", format::short(rev)),
                    Act::copy(format!("git show {}", format::short(rev))),
                ));
            }
        }
        self.open_menu(at, vec![vec![copy], second, share], cx);
    }

    /// A Commits page's order (Design round 87, C1): Newest first, Oldest first.
    pub(super) fn commits_order_menu(&mut self, at: Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let live = |this: &Self, cx: &App| {
            let oldest = this.branches().is_some_and(|b| b.oldest_first(cx));
            let entry = |name: &'static str, on: bool| {
                Entry::new(
                    name,
                    Act::new(move |this, _, cx| {
                        if let Some(b) = this.branches() {
                            b.set_oldest_first(on, cx);
                        }
                        cx.notify();
                    }),
                )
                .checked(oldest == on)
            };
            let order = vec![entry("Newest first", false), entry("Oldest first", true)];
            vec![(None, order)]
        };
        self.open_live(at, menu::WIDTH, Rc::new(live), cx);
    }

    fn commit_context(&mut self, ix: usize, at: Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let Some(commit) = self.branches().and_then(|b| b.commit(ix, cx)) else {
            return;
        };
        let mut groups = vec![vec![
            Entry::new("Copy SHA", Act::copy(commit.id.to_string())),
            Entry::new("Copy message", Act::copy(commit.message.clone())),
        ]];
        // Its page on the host; one only on this Mac says so instead (#162).
        let link = self.commit_link_entry(commit.id, cx);
        let on_host = link.as_ref().is_some_and(|e| e.act.is_some());
        groups[0].extend(link);
        // Its files as they were, in Code (#208).
        let (id, short) = (commit.id, format::short(commit.id));
        groups.push(vec![Entry::new(
            "Browse files here",
            Act::new(move |this, _, cx| this.browse_files((short.clone(), id), cx)),
        )]);
        if let Some(web) = self.web.as_ref().filter(|_| on_host) {
            groups.push(vec![Entry::new(
                format!("Open in {} ↗", web.name()),
                Act::open_url(web.commit(&commit.id.to_string())),
            )]);
        }
        if self.is_last_commit(commit.id, cx) {
            groups.push(self.last_commit_rows());
        }
        self.open_menu(at, groups, cx);
    }

    /// Code reads at `rev` and comes on screen (#208).
    fn browse_files(&mut self, rev: (String, git2::Oid), cx: &mut Context<Self>) {
        if let Some(code) = self.code() {
            code.browse(Some(rev), cx);
        }
    }

    /// A folder of the Changes tree: its files viewed or no longer, its path.
    fn folder_context(&mut self, folder: String, at: Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let ixs = self.rv().files_under(&folder, cx);
        let viewed = |ix: &usize| {
            self.rv().review_state(*ix, cx) == Some(artoo_review_api::ReviewState::Done)
        };
        let all = !ixs.is_empty() && ixs.iter().all(viewed);
        let mark = match all {
            true => "Mark the folder not viewed",
            false => "Mark the folder viewed",
        };
        let files = ixs.clone();
        let viewed = Act::new(move |this, _, cx| this.set_reviewed_many(&files, !all, cx));
        let copy = Entry::new("Copy path", Act::copy(folder));
        let discard = self.discard_row(&ixs, cx).into_iter().collect();
        let mark = Entry::new(mark, viewed);
        self.open_menu(at, vec![vec![mark], vec![copy], discard], cx);
    }

    fn file_context(&mut self, ix: usize, at: Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let Some(path) = self
            .shown_diff(cx)
            .as_ref()
            .and_then(|d| d.files.get(ix))
            .map(|f| f.path().to_owned())
        else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let mut groups = vec![vec![
            Entry::new("Copy path", Act::copy(path.clone())),
            Entry::new("Copy file name", Act::copy(name)),
        ]];
        // Where the host anchors the diff's files: this one in it (#162).
        if let Some(link) = self.diff_file_link(&path, cx) {
            groups[0].push(Entry::new("Copy link", share::copied(link)).key("↗"));
        }
        if let Some(editor) = self.editor(cx) {
            groups.push(vec![Entry::new(
                format!("Open in {}", editor.label),
                Act::new(move |this, _, cx| this.open_in_editor(&path, 1, cx)),
            )]);
        }
        // A file among those picked stands for all of them.
        let picks = self.rv().file_picks(cx);
        let ixs: Vec<usize> = match picks.contains(&ix) {
            true => (self.rv().file_order(cx).into_iter())
                .filter(|ix| picks.contains(ix))
                .collect(),
            false => vec![ix],
        };
        groups.push(self.discard_row(&ixs, cx).into_iter().collect());
        self.open_menu(at, groups, cx);
    }

    pub(super) fn branch_context(
        &mut self,
        ix: usize,
        at: Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        if let Some(groups) = self.branch_groups(ix, cx) {
            self.open_menu(at, groups, cx);
        }
    }

    /// Branch `ix`'s menu: its name, its link, a merge request from it, the host.
    pub(super) fn branch_groups(&self, ix: usize, cx: &App) -> Option<Vec<Vec<Entry>>> {
        let branch = self.branches().and_then(|b| b.list(cx).get(ix).cloned())?;
        let mut groups = vec![vec![Entry::new(
            "Copy branch name",
            Act::copy(branch.name.clone()),
        )]];
        // Its page on the host; one only on this Mac says so instead (#162).
        let link = self.branch_link(&branch.refname, cx).ok();
        groups[0].extend(self.branch_link_entry(&branch.refname, cx));
        let (name, tip) = (branch.name.clone(), branch.tip);
        groups.push(vec![Entry::new(
            "Browse files here",
            Act::new(move |this, _, cx| this.browse_files((name.clone(), tip), cx)),
        )]);
        if self.requests_available(cx) && branch.name != "main" && branch.name != "master" {
            groups.push(vec![
                Entry::new(
                    "Create merge request…",
                    Act::new(move |this, _, cx| this.open_create(Some(ix), cx)),
                )
                .key("⇧⌘M"),
            ]);
        }
        let page = nav::Page::Branch(branch.refname.clone());
        groups.extend(self.unview_entry(&page, cx).map(|entry| vec![entry]));
        if let (Some(web), Some(link)) = (&self.web, link) {
            groups.push(vec![Entry::new(
                format!("Open in {} ↗", web.name()),
                Act::open_url(link.url),
            )]);
        }
        Some(groups)
    }

    fn toggle(&mut self, opt: Opt, cx: &mut Context<Self>) {
        self.set_option(opt, !self.rv().option(opt, cx), cx);
    }

    /// A comparison's two sides where their names point now (a branch moved on, fetched): a side whose name no longer
    /// reads (a deleted branch, a commit's id) keeps its commit.
    fn sides_now(
        &self,
        base: (String, git2::Oid),
        head: (String, git2::Oid),
    ) -> ((String, git2::Oid), (String, git2::Oid)) {
        let Some(repo) = self.root.as_ref().and_then(|r| Repo::open(r).ok()) else {
            return (base, head);
        };
        let now = |(name, id): (String, git2::Oid)| {
            let at = repo.resolve(&name).unwrap_or(id);
            (name, at)
        };
        (now(base), now(head))
    }

    /// Recomputes the selected commit's or versions' diff, staying on the same file.
    fn reload_diff(&mut self, cx: &mut Context<Self>) {
        let keep = self
            .shown_diff(cx)
            .as_ref()
            .and_then(|d| d.files.get(self.diff_file(cx)))
            .map(|f| f.path().to_owned());
        match self.branches().map_or(Selection::None, |b| b.selection(cx)) {
            Selection::Commit(ix) => self.load_commit(ix, keep, cx),
            Selection::Commits { newest, oldest } => self.load_commits(newest, oldest, keep, cx),
            Selection::Versions { from, to } => self.load_versions(from, to, keep, cx),
            Selection::WorkingTree => self.load_working_tree(keep, cx),
            Selection::None if self.narrowed_compare(cx).is_some() => {
                self.load_compare_pick(keep, cx)
            }
            Selection::None => {}
        }
    }

    /// ⌘+ and ⌘−: the whole interface one step bigger or smaller.
    pub(super) fn ui_zoom_by(&mut self, steps: i32, window: &mut Window, cx: &mut Context<Self>) {
        let next = i32::from(self.settings.ui_zoom) + steps * i32::from(Settings::ZOOM_STEP);
        self.set_ui_zoom(next.max(0) as u16, window, cx);
    }

    pub(super) fn set_ui_zoom(
        &mut self,
        percent: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zoom = percent.clamp(Settings::ZOOM_MIN, Settings::ZOOM_MAX);
        if zoom == self.settings.ui_zoom {
            return;
        }
        self.settings.ui_zoom = zoom;
        self.save_settings(cx);
        apply_ui_zoom(zoom, window);
        self.rv().set_char_width(0., cx);
        self.relayout_all(cx);
        cx.notify();
    }

    /// Code size only (Settings → Appearance, in points: `fonts.rs`): on top of the interface size.
    pub(super) fn set_zoom(&mut self, percent: u16, cx: &mut Context<Self>) {
        let zoom = percent.clamp(Settings::ZOOM_MIN, Settings::ZOOM_MAX);
        if zoom == self.settings.zoom {
            return;
        }
        self.settings.zoom = zoom;
        self.save_settings(cx);
        // The width of a character is measured again at the new size; the rows change height.
        self.rv().set_char_width(0., cx);
        self.relayout_all(cx);
        cx.notify();
    }

    /// The side panel's Changes is open and has the files as a zone.
    pub(super) fn files_zone(&self, cx: &App) -> bool {
        self.side_open()
            && (self.compare_tab(cx)).unwrap_or_else(|| self.rv().changes_open(cx))
            && self
                .shown_diff(cx)
                .as_ref()
                .is_some_and(|d| d.files.len() > 1)
    }

    fn unfold(&mut self, path: &str, cx: &mut Context<Self>) {
        self.rv().unfold(path, cx);
        cx.notify();
    }

    // ---- actions -------------------------------------------------------------------------

    fn open(&mut self, _: &Open, _: &mut Window, cx: &mut Context<Self>) {
        self.browse(cx);
    }

    /// The system's picker for a folder, opened as a repository (Open, Browse…).
    pub(super) fn browse(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            if let Some(path) = paths.into_iter().next() {
                this.update(cx, |this, cx| this.request_open(path, None, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn refresh(&mut self, _: &Refresh, _: &mut Window, cx: &mut Context<Self>) {
        self.reload(cx);
    }

    /// Reads the repository and its host again (`⌘R`, a failed read's `↻`).
    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let branches = self.branches();
        let branch = branches
            .as_ref()
            .and_then(|b| Some(b.list(cx).get(b.branch(cx)?)?.clone()));
        let commit = match branches.as_ref().map(|b| b.selection(cx)) {
            Some(Selection::Commit(ix)) => branches.and_then(|b| b.commit(ix, cx)).map(|c| c.id),
            _ => None,
        };
        let keep = branch.map(|b| (b.refname.clone(), commit));
        // ⌘R shows what the last read held back (`1 new ↑`) before it reads again.
        if let Some(requests) = self.requests_api() {
            requests.apply_held(cx);
            requests.apply_inbox_held(cx);
        }
        self.forget_news(cx);
        self.open_repo(root, keep, cx);
    }

    fn previous_commit(&mut self, _: &PreviousCommit, _: &mut Window, cx: &mut Context<Self>) {
        self.zone_vertical(false, cx);
    }

    fn next_commit(&mut self, _: &NextCommit, _: &mut Window, cx: &mut Context<Self>) {
        self.zone_vertical(true, cx);
    }

    fn extend_up(&mut self, _: &ExtendUp, _: &mut Window, cx: &mut Context<Self>) {
        self.zone_extend(false, cx);
    }

    fn extend_down(&mut self, _: &ExtendDown, _: &mut Window, cx: &mut Context<Self>) {
        self.zone_extend(true, cx);
    }

    fn previous_file(&mut self, _: &PreviousFile, _: &mut Window, cx: &mut Context<Self>) {
        self.zone_horizontal(false, cx);
    }

    fn previous_step(&mut self, _: &PreviousCommitOrFile, _: &mut Window, cx: &mut Context<Self>) {
        if !self.step_item_commit(false, cx) {
            self.zone_horizontal(false, cx);
        }
    }

    fn next_step(&mut self, _: &NextCommitOrFile, _: &mut Window, cx: &mut Context<Self>) {
        if !self.step_item_commit(true, cx) {
            self.zone_horizontal(true, cx);
        }
    }

    fn next_file(&mut self, _: &NextFile, _: &mut Window, cx: &mut Context<Self>) {
        self.zone_horizontal(true, cx);
    }

    fn filter_files_action(&mut self, _: &FilterFiles, _: &mut Window, cx: &mut Context<Self>) {
        // ⌥⌘P in Code pins the tab on screen (#20): Code has no changed files to filter.
        if self.nav.space == spaces::CODE && self.pin_shown_tab(cx) {
            return;
        }
        self.zone = zones::Zone::Files;
        let keep = self.zen.is_none();
        if self.compare_tab(cx) == Some(false) {
            self.turn_compare(true, cx);
        }
        self.rv().open_filter(keep, cx);
        self.take_keyboard(typing::Input::Part(artoo_review_api::FILTER_INPUT), cx);
        cx.notify();
    }

    fn go_back_action(&mut self, _: &GoBack, _: &mut Window, cx: &mut Context<Self>) {
        // A tool window with the keyboard and a level open: back to its list (Design round 68, A1).
        if self.zone == zones::Zone::Tool
            && let Some(back) = self.tool_back(cx)
        {
            back(cx);
            return cx.notify();
        }
        self.go_back(cx);
    }

    fn go_forward_action(&mut self, _: &GoForward, _: &mut Window, cx: &mut Context<Self>) {
        self.go_forward(cx);
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_side_panel(cx);
    }

    /// ⌘J, or the diff toolbar's side panel toggle: the side panel shown or hidden on this space.
    pub(super) fn toggle_side_panel(&mut self, cx: &mut Context<Self>) {
        // Folded into the menu, narrow or for the diff's room: it opens as the drawer (#80, #195).
        if self.side_folded() && !self.side_icons(cx).is_empty() {
            return self.toggle_drawer(None, cx);
        }
        let on = !self.side_on();
        self.set_side(on);
        self.save_layout();
        self.mark_motion("side", cx);
        cx.notify();
    }

    /// `key` opened or closed now: drawn on its way in or out, and the window drawn again once its
    /// motion is over, when what left is gone (#56).
    fn mark_motion(&mut self, key: &str, cx: &mut Context<Self>) {
        self.motion.mark(key);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(motion::BASE + std::time::Duration::from_millis(120))
                .await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    /// ⌥⌘2: folds or opens the side panel's Changes.
    fn toggle_files(&mut self, _: &ToggleFiles, _: &mut Window, cx: &mut Context<Self>) {
        self.fold_changes(cx);
    }

    /// The Merge requests space, as ⌃⌘4 (#71).
    fn toggle_requests(&mut self, _: &ToggleRequests, _: &mut Window, cx: &mut Context<Self>) {
        self.go_space(spaces::REQUESTS, cx);
    }

    /// Keeps the panels in `layout.txt` as they are outside zen: zen hides the side panel (and
    /// folds Changes, which the review keeps) only for a while, and saving that started the next
    /// launch with them hidden when the app was quit in zen (the developer, 2026-10-23).
    pub(super) fn save_layout(&self) {
        // The menu's fold as every tab has it, not this tab's copy as it was read.
        let mut layout = self.layout.clone();
        layout.fold_places = self.fold_places();
        layout.save();
    }

    /// The side panel is shown on this space (⌘J, kept per space); never in zen.
    pub(super) fn side_on(&self) -> bool {
        self.zen.is_none() && self.layout.side_in(self.nav.space.name())
    }

    /// ⌘J on the space on screen.
    pub(super) fn set_side(&mut self, on: bool) {
        let space = self.nav.space.name().to_owned();
        self.layout.side.insert(space, on);
    }

    /// ⌘.: zen — the diff alone, without the rail, with a line of the keys that move a review on;
    /// pressed again, the islands come back as they were.
    fn focus_diff(&mut self, _: &FocusDiff, _: &mut Window, cx: &mut Context<Self>) {
        match self.zen.take() {
            Some(files) => {
                self.rv().open_changes(files, true, false, cx);
                // One file at a time goes with it: every file in one scroll again.
                if std::mem::take(&mut self.zen_one) {
                    self.show_files_anew(cx);
                }
            }
            None => {
                self.zen = Some(self.rv().changes_open(cx));
                self.rv().open_changes(false, false, false, cx);
            }
        }
        self.save_layout();
        // The panels slide out and back in (#56, 16).
        self.mark_motion("side", cx);
        self.mark_motion("zen", cx);
        cx.notify();
    }

    /// Help → Set Up Artoo…, ⌘K (#143): every part again.
    fn set_up(&mut self, _: &SetUp, _: &mut Window, cx: &mut Context<Self>) {
        self.open_setup(None, cx);
    }

    /// ⌘K's Merge this merge request (#164): the card, or what is in the way.
    fn merge_request(&mut self, _: &MergeRequest, _: &mut Window, cx: &mut Context<Self>) {
        self.open_merge(cx);
    }

    /// ⌘K's Install the artoo command: written where a terminal finds it, on the person's own press.
    fn install_command(&mut self, _: &InstallCommand, _: &mut Window, cx: &mut Context<Self>) {
        match crate::cli::install() {
            Ok((at, on_path)) => {
                let words = artoo_ui_kit::toast::Words::new("Type artoo . in a terminal").about(
                    match on_path {
                        true => format!("The command is {}", at.display()),
                        false => format!("Once {} is on its PATH", at.with_file_name("").display()),
                    },
                );
                self.toasts.update(cx, |t, cx| t.show(words, true, cx));
            }
            Err(why) => {
                self.error = Some(format!("The command was not installed: {why}").into());
                cx.notify();
            }
        }
    }

    /// ⌘K's Amend the last commit….
    fn amend_last_commit(&mut self, _: &AmendCommit, _: &mut Window, cx: &mut Context<Self>) {
        self.start_amend(cx);
    }

    /// ⌘K's Undo the last commit.
    fn undo_last_commit(&mut self, _: &UndoCommit, _: &mut Window, cx: &mut Context<Self>) {
        self.undo_last(cx);
    }

    /// ⌘K's Stashes….
    fn show_stashes(&mut self, _: &ShowStashes, _: &mut Window, cx: &mut Context<Self>) {
        self.open_stashes(None, cx);
    }

    /// ⌘K's Pull.
    fn pull_branch(&mut self, _: &PullBranch, _: &mut Window, cx: &mut Context<Self>) {
        self.pull(cx);
    }

    /// ⌘K's Revert, on a merged request (Design round 46, M4).
    fn revert_merged(&mut self, _: &RevertRequest, _: &mut Window, cx: &mut Context<Self>) {
        self.revert_request(cx);
    }

    /// ⌘K's Close this merge request, on an open one you may edit.
    fn close_this_request(&mut self, _: &CloseRequest, _: &mut Window, cx: &mut Context<Self>) {
        self.close_request(cx);
    }

    /// ⌘K's Change the target branch….
    fn change_this_target(&mut self, _: &ChangeTarget, _: &mut Window, cx: &mut Context<Self>) {
        self.change_target(None, cx);
    }

    /// ⌘K's Cherry-pick…: the host's branches to pick from.
    fn cherry_pick_merged(
        &mut self,
        _: &CherryPickRequest,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search(palette_lists::CHERRY_PICK, cx);
    }

    /// ⌘K's Revert this commit, on a commit's page (Design round 89, B1).
    fn revert_this_commit(&mut self, _: &RevertCommit, _: &mut Window, cx: &mut Context<Self>) {
        self.revert_commit(cx);
    }

    /// ⌘K's Cherry-pick this commit…: the host's branches to pick from.
    fn cherry_pick_this_commit(
        &mut self,
        _: &CherryPickCommit,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pickable(cx).is_some() {
            self.search(palette_lists::CHERRY_PICK, cx);
        }
    }

    /// ⌘K's Rebase and Rebase without pipeline (#245): while the request is behind on GitLab.
    fn rebase_with_pipeline(&mut self, _: &RebaseRequest, _: &mut Window, cx: &mut Context<Self>) {
        self.rebase_request(false, cx);
    }

    fn rebase_without_pipeline(
        &mut self,
        _: &RebaseRequestWithoutPipeline,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rebase_request(true, cx);
    }

    /// ⌥⌘.: zen with one file at a time, at a reading width (#55); outside zen it enters zen so.
    /// Pressed again, every file in one scroll, still in zen.
    fn zen_one_file(&mut self, _: &ZenOneFile, window: &mut Window, cx: &mut Context<Self>) {
        if self.zen.is_none() {
            self.focus_diff(&FocusDiff, window, cx);
        }
        self.zen_one = !self.zen_one;
        self.show_files_anew(cx);
        cx.notify();
    }

    /// The files shown again as they now should be, one at a time or in one scroll, the file and
    /// the place in it kept.
    fn show_files_anew(&mut self, cx: &mut Context<Self>) {
        let place = self.rv().place(cx);
        self.rv().restore_at(place, cx);
        self.rv().clear_file(cx);
        self.select_file(self.diff_file(cx), cx);
    }

    fn toggle_unified(&mut self, _: &ToggleUnified, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(Opt::Unified, cx);
    }

    fn cycle_mode(&mut self, _: &CycleMode, _: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(self.view_options(cx).mode.next(), cx);
    }

    fn set_lines(&mut self, _: &SetLines, _: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(DiffMode::Lines, cx);
    }

    fn set_words(&mut self, _: &SetWords, _: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(DiffMode::Words, cx);
    }

    fn set_structural(&mut self, _: &SetStructural, _: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(DiffMode::Structural, cx);
    }

    fn open_settings_action(&mut self, _: &OpenSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(cx);
    }

    fn open_palette_action(
        &mut self,
        _: &SearchEverywhere,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search(artoo_shell_api::search::ALL, cx);
    }

    /// ⌘K's Pin tab: Code's tab on screen pinned or unpinned (#20).
    fn pin_tab_action(&mut self, _: &PinTab, _: &mut Window, cx: &mut Context<Self>) {
        if !self.pin_shown_tab(cx) {
            self.toast_info("Pin tab: open a file or a folder in Code".into(), cx);
        }
    }

    fn copy_link_action(&mut self, _: &CopyLink, _: &mut Window, cx: &mut Context<Self>) {
        self.copy_page_link(cx);
    }

    fn copy_artoo_link_action(
        &mut self,
        _: &CopyArtooLink,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.copy_address(cx);
    }

    /// ⌘Z: the newest toast's Undo (#191); with none, the key goes on.
    fn undo_toast_action(&mut self, _: &UndoToast, _: &mut Window, cx: &mut Context<Self>) {
        if !self.undo_toast(cx) {
            cx.propagate();
        }
    }

    /// ⌥↵: the newest toast's button (#198); with none, the key goes on.
    fn open_toast_action(&mut self, _: &OpenToast, _: &mut Window, cx: &mut Context<Self>) {
        if !self.press_toast(cx) {
            cx.propagate();
        }
    }

    /// ⌥↵: the link of an open menu in the browser, else the newest toast's button, else the picked request's
    /// page; with none, the key goes on.
    fn open_link_in_browser_action(
        &mut self,
        _: &OpenLinkInBrowser,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.link_key(linked::LinkKey::Browser, cx) {
            cx.propagate();
        }
    }

    /// ⇧⌘C: the focused link copied; with none, the key goes on (Search commits).
    fn copy_focused_link_action(
        &mut self,
        _: &CopyFocusedLink,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.link_key(linked::LinkKey::Copy, cx) {
            cx.propagate();
        }
    }

    fn link_menu_action(&mut self, _: &LinkMenu, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open_focused_menu(window, cx) {
            cx.propagate();
        }
    }

    fn compare_action(&mut self, _: &Compare, _: &mut Window, cx: &mut Context<Self>) {
        if self.root.is_some() {
            self.search(artoo_branches_api::COMPARE, cx);
        }
    }

    fn palette_up(&mut self, _: &PaletteUp, _: &mut Window, cx: &mut Context<Self>) {
        self.palette_step(false, cx);
    }

    fn palette_down(&mut self, _: &PaletteDown, _: &mut Window, cx: &mut Context<Self>) {
        self.palette_step(true, cx);
    }

    fn next_match(&mut self, _: &NextMatch, _: &mut Window, cx: &mut Context<Self>) {
        self.step_match(true, cx);
    }

    fn previous_match(&mut self, _: &PreviousMatch, _: &mut Window, cx: &mut Context<Self>) {
        self.step_match(false, cx);
    }

    /// ⌘F filters a space's list (#72), finds in the open diff, and with none open searches the
    /// commits.
    fn find_action(&mut self, _: &Find, _: &mut Window, cx: &mut Context<Self>) {
        // Settings' own search (#203).
        if self.settings_open {
            self.start_field(lists::Field::Settings, cx);
        } else if self.code_file_shown(cx) {
            // The file read in Code finds in its own lines (#206).
            self.start_dfind(cx);
        } else if (self.at_root_list() || self.at_inbox()) && !self.settings_open {
            self.start_field(lists::Field::Branches, cx);
        } else if self.shown_diff(cx).is_some() && self.diff_on_screen(cx) && !self.settings_open {
            // The diff on screen alone: one loaded under Overview or Commits is not found in (#252).
            self.start_dfind(cx);
        } else {
            self.start_find(cx);
        }
    }

    fn find_commits_action(&mut self, _: &FindCommits, _: &mut Window, cx: &mut Context<Self>) {
        self.start_find(cx);
    }

    /// ⌘⇧F: the search of the page's own domain, never everything (that is ⌘K's): Code the code, the requests and
    /// the Inbox the requests, Branches the commits, a plugin's space the scope it offers by its own id (Tasks its
    /// tracker); elsewhere the code (the owner, 2026-12-03).
    fn search_here_action(&mut self, _: &SearchHere, _: &mut Window, cx: &mut Context<Self>) {
        let space = self.nav.space;
        if space == spaces::REQUESTS || space == spaces::INBOX {
            return self.search(artoo_requests_api::SEARCH, cx);
        }
        if space == spaces::BRANCHES {
            return self.start_find(cx);
        }
        let own = (self.parts.iter())
            .flat_map(|p| p.searches.iter())
            .find(|s| s.id == space.name() && !s.label.is_empty())
            .map(|s| s.id);
        match own {
            Some(id) => self.search(id, cx),
            None => self.search_repository(cx),
        }
    }

    fn next_change(&mut self, _: &NextChange, _: &mut Window, cx: &mut Context<Self>) {
        if self.diff_on_screen(cx) {
            self.step_change(true, cx);
        }
    }

    fn previous_change(&mut self, _: &PreviousChange, _: &mut Window, cx: &mut Context<Self>) {
        if self.diff_on_screen(cx) {
            self.step_change(false, cx);
        }
    }

    fn toggle_wrap(&mut self, _: &ToggleWrap, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(Opt::Wrap, cx);
    }

    fn toggle_full_context(
        &mut self,
        _: &ToggleFullContext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle(Opt::FullContext, cx);
    }

    fn toggle_comments(&mut self, _: &FoldComments, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(Opt::Comments, cx);
    }

    fn toggle_expand_all_action(
        &mut self,
        _: &ToggleExpandAll,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_expand_all(cx);
    }

    fn toggle_one_file(&mut self, _: &ToggleOneFile, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(Opt::OneFile, cx);
    }

    fn toggle_whitespace(&mut self, _: &ToggleWhitespace, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(Opt::Whitespace, cx);
    }

    fn toggle_rich_comments_action(
        &mut self,
        _: &ToggleRichComments,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_rich_comments(cx);
    }

    // ---- resizing ------------------------------------------------------------------------

    /// What the tab puts on the diff's column of an item page (`Frame::chrome`): the zone's border, the
    /// menu open, Open in, the file as a page with its pins where the review shows it so, zen's one
    /// file, the part's input with the keyboard.
    pub(super) fn chrome(&self, cx: &mut Context<Self>) -> artoo_shell_api::Chrome {
        let this = cx.entity().downgrade();
        let alone = (self.rv().page_alone_file(cx)).map(|ix| self.render_page_alone(ix, this, cx));
        artoo_shell_api::Chrome {
            border: self.zone_border(zones::Zone::Diff),
            menu_open: self.ctx_menu.read(cx).is_open(),
            alone,
            zen_one: self.zen_one && self.zen.is_some(),
            typing: self.part_typing(cx),
            // Shown beside the page; folded into the menu or hidden, the toggle is off.
            side: (!self.side_icons(cx).is_empty()).then(|| self.side_on() && !self.side_folded()),
        }
    }

    /// What the screen shows, in a few words: zen's one line on top, a request's or what the diff is of.
    fn header_title(&self, cx: &App) -> String {
        if let Some(m) = self
            .current_request(cx)
            .filter(|_| self.showing_request(cx))
            .and_then(|iid| self.find_request(iid, cx))
        {
            return format!(
                "{} {}",
                words::number(m.iid),
                artoo_core::emoji::shown(&m.title)
            );
        }
        let route = self.nav_page().cloned();
        self.branches()
            .and_then(|b| b.diff_title(route.as_ref(), cx))
            .unwrap_or_default()
    }
}

/// The tab as the review's host (`artoo_review_api::Host`): it draws what its features pin on lines and the stack's
/// headers and notes, and follows what a line's events and the pane's clicks ask.
struct TabHost(gpui::WeakEntity<Workspace>);

impl artoo_review_api::Host for TabHost {
    fn pin(&self, row: Row, active: bool, indent: f32, cx: &App) -> gpui::AnyElement {
        let Some(workspace) = self.0.upgrade() else {
            return div().into_any_element();
        };
        let workspace = workspace.read(cx);
        let this = self.0.clone();
        match row {
            Row::Thread(id) => workspace.render_thread(id, indent, this, cx),
            Row::Request(ix) => workspace.render_request_thread(ix, indent, this, cx),
            Row::Draft(ix) => workspace.render_draft(ix, indent, this, cx),
            Row::Decoration(id) => match workspace.decorated.borrow().get(&id) {
                Some((_, under)) => (under.draw)(indent, cx),
                None => div().into_any_element(),
            },
            Row::Composer if workspace.compose_shown().is_none() && active => {
                workspace.render_goline_row(indent, this, cx)
            }
            Row::Composer if workspace.compose_shown().is_some() => {
                workspace.render_composer(indent, this, cx)
            }
            _ => div().into_any_element(),
        }
    }

    fn page(&self, file: usize, cx: &App) -> gpui::AnyElement {
        match self.0.upgrade() {
            Some(workspace) => workspace.read(cx).render_page(file, self.0.clone(), cx),
            None => div().into_any_element(),
        }
    }

    fn opening(&self, file: usize, cx: &App) -> bool {
        self.0.upgrade().is_some_and(|workspace| {
            let motion = &workspace.read(cx).motion;
            motion.recent(&format!("file-{file}")) || motion.recent("files")
        })
    }

    fn line(&self, file: usize, active: bool, event: artoo_review_api::LineEvent, cx: &mut App) {
        use artoo_review_api::LineEvent;
        self.0
            .update(cx, |this, cx| {
                // A press in another file makes it the active one first.
                if !active && !matches!(event, LineEvent::Number { .. } | LineEvent::Drag { .. }) {
                    this.activate_file(file, cx);
                }
                match event {
                    LineEvent::Comment { old, line } => match this.range_at(old, line, cx) {
                        Some((first, last)) => this.start_comment_on(old, Some(first), last, cx),
                        None => this.start_comment(old, line, cx),
                    },
                    LineEvent::Toggle { old, line } => this.toggle_notes_at(old, line, cx),
                    LineEvent::Annotation { line } => this.open_annotated_commit(line, cx),
                    LineEvent::Press {
                        old,
                        line,
                        byte,
                        clicks,
                        shift,
                    } => this.select_press(old, line, byte, clicks, shift, cx),
                    LineEvent::Drag { old, line, byte } => this.select_drag(old, line, byte, cx),
                    LineEvent::Context { old, line, at } => this.line_context(old, line, at, cx),
                    LineEvent::Number { old, line, at } => {
                        this.hover_line_number(file, old, line, at, cx)
                    }
                    LineEvent::Expand { segment } => this.expand_gap(segment, cx),
                }
            })
            .ok();
    }

    fn pane(&self, event: artoo_review_api::PaneEvent, cx: &mut App) {
        use artoo_review_api::PaneEvent;
        self.0
            .update(cx, |this, cx| match event {
                PaneEvent::Pressed => this.set_zone(zones::Zone::Diff, cx),
                PaneEvent::Step { forward } => this.step_change(forward, cx),
                PaneEvent::Unfold(path) => this.unfold(&path, cx),
                PaneEvent::SvgSource(source) => {
                    let path = (this.shown_diff(cx).as_ref())
                        .and_then(|d| d.files.get(this.diff_file(cx)))
                        .map(|f| f.path().to_owned());
                    if let Some(path) = path {
                        this.set_page_source(&path, source, cx);
                    }
                }
                PaneEvent::UndoNotice => this.undo_notice(cx),
                PaneEvent::DismissNotice => {
                    this.rv().set_notice(None, cx);
                    cx.notify();
                }
                PaneEvent::Unified(on) => this.set_option(Opt::Unified, on, cx),
                PaneEvent::ExpandAll { folded } => this.expand_all(folded, cx),
                PaneEvent::SidePanel => this.toggle_side_panel(cx),
                PaneEvent::ViewMenu { under } => {
                    // The menu hangs from the button, its right edge on the button's.
                    let at = Point::new(under.right() - px(menu::WIDTH), under.bottom() + px(6.));
                    this.open_live(at, menu::WIDTH, Rc::new(Workspace::view_menu), cx);
                }
                PaneEvent::ImageMode(mode) => {
                    this.rv().set_image_mode(mode, cx);
                    cx.notify();
                }
                PaneEvent::ImageMix(mix) => {
                    this.rv().set_image_mix(mix, cx);
                    cx.notify();
                }
                PaneEvent::Review => {
                    let ix = this.diff_file(cx);
                    if this.rv().review_state(ix, cx) == Some(artoo_review_api::ReviewState::Done) {
                        this.toggle_reviewed(cx)
                    } else {
                        this.mark_and_advance(cx)
                    }
                }
            })
            .ok();
    }

    fn file(&self, event: artoo_review_api::FileEvent, cx: &mut App) {
        use artoo_review_api::FileEvent;
        self.0
            .update(cx, |this, cx| match event {
                FileEvent::Fold(ix) => {
                    this.activate_file(ix, cx);
                    this.flip_fold(ix, cx);
                }
                FileEvent::Alone(ix) => this.view_alone(ix, cx),
                FileEvent::Note(line) => this.start_file_comment(line, cx),
            })
            .ok();
    }

    fn tree_row(&self, path: &str, row: gpui::AnyElement, cx: &App) -> gpui::AnyElement {
        match self.0.upgrade() {
            Some(workspace) => workspace.read(cx).tree_row(path, row),
            None => row,
        }
    }

    fn version_of(&self, tip: git2::Oid, cx: &App) -> Option<usize> {
        let branches = self.0.upgrade()?.read(cx).branches()?;
        branches
            .versions(cx)
            .into_iter()
            .find(|(_, t)| *t == tip)
            .map(|(number, _)| number)
    }

    fn changes(&self, event: artoo_review_api::ChangesEvent, cx: &mut App) {
        use artoo_review_api::ChangesEvent;
        use zones::Zone;
        self.0
            .update(cx, |this, cx| match event {
                ChangesEvent::ToggleReviewed(ix) => {
                    let done =
                        this.rv().review_state(ix, cx) == Some(artoo_review_api::ReviewState::Done);
                    this.set_reviewed(ix, !done, cx);
                }
                ChangesEvent::ToggleFolder(folder) => {
                    let ixs = this.rv().files_under(&folder, cx);
                    this.toggle_viewed(&ixs, cx);
                }
                ChangesEvent::FolderMenu { folder, at } => this.folder_context(folder, at, cx),
                ChangesEvent::Still(path) => this.show_still(path, cx),
                ChangesEvent::ReviewAll => this.toggle_all_reviewed(cx),
                ChangesEvent::ListFiles(list) => this.set_file_view(list, cx),
                ChangesEvent::OnlyUnviewed(on) => this.set_option(Opt::OnlyUnviewed, on, cx),
                ChangesEvent::Pick(ix) => {
                    // A file of the request being written: the form steps aside for Changes, on that file (the
                    // owner, 2026-11-26).
                    if let Some(requests) = this.requests_api().filter(|r| r.creating(cx)) {
                        requests.show_create_changes(cx);
                    }
                    // Picked in the drawer, it goes and the file is on screen (#80); chosen, it is kept among the
                    // places opened lately (#192).
                    this.close_drawer(cx);
                    if let Some(path) = this
                        .shown_diff(cx)
                        .and_then(|d| Some(d.files.get(ix)?.path().to_owned()))
                    {
                        this.remember_file(&path, None, cx);
                    }
                    this.jumping(cx, |this, cx| this.select_file(ix, cx))
                }
                ChangesEvent::PickMore(ix, how) => this.file_pick_more(ix, how, cx),
                ChangesEvent::Menu { ix, at } => this.file_context(ix, at, cx),
                ChangesEvent::Fold(path) => this.toggle_dir(&path, cx),
                ChangesEvent::Section => this.fold_changes(cx),
                ChangesEvent::Pressed => {
                    if this.files_zone(cx) {
                        this.set_zone(Zone::Files, cx)
                    }
                }
                ChangesEvent::Stage { paths, on } => this.stage_files(paths, on, cx),
                ChangesEvent::Commit { message, amends } => match amends {
                    Some(was) => this.amend_commit(was, message, cx),
                    None => this.commit_staged(message, cx),
                },
                ChangesEvent::LastCommit { at } => this.last_commit_menu(at, cx),
            })
            .ok();
    }

    fn draft(&self, cx: &App) -> Option<String> {
        self.0.upgrade()?.read(cx).draft_path(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_has_a_default_size() {
        assert_eq!(window_size(), (1480., 920.));
    }

    /// `read` of a test app with the window root's own and every feature offered, as `run` offers them.
    fn installed<R>(read: impl FnOnce(&mut App) -> R) -> R {
        gpui::TestAppContext::single().update(|cx| {
            offer_own(cx);
            crate::install(cx);
            read(cx)
        })
    }

    /// The keys shipped, put in an OS's terms by `k`: those of every command offered.
    fn shipped(k: fn(&str) -> String) -> Vec<KeyBinding> {
        installed(|cx| commands::bindings(artoo_shell_api::actions(cx), k))
    }

    /// The app's kinds of notice (#196, Design round 6 M4): six of merge requests' then four of the agents', with the
    /// defaults the board decided.
    #[test]
    fn the_apps_kinds_of_notice_are_listed_with_their_defaults() {
        use artoo_shell_api::notices::{Channel, sources};
        let table = installed(|cx| {
            (sources(cx).into_iter())
                .map(|s| {
                    let kinds = (s.kinds.iter())
                        .map(|k| {
                            let on = |c| k.default_on(c);
                            let inbox = k.inbox.map(|_| on(Channel::Inbox));
                            (k.name, inbox, on(Channel::Toast), on(Channel::System))
                        })
                        .collect::<Vec<_>>();
                    (s.name, kinds)
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(
            table,
            [
                (
                    "Merge requests",
                    vec![
                        ("Review requests", Some(true), false, true),
                        ("Mentions", Some(true), false, true),
                        ("Comments", Some(true), false, true),
                        ("Discussions resolved", Some(true), false, false),
                        ("Pipeline failed, can't merge", Some(true), false, true),
                        ("Other to-dos", Some(true), false, false),
                    ]
                ),
                (
                    "Agents",
                    vec![
                        ("An agent asks you", Some(true), true, true),
                        ("An agent finished", Some(true), false, true),
                        ("An agent shows you something", None, true, true),
                        ("An agent comes or goes", None, true, false),
                    ]
                ),
            ]
        );
    }

    /// ⌥ and a letter types a character in a field (#183): no command takes one where a field types.
    #[test]
    fn an_alt_letter_key_never_fires_in_a_field() {
        let typing = installed(|cx| {
            (artoo_shell_api::actions(cx).iter())
                .flat_map(|a| a.keys.iter().map(move |k| (a.id, k.keys, k.when)))
                .filter(|(_, keys, when)| {
                    let parts: Vec<&str> = keys.split('-').collect();
                    let letter = parts.last().is_some_and(|l| l.len() == 1);
                    let alt_only = parts[..parts.len() - 1]
                        .iter()
                        .all(|m| *m == "alt" || *m == "shift")
                        && parts.contains(&"alt");
                    letter && alt_only && !when.contains("!Typing")
                })
                .map(|(id, keys, _)| format!("{id} {keys}"))
                .collect::<Vec<_>>()
        });
        assert!(
            typing.is_empty(),
            "⌥-letter keys that fire while typing: {typing:?}"
        );
    }

    /// The contributions check (#171): with every feature installed, nothing was offered twice.
    #[test]
    fn every_feature_installed_offers_each_thing_once() {
        let refused = installed(|cx| {
            let mut refused = artoo_shell_api::refused(cx);
            refused.extend(artoo_review_api::viewers::refused(cx));
            refused.extend(artoo_review_api::decorations::refused(cx));
            refused
        });
        assert!(refused.is_empty(), "{refused:?}");
    }

    /// The links found in a text (#171, D11): every pattern's in their order, one where an earlier one found none,
    /// sorted by where they start.
    #[test]
    fn found_links_keep_the_first_patterns_and_their_place() {
        use artoo_shell_api::links::{Pattern, find};
        use std::rc::Rc;
        let pattern = |id, order, found: Vec<(std::ops::Range<usize>, &'static str)>| Pattern {
            id,
            order,
            find: Rc::new(move |_, _| {
                found
                    .iter()
                    .map(|(r, url)| (r.clone(), url.to_string()))
                    .collect()
            }),
        };
        let patterns = [
            pattern("a", 10, vec![(10..14, "a1"), (0..3, "a0")]),
            pattern("b", 20, vec![(2..5, "b0"), (20..22, "b1")]),
        ];
        let found = gpui::TestAppContext::single().update(|cx| find(&patterns, "any text", cx));
        assert_eq!(
            found,
            [
                (0..3, "a0".to_owned()),
                (10..14, "a1".to_owned()),
                (20..22, "b1".to_owned())
            ]
        );
    }

    /// The kinds the hosts and the agents offer (#171 phase 5), with every feature installed: each host's links read
    /// by its own kind; Claude Code, Codex, then Antigravity.
    #[test]
    fn the_hosts_and_the_agents_offer_their_kinds() {
        let (github, gitlab, agents) = installed(|cx| {
            let hosts = artoo_hosts_api::get(cx);
            (
                hosts.link("https://github.com/o/r/pull/7"),
                hosts.link("https://git.example.com/g/p/-/merge_requests/412"),
                artoo_agents_api::provider::all(cx)
                    .iter()
                    .map(|p| p.name())
                    .collect::<Vec<_>>(),
            )
        });
        assert!(github.is_some_and(|l| l.github));
        assert!(gitlab.is_some_and(|l| !l.github && l.base == "https://git.example.com/g/p"));
        assert_eq!(agents, ["Claude Code", "Codex", "Antigravity"]);
    }

    /// The spaces their owners offer (#171 phase 6), in the menu's order and first in ⌘K as they always were, each
    /// with the action that goes to it.
    #[test]
    fn the_spaces_are_their_owners_in_their_places() {
        let (spaces, orders, switch) = installed(|cx| {
            let actions = artoo_shell_api::actions(cx);
            let order = |id: &str| actions.iter().find(|a| a.id == id).map(|a| a.order);
            let spaces = artoo_shell_api::spaces::all(cx);
            (
                spaces
                    .iter()
                    .map(|s| (s.space.name(), s.label))
                    .collect::<Vec<_>>(),
                spaces.iter().map(|s| order(s.go)).collect::<Vec<_>>(),
                order("shell.switch"),
            )
        });
        assert_eq!(
            spaces,
            [
                ("inbox", "Inbox"),
                ("code", "Code"),
                ("branches", "Branches"),
                ("requests", "Merge requests")
            ]
        );
        assert_eq!(orders, [Some(0), Some(10), Some(20), Some(30)]);
        assert!(switch.is_some_and(|s| s > 30));
    }

    /// Settings' left column: sections by what they hold (#203), the plugins' before About.
    #[test]
    fn settings_lists_its_sections_in_their_places() {
        // Every setting offered by its words is in a section offered.
        let orphans = installed(|cx| {
            let ids: Vec<_> = (artoo_shell_api::settings_sections(cx).into_iter())
                .map(|s| s.id)
                .collect();
            (artoo_shell_api::settings_named(cx).into_iter())
                .filter(|n| !ids.contains(&n.section))
                .map(|n| n.label)
                .collect::<Vec<_>>()
        });
        assert!(orphans.is_empty(), "{orphans:?}");
        let titles = installed(|cx| {
            artoo_shell_api::settings_sections(cx)
                .into_iter()
                .map(|s| s.title)
                .collect::<Vec<_>>()
        });
        assert_eq!(
            titles,
            [
                "Appearance",
                "General",
                "Keyboard",
                "Notifications",
                "Accounts",
                "Agents",
                "About"
            ]
        );
    }

    /// The keys of `map` taken twice, as Settings → Keyboard shows them: (label, (key, the other action)).
    fn clashes(map: keymap::Keymap) -> Vec<(String, (String, String))> {
        map.entries()
            .into_iter()
            .filter_map(|e| e.clash.map(|c| (e.label, c)))
            .collect()
    }

    #[test]
    fn the_shipped_keys_do_not_clash() {
        let shipped = keymap::Keymap::with_preset(
            shipped(crate::platform::keys),
            crate::platform::MAC,
            keymap::Preset::Artoo,
        );
        let clashes = clashes(shipped);
        assert!(clashes.is_empty(), "{clashes:?}");
    }

    #[test]
    fn the_shipped_keys_do_not_clash_on_windows_and_linux() {
        let shipped = keymap::Keymap::with_preset(
            shipped(crate::platform::pc_keys),
            false,
            keymap::Preset::Artoo,
        );
        let clashes = clashes(shipped);
        assert!(clashes.is_empty(), "{clashes:?}");
    }

    #[test]
    fn the_card_names_the_agents_key_of_the_preset_in_use() {
        for (preset, want) in [
            (keymap::Preset::Artoo, "⇧⌘A"),
            (keymap::Preset::AndroidStudio, "⌥⇧⌘A"),
        ] {
            let map = keymap::Keymap::with_preset(shipped(str::to_owned), true, preset);
            assert_eq!(shortcuts::agents_key(&map), want, "{preset:?}");
            let row = shortcuts::groups(want)
                .iter()
                .flat_map(|(_, rows)| rows.iter())
                .find(|(_, what)| *what == shortcuts::AGENTS_ROW)
                .unwrap();
            assert_eq!(row.0, want);
        }
    }

    #[test]
    fn no_preset_clashes_and_each_names_real_actions() {
        // macOS's keys and Windows and Linux's, whichever OS runs the test.
        for mac in [true, false] {
            let keys: fn(&str) -> String = if mac {
                str::to_owned
            } else {
                crate::platform::pc_keys
            };
            for preset in keymap::Preset::ALL {
                let map = keymap::Keymap::with_preset(shipped(keys), mac, preset);
                let entries = map.entries();
                for name in preset.actions() {
                    assert!(
                        entries.iter().any(|e| e.name == name),
                        "{preset:?}: no {name}"
                    );
                }
                let clashes = clashes(map);
                assert!(clashes.is_empty(), "{preset:?}, mac {mac}: {clashes:?}");
            }
        }
    }

    #[test]
    fn a_change_says_what_the_preset_had() {
        // alt, not cmd: cmd is written super- on Linux and win- on Windows.
        let map = keymap::Keymap::from_text(
            shipped(crate::platform::keys),
            crate::platform::MAC,
            "Preset = android-studio\nSearchFiles = alt-p\n",
        );
        assert_eq!(map.preset(), keymap::Preset::AndroidStudio);
        let files = map
            .entries()
            .into_iter()
            .find(|e| e.name == "SearchFiles")
            .unwrap();
        assert_eq!(files.keys, ["alt-p"]);
        assert_eq!(files.was, [crate::platform::keys("cmd-shift-o")]);
    }
}
