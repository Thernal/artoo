//! Settings → Notifications (#196, Design round 6 M4, round 7 K2, round 90 A2): macOS's refusal said apart with the
//! way to its settings, System notifications, every kind of notice by its source in a card with its three ticks —
//! Inbox, Banner, Sound, their columns glyphs over the cards (the app's sources first, then a group per plugin under
//! its name and a plug) —, and the Dock's count. The kinds are the registry's (`artoo_shell_api::notices`); what the
//! person turns is kept there.

use super::{Workspace, px, theme};
use artoo_shell_api::notices::{self, Channel, Kind, Source};
use artoo_ui_kit::controls::switch;
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::icons;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, prelude::*};

/// The section's id and place: after General.
pub(super) const NOTIFICATIONS: &str = "notifications";

/// A column's width, and its head's glyph and long hover.
const COLUMN: f32 = 48.;
const COLUMNS: [(Column, &str, &str); 3] = [
    (
        Column::Inbox,
        "inbox",
        "Inbox: it waits there until you are done with it",
    ),
    (
        Column::Banner,
        "bell",
        "A banner: a toast while Artoo is in front, the system's notification while no window is",
    ),
    (
        Column::Sound,
        "volume",
        "A sound: the system's alert sound as it comes",
    ),
];

/// A column of the table and the channels its tick turns (Design round 90, A2): the banner is the toast and the
/// system's notification at once, what pops up wherever you are.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Column {
    Inbox,
    Banner,
    Sound,
}

impl Column {
    fn channels(self) -> &'static [Channel] {
        match self {
            Column::Inbox => &[Channel::Inbox],
            Column::Banner => &[Channel::Toast, Channel::System],
            Column::Sound => &[Channel::Sound],
        }
    }
}

/// The names of Notifications' own rows, as Settings' search finds them (#203).
pub(super) const SYSTEM_NOTIFICATIONS: &str = "System notifications";
pub(super) const DOCK_COUNT: &str = "Count on the Dock icon";

impl Workspace {
    /// What macOS says of Artoo's notifications, asked again off the window's thread: as the section opens and as
    /// System notifications is turned on.
    pub(super) fn read_notices_allowed(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some() {
            // A snapshot draws the refusal when asked to, System notifications on; it asks the system nothing.
            if std::env::var_os("ARTOO_SNAPSHOT_NOTICES_REFUSED").is_some() {
                self.notices_allowed = Some(false);
                self.change_settings(|this| this.settings.system_notifications = true, cx);
            }
            return;
        }
        cx.spawn(async move |this, cx| {
            let allowed = cx
                .background_executor()
                .spawn(async { crate::platform::notifications_allowed() })
                .await;
            this.update(cx, |this, cx| {
                if this.notices_allowed != allowed {
                    this.notices_allowed = allowed;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn render_notice_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let refused = self.notices_allowed == Some(false) && self.settings.system_notifications;
        div()
            .flex()
            .flex_col()
            .gap(px(28.))
            .children(refused.then(macos_refuses))
            // While macOS refuses, its banner stands in the switch's place: the switch would turn nothing (The
            // Design's 214).
            .children(
                (!refused)
                    .then(|| artoo_ui_kit::controls::settings_card([self.notice_system_row(cx)])),
            )
            .child(self.notice_table(cx))
            .children(
                self.dock_row(cx)
                    .map(|row| artoo_ui_kit::controls::settings_card([row])),
            )
            .into_any_element()
    }

    /// System notifications' row: its switch, and when it reaches the system (here, and Settings' search, #203);
    /// macOS's refusal is said apart, over it (`macos_refuses`).
    pub(super) fn notice_system_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let system = switch("system-notifications", self.settings.system_notifications).on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.set_system_notifications(!this.settings.system_notifications, cx)
            }),
        );
        artoo_ui_kit::controls::setting_row(
            SYSTEM_NOTIFICATIONS,
            SYSTEM_NOTIFICATIONS,
            "A banner reaches the system's notifications while no Artoo window is in front.",
            system,
            None,
        )
        .into_any_element()
    }

    /// Every kind of notice by its source, on each column (Settings → Notifications): the columns' glyphs, then a
    /// card a source.
    fn notice_table(&self, cx: &mut Context<Self>) -> AnyElement {
        let sources = notices::sources(cx);
        let mut table = div().flex().flex_col().gap(px(28.));
        let mut rows = 0;
        let mut groups = Vec::new();
        // The plugins' groups come after the app's own, each marked with a plug.
        for source in &sources {
            let mut kinds = Vec::new();
            for kind in &source.kinds {
                kinds.push(kind_row(kind, rows, cx));
                rows += 1;
            }
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .child(group_head(source))
                    .child(artoo_ui_kit::controls::settings_card(kinds)),
            );
        }
        // The glyphs stand over the first card, under nothing else.
        let mut groups = groups.into_iter();
        if let Some(first) = groups.next() {
            table = table.child(div().flex().flex_col().child(head()).child(first));
        }
        table.children(groups).into_any_element()
    }

    /// The count on the Dock icon's row, on macOS (here, and Settings' search, #203).
    pub(super) fn dock_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dock = switch("dock-count", self.settings.dock_count)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.flip_dock_count(cx)));
        crate::platform::MAC.then(|| super::settings::item(DOCK_COUNT, "", dock).into_any_element())
    }

    /// The count on the Dock icon turned the other way.
    pub(super) fn flip_dock_count(&mut self, cx: &mut Context<Self>) {
        self.change_settings(
            |this| this.settings.dock_count = !this.settings.dock_count,
            cx,
        );
        self.dock_count(cx);
    }

    /// System notifications turned on or off: on, macOS asks for its permission (where it has one) and is asked
    /// whether it gave it.
    pub(super) fn set_system_notifications(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_settings(|this| this.settings.system_notifications = on, cx);
        if on {
            super::system_notes::identify(cx);
            cx.show_system_notification(gpui::SystemNotification {
                tag: "system-notifications-on".into(),
                title: "Notifications are on".into(),
                body: "Artoo tells you here what comes while it is in the background.".into(),
                actions: Vec::new(),
            });
            self.read_notices_allowed(cx);
        }
    }

    /// Kind `id`'s `column` turned `on` — each of its channels —, kept for every tab.
    fn turn_notice(&mut self, id: &'static str, column: Column, on: bool, cx: &mut Context<Self>) {
        for channel in column.channels() {
            notices::set(cx, id, *channel, on);
        }
        // The Inbox and its count follow at once.
        self.dock_count(cx);
        cx.notify();
    }
}

/// macOS's refusal (Design round 90, A2, `.ix-off`): said apart on the warning's faint tint and edge, its words the
/// warning's, its sentence the tooltip, Open System Settings beside it.
fn macos_refuses() -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(36.))
        .pl(px(12.))
        .pr(px(8.))
        .py(px(8.))
        .rounded(px(artoo_ui_kit::tokens::RADIUS_MD))
        .border_1()
        .border_color(theme::tint(theme::T::Warning, 22))
        .bg(theme::tint(theme::T::Warning, 8))
        .child(
            div()
                .id("macos-refuses")
                .flex()
                .items_center()
                .gap(px(6.))
                .text_color(theme::attention_text())
                .child(
                    icons::icon("triangle-alert")
                        .size(px(14.))
                        .text_color(theme::attention_text()),
                )
                .child("Off in macOS")
                .tip("macOS has notifications off for Artoo: the Inbox still fills, a banner shows only while Artoo is in front"),
        )
        .child(div().flex_1())
        .child(
            artoo_ui_kit::controls::outline_button("Open System Settings")
                .id("open-notification-settings")
                .on_click(|_: &ClickEvent, _, cx| cx.open_url(crate::platform::NOTIFICATION_SETTINGS)),
        )
        .into_any_element()
}

/// The columns' glyphs over the first card, each with its long hover.
fn head() -> AnyElement {
    let mut row = div()
        .flex()
        .items_center()
        .h(px(28.))
        .pb(px(4.))
        .child(div().flex_1());
    for (column, glyph, tip) in COLUMNS {
        row = row.child(
            div()
                .id(SharedString::from(format!("notices-head-{column:?}")))
                .w(px(COLUMN))
                .flex()
                .justify_center()
                .child(
                    icons::icon(glyph)
                        .size(px(artoo_ui_kit::tokens::ICON_SIZE))
                        .text_color(theme::secondary()),
                )
                .tip(tip),
        );
    }
    // As far from the card's edge as the ticks under it.
    row.pr(px(9.)).into_any_element()
}

/// A source's head over its card: its name, a plugin's with a plug.
fn group_head(source: &Source) -> AnyElement {
    artoo_ui_kit::controls::settings_head(source.name)
        // A plugin's group wears a plug before its name (The Design's 214), its sentence the tooltip: the kit's head
        // puts what it is given after the name, so the row runs the other way, from the start.
        .when(source.guest, |s| {
            s.flex_row_reverse().justify_start().child(
                div()
                    .id(SharedString::from(format!("notices-plug-{}", source.name)))
                    .flex_none()
                    .child(
                        icons::icon("plug")
                            .size(px(13.))
                            .text_color(theme::secondary()),
                    )
                    .tip(format!("A plugin’s: {} declares these kinds", source.name)),
            )
        })
        .into_any_element()
}

/// A kind's row in its source's card: its name, then a tick per column — a dash for the Inbox of a kind with a home
/// of its own. A column is on when any of its channels is; a click turns them all the other way.
fn kind_row(kind: &Kind, ix: usize, cx: &mut Context<Workspace>) -> AnyElement {
    let mut row = div()
        .flex()
        .items_center()
        .h(px(36.))
        .pl(px(16.))
        .pr(px(8.))
        .text_size(px(13.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(theme::body())
                .child(kind.name),
        );
    for (column, _, _) in COLUMNS {
        let cell = div().w(px(COLUMN)).flex().justify_center();
        if column == Column::Inbox && kind.inbox.is_none() {
            row = row.child(
                cell.text_color(theme::faint()).child(
                    div()
                        .id(SharedString::from(format!("notice-{ix}-dash")))
                        .child("–")
                        .tip("Not in the Inbox: it has a place of its own"),
                ),
            );
            continue;
        }
        let on = (column.channels().iter()).any(|c| notices::is_on(cx, kind.id, *c));
        let id = kind.id;
        let tick = artoo_ui_kit::components::checkbox(on)
            .id(SharedString::from(format!("notice-{ix}-{column:?}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.turn_notice(id, column, !on, cx)
            }));
        row = row.child(cell.child(tick));
    }
    row.into_any_element()
}

/// The Dock's count, over every tab (#196): each says its Inbox's unread, the Dock shows their sum.
#[derive(Default)]
struct DockCounts(Vec<(gpui::WeakEntity<Workspace>, usize)>);

impl gpui::Global for DockCounts {}

impl Workspace {
    /// This tab's unread said to the Dock, and the Dock's badge set from every tab's, or taken off.
    pub(super) fn dock_count(&mut self, cx: &mut Context<Self>) {
        let unread = self.inbox_unread(cx);
        let me = cx.weak_entity();
        let on = self.settings.dock_count;
        let counts = cx.default_global::<DockCounts>();
        counts
            .0
            .retain(|(tab, _)| tab.upgrade().is_some() && *tab != me);
        counts.0.push((me, unread));
        let total: usize = counts.0.iter().map(|(_, n)| n).sum();
        crate::platform::dock_badge(if on { total } else { 0 });
    }
}
