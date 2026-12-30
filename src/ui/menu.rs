//! A context menu at the pointer (right click on a commit, a file or a line; the diff's View
//! menu), the tab's side: the menu is the kit's (`artoo_ui_kit::menu`); what an entry does is said where the menu
//! is made, as a closure the tab runs once the menu has closed (`Act`), so this module knows no feature.

use super::Workspace;
use crate::editor;
use artoo_ui_kit::menu::Menu;
use gpui::{AppContext, ClipboardItem, Context, IntoElement, Pixels, Point, Styled, Window};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// What a menu's entry does in the tab, once the menu has closed; a choice of one that stays open, at once.
#[derive(Clone)]
pub struct Act(Rc<Run>);

/// What an `Act` runs.
type Run = dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>);

impl Act {
    pub fn new(
        run: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> Self {
        Self(Rc::new(run))
    }

    /// `text` copied.
    pub fn copy(text: impl Into<String>) -> Self {
        let text = text.into();
        Self::new(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())))
    }

    /// A link or a number copied, and a toast saying what (#162): `said` is `Link to !398`.
    pub fn copy_said(text: String, said: String) -> Self {
        Self::new(move |this, _, cx| this.copy_said(text.clone(), &said, cx))
    }

    /// `url` opened in the browser.
    pub fn open_url(url: impl Into<String>) -> Self {
        let url = url.into();
        Self::new(move |_, _, cx| cx.open_url(&url))
    }

    /// `path` shown in Finder.
    pub fn reveal(path: PathBuf) -> Self {
        Self::new(move |_, _, cx| cx.reveal_path(&path))
    }

    /// A part's item (`artoo_shell_api::MenuItem`), run with the window once this update is over.
    pub fn part(run: artoo_shell_api::Run) -> Self {
        Self::new(move |_, window, cx| {
            let run = run.clone();
            window.defer(cx, move |window, cx| run(window, cx));
        })
    }
}

/// A menu's entry doing one of the tab's acts.
pub type Entry = artoo_ui_kit::menu::Entry<Act>;

/// A menu's groups, each with its heading or none.
pub(super) type Titled = Vec<(Option<&'static str>, Vec<Entry>)>;

/// What a menu that stays open lists, made again from the tab with each frame.
pub(super) type Live = Rc<dyn Fn(&Workspace, &gpui::App) -> Titled>;

/// The menu's width, unless its entries need more room (#164).
pub(super) use artoo_ui_kit::menu::WIDTH;

/// A tab's context menu, its entries run by the tab.
pub(super) fn menu(cx: &mut Context<Workspace>) -> gpui::Entity<Menu<Act>> {
    let tab = cx.weak_entity();
    cx.new(|_| {
        Menu::new(Rc::new(move |act, window, cx| {
            tab.update(cx, |this, cx| this.run_act_in(act, window, cx))
                .ok();
        }))
    })
}

/// Where buttons with a menu were drawn last, by their id: the menu opens under its button, as The Design places it.
#[derive(Clone, Default)]
pub(super) struct Placed(Rc<RefCell<HashMap<&'static str, gpui::Bounds<Pixels>>>>);

impl Placed {
    /// Laid over button `id`, a `relative` one, it keeps where the button is.
    pub(super) fn mark(&self, id: &'static str) -> impl IntoElement + use<> {
        let kept = self.0.clone();
        gpui::canvas(
            move |bounds, _, _| {
                kept.borrow_mut().insert(id, bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Where button `id` is.
    pub(super) fn bounds(&self, id: &'static str) -> Option<gpui::Bounds<Pixels>> {
        self.0.borrow().get(id).copied()
    }

    /// Where button `id`'s menu opens: its left edge, 4 under it.
    pub(super) fn under(&self, id: &'static str) -> Option<Point<Pixels>> {
        let bounds = *self.0.borrow().get(id)?;
        Some(gpui::point(
            bounds.left(),
            bounds.bottom() + artoo_ui_kit::px(4.),
        ))
    }

    /// Where a menu `width` wide opens under button `id`'s end: its right edge on the button's, 4 under it.
    pub(super) fn under_end(&self, id: &'static str, width: f32) -> Option<Point<Pixels>> {
        let bounds = *self.0.borrow().get(id)?;
        Some(gpui::point(
            bounds.right() - artoo_ui_kit::px(width),
            bounds.bottom() + artoo_ui_kit::px(4.),
        ))
    }

    /// Where a menu hanging from button `id`'s end stands, in from the right of a window `width` wide and from its
    /// top: 6 under the button.
    pub(super) fn corner(&self, id: &'static str, width: f32) -> Option<(f32, f32)> {
        let bounds = *self.0.borrow().get(id)?;
        let scale = f32::from(artoo_ui_kit::px(1.));
        Some((
            (width - f32::from(bounds.right())) / scale,
            f32::from(bounds.bottom()) / scale + 6.,
        ))
    }
}

impl Workspace {
    pub(super) fn open_menu(
        &mut self,
        at: Point<Pixels>,
        groups: Vec<Vec<Entry>>,
        cx: &mut Context<Self>,
    ) {
        let titled = groups.into_iter().map(|g| (None, g)).collect();
        self.open_titled(at, titled, cx);
    }

    /// `open_menu`, `width` wide.
    pub(super) fn open_wide(
        &mut self,
        at: Point<Pixels>,
        groups: Vec<Vec<Entry>>,
        width: f32,
        cx: &mut Context<Self>,
    ) {
        self.menu_link = None;
        self.mention_hover = None;
        let groups = groups.into_iter().map(|g| (None, g)).collect();
        self.ctx_menu
            .update(cx, |m, cx| m.open(at, groups, width, cx));
    }

    /// A menu whose groups have headings (the View menu: Changes, Show, Files, Panels).
    pub(super) fn open_titled(
        &mut self,
        at: Point<Pixels>,
        groups: Vec<(Option<&'static str>, Vec<Entry>)>,
        cx: &mut Context<Self>,
    ) {
        // A menu of its own: no link's keys, until `link_menu` says it is one's.
        self.menu_link = None;
        // A menu is over the page: no card of a link or a person beside it.
        self.mention_hover = None;
        self.ctx_menu
            .update(cx, |m, cx| m.open(at, groups, WIDTH, cx));
    }

    /// `open_titled`, `width` wide (a part's menu sized to its rows).
    pub(super) fn open_titled_wide(
        &mut self,
        at: Point<Pixels>,
        groups: Vec<(Option<&'static str>, Vec<Entry>)>,
        width: f32,
        cx: &mut Context<Self>,
    ) {
        self.menu_link = None;
        self.mention_hover = None;
        self.ctx_menu
            .update(cx, |m, cx| m.open(at, groups, width, cx));
    }

    /// A menu of choices, `width` wide, open until a press outside it or esc: a filter's, a view's options (the owner,
    /// 2026-12-30: several are set in one opening). `live` says what it lists, asked again with each frame, so its ticks
    /// are what is in force however that was set.
    pub(super) fn open_live(
        &mut self,
        at: Point<Pixels>,
        width: f32,
        live: Live,
        cx: &mut Context<Self>,
    ) {
        let groups = live(self, cx);
        self.open_titled_wide(at, groups, width, cx);
        self.ctx_menu.update(cx, |m, _| m.stays());
        self.menu_live = Some(live);
    }

    /// The menu that stays open lists what is in force now: the tab says so as it draws.
    pub(super) fn refill_menu(&mut self, cx: &mut Context<Self>) {
        if !self.ctx_menu.read(cx).is_staying() {
            self.menu_live = None;
        } else if let Some(live) = self.menu_live.clone() {
            let groups = live(self, cx);
            self.ctx_menu.update(cx, |m, _| m.refill(groups));
        }
        self.settle_fact_pick(cx);
    }

    /// A project's menu (The Design's `.wsmenu`): `head` over its first group, made as it opens.
    pub(super) fn open_headed(
        &mut self,
        at: Point<Pixels>,
        head: impl Into<gpui::SharedString>,
        groups: Vec<Vec<Entry>>,
        width: f32,
        cx: &mut Context<Self>,
    ) {
        self.menu_link = None;
        self.mention_hover = None;
        let head = head.into();
        self.ctx_menu
            .update(cx, |m, cx| m.open_headed(at, head, groups, width, cx));
    }

    /// Key `key` to the menu open, before any binding: one picked from by typing takes the letters. Whether it did.
    pub(super) fn menu_key(
        &mut self,
        key: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        !super::held::is_modifier(key)
            && self.ctx_menu.read(cx).is_open()
            && self.focus.contains_focused(window, cx)
            && self.ctx_menu.update(cx, |m, cx| m.key(key, window, cx))
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.ctx_menu.update(cx, |m, cx| m.close(cx));
    }

    /// Runs `act` from a menu click; the menu has closed, unless it stays (`open_live`).
    pub(super) fn run_act_in(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        (act.0)(self, window, cx);
        cx.notify();
    }

    /// `text` copied, and a toast saying what (`said`: `Link to !398`).
    pub(super) fn copy_said(&mut self, text: String, said: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.toast_info(format!("{said} copied").into(), cx);
    }

    /// The working tree opened in the chosen editor, from Branches' page of it.
    pub(super) fn open_tree_in_editor(&mut self, cx: &mut Context<Self>) {
        if let (Some(root), Some(editor)) = (&self.root, self.editor(cx)) {
            self.error = editor.open(root, 1).err().map(Into::into);
            cx.notify();
        }
    }

    /// Opens `path` (relative to the repository) at `line` in the chosen editor.
    pub(super) fn open_in_editor(&mut self, path: &str, line: u32, cx: &gpui::App) {
        let (Some(root), Some(editor)) = (&self.root, self.editor(cx)) else {
            self.error = Some(
                format!(
                    "No supported editor found. Install {}, or choose one in Settings.",
                    editor::names(artoo_shell_api::editors(cx))
                )
                .into(),
            );
            return;
        };
        self.error = editor.open(&root.join(path), line).err().map(Into::into);
    }
}
