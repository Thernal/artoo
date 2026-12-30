//! Settings → Accounts: a row a host the projects use — the open one and those opened before — with the project it
//! is used by (pinned when this one), the way its token came in, whether it is in use and Test. One row opens at a
//! time, onto that host's ways in (`crate::panel`).

use crate::git::{Repo, WebRemote};
use crate::panel::{self, Fields, NO_TOKEN, Panel};
use artoo_hosts_api::connect::Here;
use artoo_shell_api::{Frame, MenuItem, Typed};
use artoo_ui_kit::hover::Hover as _;
use artoo_ui_kit::input::{self, Area, Edit, Look};
use artoo_ui_kit::{components, hover, icons, px, theme, tokens};
use gpui::{AnyElement, App, AppContext, ClickEvent, Context, Entity, Window, div, prelude::*};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A project's repository on a host.
struct Used {
    root: PathBuf,
    project: String,
    web: WebRemote,
    /// `https://host`: what tells two hosts apart.
    key: String,
}

/// One row: a host and the projects that use it, the open one's first.
#[derive(Clone, Debug, PartialEq)]
struct Account {
    key: String,
    web: WebRemote,
    /// The first project's repository, where its ways in are looked for.
    root: PathBuf,
    projects: Vec<String>,
}

/// `used`, in its order, as a row a host.
fn grouped(used: Vec<Used>) -> Vec<Account> {
    let mut out: Vec<Account> = Vec::new();
    for u in used {
        match out.iter_mut().find(|a| a.key == u.key) {
            Some(a) if !a.projects.contains(&u.project) => a.projects.push(u.project),
            Some(_) => {}
            None => out.push(Account {
                key: u.key,
                web: u.web,
                root: u.root,
                projects: vec![u.project],
            }),
        }
    }
    out
}

/// A repository's project: the name of its main working tree.
fn project_name(root: &Path) -> String {
    root.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The hosts of the repositories at `paths`, those with no web remote left out. Reads each one: off the window's
/// thread.
fn listed(paths: Vec<PathBuf>) -> Vec<Account> {
    grouped(
        paths
            .into_iter()
            .filter_map(|root| {
                let repo = Repo::open(&root).ok()?;
                let web = repo.web_remote()?;
                Some(Used {
                    project: project_name(&repo.main_root()),
                    key: crate::hosts::of(&web).api_host(),
                    web,
                    root,
                })
            })
            .collect(),
    )
}

/// The account of what `me` answers: `@ada` of `Ada Byron (@ada)`, else the whole of it.
fn handle(who: &str) -> &str {
    who.rsplit_once('(')
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .filter(|h| h.starts_with('@'))
        .unwrap_or(who)
}

/// The account's own remote: its host with no project, so a project's own token never stands for it.
fn account_web(row: &Account) -> WebRemote {
    WebRemote {
        base: format!("{}/-", row.key),
        github: row.web.github,
    }
}

/// Accounts' field: the host and the token of Add an account, a project's own token.
pub(crate) const INPUT: &str = "hosts.account";

/// The accounts added in Settings, by `https://host`: listed though no project uses them.
const ADDED: &str = "accounts-added.json";

fn added() -> Vec<String> {
    serde_json::from_str(&crate::storage::read(ADDED)).unwrap_or_default()
}

fn set_added(all: &[String]) {
    if let Ok(body) = serde_json::to_string_pretty(all) {
        crate::storage::save(ADDED, body);
    }
}

/// What the field is typing.
#[derive(Clone)]
enum Form {
    /// Add an account: its host and its token, one small form (Design round 95).
    Account,
    /// Another token for an account listed.
    Token(WebRemote),
    /// The open project's own token.
    Own(WebRemote),
}

struct Typing {
    form: Form,
    /// The token.
    text: String,
    area: Area,
    /// Add an account's host, and whether the keyboard is in it rather than in the token.
    host: String,
    host_area: Area,
    at_host: bool,
    said: Option<String>,
    busy: bool,
}

/// The host typed (`gitlab.example.com`, `https://gitlab.example.com/`) as an account's remote.
fn typed_host(text: &str) -> Option<WebRemote> {
    let text = text.trim().trim_end_matches('/');
    let host = text.split_once("://").map_or(text, |(_, rest)| rest);
    let host = host.split('/').next()?.trim();
    (!host.is_empty() && host.contains('.') && !host.contains(char::is_whitespace)).then(|| {
        WebRemote {
            base: format!("https://{host}/-"),
            github: host == "github.com",
        }
    })
}

/// An account whose token the host no longer takes.
const EXPIRED: &str = "Token expired";

/// Whether an error of the host's is its refusal of the token, not of being reached.
fn is_refused(why: &str) -> bool {
    why.contains("refused the token")
}

/// Where a token for `web`'s host is made, its name and scopes filled in: a link beside the field it is pasted in.
fn token_page_link(web: &WebRemote) -> gpui::Stateful<gpui::Div> {
    let host = crate::hosts::of(web);
    let page = host.token_page();
    div()
        .id("account-token-page")
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::link())
        .cursor_pointer()
        .child(
            hover::cut(
                "account-token-host",
                format!("Make a token on {}", host.host()),
            )
            .min_w_0(),
        )
        .child(
            icons::icon("external")
                .flex_none()
                .size(px(12.))
                .text_color(theme::link()),
        )
        .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&page))
}

/// A tab's Settings → Accounts.
pub(crate) struct Accounts {
    frame: Rc<dyn Frame>,
    /// The tab's connect panel: what the tab asked to be told is told by its host's row too.
    tab: Entity<Panel>,
    fields: Fields,
    rows: Vec<Account>,
    /// The repositories `rows` were read from; `None`, to be read again.
    read: Option<Vec<PathBuf>>,
    /// The rows are in: an empty list says so.
    loaded: bool,
    /// The hosts whose token has been looked at, and who each said it is.
    looked: HashSet<String>,
    users: HashMap<String, String>,
    /// The hosts that refused the token in use: it ended, or was revoked.
    refused: HashSet<String>,
    /// The field's form, while one is open.
    typing: Option<Typing>,
    /// The account whose Remove… asks first.
    removing: Option<String>,
    /// What Remove did, said under the accounts.
    removed: Option<String>,
    /// The open project and its remote: what "<project> uses" is about.
    here: Option<(String, WebRemote)>,
    /// What Sign out did for a host (#262): forgot, revoked, or where a token it only borrows lives.
    signed_out: HashMap<String, String>,
    open: Option<String>,
    panels: HashMap<String, Entity<Panel>>,
}

impl Accounts {
    pub(crate) fn new(frame: Rc<dyn Frame>, tab: Entity<Panel>, fields: Fields) -> Self {
        Self {
            frame,
            tab,
            fields,
            rows: Vec::new(),
            read: None,
            loaded: false,
            looked: HashSet::new(),
            users: HashMap::new(),
            refused: HashSet::new(),
            typing: None,
            removing: None,
            removed: None,
            here: None,
            signed_out: HashMap::new(),
            open: None,
            panels: HashMap::new(),
        }
    }

    /// The section opened: the hosts and their tokens are read anew when drawn.
    pub(crate) fn read_again(&mut self, cx: &mut Context<Self>) {
        self.read = None;
        cx.notify();
    }

    /// A snapshot's: the hosts read at once and the open repository's row opened, `pick` its way picked — before
    /// the one frame a snapshot draws.
    pub(crate) fn snapshot_open(&mut self, pick: Option<&'static str>, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        // Asked inside the tab's update: where the tab is, read once it is over.
        cx.defer(move |cx| {
            this.update(cx, |this, cx| {
                let paths = this.paths(cx);
                let here = here_of(this.frame.places(cx).root);
                this.show(listed(paths.clone()), here, cx);
                this.read = Some(paths);
                let Some(key) = this.rows.first().map(|r| r.key.clone()) else {
                    return;
                };
                this.open = None;
                this.toggle(&key, cx);
                if let (Some(pick), Some(panel)) = (pick, this.panels.get(&key)) {
                    panel.update(cx, |p, _| p.pick(pick));
                }
            })
            .ok();
        });
    }

    /// The open repository first, then those opened before.
    fn paths(&self, cx: &App) -> Vec<PathBuf> {
        let places = self.frame.places(cx);
        let root = places.root;
        let before = places
            .recent
            .into_iter()
            .filter(|p| Some(p) != root.as_ref());
        root.iter().cloned().chain(before).collect()
    }

    fn show(
        &mut self,
        mut rows: Vec<Account>,
        here: Option<(String, WebRemote)>,
        cx: &mut Context<Self>,
    ) {
        for key in added() {
            if !rows.iter().any(|r| r.key == key) {
                let github = key.ends_with("://github.com");
                rows.push(Account {
                    web: WebRemote {
                        base: format!("{key}/-"),
                        github,
                    },
                    key,
                    root: PathBuf::new(),
                    projects: Vec::new(),
                });
            }
        }
        self.here = here;
        for row in &rows {
            self.look_at(row, cx);
        }
        self.rows = rows;
        self.loaded = true;
        cx.notify();
    }

    /// Reads the hosts of `paths`, then each host's token and whose it is, off the window's thread.
    fn read(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.read = Some(paths.clone());
        let root = self.frame.places(cx).root;
        cx.spawn(async move |this, cx| {
            let (rows, here) = cx
                .background_executor()
                .spawn(async move {
                    let here = here_of(root);
                    // The project's own token read here, off the window's thread: the Keychain may ask first.
                    if let Some((_, web)) = &here {
                        crate::own_token::get(&web.base);
                    }
                    (listed(paths), here)
                })
                .await;
            this.update(cx, |this, cx| this.show(rows, here, cx)).ok();
        })
        .detach();
    }

    /// The row's token read — the way picked may borrow one, a process — and the host asked whose it is.
    fn look_at(&mut self, row: &Account, cx: &mut Context<Self>) {
        let (key, web, root) = (row.key.clone(), account_web(row), row.root.clone());
        cx.spawn(async move |this, cx| {
            let who = cx
                .background_executor()
                .spawn(async move {
                    if !root.as_os_str().is_empty() {
                        let url = Repo::open(&root).ok().and_then(|r| r.web_remote_url());
                        crate::connect::borrow(&root, &url.unwrap_or_default(), &web);
                    }
                    let host = crate::hosts::of(&web);
                    host.token()?;
                    Some(host.me().map_err(|why| is_refused(&format!("{why:#}"))))
                })
                .await;
            this.update(cx, |this, cx| {
                match who {
                    Some(Ok(who)) => {
                        this.refused.remove(&key);
                        this.users.insert(key.clone(), who);
                    }
                    Some(Err(true)) => this.now_refused(&key, cx),
                    // Not reached: what was known of it stands.
                    Some(Err(false)) => {}
                    None => {
                        this.refused.remove(&key);
                    }
                }
                this.looked.insert(key);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The host of `key` refused its token: the row says so, and the open project's own opens on the ways to another.
    fn now_refused(&mut self, key: &str, cx: &mut Context<Self>) {
        self.users.remove(key);
        self.refused.insert(key.to_owned());
        let own =
            (self.here.as_ref()).is_some_and(|(_, web)| crate::hosts::of(web).api_host() == key);
        if own && self.open.is_none() && self.typing.is_none() {
            self.toggle(key, cx);
        }
    }

    /// Opens the row of `key` — the only one open — or closes it.
    fn toggle(&mut self, key: &str, cx: &mut Context<Self>) {
        let open = self.open.as_deref() != Some(key);
        self.open = open.then(|| key.to_owned());
        *self.fields.open.borrow_mut() = None;
        if open
            && let Some(row) = self
                .rows
                .iter()
                .find(|r| r.key == key && r.projects.is_empty())
                .cloned()
        {
            // An account no project uses has no repository to look for ways in: its token is pasted.
            self.open = None;
            self.start(Form::Token(account_web(&row)), cx);
            return;
        }
        if open && let Some(row) = self.rows.iter().find(|r| r.key == key).cloned() {
            let panel = self.panel_of(key, cx);
            let refused = self.refused.contains(key);
            let here = Here {
                root: Some(row.root),
                web: Some(row.web),
                typing: false,
            };
            panel.update(cx, |p, cx| {
                p.reopen();
                p.set_refused(refused);
                p.at(here, cx);
                p.look_for_token(cx);
            });
            *self.fields.open.borrow_mut() = Some(panel);
        }
        cx.notify();
    }

    fn panel_of(&mut self, key: &str, cx: &mut Context<Self>) -> Entity<Panel> {
        if let Some(panel) = self.panels.get(key) {
            return panel.clone();
        }
        let frame = self.frame.clone();
        let panel = cx.new(|_| Panel::in_settings(frame));
        let of = key.to_owned();
        cx.observe(&panel, move |this, panel, cx| {
            // Whose the token is, as a way just connected says.
            if let Some(who) = panel.read(cx).who() {
                this.refused.remove(&of);
                this.users.insert(of.clone(), who.to_owned());
            }
            this.frame.redraw(cx);
            cx.notify();
        })
        .detach();
        self.panels.insert(key.to_owned(), panel.clone());
        panel
    }

    /// The open row's ways in.
    fn ways(&mut self, row: &Account, cx: &mut Context<Self>) -> Option<AnyElement> {
        let panel = self.panel_of(&row.key, cx);
        let here = panel::here(&*self.frame, cx);
        // The tab is told when its own host connects: it reads the requests again and says so.
        let own = here
            .web
            .as_ref()
            .is_some_and(|web| crate::hosts::of(web).api_host() == row.key);
        let done = own.then(|| self.tab.read(cx).done.clone()).flatten();
        self.fields.drawn.set(panel::Drawn::Settings);
        let here = Here {
            root: Some(row.root.clone()),
            web: Some(row.web.clone()),
            typing: here.typing,
        };
        let refused = self.refused.contains(&row.key);
        panel.update(cx, |p, cx| {
            p.set_refused(refused);
            p.done = done;
            p.at(here, cx);
            p.render_ways_settings(cx)
        })
    }

    /// An account's ⋯ (Design round 74 A2): Change the token (its ways in, open under it; not while they are: it did
    /// nothing there, the owner, 2026-12-30), Sign out; Disable or Enable, Remove… (asks first).
    fn account_menu(&mut self, key: &str, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let (change, out, off, remove) = (this.clone(), this.clone(), this.clone(), this);
        let (k1, k2, k3, k4) = (
            key.to_owned(),
            key.to_owned(),
            key.to_owned(),
            key.to_owned(),
        );
        let disabled = crate::connect::note(key).disabled;
        let refused = self.refused.contains(key);
        let words = if refused {
            "Sign in again"
        } else {
            "Change the token"
        };
        let change = (self.open.as_deref() != Some(key)).then(|| {
            MenuItem::new(words, move |_, cx| {
                change.update(cx, |a, cx| a.toggle(&k1, cx)).ok();
            })
            .icon("key")
        });
        let sign_out = MenuItem::new("Sign out", move |_, cx| {
            out.update(cx, |a, cx| a.sign_out(&k2, cx)).ok();
        })
        .icon("log-out");
        let items = vec![
            change.into_iter().chain([sign_out]).collect(),
            vec![
                MenuItem::new(if disabled { "Enable" } else { "Disable" }, move |_, cx| {
                    off.update(cx, |a, cx| a.set_disabled(&k3, !disabled, cx))
                        .ok();
                })
                .icon(if disabled {
                    "circle-check"
                } else {
                    "circle-slash"
                }),
                MenuItem::new("Remove…", move |_, cx| {
                    remove
                        .update(cx, |a, cx| {
                            a.removing = Some(k4.clone());
                            cx.notify();
                        })
                        .ok();
                })
                .icon("trash"),
            ],
        ];
        self.frame.menu(at, items, cx);
    }

    /// Disables account `key` — its token not used, the projects fall back to their own or to none; it stays listed,
    /// dimmed, with Enable — or enables it again.
    fn set_disabled(&mut self, key: &str, disabled: bool, cx: &mut Context<Self>) {
        crate::connect::set_note(key, |n| n.disabled = disabled);
        crate::kept::forget();
        if disabled {
            self.users.remove(key);
        }
        self.reread_tab(key, cx);
        if !disabled {
            crate::team::signed_in(key, cx);
        }
        self.read = None;
        cx.notify();
    }

    /// Removes account `key`, asked first (Design round 74 A2): its token forgotten — revoked on the host first when
    /// Artoo made it — and everything kept of the host with it (the way, the IDE, Disabled); one added here leaves the
    /// list, one a project uses stays as No token. A CLI's or git's token is not deleted where it lives.
    fn remove(&mut self, key: &str, cx: &mut Context<Self>) {
        self.removing = None;
        let Some(row) = self.rows.iter().find(|r| r.key == key) else {
            return;
        };
        let host = crate::hosts::of(&account_web(row));
        let name = host.host();
        let kept = host.token_source().filter(|(_, from)| *from == "Settings");
        let had = kept.is_some();
        let made = kept
            .is_some_and(|(token, _)| crate::connect::note(key).made.is_some_and(|m| m.is(&token)));
        crate::connect::set_note(key, |n| *n = crate::connect::HostNote::default());
        set_added(&added().into_iter().filter(|k| k != key).collect::<Vec<_>>());
        self.users.remove(key);
        self.signed_out.remove(key);
        let key = key.to_owned();
        cx.spawn(async move |this, cx| {
            let revoked = cx
                .background_executor()
                .spawn(async move {
                    let revoked = made.then(|| host.revoke_token());
                    if had {
                        host.forget_token();
                    }
                    crate::kept::forget();
                    revoked
                })
                .await;
            this.update(cx, |a, cx| {
                a.removed = Some(match revoked {
                    Some(Ok(())) => format!("Removed {name} · its token revoked on the host"),
                    Some(Err(e)) => {
                        format!("Removed {name} · the host did not revoke its token ({e:#})")
                    }
                    None if had => format!("Removed {name} · its token is forgotten"),
                    None => format!("Removed {name}"),
                });
                a.reread_tab(&key, cx);
                a.read = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Opens the field on `form`, with the keyboard.
    fn start(&mut self, form: Form, cx: &mut Context<Self>) {
        self.typing = Some(Typing {
            text: String::new(),
            area: Area::default(),
            host: String::new(),
            host_area: Area::default(),
            at_host: matches!(form, Form::Account),
            said: None,
            busy: false,
            form,
        });
        self.frame.take_keyboard(INPUT, cx);
        cx.notify();
    }

    /// Whether the field is open.
    pub(crate) fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// A key while the field has the keyboard: ↵ goes on, esc closes it.
    pub(crate) fn key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> Typed {
        let Some(t) = self.typing.as_mut() else {
            return Typed::Leave;
        };
        let form = matches!(t.form, Form::Account);
        if form && key.key == "tab" {
            t.at_host = !t.at_host;
            cx.notify();
            return Typed::Kept;
        }
        let (text, area) = match t.at_host {
            true => (&mut t.host, &mut t.host_area),
            false => (&mut t.text, &mut t.area),
        };
        match input::edit(text, &mut area.edit, key, cx) {
            Edit::Escape => {
                self.typing = None;
                cx.notify();
                return Typed::Leave;
            }
            // ↵ in the host goes on to the token.
            Edit::Enter { .. } if t.at_host && typed_host(&t.host).is_some() => t.at_host = false,
            Edit::Enter { .. } => self.submit(cx),
            Edit::Changed if form => t.said = None,
            Edit::Changed | Edit::Selected | Edit::Ignored => {}
        }
        cx.notify();
        Typed::Kept
    }

    /// The keyboard to Add an account's host (`true`) or its token.
    fn field_at(&mut self, host: bool, cx: &mut Context<Self>) {
        if let Some(t) = self.typing.as_mut() {
            t.at_host = host && matches!(t.form, Form::Account);
        }
        self.frame.take_keyboard(INPUT, cx);
        cx.notify();
    }

    /// The field left with nothing typed: it closes.
    pub(crate) fn left(&mut self, cx: &mut Context<Self>) {
        if self
            .typing
            .as_ref()
            .is_some_and(|t| t.text.trim().is_empty() && t.host.trim().is_empty() && !t.busy)
        {
            self.typing = None;
            cx.notify();
        }
    }

    /// ↵ or Add: the token is asked of the host, then kept.
    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.typing.as_mut() else {
            return;
        };
        if t.busy {
            return;
        }
        let text = t.text.trim().to_owned();
        let web = match t.form.clone() {
            Form::Account => match typed_host(&t.host) {
                Some(web) => {
                    t.at_host = false;
                    web
                }
                None => {
                    t.at_host = true;
                    t.said = Some("Type the host, as gitlab.example.com".to_owned());
                    return cx.notify();
                }
            },
            Form::Token(web) | Form::Own(web) => web,
        };
        if text.len() < 8 || text.contains(char::is_whitespace) {
            t.said = Some("That does not look like a token".to_owned());
            return cx.notify();
        }
        let own = matches!(t.form, Form::Own(_));
        t.busy = true;
        t.said = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let host = crate::hosts::of(&web);
            let (check, base) = (host.clone(), web.base.clone());
            let token = text.clone();
            let done = cx
                .background_executor()
                .spawn(async move {
                    let (_, user) = check.whois_with(&token).map_err(|e| format!("{e:#}"))?;
                    if own {
                        crate::own_token::set(&base, &token).map_err(|e| format!("{e:#}"))?;
                    } else {
                        check.save_token(&token).map_err(|e| format!("{e:#}"))?;
                        crate::connect::set_note(&check.api_host(), |n| {
                            n.way = Some("pasted".to_owned());
                            n.disabled = false;
                        });
                    }
                    Ok::<String, String>(user)
                })
                .await;
            this.update(cx, |a, cx| {
                match done {
                    Ok(user) => {
                        let key = host.api_host();
                        if !own {
                            let mut all = added();
                            if !all.contains(&key)
                                && !a
                                    .rows
                                    .iter()
                                    .any(|r| r.key == key && !r.projects.is_empty())
                            {
                                all.push(key.clone());
                                set_added(&all);
                            }
                            a.users.insert(key.clone(), format!("@{user}"));
                            a.refused.remove(&key);
                            a.signed_out.remove(&key);
                        }
                        a.typing = None;
                        a.reread_tab(&key, cx);
                        crate::team::signed_in(&key, cx);
                        a.read = None;
                    }
                    Err(why) => {
                        if let Some(t) = a.typing.as_mut() {
                            t.busy = false;
                            t.said = Some(why);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The field for `form`'s kind, under what it is about: its words, ↵ to go on, what went wrong under it.
    fn field(&self, placeholder: &str, mask: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let el = self.field_box(false, placeholder, mask, cx)?;
        let t = self.typing.as_ref()?;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(artoo_shell_api::input_box(el, INPUT, &self.frame))
                .children(t.said.clone().map(components::mistake))
                .children(match &t.form {
                    Form::Token(web) | Form::Own(web) => {
                        Some(div().flex().child(token_page_link(web)))
                    }
                    Form::Account => None,
                })
                .into_any_element(),
        )
    }

    /// A field alone: the token's, or Add an account's host (`host`).
    fn field_box(
        &self,
        host: bool,
        placeholder: &str,
        mask: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let t = self.typing.as_ref()?;
        let active = self.frame.typing(cx) == Some(INPUT) && t.at_host == host;
        let look = Look {
            mask,
            ..Default::default()
        };
        let (id, text, area) = match host {
            true => ("account-host", &t.host, &t.host_area),
            false => ("account-field", &t.text, &t.area),
        };
        let area_of: fn(&mut Accounts) -> Option<&mut Area> = match host {
            true => |a| a.typing.as_mut().map(|t| &mut t.host_area),
            false => |a| a.typing.as_mut().map(|t| &mut t.area),
        };
        let field = components::field_frame(id, active, artoo_ui_kit::height::FIELD)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.field_at(host, cx)))
            .child(area.field_look_of(
                text,
                active,
                placeholder,
                look,
                area_of,
                cx.entity().downgrade(),
            ))
            .children(
                (t.busy && !host)
                    .then(|| artoo_ui_kit::fresh::busy("account-checking", "Checking…")),
            );
        Some(field)
    }

    /// Signs out of account `key` (#262). A token Artoo keeps is forgotten — revoked on the host first when Artoo made
    /// it — and the way kept for the host with it, so the tab offers its ways again. A token Artoo only borrows is
    /// never deleted where it lives: the CLI's or git's is no longer used; a variable's or the shared file's is read
    /// before anything Artoo keeps, so the line says where to remove it.
    fn sign_out(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().find(|r| r.key == key) else {
            return;
        };
        let host = crate::hosts::of(&account_web(row));
        let (api_host, name) = (host.api_host(), host.host());
        let Some((token, from)) = host.token_source() else {
            return;
        };
        let forget_way = |host: &str| {
            crate::connect::set_note(host, |n| {
                n.way = None;
                n.made = None;
                n.ide = None;
            })
        };
        let said = match from {
            "Settings" => {
                let made = crate::connect::note(&api_host)
                    .made
                    .is_some_and(|m| m.is(&token));
                forget_way(&api_host);
                if made {
                    // Revoked with itself before it is forgotten; what the host answered is said when it comes.
                    let (key, name) = (key.to_owned(), name.clone());
                    cx.spawn(async move |this, cx| {
                        let revoked = cx
                            .background_executor()
                            .spawn(async move {
                                let revoked = host.revoke_token();
                                host.forget_token();
                                revoked
                            })
                            .await;
                        this.update(cx, |a, cx| {
                            let said = match revoked {
                                Ok(()) => format!("Signed out · its token revoked on {name}"),
                                Err(e) => format!(
                                    "Signed out · the token is forgotten here; {name} did not revoke it ({e:#})"
                                ),
                            };
                            a.reread_tab(&key, cx);
                            a.signed_out.insert(key, said);
                            a.read = None;
                            cx.notify();
                        })
                        .ok();
                    })
                    .detach();
                    "Signing out…".to_owned()
                } else {
                    host.forget_token();
                    "Signed out · the token is forgotten".to_owned()
                }
            }
            from if from.contains("CLI") || from.starts_with("git") || from.contains("URL") => {
                forget_way(&api_host);
                format!("Signed out · Artoo no longer uses the token of {from}, which keeps it")
            }
            from => format!(
                "Its token is read from {from}, before any kept here: remove it there to sign out"
            ),
        };
        self.reread_tab(key, cx);
        self.signed_out.insert(key.to_owned(), said);
        self.users.remove(key);
        self.read = None;
        cx.notify();
    }

    /// The tab reads its requests again when account `key` is its own host's: signed out, it shows the ways in.
    fn reread_tab(&self, key: &str, cx: &mut Context<Self>) {
        let own = panel::here(&*self.frame, cx)
            .web
            .is_some_and(|web| crate::hosts::of(&web).api_host() == key);
        if let Some(done) = own.then(|| self.tab.read(cx).done.clone()).flatten() {
            done(None, cx);
        }
    }

    fn row(&mut self, i: usize, current: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let row = self.rows[i].clone();
        let host = crate::hosts::of(&account_web(&row));
        let open = self.open.as_deref() == Some(row.key.as_str());
        let disabled = crate::connect::note(&row.key).disabled;
        let source = host.token_source().map(|(_, from)| from);
        let who = (!disabled)
            .then(|| self.users.get(&row.key).cloned())
            .flatten();
        let here = current.is_some_and(|p| row.projects.iter().any(|n| n == p));
        let all = row.projects.join(", ");
        let refused = !disabled && source.is_some() && self.refused.contains(&row.key);
        let none = refused || !disabled && source.is_none() && self.looked.contains(&row.key);
        let signed_out = self.signed_out.get(&row.key).cloned();
        let (key, menu_key, count) = (row.key.clone(), row.key.clone(), row.projects.len());
        let typing_here = self.typing.as_ref().is_some_and(
            |t| matches!(&t.form, Form::Token(web) if web.base == account_web(&row).base),
        );
        let removing = self.removing.as_deref() == Some(row.key.as_str());
        // The account as a row (Design round 74 A2): its glyph, the host and who, its state under them; what uses it a
        // folder and its count, the names on hover; its one action (Sign in, Enable) and ⋯ with the rest.
        let state = if disabled {
            Some(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .child(
                        icons::icon("circle-slash")
                            .size(px(12.))
                            .text_color(theme::faint()),
                    )
                    .child("Disabled")
                    .into_any_element(),
            )
        } else if none {
            // Not said before the token has been looked for.
            Some(
                panel::tipped(
                    div()
                        .id(("account-no-token", i))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .text_color(theme::attention_text())
                        .child(
                            icons::icon("triangle-alert")
                                .size(px(12.))
                                .text_color(theme::warning()),
                        )
                        .child(if refused { EXPIRED } else { NO_TOKEN }),
                    match refused {
                        true => format!("{} refused it: it ended, or was revoked", host.host()),
                        false => "Merge requests stay hidden until a token is in use".to_owned(),
                    },
                )
                .into_any_element(),
            )
        } else if source.is_some() {
            Some(
                panel::tipped(
                    div()
                        .id(("account-signed-in", i))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .text_color(theme::added())
                        .child(
                            icons::icon("check")
                                .size(px(12.))
                                .text_color(theme::added()),
                        )
                        .child("Signed in"),
                    // What the API and what fetch sign in with (#261).
                    format!(
                        "API: {} · Fetch: git's own sign-in, this token where that is refused",
                        source
                            .and_then(|from| panel::way_name(&host, from))
                            .unwrap_or_else(|| "the token in use".to_owned())
                    ),
                )
                .into_any_element(),
            )
        } else {
            None
        };
        // Design's account row (`ac2`), the kit's.
        let off = |el: gpui::Div| if disabled { components::off(el) } else { el };
        let head = artoo_ui_kit::controls::account_look(div())
            .child(off(div()
                .flex_none()
                .child(artoo_ui_kit::controls::account_tile("pull-request"))))
            // The host and who on its line, its state under them (the owner, 2026-12-22).
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(7.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(off(div().min_w_0().flex().child(
                                hover::name(("account-host", i), host.host()).text_size(px(13.)),
                            )))
                            .children(who.map(|w| {
                                div()
                                    .flex_none()
                                    .text_size(px(13.))
                                    .text_color(theme::faint())
                                    .child(handle(&w).to_owned())
                            })),
                    )
                    .children(state.map(|st| div().flex().child(st))),
            )
            .children((count > 0).then(|| {
                panel::tipped(
                    div()
                        .id(("account-projects", i))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(
                            icons::icon("folder")
                                .size(px(13.))
                                .text_color(theme::faint()),
                        )
                        .child(count.to_string()),
                    if here {
                        format!("This repository uses it · {all}")
                    } else {
                        all
                    },
                )
            }))
            .children(if disabled {
                let key = key.clone();
                Some(
                    components::button_with(
                        ("account-enable", i),
                        components::Kind::Outlined,
                        components::Size::Row,
                        None,
                        "Enable",
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_disabled(&key, false, cx);
                    }))
                    .into_any_element(),
                )
            } else if none && !open {
                let key = key.clone();
                Some(
                    components::button_with(
                        ("account-open", i),
                        components::Kind::Primary,
                        components::Size::Row,
                        None,
                        "Sign in",
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle(&key, cx);
                    }))
                    .into_any_element(),
                )
            } else if open {
                Some(
                    components::button_with(
                        ("account-open", i),
                        components::Kind::Quiet,
                        components::Size::Row,
                        None,
                        "Close",
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle(&key, cx);
                    }))
                    .into_any_element(),
                )
            } else {
                None
            })
            // ⋯ on every account (Design round 74 A2).
            .child(
                components::icon_button(("account-more", i), "ellipsis", components::Size::Row)
                    .tip("More")
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        this.account_menu(&menu_key, e.position(), cx);
                    })),
            );
        let ways = open.then(|| self.ways(&row, cx)).flatten();
        let field = typing_here
            .then(|| self.field("Paste the token here", true, cx))
            .flatten();
        let ask = removing.then(|| {
            let (yes, no) = (row.key.clone(), row.key.clone());
            div()
                .px(px(16.))
                .pb(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(format!(
                            "Remove {}? Its token is forgotten here, and revoked on the host when Artoo made it.",
                            host.host()
                        )),
                )
                .child(
                    components::button_with(("account-remove-no", i), components::Kind::Quiet, components::Size::Row, None, "Cancel")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if this.removing.as_deref() == Some(no.as_str()) {
                                this.removing = None;
                                cx.notify();
                            }
                        })),
                )
                .child(
                    components::button_with(("account-remove-yes", i), components::Kind::Destroys, components::Size::Row, None, "Remove")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove(&yes, cx))),
                )
        });
        div()
            .flex()
            .flex_col()
            .child(head)
            .children(ask)
            .children(field.map(|f| div().px(px(16.)).pb(px(12.)).child(f)))
            .children(signed_out.map(|text| {
                div()
                    .px(px(16.))
                    .pb(px(8.))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(text)
            }))
            .children(ways)
            .into_any_element()
    }
}

impl Render for Accounts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paths = self.paths(cx);
        if self.read.as_ref() != Some(&paths) {
            self.read(paths, cx);
        }
        let places = self.frame.places(cx);
        let current = places
            .project
            .or(places.root)
            .map(|root| project_name(&root));
        let empty = (self.loaded && self.rows.is_empty()).then(|| {
            div()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child("No project here has a GitLab or GitHub remote, so there are no merge requests to set up.")
        });
        let mut rows: Vec<AnyElement> = (0..self.rows.len())
            .map(|i| self.row(i, current.as_deref(), cx))
            .collect();
        rows.push(self.add_row(cx));
        let last = rows.len().saturating_sub(1);
        let uses = self.uses(cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .children(empty)
            // The accounts in one card, a hairline between them, Add an account the last line (Design round 74 A2).
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(px(tokens::RADIUS_MD))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::card())
                    .children(rows.into_iter().enumerate().map(|(i, row)| {
                        div()
                            .when(i < last, |d| {
                                d.border_b_1().border_color(theme::island_border())
                            })
                            .child(row)
                    })),
            )
            .children(self.removed.clone().map(|text| {
                div()
                    .pt(px(8.))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(text)
            }))
            .children(uses)
    }
}

impl Accounts {
    /// Add an account: the card's last line, quiet, a plus before it; pressed, the host's field, then its token's.
    fn add_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(form) = self.add_form(cx) {
            return form;
        }
        div()
            .id("account-add")
            .h(px(36.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .text_color(theme::muted())
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover()).text_color(theme::text()))
            .child(icons::icon("plus").size(px(14.)).text_color(theme::faint()))
            .child("Add an account")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.removed = None;
                this.start(Form::Account, cx);
            }))
            .into_any_element()
    }

    /// Add an account's form in the row's place (Design round 95): the host, its token, the page that makes one, each
    /// mistake under its field.
    fn add_form(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = (self.typing.as_ref()).filter(|t| matches!(t.form, Form::Account))?;
        // As far in as the fields under their labels.
        const LABEL: f32 = 56.;
        const GAP: f32 = 12.;
        let field =
            |label: &'static str, field: gpui::Stateful<gpui::Div>, said: Option<String>| {
                div()
                    .flex()
                    .items_start()
                    .gap(px(GAP))
                    .child(
                        div()
                            .flex_none()
                            .w(px(LABEL))
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .text_color(theme::muted())
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(field)
                            .children(said.map(components::mistake)),
                    )
            };
        let button =
            |id, kind, words| components::button_with(id, kind, components::Size::Bar, None, words);
        let said = |host: bool| t.said.clone().filter(|_| t.at_host == host);
        let host = self.field_box(true, "gitlab.example.com", false, cx)?;
        let token = self.field_box(false, "Paste a token", true, cx)?;
        let page = typed_host(&t.host).map(|web| token_page_link(&web));
        let form = div()
            .id("account-form")
            .px(px(16.))
            .py(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .text_size(px(tokens::FONT_SIZE_SMALL))
            .child(
                div()
                    .text_size(px(tokens::FONT_SIZE_BODY))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme::text())
                    .child("Add an account"),
            )
            .child(field("Host", host, said(true)))
            .child(field("Token", token, said(false)))
            .child(
                div()
                    .pl(px(LABEL + GAP))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .children(page)
                    .child(div().flex_1())
                    .child(
                        button("account-cancel", components::Kind::Outlined, "Cancel").on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.typing = None;
                                this.frame.leave_keyboard(INPUT, cx);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        button("account-save", components::Kind::Primary, "Add")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit(cx))),
                    ),
            );
        // The form is the input's box: a press on its buttons keeps the keyboard and what is typed.
        Some(artoo_shell_api::input_box(form, INPUT, &self.frame).into_any_element())
    }

    /// What the open project uses (Design round 74 A2): its account, a menu of the accounts on its host; its own
    /// token, used before the account's, with Add a token or Remove.
    fn uses(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (project, web) = self.here.clone()?;
        let key = crate::hosts::of(&web).api_host();
        let account = self.rows.iter().find(|r| r.key == key).cloned()?;
        let name = crate::hosts::of(&account_web(&account)).host();
        let who = self.users.get(&key).map(|w| handle(w).to_owned());
        let own = crate::own_token::now(&web.base).is_some();
        let typing = self
            .typing
            .as_ref()
            .is_some_and(|t| matches!(&t.form, Form::Own(w) if w.base == web.base));
        let line =
            |title: &'static str, under: Option<String>, control: AnyElement| {
                div()
                    .min_h(px(44.))
                    .px(px(16.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(theme::text())
                                    .child(title),
                            )
                            .children(under.map(|u| {
                                div().text_size(px(12.)).text_color(theme::muted()).child(u)
                            })),
                    )
                    .child(control)
            };
        let (menu_name, menu_who, menu_key) = (name.clone(), who.clone(), key.clone());
        let select = components::select("uses-account", name.clone())
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                // One account a host for now: it, ticked; Add an account under it.
                let mut item = MenuItem::new(menu_name.clone(), |_, _| {})
                    .checked(true)
                    .icon("pull-request");
                if let Some(w) = &menu_who {
                    item = item.quiet(w.clone());
                }
                let add = cx.entity().downgrade();
                let _ = &menu_key;
                let more = MenuItem::new("Add an account", move |_, cx| {
                    add.update(cx, |a, cx| a.start(Form::Account, cx)).ok();
                })
                .icon("plus");
                this.frame
                    .menu(e.position(), vec![vec![item], vec![more]], cx);
            }))
            .into_any_element();
        let token_button = if own {
            let (web, key) = (web.clone(), key.clone());
            components::button_with(
                "uses-own",
                components::Kind::Outlined,
                components::Size::Row,
                None,
                "Remove",
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                crate::own_token::forget(&web.base);
                this.reread_tab(&key, cx);
                cx.notify();
            }))
            .into_any_element()
        } else {
            let web = web.clone();
            components::button_with(
                "uses-own",
                components::Kind::Outlined,
                components::Size::Row,
                None,
                "Add a token",
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.start(Form::Own(web.clone()), cx);
            }))
            .into_any_element()
        };
        let field = typing
            .then(|| self.field("Paste this project's token here", true, cx))
            .flatten();
        let kept = crate::own_token::kept_in();
        Some(
            div()
                .pt(px(24.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(components::section_head(format!("{project} uses")))
                .child(artoo_ui_kit::controls::settings_card([
                    line("Account", None, select).into_any_element(),
                    div()
                        .flex()
                        .flex_col()
                        .child(line(
                            "Its own token",
                            Some(format!("Used before the account's; {kept}.")),
                            token_button,
                        ))
                        .children(field.map(|f| div().px(px(16.)).pb(px(12.)).child(f)))
                        .into_any_element(),
                ]))
                .into_any_element(),
        )
    }
}

/// The open project's name and remote, read from its repository: off the window's thread.
fn here_of(root: Option<PathBuf>) -> Option<(String, WebRemote)> {
    let root = root?;
    let repo = Repo::open(&root).ok()?;
    let web = repo.web_remote()?;
    Some((project_name(&repo.main_root()), web))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(project: &str, host: &str) -> Used {
        Used {
            root: PathBuf::from(project),
            project: project.to_owned(),
            web: WebRemote {
                base: format!("{host}/group/{project}"),
                github: false,
            },
            key: host.to_owned(),
        }
    }

    #[test]
    fn a_host_is_one_row_with_the_open_projects_first() {
        let rows = grouped(vec![
            used("ledger-api", "https://gitlab.example.com"),
            used("partner-api", "https://gitlab.partners.example"),
            used("payments", "https://gitlab.example.com"),
            used("ledger-api", "https://gitlab.example.com"),
        ]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].projects, ["ledger-api", "payments"]);
        assert_eq!(rows[0].root, PathBuf::from("ledger-api"));
        assert_eq!(rows[1].projects, ["partner-api"]);
    }

    #[test]
    fn the_row_says_the_account_alone() {
        assert_eq!(handle("Ada Byron (@ada)"), "@ada");
        assert_eq!(handle("@ada"), "@ada");
        assert_eq!(handle("Fixture"), "Fixture");
    }
}
