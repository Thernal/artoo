//! The tab's side of the groups of open pages (#246, Design rounds 46 and 48; the rules in `groups`): the Groups tab,
//! Move to ▸ in a page's and a group's menu, a row dropped on another, on a tab or at the menu's end, a group folded,
//! named, made inside another, ungrouped, its pages closed, a row moved by ⌃⌥↑ ⌃⌥↓, and the toast with Undo when a
//! group goes to Groups, the last page leaves one, or the Groups tab ends.

use super::Workspace;
use super::groups::{At, Groups, List, Plan, Target, Unit};
use super::menu::{Act, Entry};
use super::nav::Opened;
use super::spaces::GROUPS;
use artoo_core::route::Route;
use artoo_shell_api::spaces::{DropAt, Drops, Space};
use artoo_ui_kit::toast::Words;
use gpui::{App, Context, Pixels, Point};
use std::cell::Cell;
use std::rc::Rc;

/// What stood before a change of the groups: the tree, and the open pages with their places — what Undo puts back.
pub(super) struct Before {
    groups: Groups,
    open: Vec<Opened>,
}

/// The tab of each open page, as `Groups` asks it.
pub(super) struct Tabs(Vec<(Route, String)>);

impl Tabs {
    pub fn of(&self, item: &Route) -> String {
        (self.0.iter())
            .find(|(o, _)| o == item)
            .map_or_else(String::new, |(_, t)| t.clone())
    }
}

/// The list a space's row stands for: a tab's, the Groups tab's.
pub(super) fn list_of(space: Space) -> List {
    match space {
        GROUPS => List::Groups,
        tab => List::Tab(tab.name().to_owned()),
    }
}

impl From<DropAt> for At {
    fn from(at: DropAt) -> At {
        match at {
            DropAt::Before => At::Before,
            DropAt::After => At::After,
            DropAt::Onto => At::Onto,
        }
    }
}

impl Workspace {
    /// The open pages, each with its tab.
    pub(super) fn open_tabs(&self) -> Tabs {
        Tabs(
            (self.nav.open.iter())
                // A pinned page stands under Pinned alone (Design round 49).
                .filter(|o| !self.nav.pinned.contains(&o.item))
                .map(|o| {
                    let tab = self.item_space(&o.item);
                    (
                        o.item.clone(),
                        tab.map_or_else(String::new, |s| s.name().to_owned()),
                    )
                })
                .collect(),
        )
    }

    /// The tree as the open pages are now, without changing the kept one: what the menu draws.
    pub(super) fn synced_groups(&self) -> Groups {
        let mut groups = self.nav.groups.clone();
        groups.sync(&self.open_tabs().0);
        groups
    }

    /// The kept tree told of the pages opened and closed since.
    pub(super) fn sync_groups(&mut self) {
        let open = self.open_tabs();
        self.nav.groups.sync(&open.0);
    }

    pub(super) fn before_groups(&self) -> Before {
        Before {
            groups: self.nav.groups.clone(),
            open: self.nav.open.clone(),
        }
    }

    /// After a change from `before`: the order follows the tree, and it is kept; a group no page is left in stays
    /// (#253). What changed more than an order is said with Undo: a group gone to Groups, the Groups tab gone.
    pub(super) fn regrouped(&mut self, before: Before, cx: &mut Context<Self>) {
        self.regrouped_moving(before, None, cx);
    }

    /// `regrouped`, `moved` the row a drop or Move to took: when nothing more is said, its new place is, with
    /// Undo (`!398 moved to Refunds`).
    fn regrouped_moving(&mut self, before: Before, moved: Option<&Unit>, cx: &mut Context<Self>) {
        self.sync_groups();
        self.gather_open();
        let was = &before.groups;
        let came = (self.nav.groups.all(&List::Groups).into_iter())
            .find(|(_, g)| {
                (was.find(&Unit::Group(g.id)))
                    .and_then(|(list, _)| was.home(&list))
                    .is_some_and(|home| home != List::Groups)
            })
            .map(|(_, g)| g.name.clone());
        let gone = !was.shared.is_empty() && self.nav.groups.shared.is_empty();
        let words = match came {
            Some(name) => Some(Words::new(format!("{name} moved to Groups"))),
            None if gone => Some(Words::new("Groups closed")),
            _ => moved.and_then(|unit| {
                let from = was.find(unit)?.0;
                let (to, _) = self.nav.groups.find(unit)?;
                // A group the drop made has its name typed next: that is what is said, not where the row went.
                let made = matches!(to, List::Group(id) if was.get(id).is_none());
                (from != to && !made).then(|| {
                    let name = self.unit_name(unit, cx);
                    Words::new(format!("{name} moved to {}", self.list_name(&to, cx)))
                })
            }),
        };
        if let Some(words) = words {
            let (tab, back) = (cx.weak_entity(), Cell::new(Some(before)));
            let undo = Rc::new(move |cx: &mut App| {
                if let Some(before) = back.take() {
                    tab.update(cx, |this, cx| this.undo_groups(before, cx)).ok();
                }
            });
            self.toasts
                .update(cx, |t, cx| t.show_with(words, "Undo", undo, cx));
        }
        self.save_nav();
        cx.notify();
    }

    /// Undo: the tree as it was, and the pages closed since opened again where they stood.
    fn undo_groups(&mut self, before: Before, cx: &mut Context<Self>) {
        for (at, page) in before.open.iter().enumerate() {
            if self.nav.opened(&page.item).is_none() {
                let at = at.min(self.nav.open.len());
                self.nav.open.insert(at, page.clone());
            }
        }
        self.nav.groups = before.groups;
        self.sync_groups();
        self.gather_open();
        self.save_nav();
        cx.notify();
    }

    /// The open pages in the tree's order: ⌥⌘→ and the menu's shift-pick go as the menu draws them.
    pub(super) fn gather_open(&mut self) {
        let order = self.nav.groups.order();
        let at = |item: &Route| order.iter().position(|i| i == item).unwrap_or(usize::MAX);
        self.nav.open.sort_by_key(|o| at(&o.item));
    }

    /// A change of the tree, `change` told it and each page's tab; a page put somewhere by hand stays, no longer
    /// only looked at (#194).
    pub(super) fn regroup<T>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Groups, &Tabs) -> T,
    ) -> T {
        self.regroup_moving(None, cx, change)
    }

    /// `regroup`, `moved` the row a drop or Move to takes somewhere: its new place is said with Undo.
    fn regroup_moving<T>(
        &mut self,
        moved: Option<&Unit>,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Groups, &Tabs) -> T,
    ) -> T {
        self.sync_groups();
        let before = self.before_groups();
        let tabs = self.open_tabs();
        let out = change(&mut self.nav.groups, &tabs);
        let groups = &self.nav.groups;
        for open in &mut self.nav.open {
            let unit = Unit::Page(open.item.clone());
            if groups.of(&open.item).is_some() || groups.find(&unit) != before.groups.find(&unit) {
                open.preview = false;
            }
        }
        self.regrouped_moving(before, moved, cx);
        out
    }

    /// What a row is called in a toast: a group by its name, a page by its row's words.
    fn unit_name(&self, unit: &Unit, cx: &App) -> String {
        match unit {
            Unit::Group(id) => {
                (self.nav.groups.get(*id)).map_or_else(String::new, |g| g.name.clone())
            }
            Unit::Page(item) => {
                (self.nav.opened(item)).map_or_else(String::new, |o| self.item_row(o, cx).label)
            }
        }
    }

    /// What a list is called in a toast: a group by its name, a tab by its space's.
    fn list_name(&self, list: &List, cx: &App) -> String {
        match list {
            List::Group(id) => {
                (self.nav.groups.get(*id)).map_or_else(String::new, |g| g.name.clone())
            }
            List::Groups => "Groups".to_owned(),
            List::Tab(name) => (self.offered_spaces(cx).into_iter())
                .find(|s| s.space.name() == name)
                .map_or_else(|| name.clone(), |s| s.label.to_owned()),
        }
    }

    /// What `from` let go on `to` would do; none where it may not go.
    fn drop_plan(&self, groups: &Groups, tabs: &Tabs, from: &Unit, to: Target) -> Option<Plan> {
        groups.plan(from, to, &|item| tabs.of(item))
    }

    /// What a drop of the row being dragged does on row `row`, as the menu is drawn during the drag.
    pub(super) fn row_drops(
        &self,
        groups: &Groups,
        tabs: &Tabs,
        dragged: Option<&Unit>,
        row: &Unit,
    ) -> Drops {
        let Some(from) = dragged.filter(|d| *d != row) else {
            return Drops::default();
        };
        let plan = |at| self.drop_plan(groups, tabs, from, Target::Row(row.clone(), at));
        let onto = plan(At::Onto);
        Drops {
            before: plan(At::Before).is_some(),
            // Below a group's head stands what is in it: its After is not drawn.
            after: matches!(row, Unit::Page(_)) && plan(At::After).is_some(),
            onto: onto.is_some(),
        }
    }

    /// What a drop of the row being dragged does on the row of `space`, or at the menu's end (`GROUPS`).
    pub(super) fn list_drops(
        &self,
        groups: &Groups,
        tabs: &Tabs,
        dragged: Option<&Unit>,
        space: Space,
    ) -> Drops {
        let Some(from) = dragged else {
            return Drops::default();
        };
        let plan = self.drop_plan(groups, tabs, from, Target::List(list_of(space)));
        Drops {
            onto: plan.is_some(),
            ..Drops::default()
        }
    }

    /// The row of key `from` let go on `to`: done as `Groups::plan` says; a group a drop made has its name typed. A
    /// page picked with shift takes the others picked along (artoo-reports #30).
    pub(super) fn drop_unit(&mut self, from: &str, to: Target, cx: &mut Context<Self>) {
        let Some(from) = Unit::read(from) else {
            return;
        };
        let (groups, tabs) = (self.synced_groups(), self.open_tabs());
        let along = self.picked_along(&groups, &from, &to);
        if along.len() > 1 {
            let made = self.regroup_moving(Some(&from), cx, |g, tabs| {
                g.apply_all(&along, &to, &|item| tabs.of(item))
            });
            if let Some(id) = made {
                self.start_group_rename(id, cx);
            }
            return;
        }
        let Some(plan) = self.drop_plan(&groups, &tabs, &from, to) else {
            return;
        };
        if let Some(id) = self.regroup_moving(Some(&from), cx, |g, _| g.apply(&from, &plan)) {
            self.start_group_rename(id, cx);
        }
    }

    /// What a drop of `from` on `to` moves: when `from` is a page picked with shift, every page picked, in the menu's
    /// order, the row dropped on left out; else `from` alone.
    fn picked_along(&self, groups: &Groups, from: &Unit, to: &Target) -> Vec<Unit> {
        let picked = &self.nav.picked;
        if !matches!(from, Unit::Page(item) if picked.contains(item)) {
            return vec![from.clone()];
        }
        let onto = match to {
            Target::Row(Unit::Page(item), _) => Some(item),
            _ => None,
        };
        (groups.order().into_iter())
            .filter(|item| picked.contains(item) && Some(item) != onto)
            .map(Unit::Page)
            .collect()
    }

    /// `Move to ▸` in the menu of a page or a group: where it may go, a second menu opened on hover.
    pub(super) fn move_to_entry(&self, unit: Unit, cx: &App) -> Entry {
        Entry::new("Move to", Act::new(|_, _, _| {}))
            .icon("folders")
            .subs(self.move_groups(unit, cx))
    }

    /// The tops of the menu in its order: each tab's list, and the Groups tab's, with their names.
    fn menu_tops(&self, cx: &App) -> Vec<(List, &'static str)> {
        let offered = self.offered_spaces(cx);
        (artoo_shell_api::spaces::ordered(&self.layout.spaces, &offered).into_iter())
            .map(|s| (list_of(s.space), s.label))
            .collect()
    }

    /// Where `unit` may go, in the menu's order: the groups of each tab and of Groups, each in by how deep it is,
    /// the one it is in checked; for a group the tops it may go to (its tab, Groups); for a page New group… last.
    fn move_groups(&self, unit: Unit, cx: &App) -> Vec<Vec<Entry>> {
        let (groups, tabs) = (self.synced_groups(), self.open_tabs());
        let here = groups.find(&unit).map(|(list, _)| list);
        let goes = |list: &List| {
            self.drop_plan(&groups, &tabs, &unit, Target::List(list.clone()))
                .is_some()
        };
        let mut menu: Vec<Vec<Entry>> = Vec::new();
        for (top, label) in self.menu_tops(cx) {
            let mut entries = Vec::new();
            if matches!(unit, Unit::Group(_)) && here.as_ref() != Some(&top) && goes(&top) {
                entries.push(self.move_entry(&unit, top.clone(), label.to_owned()));
            }
            // Each group with its folder, as the design's second menu (the owner, 2026-11-26); one with subgroups
            // opens them in a menu beside it on hover, itself first in it (the owner, 2026-12-03: not indented).
            let all = groups.all(&top);
            let mut at = 0;
            entries.extend(self.move_level(&unit, &all, &mut at, 0, here.as_ref(), &goes));
            if !entries.is_empty() {
                menu.push(entries);
            }
        }
        if let (Unit::Page(item), Some(list)) = (&unit, here) {
            let item = item.clone();
            menu.push(vec![
                Entry::new(
                    "New group\u{2026}",
                    Act::new(move |this, _, cx| {
                        let id =
                            this.regroup(cx, |g, _| g.start(&list, std::slice::from_ref(&item)));
                        this.start_group_rename(id, cx);
                    }),
                )
                .icon("plus"),
            ]);
        }
        menu
    }

    /// The groups of `all` (the tree in its order, each with how deep it is) from `at` on that are `depth` deep, until
    /// one less deep: each where `unit` may go or is, with its subgroups in a menu beside it.
    fn move_level(
        &self,
        unit: &Unit,
        all: &[(usize, &super::groups::Group)],
        at: &mut usize,
        depth: usize,
        here: Option<&List>,
        goes: &dyn Fn(&List) -> bool,
    ) -> Vec<Entry> {
        let mut out = Vec::new();
        while let Some((d, group)) = all.get(*at).copied() {
            if d < depth {
                break;
            }
            *at += 1;
            let into = List::Group(group.id);
            let own = if here == Some(&into) {
                Some(
                    Entry::new(group.name.clone(), Act::new(|_, _, _| {}))
                        .icon("folder")
                        .checked(true),
                )
            } else {
                goes(&into).then(|| {
                    self.move_entry(unit, into, group.name.clone())
                        .icon("folder")
                })
            };
            let under = self.move_level(unit, all, at, d + 1, here, goes);
            if under.is_empty() {
                out.extend(own);
                continue;
            }
            let mut subs = Vec::new();
            subs.extend(own.map(|own| vec![own]));
            subs.push(under);
            out.push(
                Entry::new(group.name.clone(), Act::new(|_, _, _| {}))
                    .icon("folder")
                    .subs(subs),
            );
        }
        out
    }

    fn move_entry(&self, unit: &Unit, into: List, name: String) -> Entry {
        let unit = unit.clone();
        Entry::new(
            name,
            Act::new(move |this, _, cx| {
                this.drop_unit(&unit.key(), Target::List(into.clone()), cx)
            }),
        )
    }

    /// A group's head right-clicked (Design round 77, B2): New subgroup…, Rename…, Move to ▸, Ungroup; Pin to every
    /// project; Close its pages, saying how many.
    pub(super) fn group_context(&mut self, id: u64, at: Point<Pixels>, cx: &mut Context<Self>) {
        // Groups go five deep at most: the deepest takes no subgroup.
        let deepest = !self.nav.groups.takes_subgroup(id);
        let sub = Entry::new(
            "New subgroup\u{2026}",
            Act::new(move |this, _, cx| {
                if let Some(new) = this.regroup(cx, |g, _| g.subgroup(id)) {
                    if let Some(group) = this.nav.groups.get_mut(id) {
                        group.shut = false;
                    }
                    this.start_group_rename(new, cx);
                }
            }),
        )
        .icon("folder-plus");
        let rename = Entry::new(
            "Rename\u{2026}",
            Act::new(move |this, _, cx| this.start_group_rename(id, cx)),
        )
        .icon("pencil");
        let ungroup = Entry::new(
            "Ungroup",
            Act::new(move |this, _, cx| {
                this.regroup(cx, |g, tabs| g.ungroup(id, &|item| tabs.of(item)));
            }),
        )
        .icon("ungroup");
        let pin = Entry::new(
            "Pin to every project",
            Act::new(move |this, _, cx| this.pin_group(id, cx)),
        )
        .icon("pin");
        let pages = self.nav.groups.pages(id).len();
        let close = Entry::new(
            match pages {
                1 => "Close its page".to_owned(),
                n => format!("Close its {n} pages"),
            },
            Act::new(move |this, _, cx| this.close_group(id, cx)),
        )
        .icon("x");
        // An empty group stays until it is deleted (#253): Ungroup and Close pages would both say that.
        let empty = self.nav.groups.get(id).is_some_and(|g| g.kids.is_empty());
        let last = if empty {
            let delete = Entry::new(
                "Delete group",
                Act::new(move |this, _, cx| {
                    this.regroup(cx, |g, tabs| g.ungroup(id, &|item| tabs.of(item)));
                }),
            )
            .icon("trash")
            .danger();
            vec![vec![delete]]
        } else {
            vec![vec![pin], vec![close]]
        };
        let first = (!deepest).then_some(sub).into_iter();
        let mut menu = vec![
            first
                .chain([rename, self.move_to_entry(Unit::Group(id), cx)])
                .chain((!empty).then_some(ungroup))
                .collect(),
        ];
        menu.extend(last);
        self.open_menu(at, menu, cx);
    }

    /// A row of the open pages right-clicked, for a snapshot (`ARTOO_SNAPSHOT_MENU`): `request:<number>` a request's
    /// menu, `group:<name>` a group's; at `@x,y` after it (window points), where the row is, else beside the menu
    /// of spaces.
    #[cfg(feature = "snapshot")]
    pub(super) fn snapshot_row_menu(&mut self, row: &str, cx: &mut Context<Self>) {
        use artoo_core::route::Place;
        let (row, at) = row.split_once('@').unwrap_or((row, ""));
        let (x, y) = (at.split_once(','))
            .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))
            .unwrap_or((200., 240.));
        let at = gpui::point(gpui::px(x), gpui::px(y));
        if let Some(number) = row.strip_prefix("request:").and_then(|n| n.parse().ok()) {
            let item = artoo_requests_api::RequestRoute { number }.route();
            self.item_context(&item, at, cx);
        } else if let Some(name) = row.strip_prefix("group:") {
            let groups = self.synced_groups();
            let id = (self.menu_tops(cx).into_iter()).find_map(|(top, _)| {
                (groups.all(&top).into_iter())
                    .find(|(_, g)| g.name == name)
                    .map(|(_, g)| g.id)
            });
            if let Some(id) = id {
                self.group_context(id, at, cx);
            }
        }
    }

    /// A space's row right-clicked: New group…, an empty group at the bottom of its list, its name typed (#253).
    pub(super) fn space_context(
        &mut self,
        space: Space,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let list = list_of(space);
        let new = Entry::new(
            "New group\u{2026}",
            Act::new(move |this, _, cx| {
                let id = this.regroup(cx, |g, _| g.start(&list, &[]));
                this.nav.folded.retain(|s| *s != space);
                this.start_group_rename(id, cx);
            }),
        )
        .icon("plus");
        self.open_menu(at, vec![vec![new]], cx);
    }

    /// Open's ⋯ (Design round 67, A2): its pages under their places or in the order opened; the others closed, or all.
    pub(super) fn opens_context(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let flat = self.layout.opens_flat;
        let order = |label: &'static str, on: bool| {
            Entry::new(
                label,
                Act::new(move |this, _, cx| this.set_opens_flat(on, cx)),
            )
            .checked(flat == on)
        };
        let close = vec![
            Entry::new(
                "Close the others",
                Act::new(|this, _, cx| this.close_pages(true, cx)),
            ),
            Entry::new(
                "Close all",
                Act::new(|this, _, cx| this.close_pages(false, cx)),
            )
            .key("⌥⌘W"),
        ];
        self.open_menu(
            at,
            vec![
                vec![
                    order("Group by space", false),
                    order("In the order opened", true),
                ],
                close,
            ],
            cx,
        );
    }

    /// Open's pages under their places, or in the order they were opened: kept in `layout.txt`.
    pub(super) fn set_opens_flat(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.layout.opens_flat != on {
            self.layout.opens_flat = on;
            self.save_layout();
            cx.notify();
        }
    }

    /// Every page open closes — but the one on screen when `others` — pinned ones apart; the groups emptied end,
    /// said with Undo (Design round 67, A2).
    pub(super) fn close_pages(&mut self, others: bool, cx: &mut Context<Self>) {
        self.sync_groups();
        let before = self.before_groups();
        let items: Vec<_> = (self.nav.open.iter())
            .map(|o| o.item.clone())
            .filter(|item| !self.nav.pinned.contains(item))
            .filter(|item| !(others && self.is_shown(item)))
            .collect();
        for item in items {
            self.close_one(&item, cx);
        }
        self.regrouped(before, cx);
    }

    /// Close pages: every page under group `id` closes, and the group ends, said with Undo.
    pub(super) fn close_group(&mut self, id: u64, cx: &mut Context<Self>) {
        self.sync_groups();
        let before = self.before_groups();
        for item in self.nav.groups.pages(id) {
            self.close_one(&item, cx);
        }
        self.regrouped(before, cx);
    }

    /// ⌃⌥↑ ⌃⌥↓: the row on screen in the menu one place up or down its list — the page shown, or the head of the
    /// folded group it is under. Whether there was one.
    pub(super) fn step_row(&mut self, up: bool, cx: &mut Context<Self>) -> bool {
        let Some(item) = self.nav_page().and_then(|p| self.item_of(p)) else {
            return false;
        };
        if self.nav.opened(&item).is_none() {
            return false;
        }
        self.sync_groups();
        let groups = &self.nav.groups;
        let mut unit = Unit::Page(item);
        let mut cur = unit.clone();
        while let Some((List::Group(id), _)) = groups.find(&cur) {
            if groups.get(id).is_some_and(|g| g.shut) {
                unit = Unit::Group(id);
            }
            cur = Unit::Group(id);
        }
        self.regroup(cx, |g, _| g.step(&unit, up));
        true
    }

    /// A click on a group's head: folded, or open again.
    pub(super) fn fold_group(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(group) = self.nav.groups.get_mut(id) {
            group.shut = !group.shut;
            self.save_nav();
            cx.notify();
        }
    }

    /// The group's head becomes a field its name is typed in.
    pub(super) fn start_group_rename(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(name) = self.nav.groups.get(id).map(|g| g.name.clone()) else {
            return;
        };
        self.renaming = None;
        self.renaming_group = Some(id);
        self.pin_group_rename = false;
        self.label_name = name;
        self.start_field(super::lists::Field::Rename, cx);
    }

    /// The name typed for a group, kept; empty, it is a new group's.
    pub(super) fn save_group_name(&mut self) {
        // One of Pinned's is kept by `save_pinned_group_name`.
        if self.pin_group_rename {
            return;
        }
        let Some(id) = self.renaming_group else {
            return;
        };
        let name = self.label_name.trim().to_owned();
        if let Some(group) = self.nav.groups.get_mut(id) {
            group.name = if name.is_empty() {
                super::groups::NEW.to_owned()
            } else {
                name
            };
            self.save_nav();
        }
    }
}
