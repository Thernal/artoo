//! The plugins' page (#176, #181; Design's handoff "plugins, a page of their own", P1–P7), reached from the row at the
//! foot of the spaces' menu, the same from every project. Its bar has the tabs Discover · Installed · Local with their
//! counts and the sort; a search heads the list and filters all three tabs at once; the selected plugin's page is
//! beside it: its facts in one row, its one action, its README. A band at the list's top says when Artoo must restart.
//!
//! Words (P9): facts stay — stars, downloads, version, licence, who wrote it, a row's state in a word —; a sentence
//! that warns comes only at the decision, the trust question Install opens.

use crate::load::{Origin, Plugin, State};
use crate::market::{self, Build, Detail, Done, Found, Market, Offer, Read};
use crate::state::{self, Loaded};
use artoo_core::git::WebRemote;
use artoo_core::route::{Place, Route};
use artoo_hosts_api::connect::Connect;
use artoo_hosts_api::team::Limit;
use artoo_shell_api::bar::BarAction;
use artoo_shell_api::search::{AllOf, Ask, Find, Opens, Search};
use artoo_shell_api::settings::Rows;
use artoo_shell_api::{
    BarParts, Frame, Input, Link, ListKeys, MenuItem, Overlay, PagePath, Pages, Parts, PathUp,
    Screen, Snap, Typed, input_box,
};
use artoo_ui_kit::controls::{
    Tone, back_at, band, band_link, bar_button, empty_state, outline_button, skeleton, tag,
};
use artoo_ui_kit::hover::{self, Hover};
use artoo_ui_kit::input::{self, Area, Edit};
use artoo_ui_kit::monogram::{hue, monogram};
use artoo_ui_kit::{components, icons, keys, markdown, px, theme};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, FontWeight, IntoElement, MouseButton,
    MouseDownEvent, Render, Rgba, ScrollHandle, SharedString, Window, div, prelude::*,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The page's space, by its id: the row at the menu's foot (`artoo_shell_api::spaces::Foot`).
pub(crate) const SPACE: &str = "plugins";
/// The action that goes to it: `Browse plugins` in ⌘K.
pub(crate) const GO: &str = "plugins.open";
/// The search's field, as a part's input.
const SEARCH: &str = "plugins.search";
/// The trust question's words (P5): at the decision, never over the list.
const RIGHTS: &str = "Runs with all of Artoo's rights, over your files and accounts.";
/// GitHub's limit, met (Design round 103).
const LIMIT: &str = "GitHub's limit is used up";
/// This Artoo's version, what a build must be for.
const ARTOO: &str = env!("CARGO_PKG_VERSION");

gpui::actions!(plugins, [OpenPlugins, FindPlugins]);

/// The page's tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Tab {
    #[default]
    Discover,
    Installed,
    Local,
}

impl Tab {
    const ALL: [Tab; 3] = [Tab::Discover, Tab::Installed, Tab::Local];

    fn label(self) -> &'static str {
        match self {
            Tab::Discover => "Discover",
            Tab::Installed => "Installed",
            Tab::Local => "Local",
        }
    }
}

/// How the list is ordered.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Sort {
    #[default]
    Stars,
    Updated,
    Name,
}

impl Sort {
    const ALL: [Sort; 3] = [Sort::Stars, Sort::Updated, Sort::Name];

    fn label(self) -> &'static str {
        match self {
            Sort::Stars => "Most stars",
            Sort::Updated => "Recently updated",
            Sort::Name => "Name",
        }
    }
}

/// A row of the list, by what it is.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) enum Key {
    /// A repository the search found, `owner/name`.
    Offer(String),
    /// A plugin found as Artoo started, by its file.
    Plugin(PathBuf),
    /// An entry of the local list added since Artoo started.
    Added(PathBuf),
}

/// A plugin's page reached from another's (Design round 97, A8): the row it began at, then each dependency gone into.
#[derive(Serialize, Deserialize)]
pub(crate) struct PluginRoute {
    steps: Vec<Key>,
}

impl Place for PluginRoute {
    const KIND: &'static str = "plugins.plugin";
}

/// A row: what it shows and what it stands for.
#[derive(Clone)]
pub(crate) struct Item {
    pub key: Key,
    pub tab: Tab,
    /// What its mark's hue is taken from.
    pub id: String,
    pub name: String,
    /// Who wrote it, quiet beside its name.
    pub author: String,
    /// What it does; a local plugin's folder.
    pub about: String,
    pub folder: bool,
    pub stars: Option<u64>,
    pub offer: Option<Offer>,
    pub plugin: Option<Plugin>,
}

/// A group's heading in Discover (`From your team`, `From GitHub`); the team's has a lock.
fn source_heading(text: &'static str, lock: bool) -> AnyElement {
    div()
        .px(px(16.))
        .pt(px(10.))
        .pb(px(4.))
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(11.))
        .text_color(theme::faint())
        .children(lock.then(|| icons::icon("lock").size(px(11.)).text_color(theme::faint())))
        .child(text)
        .into_any_element()
}

/// Why a host was not searched, in a word and in a sentence: a refused token says so.
fn not_searched_words(why: &str, host: &str) -> String {
    if why.contains("refused") {
        "Not searched: its token was refused".to_owned()
    } else {
        format!("Not searched: {host} can't be reached ({why})")
    }
}

/// `path` with the home folder as `~`.
fn tilde(path: &Path) -> String {
    let text = path.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && text.starts_with(&home) => {
            format!("~{}", &text[home.len()..])
        }
        _ => text,
    }
}

/// The id of `repo`'s build for this Artoo, once its releases are read.
fn built_id(market: &Market, repo: &str) -> Option<String> {
    match market.details.get(repo) {
        Some(Read::Got(Detail {
            build: Build::Ready { id, .. },
            ..
        })) => Some(id.clone()),
        _ => None,
    }
}

/// The plugin installed from `offer`'s repository, as Artoo started.
fn installed_from<'a>(loaded: &'a Loaded, offer: &Offer) -> Option<&'a Plugin> {
    (loaded.plugins.iter()).filter(|p| !p.dev()).find(|p| {
        (p.stamp.as_ref()).is_some_and(|s| market::same_repository(&s.repository, &offer.url))
    })
}

/// Every row of the three tabs.
pub(crate) fn items(cx: &App) -> Vec<Item> {
    items_of(cx.global::<Loaded>(), cx.global::<Market>())
}

fn items_of(loaded: &Loaded, market: &Market) -> Vec<Item> {
    let offers: &[Offer] = match &market.found {
        Found::Got(offers) => offers,
        _ => &[],
    };
    let offer_of = |repository: &str| {
        let repo = market::github_repo(repository)?;
        offers
            .iter()
            .find(|o| o.repo.eq_ignore_ascii_case(&repo))
            .cloned()
    };
    // The team's: what each host that is on found, after GitHub's public search (Sources, #179).
    let team: Vec<&Offer> = (market.team.iter())
        .filter(|s| s.on)
        .filter_map(|s| match &s.found {
            Found::Got(found) => Some(found),
            _ => None,
        })
        .flatten()
        .filter(|o| !offers.iter().any(|p| p.url == o.url))
        .collect();
    let offers: Vec<Offer> = offers
        .iter()
        .cloned()
        .chain(team.into_iter().cloned())
        .collect();
    let offers = offers.as_slice();
    let mut out: Vec<Item> = (offers.iter())
        .map(|o| Item {
            key: Key::Offer(o.key()),
            tab: Tab::Discover,
            id: o.key(),
            name: o.name.clone(),
            author: o.owner.clone(),
            about: o.about.clone(),
            folder: false,
            stars: (!o.private).then_some(o.stars),
            offer: Some(o.clone()),
            plugin: None,
        })
        .collect();
    for p in &loaded.plugins {
        let stamp = p.stamp.as_ref();
        let repository = stamp.map(|s| s.repository.as_str()).unwrap_or("");
        let offer = offer_of(repository);
        let local = p.dev();
        let author = (market::github_repo(repository))
            .and_then(|r| r.split('/').next().map(str::to_owned))
            .unwrap_or_default();
        let folder = match &p.origin {
            Origin::Local(entry) => tilde(entry),
            _ => tilde(&p.path),
        };
        out.push(Item {
            key: Key::Plugin(p.path.clone()),
            tab: if local { Tab::Local } else { Tab::Installed },
            id: p.id(),
            name: stamp.map_or_else(|| p.id(), |s| s.name.clone()),
            author,
            about: match (&offer, local) {
                (_, true) => folder,
                (Some(o), false) => o.about.clone(),
                (None, false) => stamp.map(|s| s.version.clone()).unwrap_or_default(),
            },
            folder: local,
            stars: offer.as_ref().map(|o| o.stars),
            offer,
            plugin: Some(p.clone()),
        });
    }
    // Installed this run, loaded at the next start: on Installed already, `Restart to finish`.
    for o in offers {
        if let Some(id) = built_id(market, &o.key())
            && matches!(
                market.done.get(&id),
                Some(Done::Installed | Done::Installing)
            )
            && installed_from(loaded, o).is_none()
        {
            out.push(Item {
                tab: Tab::Installed,
                ..out
                    .iter()
                    .find(|i| i.key == Key::Offer(o.key()))
                    .cloned()
                    .expect("offered")
            });
        }
    }
    // Added to the local list since Artoo started.
    for entry in &loaded.local {
        let loaded_now =
            (loaded.plugins.iter()).any(|p| matches!(&p.origin, Origin::Local(e) if e == entry));
        if !loaded_now {
            let name = (entry.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(Item {
                key: Key::Added(entry.clone()),
                tab: Tab::Local,
                id: name.clone(),
                name,
                author: String::new(),
                about: tilde(entry),
                folder: true,
                stars: None,
                offer: None,
                plugin: None,
            });
        }
    }
    out
}

/// Whether every word typed is in the row's name, what it does or who wrote it.
fn matches(item: &Item, typed: &str) -> bool {
    let hay = format!("{} {} {}", item.name, item.about, item.author).to_lowercase();
    typed
        .split_whitespace()
        .all(|w| hay.contains(&w.to_lowercase()))
}

/// What a row's right edge holds: the one thing it asks for most (Design round 97, A8): its update, else what it needs,
/// else Enable, else Disable.
#[derive(Clone, PartialEq, Debug)]
enum Act {
    Install,
    /// Installing, or its build being read first.
    Progress,
    /// It failed, and why.
    TryAgain(String),
    Restart,
    Update(String),
    /// No build to install: what its button says, and why.
    NoBuild(String, String),
    Installed,
    /// A plugin it needs, by name, got first: what that one is to have done.
    Need(Fix, String),
    /// On (`Disable`) or off (`Enable`), as the next start reads it.
    Flip(bool),
    Nothing,
}

/// What a plugin needed by another is to have done, so the other runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fix {
    Install,
    Enable,
    Update,
}

impl Fix {
    fn label(self) -> &'static str {
        match self {
            Fix::Install => "Install",
            Fix::Enable => "Enable",
            Fix::Update => "Update",
        }
    }
}

/// A plugin another needs, found by the contract it offers.
struct Need {
    /// `Jira`; with a build that offers another version of the contract, `a newer Jira`.
    name: String,
    /// Installed, or offered; none when no source has it.
    item: Option<Item>,
    /// It runs, or does once Artoo restarts.
    met: bool,
}

/// Whether `p` runs at the next start, as far as it alone goes.
fn runs(p: &Plugin, loaded: &Loaded) -> bool {
    !loaded.off.contains(&p.id()) && !matches!(p.state, State::Refused(_))
}

/// What `p` needs (`jira.issues@1`), each found: among the installed plugins by what they provide, else among the ones
/// offered by the contract's first word, the plugin's own id (`jira`).
fn needs_of(p: &Plugin, all: &[Item], loaded: &Loaded, market: &Market) -> Vec<Need> {
    let item_of = |q: &Plugin| {
        all.iter()
            .find(|i| i.plugin.as_ref().is_some_and(|p| p.path == q.path))
            .cloned()
    };
    let provides = |q: &Plugin, test: &dyn Fn(&str) -> bool| {
        q.stamp
            .as_ref()
            .is_some_and(|s| s.provides.iter().any(|c| test(c)))
    };
    let mut needs: Vec<Need> = Vec::new();
    for contract in p.stamp.iter().flat_map(|s| s.requires.iter()) {
        let (words, major) = contract.split_once('@').unwrap_or((contract, ""));
        let id = words.split('.').next().unwrap_or(words);
        let mut offering: Vec<&Plugin> = (loaded.plugins.iter())
            .filter(|q| provides(q, &|c| c == contract))
            .collect();
        offering.sort_by_key(|q| !runs(q, loaded));
        let need = if let Some(q) = offering.first() {
            let item = item_of(q);
            Need {
                name: item.as_ref().map_or_else(|| q.id(), |i| i.name.clone()),
                item,
                met: runs(q, loaded),
            }
        } else if let Some((q, theirs)) = loaded.plugins.iter().find_map(|q| {
            let offered = q.stamp.as_ref()?.provides.iter();
            let theirs = offered
                .filter_map(|c| c.split_once('@'))
                .find(|c| c.0 == words)?;
            Some((q, theirs.1.to_owned()))
        }) {
            // Installed, at another version of the contract.
            let number = |v: &str| v.parse::<u64>().unwrap_or(0);
            let than = if number(major) > number(&theirs) {
                "newer"
            } else {
                "older"
            };
            let item = item_of(q);
            Need {
                name: format!(
                    "{} {}",
                    if than == "older" {
                        "an older"
                    } else {
                        "a newer"
                    },
                    item.as_ref().map_or_else(|| q.id(), |i| i.name.clone())
                ),
                item,
                met: false,
            }
        } else {
            let item = (all.iter())
                .filter(|i| i.tab == Tab::Discover)
                .find(|i| i.offer.as_ref().is_some_and(|o| offers(o, id, market)))
                .cloned();
            let mut letters = id.chars();
            let named = letters
                .next()
                .map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect());
            Need {
                name: item.as_ref().map_or(named, |i| i.name.clone()),
                item,
                met: false,
            }
        };
        if !needs.iter().any(|n| n.name == need.name) {
            needs.push(need);
        }
    }
    needs
}

/// Whether `offer` is the plugin of id `id`: its build says so, or its repository's name does (`artoo-jira`).
fn offers(offer: &Offer, id: &str, market: &Market) -> bool {
    match built_id(market, &offer.key()) {
        Some(built) => built == id,
        None => {
            let name = offer.repo.rsplit('/').next().unwrap_or_default();
            name.trim_start_matches("artoo-").eq_ignore_ascii_case(id)
        }
    }
}

/// The plugins on that run on `p`: they need a contract it alone offers.
fn needing<'a>(p: &Plugin, loaded: &'a Loaded) -> Vec<&'a Plugin> {
    let Some(stamp) = &p.stamp else {
        return Vec::new();
    };
    let others = |contract: &String| {
        loaded.plugins.iter().any(|q| {
            q.path != p.path
                && runs(q, loaded)
                && q.stamp
                    .as_ref()
                    .is_some_and(|s| s.provides.contains(contract))
        })
    };
    (loaded.plugins.iter())
        .filter(|q| q.path != p.path)
        .filter(|q| {
            q.stamp.as_ref().is_some_and(|s| {
                (s.requires.iter()).any(|c| stamp.provides.contains(c) && !others(c))
            })
        })
        .collect()
}

/// The installed plugins that need `item`, which may be only offered: what its page lists as Needed by.
fn needed_by(item: &Item, all: &[Item], loaded: &Loaded, market: &Market) -> Vec<Item> {
    let same = |need: &Need| match (&need.item, &item.plugin, &item.offer) {
        (Some(n), Some(p), _) if n.plugin.is_some() => {
            n.plugin.as_ref().is_some_and(|q| q.path == p.path)
        }
        (Some(n), _, Some(o)) => n.offer.as_ref().is_some_and(|q| q.key() == o.key()),
        _ => false,
    };
    (all.iter())
        .filter(|i| i.tab != Tab::Discover)
        .filter(|i| {
            i.plugin
                .as_ref()
                .is_some_and(|p| needs_of(p, all, loaded, market).iter().any(same))
        })
        .cloned()
        .collect()
}

/// `Jira`, `Jira and Tasks`, `Jira, Tasks and Notes`.
fn listed_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Why a plugin does not run, for the line under its name; none when it does, or was turned off on purpose.
fn fault(item: &Item, all: &[Item], loaded: &Loaded, market: &Market) -> Option<String> {
    let p = item.plugin.as_ref()?;
    // A folder not built yet is no fault: it is being written.
    p.stamp.as_ref()?;
    match &p.state {
        State::Struck if loaded.off.contains(&p.id()) => Some("Stopped Artoo twice".to_owned()),
        State::Refused(_) if loaded.off.contains(&p.id()) => None,
        State::Refused(why) => {
            let needs = needs_of(p, all, loaded, market);
            let missing: Vec<String> = (needs.iter())
                .filter(|n| !n.met)
                .map(|n| n.name.clone())
                .collect();
            if !missing.is_empty() {
                Some(format!("Needs {}", listed_names(&missing)))
            } else if needs.is_empty() {
                Some(format!("Not running: {why}"))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn act_of(item: &Item, cx: &App) -> Act {
    let (loaded, market) = (cx.global::<Loaded>(), cx.global::<Market>());
    act_in(item, &items(cx), loaded, market)
}

/// `item`'s action, what it needs counted.
fn act_in(item: &Item, all: &[Item], loaded: &Loaded, market: &Market) -> Act {
    let own = own_act(item, loaded, market);
    let Some(p) = &item.plugin else {
        return own;
    };
    if own != Act::Flip(true) || !matches!(p.state, State::Refused(_)) {
        return own;
    }
    let needs = needs_of(p, all, loaded, market);
    if needs.is_empty() {
        return own;
    }
    let Some(need) = needs.iter().find(|n| !n.met) else {
        // What it needs runs from the next start, and it with that.
        return Act::Restart;
    };
    // The first missing: a plugin's own action, so two that need each other end here.
    match need.item.as_ref().map(|i| (own_act(i, loaded, market), i)) {
        Some((Act::Install | Act::TryAgain(_), i)) => Act::Need(Fix::Install, i.name.clone()),
        Some((Act::Update(_), i)) => Act::Need(Fix::Update, i.name.clone()),
        Some((Act::Flip(false), i)) => Act::Need(Fix::Enable, i.name.clone()),
        Some((act @ (Act::Progress | Act::Restart), _)) => act,
        _ => own,
    }
}

/// `item`'s action by itself, what it needs left out.
fn own_act(item: &Item, loaded: &Loaded, market: &Market) -> Act {
    let done_act = |id: &str| match market.done.get(id) {
        Some(Done::Installing) => Some(Act::Progress),
        Some(Done::Installed | Done::Removed) => Some(Act::Restart),
        Some(Done::Failed(why)) => Some(Act::TryAgain(why.clone())),
        None => None,
    };
    if let Some(p) = &item.plugin {
        let id = p.id();
        // One being written is turned on and off as an installed one is (the owner, 2026-12-05), by the id it is built
        // with; nothing to update.
        if item.tab != Tab::Local {
            if let Some(act) = done_act(&id) {
                return act;
            }
            if let Some(update) = market.updates.get(&id) {
                return Act::Update(update.version.clone());
            }
        }
        // Not built yet, or the second of an id, whose switch is the first's.
        let second = (loaded.plugins.iter())
            .find(|q| q.id() == id)
            .is_some_and(|first| first.path != p.path);
        if p.stamp.is_none() || second {
            return Act::Nothing;
        }
        return Act::Flip(!loaded.off.contains(&id));
    }
    let Some(offer) = &item.offer else {
        return Act::Nothing;
    };
    if let Some(p) = installed_from(loaded, offer) {
        let id = p.id();
        return done_act(&id).unwrap_or_else(|| match market.updates.get(&id) {
            Some(update) => Act::Update(update.version.clone()),
            None => Act::Installed,
        });
    }
    if market.starting.contains(&offer.key()) {
        return Act::Progress;
    }
    match market.details.get(&offer.key()) {
        Some(Read::Got(d)) => match &d.build {
            Build::Ready { id, .. } => done_act(id).unwrap_or(Act::Install),
            build => Act::NoBuild(
                match build {
                    Build::Elsewhere(_) => format!("Not for {}", market::this_system()),
                    _ => "No build".to_owned(),
                },
                no_build(build),
            ),
        },
        _ => Act::Install,
    }
}

/// Where a trust question stands: under the button that opened it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Beside {
    /// The list's row.
    Row,
    /// The page's head.
    Head,
    /// The page's row of a plugin it needs.
    Needed,
}

/// The trust question up (`Market::question` says for which repository): where, and the plugin it installs.
#[derive(Clone)]
struct Asked {
    /// The row, or the page's plugin, it was asked from.
    at: Key,
    beside: Beside,
    item: Item,
}

/// The page: what is typed, the tab, the sort, the row picked.
pub(crate) struct Page {
    frame: Rc<dyn Frame>,
    pub(crate) tab: Tab,
    sort: Sort,
    text: String,
    area: Area,
    picked: Option<Key>,
    /// Where Sources' and the order's buttons were drawn last: their menus hang under them (The Design's 246).
    tools_at: Rc<std::cell::Cell<[Option<gpui::Bounds<gpui::Pixels>>; 2]>>,
    /// Shown once this run: the tab was chosen.
    shown: Rc<std::cell::Cell<bool>>,
    /// The search asked for, by a press in its field or ⌘F: only then is it open and takes the keyboard (Design
    /// draws the page with its field not lit); let go empty, it waits again.
    armed: Rc<std::cell::Cell<bool>>,
    asked: Option<Asked>,
    /// The plugins gone into from the row picked, a dependency at a time (`PluginRoute`): the last one's page is shown.
    inside: Vec<Key>,
    /// The question before a plugin others need is turned off.
    stopping: Entity<Stopping>,
    /// Install pressed here while its build is read: GitHub's limit may keep it from being read (`met_limit`).
    pressed: Option<Offer>,
    scroll: ScrollHandle,
    /// The search has the keyboard, as the page last drew: its field is the bar's, which reads no tab's state.
    searching: bool,
}

impl Page {
    fn new(frame: Rc<dyn Frame>, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Loaded>(|_, cx| cx.notify()).detach();
        cx.observe_global::<Market>(|p, cx| {
            p.met_limit(cx);
            cx.notify();
        })
        .detach();
        let stopping = cx.new(|_| Stopping {
            frame: frame.clone(),
            open: Rc::default(),
            shown: None,
        });
        Self {
            frame,
            tab: Tab::default(),
            sort: Sort::default(),
            text: String::new(),
            area: Area::default(),
            picked: None,
            tools_at: Rc::default(),
            shown: Rc::default(),
            armed: Rc::default(),
            asked: None,
            inside: Vec::new(),
            stopping,
            pressed: None,
            searching: false,
            scroll: ScrollHandle::new(),
        }
    }

    fn typed(&self) -> bool {
        !self.text.trim().is_empty()
    }

    /// The rows listed now: the tab's, or every tab's that match what is typed; in the sort's order.
    fn listed(&self, cx: &App) -> Vec<Item> {
        let all = items(cx);
        let mut list: Vec<Item> = if self.typed() {
            // One installed from the market is its Installed row, not its Discover one too.
            let covered: Vec<String> = (all.iter())
                .filter(|i| i.tab != Tab::Discover)
                .filter_map(|i| i.offer.as_ref().map(Offer::key))
                .collect();
            let mut seen: Vec<Key> = Vec::new();
            (all.into_iter())
                .filter(|i| matches(i, &self.text))
                .filter(|i| {
                    i.tab != Tab::Discover
                        || !i.offer.as_ref().is_some_and(|o| covered.contains(&o.key()))
                })
                .filter(|i| {
                    let fresh = !seen.contains(&i.key);
                    seen.push(i.key.clone());
                    fresh
                })
                .collect()
        } else {
            all.into_iter().filter(|i| i.tab == self.tab).collect()
        };
        if self.tab == Tab::Local && !self.typed() {
            return list;
        }
        match self.sort {
            Sort::Stars => list.sort_by_key(|i| std::cmp::Reverse(i.stars.unwrap_or(0))),
            Sort::Updated => {
                list.sort_by_key(|i| std::cmp::Reverse(i.offer.as_ref().map_or(0, |o| o.pushed)))
            }
            Sort::Name => list.sort_by_key(|i| i.name.to_lowercase()),
        }
        // The team's first on Discover, GitHub's after (Sources, #179).
        if self.tab == Tab::Discover && !self.typed() {
            list.sort_by_key(|i| i.offer.as_ref().is_none_or(|o| o.host.is_empty()));
        }
        // Updates first on Installed (P10).
        if self.tab == Tab::Installed && !self.typed() {
            list.sort_by_key(|i| !matches!(act_of(i, cx), Act::Update(_)));
        }
        list
    }

    /// Each tab's count: its rows, or its matches while words are typed.
    fn counts(&self, cx: &App) -> [usize; 3] {
        let all = items(cx);
        let typed = self.typed();
        Tab::ALL.map(|tab| {
            let mut keys: Vec<&Key> = Vec::new();
            for i in all
                .iter()
                .filter(|i| i.tab == tab && (!typed || matches(i, &self.text)))
            {
                if !keys.contains(&&i.key) {
                    keys.push(&i.key);
                }
            }
            keys.len()
        })
    }

    /// The row picked, the first when none is or it is gone.
    fn picked_of<'a>(&self, list: &'a [Item]) -> Option<&'a Item> {
        (self.picked.as_ref())
            .and_then(|k| list.iter().find(|i| i.key == *k))
            .or_else(|| list.first())
    }

    /// The plugin whose page is shown: the dependency gone into, else the row picked.
    fn shown_of(&self, list: &[Item], cx: &App) -> Option<Item> {
        match self.inside.last() {
            Some(key) => items(cx).into_iter().find(|i| i.key == *key),
            None => self.picked_of(list).cloned(),
        }
    }

    /// Dependency `key` of the page shown opened, one step in.
    fn go_in(&mut self, key: Key, cx: &mut Context<Self>) {
        let list = self.listed(cx);
        let mut steps = match self.inside.is_empty() {
            true => self
                .picked_of(&list)
                .map(|i| i.key.clone())
                .into_iter()
                .collect(),
            false => self.inside.clone(),
        };
        // One gone through already is gone back to.
        if let Some(at) = steps.iter().position(|k| *k == key) {
            steps.truncate(at);
        }
        steps.push(key);
        match steps.len() {
            1 => self.frame.open_space(SPACE, cx),
            _ => self.frame.open(PluginRoute { steps }.route(), cx),
        }
    }

    /// Back on the page's own list, from a dependency's page.
    fn leave(&mut self, cx: &mut Context<Self>) {
        if !self.inside.is_empty() {
            self.inside.clear();
            self.frame.open_space(SPACE, cx);
        }
    }

    /// The page on screen. The first time, it opens on Installed when updates wait (P10), and GitHub is searched.
    fn show(&mut self, route: Option<&Route>, cx: &mut Context<Self>) {
        self.inside = route
            .and_then(PluginRoute::from_route)
            .map(|r| r.steps)
            .unwrap_or_default();
        if let Some(first) = self.inside.first().cloned() {
            // Its list too, when it was opened from elsewhere (gone back to, a start).
            if !self.listed(cx).iter().any(|i| i.key == first)
                && let Some(item) = items(cx).into_iter().find(|i| i.key == first)
            {
                self.tab = item.tab;
                self.text.clear();
            }
            self.picked = Some(first);
            self.shown.set(true);
        }
        if !self.shown.get() {
            self.shown.set(true);
            if market::waiting(cx) > 0 {
                self.tab = Tab::Installed;
            }
        }
        market::opened(cx);
        // The search waits for a click or ⌘F, as Design draws the page: its field not lit on arrival.
        self.read_picked(cx);
        cx.notify();
    }

    /// The picked row's releases and README read, once.
    fn read_picked(&mut self, cx: &mut Context<Self>) {
        let list = self.listed(cx);
        let shown = self.shown_of(&list, cx);
        let repo = shown.as_ref().and_then(|i| {
            (i.offer.as_ref().map(|o| (o.repo.clone(), o.host.clone()))).or_else(|| {
                (i.plugin.as_ref()?.stamp.as_ref())
                    .and_then(|s| market::github_repo(&s.repository))
                    .map(|r| (r, String::new()))
            })
        });
        if let Some((repo, host)) = repo {
            market::read(&repo, &host, cx);
        }
    }

    fn pick(&mut self, key: Key, cx: &mut Context<Self>) {
        self.leave(cx);
        if self.picked.as_ref() != Some(&key) {
            let market = cx.global_mut::<Market>();
            market.question = None;
        }
        self.picked = Some(key);
        self.read_picked(cx);
        cx.notify();
    }

    fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.leave(cx);
        self.tab = tab;
        self.text.clear();
        self.area = Area::default();
        self.picked = None;
        self.read_picked(cx);
        cx.notify();
    }

    fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.leave(cx);
        self.text = text;
        self.picked = None;
        self.read_picked(cx);
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// ↑ (`false`) or ↓: the next row picked, kept in view.
    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let list = self.listed(cx);
        if list.is_empty() {
            return;
        }
        let at = (self.picked.as_ref())
            .and_then(|k| list.iter().position(|i| i.key == *k))
            .unwrap_or(0);
        let next = if down {
            (at + 1).min(list.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.scroll.scroll_to_item(next);
        self.pick(list[next].key.clone(), cx);
    }

    /// ↵: the question's Install while it is up, else the shown page's action.
    fn enter(&mut self, cx: &mut Context<Self>) {
        let list = self.listed(cx);
        let Some(item) = self.shown_of(&list, cx) else {
            return;
        };
        if cx.global::<Market>().question.is_some()
            && let Some(offer) = self.asked.as_ref().and_then(|a| a.item.offer.clone())
        {
            self.install(&offer, cx);
            return;
        }
        self.act(&item, Beside::Head, cx);
    }

    /// Esc in the search: the question goes, then what is typed; the field lets the keyboard go once both are.
    fn escape(&mut self, cx: &mut Context<Self>) -> Typed {
        if cx.global::<Market>().question.is_some() {
            cx.global_mut::<Market>().question = None;
            return Typed::Kept;
        }
        if !self.text.is_empty() {
            self.set_text(String::new(), cx);
            self.area = Area::default();
            return Typed::Kept;
        }
        Typed::Leave
    }

    fn key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        let mut text = self.text.clone();
        match input::edit(&mut text, &mut self.area.edit, &event.keystroke, cx) {
            Edit::Changed => {
                self.set_text(text, cx);
                Typed::Kept
            }
            Edit::Selected => {
                cx.notify();
                Typed::Kept
            }
            Edit::Enter { .. } => {
                self.enter(cx);
                Typed::Kept
            }
            Edit::Escape => self.escape(cx),
            Edit::Ignored => Typed::Kept,
        }
    }

    /// What a row's action does (P5): Install asks the first time from an author; an update never asks. What it needs
    /// first has that done to it instead.
    fn act(&mut self, item: &Item, beside: Beside, cx: &mut Context<Self>) {
        match act_of(item, cx) {
            Act::Install | Act::TryAgain(_) => self.get(item, item.key.clone(), beside, cx),
            Act::Update(_) => update(item, cx),
            Act::Flip(_) => self.flip(item, cx),
            Act::Need(fix, _) => {
                let first = item.plugin.as_ref().and_then(|p| {
                    let (loaded, market) = (cx.global::<Loaded>(), cx.global::<Market>());
                    let needs = needs_of(p, &items(cx), loaded, market);
                    needs.into_iter().find(|n| !n.met)?.item
                });
                let Some(first) = first else {
                    return;
                };
                match fix {
                    Fix::Update => update(&first, cx),
                    Fix::Enable => self.flip(&first, cx),
                    Fix::Install => {
                        // The page has no such button in its head: the question is under the needed one's row.
                        let beside = match beside {
                            Beside::Head => Beside::Needed,
                            beside => beside,
                        };
                        self.get(&first, item.key.clone(), beside, cx)
                    }
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// `offer` installed; when GitHub's limit keeps its build from being read, signing in first, then it goes on (Design
    /// round 103, A4).
    fn install(&mut self, offer: &Offer, cx: &mut Context<Self>) {
        let market = cx.global::<Market>();
        let known = matches!(market.details.get(&offer.key()), Some(Read::Got(_)));
        let public = !known && offer.host.is_empty();
        if public && market.limit().is_some_and(|l| l.lifts) {
            cx.global_mut::<Market>().question = None;
            return self.sign_in_to_install(offer.clone(), cx);
        }
        self.pressed = public.then(|| offer.clone());
        market::install_offer(offer, cx);
    }

    /// The build of the one pressed was read, or GitHub's limit kept it from being read: signing in goes on with it then.
    fn met_limit(&mut self, cx: &mut Context<Self>) {
        let market = cx.global::<Market>();
        let Some(offer) = &self.pressed else {
            return;
        };
        if market.starting.contains(&offer.key()) {
            return;
        }
        let stopped = matches!(market.details.get(&offer.key()), Some(Read::Failed(_)))
            && market.limit().is_some_and(|l| l.lifts);
        let offer = self.pressed.take().filter(|_| stopped);
        if let Some(offer) = offer {
            self.sign_in_to_install(offer, cx);
        }
    }

    fn sign_in_to_install(&self, offer: Offer, cx: &mut Context<Self>) {
        self.sign_in(Rc::new(move |cx| market::install_offer(&offer, cx)), cx);
    }

    /// Signing in on GitHub, over the page; `then` once it is done.
    fn sign_in(&self, then: Rc<dyn Fn(&mut App)>, cx: &mut Context<Self>) {
        if let Some(connect) = self.frame.services().get::<Rc<dyn Connect>>() {
            cx.defer(move |cx| connect.lift(then, cx));
        }
    }

    /// `item` installed, asked first when its author is new; the question stands `beside` what was pressed on `at`.
    fn get(&mut self, item: &Item, at: Key, beside: Beside, cx: &mut Context<Self>) {
        let Some(offer) = &item.offer else {
            return;
        };
        if cx.global::<Market>().trusted.contains(&offer.trust_key()) {
            self.install(offer, cx);
            return;
        }
        if beside == Beside::Row {
            self.leave(cx);
            self.picked = Some(at.clone());
        }
        self.asked = Some(Asked {
            at,
            beside,
            item: item.clone(),
        });
        market::read(&offer.repo, &offer.host, cx);
        cx.global_mut::<Market>().question = Some(offer.key());
    }

    /// Enable or Disable: one that others run on asks before it is turned off (Design round 97, A9).
    fn flip(&mut self, item: &Item, cx: &mut Context<Self>) {
        let Some(p) = &item.plugin else {
            return;
        };
        let loaded = cx.global::<Loaded>();
        let on = !loaded.off.contains(&p.id());
        let with: Vec<(String, String)> = match on {
            true => (needing(p, loaded).into_iter())
                .filter(|q| runs(q, loaded))
                .map(|q| {
                    let name = q.stamp.as_ref().map_or_else(|| q.id(), |s| s.name.clone());
                    (q.id(), name)
                })
                .collect(),
            false => Vec::new(),
        };
        if with.is_empty() {
            state::flip(&p.id(), cx);
            return;
        }
        let asks = Stops {
            id: p.id(),
            name: item.name.clone(),
            with,
        };
        self.stopping.update(cx, |s, cx| s.show(asks, cx));
        self.frame.redraw(cx);
    }

    /// The trust question, when it is up beside `beside` for `key`: the plugin it installs.
    fn asks(&self, key: &Key, beside: Beside, cx: &App) -> Option<Item> {
        let question = cx.global::<Market>().question.as_ref()?;
        let asked = self.asked.as_ref()?;
        (asked.at == *key
            && asked.beside == beside
            && asked
                .item
                .offer
                .as_ref()
                .is_some_and(|o| o.key() == *question))
        .then(|| asked.item.clone())
    }

    /// A row's right click: Install or Update, Disable, Remove, Open repository.
    fn row_menu(&mut self, item: &Item, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let act = act_of(item, cx);
        let mut first = Vec::new();
        let on = |item: &Item, f: fn(&mut Page, &Item, &mut Context<Page>)| {
            let (this, item) = (this.clone(), item.clone());
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |p, cx| f(p, &item, cx)).ok();
            }
        };
        match act {
            Act::Install | Act::TryAgain(_) => first.push(MenuItem::new(
                "Install",
                on(item, |p, i, cx| p.act(i, Beside::Row, cx)),
            )),
            Act::Update(_) => first.push(MenuItem::new(
                "Update",
                on(item, |p, i, cx| p.act(i, Beside::Row, cx)),
            )),
            Act::Need(fix, ref name) => first.push(MenuItem::new(
                format!("{} {name}", fix.label()),
                on(item, |p, i, cx| p.act(i, Beside::Row, cx)),
            )),
            _ => {}
        }
        if let Some(p) = &item.plugin
            && p.stamp.is_some()
            && (item.tab == Tab::Installed || matches!(act, Act::Flip(_) | Act::Need(..)))
        {
            let off = cx.global::<Loaded>().off.contains(&p.id());
            first.push(MenuItem::new(
                if off { "Enable" } else { "Disable" },
                on(item, |p, i, cx| p.flip(i, cx)),
            ));
            if item.tab == Tab::Installed {
                first.push(
                    MenuItem::new("Remove", on(item, |_, i, cx| remove(i, cx))).icon("trash"),
                );
            }
        }
        let mut groups = vec![first];
        if let Some(url) = repository_url(item) {
            groups.push(vec![MenuItem::new("Open repository", move |_, cx| {
                cx.open_url(&url)
            })]);
        }
        groups.retain(|g| !g.is_empty());
        if !groups.is_empty() {
            self.frame.menu(at, groups, cx);
        }
    }

    fn sort_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let items = move |cx: &App| {
            let now = this.upgrade().map(|p| p.read(cx).sort);
            let items = (Sort::ALL.into_iter())
                .map(|sort| {
                    let this = this.clone();
                    MenuItem::new(sort.label(), move |_, cx| {
                        this.update(cx, |p, cx| {
                            p.sort = sort;
                            cx.notify();
                        })
                        .ok();
                    })
                    .checked(now == Some(sort))
                })
                .collect();
            vec![items]
        };
        self.frame.live_menu(at, Rc::new(items), cx);
    }
}

/// An installed plugin's update installed.
fn update(item: &Item, cx: &mut App) {
    let market = cx.global::<Market>();
    let id = match (&item.plugin, &item.offer) {
        (Some(p), _) => Some(p.id()),
        (None, Some(o)) => installed_from(cx.global::<Loaded>(), o).map(Plugin::id),
        _ => None,
    };
    let Some((id, zip)) = id.and_then(|id| market.updates.get(&id).map(|u| (id, u.zip.clone())))
    else {
        return;
    };
    market::install(id, zip, cx);
}

/// An installed plugin removed at the next start; a local one off the list.
fn remove(item: &Item, cx: &mut App) {
    let Some(p) = &item.plugin else {
        if let Key::Added(entry) = &item.key {
            state::remove_local(entry, cx);
        }
        return;
    };
    match &p.origin {
        Origin::Local(entry) => state::remove_local(entry, cx),
        Origin::Installed => {
            let folder = (p.path.parent())
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned());
            if let Some(id) = folder {
                market::remove(&id, cx);
            }
        }
        Origin::Env => {}
    }
}

/// Where a row's repository is on GitHub.
fn repository_url(item: &Item) -> Option<String> {
    (item.offer.as_ref().map(|o| o.url.clone())).or_else(|| {
        let s = item.plugin.as_ref()?.stamp.as_ref()?;
        (!s.repository.is_empty()).then(|| s.repository.clone())
    })
}

/// `1.2k` for 1204 stars; the number itself under a thousand.
fn short_count(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..10_000 => {
            let tenths = (n + 50) / 100;
            if tenths.is_multiple_of(10) {
                format!("{}k", tenths / 10)
            } else {
                format!("{}.{}k", tenths / 10, tenths % 10)
            }
        }
        _ => format!("{}k", (n + 500) / 1000),
    }
}

/// `1,204`.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How long ago, as a version's age says it: `today`, `yesterday`, `3 days ago`, `2 weeks ago`, `5 months ago`.
fn age(time: i64) -> String {
    let days = (artoo_ui_kit::format::now() - time).max(0) / 86_400;
    let plural = |n: i64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match days {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        2..14 => plural(days, "day"),
        14..60 => plural(days / 7, "week"),
        60..730 => plural(days / 30, "month"),
        _ => plural(days / 365, "year"),
    }
}

/// A row's mark: the first letter of its name on a hue taken from its id (P10).
fn mark(item: &Item, size: f32) -> gpui::Div {
    let letter: String = item
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    monogram(&letter, hue(&item.id), size)
}

fn faint(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(12.))
        .text_color(theme::faint())
        .child(text.into())
}

/// Where a plugin others need stands, in the row's end: `Running` with its dot, else in quiet words.
fn standing(text: &'static str, runs: bool) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .children(runs.then(|| components::dot_in(theme::added())))
        .child(text)
        .into_any_element()
}

/// A plugin others may need, as `standing` says it.
fn standing_of(p: &Plugin, loaded: &Loaded) -> AnyElement {
    match &p.state {
        State::On => standing("Running", true),
        State::Refused(_) if !loaded.off.contains(&p.id()) => standing("Not running", false),
        _ => standing("Off", false),
    }
}

/// This machine as a build is made for it, in words (The Design's 234): `macOS, Apple silicon`.
fn machine() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "macOS, Apple silicon",
        ("macos", _) => "macOS, Intel",
        ("windows", "aarch64") => "Windows, Arm",
        ("windows", _) => "Windows, x64",
        ("linux", "aarch64") => "Linux, Arm",
        _ => "Linux, x64",
    }
}

/// An Artoo release (`2.1`, `2.10.3`) as numbers, to find the newest.
fn release_key(release: &str) -> Vec<u64> {
    release
        .split('.')
        .map(|n| n.trim().parse().unwrap_or(0))
        .collect()
}

/// Why a plugin with no build for this Artoo cannot be installed: its system is not among the plugin's, or the build is
/// still to come.
fn no_build(build: &Build) -> String {
    match build {
        Build::Elsewhere(on) => format!(
            "Not available for {}: it is for {}",
            market::this_system(),
            on.join(" and ")
        ),
        // Its newest build's Artoo, when it names one.
        Build::Other(releases) => match releases.iter().max_by_key(|r| release_key(r)) {
            Some(need) => format!("No build for Artoo {ARTOO}: its newest needs {need}"),
            None => format!("No build for Artoo {ARTOO} yet"),
        },
        Build::Ready { .. } | Build::Nothing => format!("No build for Artoo {ARTOO} yet"),
    }
}

/// Install, waiting: a plugin with no build for this Artoo (Design round 74 B3); `why` on hover.
fn waiting_install(why: String) -> AnyElement {
    components::button_with(
        "plugin-install-page",
        components::Kind::Primary,
        components::Size::Bar,
        None,
        "Install",
    )
    .opacity(0.45)
    .cursor_default()
    .tip(why)
    .into_any_element()
}

fn state_glyph(
    id: impl Into<gpui::ElementId>,
    glyph: &'static str,
    color: Rgba,
    title: &'static str,
    line: Option<String>,
) -> AnyElement {
    let el = div()
        .id(id)
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon(glyph).size(px(16.)).text_color(color));
    match line {
        Some(line) => el.tip_two(title, line),
        None => el.tip(title),
    }
    .into_any_element()
}

/// The detail head's `Restart to finish`: the row's glyph, its sentence two lines in the tooltip.
fn restart_glyph(id: &'static str, item: &Item) -> AnyElement {
    state_glyph(
        id,
        "refresh-cw",
        theme::accent(),
        "Restart to finish",
        Some(format!(
            "Restart Artoo, in the bar above, applies it to {}",
            item.name
        )),
    )
}

/// A thin bar in a button's place while it installs.
fn progress() -> AnyElement {
    artoo_ui_kit::motion::breathe(
        "plugin-progress",
        div()
            .w(px(56.))
            .h(px(4.))
            .rounded_full()
            .bg(theme::hover())
            .child(div().w(px(28.)).h_full().rounded_full().bg(theme::accent())),
    )
}

/// The button of a row's action, 72 px wide at least: what it is for filled (Install), the rest outlined.
fn row_button(
    id: impl Into<gpui::ElementId>,
    label: &str,
    primary: bool,
) -> gpui::Stateful<gpui::Div> {
    use components::{Kind, Size};
    let kind = if primary {
        Kind::Primary
    } else {
        Kind::Outlined
    };
    components::button_with(id, kind, Size::Row, None, label)
        .min_w(px(72.))
        .justify_center()
}

/// A state where a row's button stands (`Installed`, `No build`): its words on a button that cannot be pressed.
fn state_button(id: impl Into<gpui::ElementId>, label: &str) -> gpui::Stateful<gpui::Div> {
    use components::{Kind, Size};
    components::button_off(id, Kind::Outlined, Size::Row)
        .min_w(px(72.))
        .justify_center()
        .child(artoo_ui_kit::words::say(label).into_owned())
}

impl Page {
    /// What a row's end holds for `act`, a press on it answered beside `beside`.
    fn action(
        &self,
        n: usize,
        item: &Item,
        act: &Act,
        beside: Beside,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let acted = item.clone();
        let press = move |button: gpui::Stateful<gpui::Div>, cx: &mut Context<Self>| {
            button
                .on_click(cx.listener(move |p, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    match beside {
                        // A plugin the page's own needs: its question is under this row, the page's kept.
                        Beside::Needed => p.act_needed(&acted, cx),
                        _ => p.act(&acted, beside, cx),
                    }
                }))
                .into_any_element()
        };
        let state = |label: &str, tip: Option<String>| {
            let button = state_button(("plugin-state", n), label);
            match tip {
                Some(tip) => button.tip(tip).into_any_element(),
                None => button.into_any_element(),
            }
        };
        // Install the accent's, the one thing a row is for (the owner, 2026-12-22), and what installs what it needs.
        Some(match act {
            Act::Install => press(row_button(("plugin-install", n), "Install", true), cx),
            Act::Need(fix, name) => press(
                // One word on every row (the owner, 2026-12-26): what of is on the line under the name, and the tip's.
                row_button(("plugin-need", n), fix.label(), *fix == Fix::Install)
                    .tip(format!("{} {name}", fix.label())),
                cx,
            ),
            Act::TryAgain(why) => press(
                row_button(("plugin-again", n), "Try again", false)
                    .tip(format!("Not installed: {why}")),
                cx,
            ),
            Act::Update(version) => press(
                row_button(("plugin-update", n), "Update", false)
                    .tip(format!("Update to {version}")),
                cx,
            ),
            Act::Flip(on) => {
                let label = if *on { "Disable" } else { "Enable" };
                press(row_button(("plugin-flip", n), label, false), cx)
            }
            Act::Progress => progress(),
            // A state is said in words on a button that cannot be pressed, in its place (the owner, 2026-12-22): no
            // glyph for it.
            Act::Restart => state(
                "Restart",
                Some(format!(
                    "Restart Artoo, in the bar above, applies it to {}",
                    item.name
                )),
            ),
            Act::NoBuild(words, why) => state(words, Some(why.clone())),
            Act::Installed => state("Installed", None),
            Act::Nothing => return None,
        })
    }

    /// The action of a plugin the page's own needs, pressed in its row there.
    fn act_needed(&mut self, item: &Item, cx: &mut Context<Self>) {
        let list = self.listed(cx);
        match act_of(item, cx) {
            Act::Install | Act::TryAgain(_) => {
                if let Some(page) = self.shown_of(&list, cx) {
                    self.get(item, page.key, Beside::Needed, cx);
                }
                cx.notify();
            }
            _ => self.act(item, Beside::Needed, cx),
        }
    }

    /// A row of the list (P3): its action over its stars, which stay in Discover; a press picks it.
    fn row(&self, n: usize, item: &Item, picked: bool, cx: &mut Context<Self>) -> AnyElement {
        let act = act_of(item, cx);
        let action = self.action(n, item, &act, Beside::Row, cx);
        let question = (self.asks(&item.key, Beside::Row, cx).filter(|_| picked))
            .map(|asked| self.question(&asked, cx));
        let key = item.key.clone();
        self.row_of(
            n,
            item,
            picked,
            false,
            action,
            question,
            move |p, cx| p.pick(key.clone(), cx),
            cx,
        )
    }

    /// A row's look, in the list and on a page's Dependencies and Needed by: mark, name, what it does — or why it does
    /// not run — and who made it; `end` at the right.
    #[allow(clippy::too_many_arguments)]
    fn row_of(
        &self,
        n: usize,
        item: &Item,
        picked: bool,
        related: bool,
        action: Option<AnyElement>,
        question: Option<AnyElement>,
        press: impl Fn(&mut Page, &mut Context<Page>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let menu = item.clone();
        // On another plugin's page a row says what it does: its end says whether it runs.
        let fault = (!related)
            .then(|| {
                let (loaded, market) = (cx.global::<Loaded>(), cx.global::<Market>());
                fault(item, &items(cx), loaded, market)
            })
            .flatten();
        let stars = item
            .stars
            .filter(|_| item.tab == Tab::Discover && !related)
            .map(|n| {
                div()
                    .id(("plugin-stars", n as usize))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(icons::icon("star").size(px(11.)).text_color(theme::faint()))
                    .child(short_count(n))
                    .tip(format!("{} stars on GitHub", grouped(n)))
            });
        // A private repository shows a lock where the stars would be: only those with access see it (Sources).
        let lock = item
            .offer
            .as_ref()
            .filter(|o| o.private && !related)
            .map(|o| {
                div()
                    .id(("plugin-lock", n))
                    .flex_none()
                    .child(icons::icon("lock").size(px(11.)).text_color(theme::faint()))
                    .tip(format!(
                        "Private · visible to those with access on {}",
                        o.host
                    ))
            });
        let tip = if item.author.is_empty() {
            item.name.clone()
        } else {
            format!("{} by {}", item.name, item.author)
        };
        div()
            .relative()
            .child(
                div()
                    .id(("plugin-row", n))
                    // Each a card of its own, as Design's (round 74 B1, `.plrow`): its edge, the card's fill a step
                    // over the page (The Design's 204).
                    .pl(px(14.))
                    .pr(px(12.))
                    .py(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::card())
                    .cursor_pointer()
                    .when(picked, |s| {
                        s.bg(theme::selected()).border_color(theme::border())
                    })
                    .when(!picked, |s| s.hover(|s| s.bg(theme::hover())))
                    .child(mark(item, 32.))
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
                                    .items_baseline()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text())
                                            .child(item.name.clone()),
                                    )
                                    // Who made it beside its name, smaller and quiet: "Jira by someone" (the owner,
                                    // 2026-12-22, again: not a line of its own).
                                    .when(!item.author.is_empty(), |s| {
                                        s.child(
                                            hover::cut(
                                                ("plugin-row-author", n),
                                                format!("by {}", item.author),
                                            )
                                            .min_w_0()
                                            .text_size(px(11.))
                                            .text_color(theme::faint()),
                                        )
                                    })
                                    .when(
                                        matches!(&item.plugin, Some(p) if p.origin == Origin::Env),
                                        |s| s.child(tag("dev", theme::agent())),
                                    ),
                            )
                            .children(fault.clone().map(|why| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .text_color(theme::attention_text())
                                    .child(
                                        icons::icon("triangle-alert")
                                            .flex_none()
                                            .size(px(12.))
                                            .text_color(theme::attention_text()),
                                    )
                                    .child(hover::cut(("plugin-row-fault", n), why).min_w_0())
                            }))
                            .when(fault.is_none() && !item.about.is_empty(), |s| {
                                s.child(
                                    hover::cut(("plugin-row-about", n), item.about.clone())
                                        .text_size(px(12.))
                                        .text_color(theme::muted())
                                        .when(item.folder, |s| s.font_family(theme::code_font())),
                                )
                            }),
                    )
                    // The action, its stars (or the lock) under it (the owner, 2026-12-22).
                    .when(action.is_some() || stars.is_some() || lock.is_some(), |s| {
                        s.child(
                            div()
                                .flex_none()
                                .min_w(px(72.))
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(6.))
                                .children(action)
                                .children(stars)
                                .children(lock),
                        )
                    })
                    .tip(tip)
                    .on_click(cx.listener(move |p, _: &ClickEvent, _, cx| press(p, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |p, e: &MouseDownEvent, _, cx| {
                            p.row_menu(&menu, e.position, cx)
                        }),
                    ),
            )
            // The question floats over the list, under its row (P5).
            // Deferred: the rows after it are drawn later and would cover it.
            .children(question.map(|q| {
                gpui::deferred(
                    div()
                        .absolute()
                        .top_full()
                        .right(px(14.))
                        .w(px(300.))
                        .child(q),
                )
                .with_priority(1)
            }))
            .into_any_element()
    }

    /// The trust question (P5): asked once an author, beside the Install that opened it.
    fn question(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let offer = item.offer.clone();
        div()
            .id("plugin-question")
            .occlude()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme::float_ring())
            .bg(theme::floating())
            .shadow_lg()
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme::text())
                    .child(RIGHTS),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        bar_button("plugin-question-cancel", "Cancel", "esc", false).on_click(
                            cx.listener(|_, _: &ClickEvent, _, cx| {
                                cx.global_mut::<Market>().question = None;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        bar_button("plugin-question-install", "Install", "↵", true).on_click(
                            cx.listener(move |p, _: &ClickEvent, _, cx| {
                                if let Some(offer) = &offer {
                                    p.install(offer, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// The search's field, at the end of the list's head (P2; Design round 74 B1: after the tabs, Sources and the
    /// order).
    fn field(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.searching;
        let this = cx.weak_entity();
        let field = components::field_frame("plugins-search", active, artoo_ui_kit::height::FIELD)
            .w(px(180.))
            .child(
                icons::icon("search")
                    .size(px(14.))
                    .text_color(theme::faint()),
            )
            .child(self.area.field_of(
                &self.text,
                active,
                "Search plugins",
                false,
                |p: &mut Page| Some(&mut p.area),
                this,
            ))
            // Its key only while ⌘ is held (Design round 76 A1).
            .child(keys::caps(
                if self.text.is_empty() { "⌘F" } else { "esc" },
                keys::On::Plain,
            ));
        let armed = self.armed.clone();
        let field = field.on_mouse_down(gpui::MouseButton::Left, move |_, _, _| armed.set(true));
        input_box(field, SEARCH, &self.frame).into_any_element()
    }

    /// The list under the search, or what stands in its place (P2's states).
    fn list(&self, list: &[Item], cx: &mut Context<Self>) -> AnyElement {
        let market = cx.global::<Market>();
        let discover = !self.typed() && self.tab == Tab::Discover;
        let limit = market.limit();
        let found = matches!(market.found, Found::Got(_));
        let body: AnyElement = match &market.found {
            Found::NotAsked | Found::Asking if discover => div()
                .px(px(16.))
                .pt(px(10.))
                .child(skeleton("plugins-loading", 6))
                .into_any_element(),
            // GitHub's limit, with nothing read (Design round 103, A1): signing in here lifts it; signed in already, only
            // until when.
            Found::Failed(_) if discover && limit.is_some() => {
                let limit = limit.expect("checked");
                let connect = self.frame.services().get::<Rc<dyn Connect>>();
                match connect.filter(|_| limit.lifts) {
                    Some(connect) => connect.limited(limit.until, cx),
                    None => empty_state(
                        "triangle-alert",
                        LIMIT.to_owned(),
                        String::new(),
                        Some(back_at(limit.until).into_any_element()),
                    )
                    .into_any_element(),
                }
            }
            Found::Failed(why) if discover => empty_state(
                "alert",
                "GitHub can't be reached".to_owned(),
                String::new(),
                Some(
                    outline_button("Try again")
                        .id("plugins-again")
                        .tip(why.clone())
                        .on_click(|_: &ClickEvent, _, cx| market::ask(cx))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            _ if list.is_empty() && self.typed() => empty_state(
                "search",
                format!("No plugin matches \u{201c}{}\u{201d}", self.text.trim()),
                String::new(),
                Some(
                    outline_button("Clear search")
                        .id("plugins-clear")
                        .on_click(cx.listener(|p, _: &ClickEvent, _, cx| {
                            p.area = Area::default();
                            p.set_text(String::new(), cx)
                        }))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            _ if list.is_empty() => {
                empty_state("puzzle", "Nothing here".to_owned(), String::new(), None)
                    .into_any_element()
            }
            _ => {
                let picked = self.picked_of(list).map(|i| i.key.clone());
                let team_row = |i: &Item| i.offer.as_ref().is_some_and(|o| !o.host.is_empty());
                // Discover with a team's host: its rows first under `From your team`, then GitHub's under `From
                // GitHub` (Sources, #179); a host not searched is a band over the list (Design round 91, C3).
                let grouped = discover && cx.global::<Market>().team.iter().any(|s| s.on);
                let mut rows: Vec<AnyElement> = Vec::new();
                let mut was: Option<bool> = None;
                for (n, item) in list.iter().enumerate() {
                    let team = team_row(item);
                    if grouped && was != Some(team) {
                        if team {
                            rows.push(source_heading("From your team", true));
                        } else {
                            rows.push(source_heading("From GitHub", false));
                        }
                    }
                    was = Some(team);
                    rows.push(self.row(n, item, picked.as_ref() == Some(&item.key), cx));
                }
                div()
                    .id("plugins-rows")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .px(px(10.))
                    .pt(px(4.))
                    .pb(px(10.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .into_any_element()
            }
        };
        let mut bands: Vec<AnyElement> = self.restart_bar(cx).into_iter().collect();
        if discover {
            bands.extend((limit.filter(|_| found)).map(|limit| self.limit_band(limit, cx)));
            bands.extend(self.not_searched(cx));
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            // At the list's top, as Design draws them (round 91): Restart Artoo (C4), then Discover's hosts not
            // searched (C3), over the field; each band keeps 8 under it, the first 8 over it.
            .when(!bands.is_empty(), |s| {
                s.child(div().pt(px(8.)).flex().flex_col().children(bands))
            })
            .child(body)
            .into_any_element()
    }

    /// GitHub's limit over a list read before it (Design round 103, A3 and A5): what happened, until when, and Sign in when
    /// that lifts it.
    fn limit_band(&self, limit: Limit, cx: &mut Context<Self>) -> AnyElement {
        let end = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(back_at(limit.until))
            .when(limit.lifts, |s| {
                s.child(
                    outline_button("Sign in")
                        .flex_none()
                        .id("plugins-sign-in")
                        .on_click(
                            cx.listener(|p, _: &ClickEvent, _, cx| p.sign_in(Rc::new(|_| {}), cx)),
                        ),
                )
            })
            .into_any_element();
        band(
            "plugins-limit",
            Tone::Warning,
            "triangle-alert",
            LIMIT,
            Some(end),
        )
        .py(px(6.))
        .pr(px(if limit.lifts { 6. } else { 10. }))
        .into_any_element()
    }

    /// A band over the list for each host that is on and could not be searched (Design round 91, C3): the amber
    /// glyph, the host in the code font cut in its middle, why under it, and Accounts.
    fn not_searched(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let failed: Vec<(String, String)> = (cx.global::<Market>().team.iter())
            .filter(|s| s.on)
            .filter_map(|s| match &s.found {
                Found::Failed(why) => Some((s.host.clone(), why.clone())),
                _ => None,
            })
            .collect();
        (failed.into_iter().enumerate())
            .map(|(n, (host, why))| {
                let frame = self.frame.clone();
                let words = div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .min_w_0()
                    .child(
                        hover::name(("plugins-not-searched-host", n), host.clone())
                            .font_family(theme::code_font())
                            .text_size(px(12.)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .child(not_searched_words(&why, &host)),
                    );
                let accounts = band_link(("plugins-accounts", n), "Accounts")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        frame.open_settings(artoo_hosts_api::connect::SETTINGS, cx)
                    })
                    .into_any_element();
                band(
                    ("plugins-not-searched", n),
                    Tone::Warning,
                    "triangle-alert",
                    words,
                    Some(accounts),
                )
                .into_any_element()
            })
            .collect()
    }

    /// Sources' menu under its button: GitHub's public search, always on, and each host with a token, switched on or
    /// off; `Sign in to another host…` is Settings → Accounts.
    fn sources_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        /// A host longer than `most` letters, cut in its middle so its start and its domain stay (Design: a long host
        /// cut in its middle); its whole is in the bin's tooltip.
        fn middle(host: &str, most: usize) -> String {
            let letters: Vec<char> = host.chars().collect();
            if letters.len() <= most {
                return host.to_owned();
            }
            // The domain's last two parts whole (`example.com`) when they fit in half of it.
            let domain = host.rsplitn(3, '.').take(2).map(str::len).sum::<usize>() + 1;
            let tail = if domain <= most / 2 {
                domain
            } else {
                most * 2 / 5
            };
            let head = most - tail - 1;
            let start: String = letters[..head].iter().collect();
            let end: String = letters[letters.len() - tail..].iter().collect();
            format!("{start}…{end}")
        }
        let market = cx.global::<Market>();
        // Design round 91 C2: one line a source; GitHub's public repositories always, ticked; a host added with a red
        // bin, which takes it out of Sources. A host signed in to is offered under them, not searched until added
        // (the owner, 2026-12-22: Accounts and Plugins' hosts are apart).
        let mut items = vec![
            MenuItem::new("Public on GitHub", |_, _| {})
                .icon("globe")
                .note("check", "Always searched")
                .tip_two("Always searched", "Public repositories need no account"),
        ];
        items.extend(market.team.iter().filter(|s| s.on).map(|s| {
            let host = s.host.clone();
            MenuItem::new(middle(&s.host, 26), move |_, cx| {
                market::set_team(&host, false, cx)
            })
            .icon("pull-request")
            .note("trash", format!("Remove {} from Sources", s.host))
            // What it holds and as whom, on the row's hover.
            .tip_two(
                s.host.clone(),
                match s.who.is_empty() {
                    true => s.holds.clone(),
                    false => format!("{} · as @{}", s.holds, s.who),
                },
            )
        }));
        let gone: Vec<MenuItem> = (market.team.iter().filter(|s| !s.on))
            .map(|s| {
                let host = s.host.clone();
                MenuItem::new(format!("Search {}", middle(&s.host, 26)), move |_, cx| {
                    market::set_team(&host, true, cx)
                })
                .icon("plus")
            })
            .collect();
        let frame = self.frame.clone();
        let mut accounts = gone;
        accounts.push(
            MenuItem::new("Sign in to another host…", move |_, cx| {
                frame.open_settings(artoo_hosts_api::connect::SETTINGS, cx)
            })
            .icon("plus"),
        );
        self.frame.titled_menu(
            at,
            vec![(Some("Search for plugins on"), items), (None, accounts)],
            cx,
        );
    }

    /// One fact of a plugin's page: its glyph and its value, in one row with the others; what it is, in its tooltip
    /// (Design round 74 B2: the titles' row goes).
    fn fact(label: &'static str, value: AnyElement, last: bool) -> AnyElement {
        let glyph = match label {
            "Source" => Some("lock"),
            "Stars" => Some("star"),
            "Downloads" => Some("download"),
            "Version" => Some("tag"),
            "Kind" => Some("palette"),
            "License" => Some("scale"),
            "Loaded" => Some("info"),
            "Folder" => Some("folder"),
            "Built" => Some("clock"),
            _ => None,
        };
        // Said by its own tooltip, which says more.
        let own_tip = label == "For this Artoo";
        div()
            .id(SharedString::from(format!("plugin-fact-{label}")))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .when(!last, |s| s.mr(px(18.)))
            .text_size(px(13.))
            .text_color(theme::text())
            .children(glyph.map(|g| icons::icon(g).size(px(13.)).text_color(theme::muted())))
            .child(value)
            .when(!own_tip, |s| s.tip(label))
            .into_any_element()
    }

    /// The selected plugin's page (P4): its head with the one action, its facts, its README.
    fn detail(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let market = cx.global::<Market>();
        let repo = (item.offer.as_ref().map(Offer::key)).or_else(|| {
            (item.plugin.as_ref()?.stamp.as_ref()).and_then(|s| market::github_repo(&s.repository))
        });
        let read = repo.as_ref().and_then(|r| market.details.get(r)).cloned();
        let got = match &read {
            Some(Read::Got(d)) => Some(d.clone()),
            _ => None,
        };
        let act = act_of(item, cx);
        let local = item.tab == Tab::Local;
        // The head's one action, at its right.
        let primary: AnyElement = self.primary(item, &act, got.as_ref(), cx);
        let byline = (!item.author.is_empty()).then(|| {
            let url = repository_url(item).unwrap_or_default();
            let shown = url.trim_start_matches("https://").to_owned();
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(6.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(format!("by {} ·", item.author))
                .child(
                    div()
                        .id("plugin-repository")
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .cursor_pointer()
                        .text_color(theme::accent_text())
                        .hover(|s| s.underline())
                        .child(shown)
                        .child(
                            icons::icon("external")
                                .size(px(11.))
                                .text_color(theme::accent_text()),
                        )
                        .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&url)),
                )
        });
        // The button at the head's middle, as The Design's 234 (the owner, 2026-12-22).
        let head = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(mark(item, 48.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child(item.name.clone()),
                            )
                            .when(
                                matches!(&item.plugin, Some(p) if p.origin == Origin::Env),
                                |s| s.child(tag("dev", theme::agent())),
                            ),
                    )
                    .children(byline),
            )
            .child(primary);
        let asked = self.asks(&item.key, Beside::Head, cx).map(|asked| {
            div()
                .flex()
                .justify_end()
                .child(div().w(px(320.)).child(self.question(&asked, cx)))
        });
        // Why it does not run, whole (its row cuts it), then what it needs and what needs it.
        let why = {
            let (loaded, market) = (cx.global::<Loaded>(), cx.global::<Market>());
            fault(item, &items(cx), loaded, market)
                .filter(|_| matches!(&item.plugin, Some(p) if p.state != State::Struck))
        };
        let why = why.map(|why| {
            band(
                "plugin-why",
                Tone::Warning,
                "triangle-alert",
                match why.strip_prefix("Needs ") {
                    Some(what) => format!("Not running: it needs {what}"),
                    None => why,
                },
                None,
            )
            .mx_0()
            .mb_0()
        });
        let related = self.related(item, cx);
        let facts = if local {
            self.local_facts(item, cx)
        } else {
            self.facts(item, got.as_ref(), matches!(read, Some(Read::Reading)), cx)
        };
        let readme: Option<AnyElement> = match &read {
            _ if local => None,
            Some(Read::Reading) => Some(skeleton("plugin-readme", 4)),
            Some(Read::Got(Detail {
                readme: Some(text), ..
            })) => Some(markdown::body(
                without_own_title(text, &item.name),
                true,
                format!("plugin-readme-{}", item.id),
                None,
                self.frame.selecting(cx),
                cx,
            )),
            // The band over the list says why.
            Some(Read::Failed(_)) if cx.global::<Market>().limit().is_some() => None,
            Some(Read::Failed(why)) => {
                Some(faint(format!("The README can't be read: {why}")).into_any_element())
            }
            _ => None,
        };
        div()
            .id("plugin-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.))
            .py(px(22.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(head)
            .children(asked)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_y(px(10.))
                    .py(px(14.))
                    .border_t_1()
                    .border_b_1()
                    .border_color(theme::island_border())
                    .children(facts),
            )
            .children(why)
            .children(related)
            .children(readme)
            .into_any_element()
    }

    /// The plugins `item` needs and the installed ones that need it, as rows (Design rounds 96 and 97): each opens its
    /// page one step in.
    fn related(&self, item: &Item, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let all = items(cx);
        let (needs, by) = {
            let (loaded, market) = (cx.global::<Loaded>(), cx.global::<Market>());
            (
                (item.plugin.as_ref()).map_or_else(Vec::new, |p| needs_of(p, &all, loaded, market)),
                needed_by(item, &all, loaded, market),
            )
        };
        let group = |id: &'static str, title: &'static str, rows: Vec<AnyElement>| {
            (!rows.is_empty()).then(|| {
                div()
                    .id(id)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child(title)
                            .child(
                                div()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(theme::faint())
                                    .child(rows.len().to_string()),
                            ),
                    )
                    .children(rows)
                    .into_any_element()
            })
        };
        let mut dependencies = Vec::new();
        for (n, need) in needs.iter().enumerate() {
            let Some(needed) = &need.item else {
                // No source has it: its name, and that.
                dependencies.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .text_color(theme::text())
                        .child(need.name.clone())
                        .child(faint("Not found in Sources"))
                        .into_any_element(),
                );
                continue;
            };
            let end = match (&needed.plugin, need.met) {
                (Some(p), true) => Some(standing_of(p, cx.global::<Loaded>())),
                _ => {
                    let act = act_of(needed, cx);
                    self.action(n, needed, &act, Beside::Needed, cx)
                }
            };
            let question = (self.asks(&item.key, Beside::Needed, cx))
                .filter(|asked| asked.key == needed.key)
                .map(|asked| self.question(&asked, cx));
            let key = needed.key.clone();
            let press = move |p: &mut Page, cx: &mut Context<Page>| p.go_in(key.clone(), cx);
            dependencies.push(self.row_of(n, needed, false, true, end, question, press, cx));
        }
        let needing = (by.iter().enumerate())
            .map(|(n, other)| {
                let end = (other.plugin.as_ref()).map(|p| standing_of(p, cx.global::<Loaded>()));
                let key = other.key.clone();
                let press = move |p: &mut Page, cx: &mut Context<Page>| p.go_in(key.clone(), cx);
                self.row_of(n, other, false, true, end, None, press, cx)
            })
            .collect();
        group("plugin-needs", "Dependencies", dependencies)
            .into_iter()
            .chain(group("plugin-needed-by", "Needed by", needing))
            .collect()
    }

    /// The head's actions (P4; Design round 97, A8): `Install`; an installed plugin's `Update to 1.3.0`, then `Disable` or
    /// `Enable` and its bin; a local one's the same, its bin taking it off the list.
    fn primary(
        &self,
        item: &Item,
        act: &Act,
        got: Option<&Detail>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let i1 = item.clone();
        let loaded = cx.global::<Loaded>();
        let press = |button: gpui::Stateful<gpui::Div>, cx: &mut Context<Self>| {
            button
                .on_click(cx.listener(move |p, _: &ClickEvent, _, cx| p.act(&i1, Beside::Head, cx)))
                .into_any_element()
        };
        match act {
            Act::Install | Act::TryAgain(_) => {
                // Install waits while there is no build for this Artoo; its facts say why (Design round 74 B3).
                if let Some(d) = got.filter(|d| !matches!(d.build, Build::Ready { .. })) {
                    return waiting_install(no_build(&d.build));
                }
                let words = if matches!(act, Act::TryAgain(_)) {
                    "Try again"
                } else {
                    "Install"
                };
                let tip = match act {
                    Act::TryAgain(why) => format!("Not installed: {why}"),
                    _ => words.to_owned(),
                };
                return press(
                    bar_button("plugin-install-page", words, "", true).tip(tip),
                    cx,
                );
            }
            Act::NoBuild(_, why) => return waiting_install(why.clone()),
            Act::Progress => return div().pt(px(10.)).child(progress()).into_any_element(),
            _ => {}
        }
        // Discover's row of an installed plugin has the plugin's own actions.
        let plugin = item.plugin.clone().or_else(|| {
            let offer = item.offer.as_ref()?;
            installed_from(loaded, offer).cloned()
        });
        let of = Item {
            plugin: plugin.clone(),
            ..item.clone()
        };
        let own = own_act(&of, loaded, cx.global::<Market>());
        let on = plugin
            .as_ref()
            .is_some_and(|p| !loaded.off.contains(&p.id()));
        let removable = match (&item.key, &plugin) {
            (Key::Added(_), _) => true,
            (_, Some(p)) => match &p.origin {
                Origin::Installed => own != Act::Restart,
                Origin::Local(entry) => loaded.local.contains(entry),
                Origin::Env => false,
            },
            _ => false,
        };
        // Taken off the list, or changed this run: it waits for Artoo to restart.
        let waits = matches!(act, Act::Restart)
            || (!removable && matches!(&plugin, Some(p) if matches!(p.origin, Origin::Local(_))));
        let flips = matches!(own, Act::Flip(_) | Act::Update(_))
            && plugin.as_ref().is_some_and(|p| p.stamp.is_some());
        let update = match act {
            Act::Update(version) => Some(press(
                bar_button(
                    "plugin-update-page",
                    &format!("Update to {version}"),
                    "",
                    true,
                ),
                cx,
            )),
            _ => None,
        };
        let (flipped, removed) = (of.clone(), of);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .children(waits.then(|| restart_glyph("plugin-head-state", item)))
            .children(update)
            .when(flips, |s| {
                s.child(
                    components::button_with(
                        "plugin-flip",
                        components::Kind::Outlined,
                        components::Size::Bar,
                        None,
                        if on { "Disable" } else { "Enable" },
                    )
                    .on_click(cx.listener(move |p, _: &ClickEvent, _, cx| p.flip(&flipped, cx))),
                )
            })
            .when(removable, |s| {
                s.child(
                    components::bin_button("plugin-remove", components::Size::Bar)
                        .tip(match item.tab {
                            Tab::Local => "Remove from this list",
                            _ => "Remove",
                        })
                        .on_click(move |_: &ClickEvent, _, cx| remove(&removed, cx)),
                )
            })
            .into_any_element()
    }

    /// A market plugin's facts (P4): Stars, Downloads, Version with its age, License, For this Artoo; Loaded when it
    /// was not.
    fn facts(&self, item: &Item, got: Option<&Detail>, reading: bool, cx: &App) -> Vec<AnyElement> {
        let mut facts: Vec<(&'static str, AnyElement)> = Vec::new();
        let stat = |n: u64| div().child(grouped(n)).into_any_element();
        if let Some(o) = item.offer.as_ref().filter(|o| o.private) {
            facts.push((
                "Source",
                div()
                    .id("plugin-private")
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child("Private")
                    .tip(format!("On {}, visible to those with access", o.host))
                    .into_any_element(),
            ));
        }
        if let Some(stars) = item.stars {
            facts.push(("Stars", stat(stars)));
        }
        // A host's release does not count its downloads.
        if let Some(d) = got.filter(|d| d.from.is_empty()) {
            facts.push(("Downloads", stat(d.downloads)));
        }
        let installed = item
            .plugin
            .as_ref()
            .and_then(|p| p.stamp.as_ref())
            .map(|s| s.version.clone());
        let version = match (installed, got) {
            (Some(v), _) => Some(v),
            (
                None,
                Some(Detail {
                    build: Build::Ready { version, .. },
                    published,
                    ..
                }),
            ) if *published > 0 => Some(format!("{version} · {}", age(*published))),
            (
                None,
                Some(Detail {
                    build: Build::Ready { version, .. },
                    ..
                }),
            ) => Some(version.clone()),
            _ => None,
        };
        if let Some(v) = version {
            facts.push(("Version", div().child(v).into_any_element()));
        }
        // A theme plugin (#275): themes alone, listed in Appearance.
        let themes = (item.plugin.as_ref().map(|p| p.theme)).or(match got.map(|d| &d.build) {
            Some(Build::Ready { theme, .. }) => Some(*theme),
            _ => None,
        });
        if themes == Some(true) {
            facts.push(("Kind", div().child("Themes").into_any_element()));
        }
        if let Some(o) = item.offer.as_ref().filter(|o| !o.license.is_empty()) {
            facts.push(("License", div().child(o.license.clone()).into_any_element()));
        }
        let built = match got.map(|d| &d.build) {
            _ if item.plugin.is_some() => None,
            // A glyph, its words on hover (Design round 74 B2, B3).
            // In a box of its colour's tint, as The Design's 234 draws it.
            Some(Build::Ready { .. }) => Some(
                div()
                    .id("plugin-built")
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .bg(gpui::Rgba {
                        a: 0.14,
                        ..theme::added()
                    })
                    .child(
                        icons::icon("check")
                            .size(px(13.))
                            .text_color(theme::added()),
                    )
                    .tip(format!(
                        "Has a build for this Artoo: {ARTOO}, {}",
                        machine()
                    ))
                    .into_any_element(),
            ),
            Some(build) => Some(
                div()
                    .id("plugin-built")
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .bg(gpui::Rgba {
                        a: 0.14,
                        ..theme::warning()
                    })
                    .child(
                        icons::icon("triangle-alert")
                            .size(px(13.))
                            .text_color(theme::warning()),
                    )
                    .tip(no_build(build))
                    .into_any_element(),
            ),
            None if reading => Some(
                div()
                    .text_color(theme::faint())
                    .child("…")
                    .into_any_element(),
            ),
            None => None,
        };
        if let Some(b) = built {
            facts.push(("For this Artoo", b));
        }
        if let Some(p) = &item.plugin {
            let off = cx.global::<Loaded>().off.contains(&p.id());
            let loaded_now = match &p.state {
                State::Off => Some(("Off".to_owned(), false)),
                State::Struck => Some(("Off · stopped Artoo twice".to_owned(), true)),
                // Why one does not run is the band's under the facts.
                State::On | State::Refused(_) => None,
            };
            if let Some((text, bad)) = loaded_now {
                facts.push((
                    "Loaded",
                    div()
                        .text_color(if bad {
                            theme::attention_text()
                        } else {
                            theme::muted()
                        })
                        .child(text)
                        .into_any_element(),
                ));
            } else if off && p.state == State::On {
                facts.push((
                    "Loaded",
                    div().child("Yes, until Artoo restarts").into_any_element(),
                ));
            }
        }
        let n = facts.len();
        (facts.into_iter().enumerate())
            .map(|(i, (label, value))| Self::fact(label, value, i + 1 == n))
            .collect()
    }

    /// A local plugin's facts (P6): Folder, Built, For this Artoo, this Artoo's plugin SDK in its tooltip.
    fn local_facts(&self, item: &Item, cx: &App) -> Vec<AnyElement> {
        let loaded = cx.global::<Loaded>();
        let folder = div()
            .font_family(theme::code_font())
            .text_size(px(12.))
            .child(item.about.clone())
            .into_any_element();
        let library = item
            .plugin
            .as_ref()
            .filter(|p| p.stamp.is_some())
            .map(|p| p.path.clone());
        let built = (library.as_ref())
            .and_then(|l| std::fs::metadata(l).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| artoo_ui_kit::format::ago(d.as_secs() as i64));
        let sdk = loaded.sdk.clone().unwrap_or_default();
        let (text, color) = match item.plugin.as_ref().map(|p| &p.state) {
            Some(State::Refused(why))
                if item.plugin.as_ref().is_some_and(|p| p.stamp.is_none()) =>
            {
                (why.clone(), theme::attention_text())
            }
            Some(State::Refused(_)) => (
                "Built for another Artoo".to_owned(),
                theme::attention_text(),
            ),
            Some(_) => ("✓ Stamp matches".to_owned(), theme::added()),
            None => ("Loads when Artoo restarts".to_owned(), theme::muted()),
        };
        let matches = div()
            .id("plugin-stamp")
            .text_color(color)
            .child(text)
            .when(!sdk.is_empty(), |s| {
                s.tip(format!("This Artoo's plugin SDK: {sdk}"))
            })
            .into_any_element();
        let mut facts = vec![("Folder", folder)];
        if item.plugin.as_ref().is_some_and(|p| p.theme) {
            facts.push(("Kind", div().child("Themes").into_any_element()));
        }
        if let Some(built) = built {
            facts.push(("Built", div().child(built).into_any_element()));
        }
        facts.push(("For this Artoo", matches));
        let n = facts.len();
        (facts.into_iter().enumerate())
            .map(|(i, (label, value))| Self::fact(label, value, i + 1 == n))
            .collect()
    }

    /// The band at the list's top when Artoo must restart (P5; Design round 91, C4): its glyph, `Jira is ready.
    /// Restart Artoo to turn it on.` with the name bold, or after a switch `Restart Artoo to apply this.`; the page's
    /// only Restart button.
    fn restart_bar(&self, cx: &App) -> Option<AnyElement> {
        let (loaded, market) = (cx.global::<Loaded>(), cx.global::<Market>());
        let name_of = |id: &str| -> String {
            (loaded
                .plugins
                .iter()
                .filter_map(|p| p.stamp.as_ref())
                .find(|s| s.id == id))
            .map(|s| s.name.clone())
            .or_else(|| {
                let Found::Got(offers) = &market.found else {
                    return None;
                };
                (offers.iter())
                    .find(|o| built_id(market, &o.key()).as_deref() == Some(id))
                    .map(|o| o.name.clone())
            })
            .unwrap_or_else(|| id.to_owned())
        };
        let ready: Vec<String> = (market.done.iter())
            .filter(|(_, d)| **d == Done::Installed)
            .map(|(id, _)| name_of(id))
            .collect();
        // The plugins' names bold, the rest plain (Design round 91, C4).
        let (names, rest) = match ready.len() {
            0 if loaded.changed() || market.done.values().any(|d| *d == Done::Removed) => {
                (String::new(), "Restart Artoo to apply this.")
            }
            0 => return None,
            1 => (ready[0].clone(), "is ready. Restart Artoo to turn it on."),
            _ => (
                ready.join(", "),
                "are ready. Restart Artoo to turn them on.",
            ),
        };
        let words = div()
            .flex()
            .flex_wrap()
            .gap(px(4.))
            .when(!names.is_empty(), |s| {
                s.child(
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme::text())
                        .child(names),
                )
            })
            .child(rest);
        let restart = bar_button("plugins-restart-now", "Restart Artoo", "", true)
            .on_click(|_: &ClickEvent, _, cx| cx.restart())
            .into_any_element();
        Some(
            band(
                "plugins-restart",
                Tone::Info,
                "refresh-cw",
                words,
                Some(restart),
            )
            .into_any_element(),
        )
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The bar's field rings while the search has the keyboard: told here, the window drawn once more on a change.
        let searching = self.frame.typing(cx) == Some(SEARCH);
        if searching != self.searching {
            self.searching = searching;
            window.refresh();
        }
        let list = self.listed(cx);
        let shown = self.shown_of(&list, cx);
        let rows = self.list(&list, cx);
        let detail = match &shown {
            Some(item) => self.detail(item, cx),
            None => div().into_any_element(),
        };
        let page = self.frame.list_page(rows, detail, cx);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(page)
    }
}

/// The page bar (P2): the tabs with their counts, then the sort; Installed's `Update all` once two updates wait;
/// Local's own buttons.
fn bar(page: &Entity<Page>, cx: &mut App) -> BarParts {
    let p = page.read(cx);
    let counts = p.counts(cx);
    let typed = p.typed();
    let tab = p.tab;
    let sort = p.sort;
    let tabs = Tab::ALL.into_iter().zip(counts).map(|(t, n)| {
        let page = page.clone();
        artoo_ui_kit::components::tab(
            SharedString::from(format!("plugins-tab-{}", t.label())),
            !typed && t == tab,
        )
        .child(format!("{} {n}", t.label()))
        .on_click(move |_: &ClickEvent, _, cx| page.update(cx, |p, cx| p.set_tab(t, cx)))
    });
    // The search first among the head's ends, never folded into ⋯ (Design round 74 B1).
    let mut actions = vec![BarAction::new(
        "plugins-search",
        page.update(cx, |p, cx| p.field(cx)),
    )];
    if tab == Tab::Local && !typed {
        actions.push(
            BarAction::new(
                "plugins-add",
                bar_button("plugins-add", "Add…", "", false)
                    .child(icons::icon("plus").size(px(12.)).text_color(theme::muted()))
                    .on_click(|_: &ClickEvent, _, cx| state::add_local(cx)),
            )
            .folds(MenuItem::new("Add…", |_, cx| state::add_local(cx))),
        );
        actions.push(
            BarAction::new(
                "plugins-folder",
                bar_button("plugins-folder", "Open plugins folder", "", false)
                    .on_click(|_: &ClickEvent, _, cx| state::open_folder(cx)),
            )
            .folds(MenuItem::new("Open plugins folder", |_, cx| {
                state::open_folder(cx)
            }))
            .fold_order(1),
        );
        actions.push(
            BarAction::new(
                "plugins-restart",
                bar_button("plugins-restart", "Restart Artoo", "", false)
                    .on_click(|_: &ClickEvent, _, cx| cx.restart()),
            )
            .folds(MenuItem::new("Restart Artoo", |_, cx| cx.restart())),
        );
    } else {
        if tab == Tab::Installed && !typed && market::waiting(cx) >= 2 {
            actions.push(
                BarAction::new(
                    "plugins-update-all",
                    bar_button("plugins-update-all", "Update all", "", false)
                        .on_click(|_: &ClickEvent, _, cx| market::update_all(cx)),
                )
                .folds(MenuItem::new("Update all", |_, cx| market::update_all(cx))),
            );
        }
    }
    // Sources and the order, two icon buttons right after the tabs, named in their tooltips (Design round 74 B1).
    let tools = (tab != Tab::Local || typed).then(|| {
        // Sources: GitHub's and each host searched, their count on the glyph; a dot when one could not be (#179).
        let sources_page = page.clone();
        let (searched, all, failed) = {
            let market = cx.global::<Market>();
            let on = market.team.iter().filter(|s| s.on);
            (
                1 + on.clone().count(),
                1 + market.team.len(),
                on.clone().any(|s| matches!(s.found, Found::Failed(_))),
            )
        };
        // How many sources are searched, a badge on the glyph's corner (Design round 74 B1, `.tb-n`); amber when one
        // could not be.
        // Where a button was drawn, kept for its menu (`under`).
        let kept = page.read(cx).tools_at.clone();
        let mark = |ix: usize| {
            let kept = kept.clone();
            gpui::canvas(
                move |bounds, _, _| {
                    let mut all = kept.get();
                    all[ix] = Some(bounds);
                    kept.set(all);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let held = kept.clone();
        let under = move |ix: usize, click: gpui::Point<gpui::Pixels>| {
            held.get()[ix].map_or(click, |b| gpui::point(b.left(), b.bottom() + px(4.)))
        };
        let (under_sources, under_order) = (under.clone(), under);
        let sources =
            components::icon_button("plugins-sources", "list-filter", components::Size::Bar)
                .relative()
                .child(mark(0))
                .child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .right(px(1.))
                        .min_w(px(13.))
                        .h(px(13.))
                        .px(px(3.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .bg(if failed {
                            theme::warning()
                        } else {
                            theme::accent()
                        })
                        .text_size(px(9.))
                        .font_weight(gpui::FontWeight::BOLD)
                        // On amber, the window's dark ink: white on it does not read (the owner, 2026-12-22).
                        .text_color(if failed {
                            theme::base()
                        } else {
                            theme::on_accent()
                        })
                        .child(searched.to_string()),
                )
                .tip(if failed {
                    format!("Sources: {searched} of {all} · a host could not be searched")
                } else {
                    format!("Sources: {searched} of {all}")
                })
                .on_click(move |e: &ClickEvent, _, cx| {
                    let position = under_sources(0, e.position());
                    sources_page.update(cx, |p, cx| p.sources_menu(position, cx))
                });
        let at = page.clone();
        let order = components::icon_button(
            "plugins-sort",
            "arrow-down-wide-narrow",
            components::Size::Bar,
        )
        .tip(format!("Order: {}", sort.label()))
        .relative()
        .child(mark(1))
        .on_click(move |e: &ClickEvent, _, cx| {
            let position = under_order(1, e.position());
            at.update(cx, |p, cx| p.sort_menu(position, cx))
        });
        // A hairline between the tabs and them, as The Design's 233 draws it.
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(16.))
                    .mr(px(8.))
                    .bg(theme::island_border()),
            )
            .child(sources)
            .child(order)
    });
    BarParts {
        view: Some(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(artoo_ui_kit::components::tabs().children(tabs))
                .children(tools)
                .into_any_element(),
        ),
        actions,
        ..Default::default()
    }
}

/// ⌘K's Plugins (P7): the market's plugins and the installed ones, by name, what they do, who wrote them. ↵ installs
/// one from a trusted author; any other opens its page, the question up under Install.
fn scope(page: Entity<Page>, frame: Rc<dyn Frame>) -> Search {
    let find_page = page.clone();
    Search {
        id: "plugins",
        label: "Plugins",
        placeholder: "Search plugins",
        go: GO,
        order: 70,
        // In All, first: a plugin named is what the words were for (Design round 91, C1).
        all: AllOf {
            few: 3,
            order: 1,
            prefix: None,
            alone: false,
        },
        find: Rc::new(move |ask: Ask, cx: &App| {
            let typed = ask.text.trim();
            let mut found: Vec<Find> = Vec::new();
            let mut seen: Vec<String> = Vec::new();
            for item in items(cx) {
                if item.tab == Tab::Local || (!typed.is_empty() && !matches(&item, typed)) {
                    continue;
                }
                let name = item.name.clone();
                if seen.contains(&name) {
                    continue;
                }
                seen.push(name.clone());
                let detail = item.about.clone();
                // Who wrote it, on the row's hover.
                let by = match item.author.is_empty() {
                    true => name.clone(),
                    false => format!("{name} · {}", item.author),
                };
                let stars = item.stars;
                let lock = item.offer.as_ref().is_some_and(|o| o.private);
                let private = match item.author.is_empty() {
                    true => "Private: from your team's repository".to_owned(),
                    false => format!("Private: from your team's repository, by {}", item.author),
                };
                let mark = item
                    .name
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().collect::<String>())
                    .unwrap_or_default();
                let hue = hue(&item.id);
                let verb = if act_of(&item, cx) == Act::Install {
                    "install"
                } else {
                    ""
                };
                let (page, frame) = (find_page.clone(), frame.clone());
                let open = Opens::Run(Rc::new(move |cx: &mut App| {
                    frame.go_space(SPACE, cx);
                    let item = item.clone();
                    page.update(cx, |p, cx| {
                        p.tab = item.tab;
                        p.text.clear();
                        p.area = Area::default();
                        p.picked = Some(item.key.clone());
                        p.inside.clear();
                        if act_of(&item, cx) == Act::Install {
                            p.act(&item, Beside::Head, cx);
                        }
                        p.read_picked(cx);
                        cx.notify();
                    });
                }));
                // What it does follows its name; its stars are at the end.
                let find = Find::new("Plugins", name, detail, open)
                    .glyph("puzzle")
                    .mark(mark, hue)
                    .verb(verb)
                    .tip(by)
                    .about();
                found.push(match stars {
                    None if lock => find.badge("lock", None, private),
                    Some(n) => find.badge_text(
                        "star",
                        short_count(n),
                        format!("{} stars on GitHub", grouped(n)),
                    ),
                    None => find,
                });
            }
            // Browse plugins, what is typed carried over.
            let (page, frame) = (find_page.clone(), frame.clone());
            let text = typed.to_owned();
            let label = if text.is_empty() {
                "Browse plugins".to_owned()
            } else {
                format!("Browse plugins for \u{201c}{text}\u{201d}")
            };
            found.push(
                Find::new(
                    "Actions",
                    label,
                    String::new(),
                    Opens::Run(Rc::new(move |cx: &mut App| {
                        frame.go_space(SPACE, cx);
                        let text = text.clone();
                        page.update(cx, |p, cx| {
                            p.area = Area::default();
                            p.set_text(text, cx)
                        });
                    })),
                )
                .glyph("puzzle"),
            );
            if ask.all {
                found.truncate(4);
            }
            found
        }),
        opened: Some(Rc::new(market::opened)),
    }
}

/// The path over a dependency's page (`Plugins › Sprint board › Jira`): each step a way back to it.
fn path_of(route: &Route, cx: &App) -> Option<PagePath> {
    let steps = PluginRoute::from_route(route)?.steps;
    let all = items(cx);
    let name = |key: &Key| {
        all.iter()
            .find(|i| i.key == *key)
            .map_or_else(|| "Plugin".to_owned(), |i| i.name.clone())
    };
    let (last, before) = steps.split_last()?;
    let up = before.iter().enumerate().map(|(n, key)| {
        // The first is the row picked on the page's own list.
        let to = (n > 0).then(|| {
            PluginRoute {
                steps: steps[..=n].to_vec(),
            }
            .route()
        });
        PathUp::new(name(key), to)
    });
    Some(PagePath {
        up: std::iter::once(PathUp::new("Plugins", None))
            .chain(up)
            .collect(),
        lead: None,
        name: name(last),
        mono: false,
        hover: None,
        count: None,
        title: None,
    })
}

/// The page one step back from a dependency's; none when that is the page's own list.
fn step_back(route: &Route) -> Option<Route> {
    let mut steps = PluginRoute::from_route(route)?.steps;
    steps.pop();
    (steps.len() > 1).then(|| PluginRoute { steps }.route())
}

/// What Disable asks about: the plugin, and those that stop with it, by id and name.
struct Stops {
    id: String,
    name: String,
    with: Vec<(String, String)>,
}

/// The question before a plugin others run on is turned off (Design round 97, A9): it, and them with it.
struct Stopping {
    frame: Rc<dyn Frame>,
    open: Rc<std::cell::Cell<bool>>,
    shown: Option<Stops>,
}

impl Stopping {
    fn show(&mut self, stops: Stops, cx: &mut Context<Self>) {
        self.shown = Some(stops);
        self.open.set(true);
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.open.set(false);
        self.shown = None;
        self.frame.redraw(cx);
        cx.notify();
    }

    /// All of them off from the next start.
    fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(stops) = &self.shown {
            for id in stops.with.iter().map(|w| &w.0).chain([&stops.id]) {
                state::turn_off(id, cx);
            }
        }
        self.hide(cx);
    }

    fn key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.hide(cx),
            "enter" => self.stop(cx),
            _ => {}
        }
    }
}

impl Render for Stopping {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(stops) = &self.shown else {
            return div().into_any_element();
        };
        let names: Vec<String> = stops.with.iter().map(|w| w.1.clone()).collect();
        let (line, all) = match names.len() {
            1 => (
                format!("{} needs it and stops with it.", names[0]),
                "Disable both",
            ),
            _ => (
                format!("{} need it and stop with it.", listed_names(&names)),
                "Disable all",
            ),
        };
        use components::{Kind, Size, button_with};
        components::dialog_ground("plugin-stop-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|s, _, _, cx| s.hide(cx)))
            .child(
                components::dialog_card(400.)
                    .child(components::dialog_title(format!("Disable {}?", stops.name)))
                    .child(line)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                button_with(
                                    "plugin-stop-cancel",
                                    Kind::Outlined,
                                    Size::Row,
                                    None,
                                    "Cancel",
                                )
                                .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.hide(cx))),
                            )
                            .child(
                                button_with("plugin-stop", Kind::Primary, Size::Row, None, all)
                                    .on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.stop(cx))),
                            ),
                    ),
            )
            .into_any_element()
    }
}

/// The question as a tab's card over the window.
fn stopping_overlay(stopping: &Entity<Stopping>, cx: &App) -> Overlay {
    let (key, close) = (stopping.clone(), stopping.clone());
    Overlay {
        view: stopping.clone().into(),
        open: stopping.read(cx).open.clone(),
        key: Rc::new(move |event, _, cx| key.update(cx, |s, cx| s.key(event, cx))),
        close: Rc::new(move |cx| close.update(cx, |s, cx| s.hide(cx))),
        poll: None,
    }
}

/// The installed plugin `id`'s row, for the samples.
fn plugin_key(id: &str, cx: &App) -> Option<Key> {
    (cx.global::<Loaded>().plugins.iter())
        .find(|p| p.id() == id)
        .map(|p| Key::Plugin(p.path.clone()))
}

/// The first row offered by an author not trusted yet, to install: the trust question's sample.
fn untrusted(p: &Page, cx: &App) -> Option<Item> {
    let trusted = &cx.global::<Market>().trusted;
    (p.listed(cx).into_iter()).find(|i| {
        i.offer
            .as_ref()
            .is_some_and(|o| !trusted.contains(&o.trust_key()))
            && act_of(i, cx) == Act::Install
    })
}

/// The page's parts in a tab: its pages, its search's field, ⌘K's Plugins, the way from Settings' search, its
/// snapshots.
pub(crate) fn parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let page = cx.new(|cx| Page::new(frame.clone(), cx));
    let (go, find) = (frame.clone(), frame.clone());
    let (shows, steps, opens, bars) = (page.clone(), page.clone(), page.clone(), page.clone());
    let (k, l, sel) = (page.clone(), page.clone(), page.clone());
    let (shown, armed) = (page.read(cx).shown.clone(), page.read(cx).armed.clone());
    let arm = armed.clone();
    let input = Input {
        id: SEARCH,
        // Read while the page draws (its field asks who is typing): a cell, not the page.
        open: Rc::new(move |_| shown.get() && armed.get()),
        key: Rc::new(move |event, _, cx| k.update(cx, |p, cx| p.key(event, cx))),
        left: Rc::new(move |cx| {
            l.update(cx, |p, cx| {
                if p.text.is_empty() {
                    p.armed.set(false);
                }
                cx.notify()
            })
        }),
        selected: Rc::new(move |cx| sel.read(cx).area.edit.selected_text().map(str::to_owned)),
        caret: Rc::new(|_| false),
    };
    // Settings keeps no list of plugins: its search finds this row, which opens the page (P10).
    let door = artoo_shell_api::settings::row_view(
        page.clone(),
        |page: &mut Page, _| {
            let frame = page.frame.clone();
            artoo_ui_kit::controls::setting_row(
                "plugins-door",
                "Plugins",
                "Discover · Installed · Local",
                outline_button("Open")
                    .id("plugins-door-open")
                    .on_click(move |_: &ClickEvent, _, cx| frame.go_space(SPACE, cx)),
                None,
            )
            .into_any_element()
        },
        cx,
    );
    let nothing = cx.new(|_| Nothing);
    let snap_frame = frame.clone();
    let snap_page = page.clone();
    let sample: Snap = Rc::new(move |arg, cx| {
        cx.set_global(state::sample());
        cx.set_global(market::sample());
        snap_frame.open_space(SPACE, cx);
        let arg = arg.to_owned();
        snap_page.update(cx, |p, cx| {
            p.shown.set(true);
            for part in arg.split('+').filter(|a| !a.is_empty()) {
                match part {
                    "installed" => p.tab = Tab::Installed,
                    "local" => p.tab = Tab::Local,
                    "ask" => {
                        if let Some(item) = untrusted(p, cx) {
                            p.act(&item, Beside::Row, cx);
                        }
                    }
                    "ask-page" => {
                        if let Some(item) = untrusted(p, cx) {
                            p.picked = Some(item.key.clone());
                            p.act(&item, Beside::Head, cx);
                        }
                    }
                    "pending" => {
                        let market = cx.global_mut::<Market>();
                        market.done.insert("jira".to_owned(), Done::Installed);
                        market.done.insert("sprint".to_owned(), Done::Installing);
                    }
                    // Jira installed and on, Sprint board running on it.
                    "needed" => {
                        cx.set_global(state::sample_needed());
                        p.tab = Tab::Installed;
                        p.picked = plugin_key("jira", cx);
                    }
                    // Its Disable pressed.
                    "stop" => {
                        let jira = plugin_key("jira", cx);
                        if let Some(item) = items(cx)
                            .into_iter()
                            .find(|i| Some(&i.key) == jira.as_ref())
                        {
                            p.flip(&item, cx);
                        }
                    }
                    // Sprint board, which lacks Jira; `in` its Jira gone into.
                    "lacks" => {
                        p.tab = Tab::Installed;
                        p.picked = plugin_key("sprint", cx);
                    }
                    "in" => p.go_in(Key::Offer("someone/artoo-jira".to_owned()), cx),
                    "loading" => cx.global_mut::<Market>().found = Found::Asking,
                    // The hosts with a token searched, as the hosts' fixture answers (Sources, #179).
                    "team" => market::ask_team(cx),
                    "offline" => {
                        cx.global_mut::<Market>().found =
                            Found::Failed("GitHub can't be reached".to_owned())
                    }
                    // GitHub's limit used up: `limit` with the list read before it, `limit+offline` with nothing read;
                    // `signed` by the account signed in to; `lift` Sign in pressed.
                    "limit" => {
                        let market = cx.global_mut::<Market>();
                        market.limit = Some(Limit {
                            until: artoo_ui_kit::format::now() + 25 * 60,
                            lifts: true,
                        });
                        market.details.clear();
                    }
                    "signed" => {
                        if let Some(limit) = &mut cx.global_mut::<Market>().limit {
                            limit.lifts = false;
                        }
                    }
                    "lift" => p.sign_in(Rc::new(|_| {}), cx),
                    other if other.starts_with("pick=") => {
                        let n: usize = other["pick=".len()..].parse().unwrap_or(0);
                        let item = p.listed(cx).into_iter().nth(n);
                        if let Some(item) = item {
                            p.picked = Some(item.key.clone());
                        }
                    }
                    // A team's repository picked before its host has answered: `pick-repo=<owner/name>@<host>`.
                    other if other.starts_with("pick-repo=") => {
                        if let Some((repo, host)) = other["pick-repo=".len()..].split_once('@') {
                            p.picked = Some(Key::Offer(market::detail_key(host, repo)));
                            market::read(repo, host, cx);
                        }
                    }
                    other if other.starts_with("search=") => {
                        p.text = other["search=".len()..].to_owned();
                        p.armed.set(true);
                    }
                    _ => {}
                }
            }
            cx.notify();
        });
    });
    let stopping = page.read(cx).stopping.clone();
    Parts {
        overlay: Some(stopping_overlay(&stopping, cx)),
        actions: vec![
            (
                Box::new(OpenPlugins),
                Rc::new(move |_, cx| go.go_space(SPACE, cx)),
            ),
            (
                Box::new(FindPlugins),
                Rc::new(move |_, cx| {
                    arm.set(true);
                    find.take_keyboard(SEARCH, cx)
                }),
            ),
        ],
        inputs: vec![input],
        searches: vec![scope(page.clone(), frame.clone())],
        settings: vec![
            Rows::new(artoo_shell_api::settings::ABOUT, 90, nothing).hit("Plugins", door),
        ],
        snapshots: vec![
            ("plugins:", sample),
            ("plugin-install:", Rc::new(market::install_found)),
        ],
        pages: Some(Pages {
            space: SPACE,
            kinds: &[PluginRoute::KIND],
            parent: step_back,
            item: |_| None,
            path: Rc::new(|route: &Route, _: &artoo_shell_api::Drawing, cx: &App| {
                path_of(route, cx)
            }),
            screen: |_| Screen::List,
            row: Rc::new(|_: &Route, _: &Route, _: &App| None),
            called: |_| "the plugins",
            link: Rc::new(
                |_: Option<&Route>, _: &WebRemote, _: bool, _: &App| -> Result<Link, String> {
                    Err("The plugins' page has no link".to_owned())
                },
            ),
            view: page.clone().into(),
            side: None,
            show: Rc::new(move |route: Option<&Route>, _: bool, cx: &mut App| {
                shows.update(cx, |p, cx| p.show(route, cx))
            }),
            keys: Some(ListKeys {
                step: Rc::new(move |down, cx| steps.update(cx, |p, cx| p.step(down, cx))),
                open: Rc::new(move |cx| opens.update(cx, |p, cx| p.enter(cx))),
            }),
            here: None,
            bar: Some(Rc::new(move |_: Option<&Route>, cx: &mut App| {
                Some(bar(&bars, cx))
            })),
        }),
        ..Default::default()
    }
}

/// A view that draws nothing: Settings' About gets the page's door only as a search's hit.
struct Nothing;

impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A README without its first heading when that only names the plugin (`# Terminal`, `# Terminal — …`): the page's
/// head says it already.
fn without_own_title<'a>(text: &'a str, name: &str) -> &'a str {
    let rest = text.trim_start();
    let Some(line) = rest.lines().next() else {
        return text;
    };
    let Some(title) = line.strip_prefix("# ") else {
        return text;
    };
    let title = title.split(" — ").next().unwrap_or(title).trim();
    if !title.eq_ignore_ascii_case(name.trim()) {
        return text;
    }
    rest[line.len()..].trim_start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_readme_leaves_out_the_heading_that_only_names_it() {
        assert_eq!(
            without_own_title("# Terminal\n\nTerminals.", "Terminal"),
            "Terminals."
        );
        assert_eq!(
            without_own_title("\n# Tasks — task management\n\nBoards.", "Tasks"),
            "Boards."
        );
        assert_eq!(
            without_own_title("# Other\n\nText.", "Tasks"),
            "# Other\n\nText."
        );
        assert_eq!(
            without_own_title("## Tasks\n\nText.", "Tasks"),
            "## Tasks\n\nText."
        );
        assert_eq!(without_own_title("", "Tasks"), "");
    }

    /// The sample's plugin `id`: its row, its action, and why it does not run.
    fn look(id: &str, loaded: &Loaded, market: &Market) -> (Act, Option<String>) {
        let all = items_of(loaded, market);
        let item = (all.iter())
            .find(|i| i.plugin.as_ref().is_some_and(|p| p.id() == id))
            .expect("in the sample");
        (
            act_in(item, &all, loaded, market),
            fault(item, &all, loaded, market),
        )
    }

    #[test]
    fn a_row_asks_for_the_one_thing_it_needs_most() {
        let (mut loaded, mut market) = (state::sample(), market::sample());
        market.updates.clear();
        let of = |id: &str, loaded: &Loaded, market: &Market| look(id, loaded, market);
        assert_eq!(of("timer", &loaded, &market), (Act::Flip(true), None));
        assert_eq!(of("notes", &loaded, &market), (Act::Flip(false), None));
        assert_eq!(
            of("flaky", &loaded, &market),
            (Act::Flip(false), Some("Stopped Artoo twice".to_owned()))
        );
        // What it needs, by the name of the plugin offered under the contract's first word.
        let lacks = Some("Needs Jira".to_owned());
        assert_eq!(
            of("sprint", &loaded, &market),
            (Act::Need(Fix::Install, "Jira".to_owned()), lacks.clone())
        );
        // Being installed, then waiting for the restart with it.
        market.done.insert("jira".to_owned(), Done::Installing);
        assert_eq!(of("sprint", &loaded, &market).0, Act::Progress);
        market.done.insert("jira".to_owned(), Done::Installed);
        assert_eq!(of("sprint", &loaded, &market).0, Act::Restart);
        market.done.clear();
        // Its own update first; turned off, it lacks nothing.
        market.updates.insert(
            "sprint".to_owned(),
            market::Update {
                repo: "kim/artoo-sprint-board".to_owned(),
                version: "2.1.3".to_owned(),
                zip: String::new(),
            },
        );
        assert_eq!(
            of("sprint", &loaded, &market).0,
            Act::Update("2.1.3".to_owned())
        );
        market.updates.clear();
        loaded.off.insert("sprint".to_owned());
        assert_eq!(of("sprint", &loaded, &market), (Act::Flip(false), None));
        // No source has it.
        loaded.off.clear();
        market.found = Found::Got(Vec::new());
        assert_eq!(of("sprint", &loaded, &market), (Act::Flip(true), lacks));
    }

    #[test]
    fn a_plugin_others_run_on_is_known() {
        let (mut loaded, market) = (state::sample_needed(), market::sample());
        let jira = |loaded: &Loaded| {
            (loaded.plugins.iter().find(|p| p.id() == "jira"))
                .cloned()
                .expect("in the sample")
        };
        let ids = |loaded: &Loaded| -> Vec<String> {
            needing(&jira(loaded), loaded)
                .into_iter()
                .map(Plugin::id)
                .collect()
        };
        assert_eq!(ids(&loaded), ["sprint"]);
        let all = items_of(&loaded, &market);
        let row = (all.iter())
            .find(|i| i.plugin.as_ref().is_some_and(|p| p.id() == "jira"))
            .expect("listed");
        let by: Vec<String> = needed_by(row, &all, &loaded, &market)
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(by, ["sprint"]);
        // Off, it is what the other needs on.
        loaded.off.insert("jira".to_owned());
        for p in &mut loaded.plugins {
            if p.id() == "sprint" {
                p.state =
                    State::Refused("needs jira.issues@1, which no plugin on offers".to_owned());
            }
        }
        assert_eq!(
            look("sprint", &loaded, &market).0,
            Act::Need(Fix::Enable, "Jira".to_owned())
        );
        // Another version of what it needs.
        for p in &mut loaded.plugins {
            if let Some(s) = p.stamp.as_mut().filter(|s| s.id == "sprint") {
                s.requires = vec!["jira.issues@2".to_owned()];
            }
        }
        assert_eq!(
            look("sprint", &loaded, &market).1,
            Some("Needs a newer Jira".to_owned())
        );
    }

    #[test]
    fn a_dependencys_page_is_a_step_in_and_leads_back() {
        let steps = |keys: &[&str]| {
            PluginRoute {
                steps: keys.iter().map(|k| Key::Offer((*k).to_owned())).collect(),
            }
            .route()
        };
        assert_eq!(step_back(&steps(&["a/a", "b/b"])), None);
        assert_eq!(
            step_back(&steps(&["a/a", "b/b", "c/c"])),
            Some(steps(&["a/a", "b/b"]))
        );
        let text = steps(&["a/a", "b/b"]).text();
        assert_eq!(Route::parse(&text), Some(steps(&["a/a", "b/b"])));
    }

    #[test]
    fn counts_are_short_and_grouped() {
        assert_eq!(short_count(96), "96");
        assert_eq!(short_count(1204), "1.2k");
        assert_eq!(short_count(2000), "2k");
        assert_eq!(short_count(15_400), "15k");
        assert_eq!(grouped(1204), "1,204");
        assert_eq!(grouped(3_412_000), "3,412,000");
    }

    #[test]
    fn a_versions_age_is_said_in_words() {
        let now = artoo_ui_kit::format::now();
        assert_eq!(age(now), "today");
        assert_eq!(age(now - 86_400), "yesterday");
        assert_eq!(age(now - 3 * 86_400), "3 days ago");
        assert_eq!(age(now - 21 * 86_400), "3 weeks ago");
    }
}
