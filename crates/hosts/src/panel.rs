//! The connect panel, a host without a token (#142, #156, `crate::connect`): the ways in this computer offers, easiest
//! first, each with the account it signs in as and a button named for what it does — Use (the
//! CLI's token, git's), Make a token (the SSH key; read-only under ▾), Copy… (a JetBrains IDE's:
//! macOS asks first), Open (made by hand, then pasted). ↑↓ move the focus between them, ↵
//! presses the focused one's button, ⌘V pastes a token. The way picked is remembered per host and
//! the next run goes straight to it; Settings → Accounts (`crate::accounts`) lists the same ways to change it.
//! A token Artoo made is renewed a few days before its end. A tab's panel, its service (`Connect`) and its
//! field (`INPUT`), shared with Settings' open host, are made with the tab's parts; the tab hands where it is with each ask.

use crate::accounts::Accounts;
use crate::connect::{self, Known, NotHere, Refused, Via, Way};
use crate::git::WebRemote;
use artoo_hosts_api::Host;
use artoo_hosts_api::connect::{Connect, Here, INPUT, OnConnected};
use artoo_shell_api::{Frame, Input, Typed};
use artoo_ui_kit::discussion::{self, Kind};
use artoo_ui_kit::input::{self, Area, Edit, Look};
use artoo_ui_kit::{hover, icons, keys, px, theme, words};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, ElementId, Entity, FontWeight, SharedString,
    Stateful, div, prelude::*,
};
use gpui::{Div, Rgba};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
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
    /// Why the last way did not connect.
    error: Option<String>,
    /// The connect panel's focused row (↑↓).
    focus: usize,
    /// The SSH key's ▾ is open: Read only under it.
    read_menu: bool,
    /// Settings → Merge requests: the row picked (`row_key`), and the SSH key's scope picked there.
    pick: Option<String>,
    pick_scope: Option<&'static str>,
    /// The SSH row was shown asking when the rest came in: a no keeps it in place, dimmed, so
    /// nothing moves under the pointer.
    ssh_in_place: bool,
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
        scopes: Vec::new(),
        write: true,
        expires: None,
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
        connect::order(&mut ways);
        let mut rows: Vec<Row> = ways.into_iter().map(Row::Way).collect();
        if let Some(row) = in_place {
            // The SSH key's place: after those there that write, before an IDE's.
            let at = rows
                .iter()
                .position(|r| matches!(r, Row::Way(w) if !w.write || matches!(w.via, Via::Ide(_))))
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
        let Some((rows, _)) = self.ways() else {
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
            self.connecting.read_menu = false;
        }
        cx.notify();
    }

    /// ↵ on the connect panel with nothing pasted: the focused way's button.
    fn press_way(&mut self, cx: &mut Context<Self>) {
        let Some((rows, _)) = self.ways() else {
            return;
        };
        if let Some(Row::Way(way)) = rows.get(self.focused(&rows)).cloned() {
            self.take_way(way, None, cx);
        }
    }

    /// What a way's button does; `scope`, the SSH key's picked in Settings.
    fn take_way(&mut self, way: Way, scope: Option<&'static str>, cx: &mut Context<Self>) {
        self.connecting.read_menu = false;
        match way.via {
            Via::Cli | Via::Git(_) => self.use_borrowed(way, cx),
            Via::Ssh => {
                let scope = scope.unwrap_or(if way.write { "api" } else { "read_api" });
                self.make_ssh_token(scope, cx)
            }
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
                    check_host.save_token(&token)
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
                        this.connected(
                            Some(access.user),
                            format!("{product}{scope}{until}"),
                            cx,
                        );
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
                            "{product} is signed in with OAuth, whose token lasts two hours: Artoo does not copy it."
                        ));
                    }
                    Err(Uncopied::Unread(crate::ide::Unread::Denied)) => {
                        this.connecting.error =
                            Some(format!("macOS did not let Artoo read {product}’s token."));
                    }
                    Err(Uncopied::Refused(why)) => {
                        this.connecting.error = Some(format!("{product}’s token: {why}."));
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
                let at = web_host.host();
                match result {
                    Ok(name) => this.connected(
                        user,
                        format!("{name} · {scope} · {} days", connect::DAYS),
                        cx,
                    ),
                    Err(Refused::Off) => {
                        connect::set_note(&host, |n| n.ssh_off = true);
                        this.connecting.error = Some(format!(
                            "{at} does not make tokens over SSH: another way, or one made by hand."
                        ));
                    }
                    Err(Refused::Scopes(allowed)) => {
                        let read = allowed.iter().any(|s| s == "read_api");
                        connect::set_note(&host, |n| n.allowed = allowed);
                        this.connecting.error = Some(if read {
                            format!("{at} makes only read-only tokens over SSH.")
                        } else {
                            format!("{at} makes no token Artoo can use over SSH.")
                        });
                    }
                    Err(Refused::Other(why)) => {
                        this.connecting.error = Some(format!("No token made: {why}"));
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

    /// A row's icon, name, account and what it does, as the panel and Settings say them.
    fn describe(
        &self,
        row: &Row,
        remote: &WebRemote,
    ) -> (&'static str, String, Option<String>, String) {
        let host = self.host.as_ref().map(|h| h.host()).unwrap_or_default();
        let (cli, program) = connect::cli_name(remote.github);
        let way = match row {
            Row::Way(way) => way,
            Row::Asking => {
                return (
                    "key",
                    "Your SSH key".to_owned(),
                    None,
                    format!("asking {host}…"),
                );
            }
            Row::Failed(why) => return ("key", "Your SSH key".to_owned(), None, why.clone()),
        };
        let who = way.user.as_ref().map(|u| format!("@{u}"));
        match &way.via {
            Via::Cli => (
                "terminal",
                cli.to_owned(),
                who,
                format!("{program} is signed in · nothing is asked"),
            ),
            Via::Git(from) => (
                "branch",
                capital(from),
                who,
                "git keeps it · nothing is asked".to_owned(),
            ),
            Via::Ssh => {
                let what = match self.connecting.making {
                    Some(scope) => format!("making “{}” · {scope}…", token_name()),
                    None => format!(
                        "Makes “{}”, good for {} days; Artoo renews it",
                        token_name(),
                        connect::DAYS
                    ),
                };
                ("key", "Your SSH key".to_owned(), who, what)
            }
            Via::Ide(account) => {
                let what = if self.connecting.copying.as_deref() == Some(account.id.as_str()) {
                    "macOS is asking for your password — Allow is enough, it is read once"
                } else {
                    "copies its token once · asks for your Mac’s password"
                };
                ("code", account.product.clone(), who, what.to_owned())
            }
            Via::Hand => (
                "globe",
                "Make one on the host".to_owned(),
                None,
                if remote.github {
                    "opens the page with repo ticked; paste the token below".to_owned()
                } else {
                    "opens the page with the name and api filled in; paste the token below"
                        .to_owned()
                },
            ),
        }
    }

    /// A row's scope and how long it lasts, as the pair under its name.
    fn facts(&self, row: &Row) -> (Option<String>, Option<String>) {
        let Row::Way(way) = row else {
            return (None, None);
        };
        let scope = main_scope(&way.scopes).map(str::to_owned);
        let span = match (&way.expires, &way.via) {
            (Some(day), _) => Some(format!("until {day}")),
            (None, Via::Ssh) if self.connecting.making.is_some() => Some("making…".to_owned()),
            (None, Via::Ssh) => Some(format!("{} days", connect::DAYS)),
            _ => None,
        };
        let scope = scope
            .or_else(|| (way.via == Via::Ssh || way.via == Via::Hand).then(|| "api".to_owned()));
        (scope, span)
    }

    /// What a way sets off, said before it happens (Settings, a row picked).
    fn more(way: &Way, remote: &WebRemote, host: &str) -> String {
        let (_, program) = connect::cli_name(remote.github);
        match &way.via {
            Via::Cli => format!(
                "Artoo uses {program}’s token where it is and never copies it; signing out of {program} brings this back."
            ),
            Via::Git(from) => {
                format!("Artoo uses the token {from} keeps where it is and never copies it.")
            }
            Via::Ssh => format!(
                "A token of Artoo’s own, made by {host} over SSH: nothing to copy, and renewed before it ends."
            ),
            Via::Ide(account) => format!(
                "macOS asks once whether Artoo may read {0}’s token; it is kept as a pasted one. Changing it in {0} later does not change Artoo’s.",
                account.product
            ),
            Via::Hand => "The token is kept in a file only you can read.".to_owned(),
        }
    }

    /// A way's button: named for what it does, filled on the focused one — with ↵ where ↵
    /// presses it (`keyed`); nothing to press while it is busy.
    fn way_button(
        &self,
        id: impl Into<gpui::ElementId>,
        way: &Way,
        on: bool,
        keyed: bool,
        scope: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (label, busy) = match &way.via {
            Via::Cli | Via::Git(_) => ("Use", false),
            Via::Ssh => (
                if self.connecting.making.is_some() {
                    "Making…"
                } else {
                    "Make a token"
                },
                self.connecting.making.is_some(),
            ),
            Via::Ide(a) => (
                "Copy",
                self.connecting.copying.as_deref() == Some(a.id.as_str()),
            ),
            Via::Hand => ("Open", false),
        };
        let kind = if on && !busy {
            Kind::Primary(theme::accent())
        } else {
            Kind::Plain
        };
        let key = (on && keyed && !busy).then_some("↵");
        // Open goes to the host's page: its glyph before it, as The Design's 226 draws it.
        let button = match way.via {
            Via::Hand => discussion::icon_button(id, "external", label, key, None, kind, false),
            _ => discussion::button(id, label, key, kind),
        };
        if busy {
            return button.opacity(0.5);
        }
        let way = way.clone();
        button.on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| this.take_way(way.clone(), scope, cx)),
        )
    }

    /// The connect panel of Merge requests and the Inbox (`render_connect`): the ways in as rows,
    /// easiest first, each with its button; the keys; those found that cannot be used, with why.
    fn render_ways(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(remote) = self.web.clone() else {
            return div().into_any_element();
        };
        let web_host = crate::hosts::of(&remote);
        let Some((rows, not)) = self.ways() else {
            return div().into_any_element();
        };
        let host = web_host.host();
        let looking = self.connecting.looking || found_for(&web_host.api_host()).here.is_none();
        // The host alone once looked: the rows say what there is (the owner, 2026-12-22, of a line saying none).
        let line = if looking {
            format!("{host} · looking for the ways in…")
        } else {
            host.to_string()
        };
        let focus = self.focused(&rows);
        let can_read = {
            let note = connect::note(&web_host.api_host());
            note.allowed.is_empty() || note.allowed.iter().any(|s| s == "read_api")
        };
        let note = match (&self.check, self.testing) {
            (_, true) => Some(("Checking…".to_owned(), theme::muted())),
            (Some(Err(e)), _) => Some((e.clone(), theme::removed())),
            (Some(Ok(who)), _) => Some((format!("Connected as {who}"), theme::added())),
            _ => None,
        };
        let mut card = div()
            .w_full()
            .max_w(px(CARD))
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(theme::card())
            .border_1()
            .border_color(theme::island_border())
            .overflow_hidden();
        for (i, row) in rows.iter().enumerate() {
            let on = i == focus && matches!(row, Row::Way(_));
            let (icon, name, who, what) = self.describe(row, &remote);
            let facts = self.facts(row);
            let is_way = matches!(row, Row::Way(_));
            let dim = !is_way;
            let button: Option<AnyElement> = match row {
                Row::Way(way) if way.via == Via::Ssh && way.write && can_read => Some(
                    // One split button, its ▾ joined to it as the kit's are (the owner, 2026-11-26: a chevron on
                    // its own looked apart).
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(if on { 1. } else { 0. }))
                        .child(
                            self.way_button(("way", i), way, on, true, Some("api"), cx)
                                .rounded_r(px(0.)),
                        )
                        .child(tipped(
                            discussion::button(
                                "way-read-menu",
                                "",
                                None,
                                if on {
                                    Kind::Primary(theme::accent())
                                } else {
                                    Kind::Plain
                                },
                            )
                            .rounded_l(px(0.))
                            .px(px(6.))
                            .when(!on, |b| b.border_l_0())
                            // The chevron as the icons draw it, not a character.
                            .child(icons::icon("chevron-down").size(px(14.)).text_color(if on {
                                theme::base()
                            } else {
                                theme::muted()
                            }))
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.connecting.read_menu = !this.connecting.read_menu;
                                    cx.notify();
                                },
                            )),
                            "Read only — a read_api token: Artoo reads, never writes".to_owned(),
                        ))
                        .into_any_element(),
                ),
                Row::Way(way) => Some(
                    self.way_button(("way", i), way, on, true, None, cx)
                        .into_any_element(),
                ),
                Row::Asking => Some(
                    discussion::button(("way", i), "Make a token", None, Kind::Plain)
                        .opacity(0.5)
                        .into_any_element(),
                ),
                Row::Failed(_) => None,
            };
            card = card.when(i > 0, |c| {
                c.child(div().h(px(1.)).bg(theme::island_border()))
            });
            card = card.child(
                way_row(
                    ("way-row", i),
                    icon,
                    name,
                    who,
                    facts,
                    what,
                    is_way,
                    on,
                    dim,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.connecting.focus = i;
                    // ↑ ↓ ↵ walk the ways from the token's field: it has the keyboard again.
                    this.take_field(cx);
                }))
                .children(button),
            );
            if let Row::Way(way) = row {
                if way.via == Via::Ssh && self.connecting.read_menu {
                    card = card.child(
                        div().flex().justify_end().px(px(14.)).pb(px(10.)).child(
                            discussion::button(
                                "way-read",
                                "Make a read-only token (read_api)",
                                None,
                                Kind::Plain,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.connecting.read_menu = false;
                                    this.make_ssh_token("read_api", cx)
                                },
                            )),
                        ),
                    );
                }
                // Paste a token: a row of its own under the host's page (The Design's 226).
                if way.via == Via::Hand {
                    let field = self.token_field(cx);
                    card = card
                        .child(div().h(px(1.)).bg(theme::island_border()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .px(px(16.))
                                .py(px(12.))
                                .child(field)
                                .children(note.clone().map(|(text, color)| {
                                    div().text_size(px(12.)).text_color(color).child(text)
                                })),
                        );
                }
            }
        }
        let hint = |keys: Vec<&str>, say: &'static str| {
            keys::hint_row(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .children(
                        keys.into_iter()
                            .map(|k| keys::caps_shown(k, keys::On::Plain)),
                    )
                    .child(say),
            )
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .px(px(24.))
            // The Design's 226: the glyph on its tile, the title, the host in mono under it.
            .child(
                div()
                    .size(px(40.))
                    .mb(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(theme::overlay(6))
                    .child(
                        icons::icon("pull-request")
                            .size(px(20.))
                            .text_color(theme::muted()),
                    ),
            )
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::say("Connect to see merge requests").into_owned()),
            )
            .child(
                div()
                    .mt(px(-6.))
                    .mb(px(10.))
                    .text_size(px(13.))
                    .font_family(theme::code_font())
                    .text_color(theme::muted())
                    .max_w(px(CARD))
                    .w_full()
                    .flex()
                    .justify_center()
                    // A long host is cut in its middle.
                    .child(hover::name("connect-host", line)),
            )
            .child(card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(hint(vec!["↑", "↓"], "choose"))
                    .child(hint(vec!["↵"], "connect"))
                    .child(hint(vec!["⌘V"], "pastes a token")),
            )
            .children(self.connecting.error.clone().map(|e| {
                div()
                    .max_w(px(CARD))
                    .text_size(px(12.))
                    .text_color(theme::removed())
                    .child(e)
            }))
            .children(not_here(&not, &remote))
            .into_any_element()
    }

    /// What is in use for the host, when it is none of the ways listed: its name and what it is.
    fn own_in_use(&self, rows: &[Row]) -> Option<(String, String)> {
        let web_host = self.host.clone()?;
        let (_, from) = web_host.token_source()?;
        let listed = rows
            .iter()
            .any(|r| matches!(r, Row::Way(w) if self.in_use(w)));
        if listed {
            return None;
        }
        let name = way_name(&web_host, from)?;
        let kept = "kept in a file only you can read";
        let what = match from {
            "Settings" => match self.made_in_use() {
                Some(made) => match made.expires {
                    Some(day) => format!("“{}” · {} · until {day}", made.name, made.scope),
                    None => format!("“{}” · {}", made.name, made.scope),
                },
                None => kept.to_owned(),
            },
            from if from.ends_with("variable") => {
                "set where Artoo started: it is used whatever is picked here".to_owned()
            }
            _ => "read where it is".to_owned(),
        };
        Some((name, what))
    }

    /// Whether `way` is the one the host's token comes from now.
    fn in_use(&self, way: &Way) -> bool {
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
            Via::Ide(account) => {
                from == "Settings"
                    && self.made_in_use().is_none()
                    && note.way.as_deref() == Some("ide")
                    && note.ide.as_deref() == Some(account.product.as_str())
            }
            Via::Hand => false,
        }
    }

    /// A host's open row in Settings → Accounts (#156): its ways as a list to pick from, the one in use
    /// ticked; the picked one open with what it does, its button and Cancel.
    pub(crate) fn render_ways_settings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let remote = self.web.clone()?;
        let web_host = crate::hosts::of(&remote);
        let (rows, not) = self.ways()?;
        let host = web_host.host();
        let env = web_host
            .token_source()
            .is_some_and(|(_, f)| f.ends_with("variable"));
        let own = self.own_in_use(&rows);
        let note = connect::note(&web_host.api_host());
        let can_read = note.allowed.is_empty() || note.allowed.iter().any(|s| s == "read_api");
        let can_write = note.allowed.is_empty() || note.allowed.iter().any(|s| s == "api");
        let used_mark = || in_use_mark("ways-in-use");
        let mut card = div()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(theme::card())
            .border_1()
            .border_color(theme::island_border())
            .overflow_hidden();
        let has_own = own.is_some();
        if let Some((name, what)) = own {
            card = card.child(
                way_row(
                    "ways-own",
                    "key",
                    name,
                    None,
                    (None, None),
                    what,
                    false,
                    false,
                    false,
                )
                .child(used_mark()),
            );
        }
        let picked = self.connecting.pick.clone();
        let mut chosen: Option<Way> = None;
        let mut first = !has_own;
        for (i, row) in rows.iter().enumerate() {
            let (icon, name, who, what) = self.describe(row, &remote);
            let facts = self.facts(row);
            if !std::mem::take(&mut first) {
                card = card.child(div().h(px(1.)).bg(theme::island_border()));
            }
            let Row::Way(way) = row else {
                let row = way_row(
                    ("ways-row", i),
                    icon,
                    name,
                    who,
                    facts,
                    what,
                    false,
                    false,
                    true,
                );
                card = card.child(row);
                continue;
            };
            let key = row_key(way);
            let on = picked.as_deref() == Some(key.as_str());
            let used = self.in_use(way);
            if on && !used {
                chosen = Some(way.clone());
            }
            let pick = key.clone();
            card = card.child(
                way_row(
                    ("ways-row", i),
                    icon,
                    name,
                    who,
                    facts,
                    what,
                    true,
                    on,
                    false,
                )
                .when(!env && !used, |r| {
                    let pick = key.clone();
                    r.child(
                        div()
                            .id(("ways-use", i))
                            .flex_none()
                            .h(px(24.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .text_size(px(12.))
                            .text_color(theme::text())
                            .bg(if on {
                                theme::selected()
                            } else {
                                theme::hover()
                            })
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::selected()))
                            .child("Use")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.connecting.pick = Some(pick.clone());
                                this.connecting.pick_scope = None;
                                cx.notify();
                            })),
                    )
                })
                .when(!env, |r| {
                    r.cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.connecting.pick = Some(pick.clone());
                            this.connecting.pick_scope = None;
                            cx.notify();
                        }))
                })
                .when(used, |r| r.child(used_mark())),
            );
            if on && !used {
                let scopes = (way.via == Via::Ssh && can_write && can_read).then(|| {
                    let scope = self.connecting.pick_scope.unwrap_or("api");
                    div().flex().child(
                        artoo_ui_kit::controls::group()
                            .child(
                                artoo_ui_kit::controls::chip(
                                    "ways-api",
                                    "api · read and write",
                                    scope == "api",
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.connecting.pick_scope = Some("api");
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                artoo_ui_kit::controls::chip(
                                    "ways-read",
                                    "read_api · read only",
                                    scope == "read_api",
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.connecting.pick_scope = Some("read_api");
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                });
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .pl(px(70.))
                        .pr(px(14.))
                        .pb(px(12.))
                        .bg(theme::hover())
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(Self::more(way, &remote, &host)),
                        )
                        .children(scopes)
                        .when(way.via == Via::Hand, |d| d.child(self.token_field(cx))),
                );
            }
        }
        let go = chosen.map(|way| {
            let leaves = match web_host.token_source().map(|(_, f)| f) {
                Some(f) if f.contains("CLI") => {
                    let (_, program) = connect::cli_name(remote.github);
                    format!("{program} keeps its token; Artoo stops using it.")
                }
                Some("Settings") if self.made_in_use().is_some() => {
                    "The token Artoo made is revoked.".to_owned()
                }
                Some("Settings") => "The token kept now is forgotten.".to_owned(),
                _ => String::new(),
            };
            let scope = (way.via == Via::Ssh).then(|| {
                self.connecting
                    .pick_scope
                    .unwrap_or(if can_write { "api" } else { "read_api" })
            });
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(leaves),
                )
                .child(
                    discussion::button("ways-cancel", "Cancel", None, Kind::Quiet).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.connecting.pick = None;
                            this.connecting.pick_scope = None;
                            cx.notify();
                        }),
                    ),
                )
                .child(self.way_button("ways-go", &way, true, false, scope, cx))
        });
        // No token is said on the host's own row.
        let status = self.ways_status().filter(|(text, _)| text != NO_TOKEN);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                // A token set where Artoo started is the one fact to say here (#202).
                .children(env.then(|| {
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child("A token set where Artoo started is in use: the ways below wait until it is not.")
                }))
                .child(card)
                .children(go)
                .children(status.map(|(text, color)| {
                    div().text_size(px(12.)).text_color(color).child(text)
                }))
                .children(not_here(&not, &remote))
                .into_any_element(),
        )
    }

    /// The line under Settings' ways: being made or copied, why not, or what a test said.
    fn ways_status(&self) -> Option<(String, Rgba)> {
        let web_host = self.host.clone()?;
        if self.connecting.making.is_some() {
            return Some((
                "Making a token with your SSH key…".to_owned(),
                theme::muted(),
            ));
        }
        if let Some(e) = &self.connecting.error {
            return Some((e.clone(), theme::removed()));
        }
        match (&self.check, web_host.token_source()) {
            (Some(Ok(who)), _) => Some((format!("Connected as {who}"), theme::added())),
            (Some(Err(e)), _) => Some((e.clone(), theme::removed())),
            (None, None) => Some((NO_TOKEN.to_owned(), theme::attention_text())),
            (None, Some(_)) => None,
        }
    }
}

/// What Settings says of a host with no token.
pub(crate) const NO_TOKEN: &str = "No token";

/// The ways found that cannot be used, each with why.
fn not_here(not: &[NotHere], remote: &WebRemote) -> Option<AnyElement> {
    // A token for cloning only is not said at all: it can do nothing here (the owner, 2026-11-26).
    let not: Vec<&NotHere> = (not.iter())
        .filter(|n| cloning_only(&n.why).is_none())
        .collect();
    (!not.is_empty()).then(|| {
        let (cli, _) = connect::cli_name(remote.github);
        div()
            .w_full()
            .max_w(px(CARD))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(not.iter().map(|n| {
                let why = n.why.clone();
                let (icon, name) = match &n.via {
                    Via::Cli => ("terminal", cli.to_owned()),
                    Via::Git(from) => ("branch", capital(from)),
                    Via::Ssh => ("key", "Your SSH key".to_owned()),
                    Via::Ide(account) => ("code", account.product.clone()),
                    Via::Hand => ("external", String::new()),
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .id(SharedString::from(format!("not-here-{name}")))
                    .child(icons::icon(icon).size(px(14.)).text_color(theme::faint()))
                    .child(name)
                    .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                    .tooltip({
                        let why = SharedString::from(why);
                        move |_, cx| cx.new(|_| hover::TipOwned(why.clone())).into()
                    })
            }))
            .into_any_element()
    })
}

/// The scopes of a token refused for being for cloning only, as `connect::refused` says it.
fn cloning_only(why: &str) -> Option<&str> {
    why.strip_prefix("its token is for cloning only (")?
        .strip_suffix(')')
}

/// A token's scope in a pill.
fn scope_pill(scope: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .bg(theme::overlay(6))
        .font_family(theme::code_font())
        .text_size(px(11.))
        .text_color(theme::muted())
        .child(scope.into())
}

/// The connect card's width (The Design's 226).
const CARD: f32 = 600.;

/// "git's credential helper" → "Git's credential helper", for a name that starts a row.
pub(crate) fn capital(text: &str) -> String {
    let text = text.strip_prefix("the ").unwrap_or(text);
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A way's row: its icon, the name with whose it is, then the scope
/// and how long it lasts as a quiet pair; what it does is its tooltip (a row that is no way says it as its
/// line). The caller adds what goes at its end.
#[allow(clippy::too_many_arguments)]
fn way_row(
    id: impl Into<ElementId>,
    icon: &'static str,
    name: String,
    who: Option<String>,
    (scope, span): (Option<String>, Option<String>),
    what: String,
    is_way: bool,
    on: bool,
    dim: bool,
) -> Stateful<Div> {
    let tip = SharedString::from(what.clone());
    // The Design's 226: one line — the name, whose it is, its scope and how long it lasts as pills —; the one picked
    // lit, an accent bar at its start.
    let row = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(48.))
        .pr(px(16.))
        .pl(px(if on { 14. } else { 16. }))
        .py(px(8.))
        .when(on, |r| {
            r.bg(theme::hover())
                .border_l_2()
                .border_color(theme::accent())
        })
        .when(dim, |r| r.opacity(0.6))
        .child(
            div()
                .flex_none()
                .size(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .bg(theme::overlay(6))
                .child(icons::icon(icon).size(px(14.)).text_color(theme::muted())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .text_size(px(13.))
                        // The way's name whole; whose it is gives way first.
                        .child(div().flex_none().text_color(theme::text()).child(name))
                        .children(who.map(|w| {
                            hover::cut("who", w)
                                .min_w_0()
                                .flex_shrink(1.)
                                .text_color(theme::muted())
                        }))
                        .when(is_way, |line| {
                            line.children(scope.map(scope_pill))
                                .children(span.map(scope_pill))
                        }),
                )
                .when(!is_way, |d| {
                    d.child(
                        hover::cut("what", what)
                            .text_size(px(12.))
                            .text_color(theme::muted()),
                    )
                }),
        );
    if is_way {
        row.tooltip_show_delay(artoo_ui_kit::hover::LONG)
            .tooltip(move |_, cx| cx.new(|_| hover::TipOwned(tip.clone())).into())
    } else {
        row
    }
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
        (true, _, _) => "Your SSH key’s token".to_owned(),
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

    /// The tab told a way connected (`OnConnected`).
    fn tell(&self, said: Option<String>, cx: &mut App) {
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

    /// A row opened again starts clean: nothing picked, pasted or said.
    pub(crate) fn reopen(&mut self) {
        self.connecting.pick = None;
        self.connecting.pick_scope = None;
        self.connecting.error = None;
        self.check = None;
        self.token.clear();
        self.typing = false;
    }

    pub(crate) fn pick(&mut self, row: &str) {
        self.connecting.pick = Some(row.to_owned());
    }

    /// Who the host said the token is, when a way or Test asked.
    pub(crate) fn who(&self) -> Option<&str> {
        self.check.as_ref()?.as_ref().ok().map(String::as_str)
    }

    /// The field given the keyboard: its ↑ ↓ ↵ walk the ways, ⌘V pastes a token.
    fn take_field(&mut self, cx: &mut Context<Self>) {
        self.typing = true;
        self.frame.take_keyboard(INPUT, cx);
        cx.notify();
    }

    /// The token's field: dots for what is pasted, a press in it gives it the keyboard.
    fn token_field(&self, cx: &Context<Self>) -> Stateful<Div> {
        let active = self.typing && self.keyboard;
        let look = Look {
            mask: true,
            ..Default::default()
        };
        let el = div()
            .id("token-field")
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .h(px(artoo_ui_kit::height::FIELD))
            .rounded(px(artoo_ui_kit::ROW_RADIUS))
            // A hairline as The Design's 226 has it; the ring while words are in it (the panel's field has the
            // keyboard from the start, for ⌘V, and ↑ ↓ walk the ways from it).
            .border_1()
            .border_color(if active && (self.in_settings || !self.token.is_empty()) {
                theme::focus()
            } else {
                theme::island_border()
            })
            .bg(theme::overlay(2))
            .cursor_text()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.take_field(cx)))
            .child(icons::icon("key").size(px(14.)).text_color(theme::faint()))
            .child(self.area.field_look_of(
                &self.token,
                active,
                "Paste a token",
                look,
                |p: &mut Panel| Some(&mut p.area),
                cx.entity().downgrade(),
            ));
        artoo_shell_api::input_box(el, INPUT, &self.frame)
    }

    /// A key while the field has the keyboard: ↑ ↓ walk the ways, ↵ presses the one focused while nothing is
    /// pasted, else keeps the token; esc lets the keyboard go.
    fn key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> Typed {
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
        match input::edit(&mut self.token, &mut self.area.edit, key, cx) {
            Edit::Escape => return Typed::Leave,
            Edit::Enter { .. } => self.submit(cx),
            Edit::Changed | Edit::Selected | Edit::Ignored => {}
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
struct Handle(Entity<Panel>, Fields);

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

    fn panel(&self, here: Here, cx: &mut App) -> AnyElement {
        self.1.settings_drawn.set(false);
        self.0.update(cx, |p, cx| {
            p.at(here, cx);
            p.render_ways(cx)
        })
    }

    fn take_keyboard(&self, cx: &mut App) {
        self.1.settings_drawn.set(false);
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

/// The panels the tab's one token field may type into: the connect panel's and Settings' open host's.
#[derive(Clone)]
pub(crate) struct Fields {
    tab: gpui::WeakEntity<Panel>,
    /// Settings' open host, once a row has opened.
    pub(crate) open: Rc<RefCell<Option<Entity<Panel>>>>,
    /// Which was drawn last.
    pub(crate) settings_drawn: Rc<Cell<bool>>,
}

impl Fields {
    fn now(&self) -> Option<Entity<Panel>> {
        if self.settings_drawn.get() {
            self.open.borrow().clone()
        } else {
            self.tab.upgrade()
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
    let fields = Fields {
        tab: panel.downgrade(),
        open: Default::default(),
        settings_drawn: Default::default(),
    };
    frame
        .services()
        .set::<Rc<dyn Connect>>(Rc::new(Handle(panel.clone(), fields.clone())));
    let accounts = cx.new(|_| Accounts::new(frame.clone(), panel.clone(), fields.clone()));
    let make = panel.downgrade();
    let account_input = account_input(&accounts, cx);
    let (open, pick, read) = (
        accounts.downgrade(),
        accounts.downgrade(),
        accounts.downgrade(),
    );
    artoo_shell_api::Parts {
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
