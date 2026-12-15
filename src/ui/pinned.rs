//! Pages pinned to every project (Design round 49): one list for the app, the same in every project's menu, under
//! the Pinned tab at its top. A pinned page stays open in its own project — its section, its place, its drafts are
//! that one page's (every container keeps its own state) —, drawn under Pinned instead of under its tab. The list is a
//! `Groups` tree with one list, so Pinned takes groups as every tab does (round 48); a page in it is its project and
//! its route as one route (`key`). Kept in `pinned.json` beside `nav.txt`, which an older build never reads.

use super::groups::{Groups, List, Row};
use artoo_core::route::Route;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Pinned's one list, as the tree names a tab's.
pub(super) const TAB: &str = "pinned";
const FILE: &str = "pinned.json";
/// The kind of a pinned page's key: a route of its own, so the tree's rows, drags and groups take it as any page.
const KIND: &str = "pin";

/// A page pinned: its project, its route there, and what its row said when last drawn (its project may be closed).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pin {
    pub project: PathBuf,
    pub item: Route,
    pub label: String,
}

impl Pin {
    pub fn key(&self) -> Route {
        key(&self.project, &self.item)
    }
}

/// The list: its pages in the order they were pinned, the tree their rows stand in, whether the tab is folded, and
/// the pages closed from it while their project was not open (that project drops them when it opens).
#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct Pinned {
    pub pins: Vec<Pin>,
    pub tree: Groups,
    pub shut: bool,
    closed: Vec<(PathBuf, Route)>,
}

impl gpui::Global for Pinned {}

#[derive(Serialize, Deserialize)]
struct Kept {
    pins: Vec<KeptPin>,
    #[serde(default)]
    tree: Option<String>,
    #[serde(default)]
    shut: bool,
    #[serde(default)]
    closed: Vec<KeptPin>,
}

#[derive(Serialize, Deserialize)]
struct KeptPin {
    project: String,
    item: String,
    #[serde(default)]
    label: String,
}

#[derive(Serialize, Deserialize)]
struct KeyArgs {
    project: String,
    item: String,
}

/// Page `item` of the project at `project` as one route: a row's key in Pinned.
pub(super) fn key(project: &Path, item: &Route) -> Route {
    let args = KeyArgs {
        project: project.to_string_lossy().into_owned(),
        item: item.text(),
    };
    Route {
        kind: KIND.to_owned(),
        args: serde_json::to_string(&args).unwrap_or_else(|_| "{}".to_owned()),
    }
}

/// `key` read back: the project and the page; none for a route that is not a pinned page's.
pub(super) fn of_key(route: &Route) -> Option<(PathBuf, Route)> {
    if route.kind != KIND {
        return None;
    }
    let args: KeyArgs = serde_json::from_str(&route.args).ok()?;
    Some((PathBuf::from(args.project), Route::parse(&args.item)?))
}

impl Pinned {
    /// The list as `text` kept it; an empty one from anything else.
    pub fn read(text: &str) -> Pinned {
        let Ok(kept) = serde_json::from_str::<Kept>(text) else {
            return Pinned::default();
        };
        let mut pins: Vec<Pin> = Vec::new();
        for p in kept.pins {
            let Some(item) = Route::parse(&p.item) else {
                continue;
            };
            let project = PathBuf::from(p.project);
            if !pins.iter().any(|q| q.project == project && q.item == item) {
                pins.push(Pin {
                    project,
                    item,
                    label: p.label,
                });
            }
        }
        let closed = (kept.closed.into_iter())
            .filter_map(|p| Some((PathBuf::from(p.project), Route::parse(&p.item)?)))
            .collect();
        let mut pinned = Pinned {
            pins,
            tree: Groups::default(),
            shut: kept.shut,
            closed,
        };
        let open = pinned.open();
        pinned.tree = (kept.tree.as_deref())
            .and_then(|tree| Groups::read(tree, &open))
            .unwrap_or_default();
        pinned.tree.sync(&open);
        pinned
    }

    /// As `pinned.json` keeps it: the pages in the tree's order, so a list with no group keeps its order too.
    pub fn text(&self) -> String {
        let order = self.tree.order();
        let mut pins: Vec<&Pin> = self.pins.iter().collect();
        pins.sort_by_key(|p| {
            order
                .iter()
                .position(|k| *k == p.key())
                .unwrap_or(usize::MAX)
        });
        let kept = Kept {
            pins: (pins.into_iter())
                .map(|p| KeptPin {
                    project: p.project.to_string_lossy().into_owned(),
                    item: p.item.text(),
                    label: p.label.clone(),
                })
                .collect(),
            tree: self.tree.line(),
            shut: self.shut,
            closed: (self.closed.iter())
                .map(|(project, item)| KeptPin {
                    project: project.to_string_lossy().into_owned(),
                    item: item.text(),
                    label: String::new(),
                })
                .collect(),
        };
        serde_json::to_string(&kept).unwrap_or_default()
    }

    pub fn load() -> Pinned {
        Pinned::read(&artoo_core::storage::read(FILE))
    }

    pub fn save(&self) {
        artoo_core::storage::save(FILE, self.text());
    }

    /// Each page with its tab, as the tree is synced and read against.
    fn open(&self) -> Vec<(Route, String)> {
        (self.pins.iter())
            .map(|p| (p.key(), TAB.to_owned()))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }

    pub fn has(&self, project: &Path, item: &Route) -> bool {
        self.pins
            .iter()
            .any(|p| p.project == project && &p.item == item)
    }

    /// The pin a row's key names.
    pub fn pin(&self, key: &Route) -> Option<&Pin> {
        let (project, item) = of_key(key)?;
        self.pins
            .iter()
            .find(|p| p.project == project && p.item == item)
    }

    /// The pages of the project at `project` that are pinned.
    pub fn of_project(&self, project: &Path) -> Vec<Route> {
        (self.pins.iter())
            .filter(|p| p.project == project)
            .map(|p| p.item.clone())
            .collect()
    }

    /// `item` of `project` pinned, the last of the list; false when it already was.
    pub fn add(&mut self, project: &Path, item: &Route, label: &str) -> bool {
        if self.has(project, item) {
            return false;
        }
        self.pins.push(Pin {
            project: project.to_owned(),
            item: item.clone(),
            label: label.to_owned(),
        });
        let open = self.open();
        self.tree.sync(&open);
        true
    }

    /// `item` of `project` taken out of the list: the pin it was.
    pub fn remove(&mut self, project: &Path, item: &Route) -> Option<Pin> {
        let at = (self.pins.iter()).position(|p| p.project == project && &p.item == item)?;
        let pin = self.pins.remove(at);
        let open = self.open();
        self.tree.sync(&open);
        Some(pin)
    }

    /// `item` of `project`, a project not open, closed from Pinned: out of the list, and gone from its project
    /// when that opens.
    pub fn close_away(&mut self, project: &Path, item: &Route) {
        if self.remove(project, item).is_some() {
            self.closed.push((project.to_owned(), item.clone()));
        }
    }

    /// The pages of `project` closed from Pinned while it was not open.
    pub fn closed_of(&self, project: &Path) -> Vec<Route> {
        (self.closed.iter())
            .filter(|(p, _)| p == project)
            .map(|(_, item)| item.clone())
            .collect()
    }

    /// `project` opened and dropped them.
    pub fn forget_closed(&mut self, project: &Path) {
        self.closed.retain(|(p, _)| p != project);
    }

    /// What a pinned page's row says, kept for when its project is closed; true when it changed.
    pub fn set_label(&mut self, project: &Path, item: &Route, label: &str) -> bool {
        match (self.pins.iter_mut()).find(|p| p.project == project && &p.item == item) {
            Some(pin) if pin.label != label => {
                pin.label = label.to_owned();
                true
            }
            _ => false,
        }
    }

    /// The rows under Pinned, with how deep each stands.
    pub fn rows(&self) -> Vec<(usize, Row<'_>)> {
        self.tree.rows(&List::Tab(TAB.to_owned()))
    }
}

/// The rows of the tab a menu is drawn inside, lent to it (`Workspace::lend_rows`): that tab's id and them.
pub(super) type Lent = Option<(gpui::EntityId, Vec<(Route, super::spaces::OpenRow)>)>;

/// What every tab reads Pinned through: empty before the app set it (a test).
pub(super) fn of(cx: &gpui::App) -> Pinned {
    cx.try_global::<Pinned>().cloned().unwrap_or_default()
}

/// Pinned changed by `change`, kept, and told to every tab (`Workspace::pinned_changed`); what `change` answered.
pub(super) fn change<R>(cx: &mut gpui::App, change: impl FnOnce(&mut Pinned) -> R) -> R {
    if cx.try_global::<Pinned>().is_none() {
        cx.set_global(Pinned::default());
    }
    let out = cx.update_global::<Pinned, _>(|pinned, _| change(pinned));
    cx.global::<Pinned>().save();
    out
}

use super::Workspace;
use super::nav::Opened;
use gpui::{App, BorrowAppContext, Context, Entity, EntityId, Window};

impl Workspace {
    /// The list changed, here or in another tab: this project's pinned pages leave its tabs; one unpinned comes back
    /// at the bottom of its tab, as a page opened then.
    pub(super) fn pinned_changed(&mut self, cx: &mut Context<Self>) {
        let now = (self.root.as_ref())
            .map(|root| of(cx).of_project(root))
            .unwrap_or_default();
        if now != self.nav.pinned {
            self.nav.pinned = now;
            self.sync_groups();
            self.gather_open();
            self.save_nav();
        }
        // The page shown from Pinned was closed or unpinned there: back to this tab's own.
        if let Some(key) = self.visiting.clone()
            && of(cx).pin(&key).is_none()
        {
            self.end_visit(cx);
        }
        cx.notify();
    }

    /// The project just opened: its pinned pages, and the ones closed in Pinned while it was not open, gone from it.
    pub(super) fn take_pinned(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let closed = of(cx).closed_of(&root);
        if !closed.is_empty() {
            self.nav.open.retain(|o| !closed.contains(&o.item));
            change(cx, |pinned| pinned.forget_closed(&root));
        }
        self.nav.pinned = of(cx).of_project(&root);
    }

    /// Another tab of this window whose project is `project`; never one of `skip` (this one, one drawing now), which
    /// may not be read.
    pub(super) fn tab_of_project(
        &self,
        project: &std::path::Path,
        skip: &[EntityId],
        cx: &App,
    ) -> Option<Entity<Workspace>> {
        let shell = self.shell.as_ref()?.upgrade()?;
        (shell.read(cx).all().iter())
            .filter(|tab| !skip.contains(&tab.entity_id()))
            .find(|tab| tab.read(cx).root.as_deref() == Some(project))
            .cloned()
    }

    /// Pinned's row: folded or open, the same in every project.
    pub(super) fn toggle_pinned(&mut self, cx: &mut Context<Self>) {
        self.mark_motion(
            &format!("opens-{}", artoo_shell_api::spaces::PINNED.id()),
            cx,
        );
        change(cx, |pinned| pinned.shut = !pinned.shut);
    }

    /// A group's head under Pinned: folded or open.
    pub(super) fn fold_pinned_group(&mut self, id: u64, cx: &mut Context<Self>) {
        change(cx, |pinned| {
            if let Some(group) = pinned.tree.get_mut(id) {
                group.shut = !group.shut;
            }
        });
    }

    /// A pinned page clicked: here, the page of this project; of another, shown where you are (O1).
    pub(super) fn open_pinned(&mut self, key: &Route, cx: &mut Context<Self>) {
        let Some(pin) = of(cx).pin(key).cloned() else {
            return;
        };
        if self.root.as_deref() == Some(pin.project.as_path()) {
            self.end_visit(cx);
            self.nav.picked.clear();
            return self.show_open(&pin.item, cx);
        }
        self.visit(&pin, cx);
    }

    /// A pinned page's ×, or Close in every project: closed in its project, out of Pinned (Undo puts it back).
    pub(super) fn close_pinned(&mut self, key: &Route, cx: &mut Context<Self>) {
        let Some(pin) = of(cx).pin(key).cloned() else {
            return;
        };
        if self.root.as_deref() == Some(pin.project.as_path()) {
            return self.close_open(&pin.item, cx);
        }
        match self.tab_of_project(&pin.project, &[cx.entity_id()], cx) {
            Some(tab) => tab.update(cx, |tab, cx| tab.close_open(&pin.item, cx)),
            None => change(cx, |pinned| pinned.close_away(&pin.project, &pin.item)),
        }
    }
}

impl Workspace {
    /// Pinned page `pin`, of another project, shown where you are (Design round 49, O1): its project's tab — opened
    /// first when it is not — comes on screen with this tab's title bar, rail and menu around its page, so the page is
    /// drawn against its own repository and host, in its one state.
    pub(super) fn visit(&mut self, pin: &Pin, cx: &mut Context<Self>) {
        self.visiting = Some(pin.key());
        let (me, window, shell) = (cx.weak_entity(), self.window, self.shell.clone());
        let (project, item) = (pin.project.clone(), pin.item.clone());
        // After the click: the window and the shell are free then.
        cx.defer(move |cx| {
            let Some(shell) = shell.and_then(|s| s.upgrade()) else {
                return;
            };
            window
                .update(cx, |_, window, cx| {
                    let tab = shell.update(cx, |s, cx| s.open_tab(project, window, cx));
                    tab.update(cx, |tab, cx| tab.show_for(me, item, cx));
                })
                .ok();
        });
        cx.notify();
    }

    /// This tab on screen for `host`: its pinned page `item` with `host`'s title bar, rail and menu around it.
    pub(super) fn show_for(
        &mut self,
        host: gpui::WeakEntity<Workspace>,
        item: Route,
        cx: &mut Context<Self>,
    ) {
        self.host_tab = Some(host);
        if self.root.is_some() {
            self.show_pinned_item(&item, cx);
        } else {
            // Opened just now: once its pages are read back.
            self.visit_pending = Some(item);
        }
        cx.notify();
    }

    /// The tab just read its pages back: the pinned page it was opened to show.
    pub(super) fn show_pending_visit(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = self.visit_pending.take() {
            self.show_pinned_item(&item, cx);
        }
    }

    /// Pinned page `item` on screen here: as it was left when it is open, else opened again on its own page.
    fn show_pinned_item(&mut self, item: &Route, cx: &mut Context<Self>) {
        if self.nav.opened(item).is_some() {
            return self.show_open(item, cx);
        }
        let drawn = self.drawn();
        let page = drawn.item_page(item).unwrap_or_else(|| item.clone());
        if let Some(space) = drawn.space(&page) {
            self.show(space, Some(page), cx);
        }
    }

    /// This tab shows its own pages again: the visit of another project's page ends, this tab back on screen.
    pub(super) fn end_visit(&mut self, cx: &mut Context<Self>) {
        self.end_visit_to(None, cx)
    }

    /// `end_visit`, the window's tab `select` on screen after it (the rail's click) rather than this one.
    pub(super) fn end_visit_to(&mut self, select: Option<usize>, cx: &mut Context<Self>) {
        if self.visiting.take().is_none() {
            return;
        }
        let (me, window, shell) = (cx.entity_id(), self.window, self.shell.clone());
        cx.defer(move |cx| {
            let Some(shell) = shell.and_then(|s| s.upgrade()) else {
                return;
            };
            window
                .update(cx, |_, window, cx| {
                    let tabs = shell.read(cx).all().to_vec();
                    for tab in &tabs {
                        tab.update(cx, |tab, cx| {
                            if tab.host_tab.as_ref().map(|h| h.entity_id()) == Some(me) {
                                tab.host_tab = None;
                                cx.notify();
                            }
                        });
                    }
                    if let Some(ix) =
                        select.or_else(|| tabs.iter().position(|t| t.entity_id() == me))
                    {
                        shell.update(cx, |s, cx| s.select(ix, window, cx));
                    }
                })
                .ok();
        });
        cx.notify();
    }

    /// The page shown for another tab went elsewhere in its own project (a link to a branch, a file): the project
    /// switches — this tab is on screen as itself, the other no longer visiting.
    pub(super) fn leave_host(&mut self, cx: &mut App) {
        let Some(host) = self.host_tab.take() else {
            return;
        };
        cx.defer(move |cx| {
            host.update(cx, |host, cx| {
                host.visiting = None;
                cx.notify();
            })
            .ok();
        });
    }

    /// This tab's own pinned pages' rows, lent to its host's menu while drawn for it: the host may not read this
    /// tab while it draws.
    pub(super) fn lend_rows(&self, cx: &App) -> Vec<(Route, super::spaces::OpenRow)> {
        let Some(root) = self.root.as_ref() else {
            return Vec::new();
        };
        // Each by its key in Pinned, whose path may be written apart from this tab's (a trailing `/`).
        (of(cx).pins.iter())
            .filter(|pin| pin.project == *root)
            .filter_map(|pin| Some((pin.key(), self.item_row(self.nav.opened(&pin.item)?, cx))))
            .collect()
    }

    /// Pinned's row `key`, just pinned from here, lit a moment: its ring, then its fade (Design round 49).
    fn light_pin(&mut self, key: Route, cx: &mut Context<Self>) {
        self.pin_lit = Some((key, std::time::Instant::now()));
        cx.spawn(async move |this, cx| {
            let lit = artoo_shell_api::spaces::LIT + artoo_shell_api::spaces::LIT_FADE;
            cx.background_executor().timer(lit).await;
            this.update(cx, |this, cx| {
                this.pin_lit = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Whether Pinned's row `key` is lit, just pinned from here.
    pub(super) fn pin_lit(&self, key: &Route) -> bool {
        (self.pin_lit.as_ref()).is_some_and(|(lit, at)| {
            lit == key
                && at.elapsed() < artoo_shell_api::spaces::LIT + artoo_shell_api::spaces::LIT_FADE
        })
    }

    /// The tab this one is on screen for, while it shows its pinned page there.
    pub(super) fn host(&self) -> Option<Entity<Workspace>> {
        self.host_tab.as_ref()?.upgrade()
    }

    /// A key of the tab rather than of the page (⌘1–9, ⌃⇥, ⌘T, ⌘⇧W, ⌘], the open pages' steps, the project's name):
    /// while this tab is on screen for another, showing its pinned page there (Design round 49, O1), the key is that
    /// tab's — its page comes back and the key acts there. Every other key, ⌘K and the searches too, is the page's
    /// you see.
    pub(super) fn tab_key<A: gpui::Action + Clone>(
        act: fn(&mut Workspace, &A, &mut Window, &mut Context<Workspace>),
        cx: &Context<Self>,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |this, key: &A, window, cx| {
            let Some(host) = this.host() else {
                return act(this, key, window, cx);
            };
            host.update(cx, |host, cx| host.end_visit(cx));
            // After the visit ended (`end_visit` puts the host back on screen first).
            let (key, host, window) = (key.clone(), host.downgrade(), window.window_handle());
            cx.defer(move |cx| {
                window
                    .update(cx, |_, window, cx| {
                        host.update(cx, |host, cx| act(host, &key, window, cx)).ok();
                    })
                    .ok();
            });
        })
    }
}

/// The words a toast names a page by: its number (`!412`), else its title.
fn short(label: &str) -> String {
    let (number, title) = super::nav::split_number(label);
    if number.trim().is_empty() {
        title.to_owned()
    } else {
        number.trim().to_owned()
    }
}

impl Workspace {
    /// Pin to every project: open page `item` of this project leaves its tab and is the last of Pinned, said with
    /// Undo (`!412 pinned to every project`).
    pub(super) fn pin_page(&mut self, item: &Route, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(label) = self.nav.opened(item).map(|o| self.item_row(o, cx).label) else {
            return;
        };
        let before = of(cx);
        self.mark_motion(
            &format!("opens-{}", artoo_shell_api::spaces::PINNED.id()),
            cx,
        );
        if change(cx, |pinned| {
            pinned.shut = false;
            pinned.add(&root, item, &label)
        }) {
            self.light_pin(key(&root, item), cx);
            self.said_with_undo(
                format!("{} pinned to every project", short(&label)),
                before,
                None,
                cx,
            );
        }
    }

    /// Unpin: the page back under its tab in its project, at the bottom, said with Undo (`!398 unpinned`).
    pub(super) fn unpin(&mut self, key: &Route, cx: &mut Context<Self>) {
        let Some((project, item)) = of_key(key) else {
            return;
        };
        let before = of(cx);
        if let Some(pin) = change(cx, |pinned| pinned.remove(&project, &item)) {
            self.said_with_undo(format!("{} unpinned", short(&pin.label)), before, None, cx);
        }
    }

    /// Open page `item` of this project closed while pinned (`close_open`): out of Pinned, said with Undo, which
    /// opens it again here and puts it back where it stood in Pinned.
    pub(super) fn closed_pinned(&mut self, opened: Opened, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let before = of(cx);
        if let Some(pin) = change(cx, |pinned| pinned.remove(&root, &opened.item)) {
            let words = format!("{} closed in every project", short(&pin.label));
            self.said_with_undo(words, before, Some(opened), cx);
        }
    }

    /// `words` in a toast, its Undo putting Pinned back as it was `before` — and page `reopen` open here again.
    fn said_with_undo(
        &mut self,
        words: String,
        before: Pinned,
        reopen: Option<Opened>,
        cx: &mut Context<Self>,
    ) {
        let (tab, back) = (
            cx.weak_entity(),
            std::cell::Cell::new(Some((before, reopen))),
        );
        let undo = std::rc::Rc::new(move |cx: &mut App| {
            let Some((before, reopen)) = back.take() else {
                return;
            };
            if let Some(opened) = reopen {
                tab.update(cx, |this, cx| {
                    if this.nav.opened(&opened.item).is_none() {
                        this.nav.open.push(opened);
                        this.save_nav();
                        cx.notify();
                    }
                })
                .ok();
            }
            change(cx, |pinned| *pinned = before);
        });
        self.toasts.update(cx, |t, cx| {
            t.show_with(artoo_ui_kit::toast::Words::new(words), "Undo", undo, cx)
        });
    }

    /// A pinned page's right click (Design round 77, A3): Rename…, Unpin, Move to ▸; Close in every project, Close
    /// others.
    pub(super) fn pinned_context(
        &mut self,
        key: &Route,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        use super::menu::{Act, Entry};
        let others: Vec<Route> = (of(cx).pins.iter())
            .map(Pin::key)
            .filter(|k| k != key)
            .collect();
        let (rename, unpin, close) = (key.clone(), key.clone(), key.clone());
        let first = vec![
            Entry::new(
                "Rename\u{2026}",
                Act::new(move |this, _, cx| this.rename_pinned(&rename, cx)),
            )
            .icon("pencil")
            .key("or double-click"),
            Entry::new("Unpin", Act::new(move |this, _, cx| this.unpin(&unpin, cx)))
                .icon("pin-off"),
            self.pinned_move_to_entry(super::groups::Unit::Page(key.clone()), cx),
        ];
        // Its link on the host (Design round 77, A3): a page of this project's read here, another's in its project's tab
        // while that is open.
        let pin = of(cx).pin(key).cloned();
        let here = pin
            .as_ref()
            .is_some_and(|p| self.root.as_deref() == Some(p.project.as_path()));
        let away = pin
            .as_ref()
            .filter(|_| !here)
            .and_then(|p| self.tab_of_project(&p.project, &[cx.entity_id()], cx));
        let copy = match (pin, here, away) {
            (Some(pin), true, _) => {
                let item = pin.item;
                Entry::new(
                    "Copy link",
                    Act::new(move |this, _, cx| this.copy_pinned_link(item.clone(), cx)),
                )
            }
            (Some(pin), false, Some(tab)) => {
                let (item, tab) = (pin.item, tab.downgrade());
                Entry::new(
                    "Copy link",
                    Act::new(move |_, _, cx| {
                        tab.update(cx, |tab, cx| tab.copy_pinned_link(item.clone(), cx))
                            .ok();
                    }),
                )
            }
            _ => Entry::off("Copy link"),
        }
        .icon("link");
        let second = vec![
            Entry::new(
                "Close in every project",
                Act::new(move |this, _, cx| this.close_pinned(&close, cx)),
            )
            .icon("x")
            .key("⌘W"),
            if others.is_empty() {
                Entry::off("Close others")
            } else {
                Entry::new(
                    "Close others",
                    Act::new(move |this, _, cx| {
                        for key in &others {
                            this.close_pinned(key, cx);
                        }
                    }),
                )
            },
        ];
        self.open_menu(at, vec![first, vec![copy], second], cx);
    }

    /// Copy link on a pinned page of this project: its link copied, or why it has none. Read once the tab's update is
    /// over, as Copy link on the page on screen is: the page's owner may read the tab.
    fn copy_pinned_link(&mut self, route: Route, cx: &mut Context<Self>) {
        let tab = cx.weak_entity();
        let app: &mut gpui::App = cx;
        app.defer(move |cx| {
            let said = tab.read_with(cx, |this, cx| this.route_link(&route, false, cx));
            tab.update(cx, |this, cx| match said {
                Ok(Ok(link)) => this.link_copied(link.url, &link.what, cx),
                Ok(Err(why)) => this.toast_info(why.into(), cx),
                Err(_) => {}
            })
            .ok();
        });
    }

    /// Rename… on a pinned page: its row becomes the field, the name kept for its project's page.
    pub(super) fn rename_pinned(&mut self, key: &Route, cx: &mut Context<Self>) {
        if of(cx).pin(key).is_some() {
            self.start_rename(key.clone(), cx);
        }
    }
}

impl Workspace {
    /// ⌘K's Pin to every project: the open page on screen pinned, or unpinned when it is.
    pub(super) fn pin_shown(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(item) = self.nav_page().and_then(|p| self.item_of(p)) else {
            return;
        };
        if self.nav.pinned.contains(&item) {
            self.unpin(&key(&root, &item), cx)
        } else {
            self.pin_page(&item, cx)
        }
    }
}

use super::groups::{Target, Unit};
use super::menu::{Act, Entry};

/// Every page under Pinned stands in its one list.
fn tab_of(_: &Route) -> String {
    TAB.to_owned()
}

impl Workspace {
    /// `unit` of Pinned moved by a drop or Move to: in its tree, as any tab's (round 48).
    pub(super) fn move_in_pinned(&mut self, unit: &Unit, to: Target, cx: &mut Context<Self>) {
        change(cx, |pinned| {
            if let Some(plan) = pinned.tree.plan(unit, to, &tab_of) {
                pinned.tree.apply(unit, &plan);
            }
        });
    }

    /// `Move to ▸` on a row of Pinned: Pinned's top for a group, its groups, New group… for a page.
    pub(super) fn pinned_move_to_entry(&self, unit: Unit, cx: &App) -> Entry {
        let pinned = of(cx);
        let top = List::Tab(TAB.to_owned());
        let here = pinned.tree.find(&unit).map(|(list, _)| list);
        let goes = |list: &List| {
            pinned
                .tree
                .plan(&unit, Target::List(list.clone()), &tab_of)
                .is_some()
        };
        let mut entries = Vec::new();
        if matches!(unit, Unit::Group(_)) && here.as_ref() != Some(&top) && goes(&top) {
            let unit = unit.clone();
            entries.push(Entry::new(
                "Pinned",
                Act::new(move |this, _, cx| {
                    this.move_in_pinned(&unit, Target::List(List::Tab(TAB.to_owned())), cx)
                }),
            ));
        }
        for (depth, group) in pinned.tree.all(&top) {
            let into = List::Group(group.id);
            let name = format!("{}{}", "\u{2003}".repeat(depth), group.name);
            if here.as_ref() == Some(&into) {
                entries.push(
                    Entry::new(name, Act::new(|_, _, _| {}))
                        .icon("folder")
                        .checked(true),
                );
            } else if goes(&into) {
                let unit = unit.clone();
                entries.push(
                    Entry::new(
                        name,
                        Act::new(move |this, _, cx| {
                            this.move_in_pinned(&unit, Target::List(into.clone()), cx)
                        }),
                    )
                    .icon("folder"),
                );
            }
        }
        let mut menu = vec![entries];
        if let (Unit::Page(key), Some(list)) = (&unit, here) {
            let key = key.clone();
            menu.push(vec![
                Entry::new(
                    "New group\u{2026}",
                    Act::new(move |this, _, cx| {
                        let id = change(cx, |pinned| {
                            pinned.tree.start(&list, std::slice::from_ref(&key))
                        });
                        this.start_pinned_group_rename(id, cx);
                    }),
                )
                .icon("plus"),
            ]);
        }
        menu.retain(|entries| !entries.is_empty());
        Entry::new("Move to", Act::new(|_, _, _| {}))
            .icon("folder")
            .subs(menu)
    }

    /// A group's head under Pinned right-clicked: New subgroup…, Rename…, Move to ▸; Ungroup, Close pages — or Delete
    /// group when it is empty.
    pub(super) fn pinned_group_context(
        &mut self,
        id: u64,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let sub = Entry::new(
            "New subgroup\u{2026}",
            Act::new(move |this, _, cx| {
                let new = change(cx, |pinned| {
                    let new = pinned.tree.subgroup(id);
                    if let Some(group) = pinned.tree.get_mut(id) {
                        group.shut = false;
                    }
                    new
                });
                if let Some(new) = new {
                    this.start_pinned_group_rename(new, cx);
                }
            }),
        )
        .icon("plus");
        let rename = Entry::new(
            "Rename\u{2026}",
            Act::new(move |this, _, cx| this.start_pinned_group_rename(id, cx)),
        )
        .icon("pencil");
        let ungroup =
            Act::new(move |_, _, cx| change(cx, |pinned| pinned.tree.ungroup(id, &tab_of)));
        let empty = of(cx).tree.get(id).is_some_and(|g| g.kids.is_empty());
        let last = if empty {
            vec![Entry::new("Delete group", ungroup).icon("trash").danger()]
        } else {
            let close = Act::new(move |this, _, cx| {
                for key in of(cx).tree.pages(id) {
                    this.close_pinned(&key, cx);
                }
            });
            vec![
                Entry::new("Ungroup", ungroup),
                Entry::new("Close pages", close).icon("x"),
            ]
        };
        let groups = vec![
            vec![sub, rename, self.pinned_move_to_entry(Unit::Group(id), cx)],
            last,
        ];
        self.open_menu(at, groups, cx);
    }

    /// A group of Pinned's name typed in its head.
    pub(super) fn start_pinned_group_rename(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(name) = of(cx).tree.get(id).map(|g| g.name.clone()) else {
            return;
        };
        self.renaming = None;
        self.renaming_group = Some(id);
        self.pin_group_rename = true;
        self.label_name = name;
        self.start_field(super::lists::Field::Rename, cx);
    }

    /// The name typed for a group of Pinned, kept; empty, it is a new group's.
    pub(super) fn save_pinned_group_name(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.pin_group_rename) {
            return;
        }
        let Some(id) = self.renaming_group else {
            return;
        };
        let name = self.label_name.trim().to_owned();
        change(cx, |pinned| {
            if let Some(group) = pinned.tree.get_mut(id) {
                group.name = if name.is_empty() {
                    super::groups::NEW.to_owned()
                } else {
                    name
                };
            }
        });
    }
}

/// A group of Pinned's key in the menu: apart from a project's groups, whose ids are their own tree's.
const GROUP_KEY: &str = "pin-group=";

/// A row of Pinned as the menu keys it: a pinned page by its key route, a group by `GROUP_KEY`.
pub(super) fn unit_key(unit: &Unit) -> String {
    match unit {
        Unit::Page(key) => key.text(),
        Unit::Group(id) => format!("{GROUP_KEY}{id}"),
    }
}

/// `unit_key` read back; none for a row that is not Pinned's.
pub(super) fn unit_of(key: &str) -> Option<Unit> {
    match key.strip_prefix(GROUP_KEY) {
        Some(id) => id.parse().ok().map(Unit::Group),
        None => Route::parse(key)
            .filter(|route| of_key(route).is_some())
            .map(Unit::Page),
    }
}

impl Workspace {
    /// What a drop of the row being dragged does on Pinned's row `row`: Pinned's own rows move in its tree.
    pub(super) fn pinned_row_drops(&self, row: &Unit, cx: &App) -> artoo_shell_api::spaces::Drops {
        use super::groups::At;
        let Some(key) = artoo_shell_api::spaces::dragging(cx) else {
            return Default::default();
        };
        // A page of this project's tabs: pinned, then placed by the drop as in any tab (round 48) — into a group,
        // at an edge, or a group made with a page.
        if let Some(Unit::Page(item)) = Unit::read(&key).filter(|_| unit_of(&key).is_none())
            && self.nav.opened(&item).is_some()
        {
            return artoo_shell_api::spaces::Drops {
                before: true,
                after: matches!(row, Unit::Page(_)),
                onto: true,
            };
        }
        let Some(from) = unit_of(&key).filter(|d| d != row) else {
            return Default::default();
        };
        let tree = of(cx).tree;
        let plan = |at| {
            tree.plan(&from, Target::Row(row.clone(), at), &tab_of)
                .is_some()
        };
        artoo_shell_api::spaces::Drops {
            before: plan(At::Before),
            after: matches!(row, Unit::Page(_)) && plan(At::After),
            onto: plan(At::Onto),
        }
    }

    /// What a drop does on Pinned's own row (Design round 49, M2): a page or a group of this project pins; a row of
    /// Pinned goes to its top.
    pub(super) fn pinned_list_drops(&self, cx: &App) -> artoo_shell_api::spaces::Drops {
        let Some(key) = artoo_shell_api::spaces::dragging(cx) else {
            return Default::default();
        };
        let onto = match unit_of(&key) {
            Some(unit) => (of(cx).tree)
                .plan(&unit, Target::List(List::Tab(TAB.to_owned())), &tab_of)
                .is_some(),
            None => match Unit::read(&key) {
                Some(Unit::Page(item)) => self.nav.opened(&item).is_some(),
                Some(Unit::Group(id)) => self.nav.groups.get(id).is_some(),
                None => false,
            },
        };
        artoo_shell_api::spaces::Drops {
            onto,
            ..Default::default()
        }
    }

    /// A row dropped on Pinned's row: this project's page pinned, or its group with its pages (a group of Pinned
    /// of the same name); a row of Pinned to its top.
    pub(super) fn dropped_on_pinned(&mut self, from: &str, cx: &mut Context<Self>) {
        if let Some(unit) = unit_of(from) {
            return self.move_in_pinned(&unit, Target::List(List::Tab(TAB.to_owned())), cx);
        }
        match Unit::read(from) {
            Some(Unit::Page(item)) => {
                // Several picked with shift go together.
                let picked = self.nav.picked.clone();
                if picked.len() > 1 && picked.contains(&item) {
                    for item in &picked {
                        self.pin_page(item, cx);
                    }
                    self.nav.picked.clear();
                } else {
                    self.pin_page(&item, cx);
                }
            }
            Some(Unit::Group(id)) => self.pin_group(id, cx),
            None => {}
        }
    }

    /// This project's group `id` pinned with its pages: a group of Pinned of its name holds them, and it leaves the
    /// project's tree (said with Undo).
    pub(super) fn pin_group(&mut self, id: u64, cx: &mut Context<Self>) {
        let (Some(root), Some(group)) = (self.root.clone(), self.nav.groups.get(id).cloned())
        else {
            return;
        };
        let items = self.nav.groups.pages(id);
        let labels: Vec<(Route, String)> = (items.iter())
            .filter_map(|item| {
                Some((
                    item.clone(),
                    self.item_row(self.nav.opened(item)?, cx).label,
                ))
            })
            .collect();
        let before = of(cx);
        change(cx, |pinned| {
            pinned.shut = false;
            let keys: Vec<Route> = (labels.iter())
                .filter(|(item, label)| pinned.add(&root, item, label))
                .map(|(item, _)| key(&root, item))
                .collect();
            let made = pinned.tree.start(&List::Tab(TAB.to_owned()), &keys);
            if let Some(made) = pinned.tree.get_mut(made) {
                made.name = group.name.clone();
            }
        });
        self.regroup(cx, |groups, tabs| groups.ungroup(id, &|item| tabs.of(item)));
        self.said_with_undo(
            format!("{} pinned to every project", group.name),
            before,
            None,
            cx,
        );
    }

    /// A row dropped on a row of Pinned: one of Pinned's moved in its tree; a page of this project's tabs pinned and
    /// placed there.
    pub(super) fn dropped_in_pinned(
        &mut self,
        from: &str,
        to: &str,
        at: super::groups::At,
        cx: &mut Context<Self>,
    ) {
        let Some(to) = unit_of(to) else {
            return;
        };
        let from = match unit_of(from) {
            Some(from) => from,
            // A page of this project's tabs: pinned first, then placed where it was dropped.
            None => match (Unit::read(from), self.root.clone()) {
                (Some(Unit::Page(item)), Some(root)) if self.nav.opened(&item).is_some() => {
                    self.pin_page(&item, cx);
                    Unit::Page(key(&root, &item))
                }
                _ => return,
            },
        };
        let made = change(cx, |pinned| {
            let plan = pinned.tree.plan(&from, Target::Row(to, at), &tab_of)?;
            pinned.tree.apply(&from, &plan)
        });
        // A page dropped on another made a group: its name is typed next.
        if let Some(id) = made {
            self.start_pinned_group_rename(id, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mr(n: u32) -> Route {
        Route {
            kind: "requests.request".to_owned(),
            args: format!("{{\"number\":{n}}}"),
        }
    }

    #[test]
    fn a_pinned_page_is_its_project_and_its_route_as_one_route() {
        let project = PathBuf::from("/work/payments-service");
        let key = key(&project, &mr(398));
        assert_eq!(Route::parse(&key.text()), Some(key.clone()));
        assert_eq!(of_key(&key), Some((project, mr(398))));
        assert_eq!(of_key(&mr(398)), None);
    }

    #[test]
    fn pages_go_to_the_bottom_once_and_the_list_comes_back_from_its_file() {
        let (ps, ledger) = (PathBuf::from("/work/ps"), PathBuf::from("/work/ledger"));
        let mut pinned = Pinned::default();
        assert!(pinned.add(&ps, &mr(398), "!398 Retry the payment"));
        assert!(pinned.add(&ledger, &mr(88), "!88 Ledger lines"));
        assert!(!pinned.add(&ps, &mr(398), "again"));
        let rows: Vec<Route> = (pinned.rows().into_iter())
            .filter_map(|(_, row)| match row {
                Row::Page(key) => Some(key.clone()),
                Row::Head(_) => None,
            })
            .collect();
        assert_eq!(rows, vec![key(&ps, &mr(398)), key(&ledger, &mr(88))]);
        let group = pinned
            .tree
            .start(&List::Tab(TAB.to_owned()), &[key(&ledger, &mr(88))]);
        pinned.shut = true;
        let back = Pinned::read(&pinned.text());
        assert_eq!(back.pins, pinned.pins);
        assert!(back.shut);
        assert_eq!(back.tree.pages(group), vec![key(&ledger, &mr(88))]);
        assert_eq!(back.of_project(&ps), vec![mr(398)]);
        let mut back = back;
        assert_eq!(
            back.remove(&ps, &mr(398)).map(|p| p.label),
            Some("!398 Retry the payment".to_owned())
        );
        assert!(!back.has(&ps, &mr(398)));
        assert_eq!(back.tree.pages(group), vec![key(&ledger, &mr(88))]);
    }

    #[test]
    fn what_is_not_the_list_reads_as_an_empty_one() {
        assert!(Pinned::read("").is_empty());
        assert!(Pinned::read("repo\t0\t-").is_empty());
    }
}
