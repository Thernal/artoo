//! GitHub's limit lifted by signing in (Design round 103): what an address without an account may ask of GitHub in an hour
//! is little, and plugins and the update check ask it. The connect panel's card on github.com, wherever the tab is: in
//! the place of the list that could not be read (`Connect::limited`), or over the page (`Connect::lift`, a dialog). Signed
//! in, `team::signed_in` tells whoever waits, and what was asked for before the dialog goes on.

use crate::panel::{self, Drawn, Fields, Panel};
use crate::tokens;
use artoo_core::git::WebRemote;
use artoo_hosts_api::connect::Here;
use artoo_shell_api::{Frame, Overlay, Toast, Typed};
use artoo_ui_kit::components;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, MouseButton, Render, Window, div,
    prelude::*,
};
use std::cell::Cell;
use std::rc::Rc;

type Then = Rc<dyn Fn(&mut App)>;

/// github.com, no repository of it.
fn github() -> WebRemote {
    WebRemote {
        base: "https://github.com/-/-".to_owned(),
        github: true,
    }
}

/// A tab's sign-in to github.com: its panel, and the dialog over the page.
pub(crate) struct Lift {
    frame: Rc<dyn Frame>,
    pub(crate) panel: Entity<Panel>,
    /// The tab's own panel: told too when the tab's host is github.com.
    tab: Entity<Panel>,
    open: Rc<Cell<bool>>,
    then: Option<Then>,
    /// The limit whose page is drawn, until its token's field was given the keyboard, once.
    waits: Option<i64>,
    took: i64,
}

impl Lift {
    pub(crate) fn new(frame: Rc<dyn Frame>, tab: Entity<Panel>, cx: &mut Context<Self>) -> Self {
        let of = frame.clone();
        let panel = cx.new(|_| Panel::apart(of));
        // Drawn inside the tab or over it: a change draws both.
        let redraw = frame.clone();
        cx.observe(&panel, move |l, _, cx| {
            l.take_field(cx);
            redraw.redraw(cx);
            cx.notify();
        })
        .detach();
        let this = cx.entity().downgrade();
        panel.update(cx, |p, _| {
            p.done = Some(Rc::new(move |said, cx| {
                // Told from inside the panel's own update.
                let this = this.clone();
                cx.defer(move |cx| {
                    this.update(cx, |l, cx| l.signed_in(said, cx)).ok();
                });
            }))
        });
        Self {
            frame,
            panel,
            tab,
            open: Rc::default(),
            then: None,
            waits: None,
            took: 0,
        }
    }

    /// Where the tab is, on github.com: git is asked for a token from its folder.
    fn here(&self, typing: bool, cx: &App) -> Here {
        Here {
            root: self.frame.places(cx).root.or_else(tokens::home),
            web: Some(github()),
            typing,
        }
    }

    /// The card in a list's place.
    pub(crate) fn page(
        &mut self,
        until: i64,
        fields: &Fields,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        fields.drawn.set(Drawn::Limit);
        let typing = panel::here(&*self.frame, cx).typing;
        let here = self.here(typing, cx);
        let card = self.panel.update(cx, |p, cx| {
            p.at(here, cx);
            p.look_for_token(cx);
            p.render_limited(until, cx)
        });
        if self.took != until {
            self.waits = Some(until);
            // Known what it asks for already: once this frame is drawn; else as soon as it is (`new`).
            let this = cx.entity().downgrade();
            cx.defer(move |cx| {
                this.update(cx, |l, cx| l.take_field(cx)).ok();
            });
        }
        card
    }

    /// A token to paste is all the page asks for: its field has the keyboard, as on Merge requests.
    fn take_field(&mut self, cx: &mut Context<Self>) {
        if self.waits.is_some() && self.panel.read(cx).asks_for_a_token() {
            self.took = self.waits.take().unwrap_or_default();
            self.panel.update(cx, |p, cx| p.take_field(cx));
        }
    }

    /// The dialog opened; `then` once signed in.
    pub(crate) fn show(&mut self, then: Then, cx: &mut Context<Self>) {
        self.then = Some(then);
        self.open.set(true);
        let here = self.here(true, cx);
        self.panel.update(cx, |p, cx| {
            p.reopen();
            p.over = true;
            p.at(here, cx);
            p.look_for_token(cx);
        });
        self.frame.redraw(cx);
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.open.set(false);
        self.then = None;
        self.panel.update(cx, |p, _| {
            p.reopen();
            p.over = false;
        });
        self.frame.redraw(cx);
        cx.notify();
    }

    /// Signed in: a toast says as whom, the tab reads its requests again when they are GitHub's, and what waited goes on.
    fn signed_in(&mut self, said: Option<String>, cx: &mut Context<Self>) {
        let then = self.then.take();
        self.hide(cx);
        let own = (self.frame.places(cx).web).is_some_and(|web| {
            crate::hosts::of(&web).api_host() == crate::hosts::of(&github()).api_host()
        });
        match self.tab.read(cx).done.clone().filter(|_| own) {
            Some(done) => done(said, cx),
            None => {
                if let Some(said) = said {
                    let (first, about) = match said.split_once('\n') {
                        Some((first, about)) => (first, Some(about.to_owned())),
                        None => (&*said, None),
                    };
                    let first = first.replacen("Connected", "Connected to GitHub", 1);
                    let mut toast = Toast::new(first).success();
                    toast.about = about;
                    self.frame.toast(toast, cx);
                }
            }
        }
        // After those who wait for the account were told (`team::signed_in`, asked for before this).
        if let Some(then) = then {
            cx.defer(move |cx| then(cx));
        }
    }

    fn key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let typed = (self.panel).update(cx, |p, cx| p.key(&event.keystroke, cx));
        if typed == Typed::Leave {
            self.hide(cx);
        }
    }
}

impl Render for Lift {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open.get() {
            return div().into_any_element();
        }
        let this = cx.entity().downgrade();
        let cancel: Then = Rc::new(move |cx| {
            this.update(cx, |l, cx| l.hide(cx)).ok();
        });
        let card = (self.panel).update(cx, |p, cx| p.render_dialog(cancel, cx));
        components::raised_ground("lift-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|l, _, _, cx| l.hide(cx)))
            .child(card)
            .into_any_element()
    }
}

/// The dialog as a tab's card over the window.
pub(crate) fn overlay(lift: &Entity<Lift>, cx: &App) -> Overlay {
    let (key, close) = (lift.clone(), lift.clone());
    Overlay {
        view: lift.clone().into(),
        open: lift.read(cx).open.clone(),
        key: Rc::new(move |event, _, cx| key.update(cx, |l, cx| l.key(event, cx))),
        close: Rc::new(move |cx| close.update(cx, |l, cx| l.hide(cx))),
        poll: None,
    }
}
