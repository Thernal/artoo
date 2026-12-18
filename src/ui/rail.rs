//! The project rail on the window's left edge and the title bar's tabs, the tab's side: drawn by the shell
//! (`artoo_shell_api::tabs`); a click goes to the window's tabs, a right click opens the project's menu here.

use super::Workspace;
use super::menu::{Act, Entry};
use super::shell::TabInfo;
use crate::storage::Projects;
use artoo_shell_api::tabs::{self as rail, TabsHost};
pub(super) use artoo_ui_kit::monogram::{hue, hue_at, initials, monogram};
use gpui::{App, Context, IntoElement, Pixels, Point, WeakEntity, Window};
use std::rc::Rc;

/// What a click on the window's tabs does, answered by the tab.
struct Host(WeakEntity<Workspace>);

impl TabsHost for Host {
    fn select(&self, ix: usize, window: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                // Showing another project's pinned page: the visit ends on the tab picked (Design round 49).
                if this.visiting.is_some() {
                    return this.end_visit_to(Some(ix), cx);
                }
                this.with_shell(window, cx, move |s, window, cx| s.select(ix, window, cx))
            })
            .ok();
    }

    fn close(&self, ix: usize, window: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                this.with_shell(window, cx, move |s, window, cx| s.close(ix, window, cx))
            })
            .ok();
    }

    fn moved(&self, from: usize, to: usize, window: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                this.with_shell(window, cx, move |s, _, cx| s.move_tab(from, to, cx))
            })
            .ok();
    }

    fn menu(&self, ix: usize, at: Point<Pixels>, _: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                let tabs = this.tabs.borrow().clone();
                if let Some(tab) = tabs.get(ix) {
                    this.project_menu(ix, tabs.len(), tab, at, cx)
                }
            })
            .ok();
    }

    fn add(&self, _: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                this.search(super::palette_lists::PROJECTS, cx)
            })
            .ok();
    }
}

impl Workspace {
    /// The rail; None unless Settings chose it, and in zen.
    pub(super) fn render_project_rail(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        // Zen just began: it is drawn on its way out (#56, 16).
        if super::projects() != Projects::Rail || (self.zen.is_some() && !self.motion.recent("zen"))
        {
            return None;
        }
        let host = self.tabs_host(cx);
        Some(rail::rail(self.rail_tabs(cx), host, cx))
    }

    /// The window's tabs as the rail and the title bar draw them: this one lit while it shows another project's
    /// pinned page, whose tab is the one on screen (Design round 49).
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

    /// The tabs in the title bar; None unless Settings → Appearance chose Tabs.
    pub(super) fn render_title_tabs(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if super::projects() != Projects::Tabs {
            return None;
        }
        let host = self.tabs_host(cx);
        Some(rail::title_tabs(self.rail_tabs(cx), host, cx))
    }

    pub(super) fn tabs_host(&self, cx: &mut Context<Self>) -> Rc<dyn TabsHost> {
        Rc::new(Host(cx.weak_entity()))
    }

    /// The project clicked (Design round 66 B2): the window's projects, each with its mark and the host it is kept on,
    /// the one on screen ticked; Add a project… (the projects filtered as you type, a path, Browse: ⌘T); and the
    /// ⌃ + scroll way at its foot while there is somewhere to switch to, said short to fit the menu's width.
    pub(super) fn project_list(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        use artoo_ui_kit::menu::Lead;
        let tabs = self.rail_tabs(cx);
        let n = tabs.len();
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
            let under = (tab.host.clone())
                .or_else(|| (tab.root.as_deref()).map(artoo_ui_kit::format::home_relative));
            if let Some(under) = under {
                entry = entry.under(under);
            }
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
        let way = (n > 1).then(|| Entry::off("⌃ + scroll on the mark switches too"));
        self.open_titled(
            at,
            vec![
                (Some("Projects"), rows.collect()),
                (None, vec![add]),
                (None, way.into_iter().collect()),
            ],
            cx,
        );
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
