//! The tab's side of Code (#75, `artoo-code`): what the tab asks of it (`artoo_code_api::Code`, read from the
//! tab's services), and the tab as Code's host.

use super::Workspace;
use super::nav::Page;
use super::spaces::CODE;
use artoo_code_api::{FilePage, Host};
use gpui::{AnyElement, App, Context, WeakEntity};
use std::path::Path;
use std::rc::Rc;

impl Workspace {
    /// A file Code's search found, picked (`artoo_code_api::Host::pick_file`): one of the diff on screen picked there,
    /// its page coming on screen (#71) — but in Code, where it opens as a tab, changed or not (#75) —; else, not changed
    /// here, read in Code (D18, #71).
    pub(super) fn pick_file(&mut self, path: String, in_diff: bool, cx: &mut Context<Self>) {
        if !in_diff || self.nav.space == CODE {
            return self.open_file_view(path, cx);
        }
        let shown = self.shown_diff(cx);
        if let Some(ix) = shown.and_then(|d| d.files.iter().position(|f| f.path() == path)) {
            self.remember_file(&path, None, cx);
            // A stop ⌘[ comes back to (#194).
            self.jumping(cx, |this, cx| {
                this.select_file(ix, cx);
                this.follow_loaded(cx);
            });
        }
    }

    /// The file asked for in a commit (`artoo_code_api::Host::open_commit_at`), picked once that commit's diff is in.
    pub(super) fn pick_commit_file(&mut self, cx: &mut Context<Self>) {
        let Some((id, path)) = &self.commit_file else {
            return;
        };
        let loaded = self.loaded_page(cx).and_then(|r| Page::from_route(&r));
        if !matches!(loaded, Some(Page::BranchCommit(_, at)) if at == *id) {
            return;
        }
        let at = (self.shown_diff(cx)).and_then(|d| d.files.iter().position(|f| f.path() == path));
        if let Some(ix) = at {
            self.commit_file = None;
            self.select_file(ix, cx);
        }
    }

    /// Code, as the tab asks it (`artoo_code_api`); none in a build without it.
    pub(super) fn code(&self) -> Option<Rc<dyn artoo_code_api::Code>> {
        self.services.get()
    }

    /// Reads the project's files at Code's revision, once per revision (and again with `force`).
    pub(super) fn read_code_files(&mut self, force: bool, cx: &mut Context<Self>) {
        if let Some(code) = self.code() {
            code.read_files(force, cx);
        }
    }

    /// Folder `path` opens as Code's page (#97), unfolded in the tree, in the preview tab.
    pub(super) fn open_folder_page(&mut self, path: String, cx: &mut Context<Self>) {
        if self.code().is_some_and(|c| c.reveal_folder(&path, cx)) {
            self.tree_turned(&path, true, cx);
        }
        self.go_page(Page::Folder(path).route(), cx);
    }

    /// File `path` opens in Code: as the preview tab (`preview`) the next click replaces, or kept.
    pub(super) fn open_code_file(&mut self, path: String, preview: bool, cx: &mut Context<Self>) {
        if let Some(code) = self.code() {
            code.place_tab(&path, preview, cx);
        }
        self.open_file_view(path, cx);
    }

    /// ⌥⌘P and ⌘K's Pin tab: the tab on screen in Code pinned or unpinned; false when there is
    /// none.
    pub(super) fn pin_shown_tab(&mut self, cx: &mut Context<Self>) -> bool {
        self.nav.space == CODE && self.code().is_some_and(|c| c.pin_shown(cx))
    }

    /// Whether Code's tab on screen is pinned: ⌘K says Unpin.
    pub(super) fn shown_tab_pinned(&self, cx: &App) -> bool {
        self.nav.space == CODE && self.code().is_some_and(|c| c.shown_pinned(cx))
    }

    /// ⌘W in Code: the tab on screen closes.
    pub(super) fn close_code_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(code) = self.code() {
            code.close_shown(cx);
        }
    }

    /// ⌃⇥ and ⌃⇧⇥ in Code: the next or the previous tab, going round.
    pub(super) fn step_code_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(code) = self.code() {
            code.step_tab(forward, cx);
        }
    }
}

/// The tab as its Code space's host.
pub(super) struct CodeHost(
    pub(super) WeakEntity<Workspace>,
    /// The repository's search open, as the tab began to draw (`Workspace::side_search`).
    pub(super) Rc<std::cell::RefCell<Option<gpui::AnyView>>>,
);

impl CodeHost {
    /// `change` made to the tab once the update under way is over.
    fn later(
        &self,
        cx: &mut App,
        change: impl FnOnce(&mut Workspace, &mut Context<Workspace>) + 'static,
    ) {
        let tab = self.0.clone();
        cx.defer(move |cx| {
            tab.update(cx, change).ok();
        });
    }
}

impl Host for CodeHost {
    fn file(&self, path: &str, cx: &mut App) -> FilePage {
        self.0
            .update(cx, |tab, cx| tab.file_page(path, cx))
            .unwrap_or(FilePage::Empty)
    }

    fn folder_notes(&self, folder: &str, cx: &App) -> (usize, Vec<AnyElement>) {
        let Some(tab) = self.0.upgrade() else {
            return (0, Vec::new());
        };
        let tab = tab.read(cx);
        let prefix = format!("{folder}/");
        let notes: Vec<u64> = tab
            .comments(cx)
            .iter()
            .filter(|c| c.path == prefix && !c.archived && c.drawn_in(crate::comment::IN_CODE))
            .map(|c| c.id)
            .collect();
        let mut drawn: Vec<AnyElement> = notes
            .iter()
            .map(|&id| tab.render_thread(id, 0., self.0.clone(), cx))
            .collect();
        if tab.folder_compose() == Some(folder) {
            drawn.push(tab.render_composer(0., self.0.clone(), cx));
        }
        (notes.len(), drawn)
    }

    fn recent_files(&self, cx: &App) -> Vec<String> {
        let Some(tab) = self.0.upgrade() else {
            return Vec::new();
        };
        tab.read(cx)
            .recents
            .iter()
            .filter_map(|e| match &e.key {
                super::recents::Key::File { path, .. } => Some(path.clone()),
                _ => None,
            })
            .take(8)
            .collect()
    }

    fn tree_row(&self, path: &str, row: AnyElement, cx: &App) -> AnyElement {
        match self.0.upgrade() {
            Some(tab) => tab.read(cx).tree_row(path, row),
            None => row,
        }
    }

    fn open_in(&self, path: &Path, cx: &App) -> Option<(String, artoo_code_api::Opens)> {
        let app = self.0.upgrade()?.read(cx).open_app(path, cx)?;
        let (tab, path, label) = (
            self.0.clone(),
            path.to_owned(),
            format!("Open in {}", app.name()),
        );
        let open = move |cx: &mut App| {
            tab.update(cx, |tab, _| tab.open_path_with(&path, app.clone()))
                .ok();
        };
        Some((label, Rc::new(open)))
    }

    fn note_folder(&self, folder: String, cx: &mut App) {
        self.later(cx, move |tab, cx| tab.start_folder_comment(&folder, cx));
    }

    fn go_to_file(&self, cx: &mut App) {
        self.later(cx, |tab, cx| tab.search(artoo_code_api::SEARCH, cx));
    }

    fn pick_file(&self, path: String, in_diff: bool, cx: &mut App) {
        self.later(cx, move |tab, cx| tab.pick_file(path, in_diff, cx));
    }

    fn tree_turned(&self, folder: String, open: bool, cx: &mut App) {
        self.later(cx, move |tab, cx| tab.tree_turned(&folder, open, cx));
    }

    fn open_commit_at(&self, id: git2::Oid, path: String, cx: &mut App) {
        self.later(cx, move |tab, cx| {
            tab.commit_file = Some((id, path));
            tab.go_to(crate::links::Target::Commit(id.to_string()), cx);
            // Its diff may be the one loaded already.
            tab.pick_commit_file(cx);
        });
    }

    fn reveal_line(&self, line: u32, cx: &mut App) {
        self.later(cx, move |tab, cx| tab.reveal_file_line(line, cx));
    }

    fn side_search(&self, _: &App) -> Option<gpui::AnyView> {
        self.1.borrow().clone()
    }

    fn close_side_search(&self, cx: &mut App) {
        self.later(cx, |tab, cx| tab.set_tool(None, cx));
    }
}
