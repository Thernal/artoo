//! The page bar (#71): one 44 px line over every page — the path ending in the item's id, each
//! part above it a way up, no ‹ before it (two fingers and ⌘[ go back); the
//! page's view switch; its actions and one primary action. Nothing else: the item's facts are the
//! first block of its content. A request's bar carries the public orange along its top.

use super::nav::Page;
use super::spaces::{BRANCHES, CODE, INBOX, REQUESTS, Space};
use super::{Workspace, px, theme, words};
use artoo_core::route::{Place, Route};
use artoo_requests_api::{RequestRoute, Stand};
use artoo_shell_api::bar::BarAction;
use artoo_shell_api::{MenuItem, NameHover, PagePath, PathUp, bar};
use artoo_ui_kit::icons;
use artoo_ui_kit::marked::Marked;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, Pixels, Point, WeakEntity, Window, div,
    prelude::*,
};
use std::rc::Rc;

impl Workspace {
    /// The two headers' parts of the page on screen (Design round 66, A1): its path, where you are, for the window's
    /// header, and its own header over it, its tabs and actions — None when it has neither, and in zen, which has
    /// its own line.
    pub(super) fn render_bars(
        &self,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Option<AnyElement>) {
        // Zen takes them away, folding the page's up as it does the sides.
        if self.zen.is_some() && !self.motion.recent("zen") {
            return (None, None);
        }
        let space = self.nav.space;
        let page = self.shown_page();
        // A plugin's space says what its bar holds (`Pages::bar`).
        let mut parts = self.pages_bar(space, cx).unwrap_or_default();
        let PagePath {
            lead,
            up: path,
            name,
            mono,
            hover,
            count,
            title: called,
        } = match parts.path.take() {
            Some(path) => path,
            None => self.path_of(space, cx),
        };
        // A new merge request is a page of its own under Branches: its crumb, its totals, Cancel as an ×, Create.
        let writing = self.requests_api().and_then(|r| r.create_bar(cx));
        let (path, name, mono, hover, called, count, lead) = if let Some(bar) = &writing {
            // Branches, the branch it merges from, New merge request (Design round 71).
            let mut from = PathUp::new(bar.source.clone(), None);
            from.mono = true;
            (
                vec![PathUp::new("Branches", None), from],
                "New merge request".to_owned(),
                false,
                None,
                None,
                None,
                None,
            )
        } else {
            (path, name, mono, hover, called, count, lead)
        };
        // A request's page: the title is its Overview's head and its own line over its Changes, the bar keeps the
        // number (#212) — from the first frame, so the bar stands as it will while the page is read.
        let called = called.filter(|_| match page {
            Some(Page::Request(_)) => false,
            Some(Page::RequestVersions(..)) => !self.on_request_changes(cx),
            _ => true,
        });
        // Narrow, the path keeps its crumbs, cut to their room. No ‹ before it at
        // any width (the owner, 2026-12-20): two fingers and ⌘[ go back, esc one level up.
        // A space the project lacks git or a remote for is its name alone; its middle says what is missing (#210).
        let lacking = self.missing_page(space, cx).is_some();
        // A root's name stands alone: the Inbox's unread are its first row (Design round 73 A1), Branches' counts are
        // its tabs' (Design round 89, A2).
        let count = count.filter(|_| !lacking);
        let links: Vec<Option<Route>> = path.iter().map(|c| c.to.clone()).collect();
        let crumbs = path
            .into_iter()
            .map(|crumb| bar::Crumb {
                link: true,
                label: crumb.label,
                mono: crumb.mono,
            })
            .collect();
        // Another page's left is another width (#186).
        self.bar_room
            .page(format!("{}|{}|{name}", space.id(), links.len()));
        let host = Rc::new(BarGlue {
            tab: cx.weak_entity(),
            space,
            links,
            more: self.page_more.clone(),
        });
        // Pin to every project, or Unpin, in ⋯ (Design round 49).
        // Not while a request is written: there is no page to pin yet, and Design's bar has no ⋯ there.
        let written = writing.is_some();
        let pin_row = self.pin_bar_row(cx).filter(|_| !written);
        let actions = if let Some(writing) = writing {
            self.create_actions(writing, cx)
        } else if lacking {
            Vec::new()
        } else {
            let mut actions = self.actions_of(space, page.as_ref(), cx);
            if let Some(placeholder) = parts.filter {
                if !parts.filter_on_keys
                    || self.field == Some(super::Field::Branches)
                    || !self.bfilter.is_empty()
                {
                    actions.push(self.filter_action(placeholder, cx));
                } else {
                    // Its glyph standing for it until ⌘F or a click opens it (The Design's board bar, 165).
                    actions.push(artoo_shell_api::bar::BarAction::new(
                        "filter",
                        self.filter_glyph(placeholder, cx),
                    ));
                }
            }
            actions.append(&mut parts.actions);
            actions
        };
        // A Code page's ⋯ holds its path's rows (The Design's 109).
        let more_shown = !parts.more.is_empty()
            || pin_row.is_some()
            || matches!(page, Some(Page::File(_) | Page::Folder(_)));
        let mut more = self.more_of(page.as_ref(), cx);
        more.append(&mut parts.more);
        more.extend(pin_row);
        // A merge request's bar as it is set (Design round 67, D1, D3).
        let (actions, more) = match &page {
            Some(Page::Request(_)) if !written && !lacking => self.customize_bar(actions, more, cx),
            _ => (actions, more),
        };
        let path = (self.zen.is_none()).then(|| {
            bar::page_path(
                bar::BarPath {
                    // A pinned page shown for another tab: its project's mark and name first (The
                    // Design's 15 and 20, `.cr.cproj`: a 16 px mark, 6 from the name).
                    mark: (self.root.as_ref())
                        .filter(|_| self.host_tab.is_some())
                        .map(|root| {
                            let name = crate::labels::project_name(root);
                            let mark = div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(artoo_shell_api::marks::of(root).draw(16.))
                                .child(name.clone());
                            (
                                mark.into_any_element(),
                                format!("In {name}: its branch and files open there"),
                            )
                        }),
                    project: self.project_crumb(cx).filter(|_| self.host_tab.is_none()),
                    crumbs,
                    title_text: words::say(&name).into_owned(),
                    title: lead_title(
                        lead,
                        title(
                            words::say(&name).into_owned(),
                            called,
                            mono,
                            hover,
                            artoo_shell_api::issues::in_name(cx, &name)
                                .into_iter()
                                .next(),
                            // The request's own page: its number opens in the browser with ⌘, its menu on a right click.
                            match page {
                                Some(Page::Request(iid)) => Some((cx.weak_entity(), iid)),
                                _ => None,
                            },
                        ),
                    ),
                    count,
                    room: self.bar_room.clone(),
                },
                host.clone(),
                cx,
            )
        });
        // A new request's view is its Request · Changes (`create_tabs`); the page under it lends none.
        let view = (self.view_of(space, page.as_ref(), cx))
            .or(parts.view.take().filter(|_| !written))
            .filter(|_| !lacking);
        // A page with no tabs and no actions has no header of its own: its path says it all.
        if view.is_none() && actions.is_empty() && !more_shown {
            return (path, None);
        }
        let bar = bar::page_bar(
            bar::PageBar {
                view,
                actions,
                more_shown,
                more,
                room: self.bar_room.clone(),
                hairline: match &page {
                    _ if space == INBOX => self.requests_api().and_then(|r| r.inbox_hairline(cx)),
                    _ if space != REQUESTS || lacking => None,
                    None => self.requests_api().and_then(|r| r.fresh_hairline(cx)),
                    Some(Page::Request(_)) if !self.on_request_changes(cx) => {
                        self.requests_api().and_then(|r| r.page_hairline(cx))
                    }
                    Some(_) => None,
                },
                list: self.head_in_list(),
                editing: matches!(page, Some(Page::Request(_))) && self.edited().is_some(),
            },
            host,
            cx,
        );
        (path, Some(bar))
    }

    /// Settings' path in the window's header: Settings, then the section open (Design round 66, A4).
    pub(super) fn settings_path(&self, cx: &mut Context<Self>) -> AnyElement {
        // While something is searched for, the page is the search's (Design round 95, S2).
        let section = match self.settings_query.trim().is_empty() {
            false => "Search",
            true => (artoo_shell_api::settings_sections(cx).iter())
                .find(|s| s.id == self.settings_section)
                .map_or("", |s| s.title),
        }
        .to_owned();
        bar::page_path(
            bar::BarPath {
                mark: None,
                project: None,
                crumbs: vec![bar::Crumb {
                    label: "Settings".to_owned(),
                    mono: false,
                    link: false,
                }],
                title: div()
                    .flex_none()
                    .text_color(theme::text())
                    .child(section.clone())
                    .into_any_element(),
                title_text: section,
                count: None,
                room: self.bar_room.clone(),
            },
            Rc::new(Still),
            cx,
        )
    }

    /// What a space's pages put in the bar for the page on screen (`Pages::bar`): a plugin's, the tab's own having none.
    fn pages_bar(&self, space: Space, cx: &mut Context<Self>) -> Option<artoo_shell_api::BarParts> {
        let route = self.nav_page().cloned();
        let bar = self.pages_drawing(space, route.as_ref())?.bar.clone()?;
        bar(route.as_ref(), cx)
    }

    /// The project's name ⌘-clicked (Design round 67, D2): the project and each folder it lives in, up to the disk,
    /// each with where it is, under "Show in Finder"; one picked opens in Finder.
    pub(super) fn folders_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let Some(root) = self.root.clone() else {
            return;
        };
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        let said = |path: &std::path::Path| match &home {
            Some(home) if path == home => "~".to_owned(),
            Some(home) => match path.strip_prefix(home) {
                Ok(rest) => format!("~/{}", rest.display()),
                Err(_) => path.display().to_string(),
            },
            None => path.display().to_string(),
        };
        // The Design's `.wsmenu.proxy`: the project first, by its mark and lit, then each folder up to the disk by its
        // glyph — Home's a house, the disk a drive —; at its foot what a pick does. Its name is not dragged out (gpui
        // drags nothing out of the window): the foot says only Finder.
        let project = crate::labels::project_name(&root);
        let hue = artoo_shell_api::marks::hue_of(Some(&root), &project);
        let folders = root.ancestors().map(|path| {
            let name = match path.file_name() {
                Some(name) => name.to_string_lossy().into_owned(),
                None => "Macintosh HD".to_owned(),
            };
            let open = path.to_path_buf();
            let entry = Entry::new(name, Act::new(move |_, _, cx| cx.open_with_system(&open)))
                .project()
                .under(said(path));
            match () {
                _ if path == root => entry
                    .lead(artoo_ui_kit::menu::Lead::Mark(
                        super::rail::initials(&project).into(),
                        hue,
                    ))
                    .on(),
                _ if Some(path) == home.as_deref() => entry.icon("house"),
                _ if path.parent().is_none() => entry.icon("drive"),
                _ => entry.icon("folder"),
            }
        });
        // Another project from here too (the owner, 2026-12-20): the projects filtered as you type, a path, Browse,
        // as the list of projects' Add a project… and ⌘T open them.
        let open = Entry::new(
            "Open a project…",
            Act::new(|this, _, cx| this.search(super::palette_lists::PROJECTS, cx)),
        )
        .icon("folder-plus")
        .key("⌘T");
        // Said plainly (the owner, 2026-12-19: "lives in" said nothing): what a row does is the menu's title.
        self.open_headed(
            at,
            "Show in Finder",
            vec![folders.collect(), vec![open]],
            // The Design's proxy menu: 252 wide.
            252.,
            cx,
        )
    }

    /// The path above the page on screen, and its name: what its owner's pages say of it (`Pages::path`); a root's
    /// own name, or a page whose owner says nothing.
    fn path_of(&self, space: Space, cx: &mut Context<Self>) -> PagePath {
        let said = self.nav_page().and_then(|route| {
            let pages = self.pages_drawing(space, Some(route))?;
            (pages.path)(route, &self.drawing(cx), cx)
        });
        said.unwrap_or_else(|| PagePath {
            lead: None,
            up: Vec::new(),
            name: space_root(space, cx),
            mono: false,
            hover: None,
            count: None,
            title: None,
        })
    }

    /// The page's view switch: the Inbox's filters, the requests list's, a request's section
    /// tabs (#73).
    fn view_of(
        &self,
        space: Space,
        page: Option<&Page>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(writing) = self.requests_api().and_then(|r| r.create_bar(cx)) {
            return Some(self.create_tabs(&writing, cx).into_any_element());
        }
        match (space, page) {
            (INBOX, _) => Some(self.inbox_filters(cx).into_any_element()),
            (CODE, Some(Page::File(_))) => {
                self.code_revision(cx).map(IntoElement::into_any_element)
            }
            (BRANCHES, None) => self.branch_tabs(cx).map(IntoElement::into_any_element),
            (REQUESTS, None) if self.requests_available(cx) => self
                .request_filters(cx)
                .map(|(tabs, _)| tabs.into_any_element()),
            _ if self.screen() == artoo_shell_api::Screen::Item
                || matches!(page, Some(Page::WorkingTree)) =>
            {
                self.section_tabs(cx).map(IntoElement::into_any_element)
            }
            _ => None,
        }
    }

    /// A file's revision at the head of Code's page (Design round 89): its own last commit and when, then Read only
    /// and at which commit; the commit's title and date, and the file's lines, in their tooltips.
    fn code_revision(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let faint = theme::faint();
        // Artoo's own folder (The Design's 110): where it is, nothing of a revision; a change applies as it is saved,
        // which needs no words here (the owner, 2026-12-21).
        // A file opened alone, outside the project (Settings' settings.txt): its folder the same way, no commit of the
        // project's (the owner, 2026-12-22).
        let alone = match self.shown_page() {
            Some(Page::File(path)) if std::path::Path::new(&path).is_absolute() => {
                std::path::Path::new(&path)
                    .parent()
                    .map(std::path::Path::to_path_buf)
            }
            _ => None,
        };
        if self.own_folder() || alone.is_some() {
            let folder = (alone.as_deref().or(self.root.as_deref()))
                .map(artoo_ui_kit::format::home_relative)?;
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(icons::icon("folder").size(px(13.)).text_color(faint))
                    .child(div().font_family(theme::code_font()).child(folder)),
            );
        }
        let read = self.rv().file_read(cx)?;
        let sep = || div().text_color(faint).child("\u{b7}");
        let read_only = match read.rev {
            Some(_) => format!("Read only at {}", read.at),
            None => "Read only".to_owned(),
        };
        let lines: gpui::SharedString = match read.lines {
            0 => "Read only".into(),
            n => format!(
                "Read only \u{b7} {}",
                artoo_ui_kit::format::plural(n, "line")
            )
            .into(),
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .text_size(px(12.))
                .text_color(theme::muted())
                .children(read.stamp.map(|(id, title, time)| {
                    let tip: gpui::SharedString =
                        format!("{title}\n{}", artoo_ui_kit::hover::full_date(time)).into();
                    div()
                        .id("code-stamp")
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icons::icon("commit").size(px(13.)).text_color(faint))
                        .child(div().font_family(theme::code_font()).child(id))
                        .child(sep())
                        .child(artoo_ui_kit::format::short_ago(time))
                        .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                        .tooltip(move |_, cx| {
                            cx.new(|_| artoo_ui_kit::hover::TipOwned(tip.clone()))
                                .into()
                        })
                }))
                .child(sep())
                .child(
                    div()
                        .id("code-read-only")
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .min_w_0()
                        .child(icons::icon("lock").size(px(12.)).text_color(faint))
                        .child(artoo_ui_kit::hover::cut("code-read-only-at", read_only).min_w_0())
                        .tooltip_show_delay(artoo_ui_kit::hover::LONG)
                        .tooltip(move |_, cx| {
                            cx.new(|_| artoo_ui_kit::hover::TipOwned(lines.clone()))
                                .into()
                        }),
                ),
        )
    }

    /// The page's actions, its primary one last; a list's filter (#72). Each but a filter and the approval has its row
    /// in `⋯`, where it goes when the bar has no room for it (#186).
    fn actions_of(
        &self,
        space: Space,
        page: Option<&Page>,
        cx: &mut Context<Self>,
    ) -> Vec<BarAction> {
        let tab = cx.weak_entity();
        let mut out = Vec::new();
        // The working tree's own: Stash, every change put away with Undo in its toast (the owner, 2026-12-13).
        // Only while there is something to put away.
        let changed = (self.shown_diff(cx)).is_some_and(|d| {
            let own = matches!(d.header, super::Header::WorkingTree { since: None, .. });
            own && !d.files.is_empty()
        });
        if matches!(page, Some(Page::WorkingTree)) && changed {
            out.push(
                BarAction::new(
                    "stash",
                    self.bar_action("bar-stash", "archive", "Stash", "")
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.stash_changes(cx)),
                        ),
                )
                .folds(MenuItem::new(
                    "Stash",
                    on_tab(&tab, |this, cx| this.stash_changes(cx)),
                )),
            );
        }
        if matches!(page, Some(Page::WorkingTree)) {
            out.extend(self.stashes_action(&tab, cx));
            out.extend(self.pull_action(None, &tab, cx));
        }
        // The Working tree of the branch checked out is its page (#209): its request's way there too.
        let checked_out = matches!(page, Some(Page::WorkingTree))
            .then(|| self.branches().and_then(|b| b.checked_out(cx)))
            .flatten()
            .map(Page::Branch);
        let page = checked_out.as_ref().or(page);
        match (space, page) {
            (REQUESTS, None) if self.requests_available(cx) => {
                // How current the list is, at the head's free right side.
                // With no room (the list's head), it steps aside: nothing in its short form.
                if let Some(slot) = self.requests_api().and_then(|r| r.fresh_slot(cx)) {
                    out.push(BarAction::new("fresh", slot).short(gpui::div()));
                }
                out.push(self.filter_action("Filter", cx))
            }
            (BRANCHES, None) => out.push(self.filter_action("Filter branches", cx)),
            // The Inbox's Filter, as a list's (#197); Mark all read while anything is new.
            (INBOX, _) => {
                // How current the Inbox is, at the head's free right side.
                let this = tab.clone();
                let retry: std::rc::Rc<dyn Fn(&mut gpui::App)> = std::rc::Rc::new(move |cx| {
                    this.update(cx, |this, cx| this.reload(cx)).ok();
                });
                if let Some(slot) = self.requests_api().and_then(|r| r.inbox_slot(retry, cx)) {
                    out.push(BarAction::new("fresh", slot).short(gpui::div()));
                }
                // Filter and Display at the head's right end (Design round 73 A1).
                if let Some(tools) = self.requests_api().and_then(|r| r.inbox_tools(cx)) {
                    out.push(BarAction::new("inbox-tools", tools));
                }
                // Read all is the list's first row now, the bar's ✓✓ gone (Design round 73 A1). Filter shows only
                // once ⌘F asks for it, or while it holds words: Design's head has its tabs, Filter and Display alone.
                if self.field == Some(super::Field::Branches) || !self.bfilter.is_empty() {
                    out.push(self.filter_action("Filter", cx));
                }
            }

            // The file or the project's folder in the app it belongs to, named (#78); a binary file's is its page's
            // own button (The Design's 115).
            (CODE, Some(Page::File(_))) if matches!(self.rv().file_binary(cx), Some(Some(_))) => {}
            // Artoo's own folder: Open Settings, the page these settings are made on (The Design's 110).
            (CODE, _) if self.own_folder() => {
                out.push(BarAction::new(
                    "open-settings",
                    artoo_ui_kit::components::button_with(
                        "bar-open-settings",
                        artoo_ui_kit::components::Kind::Outlined,
                        artoo_ui_kit::components::Size::Bar,
                        None,
                        "Open Settings",
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_settings(cx))),
                ));
            }
            (CODE, _) => out.extend(self.open_in_action(&tab, cx)),
            // main has nothing to propose: a quiet Compare… in place of Create merge request (#208).
            (BRANCHES, Some(Page::Branch(refname)))
                if self.branches().is_some_and(|b| b.main_line(refname, cx)) =>
            {
                out.extend(self.pull_action(Some(refname), &tab, cx));
                out.extend(self.push_action(refname, true, &tab, cx));
                out.push(
                    BarAction::new(
                        "compare",
                        self.bar_action("bar-compare", "branch", "Compare…", "⌥⌘C")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.search(artoo_branches_api::COMPARE, cx)
                            })),
                    )
                    .folds(
                        MenuItem::new(
                            "Compare…",
                            on_tab(&tab, |this, cx| {
                                this.search(artoo_branches_api::COMPARE, cx)
                            }),
                        )
                        .key("⌥⌘C"),
                    ),
                );
            }
            // A comparison: Swap the sides and Change the range in the bar, not in the page's row (#149).
            (BRANCHES, Some(Page::Compare(base, head, since))) => {
                // A stash looked at: brought back from here, no sides to swap.
                if let Some(bring) = self.stash_action(&head.0, &tab, cx) {
                    out.extend(bring);
                    return out;
                }
                let (base, head, since) = (base.clone(), head.clone(), *since);
                out.push(
                    BarAction::new(
                        "swap",
                        {
                            use super::hover::Hover;
                            use artoo_ui_kit::components::{Size, icon_button};
                            icon_button("bar-swap", "arrow-left-right", Size::Bar)
                                .tip("Swap the sides")
                        }
                        .on_click({
                            let (base, head) = (base.clone(), head.clone());
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.run_compare(head.clone(), base.clone(), since, None, cx)
                            })
                        }),
                    )
                    .folds(MenuItem::new(
                        "Swap the sides",
                        on_tab(&tab, move |this, cx| {
                            this.run_compare(head.clone(), base.clone(), since, None, cx)
                        }),
                    )),
                );
                out.push(
                    BarAction::new(
                        "range",
                        // Its words alone, as Design's comparison bar (`Change the range`, no glyph).
                        self.bar_action("bar-range", "pencil", "Change the range", "")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.search(artoo_branches_api::COMPARE, cx)
                            })),
                    )
                    .folds(MenuItem::new(
                        "Change the range",
                        on_tab(&tab, |this, cx| {
                            this.search(artoo_branches_api::COMPARE, cx)
                        }),
                    )),
                );
            }
            (BRANCHES, Some(Page::Branch(refname))) => {
                let ix = self
                    .branch_list(cx)
                    .iter()
                    .position(|b| &b.refname == refname);
                let request = ix.and_then(|ix| self.request_of_branch(ix, cx).map(|m| m.iid));
                // With no request yet Create is the one filled: it pushes too.
                let fills = request.is_some() || !self.requests_available(cx);
                out.extend(self.pull_action(Some(refname), &tab, cx));
                out.extend(self.push_action(refname, fills, &tab, cx));
                match request {
                    // Its request has a page of its own: the way there.
                    Some(iid) => {
                        let label = words::number(iid);
                        out.push(
                            BarAction::new(
                                "request",
                                self.bar_action("bar-request", "pull-request", &label, "")
                                    .when(!self.compact(), |s| {
                                        s.child(
                                            super::icons::icon("chevron-right")
                                                .size(px(14.))
                                                .text_color(theme::muted()),
                                        )
                                    })
                                    .link_mark("bar-request", artoo_ui_kit::marked::request(iid))
                                    // ⌘/Ctrl-click: the browser; right-click: the request's menu.
                                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                                        this.open_request_or_browser(
                                            iid,
                                            e.modifiers().secondary(),
                                            cx,
                                        )
                                    }))
                                    .on_mouse_down(
                                        gpui::MouseButton::Right,
                                        cx.listener(
                                            move |this, e: &gpui::MouseDownEvent, _, cx| {
                                                this.request_context(iid, e.position, cx)
                                            },
                                        ),
                                    ),
                            )
                            .folds(MenuItem::new(
                                label,
                                on_tab(&tab, move |this, cx| this.open_request(iid, cx)),
                            )),
                        )
                    }
                    // Not while one is being written: its own Create is the primary then.
                    None if self.requests_available(cx) && !self.creating(cx) => out.push(
                        BarAction::new(
                            "create",
                            // Its key in its tooltip: a cap earns a button only for a key that repeats (#193).
                            {
                                use super::hover::Hover;
                                bar_button("bar-create", "Create merge request", "", true)
                                    .tip(words::say("Create merge request  ⇧⌘M").into_owned())
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.open_create(ix, cx)
                                    }))
                            },
                        )
                        .folds(
                            MenuItem::new(
                                "Create merge request",
                                on_tab(&tab, move |this, cx| this.open_create(ix, cx)),
                            )
                            .key("⇧⌘M"),
                        ),
                    ),
                    None => {}
                }
            }
            (BRANCHES, Some(page @ (Page::BranchCommit(..) | Page::BranchCommits(..)))) => {
                // A commit on a branch, or a run of them: made again on another by GitLab (Design rounds 89, B1, and
                // 72, B1).
                if let Some((commits, _)) = self.pickable(cx) {
                    use super::hover::Hover;
                    let pick = |this: &mut Self, cx: &mut Context<Self>| {
                        this.search(super::palette_lists::CHERRY_PICK, cx)
                    };
                    let (label, tip) = match commits.len() {
                        1 => (
                            "Cherry-pick…".to_owned(),
                            "Cherry-pick this commit onto a branch",
                        ),
                        n => (
                            format!("Cherry-pick {n}…"),
                            "Cherry-pick these commits onto a branch",
                        ),
                    };
                    out.push(
                        BarAction::new(
                            "cherry-pick-commit",
                            bar_button("bar-cherry-pick-commit", &label, "", false)
                                .tip(tip)
                                .on_click(
                                    cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, cx)),
                                ),
                        )
                        .folds(MenuItem::new(label, on_tab(&tab, pick))),
                    );
                }
                if let Page::BranchCommit(_, commit) = page {
                    let overview = self.branches().is_some_and(|b| b.commit_overview(cx));
                    out.extend(self.commit_icon(*commit, overview));
                }
            }
            (REQUESTS, Some(Page::RequestCommit(_, commit))) => {
                out.extend(self.commit_icon(*commit, true));
            }
            // Its own page has them from the first frame, while its diff is still read (round 41).
            (REQUESTS, Some(Page::Request(_) | Page::RequestVersions(..)))
                if self.on_request_changes(cx) || self.on_request_page(cx) =>
            {
                let pending = self.request_drafts(cx).len();
                let label = match pending {
                    0 => "Submit review".to_owned(),
                    n => format!("Submit review · {n}"),
                };
                // Its key in its tooltip (#188); its icon alone when the bar has no room for its label (#187).
                let tip = format!("{}  ⇧⌘↵", words::say(&label));
                // A request that is over takes no review (Design rounds 46 and 95, R3); one merged on the page keeps
                // it until read again.
                let over = (self.current_request(cx))
                    .and_then(|iid| self.find_request(iid, cx))
                    .is_some_and(|m| m.state != crate::mr::MrState::Opened)
                    && !self.requests_api().is_some_and(|r| r.merged_on_page(cx));
                if !over {
                    out.push(
                        BarAction::new("submit", {
                            use super::hover::Hover;
                            let button =
                                artoo_ui_kit::controls::bar_button("bar-submit", &label, "", false);
                            // While it merges, a review waits (Design round 95, R4).
                            match self.requests_api().is_some_and(|r| r.merges_now(cx)) {
                                true => artoo_ui_kit::components::off(button),
                                false => button.tip(tip.clone()).on_click(
                                    cx.listener(|this, _: &ClickEvent, _, cx| this.open_submit(cx)),
                                ),
                            }
                        })
                        .short(bar_icon("bar-submit", "send", tip).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.open_submit(cx)),
                        ))
                        .folds(
                            MenuItem::new(label, on_tab(&tab, |this, cx| this.open_submit(cx)))
                                .key("⇧⌘↵"),
                        )
                        .fold_order(4),
                    );
                }
                // A merged or closed one says so where its approval would be (#114).
                let state = self
                    .current_request(cx)
                    .and_then(|iid| self.find_request(iid, cx))
                    .map(|m| m.state)
                    .unwrap_or_default();
                // How current the page is, before its actions (round 41); a narrow window has no room for it.
                if !self.compact()
                    && let Some(slot) = self.requests_api().and_then(|r| r.page_slot(cx))
                {
                    out.insert(0, BarAction::new("fresh", slot));
                }
                let merged = self.requests_api().is_some_and(|r| r.merged_on_page(cx));
                if (state == crate::mr::MrState::Opened || merged)
                    && let Some(requests) = self.requests_api()
                {
                    // The approval is the request's state: it never folds; short, its key goes to its tooltip.
                    let short = requests.approval_chip(true, cx);
                    out.extend((requests.approval_chip(false, cx)).map(|chip| {
                        let action = BarAction::new("approval", chip);
                        match short {
                            Some(short) => action.short(short),
                            None => action,
                        }
                    }));
                    let stand = requests.merge_stand(cx);
                    out.extend(
                        (requests.merge_control(self.on_github(), cx)).map(|control| {
                            // Where it stands is where its menu hangs from.
                            let control = div()
                                .relative()
                                .flex_none()
                                .flex()
                                .child(control)
                                .child(self.placed.mark("merge"));
                            // Merge folds first (#188).
                            let action = BarAction::new("merge", control).fold_order(1);
                            match merge_row(stand, &tab) {
                                Some(row) => action.folds(row),
                                None => action,
                            }
                        }),
                    );
                }
                // A closed one's state is its page's pill; what it has to do is Reopen (Design round 95, R3).
                if state == crate::mr::MrState::Closed {
                    out.push(BarAction::new(
                        "reopen",
                        artoo_ui_kit::controls::bar_button("bar-reopen", "Reopen", "", false)
                            .when(self.saving_edit.is_some(), |s| s.opacity(0.5))
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.reopen_request(cx)),
                            ),
                    ));
                }
                // A merged one's state is its page's chip; its bar is Revert and Cherry-pick… (Design round 46, M4).
                if state != crate::mr::MrState::Opened && !merged {
                    // Its page on the host, where Merge would stand.
                    let url = (self.current_request(cx)).and_then(|iid| self.request_url(iid, cx));
                    if let Some(url) = url {
                        let tip = format!(
                            "Open in {}",
                            if self.on_github() { "GitHub" } else { "GitLab" }
                        );
                        out.push(BarAction::new(
                            "host",
                            bar_icon("bar-host", "external", tip)
                                .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&url)),
                        ));
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// The bar of a new merge request being written: Cancel, then Create (#190: with nothing to merge it says so and
    /// is not a button); Request · Changes are its tabs (`create_tabs`).
    fn create_actions(
        &self,
        writing: artoo_requests_api::CreateBar,
        cx: &mut Context<Self>,
    ) -> Vec<BarAction> {
        use super::hover::Hover;
        // Cancel a button (the owner, 2026-12-20: no words alone as buttons): the commits and the files are the tabs' and the form's.
        let close = artoo_ui_kit::components::button_with(
            "create-cancel",
            artoo_ui_kit::components::Kind::Outlined,
            artoo_ui_kit::components::Size::Bar,
            None,
            "Cancel",
        )
        .tip("esc")
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            if let Some(requests) = this.requests_api() {
                requests.close_create(cx);
            }
            cx.notify();
        }));
        let go = if writing.nothing {
            div()
                .id("create-go")
                .flex_none()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(super::ROW_RADIUS))
                .border_1()
                .border_color(theme::island_border())
                .text_size(px(13.))
                .text_color(theme::faint())
                .child(super::words::say(&writing.go).into_owned())
        } else {
            bar_button("create-go", &writing.go, "⌘↵", true)
                .when(writing.blocked, |s| s.opacity(0.45))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit_create(cx)))
        };
        let mut out = vec![BarAction::new("create-cancel", close)];
        // The branch has a request: Open stands beside it, on the page (Design round 95, R6).
        if !writing.exists {
            out.push(BarAction::new("create-go", go));
        }
        out
    }

    /// A new request's tabs, `Request · Changes 3` (Design round 71): the form, or the pair's changes with the form
    /// kept, an accent dot on Request saying so.
    fn create_tabs(
        &self,
        writing: &artoo_requests_api::CreateBar,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        use super::hover::Hover;
        let files = (self.shown_diff(cx))
            .filter(|d| matches!(d.header, artoo_review_api::diff::Header::Compare { .. }))
            .map(|d| d.files.len());
        let on = writing.changes;
        let set = |changes: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(requests) = this.requests_api() {
                    requests.set_create_changes(changes, cx);
                }
                cx.notify();
            })
        };
        artoo_ui_kit::components::tabs()
            .child(
                artoo_ui_kit::components::tab("create-request", !on)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child("Request")
                    // The form is kept while its changes are read (Design round 87, E2).
                    .when(on, |s| {
                        s.child(div().size(px(6.)).rounded_full().bg(theme::accent()))
                    })
                    .tip(if on {
                        "Your title and description are kept here until you create it  ⌃⇥"
                    } else {
                        "⌃⇥"
                    })
                    .on_click(set(false)),
            )
            .child(
                artoo_ui_kit::components::tab("create-changes", on)
                    .child(artoo_ui_kit::components::tab_words("Changes", files))
                    .tip("⌃⇥")
                    .on_click(set(true)),
            )
    }

    /// The tab's project is Artoo's own folder, opened from About's settings.txt (The Design's 110).
    pub(super) fn own_folder(&self) -> bool {
        self.plain && self.root.is_some() && self.root == artoo_core::platform::data_dir()
    }

    /// Open in, and its row in `⋯`.
    fn open_in_action(&self, tab: &WeakEntity<Self>, cx: &mut Context<Self>) -> Option<BarAction> {
        let label = (self.open_target(cx))
            .and_then(|(path, _)| self.open_app(&path, cx))
            .map_or("Open in…".to_owned(), |app| {
                format!("Open in {}", app.name())
            });
        let button = self.open_in_button(cx)?;
        Some(
            BarAction::new("open-in", button)
                .folds(MenuItem::new(label, on_tab(tab, |this, cx| this.open_in(cx))).key("⌥⌘O")),
        )
    }

    /// The rows only `⋯` holds, after the actions folded into it: a request's page on its host and its link (#186).
    /// ⋯'s Pin to every project for the open page on screen, or Unpin when it is pinned (Design round 49).
    /// A file's or a folder's ⋯ in Code (The Design's 109): its path copied, it shown in Finder.
    fn code_more(&self, path: &str) -> Vec<MenuItem> {
        let text = path.to_owned();
        let mut out = vec![MenuItem::new("Copy path", move |_, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()))
        })];
        out.extend(self.root.as_ref().map(|root| {
            let full = root.join(path);
            MenuItem::new(artoo_ui_kit::controls::REVEAL, move |_, cx| {
                cx.reveal_path(&full)
            })
        }));
        out
    }

    fn pin_bar_row(&self, cx: &mut Context<Self>) -> Option<MenuItem> {
        let root = self.root.clone()?;
        let item = self.nav_page().and_then(|p| self.item_of(p))?;
        self.nav.opened(&item)?;
        let tab = cx.weak_entity();
        Some(if self.nav.pinned.contains(&item) {
            let key = super::pinned::key(&root, &item);
            MenuItem::new("Unpin", on_tab(&tab, move |this, cx| this.unpin(&key, cx))).icon("pin")
        } else {
            MenuItem::new(
                "Pin to every project",
                on_tab(&tab, move |this, cx| this.pin_page(&item, cx)),
            )
            .icon("pin")
        })
    }

    /// Mark as unviewed in the page's `⋯`, a request's or a branch's.
    fn unview_row(&self, page: &Page, cx: &mut Context<Self>) -> Option<MenuItem> {
        let (tab, of) = (cx.weak_entity(), page.clone());
        self.any_viewed(page, cx).then(|| {
            MenuItem::new(
                super::share::UNVIEW,
                on_tab(&tab, move |this, cx| this.unview(&of, cx)),
            )
            .icon("eye")
        })
    }

    fn more_of(&self, page: Option<&Page>, cx: &mut Context<Self>) -> Vec<MenuItem> {
        let iid = match page {
            Some(Page::Request(iid)) => iid,
            Some(Page::File(path)) => {
                let mut rows = self.code_more(path);
                // The commits that changed it (Design round 96, C1).
                if !self.plain && !std::path::Path::new(path).is_absolute() {
                    let tab = cx.weak_entity();
                    rows.push(
                        MenuItem::new(
                            "History",
                            on_tab(&tab, |this, cx| {
                                this.set_tool(Some(artoo_code_api::HISTORY), cx)
                            }),
                        )
                        .icon("history"),
                    );
                }
                return rows;
            }
            Some(Page::Folder(path)) => return self.code_more(path),
            Some(Page::BranchCommit(_, commit) | Page::RequestCommit(_, commit)) => {
                return self.commit_more(*commit, cx);
            }
            Some(page @ Page::Branch(refname)) => {
                let mut rows: Vec<MenuItem> = self.unview_row(page, cx).into_iter().collect();
                if (self.branch_list(cx).iter()).any(|b| b.is_head && &b.refname == refname) {
                    rows.extend(super::rework::last_commit_items(&cx.weak_entity()));
                }
                return rows;
            }
            Some(Page::WorkingTree) => {
                return super::rework::last_commit_items(&cx.weak_entity());
            }
            _ => return Vec::new(),
        };
        let tab = cx.weak_entity();
        let mut rows = Vec::new();
        // GitLab's two rebases (#245), the way taken last first; each says whether the pipeline runs again.
        if let Some(requests) = self.requests_api()
            && let Some(Stand::Rebase(behind)) = requests.merge_stand(cx)
        {
            let last = requests.rebase_skips_ci(cx);
            for skip_ci in [last, !last] {
                let (label, runs) = artoo_requests_api::rebase_way(skip_ci);
                rows.push(
                    MenuItem::new(
                        format!("{label} · {behind} behind"),
                        on_tab(&tab, move |this, cx| this.rebase_request(skip_ci, cx)),
                    )
                    .under(runs),
                );
            }
        }
        if let (Some(web), Ok(link)) = (
            self.web.as_ref(),
            self.route_link(&RequestRoute { number: *iid }.route(), false, cx),
        ) {
            let url = link.url;
            rows.push(MenuItem::new(
                format!("Open in {} ↗", web.name()),
                move |_, cx| cx.open_url(&url),
            ));
        }
        rows.push(
            MenuItem::new(
                "Copy link",
                on_tab(&tab, |this, cx| this.copy_page_link(cx)),
            )
            .key("⌥⇧⌘C"),
        );
        rows.extend(self.unview_row(&Page::Request(*iid), cx));
        // What is changed of an open one (the owner, 2026-12-30); a closed one's Reopen is its bar's.
        if self.can_edit_request(cx) {
            rows.push(MenuItem::new(
                "Change the target branch\u{2026}",
                on_tab(&tab, |this, cx| this.change_target(None, cx)),
            ));
            rows.push(MenuItem::new(
                words::say("Close merge request"),
                on_tab(&tab, |this, cx| this.close_request(cx)),
            ));
        }
        // What the bar holds, for each of the request's states (Design round 67, D1, D3).
        rows.push(MenuItem::new(
            "Customize bar…",
            on_tab(&tab, |this, cx| this.open_bar_sheet(cx)),
        ));
        rows
    }
}

impl Workspace {
    /// A commit page's icon before `⋯`: its page on the host on its Overview (Design round 89, B1), its SHA copied on its
    /// Changes (round 72, B2); `⋯` has both. The previous and the next commit are [ and ], keys alone.
    fn commit_icon(&self, commit: git2::Oid, overview: bool) -> Option<BarAction> {
        use super::hover::Hover;
        use artoo_ui_kit::components::{Size, icon_button};
        let sha = commit.to_string();
        if !overview {
            return Some(BarAction::new(
                "copy-commit",
                icon_button("bar-copy-commit", "copy", Size::Bar)
                    .tip("Copy the SHA")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(sha.clone()))
                    }),
            ));
        }
        let web = self.web.as_ref()?;
        let url = web.commit(&sha);
        Some(BarAction::new(
            "open-commit",
            icon_button("bar-open-commit", "external", Size::Bar)
                .tip(format!("Open in {}", web.name()))
                .on_click(move |_: &ClickEvent, _, cx| cx.open_url(&url)),
        ))
    }

    /// A commit page's `⋯` (Design round 89, B1): Copy the SHA, Open in GitLab; Revert where GitLab makes it.
    fn commit_more(&self, commit: git2::Oid, cx: &mut Context<Self>) -> Vec<MenuItem> {
        let tab = cx.weak_entity();
        let sha = commit.to_string();
        let web = (self.web.as_ref()).map(|web| (web.name(), web.commit(&sha)));
        let mut rows = vec![MenuItem::new("Copy the SHA", move |_, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(sha.clone()))
        })];
        rows.extend(web.map(|(name, url)| {
            MenuItem::new(format!("Open in {name} ↗"), move |_, cx| {
                cx.open_url(&url)
            })
        }));
        if self.commit_undoable(cx).is_some() {
            rows.push(MenuItem::new(
                "Revert",
                on_tab(&tab, |this, cx| this.revert_commit(cx)),
            ));
        }
        rows
    }
}

/// Merge's row in `⋯`, by where merging stands: what is in the way said, dimmed; Rebase; Merge…; Cancel auto-merge.
fn merge_row(stand: Option<Stand>, tab: &WeakEntity<Workspace>) -> Option<MenuItem> {
    Some(match stand? {
        // What is in the way as the button says it (#188); its list opens.
        Stand::InTheWay(blocks) => MenuItem::new(
            match blocks.as_slice() {
                [one] => format!("Merge · {}", one.short),
                _ => format!("Merge · {} in the way", blocks.len()),
            },
            on_tab(tab, |this, cx| this.open_merge(cx)),
        ),
        Stand::Checking => MenuItem::off("Merge · checking"),
        // Both ways are rows of `⋯` of their own (`more_of`), folded or not.
        Stand::Rebase(_) => return None,
        Stand::Running | Stand::Ready => {
            MenuItem::new("Merge…", on_tab(tab, |this, cx| this.open_merge(cx)))
        }
        Stand::Auto => MenuItem::new(
            "Cancel auto-merge",
            on_tab(tab, |this, cx| this.cancel_auto_merge(cx)),
        ),
    })
}

/// A row of `⋯` that runs `act` on the tab.
pub(super) fn on_tab(
    tab: &WeakEntity<Workspace>,
    act: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let tab = tab.clone();
    move |_, cx| {
        tab.update(cx, |this, cx| act(this, cx)).ok();
    }
}

/// A path no part of which goes anywhere: Settings'.
struct Still;

impl bar::BarHost for Still {
    fn up_to(&self, _: usize, _: &mut Window, _: &mut App) {}
    fn crumb_menu(&self, _: usize, _: gpui::Point<gpui::Pixels>, _: &mut Window, _: &mut App) {}
    fn menu(
        &self,
        _: gpui::Point<gpui::Pixels>,
        _: Vec<Vec<MenuItem>>,
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// What a click on the page bar does, answered by the tab.
struct BarGlue {
    tab: WeakEntity<Workspace>,
    space: Space,
    /// Where each crumb goes.
    links: Vec<Option<Route>>,
    /// What the page's `⋯` holds (`Workspace::page_more`).
    more: super::PageMore,
}

impl BarGlue {
    fn show(&self, to: Option<Route>, cx: &mut App) {
        let space = self.space;
        self.tab
            .update(cx, |this, cx| this.show(space, to, cx))
            .ok();
    }
}

impl bar::BarHost for BarGlue {
    fn up_to(&self, n: usize, window: &mut Window, cx: &mut App) {
        if let Some(to) = self.links.get(n).cloned() {
            // A request's crumb, ⌘/Ctrl-clicked: the request in the browser.
            if window.modifiers().secondary()
                && let Some(iid) = to
                    .as_ref()
                    .and_then(RequestRoute::from_route)
                    .map(|r| r.number)
            {
                return self
                    .tab
                    .update(cx, |this, cx| this.open_request_or_browser(iid, true, cx))
                    .unwrap_or_default();
            }
            self.show(to, cx);
        }
    }

    fn crumb_menu(&self, n: usize, at: Point<Pixels>, _: &mut Window, cx: &mut App) {
        // A request's crumb: the request's menu.
        if let Some(Some(iid)) = self.links.get(n).map(|to| {
            to.as_ref()
                .and_then(RequestRoute::from_route)
                .map(|r| r.number)
        }) {
            self.tab
                .update(cx, |this, cx| this.request_context(iid, at, cx))
                .ok();
        }
    }

    fn holds(&self, groups: &[Vec<MenuItem>]) {
        self.more.replace(groups.to_vec());
    }

    fn menu(&self, at: Point<Pixels>, groups: Vec<Vec<MenuItem>>, _: &mut Window, cx: &mut App) {
        // The frame's menu, asked once the tab is read: it opens on the tab. `at` is ⋯'s bottom right corner: the menu
        // hangs from it leftward, its right edge on the button's, as The Design's 199 (the owner, 2026-12-21).
        let titled: Vec<_> = groups.iter().map(|g| (None, g.clone())).collect();
        let at = gpui::point(at.x - px(super::parts::menu_width(&titled)), at.y);
        if let Some(frame) = (self.tab.upgrade()).map(|tab| tab.read(cx).frame.clone()) {
            frame.menu(at, groups, cx);
        }
    }
}

/// The page's title with what a long hover on it says (the developer, 2026-10-23: the header names no author), its
/// owner's (`NameHover`): a request's identity, a commit's or a branch's card, a file's or a folder's whole path.
/// Without one, its own long hover gives the whole title when it is cut. `called`, after it: a request's title after
/// its number (#188), cut first.
/// The page's name after its glyph, when its part gave one (`PagePath::lead`).
fn lead_title(lead: Option<AnyElement>, title: AnyElement) -> AnyElement {
    match lead {
        Some(lead) => div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .child(div().flex_none().child(lead))
            .child(title)
            .into_any_element(),
        None => title,
    }
}

fn title(
    text: String,
    called: Option<String>,
    mono: bool,
    hover: Option<NameHover>,
    key: Option<std::ops::Range<usize>>,
    request: Option<(WeakEntity<Workspace>, u64)>,
) -> AnyElement {
    use super::hover::{CutInTip, Hover};
    let style = |title: gpui::Stateful<gpui::Div>| {
        // The Design's current crumb: 13, medium, white.
        title
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::text())
            .when(mono, |s| s.font_family(theme::code_font()))
    };
    let title = || {
        style(
            div()
                .id("bar-title")
                .min_w_0()
                .cut_in_tip()
                .child(text.clone()),
        )
    };
    // An issue key in the name (a branch `feature/PAY-398-…`): its own words with the issue's card on a long hover;
    // the rest of the name keeps the name's hover. With no tracker there is no key and the name stays plain.
    let name_el =
        match key.filter(|k| text.is_char_boundary(k.start) && text.is_char_boundary(k.end)) {
            Some(k) => {
                let (before, key, after) = (
                    text[..k.start].to_owned(),
                    text[k.clone()].to_owned(),
                    text[k.end..].to_owned(),
                );
                let card_of = key.clone();
                let address = format!("{}{key}", artoo_shell_api::issues::SCHEME);
                let part = |id: &'static str, words: String| {
                    let one = style(div().id(id).flex_none().whitespace_nowrap().child(words));
                    match &hover {
                        Some(NameHover::Tip(tip)) => one.tip(tip.clone()).into_any_element(),
                        Some(NameHover::Card(card)) => {
                            let card = card.clone();
                            one.card(move |window, cx| card(window, cx))
                                .into_any_element()
                        }
                        None => one.into_any_element(),
                    }
                };
                let key_part = style(
                    div()
                        .id("bar-title-key")
                        .flex_none()
                        .whitespace_nowrap()
                        .underline()
                        .cursor_pointer()
                        .child(key.clone()),
                )
                .link_mark("bar-title-key", address.clone())
                // A plain click opens the issue under its tracker (the owner's answer to round 46); ⌘/Ctrl-click in
                // the browser.
                .on_click(move |e: &gpui::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if !e.modifiers().secondary() {
                        artoo_shell_api::issues::open(cx, &key);
                    } else if let Some(url) = artoo_shell_api::issues::url(cx, &key) {
                        cx.open_url(&url);
                    }
                })
                // Right-clicked: the key's menu.
                .on_mouse_down(gpui::MouseButton::Right, move |e, window, cx| {
                    cx.stop_propagation();
                    let show = artoo_shell_api::links::ShowLinkMenu {
                        address: address.clone(),
                        at: e.position,
                    };
                    window.dispatch_action(Box::new(show), cx);
                })
                .card(move |_, cx| {
                    match artoo_shell_api::issues::card(cx, &card_of) {
                        Some(card) => cx.new(|_| super::hover::KeyCard::new(card)).into(),
                        None => cx.new(|_| gpui::Empty).into(),
                    }
                });
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(part("bar-title-before", before))
                    .child(key_part)
                    .child(style(super::hover::cut("bar-title-after", after)))
                    .into_any_element()
            }
            None => match hover {
                Some(NameHover::Tip(tip)) => title().tip(tip).into_any_element(),
                Some(NameHover::Card(card)) => title()
                    .card(move |window, cx| card(window, cx))
                    .into_any_element(),
                None => style(super::hover::cut("bar-title", text.clone())).into_any_element(),
            },
        };
    // A request's number: ⌘/Ctrl-click opens it in the browser, a right click is its menu.
    let name = |name: AnyElement, id: &'static str, flex_none: bool| match request {
        Some((tab, iid)) => {
            let menu = tab.clone();
            div()
                .id(id)
                .link_mark(id, artoo_ui_kit::marked::request(iid))
                .when(flex_none, |s| s.flex_none())
                .when(!flex_none, |s| s.min_w_0().flex().items_center())
                .child(name)
                .on_click(move |e: &gpui::ClickEvent, _, cx| {
                    if e.modifiers().secondary() {
                        tab.update(cx, |this, cx| this.open_request_or_browser(iid, true, cx))
                            .ok();
                    }
                })
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    move |e: &gpui::MouseDownEvent, _, cx| {
                        menu.update(cx, |this, cx| this.request_context(iid, e.position, cx))
                            .ok();
                    },
                )
                .into_any_element()
        }
        None if flex_none => div().flex_none().child(name).into_any_element(),
        None => name,
    };
    match called {
        Some(called) => div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(name(name_el, "bar-title-request", true))
            .child(
                super::hover::cut("bar-called", words::say(&called).into_owned())
                    .text_color(theme::text()),
            )
            .into_any_element(),
        None => name(name_el, "bar-title-request", false),
    }
}

/// A root's name: the space's, Code's the project's.
/// A space's root page's name: the space's own (the project is the title bar's to name: the owner, 2026-12-03).
fn space_root(space: Space, cx: &App) -> String {
    super::spaces::label(space, cx).to_owned()
}

impl Workspace {
    /// A secondary action of the bar: its label and key, or in a narrow window its icon alone,
    /// the label and the key in its tooltip (#80).
    pub(super) fn bar_action(
        &self,
        id: &'static str,
        icon: &'static str,
        label: &str,
        key: &'static str,
    ) -> gpui::Stateful<gpui::Div> {
        if !self.compact() {
            return bar_button(id, label, key, false);
        }
        let tip = if key.is_empty() {
            words::say(label).into_owned()
        } else {
            format!("{}  {key}", words::say(label))
        };
        bar_icon(id, icon, tip)
    }
}

/// A bar's button as its icon alone, what it does in its tooltip.
pub(super) fn bar_icon(
    id: &'static str,
    icon: &'static str,
    tip: String,
) -> gpui::Stateful<gpui::Div> {
    use super::hover::Hover;
    use artoo_ui_kit::components::{self, Kind, Size};
    // An icon button in a row of buttons is their square, with their edge (Design 2.6).
    components::button(id, Kind::Outlined, Size::Bar)
        .w(px(Size::Bar.height()))
        .px(px(0.))
        .child(components::glyph(icon, Kind::Outlined))
        .tip(tip)
}

/// A button of the bar (the kit's).
pub(super) use artoo_ui_kit::controls::bar_button;
