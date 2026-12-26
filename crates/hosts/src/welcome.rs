//! Connect GitLab or GitHub, a way into the welcome (#54; Design rounds 98 and 99): the account a CLI on this computer
//! is signed in with on one card, every other way under Other ways — the browser for github.com and gitlab.com, another
//! host with its token. That one is a form: a host typed as one likes, a token pasted, kept for that host and asked who
//! it is; a token the host refuses is taken back. Its two fields are the tab's inputs.

use crate::card::{self, Mark};
use crate::connect;
use crate::panel::{Panel, cli_word};
use artoo_core::git::WebRemote;
use artoo_hosts_api::connect::Here;
use artoo_shell_api::welcome::{Card, Field, Shown, Tone, Way};
use artoo_shell_api::{Frame, Input, Parts, Toast, Typed};
use artoo_ui_kit::components::{Kind, Size, button_with};
use artoo_ui_kit::input::{self, Area, Edit, Look};
use artoo_ui_kit::px;
use gpui::{AnyElement, App, AppContext, ClickEvent, Context, Entity, Keystroke, div, prelude::*};
use std::rc::Rc;

/// The host's field, one of the tab's inputs.
const HOST: &str = "hosts.welcome-host";
/// The token's field.
const TOKEN: &str = "hosts.welcome-token";

/// The card's state in one tab.
struct Connecting {
    frame: Rc<dyn Frame>,
    open: bool,
    /// The accounts the CLIs on this computer are signed in with, once looked for.
    found: Option<Vec<(WebRemote, connect::Way)>>,
    /// Every way listed (Other ways).
    all: bool,
    /// Another host: its form, in the ways' place.
    form: bool,
    /// A sign-in in the browser under way.
    signing: Option<Entity<Panel>>,
    host: String,
    host_area: Area,
    token: String,
    token_area: Area,
    /// What the last check said: who the token is, or why not.
    said: Option<Result<String, String>>,
    busy: bool,
}

/// `host` as typed — `gitlab.example.com`, `https://gitlab.example.com/` — as a remote to check a token against:
/// GitHub's for `github.com`, else a GitLab host's.
fn remote_of(host: &str) -> Option<WebRemote> {
    let host = host.trim();
    let host = host
        .split_once("://")
        .map_or(host, |(_, rest)| rest)
        .trim_end_matches('/');
    let host = if host.is_empty() { "gitlab.com" } else { host };
    (!host.contains(char::is_whitespace)).then(|| WebRemote {
        base: format!("https://{host}/-/-"),
        github: host == "github.com",
    })
}

impl Connecting {
    /// The card opened: this computer looked at once a run; with nothing on it, the form.
    fn open_card(&mut self, cx: &mut Context<Self>) {
        self.open = true;
        self.said = None;
        self.all = false;
        self.form = false;
        self.signing = None;
        cx.notify();
        if self.found.is_some() {
            return self.form_when_alone(cx);
        }
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { connect::cli_hosts() })
                .await;
            this.update(cx, |this, cx| {
                this.found = Some(found);
                if this.open {
                    this.form_when_alone(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// No account here and no browser to sign in with: another host's form is the only way.
    fn form_when_alone(&mut self, cx: &mut Context<Self>) {
        if self.alone() {
            self.open_form(cx);
        }
    }

    fn alone(&self) -> bool {
        self.found.as_ref().is_none_or(Vec::is_empty) && in_browser().is_empty()
    }

    fn open_form(&mut self, cx: &mut Context<Self>) {
        self.form = true;
        self.said = None;
        self.take(HOST, cx);
    }

    /// Continue: the host's token is its CLI's, where it is.
    fn go_on(&mut self, remote: &WebRemote, way: &connect::Way, cx: &mut Context<Self>) {
        let host = crate::hosts::of(remote).api_host();
        connect::set_note(&host, |n| {
            n.way = Some(way.via.key().to_owned());
            n.disabled = false;
        });
        crate::team::signed_in(&host, cx);
        let who = (way.user.as_ref()).map_or_else(String::new, |u| format!(" as @{u}"));
        self.connected(format!("Connected{who}"), cx);
    }

    fn connected(&mut self, said: String, cx: &mut Context<Self>) {
        self.frame.toast(Toast::new(said).success(), cx);
        self.close(cx);
    }

    /// Sign in: the browser's, its card in the ways' place until it is done or cancelled.
    fn sign_in(&mut self, remote: WebRemote, cx: &mut Context<Self>) {
        let frame = self.frame.clone();
        let panel = cx.new(|_| Panel::new(frame));
        let this = cx.entity().downgrade();
        panel.update(cx, |panel, cx| {
            panel.done = Some(Rc::new(move |said, cx| {
                let (this, said) = (this.clone(), said.unwrap_or_default());
                // Told from inside the panel's own update, which the card reads.
                cx.defer(move |cx| {
                    this.update(cx, |c, cx| {
                        c.connected(said.lines().next().unwrap_or("Connected").to_owned(), cx)
                    })
                    .ok();
                });
            }));
            panel.at(
                Here {
                    root: None,
                    web: Some(remote),
                    typing: false,
                },
                cx,
            );
            panel.sign_in(cx);
        });
        cx.observe(&panel, |_, _, cx| cx.notify()).detach();
        self.signing = Some(panel);
        cx.notify();
    }

    /// The ways in the buttons' place: the account found on its card, or every way as a row.
    fn ways(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut why = None;
        if let Some(panel) = self.signing.clone() {
            if let Some(card) = panel.update(cx, |p, cx| p.signing_card(cx)) {
                return div().w(px(card::CARD)).child(card).into_any_element();
            }
            why = panel.read(cx).failed().map(card::why);
        }
        let Some(found) = self.found.clone() else {
            let waits = card::waits("Looking on this computer…".to_owned());
            return self.around(card::card().child(waits), None, cx);
        };
        if let Some((remote, way)) = found.first().filter(|_| !self.all).cloned() {
            let host = crate::hosts::of(&remote).host();
            let user = way.user.as_ref().map(|u| format!("@{u}"));
            let name = way.name.clone().or(user).unwrap_or_else(|| host.clone());
            let sub = format!("{host} · signed in to the {}", cli_word(&remote));
            let body = card::card()
                .children(why)
                .child(card::who(Mark::Face(name.clone()), name, sub))
                .child(card::wide("connect-go", None, "Continue", false).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.go_on(&remote, &way, cx)),
                ));
            return self.around(body, Some(false), cx);
        }
        let mut list = card::list();
        let mut first = true;
        for (i, (remote, way)) in found.iter().cloned().enumerate() {
            let host = crate::hosts::of(&remote).host();
            let face = way.name.clone().or(way.user.clone()).unwrap_or_default();
            let sub = format!("Signed in to the {}", cli_word(&remote));
            let kind = if i == 0 {
                Kind::Primary
            } else {
                Kind::Outlined
            };
            list = list.child(
                card::row(
                    ("welcome-found", i),
                    Mark::Face(face),
                    host,
                    sub,
                    false,
                    first,
                )
                .child(
                    button_with(("welcome-go-on", i), kind, Size::Row, None, "Continue").on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.go_on(&remote, &way, cx)
                        }),
                    ),
                ),
            );
            first = false;
        }
        for (i, remote) in in_browser().into_iter().enumerate() {
            let host = crate::hosts::of(&remote).host();
            let sub = "In your browser".to_owned();
            list = list.child(
                card::row(
                    ("welcome-web", i),
                    Mark::Glyph("globe"),
                    host,
                    sub,
                    false,
                    first,
                )
                .child(
                    button_with(
                        ("welcome-sign-in", i),
                        Kind::Outlined,
                        Size::Row,
                        None,
                        "Sign in",
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.sign_in(remote.clone(), cx),
                    )),
                ),
            );
            first = false;
        }
        let (another, sub) = ("Another host", "GitLab or GitHub, with a token");
        list = list.child(
            card::row(
                "welcome-another",
                Mark::Glyph("pull-request"),
                another.to_owned(),
                sub.to_owned(),
                false,
                first,
            )
            .child(
                button_with("welcome-add", Kind::Outlined, Size::Row, None, "Add")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_form(cx))),
            ),
        );
        let body = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(why)
            .child(list);
        // With no account here the list is all there is.
        self.around(body, (!found.is_empty()).then_some(true), cx)
    }

    /// `body` at the card's width, Back under it, and Other ways or Fewer ways (`open`).
    fn around(
        &self,
        body: impl IntoElement,
        open: Option<bool>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .w(px(card::CARD))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .child(div().w_full().child(body))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        button_with("welcome-back", Kind::Outlined, Size::Row, None, "Back")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx))),
                    )
                    .children(open.map(|open| {
                        card::more(open).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.all = !open;
                                cx.notify();
                            },
                        ))
                    })),
            )
            .into_any_element()
    }

    /// Field `input` given the keyboard, its caret at the end of its text.
    fn take(&mut self, input: &'static str, cx: &mut Context<Self>) {
        match input {
            HOST => self.host_area = Area::default(),
            _ => self.token_area = Area::default(),
        }
        self.frame.take_keyboard(input, cx);
        cx.notify();
    }

    /// Back from the form: to the ways, when there are others.
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.alone() {
            return self.close(cx);
        }
        self.form = false;
        self.said = None;
        self.frame.leave_keyboard(HOST, cx);
        self.frame.leave_keyboard(TOKEN, cx);
        cx.notify();
    }

    /// The buttons again, what was typed kept.
    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.form = false;
        self.signing = None;
        self.said = None;
        self.frame.leave_keyboard(HOST, cx);
        self.frame.leave_keyboard(TOKEN, cx);
        cx.notify();
    }

    /// A key in field `input`: ↵ in the host's goes to the token, in the token's connects; esc goes back to the
    /// ways.
    fn key(&mut self, input: &'static str, key: &Keystroke, cx: &mut Context<Self>) -> Typed {
        let (text, area) = match input {
            HOST => (&mut self.host, &mut self.host_area),
            _ => (&mut self.token, &mut self.token_area),
        };
        match input::edit(text, &mut area.edit, key, cx) {
            Edit::Escape => {
                self.back(cx);
                return Typed::Leave;
            }
            Edit::Enter { .. } if input == HOST => self.take(TOKEN, cx),
            Edit::Enter { .. } => self.connect(cx),
            Edit::Changed | Edit::Selected | Edit::Ignored => {}
        }
        cx.notify();
        Typed::Kept
    }

    /// The token kept for the host, then asked who it is; a token the host refuses is taken back.
    fn connect(&mut self, cx: &mut Context<Self>) {
        let Some(remote) = remote_of(&self.host) else {
            self.said = Some(Err("That does not look like a host.".to_owned()));
            return cx.notify();
        };
        let host = artoo_hosts_api::get(cx).of(&remote);
        let token = self.token.trim().to_owned();
        if token.len() < 8 || token.contains(char::is_whitespace) {
            self.said = Some(Err("That does not look like a token.".to_owned()));
            return cx.notify();
        }
        if let Err(e) = host.save_token(&token) {
            self.said = Some(Err(format!("{e:#}")));
            return cx.notify();
        }
        self.said = None;
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let check = host.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let who = check.me()?;
                    Ok::<_, anyhow::Error>(match check.token_info() {
                        Some(info) => format!("{who} · {info}"),
                        None => who,
                    })
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(who) => {
                        crate::team::signed_in(&host.api_host(), cx);
                        this.said = Some(Ok(who));
                        this.token.clear();
                        this.frame.leave_keyboard(TOKEN, cx);
                    }
                    Err(e) => {
                        host.forget_token();
                        this.said = Some(Err(format!("{e:#}")));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The card, while it is open.
    fn card(&mut self, typing: Option<&'static str>, cx: &mut Context<Self>) -> Option<Shown> {
        if !self.open {
            return None;
        }
        if !self.form {
            return Some(Shown::Own(self.ways(cx)));
        }
        let this = cx.entity().downgrade();
        let field = |input: &'static str| {
            let active = typing == Some(input);
            let (text, area, placeholder, mask, of): (
                _,
                _,
                _,
                _,
                fn(&mut Self) -> Option<&mut Area>,
            ) = match input {
                HOST => (
                    &self.host,
                    &self.host_area,
                    "gitlab.com · github.com · gitlab.example.com",
                    false,
                    |c| Some(&mut c.host_area),
                ),
                _ => (
                    &self.token,
                    &self.token_area,
                    "Paste your token",
                    true,
                    |c| Some(&mut c.token_area),
                ),
            };
            let look = Look {
                mask,
                ..Default::default()
            };
            (
                active,
                area.field_look_of(text, active, placeholder, look, of, this.clone())
                    .into_any_element(),
            )
        };
        let ((host_active, host), (token_active, token)) = (field(HOST), field(TOKEN));
        let page = remote_of(&self.host).map(|r| artoo_hosts_api::get(cx).of(&r).token_page());
        let done = matches!(self.said, Some(Ok(_)));
        let (back, go) = (this.clone(), this.clone());
        Some(Shown::Card(Card {
            title: "Connect GitLab or GitHub",
            text: "",
            fields: vec![
                Field {
                    label: "Host",
                    glyph: None,
                    link: None,
                    id: "welcome-host",
                    input: HOST,
                    active: host_active,
                    inside: host,
                },
                Field {
                    label: "Personal access token",
                    glyph: None,
                    link: page.map(|page| {
                        let open: artoo_shell_api::welcome::Press =
                            Rc::new(move |_, cx| cx.open_url(&page));
                        ("welcome-token-page", "Create one ↗", open)
                    }),
                    id: "welcome-token",
                    input: TOKEN,
                    active: token_active,
                    inside: token,
                },
            ],
            said: match (&self.said, self.busy) {
                (_, true) => Some(("Checking…".to_owned(), Tone::Muted)),
                (Some(Ok(text)), _) => Some((format!("✓ Signed in as {text}"), Tone::Good)),
                (Some(Err(e)), _) => Some((e.clone(), Tone::Bad)),
                _ => None,
            },
            foot: None,
            back: Rc::new(move |_, cx| {
                back.update(cx, |c, cx| c.back(cx)).ok();
            }),
            go: if done {
                (
                    "welcome-done",
                    "Done",
                    Rc::new(move |_, cx| {
                        go.update(cx, |c, cx| c.close(cx)).ok();
                    }),
                )
            } else {
                (
                    "welcome-check",
                    "Connect",
                    Rc::new(move |_, cx| {
                        go.update(cx, |c, cx| c.connect(cx)).ok();
                    }),
                )
            },
        }))
    }
}

/// The hosts signed in to in the browser, where Artoo has an application (`crate::browser`).
fn in_browser() -> Vec<WebRemote> {
    ["github.com", "gitlab.com"]
        .into_iter()
        .filter_map(remote_of)
        .filter(|remote| crate::browser::app(remote).is_some())
        .collect()
}

/// Field `id` of the card as the tab's input.
fn input(connecting: &Entity<Connecting>, id: &'static str) -> Input {
    let (open, key, selected) = (
        connecting.downgrade(),
        connecting.downgrade(),
        connecting.downgrade(),
    );
    Input {
        id,
        open: Rc::new(move |cx| {
            open.upgrade()
                .is_some_and(|c| c.read(cx).open && c.read(cx).form)
        }),
        key: Rc::new(move |event, _, cx| {
            key.update(cx, |c, cx| c.key(id, &event.keystroke, cx))
                .unwrap_or(Typed::Kept)
        }),
        // Going elsewhere keeps the card open, as esc does not.
        left: Rc::new(|_| {}),
        // A token is not copied out of its field.
        selected: Rc::new(move |cx| {
            let c = selected.upgrade()?;
            let c = c.read(cx);
            (id == HOST)
                .then(|| c.host_area.edit.selected_text().map(str::to_owned))
                .flatten()
        }),
        caret: Rc::new(|_| true),
    }
}

/// A tab's card: its way into the welcome, its two fields, and what a snapshot opens of it (`welcome-connect`).
pub(crate) fn parts(frame: Rc<dyn Frame>, cx: &mut App) -> Parts {
    let connecting = cx.new(|_| Connecting {
        frame: frame.clone(),
        open: false,
        found: None,
        all: false,
        form: false,
        signing: None,
        host: String::new(),
        host_area: Area::default(),
        token: String::new(),
        token_area: Area::default(),
        said: None,
        busy: false,
    });
    // Drawn inside the tab: a change draws the tab again.
    let redraw = frame.clone();
    cx.observe(&connecting, move |_, cx| redraw.redraw(cx))
        .detach();
    // The way's card holds it: it lives as long as the tab's parts.
    let (go, card, snap) = (
        connecting.downgrade(),
        connecting.clone(),
        connecting.downgrade(),
    );
    Parts {
        inputs: vec![input(&connecting, HOST), input(&connecting, TOKEN)],
        ways: vec![Way {
            id: "welcome-connect",
            icon: "pull-request",
            title: "Connect GitLab or GitHub",
            text: "Your review requests and inbox, from a token",
            order: 2,
            go: Rc::new(move |_, cx| {
                go.update(cx, |c, cx| c.open_card(cx)).ok();
            }),
            card: Rc::new(move |typing, cx| card.update(cx, |c, cx| c.card(typing, cx))),
        }],
        snapshots: vec![(
            "welcome-connect",
            Rc::new(move |_, cx| {
                snap.update(cx, |c, cx| c.open_card(cx)).ok();
            }),
        )],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_is_read_however_it_is_typed() {
        let base = |h: &str| remote_of(h).map(|r| (r.base, r.github));
        assert_eq!(
            base("https://gitlab.example.com/"),
            Some(("https://gitlab.example.com/-/-".to_owned(), false))
        );
        assert_eq!(
            base("github.com"),
            Some(("https://github.com/-/-".to_owned(), true))
        );
        assert_eq!(base(""), Some(("https://gitlab.com/-/-".to_owned(), false)));
        assert_eq!(base("a b"), None);
    }
}
