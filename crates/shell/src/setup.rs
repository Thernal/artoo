//! Set up (#143 B): a dialog over the window (Design round 73 B3) — the title and Later, the parts as steps with a
//! check on a part done at the top, the part between, which alone scrolls, and the count and Back · Next at the
//! foot — and which parts it
//! offers when: each once (`setup.txt`), on the first start those not offered before and those offered again, a
//! release that adds one that one alone, every part from Help → Set Up Artoo…. One per tab, behind
//! `artoo_shell_api::setup::SetUp` in its services; the parts are their owners' (`Parts::setup`).

use artoo_core::storage;
use artoo_shell_api::setup::{Part, SetUp};
use artoo_shell_api::{Frame, Parts};
use artoo_ui_kit::discussion::{Kind, button};
use artoo_ui_kit::{ISLAND_RADIUS, icons, px, theme};
use gpui::{
    AnyElement, AnyView, App, AppContext, ClickEvent, Context, Entity, FontWeight, Render,
    WeakEntity, Window, div, prelude::*,
};
use std::rc::{Rc, Weak};

/// The page open: the parts it offers now (indexes into those offered), and the one on.
struct Open {
    parts: Vec<usize>,
    at: usize,
}

/// Set up in one tab.
struct Machine {
    /// Held weakly: the tab holds its frame, whose services hold this.
    frame: Weak<dyn Frame>,
    /// Every part offered in the tab, in their order.
    offered: Vec<Part>,
    open: Option<Open>,
}

impl Machine {
    fn redraw(&self, cx: &mut Context<Self>) {
        if let Some(frame) = self.frame.upgrade() {
            frame.redraw(cx);
        }
        cx.notify();
    }

    /// The page opened on `parts`, which are offered now (`setup.txt`), at `at`.
    fn open_on(&mut self, parts: Vec<usize>, at: usize, cx: &mut Context<Self>) {
        if parts.is_empty() {
            return;
        }
        let keys: Vec<&str> = parts.iter().map(|&ix| self.offered[ix].key).collect();
        keep_seen(&self.keys(), &keys);
        self.open = Some(Open { parts, at: 0 });
        self.go(at, cx);
    }

    fn keys(&self) -> Vec<&'static str> {
        self.offered.iter().map(|p| p.key).collect()
    }

    /// Part `at` on: what it shows read again.
    fn go(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.at = at.min(open.parts.len() - 1);
        if let Some(shown) = self.offered[open.parts[open.at]].shown.clone() {
            shown(cx);
        }
        self.redraw(cx);
    }

    fn close(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.open.take().is_some();
        if open {
            self.redraw(cx);
        }
        open
    }

    /// The first start's parts: those not offered before, then those offered again.
    fn due(&self, cx: &App) -> Vec<usize> {
        let seen = storage::read("setup.txt");
        let keys = self.keys();
        let unseen = unseen(&keys, &seen, used_before());
        if seen.is_empty() && unseen.is_empty() {
            keep_seen(&keys, &keys);
        }
        let mut due: Vec<usize> = (0..self.offered.len())
            .filter(|&ix| unseen.contains(&self.offered[ix].key))
            .collect();
        for (ix, part) in self.offered.iter().enumerate() {
            if !due.contains(&ix) && part.again.as_ref().is_some_and(|again| again(cx)) {
                due.push(ix);
            }
        }
        due.sort();
        due
    }
}

/// Whether Artoo kept settings before this run started: read once, at install, before a window writes its own (the
/// first tab saves `settings.txt` as it opens, so a later read would take every first start for an old user's).
static USED_BEFORE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Reads `USED_BEFORE` now, as the app installs.
pub(crate) fn note_start() {
    used_before();
}

fn used_before() -> bool {
    *USED_BEFORE.get_or_init(|| !storage::read("settings.txt").is_empty())
}

/// The keys of `offered` in `text` (`setup.txt`: a part's key a line).
fn parse_seen(offered: &[&'static str], text: &str) -> Vec<&'static str> {
    text.lines()
        .filter_map(|l| offered.iter().copied().find(|k| *k == l.trim()))
        .collect()
}

/// The parts to offer: those not seen — none when Artoo was used before Set up came (its settings kept, no
/// `setup.txt`): what the parts set is in Settings already.
fn unseen(offered: &[&'static str], seen: &str, used_before: bool) -> Vec<&'static str> {
    if seen.is_empty() && used_before {
        return Vec::new();
    }
    let seen = parse_seen(offered, seen);
    offered
        .iter()
        .copied()
        .filter(|k| !seen.contains(k))
        .collect()
}

/// `parts` kept as offered, with those offered before.
fn keep_seen(offered: &[&'static str], parts: &[&str]) {
    let seen = parse_seen(offered, &storage::read("setup.txt"));
    let text: String = offered
        .iter()
        .filter(|k| seen.contains(k) || parts.contains(k))
        .map(|k| format!("{k}\n"))
        .collect();
    storage::save("setup.txt", text);
}

impl Render for Machine {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = &self.open else {
            return div().into_any_element();
        };
        let parts: Vec<Part> = open
            .parts
            .iter()
            .map(|&ix| self.offered[ix].clone())
            .collect();
        let at = open.at;
        let tabs = parts.iter().map(|p| (p.name, (p.done)(cx))).collect();
        let body = (parts[at].body)(window, cx);
        page(tabs, at, body, cx.entity().downgrade())
    }
}

/// Set up's handle in the tab's services.
struct Handle(Entity<Machine>);

impl SetUp for Handle {
    fn offer(&self, mut parts: Vec<Part>, cx: &mut App) {
        parts.sort_by_key(|p| p.order);
        self.0.update(cx, |m, _| m.offered = parts);
    }

    fn open(&self, at: Option<&str>, cx: &mut App) {
        self.0.update(cx, |m, cx| {
            let at = at
                .and_then(|key| m.offered.iter().position(|p| p.key == key))
                .unwrap_or(0);
            m.open_on((0..m.offered.len()).collect(), at, cx);
        });
    }

    fn open_due(&self, cx: &mut App) {
        self.0.update(cx, |m, cx| {
            let due = m.due(cx);
            m.open_on(due, 0, cx);
        });
    }

    fn is_open(&self, cx: &App) -> bool {
        self.0.read(cx).open.is_some()
    }

    fn next(&self, cx: &mut App) {
        self.0.update(cx, |m, cx| {
            let Some(open) = &m.open else {
                return;
            };
            if open.at + 1 < open.parts.len() {
                let at = open.at + 1;
                m.go(at, cx);
            } else {
                m.close(cx);
            }
        });
    }

    fn close(&self, cx: &mut App) -> bool {
        self.0.update(cx, |m, cx| m.close(cx))
    }

    fn view(&self, cx: &App) -> Option<AnyView> {
        self.0
            .read(cx)
            .open
            .is_some()
            .then(|| self.0.clone().into())
    }
}

/// A tab's Set up, its handle in the tab's services.
pub(crate) fn parts(frame: Rc<dyn Frame>, _: &mut Window, cx: &mut App) -> Parts {
    let machine = cx.new(|_| Machine {
        frame: Rc::downgrade(&frame),
        offered: Vec::new(),
        open: None,
    });
    frame
        .services()
        .set::<Rc<dyn SetUp>>(Rc::new(Handle(machine)));
    Parts::default()
}

/// Set up as a dialog over the window, Welcome or the page under it dimmed (Design round 73 B3): its title and Later,
/// each part a step with whether it is done, part `at`'s `body`, then where it is and Back, Next or Done.
fn page(
    tabs: Vec<(&'static str, bool)>,
    at: usize,
    body: AnyElement,
    this: WeakEntity<Machine>,
) -> AnyElement {
    let n = tabs.len();
    let last = at + 1 == n;
    let go_to = move |this: &WeakEntity<Machine>, at: usize, cx: &mut App| {
        this.update(cx, |m, cx| m.go(at, cx)).ok();
    };
    let shut = |this: &WeakEntity<Machine>, cx: &mut App| {
        this.update(cx, |m, cx| {
            m.close(cx);
        })
        .ok();
    };
    // The steps on one line, a rule between them: the one here filled, one done before it checked.
    let steps =
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .children(tabs.into_iter().enumerate().flat_map(|(i, (name, done))| {
                let rule = (i > 0).then(|| {
                    div()
                        .flex_1()
                        .h(px(1.))
                        .bg(theme::island_border())
                        .into_any_element()
                });
                let here = i == at;
                let checked = done && !here;
                let go = this.clone();
                let mark = div()
                    .flex_none()
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .text_size(px(10.))
                    .when(here, |d| {
                        d.bg(theme::accent()).text_color(theme::on_accent())
                    })
                    .when(checked, |d| d.bg(theme::tint(theme::T::Success, 16)))
                    .when(!here && !checked, |d| {
                        d.border_1()
                            .border_color(theme::island_border())
                            .text_color(theme::faint())
                    })
                    .child(if checked {
                        icons::icon("check")
                            .size(px(11.))
                            .text_color(theme::added())
                            .into_any_element()
                    } else {
                        (i + 1).to_string().into_any_element()
                    });
                let step = div()
                    .id(("setup-tab", i))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(if here { theme::text() } else { theme::muted() })
                    .child(mark)
                    .child(name)
                    .on_click(move |_: &ClickEvent, _, cx| go_to(&go, i, cx));
                rule.into_iter()
                    .chain(std::iter::once(step.into_any_element()))
            }));
    let back = (at > 0).then(|| {
        let go = this.clone();
        button("setup-back", "Back", None, Kind::Plain)
            .on_click(move |_: &ClickEvent, _, cx| go_to(&go, at - 1, cx))
    });
    let next = at + 1;
    let (done, forward, later) = (this.clone(), this.clone(), this);
    // Nothing on a step is needed: Next goes on whatever was done there.
    let forward = if last {
        button(
            "setup-done",
            "Done",
            Some("↵"),
            Kind::Primary(theme::accent()),
        )
        .on_click(move |_: &ClickEvent, _, cx| shut(&done, cx))
    } else {
        button(
            "setup-next",
            "Next",
            Some("↵"),
            Kind::Primary(theme::accent()),
        )
        .on_click(move |_: &ClickEvent, _, cx| go_to(&forward, next, cx))
    };
    div()
        .id("setup-backdrop")
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::scrim())
        .occlude()
        .child(
            div()
                .id("setup-dialog")
                .occlude()
                .w(px(680.))
                .max_h(gpui::relative(0.86))
                .flex()
                .flex_col()
                .rounded(px(ISLAND_RADIUS))
                .border_1()
                .border_color(theme::island_border())
                .bg(theme::dialog())
                .shadow_lg()
                .child(
                    div()
                        .flex_none()
                        .px(px(20.))
                        .pt(px(16.))
                        .pb(px(14.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .border_b_1()
                        .border_color(theme::island_border())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Set up Artoo"),
                                )
                                .child(
                                    button("setup-later", "Later", None, Kind::Plain)
                                        .on_click(move |_: &ClickEvent, _, cx| shut(&later, cx)),
                                ),
                        )
                        .child(steps),
                )
                .child(
                    div()
                        .id("setup-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(20.))
                        .py(px(16.))
                        .child(body),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(20.))
                        .py(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .border_t_1()
                        .border_color(theme::island_border())
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(theme::faint())
                                .child(format!("{} of {n}", at + 1)),
                        )
                        .children(back)
                        .child(forward),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_offered_once_and_not_to_who_used_artoo_before() {
        let all = ["agents", "keys", "look"];
        // The first start: every part.
        assert_eq!(unseen(&all, "", false), all);
        // Artoo used before Set up came: none.
        assert!(unseen(&all, "", true).is_empty());
        // A release that adds a part: that part alone.
        assert_eq!(unseen(&all, "agents\nkeys\n", true), ["look"]);
        assert_eq!(parse_seen(&all, "keys\nwhat\n look"), ["keys", "look"]);
    }
}
