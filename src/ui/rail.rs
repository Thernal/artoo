//! The window's projects, the tab's side (`artoo_shell_api::tabs`): what the project heading the menu lists; a click
//! goes to the window's tab, a right click opens the project's menu here.

use super::Workspace;
use super::menu::{Act, Entry};
use super::shell::TabInfo;
pub(super) use artoo_ui_kit::monogram::{hue, hue_at, initials, monogram};
use gpui::{Context, Pixels, Point};

/// A project's menus' width (The Design's `.wsmenu`).
pub(super) const WS_MENU: f32 = 264.;

impl Workspace {
    /// The window's tabs as the project's head lists them: this one lit while it shows another project's pinned page,
    /// whose tab is the one on screen (Design round 49).
    pub(super) fn rail_tabs(&self, cx: &Context<Self>) -> Vec<TabInfo> {
        let mut tabs = self.tabs.borrow().clone();
        if self.visiting.is_some() {
            let me = cx.entity_id().as_u64();
            for tab in &mut tabs {
                tab.active = tab.id == me;
            }
        }
        tabs
    }

    /// The project clicked (Design round 66 B2): the window's projects, each with its mark and name alone (no host
    /// under it: the owner, 2026-12-19), the one on screen ticked, picked from by typing a name
    /// and ↵; Add a project… (the projects filtered as you type, a path, Browse: ⌘T).
    pub(super) fn project_list(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        use artoo_ui_kit::menu::Lead;
        let tabs = self.rail_tabs(cx);
        let rows = tabs.iter().enumerate().map(|(ix, tab)| {
            let hue = artoo_shell_api::marks::hue_of(tab.root.as_deref(), &tab.title);
            let mut entry = Entry::new(
                tab.title.clone(),
                Act::new(move |this, window, cx| {
                    // Showing another project's pinned page: the visit ends on the project picked (round 49).
                    if this.visiting.is_some() {
                        return this.end_visit_to(Some(ix), cx);
                    }
                    this.with_shell(window, cx, move |s, window, cx| s.select(ix, window, cx))
                }),
            )
            .lead(Lead::Mark(initials(&tab.title).into(), hue))
            .project();
            if tab.active {
                entry = entry.on().value("check", "", "The project on screen", None);
            }
            entry
        });
        let add = Entry::new(
            "Add a project…",
            Act::new(|this, _, cx| this.search(super::palette_lists::PROJECTS, cx)),
        )
        .icon("plus");
        self.open_headed(at, "Projects", vec![rows.collect(), vec![add]], WS_MENU, cx);
        self.ctx_menu.update(cx, |m, _| m.finds());
    }

    /// The right-click menu of project `ix` of `n`.
    pub(super) fn project_menu(
        &mut self,
        ix: usize,
        n: usize,
        tab: &TabInfo,
        at: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let mut moves = Vec::new();
        if ix > 0 {
            moves.push(Entry::new("Move up", move_project(ix, ix - 1)));
        }
        if ix + 1 < n {
            moves.push(Entry::new("Move down", move_project(ix, ix + 1)));
        }
        let mut open = Vec::new();
        if let Some(root) = tab.root.clone() {
            open.push(Entry::new(
                if crate::platform::MAC {
                    "Reveal in Finder"
                } else {
                    "Show the folder"
                },
                Act::reveal(root.clone()),
            ));
            open.push(Entry::new("Open in a new window", {
                let root = root.clone();
                Act::new(move |_, _, cx| {
                    let root = root.clone();
                    cx.defer(move |cx| super::open_new_window(root, cx))
                })
            }));
            moves.insert(
                0,
                Entry::new(
                    "Name and colour…",
                    Act::new(move |this, _, cx| {
                        this.open_label(super::labeling::Target::Project(root.clone()), cx)
                    }),
                ),
            );
        }
        let close = vec![Entry::new(
            "Close",
            Act::new(move |this, window, cx| {
                this.with_shell(window, cx, move |s, window, cx| s.close(ix, window, cx))
            }),
        )];
        self.open_menu(at, vec![moves, open, close], cx);
    }
}

/// The rail's Move up and Move down (#49): project `from` to place `to`.
fn move_project(from: usize, to: usize) -> Act {
    Act::new(move |this, window, cx| {
        this.with_shell(window, cx, move |s, _, cx| s.move_tab(from, to, cx))
    })
}
