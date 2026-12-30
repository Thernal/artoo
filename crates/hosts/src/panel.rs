//! The connect panel, a host without a token (#142, #156, `crate::connect`; Design round 98): the easiest way in this
//! computer has on one card, whose account it is and Continue; when it fails, why, and the next in its place. Every
//! other is under Other ways, ↑↓ between them. ↵ presses, ⌘V pastes a token, which connects by itself. The way picked is
//! remembered per host and the next run goes straight to it; Settings → Accounts (`crate::accounts`) has the same ways
//! under a host's row. A token Artoo made is renewed a few days before its end. A tab's panel, its service (`Connect`)
//! and its field (`INPUT`), shared with Settings' open host, are made with the tab's parts; the tab hands where it is
//! with each ask.

use crate::accounts::Accounts;
use crate::card::{self, Mark};
use crate::connect::{self, Known, NotHere, Refused, Via, Way};
use crate::git::WebRemote;
use crate::lift::Lift;
use artoo_hosts_api::Host;
use artoo_hosts_api::connect::{Connect, Here, INPUT, OnConnected};
use artoo_shell_api::{Frame, Input, Typed};
use artoo_ui_kit::components::{self, Kind, Size, button_with};
use artoo_ui_kit::input::{self, Area, Edit, Look};
use artoo_ui_kit::{controls, hover, icons, px, theme, tokens, words};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, ElementId, Entity, FontWeight,
    SharedString, Stateful, div, prelude::*,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// A tab's connect panel: where the tab is, as it last said, how connecting its host stands, the token typed.
pub(crate) struct Panel {
    frame: Rc<dyn Frame>,
    connecting: Connecting,
    root: Option<PathBuf>,
    web: Option<WebRemote>,
    host: Option<Arc<dyn Host>>,
    /// The token pasted, and its field: open since a way or the field was pressed, until it is left empty or a
    /// way connected.
    token: String,
    area: Area,
    typing: bool,
    /// The field has the tab's keyboard, as the tab last said.
    keyboard: bool,
    /// Drawn last in Settings: ↵ there presses no way of the panel's.
    in_settings: bool,
    /// The host refused the token in use (it ended, or was revoked): the ways are offered as if there were none.
    refused: bool,
    /// Its host is not the tab's repository's (`crate::lift`: github.com, wherever the tab is).
    apart: bool,
    /// Drawn in a dialog over the page: its own ground, no box in the box, and the keyboard its already.
    pub(crate) over: bool,
    /// What asking the host who the token is said (Test, a token pasted).
    check: Option<Result<String, String>>,
    testing: bool,
    /// What the tab is told when a way connected.
    pub(crate) done: Option<OnConnected>,
    /// A snapshot's token to make over SSH as soon as the tab says where it is (`ssh-make`).
    make: Option<&'static str>,
}

/// Where connecting the tab's host stands.
#[derive(Default)]
struct Connecting {
    /// Looking on this computer — the CLI, git, the IDEs — now.
    looking: bool,
    /// Asking the host who the SSH key is, now.
    asking: bool,
    /// Reading the token of the way picked before the requests (`borrow_token`), now.
    borrowing: bool,
    /// The scope a token is being made with over SSH, now.
    making: Option<&'static str>,
    /// The IDE account whose token is being read — macOS asking — now.
    copying: Option<String>,
    /// Signing in in the browser, now.
    signing: Option<Signing>,
    /// Why the last way did not connect.
    error: Option<String>,
    /// The ways (`row_key`) that did not connect: the next is suggested in their place.
    failed: Vec<String>,
    /// Other ways, opened or closed; as the place has it until then.
    open: Option<bool>,
    /// The focused row of the open list (↑↓).
    focus: usize,
    /// Settings: the SSH key picked, what its token may do chosen before it is made, and that.
    pick: Option<String>,
    pick_scope: Option<&'static str>,
    /// The SSH row was shown asking when the rest came in: a no keeps it in place, dimmed, so
    /// nothing moves under the pointer.
    ssh_in_place: bool,
}

/// A sign-in in the browser as the card says it; dropped, it is over.
struct Signing {
    /// The page the browser has open, once the host said it, and GitHub's code to type there.
    page: Option<String>,
    code: Option<String>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Signing {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// What looking found for a host this run: another tab of the host, or the project opened again,
/// does not look again.
#[derive(Clone, Default)]
struct Found {
    here: Option<connect::Looked>,
    ssh: Option<Result<Known, String>>,
}

fn found() -> &'static Mutex<HashMap<String, Found>> {
    static FOUND: OnceLock<Mutex<HashMap<String, Found>>> = OnceLock::new();
    FOUND.get_or_init(Default::default)
}

fn found_for(host: &str) -> Found {
    found()
        .lock()
        .ok()
        .and_then(|all| all.get(host).cloned())
        .unwrap_or_default()
}

fn keep(host: &str, change: impl FnOnce(&mut Found)) {
    if let Ok(mut all) = found().lock() {
        change(all.entry(host.to_owned()).or_default());
    }
}

/// Hosts whose token Artoo made was renewed (or tried) this run.
fn renewed() -> &'static Mutex<Vec<String>> {
    static RENEWED: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    RENEWED.get_or_init(Default::default)
}

/// What signing in to GitHub does while its limit is used up (Design round 103).
const LIFT: &str = "Sign in to lift GitHub's limit";
/// The dialog's width.
const DIALOG: f32 = 400.;

/// What a token made over SSH is named on the host.
fn token_name() -> String {
    format!("Artoo ({})", crate::platform::computer_name())
}

/// One row of the ways: a way, or the SSH key while it asks the host, or its no kept in place.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    Way(Way),
    Asking,
    Failed(String),
}

/// Made by hand on the host's page, then pasted: always there, last.
fn by_hand() -> Way {
    Way {
        via: Via::Hand,
        user: None,
        name: None,
        scopes: Vec::new(),
        write: true,
        expires: None,
    }
}

/// Signed in with in the browser, where Artoo has an application.
fn in_browser() -> Way {
    Way {
        via: Via::Web,
        ..by_hand()
    }
}

/// The scope a way is said by: `api` when it has it, else its first.
fn main_scope(scopes: &[String]) -> Option<&str> {
    scopes
        .iter()
        .find(|s| *s == "api")
        .or_else(|| scopes.first())
        .map(String::as_str)
}

/// What Settings remembers a row by while it is picked.
fn row_key(way: &Way) -> String {
    match &way.via {
        Via::Ide(account) => format!("ide:{}", account.id),
        via => via.key().to_owned(),
    }
}

/// Why a token was not copied from an IDE.
enum Uncopied {
    Unread(crate::ide::Unread),
    Refused(String),
}

impl Panel {
    /// The remote's URL as git has it, and where ssh reaches its host.
    fn ssh_of(&self) -> Option<(String, connect::Ssh)> {
        let remote = self.web.as_ref()?;
        if self.apart {
            let url = format!("https://{}/", crate::hosts::of(remote).host());
            let ssh = connect::Ssh::of(&url, remote);
            return Some((url, ssh));
        }
        let repo = crate::git::Repo::open(self.root.as_ref()?).ok()?;
        let url = repo.web_remote_url()?;
        let ssh = connect::Ssh::of(&url, remote);
        Some((url, ssh))
    }

    /// No token for the host (`load_requests`), or Settings → Merge requests opened: the ways in
    /// are looked for, once a run.
    ///
    /// The CLI, git and the IDEs in one look; the SSH key apart, as it takes longer.
    pub(crate) fn look_for_token(&mut self, cx: &mut Context<Self>) {
        let (Some(remote), Some(root)) = (self.web.clone(), self.root.clone()) else {
            return;
        };
        let web_host = crate::hosts::of(&remote);
        let Some((url, _)) = self.ssh_of() else {
            return;
        };
        let host = web_host.api_host();
        let known = found_for(&host);
        if known.here.is_none() && !self.connecting.looking {
            self.connecting.looking = true;
            let (remote, url, host) = (remote.clone(), url.clone(), host.clone());
            cx.spawn(async move |this, cx| {
                let github = remote.github;
                let looked = cx
                    .background_executor()
                    .spawn(async move { connect::look_here(&root, &url, &remote) })
                    .await;
                keep(&host, |f| f.here = Some(looked));
                this.update(cx, |this, cx| {
                    this.connecting.looking = false;
                    this.connecting.ssh_in_place = !github && found_for(&host).ssh.is_none();
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        if known.ssh.is_none() && !self.connecting.asking {
            self.connecting.asking = true;
            cx.spawn(async move |this, cx| {
                let said = cx
                    .background_executor()
                    .spawn(async move { connect::look_ssh(&url, &remote) })
                    .await;
                keep(&host, |f| f.ssh = Some(said));
                this.update(cx, |this, cx| {
                    this.connecting.asking = false;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// The way picked for the host borrows a token not read yet this run (`load_requests`): it is
    /// read, then the requests are.
    fn borrow_token(&mut self, cx: &mut Context<Self>) {
        let Some(remote) = self.web.clone() else {
            return;
        };
        if self.connecting.borrowing {
            return;
        }
        let root = self.root.clone().unwrap_or_else(|| ".".into());
        let url = self.ssh_of().map(|(url, _)| url).unwrap_or_default();
        self.connecting.borrowing = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .spawn(async move { connect::borrow(&root, &url, &remote) })
                .await;
            this.update(cx, |this, cx| {
                this.connecting.borrowing = false;
                this.tell(None, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The ways in to the tab's host, easiest first and by hand last, and those found that cannot
    /// be used; while the CLI, git and the IDEs are being looked in, by hand alone.
    fn ways(&self) -> Option<(Vec<Row>, Vec<NotHere>)> {
        let remote = self.web.as_ref()?;
        let web_host = self.host.clone()?;
        let host = web_host.host();
        let found = found_for(&web_host.api_host());
        let note = connect::note(&web_host.api_host());
        let (mut ways, mut not) = match &found.here {
            Some(here) => (here.ways.clone(), here.not_here.clone()),
            None => return Some((vec![Row::Way(by_hand())], Vec::new())),
        };
        // What the host lets SSH make: everything, or what it said.
        let may = |scope: &str| note.allowed.is_empty() || note.allowed.iter().any(|s| s == scope);
        let not_ssh = |why: String| NotHere { via: Via::Ssh, why };
        let mut in_place = None;
        match &found.ssh {
            None if !remote.github => in_place = Some(Row::Asking),
            Some(Ok(Known::GitLab(_))) if note.ssh_off => {
                not.push(not_ssh(format!("{host} does not make tokens over SSH")))
            }
            Some(Ok(Known::GitLab(_))) if !may("api") && !may("read_api") => not.push(not_ssh(
                format!("{host} makes no token Artoo can use over SSH"),
            )),
            Some(Ok(Known::GitLab(user))) => ways.push(Way {
                via: Via::Ssh,
                user: Some(user.clone()),
                name: None,
                scopes: vec![if may("api") { "api" } else { "read_api" }.to_owned()],
                write: may("api"),
                expires: None,
            }),
            Some(Err(why)) if self.connecting.ssh_in_place => {
                in_place = Some(Row::Failed(why.clone()))
            }
            Some(Err(why)) if !why.is_empty() => not.push(not_ssh(why.clone())),
            _ => {}
        }
        if crate::browser::app(remote).is_some() {
            ways.push(in_browser());
        }
        connect::order(&mut ways);
        let mut rows: Vec<Row> = ways.into_iter().map(Row::Way).collect();
        if let Some(row) = in_place {
            // The SSH key's place: after those there that write, before the browser and an IDE's.
            let at = rows
                .iter()
                .position(|r| matches!(r, Row::Way(w) if !w.write || matches!(w.via, Via::Web | Via::Ide(_))))
                .unwrap_or(rows.len());
            rows.insert(at, row);
        }
        rows.push(Row::Way(by_hand()));
        Some((rows, not))
    }

    /// The focused row, on a way.
    fn focused(&self, rows: &[Row]) -> usize {
        self.connecting.focus.min(rows.len().saturating_sub(1))
    }

    /// ↑ ↓ on the connect panel: the focus to the way before or after.
    fn step_way(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some((rows, _)) = self.ways().filter(|_| self.is_open()) else {
            return;
        };
        let at = self.focused(&rows);
        let next = if down {
            (at + 1..rows.len()).find(|&i| matches!(rows[i], Row::Way(_)))
        } else {
            (0..at).rev().find(|&i| matches!(rows[i], Row::Way(_)))
        };
        if let Some(next) = next {
            self.connecting.focus = next;
        }
        cx.notify();
    }

    /// ↵ on the connect panel with nothing pasted: the card's button, or the focused way's.
    fn press_way(&mut self, cx: &mut Context<Self>) {
        let way = if self.is_open() {
            self.ways()
                .and_then(|(rows, _)| match rows.get(self.focused(&rows)) {
                    Some(Row::Way(way)) => Some(way.clone()),
                    _ => None,
                })
        } else {
            self.suggested()
        };
        if let Some(way) = way.filter(|_| self.connecting.signing.is_none()) {
            self.take_way(way, None, cx);
        }
    }

    /// Whether every way is listed: as it was opened or closed, else while a token is in use in Settings.
    fn is_open(&self) -> bool {
        self.connecting.open.unwrap_or_else(|| {
            // A token that ended is none: the one way suggested, the others under Other ways.
            self.in_settings
                && !self.refused
                && self
                    .host
                    .as_ref()
                    .is_some_and(|h| h.token_source().is_some())
        })
    }

    /// The way the card offers: the easiest that has not failed; none while a better one is still looked for.
    fn suggested(&self) -> Option<Way> {
        if self.connecting.looking {
            return None;
        }
        let (rows, _) = self.ways()?;
        let failed = |way: &Way| self.connecting.failed.contains(&row_key(way));
        rows.into_iter()
            .find_map(|row| match row {
                Row::Way(way) => (!failed(&way)).then_some(Some(way)),
                Row::Asking => Some(None),
                Row::Failed(_) => None,
            })
            .flatten()
    }

    /// Other ways, or the card alone again.
    fn toggle_ways(&mut self, cx: &mut Context<Self>) {
        let open = !self.is_open();
        self.connecting.open = Some(open);
        self.connecting.pick = None;
        let suggested = self.suggested();
        self.connecting.focus = (self.ways())
            .and_then(|(rows, _)| {
                rows.iter()
                    .position(|r| matches!(r, Row::Way(w) if Some(w) == suggested.as_ref()))
            })
            .unwrap_or(0);
        cx.notify();
    }

    /// Why the last way did not connect.
    pub(crate) fn failed(&self) -> Option<String> {
        self.connecting.error.clone()
    }

    /// `way` did not connect, and why: the next is offered.
    fn fail(&mut self, way: String, why: String) {
        if !self.connecting.failed.contains(&way) {
            self.connecting.failed.push(way);
        }
        self.connecting.error = Some(why);
    }

    /// What a way's button does; `scope`, the SSH key's picked in Settings.
    fn take_way(&mut self, way: Way, scope: Option<&'static str>, cx: &mut Context<Self>) {
        match way.via {
            Via::Cli | Via::Git(_) => self.use_borrowed(way, cx),
            Via::Ssh => {
                // One in place of a token that ended may do what that one might, no more.
                let read_only = self.refused
                    && (self.host.as_ref())
                        .and_then(|h| connect::note(&h.api_host()).made)
                        .is_some_and(|made| made.scope == "read_api");
                let scope = scope.unwrap_or(match way.write && !read_only {
                    true => "api",
                    false => "read_api",
                });
                self.make_ssh_token(scope, cx)
            }
            Via::Web => self.sign_in(cx),
            Via::Ide(account) => self.copy_ide_token(account, cx),
            Via::Hand if !self.token.trim().is_empty() => self.submit(cx),
            Via::Hand => {
                if let Some(web_host) = &self.host {
                    cx.open_url(&web_host.token_page());
                }
                self.take_field(cx);
            }
        }
    }

    /// Use: the CLI's token or git's, where it is. The one saved for the host stops being used —
    /// Artoo's own revoked, another forgotten.
    fn use_borrowed(&mut self, way: Way, cx: &mut Context<Self>) {
        let Some(remote) = self.web.clone() else {
            return;
        };
        let web_host = crate::hosts::of(&remote);
        let host = web_host.api_host();
        self.connecting.error = None;
        let made = self.made_in_use().is_some();
        let saved = crate::tokens::saved(&host).is_some();
        let key = way.via.key();
        let said = format!(
            "{}{}{}",
            match &way.via {
                Via::Git(from) => capital(from),
                _ => connect::cli_name(remote.github).0.to_owned(),
            },
            main_scope(&way.scopes)
                .map(|s| format!(" · {s}"))
                .unwrap_or_default(),
            // The time left, as the design's toast says it: `30 days` (#230).
            way.expires
                .as_deref()
                .and_then(|d| connect::span_left(d, connect::today()))
                .map(|d| format!(" · {d}"))
                .unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let check_host = web_host.clone();
            cx.background_executor()
                .spawn(async move {
                    if made {
                        let _ = check_host.revoke_token();
                    }
                    if saved {
                        check_host.forget_token();
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                connect::set_note(&host, |n| {
                    n.way = Some(key.to_owned());
                    n.ide = None;
                    if made {
                        n.made = None;
                    }
                });
                this.connected(way.user, said, cx);
            })
            .ok();
        })
        .detach();
    }

    /// A way connected: the requests read, a toast saying with what (its button opens Settings).
    fn connected(&mut self, user: Option<String>, said: String, cx: &mut Context<Self>) {
        self.connecting.error = None;
        self.connecting.focus = 0;
        self.connecting.pick = None;
        self.connecting.pick_scope = None;
        self.connecting.open = None;
        self.connecting.failed.clear();
        self.check = user.as_ref().map(|u| Ok(format!("@{u}")));
        self.typing = false;
        // Two lines, the way's own on the second: `OnConnected`'s text splits at the line break.
        let text = match user {
            Some(user) => format!("Connected as @{user}\n{said}"),
            None => format!("Connected\n{said}"),
        };
        self.tell(Some(text), cx);
        cx.notify();
    }

    /// Signs in in the browser (`crate::browser`): its page opened, GitHub's code copied for it, the token it gives kept.
    pub(crate) fn sign_in(&mut self, cx: &mut Context<Self>) {
        let Some(remote) = self.web.clone() else {
            return;
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        self.connecting.error = None;
        self.connecting.signing = Some(Signing {
            page: None,
            code: None,
            cancelled: cancelled.clone(),
        });
        cx.notify();
        let host = crate::hosts::of(&remote);
        cx.spawn(async move |this, cx| {
            let at = remote.clone();
            let started = cx
                .background_executor()
                .spawn(async move { crate::browser::start(&at) })
                .await;
            let sign_in = match started {
                Ok(sign_in) => sign_in,
                Err(why) => {
                    return this
                        .update(cx, |this, cx| {
                            this.connecting.signing = None;
                            this.fail("web".to_owned(), why);
                            cx.notify();
                        })
                        .unwrap_or_default();
                }
            };
            this.update(cx, |this, cx| {
                if let Some(signing) = &mut this.connecting.signing
                    && !cancelled.load(Ordering::Relaxed)
                {
                    signing.page = Some(sign_in.page.clone());
                    signing.code = sign_in.code.clone();
                    if connect::fixture().is_none() {
                        if let Some(code) = &sign_in.code {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(code.clone()));
                        }
                        cx.open_url(&sign_in.page);
                    }
                    cx.notify();
                }
            })
            .ok();
            let (at, stop) = (host.clone(), cancelled.clone());
            let result = cx
                .background_executor()
                .spawn(async move {
                    let Some(signed) = sign_in.wait(&remote, &stop)? else {
                        return Ok(None);
                    };
                    let (_, user) = (at.whois_with(&signed.token)).map_err(|e| format!("{e:#}"))?;
                    at.save_token(&signed.token).map_err(|e| format!("{e:#}"))?;
                    if let Some(renew) = &signed.renew {
                        crate::tokens::save_renewal(&at.api_host(), renew)
                            .map_err(|e| format!("{e:#}"))?;
                    }
                    Ok::<_, String>(Some(user))
                })
                .await;
            this.update(cx, |this, cx| {
                // Cancelled, or another sign-in took its place: nothing to say.
                if cancelled.load(Ordering::Relaxed) {
                    return;
                }
                this.connecting.signing = None;
                match result {
                    Ok(Some(user)) => {
                        connect::set_note(&host.api_host(), |n| {
                            n.way = Some("web".to_owned());
                            n.ide = None;
                            n.made = None;
                        });
                        this.connected(Some(user), "Signed in in the browser".to_owned(), cx);
                    }
                    Ok(None) => {}
                    Err(why) => this.fail("web".to_owned(), why),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Copy…: the IDE's token read — macOS asks — checked with the host and kept as a pasted one.
    fn copy_ide_token(&mut self, account: crate::ide::Account, cx: &mut Context<Self>) {
        let Some(remote) = self.web.clone() else {
            return;
        };
        let web_host = crate::hosts::of(&remote);
        if self.connecting.copying.is_some() {
            return;
        }
        self.connecting.copying = Some(account.id.clone());
        self.connecting.error = None;
        cx.notify();
        let host = web_host.api_host();
        let made = self.made_in_use().is_some();
        cx.spawn(async move |this, cx| {
            let (check, read) = (remote.clone(), account.clone());
            let check_host = web_host.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let token = crate::ide::read(&read).map_err(Uncopied::Unread)?;
                    let access = connect::check(&check, &token).map_err(Uncopied::Refused)?;
                    if made {
                        let _ = check_host.revoke_token();
                    }
                    check_host
                        .save_token(&token)
                        .map_err(|e| Uncopied::Refused(format!("{e:#}")))?;
                    Ok(access)
                })
                .await;
            this.update(cx, |this, cx| {
                this.connecting.copying = None;
                let product = account.product.clone();
                match result {
                    Ok(access) => {
                        connect::set_note(&host, |n| {
                            n.way = Some("ide".to_owned());
                            n.ide = Some(product.clone());
                            if made {
                                n.made = None;
                            }
                        });
                        let scope = main_scope(&access.scopes)
                            .map(|s| format!(" · {s}"))
                            .unwrap_or_default();
                        let until = access
                            .expires
                            .map(|d| format!(" · until {d}"))
                            .unwrap_or_default();
                        this.connected(Some(access.user), format!("{product}{scope}{until}"), cx);
                    }
                    Err(Uncopied::Unread(crate::ide::Unread::OAuth)) => {
                        connect::set_note(&host, |n| {
                            if !n.oauth.contains(&account.id) {
                                n.oauth.push(account.id.clone());
                            }
                        });
                        // Under the rest from now on.
                        keep(&host, |f| {
                            if let Some(here) = &mut f.here {
                                here.ways.retain(
                                    |w| !matches!(&w.via, Via::Ide(a) if a.id == account.id),
                                );
                                here.not_here.push(NotHere {
                                    via: Via::Ide(account.clone()),
                                    why: connect::OAUTH.to_owned(),
                                });
                            }
                        });
                        this.connecting.error = Some(format!(
                            "{product} is signed in with OAuth, which lasts two hours"
                        ));
                    }
                    Err(Uncopied::Unread(crate::ide::Unread::Denied)) => {
                        this.fail(
                            format!("ide:{}", account.id),
                            format!("macOS did not let Artoo read {product}'s token"),
                        );
                    }
                    Err(Uncopied::Refused(why)) => {
                        let why = if why.ends_with("refused its token") {
                            format!("{product}'s token was refused")
                        } else {
                            format!("{product}'s token: {why}")
                        };
                        this.fail(format!("ide:{}", account.id), why);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Make a token (`api`) or Read only (`read_api`): made over SSH, kept as the host's token,
    /// and the requests read; refused, the panel says why and remembers what the host allows.
    fn make_ssh_token(&mut self, scope: &'static str, cx: &mut Context<Self>) {
        let Some(remote) = self.web.clone() else {
            return;
        };
        let web_host = crate::hosts::of(&remote);
        let Some((_, ssh)) = self.ssh_of() else {
            return;
        };
        if self.connecting.making.is_some() {
            return;
        }
        self.connecting.making = Some(scope);
        self.connecting.error = None;
        self.check = None;
        cx.notify();
        let host = web_host.api_host();
        let user = match found_for(&host).ssh {
            Some(Ok(Known::GitLab(user))) => Some(user),
            _ => None,
        };
        cx.spawn(async move |this, cx| {
            let check_host = web_host.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let name = token_name();
                    let before = connect::note(&host).made;
                    let made = connect::make(&ssh, &name, scope)?;
                    // One Artoo made before goes, as a renewed one's does; one pasted is yours.
                    if before.is_some_and(|m| check_host.token().is_some_and(|t| m.is(&t))) {
                        let _ = check_host.revoke_token();
                    }
                    check_host
                        .save_token(&made.token)
                        .map_err(|e| Refused::Other(format!("{e:#}")))?;
                    connect::set_note(&host, |n| {
                        n.way = Some("ssh".to_owned());
                        n.ide = None;
                        n.made = Some(connect::MadeNote::of(&made, &name, scope));
                    });
                    Ok(name)
                })
                .await;
            this.update(cx, |this, cx| {
                this.connecting.making = None;
                let host = web_host.api_host();
                match result {
                    Ok(name) => this.connected(
                        user,
                        format!("{name} · {scope} · {} days", connect::DAYS),
                        cx,
                    ),
                    Err(Refused::Off) => {
                        connect::set_note(&host, |n| n.ssh_off = true);
                        this.connecting.pick = None;
                        this.connecting.error =
                            Some("This host does not make tokens over SSH".to_owned());
                    }
                    Err(Refused::Scopes(allowed)) => {
                        let read = allowed.iter().any(|s| s == "read_api");
                        connect::set_note(&host, |n| n.allowed = allowed);
                        this.connecting.error = Some(if read {
                            "This host makes only read-only tokens over SSH".to_owned()
                        } else {
                            "This host makes no token Artoo can use over SSH".to_owned()
                        });
                    }
                    Err(Refused::Other(why)) => {
                        this.fail("ssh".to_owned(), format!("No token made: {why}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The token Artoo made, read with the requests (`load_requests`): a few days before its end,
    /// a new one over SSH with the same scope, the old one revoked — once a run, quietly; refused
    /// or unreachable, the next run tries again while the old one still works.
    fn renew_ssh_token(&mut self, cx: &mut Context<Self>) {
        let Some(remote) = self.web.clone() else {
            return;
        };
        let web_host = crate::hosts::of(&remote);
        let host = web_host.api_host();
        let Some(made) = self.made_in_use() else {
            return;
        };
        if !made.due(connect::today()) {
            return;
        }
        let Some((_, ssh)) = self.ssh_of() else {
            return;
        };
        match renewed().lock() {
            Ok(mut done) if !done.contains(&host) => done.push(host.clone()),
            _ => return,
        }
        cx.spawn(async move |this, cx| {
            let renewed = cx
                .background_executor()
                .spawn(async move {
                    let fresh = connect::make(&ssh, &made.name, &made.scope).ok()?;
                    // The old one goes with its own call, before the new one takes its place.
                    let _ = web_host.revoke_token();
                    web_host.save_token(&fresh.token).ok()?;
                    connect::set_note(&host, |n| {
                        n.made = Some(connect::MadeNote::of(&fresh, &made.name, &made.scope));
                    });
                    Some(fresh.expires)
                })
                .await;
            if renewed.is_some() {
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }

    /// The token Artoo made, while it is the one in use.
    fn made_in_use(&self) -> Option<connect::MadeNote> {
        let web_host = self.host.clone()?;
        let made = connect::note(&web_host.api_host()).made?;
        web_host
            .token_now()
            .is_some_and(|t| made.is(&t))
            .then_some(made)
    }

    /// A way's account as its card says it: the name the host gave it, for the same person in another way too, else
    /// `@user`.
    fn person(&self, way: &Way) -> String {
        let Some(user) = &way.user else {
            return String::new();
        };
        let named = self.ways().and_then(|(rows, _)| {
            rows.iter().find_map(|row| match row {
                Row::Way(w) if w.user.as_ref() == Some(user) => w.name.clone(),
                _ => None,
            })
        });
        named.unwrap_or_else(|| format!("@{user}"))
    }

    /// A row of the list as it reads: its glyph, its name, what is said of it.
    fn describe(&self, row: &Row, remote: &WebRemote) -> (&'static str, String, String) {
        let key = || "Your SSH key".to_owned();
        let way = match row {
            Row::Way(way) => way,
            Row::Asking => {
                let host = self.host.as_ref().map(|h| h.host()).unwrap_or_default();
                return ("key", key(), format!("Asking {host}…"));
            }
            Row::Failed(why) => return ("key", key(), capital(why)),
        };
        let who = way.user.as_ref().map(|u| format!("@{u}"));
        let read = |said: String| match way.write {
            true => said,
            false => format!("{said} · read only"),
        };
        match &way.via {
            Via::Cli => (
                "terminal",
                cli_word(remote).to_owned(),
                read(who.unwrap_or_else(|| "Signed in".to_owned())),
            ),
            Via::Git(from) => (
                "branch",
                capital(from),
                read(who.unwrap_or_else(|| "Git keeps its token".to_owned())),
            ),
            Via::Ssh => (
                "key",
                key(),
                read("Artoo makes the token and renews it itself".to_owned()),
            ),
            Via::Web => (
                "globe",
                format!("Sign in with {}", host_word(remote)),
                "In your browser".to_owned(),
            ),
            Via::Ide(account) => (
                "code",
                account.product.clone(),
                "Copies its token · macOS asks first".to_owned(),
            ),
            Via::Hand => (
                "external",
                format!("On {}'s page", host_word(remote)),
                "Make a token there, then paste it below".to_owned(),
            ),
        }
    }

    /// What a way's button says while it is at work.
    fn busy(&self, way: &Way) -> Option<&'static str> {
        match &way.via {
            Via::Ssh => self.connecting.making.map(|_| "Making a token…"),
            Via::Ide(a) => (self.connecting.copying.as_deref() == Some(a.id.as_str()))
                .then_some("macOS is asking…"),
            _ => None,
        }
    }

    /// A row's button.
    fn way_button(
        &self,
        id: impl Into<ElementId>,
        way: &Way,
        on: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kind = if on { Kind::Primary } else { Kind::Outlined };
        if let Some(busy) = self.busy(way) {
            return components::button_off(id, kind, Size::Row)
                .child(busy)
                .into_any_element();
        }
        let (glyph, label) = match way.via {
            Via::Hand => (Some("external"), "Open the page"),
            Via::Web => (None, "Sign in"),
            Via::Ssh => (None, "Make a token"),
            _ => (None, "Continue"),
        };
        let way = way.clone();
        button_with(id, kind, Size::Row, glyph, label)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                // Settings asks what the SSH key's token may do before it is made; one in place of a token that ended is
                // made at once, as the panel's is.
                if this.in_settings
                    && !this.refused
                    && way.via == Via::Ssh
                    && this.scopes().len() > 1
                {
                    this.connecting.pick = Some(row_key(&way));
                    this.connecting.pick_scope = None;
                    return cx.notify();
                }
                this.take_way(way.clone(), None, cx)
            }))
            .into_any_element()
    }

    /// The scopes the host lets the SSH key's token have, of those Artoo can use.
    fn scopes(&self) -> Vec<&'static str> {
        let host = self.host.as_ref().map(|h| h.api_host()).unwrap_or_default();
        let allowed = connect::note(&host).allowed;
        ["api", "read_api"]
            .into_iter()
            .filter(|s| allowed.is_empty() || allowed.iter().any(|a| a == s))
            .collect()
    }

    /// Why the way before is not offered: what the last one said, else a token found here that the host refused.
    fn reason(&self, remote: &WebRemote) -> Option<String> {
        self.connecting.error.clone().or_else(|| {
            let (_, not) = self.ways()?;
            not.iter()
                .filter(|n| n.why.ends_with("refused its token"))
                .find_map(|n| match n.via {
                    Via::Cli => Some(format!("The {}'s token was refused", cli_word(remote))),
                    Via::Git(from) => Some(format!("{}'s token was refused", capital(from))),
                    _ => None,
                })
        })
    }

    /// The card of the way suggested; while one is still looked for, that.
    fn suggested_card(&self, remote: &WebRemote, cx: &mut Context<Self>) -> AnyElement {
        let why = self.reason(remote).map(card::why);
        let Some(way) = self.suggested() else {
            return card::card().child(card::looking()).into_any_element();
        };
        let press = |way: Way| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.take_way(way.clone(), None, cx)
            })
        };
        let (mark, name, sub) = match &way.via {
            // The lone button needs no box round it.
            Via::Web => {
                let words = format!("Sign in with {}", host_word(remote));
                return div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(12.))
                    .children(why)
                    .child(
                        card::wide("connect-go", None, &words, false)
                            .w(px(280.))
                            .on_click(press(way.clone())),
                    )
                    .into_any_element();
            }
            Via::Hand => {
                return card::card()
                    .children(why)
                    .child(
                        card::wide("connect-go", Some("external"), "Make a token", false)
                            .on_click(press(way.clone())),
                    )
                    .child(self.labelled_field(cx))
                    .into_any_element();
            }
            _ => self.whose(&way, remote),
        };
        let busy = self.busy(&way);
        card::card()
            .children(why)
            .child(card::who(mark, name, sub))
            .child(
                card::wide(
                    "connect-go",
                    None,
                    busy.unwrap_or("Continue"),
                    busy.is_some(),
                )
                .when(busy.is_none(), |b| b.on_click(press(way))),
            )
            .into_any_element()
    }

    /// The token's field under its name, and what the host said of it.
    fn labelled_field(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(tokens::FONT_SIZE_SMALL))
                    .text_color(theme::muted())
                    .child("Token"),
            )
            .child(self.token_field(false, cx))
            .children(self.token_said())
    }

    /// Whose account `way` is, and where it was found.
    fn whose(&self, way: &Way, remote: &WebRemote) -> (Mark, String, String) {
        let name = self.person(way);
        let read = if way.write { "" } else { " · read only" };
        let (mark, sub) = match &way.via {
            Via::Cli => (
                Mark::Face(name.clone()),
                format!("Signed in to the {}{read}", cli_word(remote)),
            ),
            Via::Git(from) => (
                Mark::Face(name.clone()),
                format!("{} has a token{read}", capital(from)),
            ),
            Via::Ide(account) => (
                Mark::Glyph("code"),
                format!("With {}'s token · macOS asks first", account.product),
            ),
            _ => (
                Mark::Glyph("key"),
                format!("With your SSH key · makes a token{read}"),
            ),
        };
        (mark, name, sub)
    }

    /// The card while the browser has the sign-in: GitHub's code to type there, what is waited for, Cancel and the page
    /// again.
    pub(crate) fn signing_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let signing = self.connecting.signing.as_ref()?;
        let host = self.host.as_ref().map(|h| h.host()).unwrap_or_default();
        let code = signing.code.clone().map(|code| {
            let copy = code.clone();
            div()
                .h(px(56.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .rounded(px(tokens::RADIUS_MD))
                .bg(theme::overlay(4))
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child(code),
                )
                .child(
                    tipped(
                        components::icon_button("connect-copy", "check", Size::Inner),
                        "Copied: copy it again".to_owned(),
                    )
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
                    }),
                )
        });
        let waits = match (&signing.page, &signing.code) {
            (None, _) => format!("Asking {host}…"),
            (_, Some(_)) => format!("Enter the code on {host}"),
            _ => format!("Sign in on {host}"),
        };
        let page = signing.page.clone();
        Some(
            (match (self.in_settings, self.over) {
                (true, _) => card::plain(),
                (_, true) => div().w_full().flex().flex_col().gap(px(12.)),
                _ => card::card(),
            })
            .children(code)
            .child(card::waits(waits))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button_with("connect-cancel", Kind::Outlined, Size::Row, None, "Cancel")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.connecting.signing = None;
                                cx.notify();
                            })),
                    )
                    .children(page.map(|page| {
                        button_with(
                            "connect-again",
                            Kind::Outlined,
                            Size::Row,
                            Some("external"),
                            "Open again",
                        )
                        .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&page))
                    })),
            )
            .into_any_element(),
        )
    }

    /// The list of every way, those that cannot be used with why, the token's field at its foot; in Settings what is in
    /// use first, ticked. `all`, or only what is in use, else the way suggested.
    fn list(&self, remote: &WebRemote, all: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (rows, not) = self.ways()?;
        let source = (self.host.as_ref())
            .and_then(|h| h.token_source())
            .filter(|(_, from)| !self.refused || from.ends_with("variable"));
        let used = |way: &Way| self.in_settings && self.in_use(way);
        let suggested = self.suggested();
        let fixed = (source.as_ref()).is_some_and(|(_, from)| from.ends_with("variable"));
        let focus = self.focused(&rows);
        let plain = self.in_settings;
        let over = self.over;
        let line = |id: ElementId, mark, name, sub, off, first| match plain {
            true => card::plain_row(id, mark, name, sub, off),
            // The dialog's own sides are the list's.
            false => {
                (card::row(id, mark, name, sub, off, first)).when(over, |r| r.pl(px(0.)).pr(px(0.)))
            }
        };
        let mut list = if plain || over {
            card::plain_list()
        } else {
            card::list()
        };
        let mut first = true;
        if self.in_settings
            && let Some((name, what)) = self.own_in_use(&rows)
        {
            list = list.child(
                line(
                    "ways-own".into(),
                    Mark::Glyph("key"),
                    name,
                    what,
                    false,
                    true,
                )
                .child(in_use_mark("ways-in-use")),
            );
            first = false;
        }
        let mut hand = false;
        for (i, row) in rows.iter().enumerate() {
            let shown = all
                || match row {
                    Row::Way(way) if source.is_some() => used(way),
                    Row::Way(way) => suggested.as_ref() == Some(way),
                    _ => suggested.is_none() && source.is_none(),
                };
            if !shown {
                continue;
            }
            let (glyph, name, sub) = self.describe(row, remote);
            let way = match row {
                Row::Way(way) => Some(way),
                _ => None,
            };
            // Alone, an account found here is its face, as the card has it.
            let (mark, name, sub) = match way {
                Some(way) if !all && way.via == Via::Cli && source.is_none() => {
                    let name = self.person(way);
                    let sub = format!("Signed in to the {}", cli_word(remote));
                    (Mark::Face(name.clone()), name, sub)
                }
                _ => (Mark::Glyph(glyph), name, sub),
            };
            let on = match self.in_settings {
                true => source.is_none() && suggested.as_ref() == way,
                false => i == focus,
            };
            let button = way.and_then(|way| {
                if used(way) {
                    return Some(in_use_mark(("ways-used", i)).into_any_element());
                }
                (!fixed).then(|| self.way_button(("way", i), way, on, cx))
            });
            list = list.child(
                line(("way-row", i).into(), mark, name, sub, way.is_none(), first).children(button),
            );
            first = false;
            hand |= way.is_some_and(|w| w.via == Via::Hand);
        }
        if all {
            for n in not.iter().filter(|n| cloning_only(&n.why).is_none()) {
                let (glyph, name) = match &n.via {
                    Via::Cli => ("terminal", cli_word(remote).to_owned()),
                    Via::Git(from) => ("branch", capital(from)),
                    Via::Ide(account) => ("code", account.product.clone()),
                    _ => ("key", "Your SSH key".to_owned()),
                };
                let id = ElementId::from(SharedString::from(format!("not-here-{name}")));
                list = list.child(line(
                    id,
                    Mark::Glyph(glyph),
                    name,
                    capital(&n.why),
                    true,
                    first,
                ));
                first = false;
            }
        }
        if hand && !fixed {
            let (field, said) = (self.token_field(true, cx), self.token_said());
            list = list.child(match plain {
                true => card::plain_foot(field, said),
                false => card::foot(field, said).when(over, |f| f.px(px(0.)).pb(px(0.))),
            });
        }
        Some(list.into_any_element())
    }

    /// The connect panel of Merge requests and the Inbox: the way suggested on its card, or every one listed; signing
    /// in in the browser, that alone.
    fn render_ways(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(remote) = self.web.clone() else {
            return div().into_any_element();
        };
        // A long host is cut in its middle.
        let host = hover::name("connect-host", crate::hosts::of(&remote).host())
            .font_family(theme::code_font())
            .into_any_element();
        let title = words::say("Connect to see merge requests").into_owned();
        self.render_page("pull-request", title, host, card::TOP, cx)
    }

    /// The card in the place of a list GitHub's limit kept from being read, until `until` (Design round 103).
    pub(crate) fn render_limited(&self, until: i64, cx: &mut Context<Self>) -> AnyElement {
        let back = controls::back_at(until).into_any_element();
        // Under the list's bar, its head where it is on a page of its own.
        let top = card::TOP - card::BAR;
        self.render_page("triangle-alert", LIFT.to_owned(), back, top, cx)
    }

    /// Whether a token to paste is what the card asks for.
    pub(crate) fn asks_for_a_token(&self) -> bool {
        !self.is_open() && self.suggested().is_some_and(|w| w.via == Via::Hand)
    }

    /// The same as a dialog over the page: its title, whose account or the ways, and its buttons on the last row (Design
    /// round 103, A4). `cancel` closes it.
    pub(crate) fn render_dialog(
        &self,
        cancel: Rc<dyn Fn(&mut App)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(remote) = self.web.clone() else {
            return div().into_any_element();
        };
        if let Some(signing) = self.signing_card(cx) {
            return components::dialog_card(DIALOG)
                .child(components::dialog_title(format!(
                    "Sign in to {}",
                    host_word(&remote)
                )))
                .child(signing)
                .into_any_element();
        }
        let open = self.is_open();
        let way = self.suggested().filter(|_| !open);
        let why = self.reason(&remote).map(card::why);
        let body = match &way {
            _ if open => self.list(&remote, true, cx),
            None => Some(card::looking().into_any_element()),
            Some(way) => match way.via {
                Via::Web => None,
                Via::Hand => Some(self.labelled_field(cx).into_any_element()),
                _ => {
                    let (mark, name, sub) = self.whose(way, &remote);
                    Some(card::who(mark, name, sub).into_any_element())
                }
            },
        };
        let go = way.map(|way| {
            let (glyph, words) = match way.via {
                Via::Web => (None, format!("Sign in with {}", host_word(&remote))),
                Via::Hand => (Some("external"), "Make a token".to_owned()),
                _ => (None, "Continue".to_owned()),
            };
            match self.busy(&way) {
                Some(busy) => {
                    components::button_off("connect-go", Kind::Primary, Size::Row).child(busy)
                }
                None => button_with("connect-go", Kind::Primary, Size::Row, glyph, &words)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.take_way(way.clone(), None, cx)
                    })),
            }
        });
        components::dialog_card(DIALOG)
            .child(components::dialog_title(LIFT))
            .children(why)
            .children(body.map(|body| {
                div()
                    .id("connect-dialog-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body)
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        card::more(open).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_ways(cx)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        button_with("connect-close", Kind::Outlined, Size::Row, None, "Cancel")
                            .on_click(move |_: &ClickEvent, _, cx| cancel(cx)),
                    )
                    .children(go),
            )
            .into_any_element()
    }

    /// A page that asks to sign in: a glyph on its tile, a title and a line under it, then the card or every way.
    fn render_page(
        &self,
        glyph: &'static str,
        title: String,
        line: AnyElement,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(remote) = self.web.clone() else {
            return div().into_any_element();
        };
        let signing = self.signing_card(cx);
        let open = self.is_open() && signing.is_none();
        let title = match &signing {
            Some(_) => format!("Sign in to {}", host_word(&remote)),
            None => title,
        };
        let more = signing.is_none().then(|| {
            card::more(open)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_ways(cx)))
        });
        let body = match signing {
            Some(card) => card,
            None if open => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(self.reason(&remote).map(card::why))
                .children(self.list(&remote, true, cx))
                .into_any_element(),
            None => self.suggested_card(&remote, cx),
        };
        div()
            .id("connect-ways")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .px(px(24.))
            .pt(px(top))
            .pb(px(40.))
            .child(
                div()
                    .flex_none()
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(tokens::RADIUS_LG))
                    .bg(theme::overlay(6))
                    .child(icons::icon(glyph).size(px(20.)).text_color(theme::muted())),
            )
            .child(
                div()
                    .mt(px(14.))
                    .mb(px(4.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .mb(px(18.))
                    .max_w(px(card::LIST))
                    .w_full()
                    .flex()
                    .justify_center()
                    .text_size(px(12.5))
                    .text_color(theme::muted())
                    .child(line),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(if open { card::LIST } else { card::CARD }))
                    .child(body),
            )
            .children(more.map(|m| m.mt(px(12.))))
            .into_any_element()
    }

    /// What is in use for the host, when it is none of the ways listed: its name and what it is.
    fn own_in_use(&self, rows: &[Row]) -> Option<(String, String)> {
        let web_host = self.host.clone()?;
        let (_, from) = (web_host.token_source())
            .filter(|(_, from)| !self.refused || from.ends_with("variable"))?;
        let listed = rows
            .iter()
            .any(|r| matches!(r, Row::Way(w) if self.in_use(w)));
        if listed {
            return None;
        }
        let name = way_name(&web_host, from)?;
        let kept = "Kept in a file only you can read";
        let what = match from {
            "Settings" => match self.made_in_use() {
                Some(made) => match made.expires {
                    Some(day) => format!("“{}” · {} · until {day}", made.name, made.scope),
                    None => format!("“{}” · {}", made.name, made.scope),
                },
                None => kept.to_owned(),
            },
            from if from.ends_with("variable") => {
                "Set where Artoo started: used whatever is picked here".to_owned()
            }
            _ => "Read where it is".to_owned(),
        };
        Some((name, what))
    }

    /// Whether `way` is the one the host's token comes from now.
    fn in_use(&self, way: &Way) -> bool {
        if self.refused {
            return false;
        }
        let Some(web_host) = self.host.clone() else {
            return false;
        };
        let Some((_, from)) = web_host.token_source() else {
            return false;
        };
        let note = connect::note(&web_host.api_host());
        match &way.via {
            Via::Cli => from.contains("CLI"),
            Via::Git(at) => from == *at,
            Via::Ssh => self.made_in_use().is_some(),
            Via::Web => from == "Settings" && note.way.as_deref() == Some("web"),
            Via::Ide(account) => {
                from == "Settings"
                    && self.made_in_use().is_none()
                    && note.way.as_deref() == Some("ide")
                    && note.ide.as_deref() == Some(account.product.as_str())
            }
            Via::Hand => false,
        }
    }

    /// A host's open row in Settings → Accounts (#156): the way suggested as a row, or every one, what is in use ticked;
    /// the SSH key picked says what its token may do, its button and Cancel under it.
    pub(crate) fn render_ways_settings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let remote = self.web.clone()?;
        let source = self.host.as_ref()?.token_source();
        let fixed = source.is_some_and(|(_, from)| from.ends_with("variable"));
        if let Some(signing) = self.signing_card(cx) {
            return Some(signing);
        }
        let open = self.is_open();
        let picked = (self.connecting.pick.as_ref()).and_then(|_| {
            self.ways()?.0.into_iter().find_map(|r| match r {
                Row::Way(way) if way.via == Via::Ssh => Some(way),
                _ => None,
            })
        });
        let list = match &picked {
            Some(way) => Some(self.scope_row(&remote, way, cx)),
            None => self.list(&remote, open, cx),
        };
        let foot = picked.clone().map(|way| {
            let scope = self.connecting.pick_scope.unwrap_or("api");
            let busy = self.busy(&way);
            let make = match busy {
                Some(busy) => {
                    components::button_off("ways-go", Kind::Primary, Size::Row).child(busy)
                }
                None => button_with("ways-go", Kind::Primary, Size::Row, None, "Make a token")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.take_way(way.clone(), Some(scope), cx)
                    })),
            };
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .child(
                    button_with("ways-cancel", Kind::Outlined, Size::Row, None, "Cancel").on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.connecting.pick = None;
                            this.connecting.pick_scope = None;
                            cx.notify();
                        }),
                    ),
                )
                .child(make)
        });
        Some(
            div()
                .flex()
                .flex_col()
                // A token set where Artoo started is the one fact to say here (#202).
                .children(fixed.then(|| {
                    div()
                        .pl(px(card::UNDER))
                        .pr(px(16.))
                        .pb(px(8.))
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child("A token set where Artoo started is in use: the ways below wait until it is not.")
                }))
                .children(self.reason(&remote).map(|why| {
                    card::why(why).pl(px(card::UNDER)).pr(px(16.)).pb(px(8.))
                }))
                .children(list)
                .child(
                    div()
                        .pl(px(card::UNDER))
                        .pr(px(16.))
                        .pt(px(4.))
                        .pb(px(12.))
                        .flex()
                        .items_center()
                        .children(picked.is_none().then(|| {
                            card::more(open).on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_ways(cx)),
                            )
                        }))
                        .child(div().flex_1())
                        .children(foot),
                )
                .into_any_element(),
        )
    }

    /// The SSH key picked: what its token may do.
    fn scope_row(&self, remote: &WebRemote, way: &Way, cx: &mut Context<Self>) -> AnyElement {
        let (glyph, name, sub) = self.describe(&Row::Way(way.clone()), remote);
        let picked = self.connecting.pick_scope.unwrap_or("api");
        let chip = |id: &'static str, words: &'static str, scope: &'static str| {
            artoo_ui_kit::controls::chip(id, words, picked == scope).on_click(cx.listener(
                move |this: &mut Self, _: &ClickEvent, _, cx| {
                    this.connecting.pick_scope = Some(scope);
                    cx.notify();
                },
            ))
        };
        card::plain_list()
            .child(card::plain_row(
                "ways-ssh",
                Mark::Glyph(glyph),
                name,
                sub,
                false,
            ))
            .child(
                div()
                    .flex()
                    .pl(px(card::UNDER))
                    .pr(px(16.))
                    .pb(px(12.))
                    .child(
                        artoo_ui_kit::controls::group()
                            .child(chip("ways-api", "api · read and write", "api"))
                            .child(chip("ways-read", "read_api · read only", "read_api")),
                    ),
            )
            .into_any_element()
    }
}

/// The host's CLI, as a name.
pub(crate) fn cli_word(remote: &WebRemote) -> &'static str {
    match remote.github {
        true => "GitHub CLI",
        false => "GitLab CLI",
    }
}

/// What the host runs, as a name.
pub(crate) fn host_word(remote: &WebRemote) -> &'static str {
    match remote.github {
        true => "GitHub",
        false => "GitLab",
    }
}

/// What Settings says of a host with no token.
pub(crate) const NO_TOKEN: &str = "No token";

/// The scopes of a token refused for being for cloning only, as `connect::refused` says it.
fn cloning_only(why: &str) -> Option<&str> {
    why.strip_prefix("its token is for cloning only (")?
        .strip_suffix(')')
}

/// "git's credential helper" → "Git's credential helper", for a name that starts a row.
pub(crate) fn capital(text: &str) -> String {
    let text = text.strip_prefix("the ").unwrap_or(text);
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The tick of the host, or the way, in use.
pub(crate) fn in_use_mark(id: impl Into<ElementId>) -> Stateful<Div> {
    tipped(
        div().id(id).flex_none().flex().items_center().child(
            icons::icon("circle-check")
                .size(px(16.))
                .text_color(theme::added()),
        ),
        "In use".to_owned(),
    )
}

/// What the token from `from` (`Account::token_source`) is called: the way it came in.
pub(crate) fn way_name(host: &Arc<dyn Host>, from: &str) -> Option<String> {
    if from.contains("CLI") {
        return Some(connect::cli_name(host.remote().github).0.to_owned());
    }
    if from != "Settings" {
        return Some(capital(from));
    }
    let note = connect::note(&host.api_host());
    let made = note
        .made
        .is_some_and(|made| host.token_now().is_some_and(|t| made.is(&t)));
    Some(match (made, note.way.as_deref(), note.ide) {
        (true, _, _) => "Your SSH key's token".to_owned(),
        (false, Some("web"), _) => "Signed in in the browser".to_owned(),
        (false, Some("ide"), Some(product)) => format!("Copied from {product}"),
        _ => "A token you pasted".to_owned(),
    })
}

/// `button` with `tip` shown when hovered.
pub(crate) fn tipped(button: Stateful<Div>, tip: String) -> Stateful<Div> {
    let tip = SharedString::from(tip);
    button
        .tooltip_show_delay(artoo_ui_kit::hover::LONG)
        .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
}

impl Panel {
    pub(crate) fn new(frame: Rc<dyn Frame>) -> Self {
        Self {
            frame,
            connecting: Connecting::default(),
            root: None,
            web: None,
            host: None,
            token: String::new(),
            area: Area::default(),
            typing: false,
            keyboard: false,
            in_settings: false,
            refused: false,
            apart: false,
            over: false,
            check: None,
            testing: false,
            done: None,
            make: None,
        }
    }

    /// Where the tab is, as it says with each ask.
    pub(crate) fn at(&mut self, here: Here, cx: &mut Context<Self>) {
        if self.web != here.web {
            self.host = here.web.as_ref().map(crate::hosts::of);
        }
        self.root = here.root;
        self.web = here.web;
        self.keyboard = here.typing;
        if self.web.is_some()
            && let Some(scope) = self.make.take()
        {
            self.make_ssh_token(scope, cx);
        }
    }

    /// The panel of a host that is not the tab's.
    pub(crate) fn apart(frame: Rc<dyn Frame>) -> Self {
        Self {
            apart: true,
            ..Self::new(frame)
        }
    }

    /// The tab told a way connected (`OnConnected`), and those GitHub's limit kept waiting.
    fn tell(&self, said: Option<String>, cx: &mut App) {
        if let Some(host) = &self.host {
            // Signed in to on purpose: an account turned off in Settings is on again.
            if self.apart {
                connect::set_note(&host.api_host(), |n| n.disabled = false);
            }
            crate::team::signed_in(&host.api_host(), cx);
        }
        if let Some(done) = self.done.clone() {
            done(said, cx);
        }
    }

    /// Drawn in Settings, as a host's open row: ↵ there presses no way.
    pub(crate) fn in_settings(frame: Rc<dyn Frame>) -> Self {
        Self {
            in_settings: true,
            ..Self::new(frame)
        }
    }

    /// Whether the host refused the token in use, as its row in Settings knows it.
    pub(crate) fn set_refused(&mut self, refused: bool) {
        self.refused = refused;
    }

    /// A row opened again starts clean: nothing picked, pasted or said.
    pub(crate) fn reopen(&mut self) {
        self.connecting.pick = None;
        self.connecting.pick_scope = None;
        self.connecting.error = None;
        self.connecting.failed.clear();
        self.connecting.open = None;
        self.connecting.signing = None;
        self.check = None;
        self.token.clear();
        self.typing = false;
    }

    /// The way `row` picked, as a snapshot has it: over the list, open.
    pub(crate) fn pick(&mut self, row: &str) {
        self.connecting.pick = Some(row.to_owned());
    }

    /// Who the host said the token is, when a way or Test asked.
    pub(crate) fn who(&self) -> Option<&str> {
        self.check.as_ref()?.as_ref().ok().map(String::as_str)
    }

    /// The field given the keyboard: its ↑ ↓ ↵ walk the ways, ⌘V pastes a token.
    pub(crate) fn take_field(&mut self, cx: &mut Context<Self>) {
        self.typing = true;
        // A dialog has the keyboard while it is open.
        if !self.over {
            self.frame.take_keyboard(INPUT, cx);
        }
        cx.notify();
    }

    /// The token's field: dots for what is pasted, a press in it gives it the keyboard. A list's has its key and, on the
    /// panel, where it has the keyboard from the start (↑ ↓ walk the ways from it), its ring only while words are in it.
    fn token_field(&self, listed: bool, cx: &Context<Self>) -> Stateful<Div> {
        // A dialog has the keyboard all the while it is open.
        let active = self.over || (self.typing && self.keyboard);
        let look = Look {
            mask: true,
            ..Default::default()
        };
        let ring = active && (!listed || self.in_settings || !self.token.is_empty());
        let el = components::field_frame("token-field", ring, artoo_ui_kit::height::FIELD)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.take_field(cx)))
            .children(listed.then(|| icons::icon("key").size(px(14.)).text_color(theme::faint())))
            .child(self.area.field_look_of(
                &self.token,
                active,
                if listed {
                    "Paste a token"
                } else {
                    "Paste it here"
                },
                look,
                |p: &mut Panel| Some(&mut p.area),
                cx.entity().downgrade(),
            ));
        if self.over {
            return el;
        }
        artoo_shell_api::input_box(el, INPUT, &self.frame)
    }

    /// Under the field: asked of the host now, or why the token was not taken.
    fn token_said(&self) -> Option<AnyElement> {
        if self.testing {
            return Some(
                artoo_ui_kit::fresh::busy("token-checking", "Checking…").into_any_element(),
            );
        }
        match &self.check {
            Some(Err(why)) => Some(components::mistake(why.clone()).into_any_element()),
            _ => None,
        }
    }

    /// A key while the field has the keyboard: ↑ ↓ walk the ways, ↵ presses the one focused while nothing is
    /// pasted, else keeps the token; esc lets the keyboard go.
    pub(crate) fn key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> Typed {
        let panel = !self.in_settings;
        match key.key.as_str() {
            "up" | "down" if panel => {
                self.step_way(key.key == "down", cx);
                return Typed::Kept;
            }
            "enter" if panel && self.token.trim().is_empty() => {
                self.press_way(cx);
                return Typed::Kept;
            }
            _ => {}
        }
        let before = self.token.len();
        match input::edit(&mut self.token, &mut self.area.edit, key, cx) {
            Edit::Escape if self.connecting.signing.is_some() => self.connecting.signing = None,
            Edit::Escape => return Typed::Leave,
            Edit::Enter { .. } => self.submit(cx),
            Edit::Changed => {
                self.check = None;
                // The field is on the list, or on the card of a token made by hand: one shows what is typed.
                let by_hand = self.suggested().is_some_and(|w| w.via == Via::Hand);
                if !self.token.is_empty() && !by_hand && !self.is_open() {
                    self.toggle_ways(cx);
                }
                // A token pasted whole connects by itself.
                let token = self.token.trim();
                if token.len() >= before + 8 && !token.contains(char::is_whitespace) {
                    self.submit(cx);
                }
            }
            Edit::Selected | Edit::Ignored => {}
        }
        cx.notify();
        Typed::Kept
    }

    /// Keeps the token pasted, asks the host who it is, and tells the tab on success.
    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some(host) = self.host.clone() else {
            return;
        };
        let token = self.token.trim().to_owned();
        if token.len() < 8 || token.contains(char::is_whitespace) {
            self.check = Some(Err("That does not look like a token.".to_owned()));
            return cx.notify();
        }
        if let Err(e) = host.save_token(&token) {
            self.check = Some(Err(format!("{e:#}")));
            return cx.notify();
        }
        self.check = None;
        self.testing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let check = host.clone();
            let result = cx
                .background_executor()
                .spawn(async move { check.me() })
                .await;
            this.update(cx, |this, cx| {
                this.testing = false;
                match result {
                    Ok(who) => {
                        let host = host.api_host();
                        connect::set_note(&host, |n| {
                            n.way = Some("pasted".to_owned());
                            n.ide = None;
                        });
                        this.check = Some(Ok(who));
                        this.token.clear();
                        this.typing = false;
                        this.tell(None, cx);
                    }
                    Err(e) => {
                        host.forget_token();
                        this.check = Some(Err(format!("{e:#}")));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// A tab's panel as its service.
#[derive(Clone)]
struct Handle(Entity<Panel>, Fields, Entity<Lift>);

impl Connect for Handle {
    fn on_connected(&self, done: OnConnected, cx: &mut App) {
        self.0.update(cx, |p, _| p.done = Some(done));
    }

    fn look(&self, here: Here, cx: &mut App) {
        self.0.update(cx, |p, cx| {
            p.at(here, cx);
            p.look_for_token(cx)
        });
    }

    fn to_borrow(&self, web: &WebRemote) -> bool {
        connect::to_borrow(web)
    }

    fn borrow(&self, here: Here, cx: &mut App) {
        self.0.update(cx, |p, cx| {
            p.at(here, cx);
            p.borrow_token(cx)
        });
    }

    fn renew(&self, here: Here, cx: &mut App) {
        self.0.update(cx, |p, cx| {
            p.at(here, cx);
            p.renew_ssh_token(cx)
        });
    }

    fn limited(&self, until: i64, cx: &mut App) -> AnyElement {
        self.2.update(cx, |l, cx| l.page(until, &self.1, cx))
    }

    fn lift(&self, then: Rc<dyn Fn(&mut App)>, cx: &mut App) {
        self.2.update(cx, |l, cx| l.show(then, cx));
    }

    fn panel(&self, here: Here, cx: &mut App) -> AnyElement {
        self.1.drawn.set(Drawn::Tab);
        self.0.update(cx, |p, cx| {
            p.at(here, cx);
            p.render_ways(cx)
        })
    }

    fn take_keyboard(&self, cx: &mut App) {
        self.1.drawn.set(Drawn::Tab);
        self.0.update(cx, |p, cx| p.take_field(cx));
    }
}

/// Where the tab is, as the panel reads it: its repository, its remote, whether the panel's field types.
pub(crate) fn here(frame: &dyn Frame, cx: &mut App) -> Here {
    let places = frame.places(cx);
    Here {
        root: places.root,
        web: places.web,
        typing: frame.typing(cx) == Some(INPUT),
    }
}

/// Which of the panels with a token's field was drawn last: the field typed into.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Drawn {
    #[default]
    Tab,
    Settings,
    /// GitHub's, in the place of a list its limit kept from being read.
    Limit,
}

/// The panels the tab's one token field may type into: the connect panel's, Settings' open host's and GitHub's limit's.
#[derive(Clone)]
pub(crate) struct Fields {
    tab: gpui::WeakEntity<Panel>,
    /// Settings' open host, once a row has opened.
    pub(crate) open: Rc<RefCell<Option<Entity<Panel>>>>,
    limit: gpui::WeakEntity<Panel>,
    pub(crate) drawn: Rc<Cell<Drawn>>,
}

impl Fields {
    fn now(&self) -> Option<Entity<Panel>> {
        match self.drawn.get() {
            Drawn::Settings => self.open.borrow().clone(),
            Drawn::Tab => self.tab.upgrade(),
            Drawn::Limit => self.limit.upgrade(),
        }
    }
}

/// The panel's field as the tab's input.
fn input(fields: &Fields) -> Input {
    let (open, key, left, selected) = (
        fields.clone(),
        fields.clone(),
        fields.clone(),
        fields.clone(),
    );
    Input {
        id: INPUT,
        open: Rc::new(move |cx| open.now().is_some_and(|p| p.read(cx).typing)),
        key: Rc::new(move |event, _, cx| match key.now() {
            Some(p) => p.update(cx, |p, cx| p.key(&event.keystroke, cx)),
            None => Typed::Kept,
        }),
        left: Rc::new(move |cx| {
            if let Some(p) = left.now() {
                p.update(cx, |p, cx| {
                    if p.token.trim().is_empty() {
                        p.typing = false;
                        cx.notify();
                    }
                });
            }
        }),
        // A token is not copied out of its field.
        selected: Rc::new(move |_| selected.now().and(None)),
        caret: Rc::new(|_| true),
    }
}

/// Settings → Accounts' field (Add an account, a project's own token) as the tab's input. Whether it is open is noted
/// each time the accounts change: the tab asks it also while they draw (`Frame::typing`), when they cannot be read.
fn account_input(accounts: &Entity<Accounts>, cx: &mut App) -> Input {
    let open = Rc::new(Cell::new(accounts.read(cx).is_typing()));
    let noted = open.clone();
    cx.observe(accounts, move |a, cx| noted.set(a.read(cx).is_typing()))
        .detach();
    let (key, left) = (accounts.downgrade(), accounts.downgrade());
    Input {
        id: crate::accounts::INPUT,
        open: Rc::new(move |_| open.get()),
        key: Rc::new(move |event, _, cx| {
            key.update(cx, |a, cx| a.key(&event.keystroke, cx))
                .unwrap_or(Typed::Leave)
        }),
        left: Rc::new(move |cx| {
            left.update(cx, |a, cx| a.left(cx)).ok();
        }),
        // A token is not copied out of its field.
        selected: Rc::new(|_| None),
        caret: Rc::new(|_| true),
    }
}

/// A tab's panel: its service, its field, Settings → Accounts, and what a snapshot opens of them — a token made
/// over SSH (`ARTOO_SSH_FIXTURE`), the tab's host open in Settings, the SSH key picked there.
pub(crate) fn parts(frame: Rc<dyn Frame>, cx: &mut App) -> artoo_shell_api::Parts {
    let panel = cx.new(|_| Panel::new(frame.clone()));
    // Drawn inside the tab: a change draws the tab again.
    let redraw = frame.clone();
    cx.observe(&panel, move |_, cx| redraw.redraw(cx)).detach();
    let lift = cx.new(|cx| Lift::new(frame.clone(), panel.clone(), cx));
    let fields = Fields {
        tab: panel.downgrade(),
        open: Default::default(),
        limit: lift.read(cx).panel.downgrade(),
        drawn: Default::default(),
    };
    frame.services().set::<Rc<dyn Connect>>(Rc::new(Handle(
        panel.clone(),
        fields.clone(),
        lift.clone(),
    )));
    let accounts = cx.new(|_| Accounts::new(frame.clone(), panel.clone(), fields.clone()));
    let make = panel.downgrade();
    let account_input = account_input(&accounts, cx);
    let (open, pick, read) = (
        accounts.downgrade(),
        accounts.downgrade(),
        accounts.downgrade(),
    );
    artoo_shell_api::Parts {
        overlay: Some(crate::lift::overlay(&lift, cx)),
        // Settings → Accounts, in the section and as Settings' search shows it, live (#203): the hosts are read
        // again each time it opens.
        settings: vec![
            artoo_shell_api::settings::Rows::new(
                artoo_hosts_api::connect::SETTINGS,
                0,
                accounts.clone(),
            )
            .hit("Hosts and their tokens", accounts)
            .opened(move |cx| {
                read.update(cx, |a, cx| a.read_again(cx)).ok();
            }),
        ],
        inputs: vec![input(&fields), account_input],
        snapshots: vec![
            (
                "ssh-make",
                Rc::new(move |_, cx| {
                    make.update(cx, |p, _| p.make = Some("api")).ok();
                }),
            ),
            (
                "accounts-open",
                Rc::new(move |_, cx| {
                    open.update(cx, |a, cx| a.snapshot_open(None, cx)).ok();
                }),
            ),
            (
                "ways-settings",
                Rc::new(move |_, cx| {
                    pick.update(cx, |a, cx| a.snapshot_open(Some("ssh"), cx))
                        .ok();
                }),
            ),
        ],
        ..Default::default()
    }
}

#[cfg(test)]
mod cloning_tests {
    use super::cloning_only;

    #[test]
    fn a_token_for_cloning_only_names_its_scopes_and_other_reasons_none() {
        assert_eq!(
            cloning_only("its token is for cloning only (read_repository)"),
            Some("read_repository")
        );
        assert_eq!(cloning_only("gitlab.example.com refused its token"), None);
    }
}
