//! The menu on the left, the tab's side: the spaces the features offer (#70, #171 phase 6) — Inbox, Code, Branches
//! and Merge requests — with what waits in each and what the project lacks for one. What is on screen sits under its
//! space: the request, else the branch, and the file read in Code. Drawn by the shell (`artoo_shell_api::spaces`); a
//! click comes back here. The menu folds to icons only when the user folds it — the title bar's first button or ⌘B
//! (D2); Settings is the title bar's gear. Until the spaces get pages of their own (#72, #75), Code opens search
//! everywhere on Files, Branches and Merge requests the picker beside the menu.

use super::grouping::Tabs;
use super::groups::{Groups, List, Row, Unit};
use super::nav::{Opened, Page};
use super::requests::Scope;
use super::{Workspace, icons, px, theme};
use artoo_core::route::Route;
use artoo_shell_api::ItemRow;
use artoo_shell_api::spaces::{
    self, DropAt, Drops, Head, Open, PINNED, SETTINGS, SpaceInfo, SpaceRow, SpacesHost, SpacesMenu,
    ordered,
};
pub use artoo_shell_api::spaces::{GROUPS, Places, Space};

/// The spaces the tab coordinates, by their owners' ids: what each lacks and what waits in it are still the tab's;
/// their pages say the rest — their bar, their zones, their rows here (#171 phase 7).
pub(super) const INBOX: Space = Space(artoo_requests_api::INBOX);
pub(super) const CODE: Space = Space(artoo_code_api::SPACE);
pub(super) const BRANCHES: Space = Space(artoo_branches_api::SPACE);
pub(super) const REQUESTS: Space = Space(artoo_requests_api::SPACE);

/// The spaces `nav.txt` keeps a page of, in its columns' order; the space on screen by its place here.
pub(super) const KEPT: [Space; 4] = [INBOX, CODE, BRANCHES, REQUESTS];

/// A space's name as its owner offered it (`Merge requests`); its id when nobody did.
pub(super) fn label(space: Space, cx: &App) -> &'static str {
    spaces::known(cx)
        .into_iter()
        .find(|s| s.space == space)
        .map_or(space.name(), |s| s.label)
}
use gpui::{App, Context, Pixels, Point, SharedString, WeakEntity, Window, div, prelude::*};
use std::rc::Rc;

/// What a project lacks for a space.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Missing {
    /// No GitLab or GitHub remote.
    Remote,
    /// A remote but no token: the space opens the connect panel.
    Token,
    /// A plain folder, not a git repository (#75).
    Git,
}

impl Missing {
    fn line(self) -> &'static str {
        match self {
            Missing::Remote => "Needs a GitLab or GitHub remote",
            Missing::Token => "Not connected",
            Missing::Git => "Not a git repository · git init",
        }
    }
}

/// What is open under a space, as its row in the menu: what its pages say of it (`Pages::row`) and what the tab adds.
pub(super) struct OpenRow {
    /// The request or branch; None for the page the space keeps when it belongs to no item (Code's file).
    item: Option<Route>,
    icon: gpui::AnyElement,
    pub(super) label: String,
    mono: bool,
    tip: String,
    /// It is the page on screen.
    pub(super) on: bool,
    /// Agent comments not sent yet on its files.
    drafts: bool,
    /// A request only looked at (#194).
    preview: bool,
    /// Notifications of it not read yet.
    news: bool,
    /// The agent that gathered it (#148): its mark, and how many of its pending comments wait.
    agent: Option<(char, gpui::Rgba, usize)>,
    /// What an agent put there for the reviewer, not opened since (#160), or a part's call (`RowMark::call`).
    call: Option<String>,
    /// The part's call's line under it in its tooltip.
    call_line: Option<String>,
    /// A glyph a part put at the row's end (`RowMark::end`).
    end: Option<(&'static str, gpui::Rgba, String, String)>,
    /// How many things the page holds (`RowMark::count`).
    count: Option<usize>,
    /// A group's head rather than a page (#246).
    head: Option<(u64, Head)>,
    /// How deep in groups it stands (Design round 48).
    depth: usize,
    /// A pinned page's project mark, with the project's name (Design round 49).
    mark: Option<(gpui::AnyElement, String)>,
}

impl OpenRow {
    /// What it is to a click.
    fn kind(&self) -> Kind {
        match (&self.head, &self.item) {
            (Some((id, _)), _) => Kind::Group(*id),
            (None, item) => Kind::Page(item.clone()),
        }
    }
}

impl Workspace {
    /// The space on screen; none while Settings shows or no repository is open.
    pub(super) fn space(&self) -> Option<Space> {
        (!self.settings_open && self.root.is_some()).then_some(self.nav.space)
    }

    /// What the project lacks for `space`. The Inbox lacks nothing: its news comes from GitLab or GitHub, plugins
    /// and agents, and what one source lacks the others do not.
    fn missing(&self, space: Space, cx: &App) -> Option<Missing> {
        match space {
            BRANCHES | REQUESTS if self.plain => Some(Missing::Git),
            REQUESTS if self.requests_available(cx) => None,
            REQUESTS if self.requests_api().is_some_and(|r| r.connectable(cx)) => {
                Some(Missing::Token)
            }
            REQUESTS => Some(Missing::Remote),
            _ => None,
        }
    }

    /// What waits in a space: the Inbox's unread, the requests that ask for your review.
    fn waiting(&self, space: Space, cx: &App) -> usize {
        match space {
            INBOX => self.inbox_unread(cx),
            REQUESTS => self
                .requests_api()
                .map_or(0, |r| r.count_in(Scope::ReviewMe, cx)),
            _ => 0,
        }
    }

    /// The rows open under `space`: the page it keeps when that belongs to no item (Code's file), then its pages and
    /// groups as the tree has them (`groups`, synced), a folded group's own left out; each page as its tab's pages say
    /// it (`Pages::row`). The Groups tab's are its groups, of pages of any tab.
    fn open_rows(&self, space: Space, groups: &Groups, cx: &App) -> Vec<OpenRow> {
        let mut rows = Vec::new();
        if space != GROUPS
            && let Some(page) = self.own_page(space)
            && let Some(row) = self
                .space_pages(space)
                .and_then(|p| (p.row)(page, page, cx))
        {
            rows.push(OpenRow {
                item: None,
                icon: row.icon,
                label: row.label,
                mono: row.mono,
                tip: row.tip,
                on: self.space() == Some(space),
                drafts: false,
                preview: false,
                news: row.news,
                agent: None,
                call: None,
                call_line: None,
                end: None,
                count: None,
                head: None,
                depth: 0,
                mark: None,
            });
        }
        // The groups the page on screen is under: a folded one's head is marked for it.
        let mut above = Vec::new();
        if let Some(item) = self.nav_page().and_then(|p| self.item_of(p)) {
            let mut at = Unit::Page(item);
            while let Some((List::Group(id), _)) = groups.find(&at) {
                above.push(id);
                at = Unit::Group(id);
            }
        }
        for (depth, row) in groups.rows(&super::grouping::list_of(space)) {
            match row {
                Row::Page(item) => {
                    if let Some(open) = self.nav.opened(item) {
                        let mut row = self.item_row(open, cx);
                        row.depth = depth;
                        rows.push(row);
                    }
                }
                Row::Head(group) => rows.push(OpenRow {
                    item: None,
                    icon: div().into_any_element(),
                    label: group.name.clone(),
                    mono: false,
                    tip: format!("{}  double-click renames", group.name),
                    on: group.shut && above.contains(&group.id),
                    drafts: false,
                    preview: false,
                    news: false,
                    agent: None,
                    call: None,
                    call_line: None,
                    end: None,
                    count: None,
                    head: Some((
                        group.id,
                        Head {
                            count: groups.pages(group.id).len(),
                            shut: group.shut,
                        },
                    )),
                    depth,
                    mark: None,
                }),
            }
        }
        rows
    }

    /// Pinned's rows (Design round 49): each page as its project's tab says it — this one, or another of the window
    /// —, else as its row said when last drawn (its project closed); each with its project's mark, its × in the
    /// mark's slot. On only while it is the page on screen here.
    fn pinned_rows(
        &self,
        pinned: &super::pinned::Pinned,
        me: gpui::EntityId,
        cx: &App,
    ) -> (Vec<OpenRow>, Vec<(std::path::PathBuf, Route, String)>) {
        let (mut rows, mut relabel) = (Vec::new(), Vec::new());
        // The tab this menu is drawn inside lent its own rows: it may not be read while it draws.
        let (lender, mut lent) = self.lent.take().unzip();
        for (depth, row) in pinned.rows() {
            match row {
                Row::Page(key) => {
                    let Some(pin) = pinned.pin(key) else {
                        continue;
                    };
                    let here = self.root.as_deref() == Some(pin.project.as_path());
                    let lent_row = (lent.as_mut()).and_then(|rows| {
                        Some(rows.remove(rows.iter().position(|(k, _)| k == key)?).1)
                    });
                    let drawn = if here {
                        self.nav.opened(&pin.item).map(|o| self.item_row(o, cx))
                    } else if lent_row.is_some() {
                        lent_row
                    } else {
                        let skip: Vec<gpui::EntityId> = std::iter::once(me).chain(lender).collect();
                        (self.tab_of_project(&pin.project, &skip, cx)).and_then(|tab| {
                            let tab = tab.read(cx);
                            tab.nav.opened(&pin.item).map(|o| tab.item_row(o, cx))
                        })
                    };
                    // What it says now, kept for when its project is closed.
                    if let Some(row) = &drawn
                        && row.label != pin.label
                    {
                        relabel.push((pin.project.clone(), pin.item.clone(), row.label.clone()));
                    }
                    let mut row = drawn.unwrap_or_else(|| OpenRow {
                        item: None,
                        icon: icons::icon("layers")
                            .size(px(14.))
                            .text_color(theme::faint())
                            .into_any_element(),
                        label: pin.label.clone(),
                        mono: false,
                        tip: pin.label.clone(),
                        on: false,
                        drafts: false,
                        preview: false,
                        news: false,
                        agent: None,
                        call: None,
                        call_line: None,
                        end: None,
                        count: None,
                        head: None,
                        depth: 0,
                        mark: None,
                    });
                    let project = crate::labels::project_name(&pin.project);
                    // While another project's page shows here, it alone is on.
                    row.on = match &self.visiting {
                        Some(visiting) => visiting == key,
                        None => here && row.on,
                    };
                    row.item = Some(key.clone());
                    row.depth = depth;
                    row.tip = format!("{} · {project}  ⌘W closes", row.tip);
                    let mark = artoo_shell_api::marks::of(&pin.project).draw(14.);
                    row.mark = Some((mark.into_any_element(), project));
                    rows.push(row);
                }
                Row::Head(group) => rows.push(OpenRow {
                    item: None,
                    icon: div().into_any_element(),
                    label: group.name.clone(),
                    mono: false,
                    tip: format!("{}  double-click renames", group.name),
                    on: false,
                    drafts: false,
                    preview: false,
                    news: false,
                    agent: None,
                    call: None,
                    call_line: None,
                    end: None,
                    count: None,
                    head: Some((
                        group.id,
                        Head {
                            count: pinned.tree.pages(group.id).len(),
                            shut: group.shut,
                        },
                    )),
                    depth,
                    mark: None,
                }),
            }
        }
        (rows, relabel)
    }

    /// Open page `open`'s row, as its tab's pages say it (`Pages::row`), one they say nothing of by its kind, with
    /// what the tab adds: its dots, the name the reviewer gave it, the agent that gathered it.
    pub(super) fn item_row(&self, open: &Opened, cx: &App) -> OpenRow {
        let space = self.item_space(&open.item);
        let on = space.is_some() && self.space() == space && self.is_shown(&open.item);
        let pages = space.and_then(|s| self.space_pages(s));
        let loaded = space
            .and_then(|s| self.page_of(s))
            .and_then(|p| self.item_of(p));
        // The one loaded says its files as they are now.
        let now: Vec<String>;
        let paths = match &self.shown_diff(cx) {
            Some(diff) if loaded.as_ref() == Some(&open.item) => {
                now = diff.files.iter().map(|f| f.path().to_owned()).collect();
                &now
            }
            _ => &open.paths,
        };
        // Unsent drafts on its files written in its section (#252), or a note a plugin says its item holds (an
        // issue's).
        use super::nav::Page;
        let section = match Page::from_route(&open.item) {
            Some(
                Page::Request(iid)
                | Page::RequestCommit(iid, _)
                | Page::RequestCommits(iid, ..)
                | Page::RequestVersions(iid, ..),
            ) => crate::comment::in_request(iid),
            Some(Page::File(_) | Page::Folder(_)) => crate::comment::IN_CODE.to_owned(),
            _ => crate::comment::IN_BRANCHES.to_owned(),
        };
        let drafts = self.comments(cx).iter().any(|c| {
            c.state == crate::comment::State::Draft
                && paths.contains(&c.path)
                && c.drawn_in(&section)
        }) || artoo_shell_api::spaces::has_note(cx, &open.item);
        // The folded menu's square of the page on screen: its glyph white (The Design's `.ri.on`); open, the row
        // keeps its colour.
        let rail = self.menu_folded() && !(self.layout.peek_menu && self.peek.open);
        let row = icons::lit(on && rail, || {
            pages.and_then(|p| (p.row)(&open.item, &open.page, cx))
        })
        .unwrap_or_else(|| ItemRow {
            icon: icons::icon("layers")
                .size(px(artoo_shell_api::PAGE_GLYPH))
                .text_color(theme::faint())
                .into_any_element(),
            label: open.page.kind.clone(),
            mono: true,
            tip: open.page.kind.clone(),
            news: false,
        });
        // What its part says of it beyond the row: a program asks for you, a command ended (#260).
        let mark = (self.parts.iter().filter_map(|p| p.row_mark.as_ref()))
            .find_map(|of| of(&open.item, cx))
            .unwrap_or_default();
        // A name the reviewer gave it replaces its title, its number kept.
        let named = self.page_name(&open.item).map(str::to_owned);
        let (row_label, row_tip) = match &named {
            Some(name) => (
                super::nav::named_label(&row.label, name),
                format!("{}\nNamed by you \u{b7} Rename\u{2026}", row.tip),
            ),
            None => (row.label.clone(), row.tip.clone()),
        };
        // A request an agent gathered: its line under the title, its mark and its comments waiting (#148).
        let gathered = match Page::from_route(&open.item) {
            Some(Page::Request(iid)) => self.gathered(iid, cx).map(|g| (iid, g)),
            _ => None,
        };
        let tip = match gathered.and_then(|(_, g)| g.note.as_deref().map(|n| (g, n))) {
            Some((g, note)) if !note.is_empty() => format!("{row_tip}\n{}: {note}", g.agent),
            Some((g, _)) => format!("{row_tip}\nGathered by {}", g.agent),
            None => row_tip,
        };
        let agent = gathered.map(|(iid, g)| {
            let (letter, hue) = self.agents.agent_mark(&g.agent, cx);
            (letter, hue, self.agent_waiting(iid, &g.agent, cx))
        });
        OpenRow {
            item: Some(open.item.clone()),
            icon: row.icon,
            label: row_label,
            mono: row.mono && named.is_none(),
            tip,
            on,
            drafts,
            preview: open.preview,
            news: row.news,
            agent,
            call: (self.agent_calls.get(&open.item).cloned())
                .or_else(|| mark.call.as_ref().map(|(title, _)| title.clone()))
                .filter(|_| !on),
            call_line: (mark.call.map(|(_, line)| line)).filter(|_| !on),
            end: mark.end,
            count: mark.count,
            head: None,
            depth: 0,
            mark: None,
        }
    }

    /// The spaces the menu offers, the Groups tab after them while it holds a group (Design round 48).
    pub(super) fn offered_spaces(&self, cx: &App) -> Vec<SpaceInfo> {
        let mut offered = spaces::all(cx);
        if !self.nav.groups.shared.is_empty() {
            offered.push(SpaceInfo {
                space: GROUPS,
                label: "Groups",
                icon: "layers",
                order: u16::MAX,
                go: "",
            });
        }
        offered
    }

    /// The title of open item `item`'s row, without its number: what Rename… starts from.
    pub(super) fn row_title(&self, item: &Route, cx: &App) -> Option<String> {
        // A pinned page's, as Pinned last drew it.
        if let Some(pin) = super::pinned::of(cx).pin(item) {
            return Some(super::nav::split_number(&pin.label).1.to_owned());
        }
        let row = self.item_row(self.nav.opened(item)?, cx);
        Some(super::nav::split_number(&row.label).1.to_owned())
    }

    /// The row of `item` while it is renamed: its number, then the field its name is typed in.
    fn rename_row(&self, item: &Route, cx: &Context<Self>) -> Option<gpui::AnyElement> {
        if self.renaming.as_ref() != Some(item) || self.field != Some(super::lists::Field::Rename) {
            return None;
        }
        let label = self.item_row(self.nav.opened(item)?, cx).label;
        let number = super::nav::split_number(&label).0.to_owned();
        let field = self.name_field(cx);
        Some(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                // A space's width between them, as the row's words have it.
                .gap(px(4.))
                .children((!number.is_empty()).then(|| div().flex_none().child(number)))
                .child(field)
                .into_any_element(),
        )
    }

    /// The field a page's or a group's name is typed in, in its row.
    fn name_field(&self, cx: &Context<Self>) -> gpui::AnyElement {
        div()
            .id("rename-field")
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            // No box of its own: the row it stands in is ringed (the design's rename in place).
            .h(px(24.))
            .text_color(theme::text())
            .cursor_text()
            .child(self.field_look(
                &self.label_name,
                true,
                "Name",
                super::input::Look {
                    strong: true,
                    ..Default::default()
                },
                cx.entity().downgrade(),
            ))
            .on_mouse_down_out(cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                if this.renaming.is_some() || this.renaming_group.is_some() {
                    this.save_rename(cx);
                }
            }))
            .into_any_element()
    }

    /// An open item's words for ⌘E (#194): its row's label, the review's part as a glyph with its sentence
    /// (`3/8`, Reviewed by you: 3 of 8 files), and its dots, drafts and news, as its row in the menu wears them.
    pub(super) fn open_words(&self, open: &super::nav::Opened, cx: &App) -> OpenWords {
        use artoo_shell_api::palette::Dot;
        let space = self.item_space(&open.item);
        let pages = space.and_then(|s| self.space_pages(s));
        let row = pages.and_then(|p| (p.row)(&open.item, &open.page, cx));
        let news = row.as_ref().is_some_and(|r| r.news);
        let label = row.map_or_else(|| open.page.kind.clone(), |row| row.label);
        let drafts = (self.comments(cx).iter())
            .any(|c| c.state == crate::comment::State::Draft && open.paths.contains(&c.path));
        let review = match Page::from_route(&open.item) {
            Some(Page::Request(iid)) => {
                let head = (self.requests_api())
                    .and_then(|r| r.find(iid, cx))
                    .and_then(|m| git2::Oid::from_str(&m.head).ok());
                match head {
                    Some(h) if self.rv().head_reviewed(h, cx) => {
                        Some(("all".to_owned(), "Viewed by you: every file".to_owned()))
                    }
                    Some(h) => self.rv().head_part(h, cx).map(|(done, total)| {
                        (
                            format!("{done}/{total}"),
                            format!("Viewed by you: {done} of {total} files"),
                        )
                    }),
                    None => None,
                }
            }
            _ => None,
        };
        let dots = [(drafts, Dot::Drafts), (news, Dot::News)]
            .into_iter()
            .filter_map(|(on, dot)| on.then_some(dot))
            .collect();
        OpenWords {
            label,
            detail: if open.preview {
                "looked at".to_owned()
            } else {
                String::new()
            },
            review,
            dots,
        }
    }

    /// `from` dragged onto `to` in the menu: it takes `to`'s place, kept in `layout.txt`.
    fn move_space(&mut self, from: Space, to: Space, cx: &mut Context<Self>) {
        let mut order: Vec<Space> = ordered(&self.layout.spaces, &self.offered_spaces(cx))
            .into_iter()
            .map(|s| s.space)
            .collect();
        let (Some(a), Some(b)) = (
            order.iter().position(|s| *s == from),
            order.iter().position(|s| *s == to),
        ) else {
            return;
        };
        let moved = order.remove(a);
        order.insert(b, moved);
        self.layout.spaces = order.iter().map(|s| s.name()).collect::<Vec<_>>().join(",");
        self.save_layout();
        cx.notify();
    }

    /// A space's row or ⌃⌘1…4: the page it was left on, its root when it is already on screen.
    /// One the project lacks a token for opens the connect panel; one it lacks a remote or git
    /// for opens too, and says so in its middle (#210).
    pub(super) fn go_space(&mut self, space: Space, cx: &mut Context<Self>) {
        // The Groups tab has no page: a click shows its tree (Design round 48).
        if space == GROUPS {
            if self.nav.folded.contains(&GROUPS) {
                self.toggle_open_items(GROUPS, cx);
            }
            return;
        }
        let offered = spaces::known(cx).iter().any(|s| s.space == space);
        // With no repository open, a row of the menu's foot opens beside the welcome's menu (Plugins).
        if self.root.is_none() && spaces::feet(cx).iter().any(|f| f.info.space == space) {
            self.welcome_foot = Some(space);
            self.show(space, None, cx);
            return;
        }
        match self.missing(space, cx) {
            _ if self.root.is_none() || !offered => {}
            Some(Missing::Token) => self.show(REQUESTS, None, cx),
            Some(Missing::Remote | Missing::Git) | None => self.enter_space(space, cx),
        }
    }

    /// What a space says in its middle when the project lacks what it needs (#210): a plain folder's Branches and
    /// Merge requests `Not a git repository`, a repository without a remote's Merge requests `No remote`, each with
    /// what is missing under it, once. No button: the agent does the setup.
    pub(super) fn missing_page(&self, space: Space, cx: &App) -> Option<gpui::Div> {
        let name = (self.root.as_ref())
            .and_then(|r| r.file_name())
            .map_or_else(
                || "This folder".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
        let (icon, title, text) = match (space, self.missing(space, cx)?) {
            (_, Missing::Token) => return None,
            (_, Missing::Git) => (
                "branch",
                "Not a git repository",
                format!("{name} has no .git folder"),
            ),
            (_, Missing::Remote) => (
                "pull-request",
                "No remote",
                format!("Merge requests need a GitLab or GitHub remote; {name} has none"),
            ),
        };
        Some(
            artoo_ui_kit::island()
                .flex_1()
                .child(artoo_ui_kit::controls::empty_state(
                    icon,
                    title.to_owned(),
                    text,
                    None,
                )),
        )
    }

    /// The menu; None without a repository and in zen.
    pub(super) fn render_spaces(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // Zen just began: it slides away (#56, 16).
        if self.root.is_none() || (self.zen.is_some() && !self.motion.recent("zen")) {
            return None;
        }
        let (mut rows, mut items) = (Vec::new(), Vec::new());
        let keymap = cx.try_global::<super::keymap::Keymap>();
        let actions = artoo_shell_api::actions(cx);
        // The tree as the pages are open now, and the row being dragged: where it may go is said on each place.
        let (groups, tabs): (Groups, Tabs) = (self.synced_groups(), self.open_tabs());
        let dragged = spaces::dragging(cx).and_then(|key| Unit::read(&key));
        let dragged = dragged.as_ref();
        // What Pinned's rows say now, kept once the menu is drawn.
        let mut relabel = Vec::new();
        let (next, previous) = self.open_steps();
        // A row as the menu draws it, with what a drop on it does.
        let to_open = |open: OpenRow, drops: Drops, pinned: bool, cx: &Context<Self>| Open {
            // A group dragged: faint with all it holds, as The Design's 33 draws it.
            dragging: match (dragged, &open.head, &open.item) {
                (Some(Unit::Group(id)), Some((head, _)), _) => {
                    groups.within(&List::Group(*head), *id)
                }
                (Some(Unit::Group(id)), None, Some(item)) if open.depth > 0 => groups
                    .of(item)
                    .is_some_and(|g| groups.within(&List::Group(g.id), *id)),
                (Some(Unit::Page(page)), None, Some(item)) => page == item,
                _ => false,
            },
            // Where it stands in the order opened (Design round 67, A2): a place's own page (Code's file) last, as The
            // Design's Open has it.
            order: (open.item.as_ref())
                .and_then(|item| self.nav.open.iter().position(|o| &o.item == item))
                .map_or(usize::MAX, |at| at + 1),
            // ⌘ held: the key that steps to it from the page on screen (#193), on its row in its space alone.
            held: (open.item.as_ref())
                .filter(|_| !pinned && open.head.is_none())
                .and_then(|item| {
                    if next.as_ref() == Some(item) {
                        Some("⌥⌘→")
                    } else if previous.as_ref() == Some(item) {
                        Some("⌥⌘←")
                    } else {
                        None
                    }
                }),
            // Just pinned here, or just moved into a group: lit a moment (The Design's 18 and 24, `.just`).
            lit: open.head.is_none()
                && (open.item.as_ref()).is_some_and(|key| {
                    (pinned && self.pin_lit(key)) || self.moved_lit.as_ref() == Some(key)
                }),
            // Each by the icon its owner draws: Code's file by its own (#95).
            icon: open.icon,
            picked: open
                .item
                .as_ref()
                .is_some_and(|i| self.nav.picked.contains(i)),
            agent: open.agent.map(|(letter, hue, waiting)| {
                let badge = artoo_agents_api::view::chat_badge(letter, hue, false, cx)
                    .size(px(14.))
                    .text_size(px(8.));
                (badge.into_any_element(), waiting)
            }),
            editing: match open.head {
                Some((id, _)) => (self.renaming_group == Some(id)
                    && self.pin_group_rename == pinned
                    && self.field == Some(super::lists::Field::Rename))
                .then(|| self.name_field(cx)),
                None => open.item.as_ref().and_then(|i| self.rename_row(i, &*cx)),
            },
            key: match (&open.head, &open.item) {
                (Some((id, _)), _) if pinned => super::pinned::unit_key(&Unit::Group(*id)).into(),
                (Some((id, _)), _) => Unit::Group(*id).key().into(),
                (None, Some(item)) => Unit::Page(item.clone()).key().into(),
                (None, None) => Default::default(),
            },
            drops,
            head: open.head.map(|(_, head)| head),
            depth: open.depth,
            label: open.label,
            mono: open.mono,
            tip: open.tip,
            on: open.on,
            drafts: open.drafts,
            preview: open.preview,
            news: open.news,
            call: open.call,
            call_line: open.call_line,
            end: open.end,
            count: open.count,
            mark: open.mark,
        };
        // Pinned, the app's, first while it holds a page (Design round 49). While nothing is pinned, a page or a
        // group dragged finds a line at the menu's top to pin it by: no row comes, nothing moves (M2).
        let dragging_row = dragged.is_some_and(|d| match d {
            Unit::Page(item) => self.nav.opened(item).is_some(),
            Unit::Group(_) => true,
        });
        let pinned_now = cx.try_global::<super::pinned::Pinned>().cloned();
        let top = match &pinned_now {
            Some(pinned) if pinned.is_empty() && dragging_row => self.pinned_list_drops(cx),
            _ => Drops::default(),
        };
        if let Some(pinned) = pinned_now.filter(|p| !p.is_empty()) {
            let (opens, words) = self.pinned_rows(&pinned, cx.entity_id(), cx);
            relabel = words;
            items.push((PINNED, opens.iter().map(OpenRow::kind).collect()));
            rows.push(SpaceRow {
                space: PINNED,
                label: "Pinned",
                icon: "pin",
                key: String::new(),
                missing: None,
                inert: false,
                waiting: 0,
                shut: pinned.shut,
                pages: 0,
                opens: (opens.into_iter())
                    .map(|open| {
                        let drops = match (&open.head, &open.item) {
                            (Some((id, _)), _) => self.pinned_row_drops(&Unit::Group(*id), cx),
                            (None, Some(key)) => {
                                self.pinned_row_drops(&Unit::Page(key.clone()), cx)
                            }
                            (None, None) => Drops::default(),
                        };
                        to_open(open, drops, true, cx)
                    })
                    .collect(),
                opens_moving: self.motion.recent(&format!("opens-{}", PINNED.id())),
                drops: self.pinned_list_drops(cx),
            });
        }
        let shared = groups.shared_pages();
        for info in ordered(&self.layout.spaces, &self.offered_spaces(cx)) {
            let space = info.space;
            // The key that goes there in force: one changed in Settings → Keyboard shows the new one.
            let key = actions
                .iter()
                .find(|a| a.id == info.go)
                .zip(keymap)
                .map(|(a, keymap)| keymap.key_now(a.act.as_ref()))
                .unwrap_or_default();
            let missing = self.missing(space, cx);
            let opens = self.open_rows(space, &groups, cx);
            let own_picked = (self.own_page(space)).is_some_and(|p| self.nav.picked.contains(p));
            items.push((space, opens.iter().map(OpenRow::kind).collect()));
            let opens = opens
                .into_iter()
                .map(|open| {
                    let drops = match (&open.head, &open.item) {
                        (Some((id, _)), _) => {
                            self.row_drops(&groups, &tabs, dragged, &Unit::Group(*id))
                        }
                        (None, Some(item)) => {
                            self.row_drops(&groups, &tabs, dragged, &Unit::Page(item.clone()))
                        }
                        (None, None) => Drops::default(),
                    };
                    // Another project's pinned page shows here: none of this tab's rows is on.
                    let mut open = open;
                    open.on &= self.visiting.is_none();
                    let own = open.item.is_none() && open.head.is_none();
                    let mut drawn = to_open(open, drops, false, cx);
                    drawn.picked |= own && own_picked;
                    drawn
                })
                .collect();
            rows.push(SpaceRow {
                space,
                label: info.label,
                icon: info.icon,
                key,
                // Only a token to connect is said under a space: what the project lacks, its page says (#210).
                missing: missing.filter(|m| *m == Missing::Token).map(Missing::line),
                inert: false,
                waiting: self.waiting(space, cx),
                shut: self.nav.folded.contains(&space),
                // A pinned page is Pinned's, one in a group of the Groups tab is that tab's: not its place's.
                // Its own page counts too (Code's file): The Design's `Code 1` over it.
                pages: match space == GROUPS {
                    true => 0,
                    false => {
                        (self.open_items(space).iter())
                            .filter(|o| {
                                !self.nav.pinned.contains(&o.item) && !shared.contains(&o.item)
                            })
                            .count()
                            + usize::from(self.own_page(space).is_some())
                    }
                },
                opens,
                opens_moving: self.motion.recent(&format!("opens-{}", space.id())),
                drops: self.list_drops(&groups, &tabs, dragged, space),
            });
        }
        // The foot's rows (#176): the app's, the same from every project; what is open under them is their page.
        // Settings ends them (Design round 67), its row the window's Settings.
        let key_of = |go: &str| {
            actions
                .iter()
                .find(|a| a.id == go)
                .zip(keymap)
                .map(|(a, keymap)| keymap.key_now(a.act.as_ref()))
                .unwrap_or_default()
        };
        let foot_row = |space, label, icon, key, waiting| SpaceRow {
            space,
            label,
            icon,
            key,
            missing: None,
            inert: false,
            waiting,
            shut: true,
            pages: 0,
            opens: Vec::new(),
            opens_moving: false,
            drops: Drops::default(),
        };
        let foot = spaces::feet(cx)
            .into_iter()
            .map(|foot| {
                foot_row(
                    foot.info.space,
                    foot.info.label,
                    foot.info.icon,
                    key_of(foot.info.go),
                    // Design's foot rows carry no count: Plugins' updates are its page's to say.
                    0,
                )
            })
            .chain([foot_row(
                SETTINGS,
                "Settings",
                "settings",
                key_of("shell.settings"),
                0,
            )])
            .collect();
        if !relabel.is_empty() {
            cx.defer(move |cx| {
                super::pinned::change(cx, |pinned| {
                    for (project, item, label) in &relabel {
                        pinned.set_label(project, item, label);
                    }
                })
            });
        }
        let host = Rc::new(Glue {
            tab: cx.weak_entity(),
            items,
        });
        // Folded, a hover may open it whole over the page (Design round 67, B2); its column keeps the glyphs' width.
        let peeks = self.menu_folded() && self.layout.peek_menu;
        let peeking = peeks && self.peek.open;
        // The words fade in and the places' heads grow while ⌘B moves the menu or a peek opens; a peek closing takes
        // them at once, the project's name with them (the owner, 2026-12-22: it showed, clipped, as the peek went).
        let folding = self.motion.recent("places-fold");
        let moving = folding || (peeking && self.motion.recent("peek"));
        // Peeking, the menu fills the peek's ground inside its ring, its ends as far in as open (the owner,
        // 2026-12-22: the peek's end was wider than The Design's).
        let open = (PEEK_IN + self.layout.menu + 1.).max(PEEK_WIDE);
        let menu = spaces::menu(
            SpacesMenu {
                folded: self.menu_folded() && !peeking,
                peek: peeks,
                flat: self.layout.opens_flat,
                width: match peeks {
                    true => open - PEEK_IN - 1.,
                    false => self.layout.menu,
                },
                edge: (!self.menu_folded())
                    .then(|| self.handle(super::Split::Menu, cx).into_any_element()),
                moving,
                narrowing: folding,
                here: self.space().filter(|_| self.visiting.is_none()),
                rows,
                foot,
                end: match dragged {
                    Some(Unit::Group(_)) => self.list_drops(&groups, &tabs, dragged, GROUPS),
                    _ => Drops::default(),
                },
                top,
                panel_icons: self.render_panel_icons(!self.menu_folded() || peeking, cx),
                zen: self.zen.is_some(),
                zen_moving: self.motion.recent("zen"),
                places: &self.places,
                folds: &self.folds,
                heights: &self.heights,
                menu_at: self.ctx_menu.read(cx).opened_at(),
            },
            host,
            cx,
        );
        // Over the page while open, and while it folds back; ⌘B folds it in its column, not over the page. The column
        // is the same element either way, so the menu's own motion goes on across a fold (the owner, 2026-12-22).
        let over = peeks && (peeking || self.motion.recent("peek"));
        // The Design's peek is the whole menu, its project's head open at its top, over the folded mark too. It grows
        // out of the folded column and folds back into it: each glyph and the head's mark stay where they stand, the
        // words fade, its ground widens with its shadow (the owner, 2026-12-22: simple, and nothing jumps).
        let head = (over && self.zen.is_none()).then(|| self.project_head(!peeking, moving, cx));
        // Where the peek is, for a menu opened from it to know, once it closes, whether the pointer is still over it.
        let bounds = self.peek.bounds.clone();
        let raised = head.is_some();
        let shut = PEEK_IN + super::narrow::MENU_ICONS;
        Some(
            div()
                .id("menu-peek")
                .relative()
                .flex_none()
                .flex()
                .when(over, |s| s.w(px(super::narrow::MENU_ICONS)))
                .when(peeks, |s| {
                    s.on_hover(cx.listener(|this, over: &bool, window, cx| {
                        this.rail_hover(*over, window, cx)
                    }))
                })
                .child(match over {
                    true => gpui::deferred(super::motion::toward(
                        div()
                            .id("menu-peek-panel")
                            .absolute()
                            // Over the page, a press on it is its own, never the page's under it.
                            .occlude()
                            // Its ring a pixel out of the folded column's rows, which stand where they stood; its
                            // top over the head, the head's row where the folded one is.
                            // The ring is a pixel at every interface size: the rest is measured without it, or the
                            // glyphs step as the peek opens.
                            .top(match raised {
                                true => px(1. - PEEK_HEAD) - gpui::px(1.),
                                false => gpui::px(-1.),
                            })
                            .bottom_0()
                            .left(px(-PEEK_IN))
                            .pl(px(PEEK_IN) - gpui::px(1.))
                            .flex()
                            .flex_col()
                            .bg(theme::panel())
                            .rounded(px(10.))
                            .border_1()
                            .border_color(theme::float_ring())
                            .overflow_hidden()
                            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                                this.peek_hover(false, *over, cx)
                            }))
                            .children(head)
                            .child(div().flex_1().min_h_0().flex().child(menu))
                            .child(
                                gpui::canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                                    .absolute()
                                    .size_full(),
                            ),
                        "menu-peek-panel",
                        peeking,
                        true,
                        super::motion::BASE,
                        move |panel, v| {
                            // Its ground turns with its width from the window's own, where the folded column stands, to
                            // the peek's, solid all the way so the page never shows through; its ring fades. No switch
                            // of colour at the end (the owner, 2026-12-22).
                            let (from, to) = (theme::base(), theme::panel());
                            let ground = gpui::Rgba {
                                r: super::motion::mix(from.r, to.r, v),
                                g: super::motion::mix(from.g, to.g, v),
                                b: super::motion::mix(from.b, to.b, v),
                                a: 1.,
                            };
                            let ring = theme::float_ring();
                            panel
                                .w(px(super::motion::mix(shut, open, v)))
                                .bg(ground)
                                .border_color(gpui::Rgba {
                                    a: ring.a * v,
                                    ..ring
                                })
                                .shadow(vec![gpui::BoxShadow {
                                    color: gpui::Hsla {
                                        a: gpui::Hsla::from(theme::scrim()).a * v,
                                        ..theme::scrim().into()
                                    },
                                    offset: gpui::point(px(16.), px(0.)),
                                    blur_radius: px(44.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                        },
                    ))
                    .with_priority(1)
                    .into_any_element(),
                    false => menu,
                })
                .into_any_element(),
        )
    }
}

/// How far left of the folded column the peek's ground starts (its ring included): its rows 8 in from its edge.
const PEEK_IN: f32 = 6.;
/// How far over the menu's column the peek's top goes: to the project's head, the head's row where the folded one is
/// (its room 52, the ring 1).
const PEEK_HEAD: f32 = 53.;
/// The peek's width open, at least (The Design's `.peek`, 236 and its ring).
const PEEK_WIDE: f32 = 238.;

/// What a row under a space is.
#[derive(Clone)]
enum Kind {
    /// Its request or branch; none for Code's file.
    Page(Option<Route>),
    /// A group's head (#246).
    Group(u64),
}

/// What a click on the menu does, answered by the tab.
struct Glue {
    tab: WeakEntity<Workspace>,
    /// What each row under a space is.
    items: Vec<(Space, Vec<Kind>)>,
}

impl Glue {
    /// Row `n` under `space`, when it is there.
    fn item(&self, space: Space, n: usize) -> Option<Kind> {
        let (_, items) = self.items.iter().find(|(s, _)| *s == space)?;
        items.get(n).cloned()
    }
}

impl SpacesHost for Glue {
    fn go(&self, space: Space, _: &mut Window, cx: &mut App) {
        self.tab
            .update(cx, |this, cx| {
                // Pinned has no page: its row folds it (Design round 49).
                if space == PINNED {
                    return this.toggle_pinned(cx);
                }
                // Settings' row opens Settings over the window.
                if space == SETTINGS {
                    return this.open_settings(cx);
                }
                this.end_visit(cx);
                this.go_space(space, cx)
            })
            .ok();
    }

    fn toggle(&self, space: Space, _: &mut Window, cx: &mut App) {
        self.tab
            .update(cx, |this, cx| match space {
                PINNED => this.toggle_pinned(cx),
                _ => this.toggle_open_items(space, cx),
            })
            .ok();
    }

    fn moved(&self, from: Space, to: Space, _: &mut Window, cx: &mut App) {
        // Pinned stays the menu's first row.
        if from == PINNED || to == PINNED {
            return;
        }
        self.tab
            .update(cx, |this, cx| this.move_space(from, to, cx))
            .ok();
    }

    fn open(
        &self,
        space: Space,
        n: usize,
        how: artoo_ui_kit::picks::Click,
        _: &mut Window,
        cx: &mut App,
    ) {
        let Some(item) = self.item(space, n) else {
            return;
        };
        if space == PINNED {
            self.tab
                .update(cx, |this, cx| match item {
                    Kind::Page(Some(key)) => this.open_pinned(&key, cx),
                    Kind::Group(id) => this.fold_pinned_group(id, cx),
                    Kind::Page(None) => {}
                })
                .ok();
            return;
        }
        self.tab.update(cx, |this, cx| this.end_visit(cx)).ok();
        self.tab
            .update(cx, |this, cx| match item {
                Kind::Page(Some(item)) if !how.plain() => this.pick_open(item, how, cx),
                Kind::Page(Some(item)) => {
                    this.nav.picked.clear();
                    this.show_open(&item, cx)
                }
                Kind::Page(None) => match this.own_page(space).cloned() {
                    Some(page) if !how.plain() => this.pick_open(page, how, cx),
                    _ => {
                        this.nav.picked.clear();
                        this.go_space(space, cx)
                    }
                },
                Kind::Group(id) => this.fold_group(id, cx),
            })
            .ok();
    }

    fn close(&self, space: Space, n: usize, _: &mut Window, cx: &mut App) {
        let Some(item) = self.item(space, n) else {
            return;
        };
        if space == PINNED {
            if let Kind::Page(Some(key)) = item {
                self.tab
                    .update(cx, |this, cx| this.close_pinned(&key, cx))
                    .ok();
            }
            return;
        }
        self.tab
            .update(cx, |this, cx| match &item {
                Kind::Page(Some(item)) => this.close_open(item, cx),
                Kind::Page(None) => this.close_own(space, cx),
                // A head has no ×.
                Kind::Group(_) => {}
            })
            .ok();
    }

    fn rename(&self, space: Space, n: usize, _: &mut Window, cx: &mut App) {
        let Some(item) = self.item(space, n) else {
            return;
        };
        if space == PINNED {
            self.tab
                .update(cx, |this, cx| match item {
                    Kind::Page(Some(key)) => this.rename_pinned(&key, cx),
                    Kind::Group(id) => {
                        this.fold_pinned_group(id, cx);
                        this.start_pinned_group_rename(id, cx)
                    }
                    Kind::Page(None) => {}
                })
                .ok();
            return;
        }
        self.tab
            .update(cx, |this, cx| match item {
                Kind::Page(Some(item)) => this.start_rename(item, cx),
                Kind::Page(None) => {}
                // The first of the two clicks folded it: back, and its name typed.
                Kind::Group(id) => {
                    this.fold_group(id, cx);
                    this.start_group_rename(id, cx)
                }
            })
            .ok();
    }

    fn dropped(
        &self,
        space: Space,
        from: SharedString,
        to: SharedString,
        at: DropAt,
        _: &mut Window,
        cx: &mut App,
    ) {
        if space == PINNED {
            self.tab
                .update(cx, |this, cx| {
                    this.dropped_in_pinned(&from, &to, at.into(), cx)
                })
                .ok();
            return;
        }
        self.tab
            .update(cx, |this, cx| {
                if let Some(to) = Unit::read(&to) {
                    this.drop_unit(&from, super::groups::Target::Row(to, at.into()), cx)
                }
            })
            .ok();
    }

    fn dropped_on(&self, from: SharedString, space: Space, _: &mut Window, cx: &mut App) {
        if space == PINNED {
            self.tab
                .update(cx, |this, cx| this.dropped_on_pinned(&from, cx))
                .ok();
            return;
        }
        let to = super::groups::Target::List(super::grouping::list_of(space));
        self.tab
            .update(cx, |this, cx| this.drop_unit(&from, to, cx))
            .ok();
    }

    fn opens_menu(&self, at: Point<Pixels>, _: &mut Window, cx: &mut App) {
        self.tab
            .update(cx, |this, cx| this.opens_context(at, cx))
            .ok();
    }

    fn space_menu(&self, space: Space, at: Point<Pixels>, _: &mut Window, cx: &mut App) {
        self.tab
            .update(cx, |this, cx| this.space_context(space, at, cx))
            .ok();
    }

    fn row_menu(&self, space: Space, n: usize, at: Point<Pixels>, _: &mut Window, cx: &mut App) {
        match self.item(space, n) {
            Some(Kind::Page(Some(key))) if space == PINNED => {
                self.tab
                    .update(cx, |this, cx| this.pinned_context(&key, at, cx))
                    .ok();
            }
            Some(Kind::Group(id)) if space == PINNED => {
                self.tab
                    .update(cx, |this, cx| this.pinned_group_context(id, at, cx))
                    .ok();
            }
            Some(Kind::Page(Some(item))) => {
                self.tab
                    .update(cx, |this, cx| this.item_context(&item, at, cx))
                    .ok();
            }
            Some(Kind::Group(id)) => {
                self.tab
                    .update(cx, |this, cx| this.group_context(id, at, cx))
                    .ok();
            }
            _ => {}
        }
    }
}

/// An open item as ⌘E lists it.
pub(super) struct OpenWords {
    pub label: String,
    /// What is said at its end: `looked at`, or nothing.
    pub detail: String,
    /// How far the review got: the short word and its sentence.
    pub review: Option<(String, String)>,
    pub dots: Vec<artoo_shell_api::palette::Dot>,
}
