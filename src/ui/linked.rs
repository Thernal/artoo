//! A link and what is done with it (#217; Design round 46): who claims it (`artoo_shell_api::links`, then the open
//! project's own host pages, then the browser), its menu wherever it is right-clicked, its click, its address copied.

use super::Workspace;
use super::menu::{Act, Entry};
use artoo_shell_api::issues;
use artoo_shell_api::links::{self, Claim, Kind};
use artoo_ui_kit::hover::{card_frame, card_glyph, card_head, card_title, cut};
use artoo_ui_kit::menu::Lead;
use artoo_ui_kit::toast::{Tone, Words};
use artoo_ui_kit::{marked, px, theme};
use gpui::{
    AnyElement, AnyView, App, AppContext, ClipboardItem, Context, FontWeight, Pixels, Point,
    Render, Window, div, point, prelude::*,
};
use std::rc::Rc;

/// A link as the tab knows it.
pub(super) struct Linked {
    /// What it points at, as written: a web address, or an issue key's (`artoo_shell_api::issues`).
    pub address: String,
    pub claim: Claim,
    /// The kind that claims it, when a feature or a plugin registered it.
    kind: Option<Rc<dyn Kind>>,
}

impl Workspace {
    /// The kinds of link the tab's features claim.
    fn link_kinds(&self) -> Vec<Rc<dyn Kind>> {
        (self.parts.iter())
            .flat_map(|p| p.link_kinds.clone())
            .collect()
    }

    /// What `address` is: a registered kind's, the open project's host page (a commit, a branch), or the web's;
    /// none for anything else, a relative address or a key no tracker knows.
    pub(super) fn linked(&self, address: &str, cx: &App) -> Option<Linked> {
        // A request's number a feature drew: the request's page on the host.
        if let Some(number) = address.strip_prefix(marked::REQUEST_SCHEME) {
            let url = self.request_url(number.parse().ok()?, cx)?;
            return self.linked(&url, cx);
        }
        let (claim, kind) = links::claimed(cx, &self.link_kinds(), address)
            .or_else(|| Some((self.host_page(address, cx)?, None)))
            .or_else(|| Some((Claim::web(address)?, None)))?;
        Some(Linked {
            address: address.to_owned(),
            claim,
            kind,
        })
    }

    /// A link to a page of the open project on its host, which opens in Artoo.
    fn host_page(&self, address: &str, cx: &App) -> Option<Claim> {
        let web = self.web.as_ref()?;
        let link = artoo_hosts_api::get(cx).link(address)?;
        (link.base == web.base).then(|| Claim {
            name: link.describe(),
            icon: match link.target {
                artoo_core::links::Target::Commit(_) => "commit",
                artoo_core::links::Target::Branch(_) => "branch",
                artoo_core::links::Target::Request { .. } => "pull-request",
            },
            url: Some(address.to_owned()),
            site: Some(web.name().to_owned()),
            copy_name: false,
        })
    }

    /// The card of the link at `address`, shown on a long hover: its kind's own, an issue's, else the default one;
    /// none for a link with no address on the web.
    pub(super) fn link_card(&self, address: &str, cx: &mut Context<Self>) -> Option<AnyView> {
        let linked = self.linked(address, cx)?;
        if let Some(card) = linked.kind.as_ref().and_then(|k| k.card(address, cx)) {
            return Some(card);
        }
        if let Some(card) = issues::key_of(address).and_then(|key| issues::card(cx, key)) {
            return Some(cx.new(|_| super::hover::KeyCard::new(card)).into());
        }
        let url = linked.claim.url.clone()?;
        let card = WebCard {
            title: titles::known(&url),
            url,
            address: linked.address,
            claim: linked.claim,
        };
        Some(cx.new(|cx| card.asking(cx)).into())
    }

    /// A card's ⧉: the link at `address` copied.
    pub(super) fn copy_link_of(&mut self, address: &str, cx: &mut Context<Self>) {
        if let Some(linked) = self.linked(address, cx)
            && let Some(url) = linked.claim.url
        {
            self.link_copied(url, &linked.claim.name, cx);
        }
    }

    /// A link's right click at `at`: its menu; false when `address` is no link the tab knows.
    pub(super) fn link_menu(
        &mut self,
        address: &str,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.link_menu_and(address, Vec::new(), at, cx)
    }

    /// `link_menu` with rows of its own after the link's.
    pub(super) fn link_menu_and(
        &mut self,
        address: &str,
        own: Vec<Entry>,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(file) = super::named::read(address) {
            self.named_menu(file, at, cx);
            return true;
        }
        let Some(linked) = self.linked(address, cx) else {
            return false;
        };
        let mut groups = self.link_groups(&linked, cx);
        groups.extend((!own.is_empty()).then_some(own));
        self.open_wide(at, groups, 210., cx);
        // The menu's keys act on this link while it is open.
        self.menu_link = Some((linked.address, at));
        true
    }

    /// A link's menu: Open, the browser, Copy link, then its kind's own rows.
    pub(super) fn link_groups(&self, linked: &Linked, cx: &App) -> Vec<Vec<Entry>> {
        let Linked {
            address,
            claim,
            kind,
        } = linked;
        let glyph = |name| Lead::Icon(name, theme::muted());
        let mut open = Vec::new();
        // A web page nobody claims has the browser alone to open in.
        if !claim.name.is_empty() {
            let to = address.clone();
            open.push(
                Entry::new(
                    format!("Open {}", claim.name),
                    Act::new(move |this, _, cx| this.open_link_here(&to, cx)),
                )
                .lead(glyph(claim.icon))
                .key("\u{21b5}"),
            );
        }
        let browser = match &claim.url {
            Some(url) => Entry::new(claim.open_in(), Act::open_url(url.clone()))
                .key("\u{2318}-click, \u{2325}\u{21b5}"),
            None => Entry::off(format!("{}: no address", claim.open_in())),
        };
        open.push(browser.lead(glyph("external")));
        // The Design's `.hc-menu`: Open, the browser and Copy link in one group.
        let (url, name) = (claim.url.clone(), claim.name.clone());
        open.push(
            match url {
                Some(url) => Entry::new(
                    "Copy link",
                    Act::new(move |this, _, cx| this.link_copied(url.clone(), &name, cx)),
                )
                .key("\u{21e7}\u{2318}C"),
                None => Entry::off("Copy link: no address"),
            }
            .lead(glyph("link")),
        );
        // A commit's own words are what is written elsewhere: its SHA.
        if claim.copy_name {
            let name = claim.name.clone();
            open.push(
                Entry::new(format!("Copy {name}"), Act::copy_said(name.clone(), name))
                    .lead(glyph("copy")),
            );
        }
        let own: Vec<Entry> = (kind.iter())
            .flat_map(|k| k.rows(address, cx))
            .map(|item| {
                let entry = match item.run.clone() {
                    Some(run) => Entry::new(item.label.clone(), Act::part(run)),
                    None => Entry::off(item.label.clone()),
                };
                entry.key(item.key).lead(glyph(item.icon.unwrap_or("dot")))
            })
            .collect();
        [open, own].into_iter().filter(|g| !g.is_empty()).collect()
    }

    /// The link whose menu is open: what the menu's keys act on.
    fn menu_focus(&self, cx: &App) -> Option<Linked> {
        let (address, _) = self.menu_link.as_ref()?;
        if !self.ctx_menu.read(cx).is_open() {
            return None;
        }
        self.linked(address, cx)
    }

    /// The request row picked in the list that has the keyboard: the focused link where no menu is open.
    fn picked_link(&self, cx: &App) -> Option<Linked> {
        let listing = self.nav.space == super::spaces::REQUESTS
            && self.at_root_list()
            && self.zone == super::zones::Zone::List
            && !self.inbox
            && !self.settings_open
            && !self.overlay_open()
            && !self.ctx_menu.read(cx).is_open();
        let picked = (self.requests_api())
            .filter(|_| listing)
            .and_then(|r| r.picked_row(cx))?;
        (self.listed_requests(cx).iter()).find(|m| m.iid == picked)?;
        self.linked(&marked::request(picked), cx)
    }

    /// A click on a link, and its menu's Open: its kind's own way, else in Artoo when it is a page of the open
    /// project, else the browser.
    pub(super) fn open_link_here(&mut self, address: &str, cx: &mut Context<Self>) {
        if !self.open_url_here(address, cx)
            && let Some(url) = self.linked(address, cx).and_then(|l| l.claim.url)
        {
            cx.open_url(&url);
        }
    }

    /// `address`'s kind opens it its own way.
    pub(super) fn open_by_kind(&self, address: &str, cx: &mut App) -> bool {
        links::claimed(cx, &self.link_kinds(), address)
            .and_then(|(_, kind)| kind)
            .is_some_and(|kind| kind.open(address, cx))
    }

    /// The focused link's keys, ↵, ⌥↵ and ⇧⌘C: true when a link had them. The link of an open menu, which then
    /// closes; ⌥↵ and ⇧⌘C also the picked request row's, ⌥↵ after the newest toast's button.
    pub(super) fn link_key(&mut self, key: LinkKey, cx: &mut Context<Self>) -> bool {
        let linked = match self.menu_focus(cx) {
            Some(linked) => {
                self.close_menu(cx);
                linked
            }
            None => {
                let row = match key {
                    // ↵ on a row is the list's own.
                    LinkKey::Open => None,
                    LinkKey::Browser if self.press_toast(cx) => return true,
                    LinkKey::Browser | LinkKey::Copy => self.picked_link(cx),
                };
                let Some(linked) = row else {
                    return false;
                };
                linked
            }
        };
        match (key, linked.claim.url) {
            (LinkKey::Open, url) => match url.filter(|_| linked.claim.name.is_empty()) {
                Some(url) => cx.open_url(&url),
                None => self.open_link_here(&linked.address, cx),
            },
            (LinkKey::Browser, Some(url)) => cx.open_url(&url),
            (LinkKey::Copy, Some(url)) => self.link_copied(url, &linked.claim.name, cx),
            (LinkKey::Browser | LinkKey::Copy, None) => {}
        }
        cx.notify();
        true
    }

    /// ⇧F10 and the menu key: the picked request row's menu, at the row.
    pub(super) fn open_focused_menu(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let Some(linked) = self.picked_link(cx) else {
            return false;
        };
        let at = match artoo_ui_kit::hover::picked_row(window, cx) {
            Some((_, row)) => point(row.left() + px(24.), row.bottom()),
            None => window.mouse_position(),
        };
        self.link_menu(&linked.address, at, cx)
    }

    /// Where a ⌘-click goes while ⌘ marks a link (Design round 85, A1): a tip under it — what opens it, the address —,
    /// nothing at the window's foot.
    pub(super) fn render_link_foot(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let address = marked::address(window)?;
        let claim = self.linked(&address, cx)?.claim;
        let url = claim.url.clone()?;
        let at = window.mouse_position();
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(point(at.x - px(8.), at.y + px(14.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .id("link-tip")
                            .max_w(px(420.))
                            .px(px(10.))
                            .py(px(6.))
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(theme::float_ring())
                            .bg(theme::floating())
                            .shadow_lg()
                            .child(
                                artoo_ui_kit::icons::icon("external")
                                    .size(px(13.))
                                    .mt(px(2.))
                                    .flex_none()
                                    .text_color(theme::muted()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(theme::text())
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(claim.open_in()),
                                    )
                                    .child(
                                        cut("link-tip-address", bare(&url).to_owned())
                                            .text_size(px(11.))
                                            .text_color(theme::faint()),
                                    ),
                            ),
                    ),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }

    /// A link's address copied: the toast says whose, with the address, and a screen reader hears `Link copied`.
    pub(super) fn link_copied(&mut self, url: String, name: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
        let words = copied_words(&url, name);
        self.toasts.update(cx, |t, cx| t.show(words, true, cx));
    }
}

/// The default card of a link nobody draws one for: the host, ⧉ and ↗ at its head's end, the page's title once it
/// is read (`artoo_core::links::fetch_title`, no token and no cookie: the owner's answer to round 46), and the address.
struct WebCard {
    address: String,
    claim: Claim,
    url: String,
    title: Option<String>,
}

/// The titles of the pages read for their cards, while the app runs: none for one being read or that has none.
mod titles {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static READ: RefCell<HashMap<String, Option<String>>> = RefCell::default();
    }

    /// The title read for `url`; none, or not read yet.
    pub fn known(url: &str) -> Option<String> {
        READ.with(|r| r.borrow().get(url).cloned().flatten())
    }

    /// Whether `url` is to be read: the first card of it asks, the others wait for that answer.
    pub fn ask(url: &str) -> bool {
        READ.with(|r| {
            let mut read = r.borrow_mut();
            let first = !read.contains_key(url);
            if first {
                read.insert(url.to_owned(), None);
            }
            first
        })
    }

    pub fn keep(url: &str, title: Option<String>) {
        READ.with(|r| r.borrow_mut().insert(url.to_owned(), title));
    }
}

impl WebCard {
    /// The card, its page's title asked once in the background when it is not known yet.
    fn asking(self, cx: &mut Context<Self>) -> Self {
        if self.title.is_none() && titles::ask(&self.url) {
            let url = self.url.clone();
            let read = cx
                .background_executor()
                .spawn(async move { artoo_core::links::fetch_title(&url) });
            let url = self.url.clone();
            cx.spawn(async move |this, cx| {
                let title = read.await;
                titles::keep(&url, title.clone());
                this.update(cx, |card, cx| {
                    card.title = title;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        self
    }
}

impl Render for WebCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let head = card_head()
            .child(card_glyph("globe"))
            .child(
                cut("web-card-host", host(&self.url).to_owned())
                    .flex_1()
                    .min_w_0()
                    .text_color(theme::text()),
            )
            .child(links::glyphs(&self.address, &self.claim));
        let title = (self.title.clone()).map(|title| card_title("web-card-title", title));
        super::motion::appear(
            card_frame().child(head).children(title).child(
                cut("web-card-address", self.url.clone())
                    .font_family(theme::code_font())
                    .text_size(px(11.5))
                    .text_color(theme::quiet_on_card()),
            ),
            "card-in",
            super::motion::FAST,
            |c, v| c.opacity(v),
        )
    }
}

/// The host of an address: `status.example.com`.
fn host(url: &str) -> &str {
    let rest = bare(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    authority.rsplit_once('@').map_or(authority, |(_, h)| h)
}

/// A key on the focused link.
#[derive(Clone, Copy)]
pub(super) enum LinkKey {
    Open,
    Browser,
    Copy,
}

/// An address as it is shown: without its scheme.
fn bare(url: &str) -> &str {
    url.split_once("://").map_or(url, |(_, rest)| rest)
}

/// Copy link's toast: `Link to !412 copied` over the address without its scheme.
fn copied_words(url: &str, name: &str) -> Words {
    let said = match name {
        "" => "Link copied".to_owned(),
        name => format!("Link to {name} copied"),
    };
    Words::new(said)
        .about(bare(url).to_owned())
        .tone(Tone::Success)
        .announce("Link copied")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_links_toast_names_it_and_shows_the_address() {
        let words = copied_words(
            "https://gitlab.example.com/a/b/-/merge_requests/412",
            "!412",
        );
        assert_eq!(words.text.as_ref(), "Link to !412 copied");
        assert_eq!(
            words.about.as_deref(),
            Some("gitlab.example.com/a/b/-/merge_requests/412")
        );
        assert_eq!(words.announce.as_deref(), Some("Link copied"));
        assert_eq!(
            host("https://status.example.com/incidents/88"),
            "status.example.com"
        );
        assert_eq!(host("https://a@evil.example?x=1"), "evil.example");
        assert_eq!(
            copied_words("https://example.com", "").text.as_ref(),
            "Link copied"
        );
    }
}
