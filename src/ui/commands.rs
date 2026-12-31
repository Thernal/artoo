//! The window root's commands as data (#171): each with its id, its words in ⌘K and its place there, the keys it
//! ships with and where they apply, its item in the menu bar. They are offered to the shell's registry
//! (`artoo_shell_api::add_action`) beside the features' own, and ⌘K, the menu bar and the keys are made from what
//! was offered, nothing else. The tab answers these (`frame.rs`); a command moves to its feature once the feature
//! can run it alone, keeping its id, its GPUI name (`keymap.txt` keeps it) and its places.

use super::*;
use artoo_shell_api::when::{APP, LISTS, NO_CARET, NOT_TYPING, PALETTE, TAB};
use artoo_shell_api::{Action, Heading, Menu as Bar};
use gpui::{DummyKeyboardMapper, Global, KeyBindingContextPredicate};

/// The view options of the tab in front, which the View menu's choices say (`set_menus`).
#[derive(Default)]
struct Front(ViewOptions);

impl Global for Front {}

fn front(cx: &App) -> ViewOptions {
    cx.try_global::<Front>().map(|f| f.0).unwrap_or_default()
}

/// Offers the window root's commands, before the features offer theirs (`run`).
pub(super) fn install(cx: &mut App) {
    for action in own() {
        artoo_shell_api::add_action(cx, action);
    }
}

/// The keys `actions` ship with, as bindings, put in this OS's terms by `k`. A key that does not parse is left
/// out, and the log says so.
pub(super) fn bindings(actions: &[Action], k: fn(&str) -> String) -> Vec<KeyBinding> {
    actions
        .iter()
        .flat_map(|a| a.keys.iter().map(move |key| (a, key)))
        .filter_map(|(a, key)| {
            let when = match key.when {
                APP => None,
                when => Some(Rc::new(KeyBindingContextPredicate::parse(when).ok()?)),
            };
            let bound = KeyBinding::load(
                &k(key.keys),
                a.act.boxed_clone(),
                when,
                false,
                None,
                &DummyKeyboardMapper,
            );
            if bound.is_err() {
                crate::applog::line(&format!("{}: key {:?} not bound", a.id, key.keys));
            }
            bound.ok()
        })
        .collect()
}

/// The menu bar made again, its choices saying `options`: the tab in front's view.
pub(super) fn set_menus(options: &ViewOptions, cx: &mut App) {
    cx.set_global(Front(*options));
    let menus = menus(cx);
    cx.set_menus(menus);
}

/// The menu bar: each menu's items as offered (`artoo_shell_api::Action::menu`), by group and order, a rule
/// between groups.
fn menus(cx: &App) -> Vec<gpui::Menu> {
    let actions = artoo_shell_api::actions(cx);
    Bar::ALL
        .into_iter()
        .map(|bar| {
            let mut items: Vec<(&artoo_shell_api::InMenu, &Action)> = actions
                .iter()
                .filter_map(|a| Some((a.menu.as_ref().filter(|m| m.menu == bar)?, a)))
                .collect();
            items.sort_by_key(|(m, _)| (m.group, m.order));
            let mut out = Vec::new();
            let mut group = None;
            for (m, a) in items {
                if group.is_some_and(|g| g != m.group) {
                    out.push(MenuItem::separator());
                }
                group = Some(m.group);
                out.push(MenuItem::Action {
                    name: m.words.into(),
                    action: a.act.boxed_clone(),
                    os_action: None,
                    checked: m.checked.as_ref().is_some_and(|on| on(cx)),
                    disabled: false,
                });
            }
            gpui::Menu::new(bar.title()).items(out)
        })
        .collect()
}

/// ⌘K's place for the `n`th of Artoo's own commands there. A feature's command that was one keeps its place: the
/// Agents window's 100 (`at(10)`), the Discussions window's 150.
/// ↵ and Space on the page, not while a button or a switch has the keyboard (macOS's Keyboard navigation): there they
/// press it (`artoo_ui_kit::focus::CONTROL`).
const OFF_CONTROLS: &str = "Workspace && !Typing && !Control";

const fn at(n: u16) -> u16 {
    n * 10
}

/// The window root's commands, in the order their keys were bound.
pub(super) fn own() -> Vec<Action> {
    vec![
        Action::new("shell.open", Open)
            .words("Open a repository…")
            .icon("open")
            .order(at(31))
            .key("cmd-o", APP)
            .menu(Bar::File, "Open Repository…")
            .at(1, 0),
        Action::new("shell.refresh", Refresh)
            .words("Refresh")
            .icon("refresh")
            .order(at(30))
            .key("cmd-r", APP)
            .menu(Bar::File, "Refresh")
            .at(1, 2),
        Action::new("shell.quit", Quit)
            .key("cmd-q", APP)
            .menu(Bar::App, "Quit Artoo")
            .at(20, 0),
        Action::new("shell.settings", OpenSettings)
            .words("Settings")
            .icon("settings")
            .order(at(57))
            .key("cmd-,", APP)
            .menu(Bar::App, "Settings…")
            .at(10, 0),
        Action::new("review.find", Find)
            .heading(Heading::Find)
            .words("Find in the diff")
            .icon("search")
            .order(at(18))
            .key("cmd-f", TAB)
            .menu(Bar::File, "Find in Diff…")
            .at(2, 0),
        Action::new("branches.find-commits", FindCommits)
            .heading(Heading::Find)
            .words("Search commits")
            .icon("commit")
            .order(at(28))
            .menu(Bar::File, "Find Commits…")
            .at(3, 0),
        // The page's own domain searched: the code, the requests, the tracker, the commits — never everything, which
        // is ⌘K's (the owner, 2026-12-03).
        Action::new("shell.search-here", SearchHere)
            .heading(Heading::Find)
            .words("Search here — this page's code, requests, tasks or commits")
            .icon("search")
            .order(at(28) + 1)
            .key("cmd-shift-f", TAB)
            .menu(Bar::File, "Search Here…")
            .at(3, 2),
        Action::new("review.filter-files", FilterFiles)
            .heading(Heading::Find)
            .words("Filter files by path")
            .icon("files")
            .order(at(29))
            .key("cmd-alt-p", TAB)
            .menu(Bar::File, "Filter Files…")
            .at(3, 1),
        Action::new("shell.back", GoBack)
            .heading(Heading::Move)
            .words("Back")
            .icon("back")
            .order(at(33))
            .key("cmd-[", TAB)
            .menu(Bar::Go, "Back")
            .at(1, 0),
        Action::new("shell.forward", GoForward)
            .heading(Heading::Move)
            .words("Forward")
            .icon("forward")
            .order(at(34))
            .key("cmd-]", TAB)
            .menu(Bar::Go, "Forward")
            .at(1, 1),
        // ⌘J the side panel, as ⌘B the menu (the developer, 2026-10-23; ⌥⌘1 before).
        Action::new("shell.side-panel", ToggleSidebar)
            .heading(Heading::View)
            .words("Hide or show the side panel")
            .icon("sidebar")
            .order(at(49))
            .key("cmd-j", TAB)
            .menu(Bar::View, "Show the Side Panel")
            .at(0, 0),
        Action::new("review.changes", ToggleFiles)
            .heading(Heading::View)
            .words("Fold or open Changes")
            .icon("files")
            .order(at(50))
            .key("cmd-alt-2", TAB)
            .menu(Bar::View, "Show Files")
            .at(0, 1),
        Action::new("branches.or-requests", ToggleRequests)
            .heading(Heading::Move)
            .words("Branches or merge requests")
            .icon("branch")
            .order(at(51)),
        // The acts are in ⌘K too (#192); keys that only move stay out.
        Action::new("review.comment-line", CommentLine)
            .heading(Heading::Comment)
            .words("Comment on a line…")
            .icon("message")
            .order(at(58))
            .key("c", NOT_TYPING),
        Action::new("requests.submit", SubmitReview)
            .heading(Heading::Comment)
            .words("Submit review")
            .icon("send")
            .order(at(58) + 2)
            .key("cmd-shift-enter", NOT_TYPING),
        // ⌘K's Create merge request… opens the form, the one way in (#190: the quick way is gone).
        Action::new("requests.create", CreateRequest)
            .heading(Heading::Requests)
            .words("Create merge request…")
            .icon("plus")
            .order(at(8))
            .key("cmd-shift-m", NOT_TYPING)
            .menu(Bar::File, "Create Merge Request…")
            .at(1, 1),
        // ⇧⌘A the Agents window as Design gives it, ⌥⌘A sends to an agent (D12, X3).
        Action::new("agents.send", SendToAgent)
            .heading(Heading::Comment)
            .words("Send the comments to an agent's chat…")
            .icon("bot")
            .here("Send to an agent…")
            .order(at(9))
            .key("cmd-alt-a", NOT_TYPING),
        // Open in (#78): the page's file or folder in its app, or in Finder.
        Action::new("shell.open-in", OpenIn)
            .words("Open in its app — the file or the folder")
            .icon("external")
            .here("Open in its app")
            .order(at(11))
            .key("cmd-alt-o", NOT_TYPING),
        Action::new("shell.reveal", RevealInFinder)
            .words("Reveal in Finder")
            .icon("folder")
            .order(at(12))
            .key("cmd-alt-r", NOT_TYPING),
        // The menu folds with ⌘B (D2; ⌘0 stays zoom reset, the switch picker has no key); in a field ⌘B is
        // bold. ⌃⌘1…4 the spaces, Ctrl+Shift+1…4 on Windows and Linux.
        Action::new("shell.fold-menu", FoldMenu)
            .heading(Heading::View)
            .words("Fold the menu to icons")
            .icon("sidebar")
            .order(at(13))
            .key("cmd-b", NOT_TYPING)
            .menu(Bar::View, "Fold the Menu to Icons")
            .at(0, 3),
        Action::new("requests.approve", ApproveRequest)
            .heading(Heading::Requests)
            .words("Approve this merge request")
            .icon("check")
            .order(at(58) + 1)
            .key("a", NOT_TYPING),
        // A request's Changes: All and Since the version you viewed, in turn (#187).
        Action::new("requests.since-read", ToggleSince)
            .heading(Heading::Requests)
            .words("Since the version you viewed, or all changes")
            .icon("eye")
            .order(at(59))
            .key("s", NOT_TYPING),
        Action::new("requests.next-draft", NextDraft)
            .heading(Heading::Comment)
            .key("alt-n", NOT_TYPING),
        Action::new("requests.previous-draft", PreviousDraft)
            .heading(Heading::Comment)
            .key("alt-p", NOT_TYPING),
        Action::new("shell.shortcuts", ShowShortcuts)
            .heading(Heading::View)
            .words("Keyboard shortcuts")
            .icon("key")
            .order(at(14))
            .key("?", NOT_TYPING)
            .key("cmd-/", TAB)
            .menu(Bar::Help, "Keyboard Shortcuts")
            .at(0, 1),
        Action::new("requests.next-thread", NextThread)
            .heading(Heading::Move)
            .key("shift-n", NOT_TYPING),
        Action::new("requests.previous-thread", PreviousThread)
            .heading(Heading::Move)
            .key("shift-p", NOT_TYPING),
        Action::new("requests.reply", ReplyThread)
            .heading(Heading::Comment)
            .words("Reply to the discussion")
            .icon("message")
            .order(at(59) + 1)
            .key("r", NOT_TYPING),
        // The Discussions window's foot: a comment on the request as a whole (#199).
        Action::new("requests.comment", CommentRequest)
            .heading(Heading::Comment)
            .words("Comment on the merge request…")
            .icon("message")
            .order(at(59) + 1)
            .key("cmd-enter", NOT_TYPING),
        Action::new("requests.resolve", ResolveThread)
            .heading(Heading::Comment)
            .words("Resolve the discussion, or reopen it")
            .icon("check")
            .here("Resolve the discussion")
            .order(at(59) + 2)
            .key("x", NOT_TYPING),
        // On Branches, the draft picked goes (#222).
        Action::new("requests.delete-draft", DeleteRequestDraft)
            .heading(Heading::Requests)
            .words("Delete the kept draft of a new request")
            .icon("x")
            .order(at(59) + 3)
            .key("backspace", NOT_TYPING),
        Action::new("requests.edit", EditComment)
            .heading(Heading::Comment)
            .words("Edit your last comment in the discussion")
            .icon("pencil")
            .order(at(59) + 3)
            .key("e", NOT_TYPING),
        // h in the Inbox (Design round 73 B1): its own space's binding, over the files' h elsewhere.
        Action::new("requests.snooze", SnoozeRow)
            .heading(Heading::Requests)
            .words("Snooze the Inbox's row…")
            .icon("clock")
            .order(at(59) + 4)
            .key("h", "Workspace && !Typing && space == inbox"),
        Action::new("requests.react", ReactNote)
            .heading(Heading::Comment)
            .words("React to the comment…")
            .order(at(59) + 4)
            .key("shift-e", NOT_TYPING),
        Action::new("requests.fold-thread", ToggleThread)
            .heading(Heading::Comment)
            .words("Fold the discussion, or open it")
            .icon("chevron")
            .order(at(59) + 5)
            .key("o", NOT_TYPING),
        Action::new("requests.overview", ShowOverview)
            .heading(Heading::Move)
            .words("Show the request's overview")
            .icon("info")
            .order(at(16))
            .key("alt-1", NOT_TYPING)
            .key("cmd-i", NOT_TYPING),
        // A request's sections by number (#191).
        Action::new("requests.commits", ShowCommits)
            .heading(Heading::Move)
            .words("Show the commits of the request or branch")
            .icon("commit")
            .order(at(16) + 1)
            .key("alt-2", NOT_TYPING),
        Action::new("requests.changes", ShowChanges)
            .heading(Heading::Move)
            .words("Show the changes of the request or branch")
            .icon("files")
            .order(at(16) + 2)
            .key("alt-3", NOT_TYPING),
        Action::new("shell.next-section", NextSection)
            .heading(Heading::Move)
            .words("Next section of the request")
            .icon("chevron-right")
            .order(at(17))
            .key("ctrl-tab", TAB),
        Action::new("shell.previous-section", PreviousSection)
            .heading(Heading::Move)
            .key("ctrl-shift-tab", TAB),
        // The items open under the space, as a browser's tabs: ⌥⌘→ ⌥⌘←, not ⌃→ (macOS's Spaces).
        Action::new("shell.next-open-item", NextOpenItem)
            .heading(Heading::Move)
            .key("cmd-alt-right", NOT_TYPING)
            .menu(Bar::Go, "Next Open Item")
            .at(3, 0),
        Action::new("shell.previous-open-item", PreviousOpenItem)
            .heading(Heading::Move)
            .key("cmd-alt-left", NOT_TYPING)
            .menu(Bar::Go, "Previous Open Item")
            .at(3, 1),
        Action::new("review.mark-reviewed", MarkReviewed)
            .heading(Heading::Requests)
            .words("Mark the file viewed, go to the next")
            .icon("check")
            .order(at(59) + 6)
            .key("v", NOT_TYPING),
        Action::new("shell.recent", OpenRecent)
            .heading(Heading::Find)
            .words("Recent places")
            .icon("clock")
            .order(at(21))
            .key("cmd-e", TAB),
        Action::new("shell.zoom-in", ZoomIn)
            .heading(Heading::View)
            .words("Zoom in — bigger interface")
            .order(at(24))
            .key("cmd-=", TAB)
            .key("cmd-+", TAB)
            .key("cmd-shift-=", TAB)
            .menu(Bar::View, "Zoom In")
            .at(1, 0),
        Action::new("shell.zoom-out", ZoomOut)
            .heading(Heading::View)
            .words("Zoom out — smaller interface")
            .order(at(25))
            .key("cmd--", TAB)
            .key("cmd-_", TAB)
            .menu(Bar::View, "Zoom Out")
            .at(1, 1),
        Action::new("shell.zoom-reset", ZoomReset)
            .heading(Heading::View)
            .words("Actual size")
            .order(at(26))
            .key("cmd-0", TAB)
            .menu(Bar::View, "Actual Size")
            .at(1, 2),
        // F3 and ⌘F3 are macOS's Mission Control (#183).
        // The pending comment ⌥N stands on, published alone (#199).
        Action::new("requests.send-now", SendDraftNow)
            .heading(Heading::Comment)
            .words("Send this pending comment now")
            .icon("send")
            .order(at(59) + 8),
        Action::new("review.bookmark", ToggleBookmark)
            .heading(Heading::Find)
            .words("Bookmark the line, or take it off")
            .icon("bookmark")
            .order(at(59) + 7)
            .key("b", NOT_TYPING),
        Action::new("review.bookmarks", ShowBookmarks)
            .heading(Heading::Find)
            .words("Bookmarks")
            .icon("bookmark")
            .order(at(23))
            .key("shift-b", NOT_TYPING),
        Action::new("review.structure", ShowStructure)
            .heading(Heading::Find)
            .words("Changes in this file — functions and types")
            .icon("list")
            .here("Changes in this file")
            .order(at(22))
            .key("cmd-shift-o", TAB),
        Action::new("shell.whole-text", ShowWhole)
            .heading(Heading::View)
            .words("Show the whole text — on the focused row")
            .order(at(38))
            .key("f1", TAB),
        Action::new("review.annotate", ToggleAnnotate)
            .heading(Heading::View)
            .words("Annotate — who wrote each line")
            .icon("user")
            .order(at(20))
            .key("cmd-alt-b", NOT_TYPING),
        Action::new("review.find-in-files", FindInFiles)
            .heading(Heading::Find)
            .words("Search in the repository")
            .icon("search")
            .order(at(19))
            .key("cmd-alt-f", TAB),
        // Code's file, no language server (#207).
        Action::new("code.go-to-name", GoToName)
            .heading(Heading::Move)
            .words("Go to the declaration of the name at the caret")
            .order(at(19) + 1)
            .key("f12", TAB),
        Action::new("code.go-to-line", GoToLine)
            .heading(Heading::Move)
            .words("Go to line")
            .icon("list-ordered")
            .order(at(19) + 2)
            .key("ctrl-g", TAB),
        Action::new("review.toggle-reviewed", ToggleReviewed)
            .heading(Heading::Requests)
            .key("shift-v", NOT_TYPING),
        Action::new("shell.next-zone", NextZone)
            .heading(Heading::Move)
            .key("tab", NOT_TYPING),
        Action::new("shell.previous-zone", PreviousZone)
            .heading(Heading::Move)
            .key("shift-tab", NOT_TYPING),
        Action::new("shell.activate", Activate).key("enter", OFF_CONTROLS),
        Action::new("shell.page-down", PageDown)
            .heading(Heading::Move)
            .key("pagedown", NOT_TYPING)
            .key("space", OFF_CONTROLS),
        Action::new("shell.page-up", PageUp)
            .heading(Heading::Move)
            .key("pageup", NOT_TYPING)
            .key("shift-space", OFF_CONTROLS),
        Action::new("review.start", DiffStart)
            .heading(Heading::Move)
            .key("home", NOT_TYPING),
        Action::new("review.end", DiffEnd)
            .heading(Heading::Move)
            .key("end", NOT_TYPING),
        Action::new("review.previous-file", PreviousFile)
            .heading(Heading::Move)
            .key("h", NOT_TYPING)
            .key("left", NOT_TYPING),
        Action::new("review.next-file", NextFile)
            .heading(Heading::Move)
            .key("l", NOT_TYPING)
            .key("right", NOT_TYPING),
        // [ ] walk a commit's neighbours on its page, else the files as ← → do (the developer, 2026-10-23).
        Action::new("branches.previous-commit-or-file", PreviousCommitOrFile)
            .heading(Heading::Move)
            .key("[", NOT_TYPING),
        Action::new("branches.next-commit-or-file", NextCommitOrFile)
            .heading(Heading::Move)
            .key("]", NOT_TYPING),
        Action::new("shell.switch-branch", SwitchBranch)
            .heading(Heading::Move)
            .key("ctrl-1", TAB),
        Action::new("shell.focus-commits", FocusCommits)
            .heading(Heading::Move)
            .key("ctrl-2", TAB),
        Action::new("shell.focus-files", FocusFiles)
            .heading(Heading::Move)
            .key("ctrl-3", TAB),
        Action::new("shell.focus-diff", FocusDiffZone)
            .heading(Heading::Move)
            .key("ctrl-4", TAB),
        Action::new("shell.new-tab", NewTab)
            .words("New tab")
            .icon("plus")
            .order(at(56))
            .key("cmd-t", TAB)
            .menu(Bar::File, "New Tab")
            .at(0, 0),
        // ⌘W closes what is open on screen; a project's tab is ⇧⌘W (#71).
        Action::new("shell.close", CloseItem)
            .key("cmd-w", TAB)
            .menu(Bar::File, "Close")
            .at(0, 1),
        // Every page open in the menu closes, pinned ones apart (Design round 67, A2: Open's ⋯ → Close all).
        Action::new("shell.close-all", CloseAllPages)
            .key("cmd-alt-w", TAB)
            .words("Close all pages")
            .icon("x")
            .order(at(56) + 1),
        Action::new("shell.close-tab", CloseTab)
            .key("cmd-shift-w", TAB)
            .menu(Bar::File, "Close Tab")
            .at(0, 2),
        Action::new("shell.reopen-tab", ReopenTab)
            .key("cmd-shift-t", TAB)
            .menu(Bar::File, "Reopen Closed Tab")
            .at(0, 3),
        Action::new("shell.next-tab", NextTab)
            .heading(Heading::Move)
            .key("cmd-shift-]", TAB)
            .menu(Bar::Go, "Next Tab")
            .at(2, 0),
        Action::new("shell.previous-tab", PreviousTab)
            .heading(Heading::Move)
            .key("cmd-shift-[", TAB)
            .menu(Bar::Go, "Previous Tab")
            .at(2, 1),
        Action::new("shell.tab-1", Tab1)
            .heading(Heading::Move)
            .key("cmd-1", TAB),
        Action::new("shell.tab-2", Tab2)
            .heading(Heading::Move)
            .key("cmd-2", TAB),
        Action::new("shell.tab-3", Tab3)
            .heading(Heading::Move)
            .key("cmd-3", TAB),
        Action::new("shell.tab-4", Tab4)
            .heading(Heading::Move)
            .key("cmd-4", TAB),
        Action::new("shell.tab-5", Tab5)
            .heading(Heading::Move)
            .key("cmd-5", TAB),
        Action::new("shell.tab-6", Tab6)
            .heading(Heading::Move)
            .key("cmd-6", TAB),
        Action::new("shell.tab-7", Tab7)
            .heading(Heading::Move)
            .key("cmd-7", TAB),
        Action::new("shell.tab-8", Tab8)
            .heading(Heading::Move)
            .key("cmd-8", TAB),
        Action::new("shell.tab-9", Tab9)
            .heading(Heading::Move)
            .key("cmd-9", TAB),
        Action::new("shell.diff-only", FocusDiff)
            .heading(Heading::View)
            .words("Diff only")
            .order(at(52))
            .key("cmd-.", TAB)
            .menu(Bar::View, "Focus on the Diff")
            .at(0, 2),
        Action::new("shell.diff-only-one-file", ZenOneFile)
            .heading(Heading::View)
            .words("Diff only, one file at a time")
            .order(at(53))
            .key("cmd-alt-.", TAB),
        Action::new("shell.copy", CopySelection).key("cmd-c", TAB),
        Action::new("shell.select-all", SelectAll).key("cmd-a", NOT_TYPING),
        Action::new("review.next-change", NextChange)
            .heading(Heading::Move)
            .key("f7", TAB)
            .key("n", NOT_TYPING)
            .menu(Bar::File, "Next Change")
            .at(4, 0),
        Action::new("review.previous-change", PreviousChange)
            .heading(Heading::Move)
            .key("shift-f7", TAB)
            .key("p", NOT_TYPING)
            .menu(Bar::File, "Previous Change")
            .at(4, 1),
        Action::new("review.next-match", NextMatch)
            .heading(Heading::Find)
            .key("cmd-g", TAB)
            .menu(Bar::File, "Find Next")
            .at(2, 1),
        Action::new("review.previous-match", PreviousMatch)
            .heading(Heading::Find)
            .key("cmd-shift-g", TAB)
            .menu(Bar::File, "Find Previous")
            .at(2, 2),
        // Bare letters and arrows are typing while a field is active.
        Action::new("branches.previous-commit", PreviousCommit)
            .heading(Heading::Move)
            .key("up", LISTS)
            .key("k", NOT_TYPING),
        Action::new("branches.next-commit", NextCommit)
            .heading(Heading::Move)
            .key("down", LISTS)
            .key("j", NOT_TYPING),
        // A list's rows picked as in any Mac app (the owner, 2026-12-23): the run grows or shrinks by one.
        Action::new("shell.pick-up", ExtendUp)
            .heading(Heading::Move)
            .key("shift-up", LISTS)
            .key("shift-k", NOT_TYPING),
        Action::new("shell.pick-down", ExtendDown)
            .heading(Heading::Move)
            .key("shift-down", LISTS)
            .key("shift-j", NOT_TYPING),
        Action::new("shell.palette-up", PaletteUp)
            .heading(Heading::Move)
            .key("up", PALETTE),
        Action::new("shell.palette-down", PaletteDown)
            .heading(Heading::Move)
            .key("down", PALETTE),
        // Search everywhere (#52): one window, a tab per scope.
        Action::new("shell.search", SearchEverywhere)
            .heading(Heading::Find)
            .key("cmd-k", TAB),
        Action::new("shell.search-files", SearchFiles)
            .heading(Heading::Find)
            .key("cmd-p", TAB),
        Action::new("shell.search-commits", SearchCommits)
            .heading(Heading::Find)
            .key("cmd-shift-c", TAB),
        Action::new("shell.search-branches", SearchBranches)
            .heading(Heading::Find)
            .key("cmd-shift-b", TAB),
        Action::new("shell.search-requests", SearchRequests)
            .heading(Heading::Find)
            .key("cmd-shift-r", TAB),
        // On your own draft's Overview ⇧⌘R marks it ready (Design round 46, the owner's answer); anywhere else the key
        // goes on to Search requests. After it, so asked first.
        Action::new("requests.mark-ready", MarkReady)
            .heading(Heading::Requests)
            .words("Mark your request as ready")
            .icon("check")
            .order(at(48) + 1)
            .key("cmd-shift-r", TAB),
        // The row on screen in the menu, among its tab's or its group's (Design rounds 46 and 48).
        Action::new("shell.row-up", MoveRowUp)
            .heading(Heading::Move)
            .words("Move the open page up the menu")
            .icon("up")
            .order(at(48) + 2)
            .key("ctrl-alt-up", NOT_TYPING),
        Action::new("shell.row-down", MoveRowDown)
            .heading(Heading::Move)
            .words("Move the open page down the menu")
            .icon("down")
            .order(at(48) + 3)
            .key("ctrl-alt-down", NOT_TYPING),
        // The open page on screen to Pinned, or back under its tab (Design round 49).
        Action::new("shell.pin-page", PinPage)
            .heading(Heading::Move)
            .words("Pin to every project")
            .icon("pin")
            .order(at(48) + 4),
        // In a comment box ⌘⇧P previews the markdown.
        Action::new("shell.search-actions", SearchActions)
            .heading(Heading::Find)
            .key("cmd-shift-p", NO_CARET),
        Action::new("branches.compare", Compare)
            .words("Compare two refs…")
            .icon("layers")
            .order(at(5))
            .key("cmd-alt-c", TAB),
        // Android Studio's Copy Reference: the page on screen's link (#162).
        Action::new("shell.copy-link", CopyLink)
            .heading(Heading::Requests)
            .words("Copy link to this page")
            .icon("link")
            .here("Copy link")
            .order(at(6))
            .key("cmd-alt-shift-c", TAB),
        // The page as an address of Artoo's (`crate::address`), one with no page on the host too.
        Action::new("shell.copy-artoo-link", CopyArtooLink)
            .heading(Heading::Requests)
            .words("Copy Artoo link to this page")
            .icon("link")
            .here("Copy Artoo link")
            .order(at(6) + 1),
        // A toast's Undo from the keys (#191): a resolve, a deleted draft, toasts turned off.
        Action::new("shell.undo-toast", UndoToast)
            .words("Undo what the newest notification says")
            .icon("rotate-ccw")
            .order(at(15) + 1)
            .key("cmd-z", NOT_TYPING),
        // A toast's button from the keys (#198); a field with a caret keeps ⌥↵.
        Action::new("shell.open-toast", OpenToast)
            .words("Open the newest notification")
            .icon("bell")
            .order(at(15))
            .key("alt-enter", NO_CARET),
        // A focused link's keys (Design round 46): after the actions that share them, so asked first; with no link
        // focused the key goes on to those.
        Action::new("shell.link-browser", OpenLinkInBrowser)
            .heading(Heading::Requests)
            .words("Open the focused link in the browser")
            .icon("external")
            .order(at(15) + 2)
            .key("alt-enter", NO_CARET),
        Action::new("shell.link-copy", CopyFocusedLink)
            .heading(Heading::Requests)
            .words("Copy the focused link")
            .icon("link")
            .order(at(15) + 3)
            .key("cmd-shift-c", TAB),
        Action::new("shell.link-menu", LinkMenu)
            .heading(Heading::Requests)
            .words("Open the focused link's menu")
            .icon("link")
            .order(at(15) + 4)
            .key("shift-f10", NOT_TYPING)
            .key("menu", NOT_TYPING),
        // ⌘K shows its first key: ⌥D, as it always did.
        Action::new("review.cycle-mode", CycleMode)
            .heading(Heading::View)
            .words("Cycle lines, words, structural")
            .order(at(36))
            .key("alt-d", NOT_TYPING)
            .key("w", NOT_TYPING),
        Action::new("review.rendered", ToggleRendered)
            .heading(Heading::View)
            .words("Markdown files rendered, or their source")
            .order(at(37))
            .key("m", NOT_TYPING),
        Action::new("review.unified", ToggleUnified)
            .heading(Heading::View)
            .words("Toggle split / unified")
            .order(at(35))
            .key("alt-u", NOT_TYPING)
            .menu(Bar::View, "Unified Diff")
            .at(2, 0)
            .checked(|cx| front(cx).unified),
        Action::new("review.lines", SetLines)
            .heading(Heading::View)
            .menu(Bar::View, "Line Diff")
            .at(2, 1)
            .checked(|cx| front(cx).mode == DiffMode::Lines),
        Action::new("review.words", SetWords)
            .heading(Heading::View)
            .menu(Bar::View, "Word Diff")
            .at(2, 2)
            .checked(|cx| front(cx).mode == DiffMode::Words),
        Action::new("review.structural", SetStructural)
            .heading(Heading::View)
            .menu(Bar::View, "Structural Diff (difftastic)")
            .at(2, 3)
            .checked(|cx| front(cx).mode == DiffMode::Structural),
        Action::new("review.wrap", ToggleWrap)
            .heading(Heading::View)
            .words("Toggle wrap")
            .order(at(39))
            .key("alt-z", NOT_TYPING)
            .menu(Bar::View, "Wrap Long Lines")
            .at(3, 0)
            .checked(|cx| front(cx).wrap),
        Action::new("review.full-context", ToggleFullContext)
            .heading(Heading::View)
            .words("Toggle full file")
            .order(at(40))
            .key("alt-e", NOT_TYPING)
            .menu(Bar::View, "Show All Lines")
            .at(3, 1)
            .checked(|cx| front(cx).full_context),
        Action::new("review.whitespace", ToggleWhitespace)
            .heading(Heading::View)
            .words("Toggle ignore whitespace")
            .order(at(41))
            .key("alt-w", NOT_TYPING)
            .menu(Bar::View, "Hide Whitespace Changes")
            .at(3, 2)
            .checked(|cx| front(cx).ignore_whitespace),
        Action::new("review.comments", FoldComments)
            .heading(Heading::View)
            .words("Fold comments, or show them")
            .order(at(41))
            .key("alt-c", NOT_TYPING)
            .menu(Bar::View, "Fold Comments")
            .at(3, 4)
            .checked(|cx| front(cx).fold_comments),
        Action::new("review.one-file", ToggleOneFile)
            .heading(Heading::View)
            .words("All files in one scroll, or one file at a time")
            .order(at(42))
            .key("alt-a", NOT_TYPING)
            .menu(Bar::View, "One File at a Time")
            .at(3, 3)
            .checked(|cx| front(cx).one_file),
        Action::new("shell.tour-keys", TryKeys)
            .words("Try seeing every key")
            .order(at(44))
            .icon("keyboard"),
        Action::new("shell.tour-review", TryReview)
            .words("Try reviewing file by file")
            .order(at(44))
            .icon("eye"),
        Action::new("shell.tour-agent", TryAgent)
            .words("Try writing to your agent")
            .order(at(44))
            .icon("message"),
        Action::new("shell.tour-search", TrySearch)
            .words("Try finding anything")
            .order(at(44))
            .icon("search"),
        Action::new("shell.tour-next", TryNext)
            .words("Try going to the next request")
            .order(at(44))
            .icon("arrow-right"),
        Action::new("shell.tour-paste", TryPaste)
            .words("Try pasting a screenshot into a comment")
            .order(at(44))
            .icon("image"),
        Action::new("review.expand-all", ToggleExpandAll)
            .heading(Heading::View)
            .words("Expand all files, or collapse them all")
            .order(at(43))
            .key("alt-shift-a", NOT_TYPING),
        Action::new("review.rich-comments", ToggleRichComments)
            .heading(Heading::View)
            .words("Comments as markdown or raw text")
            .order(at(44))
            .key("alt-m", NOT_TYPING),
        Action::new("requests.leave", LeaveRequest)
            .heading(Heading::Requests)
            .words("Leave the merge request — back to your branch")
            .icon("back")
            .order(at(45)),
        Action::new("review.all-reviewed", ToggleAllReviewed)
            .heading(Heading::Requests)
            .words("Mark all files viewed, or unmark all")
            .icon("list-checks")
            .order(at(46))
            .key("alt-shift-v", NOT_TYPING),
        Action::new("requests.next", NextRequest)
            .heading(Heading::Move)
            .words("Next merge request not viewed yet")
            .icon("down")
            .here("Next merge request")
            .order(at(47))
            .key("alt-down", NOT_TYPING),
        Action::new("requests.previous", PreviousRequest)
            .heading(Heading::Move)
            .words("Previous merge request")
            .order(at(48))
            .key("alt-up", NOT_TYPING),
        // In ⌘K, the menus or a toast alone.
        Action::new("shell.switch", SwitchTo)
            .heading(Heading::Find)
            .words("Switch to a branch or a merge request…")
            .order(at(4)),
        Action::new("shell.pin-tab", PinTab)
            .words("Pin tab")
            .icon("pin")
            .order(at(7)),
        Action::new("shell.name-project", NameProject)
            .words("Name and colour this project…")
            .order(at(32)),
        Action::new("shell.set-up", SetUp)
            .words("Set up Artoo")
            .order(at(54))
            .menu(Bar::Help, "Set Up Artoo…")
            .at(0, 0),
        Action::new("requests.merge", MergeRequest)
            .heading(Heading::Requests)
            .words("Merge this merge request…")
            .icon("merge")
            .here("Merge…")
            .order(at(55)),
        // A merged request's bar (Design round 46, M4): a branch that undoes it, or makes it again on another.
        Action::new("requests.revert", RevertRequest)
            .heading(Heading::Requests)
            .words("Revert this merge request")
            .icon("rotate-ccw")
            .here("Revert")
            .order(at(55) + 1),
        Action::new("requests.cherry-pick", CherryPickRequest)
            .heading(Heading::Requests)
            .words("Cherry-pick this merge request onto a branch…")
            .icon("commit")
            .here("Cherry-pick…")
            .order(at(55) + 2),
        // A commit's page (Design round 89, B1): the same, made by GitLab, for the commit alone.
        Action::new("branches.revert-commit", RevertCommit)
            .words("Revert this commit")
            .icon("rotate-ccw")
            .here("Revert")
            .order(at(55) + 3),
        Action::new("branches.cherry-pick-commit", CherryPickCommit)
            .words("Cherry-pick this commit onto a branch…")
            .icon("commit")
            .here("Cherry-pick…")
            .order(at(55) + 4),
        // An open one you may edit (the owner, 2026-12-30).
        Action::new("requests.change-target", ChangeTarget)
            .heading(Heading::Requests)
            .words("Change the target branch\u{2026}")
            .icon("branch")
            .here("Change the target branch\u{2026}")
            .order(at(57) + 1),
        Action::new("requests.close", CloseRequest)
            .heading(Heading::Requests)
            .words("Close this merge request")
            .icon("x")
            .here("Close")
            .order(at(57) + 2),
        // The branch checked out (the owner, 2026-12-30).
        Action::new("branches.amend", AmendCommit)
            .words("Amend the last commit\u{2026}")
            .icon("pencil")
            .order(at(57) + 3),
        Action::new("branches.undo-commit", UndoCommit)
            .words("Undo the last commit, keep its changes")
            .icon("rotate-ccw")
            .order(at(57) + 4),
        Action::new("branches.stashes", ShowStashes)
            .words("Stashes\u{2026}")
            .icon("archive")
            .order(at(57) + 5),
        Action::new("branches.pull", PullBranch)
            .words("Pull, fast-forward only")
            .icon("arrow-down")
            .order(at(57) + 6),
        Action::new("shell.install-command", InstallCommand)
            .words("Install the artoo command for the terminal")
            .icon("terminal")
            .order(at(57) + 7),
        // GitLab's two rebases (#245), in Here while the request is behind.
        Action::new("requests.rebase", RebaseRequest)
            .heading(Heading::Requests)
            .words("Rebase this merge request")
            .icon("refresh")
            .here("Rebase")
            .order(at(56)),
        Action::new(
            "requests.rebase-without-pipeline",
            RebaseRequestWithoutPipeline,
        )
        .heading(Heading::Requests)
        .words("Rebase this merge request without pipeline")
        .icon("refresh")
        .here("Rebase without pipeline")
        .order(at(57)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_of_artoos_own_is_bound() {
        let own = own();
        let keys: usize = own.iter().map(|a| a.keys.len()).sum();
        assert_eq!(bindings(&own, str::to_owned).len(), keys);
        assert_eq!(bindings(&own, crate::platform::pc_keys).len(), keys);
    }

    #[test]
    fn artoos_own_are_offered_once() {
        let own = own();
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for a in &own {
            assert!(ids.insert(a.id), "{} twice", a.id);
            let name = artoo_shell_api::short(a.act.name());
            assert!(names.insert(name), "{name} twice");
        }
    }

    #[test]
    fn a_command_keeps_its_place_in_palette() {
        let own = own();
        let order = |id: &str| own.iter().find(|a| a.id == id).unwrap().order;
        // Settings last, as the closed list had it; the spaces, the features' now, first
        // (`the_spaces_are_their_owners_in_their_places`).
        assert!(order("requests.merge") < order("shell.settings"));
        // Before what the features offer.
        assert!(
            own.iter()
                .filter(|a| a.words.is_some())
                .all(|a| a.order < artoo_shell_api::LATER)
        );
    }

    #[test]
    fn a_command_is_listed_under_the_designs_heading() {
        use artoo_shell_api::Heading::{App, Comment, Find, Move, Requests, View};
        let own = own();
        let heading = |id: &str| own.iter().find(|a| a.id == id).unwrap().heading;
        // Settings → Keyboard as the design heads it (#193, `keysnav-keyboard`).
        for (id, h) in [
            ("review.next-change", Move),
            ("requests.next-thread", Move),
            ("shell.back", Move),
            ("requests.next", Move),
            ("review.comment-line", Comment),
            ("requests.reply", Comment),
            ("requests.resolve", Comment),
            ("requests.submit", Comment),
            ("review.find", Find),
            ("shell.search-files", Find),
            ("shell.search", Find),
            ("shell.fold-menu", View),
            ("review.unified", View),
            ("review.wrap", View),
            ("requests.create", Requests),
            ("requests.approve", Requests),
            ("review.mark-reviewed", Requests),
            ("shell.copy-link", Requests),
            ("shell.quit", App),
            ("shell.set-up", App),
        ] {
            assert_eq!(heading(id), h, "{id}");
        }
    }
}
