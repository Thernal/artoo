//! The Settings page: how changed words are marked, which mode diffs open in, and whether the
//! window refreshes itself. Designed in `../Design/mockups/settings/a-general.html`. Its frame — the sections, the
//! heading, Done — is drawn by the shell (`artoo_shell_api::settings`).

use super::hover::Hover as _;
use super::px;
use super::{ISLAND_RADIUS, Workspace, icons, theme};
use crate::editor::Editor;
use crate::storage::{DiffMode, MarkStyle};
use artoo_ui_kit::controls::{SettingAct, SettingKey, SettingsLook, chip, group};
use gpui::{App, ClickEvent, Context, WeakEntity, Window, div, prelude::*};
use std::collections::HashMap;
use std::rc::Rc;

/// The button of the toast saying a host connected: Settings → Merge requests, where the way in
/// changes (#156).
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = settings, no_json, no_register)]
pub(super) struct RequestsSettings;

impl Workspace {
    pub(super) fn open_settings(&mut self, cx: &mut Context<Self>) {
        if let Some(branches) = self.branches() {
            branches.drop_find(cx);
        }
        self.refilter(cx);
        // Set up's "every key in Settings → Keyboard": Settings takes its place.
        self.close_setup(cx);
        self.settings_open = true;
        self.settings_lit = None;
        self.settings_focus = None;
        cx.notify();
    }

    /// Settings → Merge requests, the hosts' (#156): where the connected toast leads.
    pub(super) fn open_requests_settings(&mut self, cx: &mut Context<Self>) {
        self.open_settings(cx);
        self.open_settings_section(REQUESTS, cx);
    }

    /// Section `section` of Settings on: its rows' owners read what they show anew (`Rows::opened`).
    pub(super) fn open_settings_section(&mut self, section: &'static str, cx: &mut Context<Self>) {
        self.settings_section = section;
        self.settings_lit = None;
        self.settings_focus = None;
        if section == super::notice_settings::NOTIFICATIONS {
            self.read_notices_allowed(cx);
        }
        let opened: Vec<_> = (self.settings_rows(section).into_iter())
            .filter_map(|r| r.opened)
            .collect();
        for read in opened {
            read(cx);
        }
    }

    /// A toast's button that opens a section of Settings, answered; false for another's.
    pub(super) fn answer_settings(
        &mut self,
        act: &dyn gpui::Action,
        cx: &mut Context<Self>,
    ) -> bool {
        let ours = act.as_any().is::<RequestsSettings>();
        if ours {
            self.open_requests_settings(cx);
        }
        ours
    }

    /// Saves the settings; the review's copy follows them (#165).
    pub(super) fn save_settings(&mut self, cx: &mut App) {
        self.settings.save();
        self.rv().set_settings(self.settings.clone(), cx);
    }

    /// settings.txt written outside Settings — by your agent from a comment on one of its lines in Code, or by hand
    /// (The Design's 110): read again and taken at once, as a change made in Settings is.
    pub(super) fn reload_settings(&mut self, cx: &mut Context<Self>) {
        let read = crate::storage::Settings::load();
        if read == self.settings {
            return;
        }
        self.settings = read;
        self.rv().set_settings(self.settings.clone(), cx);
        super::share_settings(&self.settings);
        super::motion::set(self.settings.animations, cx);
        cx.notify();
    }

    /// About's Open in Code: Artoo's own folder in a tab of its own, settings.txt open in Code — read it, or comment on
    /// a line for your agent to change it (The Design's 110).
    pub(super) fn open_settings_file(&mut self, dir: std::path::PathBuf, cx: &mut Context<Self>) {
        // This tab is Artoo's own folder already: the file here.
        if self.own_folder() {
            self.settings_open = false;
            let route = artoo_core::route::Place::route(&artoo_code_api::FileRoute {
                path: "settings.txt".to_owned(),
            });
            self.show(super::spaces::CODE, Some(route), cx);
            return;
        }
        let file = Some("settings.txt".to_owned());
        let Some(shell) = self.shell.as_ref().and_then(gpui::WeakEntity::upgrade) else {
            self.pending_file = file;
            self.open_repo(dir, None, cx);
            return;
        };
        let window = self.window;
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    let ws = shell.update(cx, |s, cx| s.open_tab(dir, window, cx));
                    ws.update(cx, |ws, _| ws.pending_file = file);
                })
                .ok();
        });
    }

    pub(super) fn change_settings(
        &mut self,
        change: impl FnOnce(&mut Self),
        cx: &mut Context<Self>,
    ) {
        change(self);
        self.save_settings(cx);
        super::share_settings(&self.settings);
        cx.notify();
    }

    /// Settings walked by keys (#203, Design C1): ↑ ↓ the sections, ⇥ ⇧⇥ the rows, space or ↵ on the keyboard's row
    /// flips it and ← → step its choice. Heard before the keymap while Settings is open and nothing types; what the
    /// row does with the key comes back, to be done outside the tab (it acts on the tab).
    pub(super) fn settings_key(
        &mut self,
        key: &gpui::Keystroke,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<(SettingAct, SettingKey)> {
        if !self.settings_open
            || self.recording.is_some()
            || self.typing(cx).is_some()
            || self.setup_open(cx)
            || self.ctx_menu.read(cx).is_open()
            || !self.focus.contains_focused(window, cx)
        {
            return None;
        }
        let m = &key.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return None;
        }
        let row_act = |key| {
            (self.settings_focus.as_deref())
                .and_then(artoo_ui_kit::controls::setting_act)
                .map(|act| (act, key))
        };
        match (key.key.as_str(), m.shift) {
            ("up" | "down", false) if self.settings_query.trim().is_empty() => {
                self.settings_step_section(key.key == "down", cx);
                cx.stop_propagation();
                None
            }
            ("tab", back) => {
                self.settings_step_row(!back, cx);
                cx.stop_propagation();
                None
            }
            ("space" | "enter", false) => row_act(SettingKey::Space),
            ("left", false) => row_act(SettingKey::Left),
            ("right", false) => row_act(SettingKey::Right),
            _ => None,
        }
    }

    /// The section above or below the one on (#203).
    pub(super) fn settings_step_section(&mut self, down: bool, cx: &mut Context<Self>) {
        let sections = artoo_shell_api::settings_sections(cx);
        let Some(at) = sections.iter().position(|s| s.id == self.settings_section) else {
            return;
        };
        let next = if down {
            (at + 1).min(sections.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        if next != at {
            self.open_settings_section(sections[next].id, cx);
            cx.notify();
        }
    }

    /// The keyboard on the next row of Settings drawn (`forward`), or the one before; round from the last (#203).
    pub(super) fn settings_step_row(&mut self, forward: bool, cx: &mut Context<Self>) {
        let drawn = artoo_ui_kit::controls::settings_drawn();
        if drawn.is_empty() {
            return;
        }
        let n = drawn.len();
        let at = (self.settings_focus.as_ref()).and_then(|f| drawn.iter().position(|d| d == f));
        let next = match (at, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.settings_focus = Some(drawn[next].clone());
        self.settings_lit = None;
        cx.notify();
    }

    /// The window root's rows of Settings, each with its words, in every section it draws in (#203): a row off its
    /// default carries a dot and Reset.
    fn own_rows(&self, cx: &mut Context<Self>) -> Vec<Own> {
        let s = self.settings.clone();
        let d = crate::storage::Settings::default();
        let marks = group().children(MarkStyle::ALL.map(|style| {
            chip(style_id(style), style.label(), s.mark_style == style).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.change_settings(|this| this.settings.mark_style = style, cx)
                },
            ))
        }));
        let modes = group().children(DiffMode::ALL.map(|mode| {
            chip(mode_id(mode), mode.label(), s.default_mode == mode).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.change_settings(|this| this.settings.default_mode = mode, cx);
                    // The page's choice is what the open diff shows too.
                    this.set_mode(mode, cx);
                },
            ))
        }));
        let installed: Vec<Editor> = artoo_shell_api::editors(cx)
            .iter()
            .copied()
            .filter(|e| e.installed())
            .collect();
        let current = self.editor(cx);
        // One editor found is a fact, not a switch of one (#203).
        let editors: gpui::AnyElement = match installed.as_slice() {
            [] => div()
                .text_size(px(12.))
                .text_color(theme::faint())
                .child("Android Studio, Zed or VS Code not found")
                .into_any_element(),
            [one] => div()
                .text_color(theme::muted())
                .child(one.label)
                .into_any_element(),
            _ => group()
                .children(installed.iter().map(|&e| {
                    chip(e.key, e.label, current == Some(e)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.change_settings(
                                |this| this.settings.editor = Some(e.key.to_owned()),
                                cx,
                            )
                        },
                    ))
                }))
                .into_any_element(),
        };
        let open_in = group().children(crate::storage::OpenIn::ALL.map(|o| {
            chip(o.label(), o.label(), s.open_in == o).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.change_settings(|this| this.settings.open_in = o, cx)
                },
            ))
        }));
        let projects = group().children(crate::storage::Projects::ALL.map(|p| {
            chip(p.label(), p.label(), super::projects() == p).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.change_settings(|this| this.settings.projects = p, cx)
                },
            ))
        }));
        let panes = self.panes_chips(cx);
        let animations = switch("animations", s.animations).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| this.set_animations(!this.settings.animations, cx),
        ));
        let menu_folded = switch("menu-folded", self.layout.fold_places).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| this.set_menu_folded(!this.layout.fold_places, cx),
        ));
        let peek = self.layout.peek_menu;
        let menu_hover =
            group()
                .child(chip("menu-hover-names", "Names the glyph", !peek).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.set_peek_menu(false, cx)),
                ))
                .child(chip("menu-hover-opens", "Opens the menu", peek).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.set_peek_menu(true, cx)),
                ));
        let flat = self.layout.opens_flat;
        let open_pages = group()
            .child(chip("opens-by-space", "By space", !flat).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| this.set_opens_flat(false, cx)),
            ))
            .child(chip("opens-as-opened", "As opened", flat).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| this.set_opens_flat(true, cx)),
            ));
        let refresh = switch("refresh", s.auto_refresh).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.change_settings(
                    |this| this.settings.auto_refresh = !this.settings.auto_refresh,
                    cx,
                )
            },
        ));
        // What the title bar hides from its right click, shown again (#205).
        let hidden = self.hidden_bar_names(cx);
        let hidden_row = (!hidden.is_empty()).then(|| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_color(theme::muted()).child(hidden.join(" · ")))
                .child(
                    super::discussion::button(
                        "bar-show-all",
                        "Show all",
                        None,
                        super::discussion::Kind::Plain,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.change_settings(|this| this.settings.hidden_bar.clear(), cx)
                    })),
                )
        });
        let folder = super::discussion::button(
            "settings-folder",
            "Open settings folder",
            None,
            super::discussion::Kind::Plain,
        )
        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
            if let Some(dir) = artoo_core::platform::data_dir() {
                cx.reveal_path(&dir);
            }
        }));
        let scrolled = switch("auto-reviewed", s.auto_reviewed).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.change_settings(
                    |this| this.settings.auto_reviewed = !this.settings.auto_reviewed,
                    cx,
                );
            },
        ));
        let fetch = switch("fetch", self.fetch.enabled).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                let on = !this.fetch.enabled;
                this.set_fetch_enabled(on, cx)
            },
        ));
        let updates = switch("check-updates", s.check_updates).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.change_settings(
                    |this| this.settings.check_updates = !this.settings.check_updates,
                    cx,
                );
            },
        ));
        let preview = div()
            .rounded(px(ISLAND_RADIUS))
            .overflow_hidden()
            .bg(theme::editor())
            .border_1()
            .border_color(theme::island_border())
            .children(self.review_api().map(|r| r.mark_preview(s.mark_style)))
            .into_any_element();
        let [ui_face, code_face, ui_size] = self.font_rows(false, cx);
        // A repository's settings under its name (#203).
        let repo: gpui::SharedString = (self.root.as_ref())
            .and_then(|r| r.file_name())
            .map_or("This repository".into(), |n| {
                n.to_string_lossy().into_owned().into()
            });
        // What each row does with keys on the keyboard's row (#203): a switch flips on space, a choice steps on ← →.
        row_keys(
            cx,
            CHANGED_WORDS,
            None,
            Some(|this, right, _, cx| {
                let style = stepped(&MarkStyle::ALL, this.settings.mark_style, right);
                this.change_settings(|this| this.settings.mark_style = style, cx);
            }),
        );
        row_keys(
            cx,
            DEFAULT_MODE,
            None,
            Some(|this, right, _, cx| {
                let mode = stepped(&DiffMode::ALL, this.settings.default_mode, right);
                this.change_settings(|this| this.settings.default_mode = mode, cx);
                this.set_mode(mode, cx);
            }),
        );
        row_keys(
            cx,
            MARK_REVIEWED,
            Some(|this, _, cx| {
                this.change_settings(
                    |this| this.settings.auto_reviewed = !this.settings.auto_reviewed,
                    cx,
                )
            }),
            None,
        );
        row_keys(
            cx,
            CODE_FONT,
            None,
            Some(|this, right, _, cx| {
                let points = super::fonts::code_points(this.settings.zoom);
                let points = if right {
                    points + 1
                } else {
                    points.saturating_sub(1)
                };
                this.set_zoom(super::fonts::zoom_for(points), cx);
            }),
        );
        row_keys(
            cx,
            INTERFACE_SIZE,
            None,
            Some(|this, right, window, cx| this.ui_zoom_by(if right { 1 } else { -1 }, window, cx)),
        );
        row_keys(
            cx,
            PANES,
            None,
            Some(|this, right, _, cx| this.change_settings(|this| this.settings.flat = right, cx)),
        );
        row_keys(
            cx,
            FOLDED_MENU,
            Some(|this, _, cx| this.set_menu_folded(!this.layout.fold_places, cx)),
            None,
        );
        row_keys(
            cx,
            MENU_HOVER,
            None,
            Some(|this, right, _, cx| this.set_peek_menu(right, cx)),
        );
        row_keys(
            cx,
            OPEN_PAGES,
            None,
            Some(|this, right, _, cx| this.set_opens_flat(right, cx)),
        );
        row_keys(
            cx,
            ANIMATIONS,
            Some(|this, _, cx| this.set_animations(!this.settings.animations, cx)),
            None,
        );
        row_keys(
            cx,
            HIDDEN_BAR,
            Some(|this, _, cx| this.change_settings(|this| this.settings.hidden_bar.clear(), cx)),
            None,
        );
        row_keys(
            cx,
            OPEN_FILES,
            None,
            Some(|this, right, _, cx| {
                let installed: Vec<Editor> = (artoo_shell_api::editors(cx).iter())
                    .copied()
                    .filter(|e| e.installed())
                    .collect();
                let Some(now) = this.editor(cx) else {
                    return;
                };
                let next = stepped(&installed, now, right);
                this.change_settings(|this| this.settings.editor = Some(next.key.to_owned()), cx);
            }),
        );
        row_keys(
            cx,
            OPEN_REPO,
            None,
            Some(|this, right, _, cx| {
                let o = stepped(&crate::storage::OpenIn::ALL, this.settings.open_in, right);
                this.change_settings(|this| this.settings.open_in = o, cx);
            }),
        );
        row_keys(
            cx,
            SHOW_PROJECTS,
            None,
            Some(|this, right, _, cx| {
                let p = stepped(&crate::storage::Projects::ALL, super::projects(), right);
                this.change_settings(|this| this.settings.projects = p, cx);
            }),
        );
        row_keys(
            cx,
            REFRESH,
            Some(|this, _, cx| {
                this.change_settings(
                    |this| this.settings.auto_refresh = !this.settings.auto_refresh,
                    cx,
                )
            }),
            None,
        );
        row_keys(
            cx,
            FETCH,
            Some(|this, _, cx| {
                let on = !this.fetch.enabled;
                this.set_fetch_enabled(on, cx)
            }),
            None,
        );
        row_keys(
            cx,
            SETTINGS_FILES,
            Some(|_, _, cx| {
                if let Some(dir) = artoo_core::platform::data_dir() {
                    cx.reveal_path(&dir);
                }
            }),
            None,
        );
        row_keys(
            cx,
            SYSTEM_NOTES,
            Some(|this, _, cx| {
                this.set_system_notifications(!this.settings.system_notifications, cx)
            }),
            None,
        );
        row_keys(cx, DOCK, Some(|this, _, cx| this.flip_dock_count(cx)), None);
        row_keys(
            cx,
            UPDATES,
            Some(|this, _, cx| {
                this.change_settings(
                    |this| this.settings.check_updates = !this.settings.check_updates,
                    cx,
                )
            }),
            None,
        );
        vec![
            // Design round 92, A1: what a change looks like, then the files.
            Own::head(REVIEW, 1, "Changes"),
            Own::head(REVIEW, 30, "Files"),
            Own::row_to(
                CHANGED_WORDS,
                10,
                marks,
                (s.mark_style != d.mark_style).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(
                            |this| this.settings.mark_style = MarkStyle::default(),
                            cx,
                        )
                    })
                }),
                d.mark_style.label(),
            ),
            Own::part(REVIEW, 5, div().px(px(16.)).py(px(12.)).child(preview)),
            // What the mode chosen does, its tooltip (The Design's 238).
            Own::named(
                DEFAULT_MODE,
                20,
                artoo_ui_kit::controls::setting_row_to(
                    DEFAULT_MODE.label,
                    DEFAULT_MODE.label,
                    DEFAULT_MODE.detail,
                    modes,
                    (s.default_mode != d.default_mode).then(|| {
                        reset(cx, |this, _, cx| {
                            let mode = DiffMode::default();
                            this.change_settings(|this| this.settings.default_mode = mode, cx);
                            this.set_mode(mode, cx);
                        })
                    }),
                    Some(d.default_mode.label().into()),
                )
                .tip(match s.default_mode {
                    DiffMode::Lines => "How a file opens: Lines compares it line by line.",
                    DiffMode::Words => {
                        "How a file opens: Words marks the words that changed inside a line."
                    }
                    DiffMode::Structural => {
                        "How a file opens: Structural compares the code's shape, not its lines."
                    }
                })
                .into_any_element(),
            ),
            Own::row_to(
                MARK_REVIEWED,
                40,
                scrolled,
                (s.auto_reviewed != d.auto_reviewed).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.auto_reviewed = false, cx)
                    })
                }),
                "Off",
            ),
            // The menu (Design round 67, B3): folded or not; ⌘B does the same.
            Own::head(APPEARANCE, 30, "The menu"),
            Own::row_to(
                FOLDED_MENU,
                31,
                menu_folded,
                self.layout
                    .fold_places
                    .then(|| reset(cx, |this, _, cx| this.set_menu_folded(false, cx))),
                "Off",
            ),
            Own::row_to(
                MENU_HOVER,
                32,
                menu_hover,
                peek.then(|| reset(cx, |this, _, cx| this.set_peek_menu(false, cx))),
                "Names the glyph",
            ),
            Own::row_to(
                OPEN_PAGES,
                33,
                open_pages,
                (!flat).then(|| reset(cx, |this, _, cx| this.set_opens_flat(true, cx))),
                "As opened",
            ),
            Own::head(APPEARANCE, 40, "Fonts and size"),
            Own::named(INTERFACE_FONT, 41, ui_face),
            Own::named(CODE_FONT, 42, code_face),
            Own::named(INTERFACE_SIZE, 43, ui_size),
            Own::row_to(
                PANES,
                60,
                panes,
                (s.flat != d.flat).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.flat = false, cx)
                    })
                }),
                "Islands",
            ),
            Own::row_to(
                ANIMATIONS,
                70,
                animations,
                (s.animations != d.animations)
                    .then(|| reset(cx, |this, _, cx| this.set_animations(true, cx))),
                "On",
            ),
        ]
        .into_iter()
        .chain(hidden_row.map(|row| Own::row(HIDDEN_BAR, 75, row, None)))
        .chain(self.dock_row(cx).map(|row| Own::named(DOCK, 20, row)))
        .chain(vec![
            Own::row(
                OPEN_FILES,
                10,
                editors,
                s.editor.is_some().then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.editor = None, cx)
                    })
                }),
            ),
            Own::row(
                OPEN_REPO,
                20,
                open_in,
                (s.open_in != d.open_in).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.open_in = Default::default(), cx)
                    })
                }),
            ),
            Own::row(
                SHOW_PROJECTS,
                30,
                projects,
                (s.projects != d.projects).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.projects = Default::default(), cx)
                    })
                }),
            ),
            Own::head(PROJECTS, 40, repo),
            Own::row_to(
                REFRESH,
                41,
                refresh,
                (s.auto_refresh != d.auto_refresh).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.auto_refresh = true, cx)
                    })
                }),
                "On",
            ),
            Own::row(
                FETCH,
                42,
                fetch,
                (!self.fetch.enabled)
                    .then(|| reset(cx, |this, _, cx| this.set_fetch_enabled(true, cx))),
            ),
            Own::row(SETTINGS_FILES, 20, folder, None),
            // The rows of the sections drawn by hand, as search shows them (#203).
            Own::named(SYSTEM_NOTES, 10, self.notice_system_row(cx)),
            Own::row_to(
                UPDATES,
                5,
                updates,
                (s.check_updates != d.check_updates).then(|| {
                    reset(cx, |this, _, cx| {
                        this.change_settings(|this| this.settings.check_updates = true, cx)
                    })
                }),
                "On",
            ),
        ])
        .collect()
    }

    /// A hover on the folded menu opens it whole over the page, or names the glyph: kept in `layout.txt`.
    fn set_peek_menu(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.layout.peek_menu != on {
            self.layout.peek_menu = on;
            self.save_layout();
            cx.notify();
        }
    }

    /// The menu folded to its glyphs, or open, as Settings sets it: kept in `layout.txt` (⌘B does the same).
    fn set_menu_folded(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.layout.fold_places != on {
            self.mark_motion("places-fold", cx);
            self.layout.fold_places = on;
            self.save_layout();
            cx.notify();
        }
    }

    fn set_animations(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_settings(|this| this.settings.animations = on, cx);
        super::motion::set(on, cx);
    }

    /// The search's hits (#203): the window root's rows live, another owner's leading to their section; with how
    /// many each section has.
    fn settings_hits(
        &self,
        query: &str,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, Vec<(&'static str, usize)>) {
        let sections = artoo_shell_api::settings_sections(cx);
        let title = |id: &str| sections.iter().find(|s| s.id == id).map_or("", |s| s.title);
        let mut own = self.own_rows(cx);
        // Found in the order their section draws them.
        own.sort_by_key(|o| o.order);
        let mut hits: Vec<(&'static str, gpui::AnyElement)> = Vec::new();
        let own_named: Vec<Named> = own.iter().filter_map(|o| o.named).collect();
        for o in own {
            if o.named.is_some_and(|n| n.found(query, title(n.section))) {
                hits.push((o.section, o.view));
            }
        }
        // A feature's setting found is its own row, live, when it offers one (#203).
        let hit_rows: Vec<(&'static str, gpui::AnyView)> = (sections.iter())
            .flat_map(|s| self.settings_rows(s.id))
            .flat_map(|r| r.hits)
            .collect();
        for n in artoo_shell_api::settings_named(cx) {
            if own_named.contains(&n) || !n.found(query, title(n.section)) {
                continue;
            }
            if let Some((_, view)) = hit_rows.iter().find(|(label, _)| *label == n.label) {
                hits.push((n.section, view.clone().into_any_element()));
                continue;
            }
            let (section, label) = (n.section, n.label);
            let line = if n.detail.is_empty() {
                format!("In {}", title(section))
            } else {
                format!("{} · in {}", n.detail, title(section))
            };
            let show = super::discussion::button(
                gpui::SharedString::from(format!("settings-show-{}-{}", section, n.label)),
                "Show",
                None,
                super::discussion::Kind::Plain,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings_query.clear();
                this.open_settings_section(section, cx);
                this.settings_lit = Some(label.into());
                cx.notify();
            }));
            hits.push((
                section,
                artoo_ui_kit::controls::setting_row(
                    format!("door-{section}-{}", n.label),
                    n.label,
                    line,
                    show,
                    None,
                )
                .into_any_element(),
            ));
        }
        let counts: Vec<(&'static str, usize)> = (sections.iter())
            .map(|s| (s.id, hits.iter().filter(|(id, _)| *id == s.id).count()))
            .collect();
        let total = hits.len();
        let mut column = div().flex().flex_col().gap(px(24.));
        if total == 0 {
            // The kit's empty state (Design round 80): its glyph on a tile, what was looked for, the way back.
            column = column.child(
                div().pt(px(48.)).child(artoo_ui_kit::controls::empty_state(
                    "search",
                    format!("No setting matches “{query}”"),
                    String::new(),
                    Some(
                        artoo_ui_kit::controls::outline_button("Clear the search")
                            .id("settings-clear")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.settings_query.clear();
                                cx.notify();
                            }))
                            .into_any_element(),
                    ),
                )),
            );
        } else {
            column = column.child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(title_line("Search"))
                    .child(div().text_size(px(12.)).text_color(theme::muted()).child(
                        if total == 1 {
                            "1 setting".to_owned()
                        } else {
                            format!("{total} settings")
                        },
                    )),
            );
            for s in &sections {
                let mine: Vec<gpui::AnyElement> = (hits.iter_mut())
                    .filter(|(id, _)| *id == s.id)
                    .map(|(_, v)| std::mem::replace(v, div().into_any_element()))
                    .collect();
                if !mine.is_empty() {
                    column = column.child(artoo_ui_kit::controls::settings_group(
                        Some(artoo_ui_kit::words::say(s.title).into_owned().into()),
                        mine,
                    ));
                }
            }
        }
        (column.into_any_element(), counts)
    }

    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let section = self.settings_section;
        let query = self.settings_query.trim().to_owned();
        // Every row of Settings is drawn with what was typed marked, the row a door led to lit and the keyboard's
        // ringed (#203).
        let sections = artoo_shell_api::settings_sections(cx);
        let title = |id: &str| sections.iter().find(|s| s.id == id).map_or("", |s| s.title);
        let words: HashMap<gpui::SharedString, (&'static str, &'static str)> =
            (artoo_shell_api::settings_named(cx))
                .into_iter()
                .map(|n| (n.label.into(), (n.words, title(n.section))))
                .collect();
        artoo_ui_kit::controls::settings_look(SettingsLook {
            query: query.split_whitespace().map(str::to_owned).collect(),
            words: Rc::new(words),
            lit: self.settings_lit.clone(),
            focus: self.settings_focus.clone(),
        });
        let search = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                self.field_box(
                    "settings-search",
                    super::lists::Field::Settings,
                    "Search settings",
                    cx,
                )
                .flex_1()
                // Where it is from anywhere in Settings (#203).
                .child(artoo_ui_kit::keys::caps(
                    "⌘F",
                    artoo_ui_kit::keys::On::Plain,
                )),
            )
            .into_any_element();
        if !query.is_empty() {
            let (content, counts) = self.settings_hits(&query, cx);
            return settings::page(
                settings::Page {
                    sections: artoo_shell_api::settings_sections(cx),
                    on: section,
                    content,
                    editing: false,
                    search,
                    found: Some(counts),
                },
                Rc::new(Glue(cx.weak_entity())),
                cx,
            );
        }
        // Rows that fill the section take the page's height: the theme editor's tokens scroll beside a preview that
        // stays.
        let mut editing = false;
        let column = || div().flex().flex_col();
        let content: gpui::AnyElement = match section {
            KEYBOARD => self.render_keyboard_settings(cx).into_any_element(),
            ABOUT => self.render_about(cx),
            super::notice_settings::NOTIFICATIONS => self.render_notice_settings(cx),
            // The window root's rows and the features' in their places (Review, Appearance, Projects, About), or the
            // rows that fill it now (the theme editor).
            other => {
                let rows = self.settings_rows(other);
                match rows
                    .iter()
                    .find(|r| r.fills.as_ref().is_some_and(|now| now(cx)))
                {
                    Some(filling) => {
                        editing = true;
                        filling.view.clone().into_any_element()
                    }
                    None => {
                        let mut placed: Vec<(u16, Piece)> = (self.own_rows(cx))
                            .into_iter()
                            .filter(|o| o.section == other)
                            .map(|o| (o.order, o.piece()))
                            .collect();
                        placed.extend(
                            rows.into_iter()
                                .map(|r| (r.order, Piece::Block(r.view.into_any_element()))),
                        );
                        placed.sort_by_key(|(order, _)| *order);
                        column()
                            .gap(px(28.))
                            .children(grouped(placed.into_iter().map(|(_, p)| p).collect()))
                            .into_any_element()
                    }
                }
            }
        };
        settings::page(
            settings::Page {
                sections: artoo_shell_api::settings_sections(cx),
                on: section,
                content,
                editing,
                search,
                found: None,
            },
            Rc::new(Glue(cx.weak_entity())),
            cx,
        )
    }
}

impl Workspace {
    /// About as sections of cards (Design round 74 A1, A4): Artoo's mark and line; Updates — this release with Check
    /// now, the automatic check —; Settings files — the settings file to open, the folder with its path —; then the
    /// features' other rows of About.
    fn render_about(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let s = &self.settings;
        let mut rows = self.settings_rows(ABOUT);
        rows.sort_by_key(|r| r.order);
        // The features' rows before Settings files' place (the release's) go in Updates; the rest after the cards.
        let (first, rest): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r.order < 20);
        let updates = switch("check-updates", s.check_updates).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.change_settings(
                    |this| this.settings.check_updates = !this.settings.check_updates,
                    cx,
                );
            },
        ));
        let data = artoo_core::platform::data_dir();
        let file = data.as_ref().map(|d| d.join("settings.txt"));
        // Open in Code, as The Design's About draws it (A4): the file read in Code, a comment on a line for your agent.
        let open_file = data.clone().filter(|_| file.is_some()).map(|dir| {
            artoo_ui_kit::components::button_with(
                "settings-file-open",
                artoo_ui_kit::components::Kind::Outlined,
                artoo_ui_kit::components::Size::Row,
                Some("code"),
                "Open in Code",
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_settings_file(dir.clone(), cx)
            }))
        });
        let finder = data.clone().map(|dir| {
            artoo_ui_kit::components::button_with(
                "settings-folder",
                artoo_ui_kit::components::Kind::Outlined,
                artoo_ui_kit::components::Size::Row,
                Some("folder"),
                artoo_ui_kit::controls::REVEAL,
            )
            .on_click(move |_: &ClickEvent, _, cx| cx.reveal_path(&dir))
        });
        let folder = data
            .map(|d| artoo_ui_kit::format::home_relative(&d))
            .unwrap_or_default();
        let mark = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .pb(px(6.))
            .child(
                div()
                    .flex_none()
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
                    .bg(theme::accent())
                    .child(
                        icons::icon("git-compare")
                            .size(px(20.))
                            .text_color(theme::on_accent()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Artoo"),
                    )
                    .child(div().text_color(theme::muted()).child(
                        "See what changed between the versions of a branch — and review it, on your own machine.",
                    )),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(28.))
            .child(mark)
            .child(about_card(
                "Updates",
                first
                    .into_iter()
                    .map(|r| r.view.into_any_element())
                    .chain(std::iter::once(about_row(
                        "Check for updates",
                        Some(div().child("At start and every 6 hours").into_any_element()),
                        updates.into_any_element(),
                    )))
                    .collect(),
            ))
            .child(about_card(
                "Settings files",
                std::iter::once(about_row(
                    "settings.txt",
                    Some(
                        div()
                            .child("Read it, or comment on a line for your agent to change it.")
                            .into_any_element(),
                    ),
                    match open_file {
                        Some(b) => b.into_any_element(),
                        None => div().into_any_element(),
                    },
                ))
                .chain(std::iter::once(about_row(
                    "Settings folder",
                    Some(
                        div()
                            .font_family(theme::code_font())
                            .child(folder)
                            .into_any_element(),
                    ),
                    match finder {
                        Some(b) => b.into_any_element(),
                        None => div().into_any_element(),
                    },
                )))
                .collect(),
            ))
            .children(rest.into_iter().map(|r| r.view.into_any_element()))
            .into_any_element()
    }
}

/// One of About's groups (the kit's `settings_group`): its head, its rows of two lines in the card.
fn about_card(head: &'static str, rows: Vec<gpui::AnyElement>) -> impl IntoElement {
    artoo_ui_kit::controls::settings_group(
        Some(head.into()),
        rows.into_iter().map(|row| {
            div()
                .min_h(px(56.))
                .px(px(16.))
                .py(px(10.))
                .flex()
                .flex_col()
                .justify_center()
                .child(row)
                .into_any_element()
        }),
    )
}

/// A row of About's: its name with a fact under it, its control at the end.
fn about_row(
    title: &'static str,
    under: Option<gpui::AnyElement>,
    end: gpui::AnyElement,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.)).child(title))
                .children(
                    under.map(|u| div().text_size(px(12.)).text_color(theme::muted()).child(u)),
                ),
        )
        .child(end)
        .into_any_element()
}

/// A row of the window root's in Settings (#203): its section, its place among the section's rows (Appearance mixes
/// them with the themes', 10, and your themes', 80), its words when it is a setting, and whether it heads a group.
struct Own {
    section: &'static str,
    order: u16,
    named: Option<Named>,
    view: gpui::AnyElement,
    /// A group's head: the rows after it, to the next head or a feature's rows, are its card (Design round 92).
    head: Option<gpui::SharedString>,
}

/// What a section's column is made of, in order: a group's head, a row of its card, or a feature's rows, which draw
/// their own groups.
enum Piece {
    Head(gpui::SharedString),
    Row(gpui::AnyElement),
    Block(gpui::AnyElement),
}

/// The pieces as Design's groups (round 92): each head with the rows after it in one card; rows before any head a
/// card of their own; a head with no rows under it left out.
fn grouped(pieces: Vec<Piece>) -> Vec<gpui::AnyElement> {
    let mut out = Vec::new();
    let mut head = None;
    let mut rows = Vec::new();
    let flush = |out: &mut Vec<gpui::AnyElement>,
                 head: &mut Option<gpui::SharedString>,
                 rows: &mut Vec<gpui::AnyElement>| {
        let head = head.take();
        if !rows.is_empty() {
            out.push(
                artoo_ui_kit::controls::settings_group(head, std::mem::take(rows))
                    .into_any_element(),
            );
        }
    };
    for piece in pieces {
        match piece {
            Piece::Head(text) => {
                flush(&mut out, &mut head, &mut rows);
                head = Some(text);
            }
            Piece::Row(row) => rows.push(row),
            Piece::Block(block) => {
                flush(&mut out, &mut head, &mut rows);
                out.push(block);
            }
        }
    }
    flush(&mut out, &mut head, &mut rows);
    out
}

impl Own {
    /// A setting's row, with its dot and Reset when off its default.
    fn row(named: Named, order: u16, control: impl IntoElement, reset: Option<Reset>) -> Self {
        Self::named(
            named,
            order,
            artoo_ui_kit::controls::setting_row(
                named.label,
                named.label,
                named.detail,
                control,
                reset,
            )
            .into_any_element(),
        )
    }

    /// `row`, Reset's tooltip naming the default it goes back to.
    fn row_to(
        named: Named,
        order: u16,
        control: impl IntoElement,
        reset: Option<Reset>,
        default: &'static str,
    ) -> Self {
        Self::named(
            named,
            order,
            artoo_ui_kit::controls::setting_row_to(
                named.label,
                named.label,
                named.detail,
                control,
                reset,
                Some(default.into()),
            )
            .into_any_element(),
        )
    }

    /// A setting's row drawn already (the faces' and sizes').
    fn named(named: Named, order: u16, view: gpui::AnyElement) -> Self {
        Self {
            section: named.section,
            order,
            named: Some(named),
            view,
            head: None,
        }
    }

    /// What is in a card but not a setting: the changed words' preview, drawn whole.
    fn part(section: &'static str, order: u16, view: impl IntoElement) -> Self {
        Self {
            section,
            order,
            named: None,
            view: view.into_any_element(),
            head: None,
        }
    }

    /// A group's head: what the rows after it share.
    fn head(section: &'static str, order: u16, text: impl Into<gpui::SharedString>) -> Self {
        Self {
            section,
            order,
            named: None,
            view: div().into_any_element(),
            head: Some(text.into()),
        }
    }

    /// Its piece of the section's column.
    fn piece(self) -> Piece {
        match self.head {
            Some(text) => Piece::Head(text),
            None => Piece::Row(self.view),
        }
    }
}

/// What `named`'s row does with keys on the keyboard's row (#203): `space` on space or ↵, `step` on ← → (true: →).
type Space = fn(&mut Workspace, &mut Window, &mut Context<Workspace>);
type Step = fn(&mut Workspace, bool, &mut Window, &mut Context<Workspace>);

fn row_keys(cx: &Context<Workspace>, named: Named, space: Option<Space>, step: Option<Step>) {
    let tab = cx.weak_entity();
    artoo_ui_kit::controls::setting_keys(
        named.label,
        Rc::new(move |key, window, cx| {
            tab.update(cx, |this, cx| match key {
                SettingKey::Space => space.map(|f| f(this, window, cx)).is_some(),
                SettingKey::Left | SettingKey::Right => (step)
                    .map(|f| f(this, key == SettingKey::Right, window, cx))
                    .is_some(),
            })
            .unwrap_or(false)
        }),
    );
}

/// The choice next to `now` among `all`, toward its end when `forward`; the ends stay.
fn stepped<T: Copy + PartialEq>(all: &[T], now: T, forward: bool) -> T {
    let at = all.iter().position(|t| *t == now).unwrap_or(0);
    let next = if forward {
        (at + 1).min(all.len().saturating_sub(1))
    } else {
        at.saturating_sub(1)
    };
    all.get(next).copied().unwrap_or(now)
}

/// A row's Reset, done by the tab.
fn reset(
    cx: &mut Context<Workspace>,
    act: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> Reset {
    Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx)))
}

/// A part's heading over its rows: Fonts and size, a repository's name.
/// The search's title, as a section's (Design round 92).
fn title_line(text: impl Into<gpui::SharedString>) -> impl IntoElement {
    div()
        .text_size(px(artoo_ui_kit::tokens::FONT_SIZE_TITLE))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text.into())
}

/// What a click on Settings' frame does, answered by the tab.
struct Glue(WeakEntity<Workspace>);

impl settings::SettingsHost for Glue {
    fn section(&self, section: &'static str, _: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                this.open_settings_section(section, cx);
                cx.notify();
            })
            .ok();
    }

    fn done(&self, _: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |this, cx| {
                this.settings_open = false;
                cx.notify();
            })
            .ok();
    }
}

use artoo_shell_api::settings::{self, Named, Section};
use artoo_ui_kit::controls::Reset;

/// Appearance's section (`artoo-appearance`'s, order 20): the window root's rows go into it.
pub(super) const APPEARANCE: &str = "appearance";

/// The window root's sections of Settings, by id (#203: what each holds is in its name): the tab draws them
/// (`render_settings`). A feature's section holds its parts' rows: Accounts the hosts' (50), Agents (60), Plugins
/// (80).
pub(super) const REVIEW: &str = "review";
pub(super) const PROJECTS: &str = "projects";
pub(super) const ABOUT: &str = artoo_shell_api::settings::ABOUT;
pub(super) const REQUESTS: &str = artoo_hosts_api::connect::SETTINGS;
pub(super) const KEYBOARD: &str = "keyboard";

const CHANGED_WORDS: Named = Named::new(REVIEW, "Changed words")
    .detail("In Words and Structural modes.")
    .words("diff highlight mark tinted underlined");
const DEFAULT_MODE: Named =
    Named::new(REVIEW, "Default mode").words("diff view lines words structural");
const MARK_REVIEWED: Named = Named::new(REVIEW, "Mark viewed as I scroll past")
    .detail("With all files in one scroll.")
    .words("diff viewed");
const INTERFACE_FONT: Named = Named::new(APPEARANCE, "Interface")
    .found_as("Interface font")
    .words("interface font face typeface")
    .value(|| artoo_ui_kit::theme::ui_font().to_string());
const CODE_FONT: Named = Named::new(APPEARANCE, "Code")
    .found_as("Code font")
    .value(|| artoo_ui_kit::theme::code_font().to_string())
    .detail("Grows with the interface size.")
    .words("code font face typeface monospace size points");
const INTERFACE_SIZE: Named = Named::new(APPEARANCE, "Interface size")
    .detail("⌘+ and ⌘− change it from anywhere; ⌘0 back to 100 %")
    .words("zoom scale bigger smaller")
    .value(|| format!("{:.0} %", artoo_ui_kit::ui_zoom() * 100.));
const PANES: Named = Named::new(APPEARANCE, "Panes").words("islands flat borders gaps layout");
const ANIMATIONS: Named = Named::new(APPEARANCE, "Animations")
    .detail("Springs when panes open, fold and move.")
    .words("motion reduce");
const FOLDED_MENU: Named = Named::new(APPEARANCE, "Folded to its glyphs")
    .detail("The page gets the room.")
    .words("menu fold rail icons sidebar");
const MENU_HOVER: Named = Named::new(APPEARANCE, "A hover on the folded menu")
    .detail("Opens the menu: the whole menu over the page while the pointer stays; it folds again when it leaves.")
    .words("menu fold peek panel glyph name");
const OPEN_PAGES: Named = Named::new(APPEARANCE, "Open pages")
    .detail("By space: each page under its space's name, in its colour.")
    .words("menu order opened group space");
const OPEN_FILES: Named = Named::new(PROJECTS, "Open files in").words("general editor program");
const OPEN_REPO: Named =
    Named::new(PROJECTS, "Open a repository in").words("general window tab ask");
const SHOW_PROJECTS: Named =
    Named::new(PROJECTS, "Show projects as").words("several rail tabs menu layout");
const REFRESH: Named =
    Named::new(PROJECTS, "Refresh when the repository changes").words("repository watch files");
const FETCH: Named = Named::new(PROJECTS, "Fetch in the background")
    .detail("Every 5 minutes and when the window comes back")
    .words("repository remote origin");
const SETTINGS_FILES: Named =
    Named::new(ABOUT, "Settings files").words("export import backup folder txt");
const HIDDEN_BAR: Named =
    Named::new(APPEARANCE, "Hidden from the title bar").words("title bar buttons hide show");
const UPDATES: Named = Named::new(ABOUT, "Check for updates")
    .detail("At start and every 6 hours.")
    .words("general version");

/// The rows of the sections the window root draws by hand (#203): found live, as its other rows are.
const SYSTEM_NOTES: Named = Named::new(
    super::notice_settings::NOTIFICATIONS,
    super::notice_settings::SYSTEM_NOTIFICATIONS,
)
.words("general toast alert mac background");
const DOCK: Named = Named::new(
    super::notice_settings::NOTIFICATIONS,
    super::notice_settings::DOCK_COUNT,
)
.words("badge");

/// What those sections hold that is a list, not a row: found by their words and opened (#203).
const DRAWN: [Named; 4] = [
    SYSTEM_NOTES,
    DOCK,
    Named::new(
        super::notice_settings::NOTIFICATIONS,
        "Notices by their source",
    )
    .words("inbox toast system kinds"),
    Named::new(KEYBOARD, "Keys of every action").words("shortcuts keymap bindings"),
];

/// Offers the window root's sections, in their places in the left column, and its settings by their words.
pub(super) fn install(cx: &mut App) {
    for (id, title, icon, order) in [
        (REVIEW, "Review", "eye", 10),
        (KEYBOARD, "Keyboard", "keyboard", 30),
        (
            super::notice_settings::NOTIFICATIONS,
            "Notifications",
            "bell",
            35,
        ),
        (PROJECTS, "Projects", "folders", 40),
        (ABOUT, "About", "info", 90),
    ] {
        artoo_shell_api::add_settings_section(
            cx,
            Section {
                id,
                title,
                icon,
                order,
            },
        );
    }
    for named in [
        CHANGED_WORDS,
        DEFAULT_MODE,
        MARK_REVIEWED,
        INTERFACE_FONT,
        CODE_FONT,
        INTERFACE_SIZE,
        FOLDED_MENU,
        MENU_HOVER,
        OPEN_PAGES,
        PANES,
        ANIMATIONS,
        OPEN_FILES,
        OPEN_REPO,
        SHOW_PROJECTS,
        REFRESH,
        FETCH,
        UPDATES,
        SETTINGS_FILES,
        HIDDEN_BAR,
    ]
    .into_iter()
    .chain(DRAWN)
    {
        artoo_shell_api::add_setting(cx, named);
    }
}
use artoo_ui_kit::controls::switch;

fn style_id(style: MarkStyle) -> &'static str {
    match style {
        MarkStyle::Tinted => "mark-tinted",
        MarkStyle::Underlined => "mark-underlined",
    }
}

fn mode_id(mode: DiffMode) -> &'static str {
    match mode {
        DiffMode::Lines => "default-lines",
        DiffMode::Words => "default-words",
        DiffMode::Structural => "default-structural",
    }
}

/// A labelled row (the kit's).
pub(super) use artoo_ui_kit::controls::setting as item;

impl Workspace {
    /// Settings → Keyboard: every action with its keys, filtered by name or key. Change waits for
    /// the next key, Reset takes the shipped ones back; a changed action has a dot, and a key two
    /// actions share is outlined in red, the other one named in its tooltip.
    /// Islands | Flat (Settings → Appearance, and Set up's Look).
    pub(super) fn panes_chips(&self, cx: &mut Context<Self>) -> gpui::Div {
        group()
            .child(
                chip("panes-islands", "Islands", !super::flat()).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.change_settings(|this| this.settings.flat = false, cx)
                    },
                )),
            )
            .child(
                chip("panes-flat", "Flat", super::flat()).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.change_settings(|this| this.settings.flat = true, cx)
                    },
                )),
            )
    }

    /// A 28 px icon button of the keyboard's tools; `on`: a toggle that is lit. Its words are its tooltip.
    fn tool_icon(
        id: &'static str,
        icon: &'static str,
        tip: &'static str,
        on: bool,
    ) -> gpui::Stateful<gpui::Div> {
        use super::hover::Hover as _;
        div()
            .id(id)
            .flex_none()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .border_1()
            .border_color(theme::selected())
            .bg(theme::hover())
            .when(on, |s| s.border_color(theme::accent_mark()))
            .text_color(if on { theme::accent() } else { theme::muted() })
            .cursor_pointer()
            .hover(|s| s.bg(theme::selected()))
            .child(icons::icon(icon).size(px(14.)).text_color(if on {
                theme::accent()
            } else {
                theme::muted()
            }))
            .tip(tip)
    }

    /// The keymaps to start from as one segmented group, the one in use filled (Settings → Keyboard's line, and
    /// Set up's Keys).
    pub(super) fn key_presets_group(&self, cx: &mut Context<Self>) -> gpui::Div {
        use super::keymap::{self, Keymap};
        let map = cx.global::<Keymap>();
        let (preset, changed_count) = (map.preset(), map.changed_count());
        group()
            .h(px(28.))
            .children(keymap::Preset::ALL.into_iter().enumerate().map(|(i, p)| {
                let on = p == preset;
                chip(
                    ("key-preset", i),
                    if on && changed_count > 0 {
                        format!("{} · {changed_count} changed", p.label())
                    } else {
                        p.label().to_owned()
                    },
                    on,
                )
                .h(px(24.))
                .flex()
                .items_center()
                .px(px(10.))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    keymap::set_preset(p, cx);
                    this.refresh_menus(cx);
                    cx.notify();
                }))
            }))
    }

    /// `key_presets_group` on a line of its own, what it is for before it (Set up's Keys, Design round 73 B5).
    pub(super) fn key_presets(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .pb(px(12.))
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .text_size(px(13.))
                    .text_color(theme::muted())
                    .child("Start from the keys you know"),
            )
            .child(self.key_presets_group(cx))
    }

    /// Settings → Keyboard's rows as listed: the filter's and Changed only's, under their headings (Move · Comment ·
    /// Find · View · Requests · App), by name within each; the names they are said by.
    fn keyboard_rows(
        &self,
        cx: &App,
    ) -> (
        Vec<super::keymap::Entry>,
        std::collections::HashMap<&'static str, KeyName>,
    ) {
        let query = self.keys_filter.trim().to_lowercase();
        // The menu's and ⌘K's names, not code words (#193); `Activate` is not one to change.
        let named = key_names(cx);
        let mut entries: Vec<_> = (cx.global::<super::keymap::Keymap>().entries().into_iter())
            .filter(|e| e.name != "Activate")
            .map(|mut e| {
                if let Some(n) = named.get(e.name) {
                    e.label = n.said.clone();
                }
                if let Some((key, other)) = e.clash.take() {
                    let other = (named.values())
                        .find(|n| n.was == other)
                        .map_or(other, |n| n.said.clone());
                    e.clash = Some((key, other));
                }
                e
            })
            .filter(|e| matches_keys(e, &query, self.keys_exact))
            .filter(|e| !self.keys_changed_only || e.changed)
            .collect();
        entries.sort_by(|a, b| {
            (heading(a.name, &named), &a.label).cmp(&(heading(b.name, &named), &b.label))
        });
        (entries, named)
    }

    /// ↑ ↓ in Settings → Keyboard's filter (#193): the next row, or the one before, the keyboard's.
    pub(super) fn keys_step(&mut self, down: bool, cx: &mut Context<Self>) {
        let names: Vec<&'static str> = self.keyboard_rows(cx).0.iter().map(|e| e.name).collect();
        let at = (self.keys_sel).and_then(|s| names.iter().position(|n| *n == s));
        let next = match at {
            None => 0,
            Some(i) if down => (i + 1).min(names.len().saturating_sub(1)),
            Some(i) => i.saturating_sub(1),
        };
        self.keys_sel = names.get(next).copied();
        cx.notify();
    }

    /// A keyboard row waits for its new key, in place.
    fn record_keys_of(&mut self, name: &'static str, cx: &mut Context<Self>) {
        self.recording = Some(name);
        self.recorded = None;
        cx.notify();
    }

    /// ↵ in the filter: the row the keyboard is on waits for its new key.
    pub(super) fn keys_change_picked(&mut self, cx: &mut Context<Self>) {
        let rows = self.keyboard_rows(cx).0;
        let sel = (self.keys_sel)
            .filter(|s| rows.iter().any(|e| e.name == *s))
            .or(rows.first().map(|e| e.name));
        if let Some(name) = sel {
            self.keys_sel = Some(name);
            self.record_keys_of(name, cx);
        }
    }

    fn render_keyboard_settings(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        use super::discussion::{Kind, button};
        use super::keymap::{self, Keymap};
        use super::keys;
        let changed_only = self.keys_changed_only;
        let map = cx.global::<Keymap>();
        let (preset, changed_count) = (map.preset(), map.changed_count());
        let (entries, named) = self.keyboard_rows(cx);
        // The row the keyboard is on (#193): the one picked while it is listed, else the first.
        let sel = (self.keys_sel)
            .filter(|s| entries.iter().any(|e| e.name == *s))
            .or(entries.first().map(|e| e.name));
        let presets = self.key_presets_group(cx);
        let by_keys = self.recording == Some(BY_KEYS);
        let tools = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .pb(px(8.))
            .child(presets)
            .child(div().flex_1())
            .children((changed_count > 0).then(|| {
                button(
                    "keys-reset-all",
                    format!("Reset to {}", preset.label()),
                    None,
                    Kind::Plain,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    keymap::reset(cx);
                    this.refresh_menus(cx);
                    cx.notify();
                }))
            }))
            // The next keys pressed filter the list (Design D, X55): an icon; while it waits, the primary says so.
            .child(if by_keys {
                button(
                    "keys-by-keys",
                    "Press the keys…",
                    None,
                    Kind::Primary(theme::accent()),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.recording = None;
                    cx.notify();
                }))
                .into_any_element()
            } else {
                Self::tool_icon(
                    "keys-by-keys",
                    "command",
                    "By keys: one list, in the keys’ order, no headings",
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.recording = Some(BY_KEYS);
                    cx.notify();
                }))
                .into_any_element()
            })
            .child(
                Self::tool_icon(
                    "keys-changed-only",
                    "dot",
                    "Changed only: the keys you changed",
                    changed_only,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.keys_changed_only = !this.keys_changed_only;
                    cx.notify();
                })),
            )
            .child(
                Self::tool_icon(
                    "keys-export",
                    "copy",
                    "Copy keymap: every key, to paste in another Artoo",
                    false,
                )
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    let text = cx.global::<Keymap>().export();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                })),
            );
        let count = entries.len();
        // Each row's heading: the first and last of a card round their corners as it does.
        let heads: Vec<_> = (entries.iter()).map(|e| heading(e.name, &named)).collect();
        let rows = entries.into_iter().enumerate().map(|(ix, e)| {
            let name = e.name;
            let under = heading(name, &named);
            let first = ix == 0 || heads[ix - 1] != under;
            let last = heads.get(ix + 1).is_none_or(|h| *h != under);
            let was = e
                .was
                .iter()
                .map(|k| {
                    // A letter key as the caps write it: ⇧⌘O.
                    let mut s = keymap::symbols(k);
                    let last = s.chars().last().filter(char::is_ascii_lowercase);
                    let alone = s.chars().rev().nth(1).is_none_or(|c| !c.is_alphanumeric());
                    if let (Some(c), true) = (last, alone) {
                        s.pop();
                        s.push(c.to_ascii_uppercase());
                    }
                    s
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let waiting = self.recording == Some(name);
            let clash = e.clash.clone();
            // A clash is a warning glyph and the other command; its sentence is the tooltip (#193).
            let also = clash.as_ref().map(|(key, other)| {
                let tip = gpui::SharedString::from(format!(
                    "{} is also {other}'s; yours wins",
                    keys::text(&keymap::symbols(key))
                ));
                div()
                    .id(gpui::SharedString::from(format!("key-clash-{name}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(11.))
                    .text_color(theme::warning())
                    .child(
                        icons::icon("triangle-alert")
                            .size(px(13.))
                            .text_color(theme::warning()),
                    )
                    .tip(tip)
            });
            // The key pressed while the row waits, and whose it is if another command's (round 74 A3).
            let pressed = waiting.then(|| self.recorded.clone()).flatten();
            let taken = pressed.as_ref().and_then(|k| {
                cx.global::<Keymap>()
                    .entries()
                    .into_iter()
                    .find(|o| o.name != name && o.keys.iter().any(|ok| ok == k))
                    .map(|o| o.label)
            });
            let keys = e.keys.iter().map(|k| {
                div()
                    .id(gpui::SharedString::from(format!("key-{name}-{k}")))
                    .when(waiting, |s| s.opacity(0.5).line_through())
                    .child(keys::cap_one(&keymap::symbols(k)))
            });
            let group = gpui::SharedString::from(format!("key-row-{name}"));
            let picked = sel == Some(name);
            // A row of its group's card, as Settings' rows are (The Design's 231): the one the keyboard is on lit, an
            // accent bar at its start; the card's first and last row rounded inside its corners, so neither the fill
            // nor the bar runs past them (the owner, 2026-12-22).
            let row = div()
                .id(group.clone())
                .group(group.clone())
                .flex()
                .items_center()
                .gap_3()
                .min_h(px(40.))
                .pr(px(12.))
                .pl(px(if picked { 14. } else { 16. }))
                .when(first, |s| {
                    s.rounded_t(px(artoo_ui_kit::tokens::RADIUS_MD - 1.))
                })
                .when(last, |s| {
                    s.rounded_b(px(artoo_ui_kit::tokens::RADIUS_MD - 1.))
                })
                .when(waiting, |s| s.bg(theme::hover()))
                .when(picked, |s| {
                    s.bg(theme::selected())
                        .border_l_2()
                        .border_color(theme::accent())
                })
                .when(!picked, |s| s.hover(|s| s.bg(theme::hover())))
                // A double click records in place (round 74 A3).
                .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                    this.keys_sel = Some(name);
                    if e.click_count() > 1 && this.recording != Some(name) {
                        this.record_keys_of(name, cx);
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(super::hover::cut(
                            gpui::SharedString::from(format!("key-label-{}", e.name)),
                            e.label,
                        ))
                        .children(e.changed.then(|| {
                            div()
                                .flex_none()
                                .size(px(6.))
                                .rounded_full()
                                .bg(theme::accent())
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .min_w(px(200.))
                        .flex()
                        .justify_end()
                        .items_center()
                        .gap(px(6.))
                        .when(!waiting, |s| s.children(also))
                        // Reset, a glyph before the keys, the keys it goes back to in its tooltip (round 74 A3).
                        .when(!waiting && e.changed, |s| {
                            s.child(
                                artoo_ui_kit::components::icon_button(
                                    ("key-reset", ix),
                                    "rotate-ccw",
                                    artoo_ui_kit::components::Size::Inner,
                                )
                                .tip(if was.is_empty() {
                                    "Reset: no key".to_owned()
                                } else {
                                    format!("Reset to {}", keys::text(&was))
                                })
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        keymap::set(name, None, cx);
                                        this.refresh_menus(cx);
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        // The keys, struck while the row records; a click on them records (round 74 A3).
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!("key-keys-{name}")))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .cursor_pointer()
                                .children(keys)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.keys_sel = Some(name);
                                    this.record_keys_of(name, cx);
                                })),
                        )
                        .children(taken.map(|other| {
                            let key = pressed.as_deref().map(keymap::symbols).unwrap_or_default();
                            div()
                                .id(gpui::SharedString::from(format!("key-taken-{name}")))
                                .child(
                                    icons::icon("triangle-alert")
                                        .size(px(13.))
                                        .text_color(theme::warning()),
                                )
                                .tip(format!("{} is {other}'s: ↵ takes it", keys::text(&key)))
                        }))
                        .when(waiting, |s| {
                            s.child(
                                div()
                                    .id(gpui::SharedString::from(format!("key-recording-{name}")))
                                    .h(px(24.))
                                    .min_w(px(56.))
                                    .px(px(6.))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .rounded(px(artoo_ui_kit::tokens::RADIUS_SM))
                                    .border_1()
                                    .border_color(theme::focus())
                                    .child(
                                        div()
                                            .flex_none()
                                            .size(px(6.))
                                            .rounded_full()
                                            .bg(theme::removed()),
                                    )
                                    .children(
                                        pressed
                                            .as_deref()
                                            .map(|k| keys::cap_one(&keymap::symbols(k))),
                                    )
                                    .when(pressed.is_none(), |s| {
                                        s.text_size(px(12.))
                                            .text_color(theme::faint())
                                            .child("Press a key")
                                    })
                                    .tip("↵ keeps · esc cancels · ⌫ clears"),
                            )
                        })
                        .when(!waiting && e.keys.is_empty(), |s| {
                            s.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme::faint())
                                    .child("no key"),
                            )
                        }),
                );
            (under, row.into_any_element())
        });
        // Each heading's rows a card under it (Move · Comment · Find · View · Requests · App).
        let mut groups: Vec<(artoo_shell_api::Heading, Vec<gpui::AnyElement>)> = Vec::new();
        for (under, row) in rows {
            match groups.last_mut() {
                Some((at, rows)) if *at == under => rows.push(row),
                _ => groups.push((under, vec![row])),
            }
        }
        let rows = groups.into_iter().map(|(under, rows)| {
            artoo_ui_kit::controls::settings_group(Some(under.words().into()), rows).mt(px(18.))
        });
        div()
            .flex()
            .flex_col()
            .child(tools)
            .child(div().pb(px(8.)).child(self.render_field(
                "keys-filter",
                super::lists::Field::Keys,
                if crate::platform::MAC {
                    "Filter by name or key — mark, ⌘B, cmd-b"
                } else {
                    "Filter by name or key — mark, Ctrl+B, ctrl-b"
                },
                cx,
            )))
            .children(rows)
            .children((count == 0).then(|| {
                div()
                    .py(px(12.))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child("No action by that name or key.")
            }))
    }

    /// The key pressed while Settings → Keyboard waits for one.
    pub(super) fn record_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let Some(name) = self.recording.take() else {
            return;
        };
        let key = &event.keystroke;
        let plain = !(key.modifiers.platform
            || key.modifiers.alt
            || key.modifiers.control
            || key.modifiers.shift);
        // By keys: what was pressed becomes the filter, as the app writes keys.
        if name == BY_KEYS {
            if !(plain && key.key == "escape") {
                // A letter key as the caps write it: ⌘B.
                let mut spec = super::keymap::symbols(&key.unparse());
                if spec.chars().last().is_some_and(|c| c.is_ascii_lowercase())
                    && spec
                        .chars()
                        .rev()
                        .nth(1)
                        .is_none_or(|c| !c.is_alphanumeric())
                {
                    let last = spec.pop().map(|c| c.to_ascii_uppercase());
                    spec.extend(last);
                }
                self.keys_filter = super::keys::text(&spec).into_owned();
                self.keys_exact = true;
            }
            return cx.notify();
        }
        // The key pressed waits in the row; ↵ keeps it, esc cancels, ⌫ leaves the command no key (round 74 A3).
        match key.key.as_str() {
            "escape" if plain => {
                self.recorded = None;
            }
            "backspace" if plain => {
                self.recorded = None;
                super::keymap::set(name, Some(Vec::new()), cx);
            }
            "enter" if plain => match self.recorded.take() {
                Some(k) => super::keymap::set(name, Some(vec![k]), cx),
                None => self.recording = Some(name),
            },
            _ => {
                self.recorded = Some(key.unparse());
                self.recording = Some(name);
                return cx.notify();
            }
        }
        self.refresh_menus(cx);
        cx.notify();
    }

    /// Rebuilds the menu bar once the current event is over: macOS matches a menu key equivalent
    /// against the new menus at once, and the action it fires must not find the workspace still
    /// being updated (a crash when a recorded key was also a new menu shortcut).
    pub(super) fn refresh_menus(&self, cx: &mut Context<Self>) {
        let options = self.view_options(cx);
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(50))
                .await;
            cx.update(|cx| super::commands::set_menus(&options, cx));
        })
        .detach();
    }
}

/// What `Workspace::recording` holds while By keys waits for the keys to filter by.
pub(super) const BY_KEYS: &str = "\u{0}by keys";

/// Whether a keyboard row answers `query` (lower case): every word in its name, or a key written
/// as the app writes it (`⌘B`) or as GPUI does (`cmd-b`).
fn matches_keys(e: &super::keymap::Entry, query: &str, exact: bool) -> bool {
    if query.is_empty() {
        return true;
    }
    let written = |k: &String| super::keys::text(&super::keymap::symbols(k)).to_lowercase();
    if exact {
        return e.keys.iter().any(|k| written(k) == query);
    }
    let label = e.label.to_lowercase();
    query.split_whitespace().all(|w| label.contains(w))
        || e.keys
            .iter()
            .any(|k| k.contains(query) || written(k).contains(query))
}

/// A command as Settings → Keyboard names it: the menu's or ⌘K's words, the name the keymap gives it
/// (`Approve request`, what a clash says), its id (its heading).
struct KeyName {
    said: String,
    was: String,
    heading: artoo_shell_api::Heading,
}

/// Every command's `KeyName`, by its keymap name (`ApproveRequest`).
fn key_names(cx: &App) -> std::collections::HashMap<&'static str, KeyName> {
    artoo_shell_api::actions(cx)
        .iter()
        .map(|a| {
            let name = artoo_shell_api::short(a.act.name());
            let was = super::keymap::label(name);
            let said = match (a.words, &a.menu) {
                (Some(words), _) => words.trim_end_matches('…').to_owned(),
                // The menu's Title Case said as a sentence: `Next Open Item`, Next open item.
                (None, Some(m)) => sentence(m.words.trim_end_matches('…')),
                (None, None) => was.clone(),
            };
            (
                name,
                KeyName {
                    said,
                    was,
                    heading: a.heading,
                },
            )
        })
        .collect()
}

/// Which heading a command goes under: its action's (#193); one not offered as an action, the app's.
fn heading(
    name: &str,
    named: &std::collections::HashMap<&'static str, KeyName>,
) -> artoo_shell_api::Heading {
    named
        .get(name)
        .map_or(artoo_shell_api::Heading::App, |n| n.heading)
}

/// `Title Case Words` as a sentence: the first word as it is, the others lower case but a name's (`GitLab`, `PR`).
fn sentence(title: &str) -> String {
    title
        .split(' ')
        .enumerate()
        .map(|(i, w)| {
            let named = w.chars().skip(1).any(char::is_uppercase);
            if i == 0 || named {
                w.to_owned()
            } else {
                w.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_pressed_matches_only_that_key() {
        let entry = |keys: &[&str]| super::super::keymap::Entry {
            name: "X",
            label: "Switch branch".into(),
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
            changed: false,
            was: Vec::new(),
            clash: None,
        };
        let pressed = super::super::keys::text("⌘B").to_lowercase();
        assert!(matches_keys(&entry(&["cmd-b"]), &pressed, true));
        assert!(!matches_keys(&entry(&["cmd-shift-b"]), &pressed, true));
        // Typed, it is a part of a key or of the name: ⇧ on a Mac, shift on Windows and Linux.
        let typed = super::super::keys::text("⇧").to_lowercase();
        assert!(matches_keys(&entry(&["cmd-shift-b"]), &typed, false));
        assert!(!matches_keys(&entry(&["cmd-b"]), &typed, false));
        assert!(matches_keys(&entry(&[]), "branch", false));
    }

    #[test]
    fn a_title_is_said_as_a_sentence() {
        assert_eq!(sentence("Next Open Item"), "Next open item");
        assert_eq!(sentence("Open in GitLab"), "Open in GitLab");
    }
}
