//! Background fetch: on for every repository until turned off for it. It runs `git fetch` through
//! `git::fetch` when the window gains focus and every few minutes; the auto-refresh then sees the
//! moved refs and marks new versions.

use super::px;
use super::{Workspace, format, theme};
use crate::storage;
use gpui::{ClickEvent, Context, Task, div, prelude::*};
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(300);
/// A focus gain fetches only when the last fetch is older than this.
const FOCUS_AFTER: i64 = 60;
/// A focus gain reads the open list (and, after it, the notifications) only when the last read is older than this.
const LIST_AFTER: Duration = Duration::from_secs(30);
/// While a window of the project is in front, the open list is read again this often.
const LIST_EVERY: Duration = Duration::from_secs(90);

/// The fetch mark's tooltip in two lines (Design round 97): what happened and when, then the address read.
struct FetchTip {
    said: gpui::SharedString,
    address: Option<gpui::SharedString>,
}

impl gpui::Render for FetchTip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        artoo_ui_kit::components::tooltip_box()
            .mt(px(6.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(div().text_color(theme::body()).child(self.said.clone()))
            .children(self.address.clone().map(|address| {
                div()
                    .font_family(theme::code_font())
                    .text_color(theme::muted())
                    .child(address)
            }))
    }
}

#[derive(Default)]
pub struct Fetch {
    pub enabled: bool,
    /// The remote's own name, as the bar says it (`origin`, `upstream`): the one the project's links read.
    remote: Option<String>,
    running: bool,
    /// Seconds since the epoch of the last successful fetch.
    last: Option<i64>,
    /// When the open list was last read by the refresh or a focus gain.
    list_at: Option<std::time::Instant>,
    /// No window of the project is in front: the refresh is not running.
    away: bool,
    /// The refresh of the open list every `LIST_EVERY`, alive only while a window is in front.
    refresh: Option<Task<()>>,
    error: Option<String>,
    task: Option<Task<()>>,
}

fn now() -> i64 {
    artoo_core::clock::now()
}

impl Workspace {
    /// Called when a repository opens: reads whether it is turned off and starts the timer.
    pub(super) fn start_fetching(&mut self, cx: &mut Context<Self>) {
        // A plain folder, or a repository with no remote, has nothing to fetch.
        let remote = (self.root.as_deref())
            .filter(|root| !self.plain && storage::fetch_enabled(root))
            .and_then(|root| crate::git::Repo::open(root).ok())
            .and_then(|r| r.web_remote_name());
        let enabled = remote.is_some();
        self.fetch = Fetch {
            enabled,
            remote,
            away: self.fetch.away,
            ..Fetch::default()
        };
        if enabled {
            self.fetch.task = Some(cx.spawn(async move |this, cx| {
                loop {
                    if this.update(cx, |this, cx| this.fetch_now(cx)).is_err() {
                        return;
                    }
                    cx.background_executor().timer(INTERVAL).await;
                }
            }));
        }
        cx.notify();
    }

    pub(super) fn set_fetch_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(root) = &self.root {
            storage::set_fetch_enabled(root, on);
        }
        self.start_fetching(cx);
    }

    /// The window came back to the front.
    pub(super) fn window_activated(&mut self, cx: &mut Context<Self>) {
        self.fetch.away = false;
        if self.fetch.list_at.is_none_or(|t| t.elapsed() > LIST_AFTER) {
            self.refresh_list(cx);
        }
        self.keep_refreshing(cx);
        if self.fetch.enabled && self.fetch.last.is_none_or(|t| now() - t > FOCUS_AFTER) {
            self.fetch_now(cx);
        }
    }

    /// The window left the front: the refresh stops until it comes back.
    pub(super) fn window_deactivated(&mut self) {
        self.fetch.away = true;
        self.fetch.refresh = None;
    }

    /// Reads the open list alone (not the project again); the notifications follow it (`Event::Listed`) and so
    /// read the fresh list. Without a list to read, the notifications alone.
    fn refresh_list(&mut self, cx: &mut Context<Self>) {
        self.fetch.list_at = Some(std::time::Instant::now());
        match self.requests_api() {
            Some(requests) if self.web.is_some() && requests.available(cx) => {
                if !requests.listing(cx) {
                    requests.read_list(cx);
                }
            }
            _ => self.load_notices(cx),
        }
    }

    /// Starts the refresh timer when a window is in front and none runs.
    pub(super) fn keep_refreshing(&mut self, cx: &mut Context<Self>) {
        if self.fetch.away || self.fetch.refresh.is_some() {
            return;
        }
        self.fetch.refresh = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LIST_EVERY).await;
                if this.update(cx, |this, cx| this.refresh_list(cx)).is_err() {
                    return;
                }
            }
        }));
    }

    pub(super) fn fetch_now(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if !self.fetch.enabled || self.fetch.running {
            return;
        }
        // A snapshot on the hosts' fixture asks no network: the fetch is done at once, at the snapshot's now (the
        // gallery's pictures read the same each run).
        if artoo_core::storage::snapshot_run() && std::env::var_os("ARTOO_MR_FIXTURE").is_some() {
            self.fetch.last = Some(now());
            self.fetch.error = None;
            cx.notify();
            return;
        }
        self.fetch.running = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::git::fetch::all(&root) })
                .await;
            this.update(cx, |this, cx| {
                this.fetch.running = false;
                match result {
                    Ok(()) => {
                        this.fetch.last = Some(now());
                        this.fetch.error = None;
                    }
                    Err(e) => this.fetch.error = Some(e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The fetch status's right click (#205): Retry, Stop fetching this repository.
    fn fetch_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let entries = vec![
            Entry::new("Retry", Act::new(|this, _, cx| this.fetch_now(cx))),
            Entry::new(
                "Stop fetching this repository",
                Act::new(|this, _, cx| this.set_fetch_enabled(false, cx)),
            ),
        ];
        self.open_menu(at, vec![entries], cx);
    }

    /// A snapshot's state of the fetch mark (`ARTOO_SNAPSHOT_VIEW=fetch-<state>`), no remote asked.
    #[cfg(feature = "snapshot")]
    pub(super) fn snapshot_fetch(&mut self, state: &str, cx: &mut Context<Self>) {
        self.fetch.enabled = true;
        self.fetch.remote = Some("origin".to_owned());
        self.fetch.running = state == "running";
        self.fetch.last = (state != "waiting").then(|| now() - 5 * 60);
        self.fetch.error = match state {
            "offline" => Some("Can't reach origin — the network is down".to_owned()),
            "failed" => Some("origin refused the key".to_owned()),
            _ => None,
        };
        cx.notify();
    }

    /// The title bar's glyph on the fetch (#202), Retry its own small button after a failure. Its tip: what happened and
    /// when — `Can't reach origin · fetched 14:32`, the remote by its own name; any other failure in git's words —, the
    /// address under it.
    pub(super) fn render_fetch(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if !self.fetch.enabled {
            return None;
        }
        let failed = self.fetch.error.as_deref();
        let remote = self.fetch.remote.as_deref().unwrap_or("the remote");
        let fetched = self
            .fetch
            .last
            .map(|t| format!("fetched {}", fetched_at(t)));
        let text = match (failed, self.fetch.running, self.fetch.last) {
            (Some(e), _, _) => {
                let head = if unreachable(e) {
                    // The remote git named, of several; else the project's.
                    let named = e
                        .strip_prefix("Can't reach ")
                        .and_then(|rest| rest.split_once(" — "))
                        .map(|(name, _)| name)
                        .filter(|name| *name != "the remote");
                    format!("Can't reach {}", named.unwrap_or(remote))
                } else {
                    // What git said, without what to do about it.
                    e.split_once(" — ")
                        .map_or(e, |(said, _)| said)
                        .trim_end_matches('.')
                        .to_owned()
                };
                match &fetched {
                    Some(f) => format!("{head} · {f}"),
                    None => head,
                }
            }
            (None, true, _) => match &fetched {
                Some(f) => format!("Fetching… · {f}"),
                None => "Fetching…".to_owned(),
            },
            (None, false, Some(t)) => format!("Fetched {}", format::ago(t)),
            (None, false, None) => "Fetch waiting".to_owned(),
        };
        // The glyph says it (the owner, 2026-12-22: an icon with a tooltip, not words in the bar); the hover says it in
        // words, the address under them.
        let glyph = match (failed, self.fetch.running, self.fetch.last) {
            (Some(e), _, _) if unreachable(e) => "cloud-off",
            (Some(_), _, _) => "triangle-alert",
            (None, true, _) => "refresh-cw",
            (None, false, Some(_)) => "cloud-check",
            (None, false, None) => "cloud",
        };
        let ink = match failed {
            Some(_) => theme::warning(),
            None => theme::muted(),
        };
        let said: gpui::SharedString = text.into();
        let address: Option<gpui::SharedString> = self.web.as_ref().map(|w| w.base.clone().into());
        let status = div()
            .id("fetch-status")
            .flex_none()
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(super::ROW_RADIUS))
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()))
            .tooltip_show_delay(super::hover::LONG)
            .tooltip(move |_, cx| {
                cx.new(|_| FetchTip {
                    said: said.clone(),
                    address: address.clone(),
                })
                .into()
            })
            .child(
                artoo_ui_kit::icons::icon(glyph)
                    .size(px(14.))
                    .text_color(ink),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.fetch_now(cx)))
            // Where fetching annoys you, it stops (#205).
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|this, ev: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.fetch_menu(ev.position, cx);
                }),
            );
        let retry = failed.map(|_| {
            div()
                .id("fetch-retry")
                .flex_none()
                .h(px(20.))
                .px(px(6.))
                .flex()
                .items_center()
                .rounded(px(5.))
                .border_1()
                .border_color(theme::island_border())
                .text_size(px(11.))
                .text_color(theme::text())
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()))
                .child("Retry")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.fetch_now(cx)))
        });
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(status)
                .children(retry)
                .into_any_element(),
        )
    }
}

/// A failure that is the remote not answering: the network, the VPN.
fn unreachable(error: &str) -> bool {
    error.contains("reach") || error.contains("did not answer")
}

/// When the last fetch was: its time today, else its date and time.
fn fetched_at(t: i64) -> String {
    if format::date(t) == format::date(now()) {
        format::clock(t)
    } else {
        format!("{} {}", format::date(t), format::clock(t))
    }
}
