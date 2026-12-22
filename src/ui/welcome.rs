//! The window with no repository open (#54), in the app's own frame (The Design's 224): open one (⌘O), the ways the
//! parts offer (clone from a URL, the shell's; connect GitLab or GitHub, the hosts'), each with its card; a folder
//! dropped anywhere opens too. The repositories opened lately are the menu's, under Artoo heading it. The page and the cards' frames are drawn by the shell
//! (`artoo_shell_api::welcome`); the tab hands it the ways, the card open and what opening a folder is.

use super::Workspace;
use artoo_shell_api::welcome;
use gpui::{AnyElement, App, Context, WeakEntity, Window, prelude::*};
use std::path::PathBuf;
use std::rc::Rc;

impl Workspace {
    /// The welcome: the menu with Artoo and the repositories opened lately, the page No repository open with the ways
    /// in — or the card one of them opened.
    pub(super) fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.welcome_page(cx);
        welcome::page(
            page,
            Rc::new(Glue(cx.weak_entity())),
            self.frame.clone(),
            cx,
        )
    }

    /// The welcome's menu alone, beside the page of a row of its foot (Plugins).
    pub(super) fn render_welcome_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = self.welcome_page(cx);
        welcome::menu(page, Rc::new(Glue(cx.weak_entity())), cx)
    }

    /// The welcome again, from a foot's page.
    fn welcome_home(&mut self, cx: &mut Context<Self>) {
        self.welcome_foot = None;
        cx.notify();
    }

    fn welcome_page(&self, cx: &mut Context<Self>) -> welcome::Page {
        let typing = self.part_typing(cx);
        let mut ways: Vec<welcome::Way> = (self.parts.iter())
            .flat_map(|p| p.ways.iter().cloned())
            .collect();
        ways.sort_by_key(|w| w.order);
        let card = ways
            .iter()
            .find_map(|w| (w.card)(typing, cx).map(|card| (w.icon, card)));
        // Artoo heads the menu as a project does, where the projects are shown there; alone (no other tab's list to
        // open), a click on it from a foot's page is the welcome again.
        let tab = cx.weak_entity();
        let alone = self.rail_tabs(cx).len() <= 1;
        let head = self.project_in_menu().then(|| {
            let head = self.project_head(false, cx);
            match self.welcome_foot.is_some() && alone {
                true => {
                    let home = tab.clone();
                    gpui::div()
                        .id("welcome-home")
                        .cursor_pointer()
                        .child(head)
                        .on_click(move |_, _, cx| {
                            home.update(cx, |this, cx| this.welcome_home(cx)).ok();
                        })
                        .into_any_element()
                }
                false => head,
            }
        });
        // The menu's foot as a project's: its rows (Plugins), each its page beside the menu (a click on the one lit:
        // the welcome again), then Settings.
        let mut feet: Vec<welcome::Foot> = artoo_shell_api::spaces::feet(cx)
            .into_iter()
            .map(|f| {
                let (tab, space) = (tab.clone(), f.info.space);
                let go: welcome::Press = Rc::new(move |_: &mut Window, cx: &mut App| {
                    tab.update(cx, |this, cx| match this.welcome_foot == Some(space) {
                        true => this.welcome_home(cx),
                        false => this.go_space(space, cx),
                    })
                    .ok();
                });
                welcome::Foot {
                    id: f.info.go,
                    label: f.info.label,
                    icon: f.info.icon,
                    on: self.welcome_foot == Some(space),
                    go,
                }
            })
            .collect();
        let settings: welcome::Press = Rc::new(move |_: &mut Window, cx: &mut App| {
            tab.update(cx, |this, cx| this.open_settings(cx)).ok();
        });
        feet.push(welcome::Foot {
            id: "welcome-settings",
            label: "Settings",
            icon: "settings",
            on: false,
            go: settings,
        });
        welcome::Page {
            ways,
            card,
            recent: self.recent.clone(),
            head,
            menu: self.layout.menu,
            feet,
        }
    }
}

/// What a click on the welcome does that is the tab's.
struct Glue(WeakEntity<Workspace>);

impl welcome::WelcomeHost for Glue {
    fn open(&self, window: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| this.open(&super::Open, window, cx))
            .ok();
    }

    fn recent(&self, path: PathBuf, _: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| this.request_open(path, None, cx))
            .ok();
    }
}
