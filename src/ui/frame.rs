//! The window's frame, the tab's side: the root view — its actions and keys, what it draws between the title bar and
//! the overlays —, zen's line and the splitters' widths. The body's row, zen's strips and the handles are drawn by the
//! shell (`artoo_shell_api::frame`).

use super::*;
use artoo_shell_api::frame;
use tours::Kind;
use typing::Input;

impl Workspace {
    /// Zen's line at the foot of the diff (`artoo_shell_api::frame::zen_keys`).
    pub(super) fn render_zen_keys(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        (self.zen.is_some() || self.motion.recent("zen")).then_some(())?;
        Some(self.zen_strip(
            "zen-keys",
            self.zen.is_some(),
            40.,
            frame::zen_keys(self.zen_one, cx),
            cx,
        ))
    }

    /// A strip zen takes away or brings (`artoo_shell_api::frame::zen_strip`).
    pub(super) fn zen_strip(
        &self,
        id: &'static str,
        shown: bool,
        room: f32,
        strip: impl IntoElement,
        cx: &App,
    ) -> gpui::AnyElement {
        frame::zen_strip(
            id,
            shown,
            self.motion.recent("zen"),
            room,
            strip.into_any_element(),
            cx,
        )
    }

    pub(super) fn size(&mut self, split: Split) -> &mut f32 {
        match split {
            Split::Menu => &mut self.layout.menu,
            Split::Sidebar => &mut self.layout.sidebar,
            Split::Tool => &mut self.layout.tool_width,
            Split::List if self.nav.space == super::spaces::INBOX => &mut self.layout.list,
            Split::List => &mut self.layout.feature_list,
            Split::Preview => &mut self.layout.preview,
        }
    }

    pub(super) fn start_drag(
        &mut self,
        split: Split,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        if event.click_count == 2 {
            *self.size(split) = match split {
                Split::Menu => Layout::default().menu,
                Split::Sidebar => Layout::default().sidebar,
                Split::Tool => Layout::default().tool_width,
                Split::List if self.nav.space == super::spaces::INBOX => Layout::default().list,
                Split::List => Layout::default().feature_list,
                Split::Preview => Layout::default().preview,
            };
            self.save_layout();
            cx.notify();
            return;
        }
        let origin = split.axis(event.position);
        let size = *self.size(split);
        self.drag = Some(Drag {
            split,
            origin,
            size,
        });
    }

    pub(super) fn drag_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // The button was released outside the window.
            self.end_drag(cx);
            return;
        }
        *self.size(drag.split) = drag.size_at(event.position, super::ui_zoom());
        cx.notify();
    }

    pub(super) fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            self.save_layout();
            cx.notify();
        }
    }

    /// The gap after a pane, which resizes it (`artoo_shell_api::frame::handle`).
    pub(super) fn handle(&self, split: Split, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active = self.drag.is_some_and(|d| d.split == split);
        let tab = cx.weak_entity();
        frame::handle(
            split,
            active,
            Rc::new(move |event, _, cx| {
                tab.update(cx, |this, cx| this.start_drag(split, event, cx))
                    .ok();
            }),
            cx,
        )
    }

    // ---- rendering -----------------------------------------------------------------------

    /// The project heading the page's path, as it heads the menu: its name, a click its list of projects.
    pub(super) fn project_crumb(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let root = self.root.as_deref()?;
        let name = crate::labels::project_name(root);
        let list = cx.weak_entity();
        Some(
            div()
                .id("crumb-project")
                .cursor_pointer()
                .hover(|s| s.text_color(theme::text()))
                .child(name)
                .on_click(move |e: &gpui::ClickEvent, _, cx| {
                    list.update(cx, |this, cx| this.project_list(e.position(), cx))
                        .ok();
                })
                .into_any_element(),
        )
    }

    /// The title bar is the window's, never the page's (#70); drawn by the shell
    /// (`artoo_shell::title`).
    /// `path` is where you are, the page's path (`render_bars`), drawn from `path_at` on when there is room.
    pub(super) fn render_title_bar(
        &self,
        path: Option<gpui::AnyElement>,
        path_at: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Design's: the project heads the menu (`render_menu_column`), the header's path starting with its name.
        let mut items: Vec<gpui::AnyElement> = self.bar_items(cx);
        items.extend(self.render_fetch(cx));
        items.extend(self.render_status(cx).map(IntoElement::into_any_element));
        title::title_bar(
            title::TitleBar {
                open: self.root.is_some(),
                folded: self.menu_folded(),
                compact: self.compact(),
                items,
                path,
                path_at,
                settings: self.settings_open,
                stripe: self.has_stripe(),
            },
            Rc::new(TitleGlue(cx.weak_entity())),
            cx,
        )
    }
}

impl Workspace {
    /// The menu of spaces, the project heading it when it is shown there (Design's `.ws`; folded, its mark alone).
    pub(super) fn render_menu_column(
        &self,
        spaces: Option<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let spaces = spaces?;
        if self.zen.is_some() {
            return Some(spaces);
        }
        let folded = self.menu_folded();
        // The column is as wide as the menu, never as its head: the head lies over its room, so its name, drawn while
        // the menu folds or a hover peeks, cannot widen the column — that held it at the name's width until the fold
        // was over, then snapped, and moved the page under a peek (the owner's video, 2026-12-22).
        Some(
            div()
                .relative()
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .child(div().flex_none().h(px(HEAD_ROOM)))
                .child(div().flex_1().min_h_0().flex().child(spaces))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .flex()
                        .flex_col()
                        // The column's head moves with ⌘B alone: under a peek it stays folded, its name never drawn.
                        .child(self.project_head(folded, self.motion.recent("places-fold"), cx)),
                )
                .into_any_element(),
        )
    }
}

/// The least room between the window's buttons and the path.
const PATH_GAP: f32 = 12.;

/// The project head's room over the menu: 11 above its row, the row (32), 9 under it (`project_head`).
const HEAD_ROOM: f32 = 52.;

impl Workspace {
    /// The project heading the menu, in its room: The Design's head under the title bar and the first place 14 under it
    /// (the list's own 4 in), folded or open; folded, its mark alone where it stood, its row a folded row's square.
    pub(super) fn project_head(
        &self,
        folded: bool,
        moving: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let repo = self
            .root
            .as_deref()
            .map_or_else(|| "Artoo".to_owned(), crate::labels::project_name);
        let lit = (self.ctx_menu.read(cx).opened_at())
            .is_some_and(|at| Some(at) == artoo_shell::head_menu_at());
        let head = artoo_shell::project_head(
            repo,
            self.rail_tabs(cx),
            Rc::new(TitleGlue(cx.weak_entity())),
            folded,
            moving,
            lit,
        );
        // Its end moves with the menu's: the folded row's square (44 = 2 + 32 + 10), the column's edge open.
        super::motion::toward(
            div()
                .flex_none()
                .flex()
                .pl(px(2.))
                .pt(px(11.))
                .pb(px(9.))
                .child(head),
            "menu-head-end",
            !folded,
            moving,
            super::motion::BASE,
            |head, v| head.pr(px(super::motion::mix(10., 0., v))),
        )
    }
}

/// What a click on the title bar does, answered by the tab.
struct TitleGlue(gpui::WeakEntity<Workspace>);

impl TitleGlue {
    fn tab(&self, cx: &mut App, f: impl FnOnce(&mut Workspace, &mut Context<Workspace>)) {
        // Showing another project's pinned page for this tab: what the title bar does is this tab's own again.
        self.0
            .update(cx, |this, cx| {
                this.end_visit(cx);
                f(this, cx)
            })
            .ok();
    }
}

impl title::TitleHost for TitleGlue {
    fn fold(&self, _: &mut Window, cx: &mut App) {
        self.tab(cx, |this, cx| this.toggle_menu(cx));
    }

    fn project_menu(&self, at: Point<gpui::Pixels>, _: &mut Window, cx: &mut App) {
        self.tab(cx, |this, cx| {
            let tabs = this.tabs.borrow().clone();
            if let Some((ix, tab)) = tabs.iter().enumerate().find(|(_, t)| t.active) {
                this.project_menu(ix, tabs.len(), tab, at, cx)
            }
        });
    }

    fn projects(&self, _: &mut Window, cx: &mut App) {
        self.tab(cx, |this, cx| this.search(palette_lists::PROJECTS, cx));
    }

    fn project_list(&self, at: Point<gpui::Pixels>, _: &mut Window, cx: &mut App) {
        self.tab(cx, |this, cx| this.project_list(at, cx));
    }

    fn search(&self, _: &mut Window, cx: &mut App) {
        self.tab(cx, |this, cx| this.search(artoo_shell_api::search::ALL, cx));
    }

    fn folders(&self, at: Point<gpui::Pixels>, _: &mut Window, cx: &mut App) {
        self.tab(cx, |this, cx| this.folders_menu(at, cx));
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let writes = super::SETTINGS_WRITES.load(std::sync::atomic::Ordering::Relaxed);
        if writes != self.settings_writes {
            self.settings_writes = writes;
            self.reload_settings(cx);
        }
        self.refill_menu(cx);
        // The link a card or a menu is open for, before the pages that draw it.
        artoo_ui_kit::marked::open(self.link_shown(cx));
        // A setting's row drawn outside Settings (Set up's Look) marks nothing and is lit by nothing (#203).
        if !self.settings_open {
            artoo_ui_kit::controls::settings_look_off();
        }
        // Which list has the keyboard, for the focus ring of the row the keys are on (Design's system, Focus).
        // None while a button has it (macOS's Keyboard navigation): no row is ringed beside its ring.
        let on_control = artoo_ui_kit::focus::full_keyboard()
            && !self.focus.is_focused(window)
            && self.focus.contains_focused(window, cx);
        artoo_ui_kit::focus::set_zone(if on_control {
            None
        } else {
            self.focus_zone(cx)
        });
        debug_assert_eq!(
            self.rv().app_settings(cx),
            self.settings,
            "a change of the settings did not reach the review's copy (save_settings)"
        );
        debug_assert_eq!(
            self.review_root(cx),
            self.root,
            "the review's root is not the tab's"
        );
        // What Branches' page of the working tree, and a request's conflicts, offer to open in.
        if [super::spaces::BRANCHES, super::spaces::REQUESTS].contains(&self.nav.space) {
            self.editor_name.0.set(self.editor(cx).map(|e| e.label));
        }
        // The host's words (pull requests on GitHub) for everything drawn from here.
        words::set(self.web.as_ref().is_some_and(|w| w.github));
        markdown::set_me(self.request_login(cx).as_deref());
        // What the Discussions window's icon and title ask as they are drawn (`DiscussionsHost::showing`).
        self.discussions_showing.set(self.showing_request(cx));
        self.side_shown.set(self.side_open());
        let search = artoo_review_api::SEARCH;
        *self.side_search.borrow_mut() = (self.tool() == Some(search))
            .then(|| self.part_tool(search).map(|t| t.view.clone()))
            .flatten();
        self.take_error(cx);
        self.poll_parts(cx);
        let shot = self.shot_tour;
        // One that goes on by the keys begins once its place is there.
        if let Some((kind, step, still)) =
            shot.filter(|&(k, _, still)| still || self.tour_fits(k, cx))
        {
            self.shot_tour = None;
            self.start_tour(kind, step, still, window, cx);
        } else if self.typing(cx).is_none() {
            self.tour_may_come(window, cx);
        }
        // Settings closed (esc, Done, a place): what a part's rows began ends (a theme edited: its preview).
        if !self.settings_open {
            self.settings_closed(cx);
        }
        // Before anything is drawn: which input has the keyboard now (#168), and whether the find counts in Code's
        // file or in a diff (#248).
        self.sync_keyboard(cx);
        let code_file = self.nav.space == super::spaces::CODE
            && matches!(self.shown_page(), Some(super::nav::Page::File(_)));
        self.rv().set_code_shown(code_file, cx);
        self.sync_answered(cx);
        self.say_done(cx);
        self.tour_begins(window, cx);
        // The requests read whole since, grouped under Reviewed (#251).
        if let Some(requests) = self.requests_api() {
            requests.sync_reviews(cx);
        }
        // Shown for another tab (a pinned page, Design round 49): its title bar, rail and menu are that tab's.
        let host = self.host();
        // The two headers (Design round 66, A1): where you are goes to the window's, the page keeps its tabs and
        // actions; Settings' path is Settings and its section (A4).
        self.page_more.borrow_mut().clear();
        let (path, page_bar) = match self.root {
            _ if self.settings_open => (Some(self.settings_path(cx)), None),
            // A foot's page from the welcome: its bar as the tab's.
            None if self.welcome_foot.is_some() => self.render_bars(cx),
            // The welcome's title bar says nothing: Artoo heads its menu (the owner, 2026-12-22).
            None => (None, None),
            Some(_) => self.render_bars(cx),
        };
        // The path starts at the page's left line: the menu's width, by its own spring while it folds, and what is
        // beside it (`page_lead`), so it never runs a frame behind the panel under it.
        let menu_wide = |folded: bool| match folded {
            true => super::narrow::MENU_ICONS,
            false => self.layout.menu,
        };
        let folded = self.menu_folded();
        if !self.motion.recent("places-fold") && !self.motion.recent("zen") {
            self.page_lead.set(self.page_left.get() - menu_wide(folded));
        }
        let lead = self.page_lead.get();
        let path_at = lead + menu_wide(folded);
        // Settings' says where you are right after the window's buttons.
        let room = |folded: bool| match self.settings_open {
            true => PATH_GAP,
            false => (lead + menu_wide(folded) - crate::platform::TITLEBAR_INSET).max(PATH_GAP),
        };
        let (shut, open) = (room(true), room(false));
        let path = path.map(|path| {
            super::motion::toward(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(path),
                "title-path-at",
                !folded,
                false,
                super::motion::BASE,
                move |path, v| path.pl(px(super::motion::mix(shut, open, v))),
            )
        });
        let title = match (&host, &self.root) {
            (Some(host), _) => host.read(cx).title.clone(),
            (None, Some(root)) => format!(
                "Artoo — {} · {}",
                crate::labels::project_name(root),
                root.display()
            ),
            (None, None) => "Artoo".to_owned(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        // The widths the layout rules read: the window's, and last frame's width of the diff.
        if !self.zoom_applied {
            self.zoom_applied = true;
            apply_ui_zoom(self.settings.ui_zoom, window);
        }
        let win: f32 = window.viewport_size().width.into();
        if (win - self.win_width).abs() > 0.5 {
            self.win_width = win;
            self.follow_width();
        }
        // A folded section has no keyboard: it goes to the diff.
        let folded_zone = match self.zone {
            zones::Zone::Commits => self.commits_away(cx) || !self.side_open(),
            zones::Zone::Files => !self.files_zone(cx),
            _ => false,
        };
        if folded_zone && self.shown_diff(cx).is_some() {
            self.zone = zones::Zone::Diff;
        }
        let body = self.rv().body_width(cx);
        // The diff's width alone decides Split, whatever the window (#186).
        let narrow = body > 0. && body < f32::from(px(artoo_review_api::SPLIT_WIDTH));
        // At the interface size chosen: 600 px of the design is more at 150 %.
        let tight = body > 0. && body < f32::from(px(600.));
        if narrow != self.diff_narrow(cx) || tight != self.tight(cx) {
            self.rv().set_room(narrow, tight, cx);
            self.relayout_all(cx);
        }
        self.follow_scroll(cx);
        if self.char_width(cx) == 0. || self.char_face != theme::code_font() {
            self.char_face = theme::code_font();
            let text = window.text_system();
            let id = text.resolve_font(&font(self.char_face.clone()));
            let width = text
                .advance(id, px(self.rv().code_size(cx)), 'm')
                .map_or(7.2, |size| f32::from(size.width));
            self.rv().set_char_width(width, cx);
        }

        let mut root = div().id("workspace");
        // The commands features offer, as this tab runs them (`artoo_shell_api::Parts::actions`).
        for (act, run) in self.part_actions() {
            root = root.on_boxed_action(act.as_ref(), move |_, window, cx| run(window, cx));
        }
        let mut context = gpui::KeyContext::parse(
            // Recording a key in Settings → Keyboard: no binding may take it first.
            if self.recording.is_some() {
                "Recording"
            } else {
                match self.typing(cx) {
                    None => "Workspace",
                    Some(Input::Palette) => "Workspace Typing Palette",
                    // ↑ ↓ belong to the field: they move its caret or its line. The new
                    // version's card scrolls with them (#135).
                    Some(Input::Compose | Input::Submit | Input::Tool | Input::Overlay) => {
                        "Workspace Typing Caret"
                    }
                    // A terminal's: no binding but the app's ⌘ keys holds (`keymap::yield_to_terminal`).
                    Some(Input::Part(id)) if self.takes_every_key(id) => {
                        "Workspace Typing Caret Terminal"
                    }
                    Some(Input::Part(id)) if self.part_input(id).is_some_and(|i| (i.caret)(cx)) => {
                        "Workspace Typing Caret"
                    }
                    Some(_) => "Workspace Typing",
                }
            },
        )
        .unwrap_or_default();
        // The space on screen, so a plugin's bare keys hold in its own space alone (`when::space`).
        context.set("space", self.nav.space.0);
        // While macOS's Keyboard navigation is on the root is a stop of ⇥ too: the lists' (`zones::step_zone`).
        root.key_context(context)
            .track_focus(
                &self
                    .focus
                    .clone()
                    .tab_stop(artoo_ui_kit::focus::full_keyboard()),
            )
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::refresh))
            .on_action(cx.listener(Self::previous_commit))
            .on_action(cx.listener(Self::next_commit))
            .on_action(cx.listener(Self::extend_up))
            .on_action(cx.listener(Self::extend_down))
            .on_action(cx.listener(Self::previous_file))
            .on_action(cx.listener(Self::next_file))
            .on_action(cx.listener(Self::previous_step))
            .on_action(cx.listener(Self::next_step))
            .on_action(cx.listener(Self::toggle_unified))
            .on_action(cx.listener(Self::cycle_mode))
            .on_action(cx.listener(|this, _: &ToggleRendered, _, cx| this.toggle_page_source(cx)))
            .on_action(cx.listener(Self::set_lines))
            .on_action(cx.listener(Self::set_words))
            .on_action(cx.listener(Self::set_structural))
            .on_action(cx.listener(Self::open_settings_action))
            .on_action(cx.listener(Self::find_action))
            .on_action(cx.listener(Self::find_commits_action))
            .on_action(cx.listener(Self::search_here_action))
            .on_action(cx.listener(Self::filter_files_action))
            .on_action(
                cx.listener(|this, back: &GoBack, window, cx| match this.host() {
                    // Shown for another tab: back is that tab's page, as it was before the pinned page was clicked.
                    Some(host) => host.update(cx, |host, cx| host.end_visit(cx)),
                    None => this.go_back_action(back, window, cx),
                }),
            )
            .on_action(Self::tab_key(Self::go_forward_action, cx))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::toggle_files))
            .on_action(cx.listener(Self::toggle_requests))
            .on_action(cx.listener(Self::focus_diff))
            .on_action(cx.listener(Self::zen_one_file))
            .on_action(cx.listener(Self::set_up))
            .on_action(cx.listener(Self::merge_request))
            .on_action(cx.listener(Self::close_this_request))
            .on_action(cx.listener(Self::install_command))
            .on_action(cx.listener(Self::amend_last_commit))
            .on_action(cx.listener(Self::undo_last_commit))
            .on_action(cx.listener(Self::show_stashes))
            .on_action(cx.listener(Self::pull_branch))
            .on_action(cx.listener(Self::change_this_target))
            .on_action(cx.listener(Self::revert_merged))
            .on_action(cx.listener(Self::cherry_pick_merged))
            .on_action(cx.listener(Self::revert_this_commit))
            .on_action(cx.listener(Self::cherry_pick_this_commit))
            .on_action(cx.listener(Self::rebase_with_pipeline))
            .on_action(cx.listener(Self::rebase_without_pipeline))
            .on_action(cx.listener(Self::copy_selection))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::next_change))
            .on_action(cx.listener(Self::previous_change))
            .on_action(cx.listener(Self::next_match))
            .on_action(cx.listener(Self::previous_match))
            .on_action(cx.listener(|this, _: &CommentLine, _, cx| this.open_goline(cx)))
            .on_action(cx.listener(|this, _: &SubmitReview, _, cx| this.open_submit(cx)))
            .on_action(cx.listener(|this, _: &ApproveRequest, _, cx| this.toggle_approval(cx)))
            .on_action(cx.listener(|this, _: &SendDraftNow, _, cx| this.send_focused_draft(cx)))
            .on_action(cx.listener(|this, _: &ToggleSince, _, cx| this.toggle_since(cx)))
            .on_action(cx.listener(|this, _: &SwitchTo, _, cx| {
                if this.root.is_some() {
                    this.search(palette_lists::SWITCH, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &NextDraft, _, cx| this.step_draft(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousDraft, _, cx| this.step_draft(false, cx)))
            .on_action(cx.listener(|this, _: &CreateRequest, _, cx| this.open_create(None, cx)))
            // Every draft to its route; with no chat listening, the card asks (#77).
            .on_action(cx.listener(|this, _: &SendToAgent, _, cx| {
                let ids = this.agent_drafts(cx);
                if ids.is_empty() {
                    return this.open_agent_pick(cx);
                }
                this.send_agent(ids, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenIn, _, cx| this.open_in(cx)))
            .on_action(cx.listener(|this, _: &RevealInFinder, _, cx| this.reveal_target(cx)))
            .on_action(cx.listener(|this, _: &ShowShortcuts, _, cx| this.toggle_shortcuts(cx)))
            .on_action(Self::tab_key(
                |this, _: &NameProject, _, cx| {
                    if let Some(root) = this.root.clone() {
                        this.open_label(labeling::Target::Project(root), cx)
                    }
                },
                cx,
            ))
            .on_action(cx.listener(|this, _: &NextThread, _, cx| {
                // ⇧N: a note on the agent's form in view, else the next discussion (#10 C).
                match this.acting_agent_form(cx) {
                    Some(id) => this.start_answer(id, agent_comments::Shown::Diff, cx),
                    None => this.step_thread(true, cx),
                }
            }))
            .on_action(cx.listener(|this, _: &PreviousThread, _, cx| this.step_thread(false, cx)))
            .on_action(cx.listener(|this, _: &ReplyThread, _, cx| this.reply_focused(cx)))
            .on_action(cx.listener(|this, _: &CommentRequest, _, cx| this.comment_on_request(cx)))
            .on_action(cx.listener(|this, _: &ResolveThread, _, cx| this.resolve_focused(cx)))
            .on_action(cx.listener(|this, _: &DeleteRequestDraft, _, cx| {
                if !this.delete_picked_draft(cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &EditComment, _, cx| {
                // The tool window with the keyboard takes e first: the Agents window's Done (Design round 75 D3).
                if this.zone == zones::Zone::Tool
                    && let Some(id) = this.tool()
                    && this.part_list_key(id, artoo_shell_api::ListKey::Done, cx)
                {
                    return;
                }
                // In the Inbox, e is done with the selected notice (an agent's: later, or resolved).
                if this.inbox && this.zone != zones::Zone::Tool {
                    this.inbox_done(cx)
                } else {
                    this.edit_focused(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &SnoozeRow, window, cx| {
                // Its menu under the pane's head, where the clock is (Design round 73 B1); off the Inbox's list, h is
                // the files' as everywhere.
                if this.inbox && this.at_inbox() && this.zone != zones::Zone::Tool {
                    let at = gpui::point(window.viewport_size().width - px(320.), px(56.));
                    this.snooze_menu(at, cx)
                } else {
                    this.zone_horizontal(false, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleThread, _, cx| this.toggle_focused(cx)))
            .on_action(cx.listener(|this, _: &ReactNote, _, cx| this.react_focused(cx)))
            .on_action(cx.listener(|this, _: &MarkReviewed, _, cx| this.mark_and_advance(cx)))
            .on_action(cx.listener(|this, _: &ToggleBookmark, _, cx| this.toggle_bookmark(cx)))
            .on_action(cx.listener(|this, _: &ShowBookmarks, _, cx| {
                if this.palette_open(cx) {
                    this.close_palette(cx);
                } else if this.shown_diff(cx).is_some() {
                    this.search(palette_lists::BOOKMARKS, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, window, cx| this.ui_zoom_by(1, window, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, window, cx| this.ui_zoom_by(-1, window, cx)))
            .on_action(
                cx.listener(|this, _: &ZoomReset, window, cx| this.set_ui_zoom(100, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowWhole, window, cx| this.show_whole(window, cx)))
            .on_action(cx.listener(|this, _: &ShowStructure, _, cx| {
                if this.palette_open(cx) {
                    this.close_palette(cx);
                } else if this.shown_diff(cx).is_some() {
                    this.search(palette_lists::STRUCTURE, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenRecent, _, cx| {
                if this.palette_open(cx) {
                    this.close_palette(cx);
                } else {
                    this.search(palette_lists::RECENT, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleAnnotate, _, cx| this.toggle_annotate(cx)))
            .on_action(cx.listener(|this, _: &FindInFiles, _, cx| this.search_repository(cx)))
            .on_action(cx.listener(|this, _: &GoToName, _, cx| this.go_to_name(cx)))
            .on_action(cx.listener(|this, _: &GoToLine, _, cx| this.go_to_line(cx)))
            .on_action(cx.listener(|this, _: &ToggleReviewed, _, cx| this.toggle_reviewed(cx)))
            .on_action(cx.listener(|this, _: &ShowOverview, _, cx| {
                this.show_section(nav::Section::Overview, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowCommits, _, cx| {
                this.show_section(nav::Section::Commits, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowChanges, _, cx| {
                this.show_section(nav::Section::Changes, cx)
            }))
            .on_action(cx.listener(|this, _: &NextSection, _, cx| this.step_section(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousSection, _, cx| this.step_section(false, cx)))
            .on_action(Self::tab_key(
                |this, _: &NextOpenItem, _, cx| this.step_open_item(true, cx),
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &PreviousOpenItem, _, cx| this.step_open_item(false, cx),
                cx,
            ))
            .on_action(cx.listener(|this, _: &FoldMenu, _, cx| this.toggle_menu(cx)))
            .on_action(
                cx.listener(|this, _: &NextZone, window, cx| this.step_zone(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PreviousZone, window, cx| this.step_zone(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &Activate, _, cx| this.activate(cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.page(true, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.page(false, cx)))
            .on_action(cx.listener(|this, _: &DiffStart, _, cx| this.diff_edge(false, cx)))
            .on_action(cx.listener(|this, _: &DiffEnd, _, cx| this.diff_edge(true, cx)))
            // ⌃1, the branch quick switch: search everywhere on its Branches (#72).
            .on_action(cx.listener(|this, _: &SwitchBranch, _, cx| {
                if this.root.is_some() {
                    this.search(artoo_branches_api::SEARCH, cx)
                }
            }))
            // ⌃2 ⌃3: a section of the side panel; narrow, its drawer opens there (#80).
            .on_action(cx.listener(|this, _: &FocusCommits, _, cx| {
                this.focus_panel(zones::Zone::Commits, cx)
            }))
            .on_action(
                cx.listener(|this, _: &FocusFiles, _, cx| this.focus_panel(zones::Zone::Files, cx)),
            )
            .on_action(
                cx.listener(|this, _: &FocusDiffZone, _, cx| this.set_zone(zones::Zone::Diff, cx)),
            )
            .on_action(Self::tab_key(
                |this, _: &NewTab, _, cx| this.search(palette_lists::PROJECTS, cx),
                cx,
            ))
            .on_action(cx.listener(|this, _: &CloseItem, _, cx| this.close_shown(cx)))
            .on_action(cx.listener(|this, _: &CloseAllPages, _, cx| this.close_pages(false, cx)))
            .on_action(Self::tab_key(
                |this, _: &CloseTab, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| {
                        let active = s.active_ix();
                        s.close(active, window, cx)
                    })
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &ReopenTab, window, cx| {
                    // Whichever was closed last: a page of this tab (⌘W), else a project's tab (⇧⌘W).
                    let tab_at = (this.shell.as_ref().and_then(gpui::WeakEntity::upgrade))
                        .and_then(|s| s.read(cx).closed_at());
                    if !this.reopen_page(tab_at, cx) {
                        this.with_shell(window, cx, |s, window, cx| s.reopen(window, cx))
                    }
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &NextTab, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.step(true, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &PreviousTab, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.step(false, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab1, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(0, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab2, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(1, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab3, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(2, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab4, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(3, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab5, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(4, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab6, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(5, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab7, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(6, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab8, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(7, window, cx))
                },
                cx,
            ))
            .on_action(Self::tab_key(
                |this, _: &Tab9, window, cx| {
                    this.with_shell(window, cx, |s, window, cx| s.select(8, window, cx))
                },
                cx,
            ))
            .on_action(cx.listener(Self::open_palette_action))
            .on_action(
                cx.listener(|this, _: &SearchFiles, _, cx| this.search(artoo_code_api::SEARCH, cx)),
            )
            .on_action(cx.listener(|this, _: &SearchCommits, _, cx| {
                this.search(artoo_branches_api::SEARCH_COMMITS, cx)
            }))
            .on_action(
                cx.listener(|this, copy: &artoo_shell_api::links::CopyLinkOf, _, cx| {
                    this.copy_link_of(&copy.address, cx);
                }),
            )
            .on_action(cx.listener(Self::open_link_in_browser_action))
            .on_action(cx.listener(Self::copy_focused_link_action))
            .on_action(cx.listener(Self::link_menu_action))
            .on_action(
                cx.listener(|this, show: &artoo_shell_api::links::ShowLinkMenu, _, cx| {
                    this.link_menu(&show.address, show.at, cx);
                }),
            )
            .on_action(cx.listener(|this, _: &SearchBranches, _, cx| {
                this.search(artoo_branches_api::SEARCH, cx)
            }))
            .on_action(cx.listener(|this, _: &SearchRequests, _, cx| {
                this.search(artoo_requests_api::SEARCH, cx)
            }))
            .on_action(cx.listener(|this, _: &MarkReady, _, cx| {
                if !this.mark_ready_here(cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &PinPage, _, cx| this.pin_shown(cx)))
            .on_action(cx.listener(|this, _: &MoveRowUp, _, cx| {
                if !this.step_row(true, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveRowDown, _, cx| {
                if !this.step_row(false, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &SearchActions, _, cx| {
                this.search(artoo_shell_api::search::ACTIONS, cx)
            }))
            .on_action(cx.listener(Self::compare_action))
            .on_action(cx.listener(Self::copy_link_action))
            .on_action(cx.listener(Self::copy_artoo_link_action))
            .on_action(cx.listener(Self::open_toast_action))
            .on_action(cx.listener(Self::undo_toast_action))
            .capture_any_mouse_down(|_, _, _| artoo_ui_kit::menu::pressed())
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .on_action(cx.listener(Self::pin_tab_action))
            .on_action(cx.listener(Self::palette_up))
            .on_action(cx.listener(Self::palette_down))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.recording.is_some() {
                    return this.record_key(event, cx);
                }
                this.find_key(event, window, cx)
            }))
            .on_action(cx.listener(Self::toggle_wrap))
            .on_action(cx.listener(Self::toggle_full_context))
            .on_action(cx.listener(Self::toggle_comments))
            .on_action(cx.listener(Self::toggle_whitespace))
            .on_action(cx.listener(Self::toggle_one_file))
            .on_action(
                cx.listener(|this, _: &TryKeys, window, cx| this.try_tour(Kind::Keys, window, cx)),
            )
            .on_action(cx.listener(|this, _: &TryReview, window, cx| {
                this.try_tour(Kind::Review, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &TryAgent, window, cx| {
                    this.try_tour(Kind::Agent, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &TryNext, window, cx| this.try_tour(Kind::Next, window, cx)),
            )
            .on_action(cx.listener(|this, _: &TrySearch, window, cx| {
                this.try_tour(Kind::Search, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &TryPaste, window, cx| {
                    this.try_tour(Kind::Paste, window, cx)
                }),
            )
            .on_action(cx.listener(Self::toggle_expand_all_action))
            .on_action(cx.listener(Self::toggle_rich_comments_action))
            .on_action(cx.listener(|this, _: &LeaveRequest, _, cx| this.leave_request(cx)))
            .on_action(cx.listener(|this, _: &ToggleAllReviewed, _, cx| {
                // ⌥⇧V marks the diff on screen alone (#252).
                if this.diff_on_screen(cx) {
                    this.toggle_all_reviewed(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &NextRequest, _, cx| this.step_request(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousRequest, _, cx| this.step_request(false, cx)))
            .on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() {
                    this.request_open(path.clone(), None, cx);
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                // The pointer drives again: the keys' focus ring goes.
                if artoo_ui_kit::focus::pointer_moved() {
                    cx.notify();
                }
                this.mention_pointer(event.position, cx);
                this.drag_move(event, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.rv().set_selecting(false, cx);
                    this.end_drag(cx)
                }),
            )
            .when_some(self.drag, |s, drag| s.cursor(drag.cursor()))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::base())
            .text_color(theme::text())
            .font_family(theme::ui_font())
            .text_size(px(13.))
            .child(match &host {
                Some(host) => host.update(cx, |host, cx| {
                    host.render_title_bar(path, path_at, cx).into_any_element()
                }),
                None => self.render_title_bar(path, path_at, cx).into_any_element(),
            })
            .children(self.render_toasts(cx))
            .child(match self.root {
                _ if self.settings_open => self.render_settings(cx).into_any_element(),
                // A foot's page (Plugins) beside the welcome's menu, as a project's beside its menu.
                None if self.welcome_foot.is_some() => frame::body(
                    frame::Body {
                        spaces: Some(self.render_welcome_menu(cx)),
                        page: self.render_page_row(page_bar, None, cx),
                        stripe_gap: None,
                        stripe: None,
                        zen: false,
                        zen_moving: false,
                    },
                    cx,
                ),
                None => self.render_welcome(cx).into_any_element(),
                Some(_) => frame::body(
                    frame::Body {
                        spaces: match &host {
                            Some(host) => {
                                let (me, lent) = (cx.entity_id(), self.lend_rows(cx));
                                host.update(cx, |host, cx| {
                                    *host.lent.borrow_mut() = Some((me, lent));
                                    let spaces =
                                        host.render_spaces(cx).map(IntoElement::into_any_element);
                                    host.render_menu_column(spaces, cx)
                                })
                            }
                            None => {
                                let spaces =
                                    self.render_spaces(cx).map(IntoElement::into_any_element);
                                self.render_menu_column(spaces, cx)
                            }
                        },
                        page: {
                            let foot = self.render_link_foot(window, cx);
                            self.render_page_row(page_bar, foot, cx)
                        },
                        // Every page has its stripe now, the Inbox's too (The Design's 211): no gap stands in for it.
                        stripe_gap: None,
                        stripe: self.render_stripe(cx).map(IntoElement::into_any_element),
                        zen: self.zen.is_some(),
                        zen_moving: self.motion.recent("zen"),
                    },
                    cx,
                ),
            })
            // The pointer's every move, before the links drawn hear it.
            .child(artoo_ui_kit::marked::watch())
            // Over everything, the toasts too.
            .children(
                self.ctx_menu
                    .read(cx)
                    .shows()
                    .then(|| gpui::deferred(self.ctx_menu.clone()).with_priority(3)),
            )
            // The menu drawn for the host is its: so is the menu its right click opens.
            .children(host.as_ref().and_then(|host| {
                let menu = host.read(cx).ctx_menu.clone();
                menu.read(cx)
                    .shows()
                    .then(|| gpui::deferred(menu).with_priority(3))
            }))
            // A key said a moment after the mouse did what it does (#193), over the page.
            .children(artoo_ui_kit::keys::hint())
            // ⌘ marking a link says where it goes, under it: no card over that (Design round 85, A1).
            .children(
                artoo_ui_kit::marked::address(window)
                    .is_none()
                    .then(|| self.render_mention_card(cx))
                    .flatten(),
            )
            .children(self.render_whole(cx))
            .children(
                // Never over another page: a line gone from under the pointer says no hover's end.
                self.diff_on_screen(cx)
                    .then(|| self.rv().render_blame_tip(cx))
                    .flatten(),
            )
            .children(self.render_open_ask(cx))
            .children(self.render_label_card(cx))
            .children(self.render_push_over(cx))
            .children(self.overlay_view())
            .children(self.render_merge_card(cx))
            .children(self.render_shortcuts(cx))
            .children(self.render_palette(cx))
            // Over ⌘K too: one of the tours is of it.
            .children(self.tour_layer(window, cx))
            // Set up, a dialog over Welcome or the page (Design round 73 B3).
            .children(self.setup_open(cx).then(|| self.render_setup(cx)))
    }
}
