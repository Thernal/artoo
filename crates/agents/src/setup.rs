//! Set up's Agents (#143 B): Settings → Agents at its shortest — Claude Code with its profiles and whether each has
//! Artoo, Connect for them all; Codex and Antigravity, each its own. Offered again once to agents connected under
//! GitLance, the name Artoo had, and once to profiles connected before the hook that keeps their chats listening.

use crate::claude::{Link, Parts};
use crate::connect::Connect;
use crate::connect::state;
use crate::{agents, antigravity, claude, codex};
use artoo_agents_api::provider::Provider;
use artoo_core::storage;
use artoo_shell_api::setup::Part;
use artoo_shell_api::{Frame, Toast};
use artoo_ui_kit::discussion::{Kind, button};
use artoo_ui_kit::hover::{self, Hover as _};
use artoo_ui_kit::{ROW_RADIUS, components, icons, px, theme};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Entity, FontWeight, SharedString, div, prelude::*,
};
use std::rc::Rc;

/// Each Claude Code profile (`~/.claude`) and whether Artoo is in it, all its parts; whether Codex has it — looked at as the page
/// opens, its tab is picked and a connect ends.
#[derive(Default)]
struct Seen {
    profiles: Vec<(String, bool)>,
    codex: bool,
    /// Codex has a home here: it was run on this machine.
    codex_here: bool,
    /// Antigravity has all of Artoo's parts; it is on this machine.
    antigravity: bool,
    antigravity_here: bool,
}

impl Seen {
    fn look(&mut self) {
        self.profiles = claude::profiles()
            .iter()
            .map(|p| {
                let whole = Parts::of(p).link() == Link::Whole;
                (crate::connect::profile_name(p), whole)
            })
            .collect();
        self.codex = codex::connected();
        self.codex_here = codex::installed();
        self.antigravity = antigravity::link() == Link::Whole;
        self.antigravity_here = antigravity::installed();
    }
}

/// The part, with the tab's connect.
pub(crate) fn part(connect: Entity<Connect>, frame: Rc<dyn Frame>, cx: &mut App) -> Part {
    let seen = cx.new(|_| Seen::default());
    // A connect ended: whether the profiles have Artoo now.
    let (watched, redraw) = (seen.downgrade(), frame.clone());
    cx.observe(&connect, move |connect, cx| {
        if !connect.read(cx).busy {
            watched.update(cx, |s, _| s.look()).ok();
        }
        redraw.redraw(cx);
    })
    .detach();
    let (done, shown) = (seen.clone(), seen.downgrade());
    Part {
        key: "agents",
        name: "Agents",
        order: 0,
        done: Rc::new(move |cx| {
            let s = done.read(cx);
            s.codex || s.antigravity || s.profiles.iter().any(|(_, on)| *on)
        }),
        body: Rc::new(move |_, cx| body(&seen, &connect, &frame, cx)),
        shown: Some(Rc::new(move |cx| {
            shown.update(cx, |s, _| s.look()).ok();
        })),
        again: Some(Rc::new(|_| {
            // Each once: a profile left as it is is not asked about at every start.
            let once = |file: &str, due: fn() -> bool| {
                let again = storage::read(file).is_empty() && due();
                if again {
                    storage::save(file, "agents offered to connect again\n".to_owned());
                }
                again
            };
            let renamed = once("renamed.txt", agents::connected_as_gitlance);
            let hook = once("agents-hook.txt", claude::connected_without_hook);
            renamed || hook
        })),
    }
}

/// Claude Code with its profiles, Codex, Antigravity — Settings → Agents' rows; each with Connect, which Artoo runs, and the
/// command it runs on a line of its own with a copy button (Design round 73 B4).
fn body(
    seen: &Entity<Seen>,
    connect: &Entity<Connect>,
    frame: &Rc<dyn Frame>,
    cx: &mut App,
) -> AnyElement {
    let server = agents::server_command();
    let claude_cmd = claude::ClaudeCode.add_command(&server);
    let codex_cmd = codex::Codex.add_command(&server);
    let antigravity_cmd = antigravity::Antigravity.add_command(&server);
    let (busy, busy_for, said) = {
        let c = connect.read(cx);
        (c.busy, c.busy_for, c.said.clone().map(|(_, text)| text))
    };
    let s = seen.read(cx);
    // Connect for agent `name`: Artoo runs its command; filled for the one found here and not connected.
    let connect_button =
        |id: &'static str, name: &'static str, label: &'static str, found: bool| {
            let connect = connect.clone();
            button(
                id,
                if busy && busy_for == name {
                    "Connecting…"
                } else {
                    label
                },
                None,
                if found {
                    Kind::Primary(theme::accent())
                } else {
                    Kind::Plain
                },
            )
            .on_click(move |_: &ClickEvent, _, cx| {
                let provider = artoo_agents_api::provider::all(cx)
                    .into_iter()
                    .find(|p| p.name() == name);
                if let Some(provider) = provider {
                    connect.update(cx, |c, cx| c.connect(provider, cx));
                }
            })
            .into_any_element()
        };
    let all_in = !s.profiles.is_empty() && s.profiles.iter().all(|(_, on)| *on);
    let claude_end: AnyElement = if all_in {
        state(
            "setup-claude-state",
            "circle-check",
            "Connected: its chats listen by themselves".into(),
        )
    } else {
        let label = if s.profiles.len() > 1 {
            "Connect all"
        } else {
            "Connect"
        };
        connect_button(
            "setup-connect-claude",
            "Claude Code",
            label,
            !s.profiles.is_empty(),
        )
    };
    let codex_end: AnyElement = if s.codex {
        state(
            "setup-codex-state",
            "circle-check",
            "Ready: a Codex running in a terminal listens by itself".into(),
        )
    } else {
        connect_button("setup-connect-codex", "Codex", "Connect", s.codex_here)
    };
    let antigravity_end: AnyElement = if s.antigravity {
        state(
            "setup-antigravity-state",
            "circle-check",
            "Connected: a chat listens from its next message".into(),
        )
    } else {
        connect_button(
            "setup-connect-antigravity",
            antigravity::AGENT,
            "Connect",
            s.antigravity_here,
        )
    };
    // Claude Code's profiles under its name: a glyph and the folder, cut in its middle, its sentence the tooltip.
    let profiles = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_w_0()
        .text_size(px(12.))
        .text_color(theme::muted())
        .children(s.profiles.iter().enumerate().map(|(ix, (path, on))| {
            div()
                .id(("setup-profile", ix))
                .flex()
                .items_center()
                .gap(px(4.))
                .min_w_0()
                // A short folder keeps all of its name; a long one gives way, in its middle.
                .when(path.chars().count() <= 24, |d| d.flex_none())
                .child(
                    icons::icon(if *on { "circle-check" } else { "circle-dashed" })
                        .size(px(13.))
                        .flex_none()
                        .text_color(if *on { theme::added() } else { theme::faint() }),
                )
                .child(
                    hover::name(("setup-profile-name", ix), path.clone())
                        .font_family(theme::code_font()),
                )
                .tip_two(
                    path.clone(),
                    if *on {
                        "connected: Artoo’s MCP server, skill and hook"
                    } else {
                        "not connected yet, or only in part"
                    },
                )
        }))
        .when(s.profiles.is_empty(), |d| {
            d.child("No profile found in ~/.claude")
        });
    // Connected, it says so where it was found (The Design's 225).
    let under = |found: Option<String>, connected: bool| {
        let found = found.unwrap_or_default();
        div()
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(match connected {
                true => found.replacen("Found in", "Connected in", 1),
                false => found,
            })
    };
    let codex_under = under(codex::Codex.found(), s.codex);
    let antigravity_under = under(antigravity::Antigravity.found(), s.antigravity);
    // An agent's card: its glyph, name and what was found, Connect at the end; the command under them while it is not
    // connected.
    let card = |id: &'static str,
                icon: &'static str,
                name: &'static str,
                under: AnyElement,
                end: AnyElement,
                command: Option<String>| {
        let frame = frame.clone();
        div()
            .id(id)
            .flex()
            .flex_col()
            .rounded(px(10.))
            // Brighter than the dialog it stands on (the owner, 2026-12-22), its command's row the darker.
            .bg(theme::floating())
            .border_1()
            .border_color(theme::island_border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(14.))
                    .pt(px(12.))
                    .pb(px(10.))
                    .child(
                        // The agent's glyph on its tile.
                        div()
                            .flex_none()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(ROW_RADIUS))
                            .bg(theme::hover())
                            .child(icons::icon(icon).size(px(15.)).text_color(theme::muted())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(under),
                    )
                    .child(end),
            )
            .when(command.is_none(), |d| d.pb(px(4.)))
            .children(command.map(|command| {
                let copy = command.clone();
                div()
                    .mx(px(14.))
                    .mb(px(12.))
                    // As tall as The Design's command line (225).
                    // Design's command block (round 92, A2, `.gz-cmd`), as every command is.
                    .p(px(4.))
                    .pl(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::overlay(4))
                    .font_family(theme::code_font())
                    .text_size(px(11.5))
                    .text_color(theme::body())
                    .child(
                        hover::cut(SharedString::from(format!("{id}-command")), command).flex_1(),
                    )
                    .child(
                        components::icon_button(
                            SharedString::from(format!("{id}-copy")),
                            "copy",
                            components::Size::Inner,
                        )
                        .tip("Copy the command")
                        .on_click(move |_: &ClickEvent, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
                            frame.toast(
                                Toast::new("The command is copied: run it in a terminal").success(),
                                cx,
                            );
                        }),
                    )
            }))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme::muted())
                .child("Artoo talks to your coding agents: they show you their work here, and your comments reach them."),
        )
        .child(card(
            "setup-claude",
            "bot",
            "Claude Code",
            profiles.into_any_element(),
            claude_end,
            (!all_in).then_some(claude_cmd),
        ))
        .child(card(
            "setup-codex",
            "terminal",
            "Codex",
            codex_under.into_any_element(),
            codex_end,
            (!s.codex).then_some(codex_cmd),
        ))
        .child(card(
            "setup-antigravity",
            "terminal",
            antigravity::AGENT,
            antigravity_under.into_any_element(),
            antigravity_end,
            (!s.antigravity).then_some(antigravity_cmd),
        ))
        .children(said.map(|said| {
            div()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(said)
        }))
        .into_any_element()
}
