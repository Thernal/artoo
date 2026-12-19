//! Keys on controls, drawn as keycaps: one small bordered cap per key after a button's label, so a
//! key never reads as part of the label ("Cancel esc" did). Decided in
//! `../Design/mockups/line-comments/key-hints.html` (option 1); Esc, which the whole app shares, is
//! told in tooltips instead.

use super::px;
use super::theme;
use crate::platform;
use gpui::{Div, FontWeight, div, prelude::*};
use std::borrow::Cow;

/// The app writes shortcuts the macOS way (`⇧⌘↵`). On Windows and Linux they are shown in that
/// OS's words (`Ctrl+Shift+Enter`), as `platform::pc_keys` binds them: ⌘ is Ctrl, ⌘1…⌘9 are Alt,
/// ⌃⌘ is Ctrl+Shift.
fn is_modifier(c: char) -> bool {
    matches!(c, '⌘' | '⇧' | '⌥' | '⌃')
}

/// A piece of text: plain, or one shortcut's caps in Windows and Linux words.
enum Piece {
    Plain(char),
    Keys(Vec<String>),
}

/// `text` cut into plain characters and shortcuts — a run of modifiers and the key after it
/// (one character, or F1…F12). "⌘-click" has no key: the modifier alone.
fn pieces(text: &str) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !is_modifier(chars[i]) {
            out.push(Piece::Plain(chars[i]));
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_modifier(chars[i]) {
            i += 1;
        }
        let mods = &chars[start..i];
        let key: String = match chars.get(i) {
            Some('F') if chars.get(i + 1).is_some_and(char::is_ascii_digit) => {
                let from = i;
                i += 1;
                while chars.get(i).is_some_and(char::is_ascii_digit) {
                    i += 1;
                }
                chars[from..i].iter().collect()
            }
            Some('-') if chars.get(i + 1).is_some_and(|c| c.is_alphabetic()) => String::new(),
            Some(&c) if !c.is_whitespace() => {
                i += 1;
                c.to_string()
            }
            _ => String::new(),
        };
        out.push(Piece::Keys(pc_caps(mods, &key)));
    }
    out
}

/// The caps of one shortcut on Windows and Linux, as `platform::pc_keys` binds it: Ctrl, Alt, Shift, then the key.
/// ⌘1…9 are Alt+1…9 (the tabs), ⌥1…9 Alt+Shift+1…9 (a request's sections, #191), ⌥⌘→ and ⌥⌘← Ctrl+PageDown and
/// Ctrl+PageUp, ⌃G Ctrl+L (Go to line, #207).
fn pc_caps(mods: &[char], key: &str) -> Vec<String> {
    let alt_cmd = mods.len() == 2 && mods.contains(&'⌥') && mods.contains(&'⌘');
    let alone = |key: &str| vec!["Ctrl".to_owned(), key.to_owned()];
    match key {
        "G" | "g" if mods == ['⌃'] => return alone("L"),
        "→" if alt_cmd => return alone("PageDown"),
        "←" if alt_cmd => return alone("PageUp"),
        _ => {}
    }
    let digit = matches!(key.as_bytes(), [b'1'..=b'9']);
    let tab = mods == ['⌘'] && digit;
    let section = mods == ['⌥'] && digit;
    let mut caps = Vec::new();
    if !tab && mods.iter().any(|&c| c == '⌘' || c == '⌃') {
        caps.push("Ctrl".to_owned());
    }
    if tab || mods.contains(&'⌥') {
        caps.push("Alt".to_owned());
    }
    if section || mods.contains(&'⇧') || (mods.contains(&'⌃') && mods.contains(&'⌘')) {
        caps.push("Shift".to_owned());
    }
    if !key.is_empty() {
        caps.push(match key {
            "↵" => "Enter".to_owned(),
            "⌫" => "Backspace".to_owned(),
            "⌦" => "Delete".to_owned(),
            "⇥" => "Tab".to_owned(),
            "−" => "-".to_owned(),
            k => k.to_uppercase(),
        });
    }
    caps
}

/// `text` with every shortcut in it in Windows and Linux words.
fn pc_text(text: &str) -> String {
    pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Plain(c) => c.to_string(),
            Piece::Keys(caps) => caps.join("+"),
        })
        .collect()
}

/// Whether `m` moves the caret by words: ⌥ on macOS, Ctrl elsewhere.
pub fn word(m: &gpui::Modifiers) -> bool {
    if platform::MAC { m.alt } else { m.control }
}

/// Whether `m` moves the caret to a line's ends with ← →: ⌘ on macOS; elsewhere Home and End do.
pub fn line(m: &gpui::Modifiers) -> bool {
    platform::MAC && m.platform
}

/// `text` with every shortcut in it in this OS's words: as written on macOS, `Ctrl+Shift+Enter`
/// for `⇧⌘↵` on Windows and Linux. Every shortcut shown to the user goes through this.
/// It also says the host's words (`words::say`): GitHub's pull requests.
pub fn text(text: &str) -> Cow<'_, str> {
    let said = super::words::say(text);
    if platform::MAC || !said.chars().any(is_modifier) {
        said
    } else {
        Cow::Owned(pc_text(&said))
    }
}

/// The caps of a shortcut on Windows and Linux: each modifier and the key their own caps, plain
/// words (`Tab`, `esc`) one cap each.
fn pc_split(spec: &str) -> Vec<String> {
    let mut caps = Vec::new();
    let mut word = String::new();
    for piece in pieces(spec) {
        match piece {
            Piece::Plain(c) if c.is_whitespace() => {
                if !word.is_empty() {
                    caps.extend(split(&std::mem::take(&mut word)));
                }
            }
            Piece::Plain(c) => word.push(c),
            Piece::Keys(keys) => {
                if !word.is_empty() {
                    caps.extend(split(&std::mem::take(&mut word)));
                }
                caps.extend(keys);
            }
        }
    }
    if !word.is_empty() {
        caps.extend(split(&word));
    }
    caps
}

/// The caps of a shortcut as written in the app (`⇧⌘↵`, `⌥M`, `r`, `F3`, `Tab`): each modifier its
/// own cap, the rest one cap, a single letter upper-cased.
pub fn split(spec: &str) -> Vec<String> {
    let mut caps = Vec::new();
    let mut rest = String::new();
    for c in spec.chars() {
        if matches!(c, '⌘' | '⇧' | '⌥' | '⌃') && rest.is_empty() {
            caps.push(c.to_string());
        } else if !c.is_whitespace() {
            rest.push(c);
        }
    }
    if !rest.is_empty() {
        caps.push(if rest.chars().count() == 1 {
            rest.to_uppercase()
        } else {
            rest
        });
    }
    caps
}

/// How a cap sits on what is under it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// A plain surface: a field, a quiet button.
    Plain,
    /// A filled primary button: the caps take the button's ink.
    Filled,
}

/// The key of a button or a field (`Approve A`, `Filter ⌘F`), as a hint: hidden, and over the control's corner while ⌘
/// is held (the keyboard helpers, #193), so nothing moves (the owner, 2026-11-26: no keyboard hints in sight, ⌘ held
/// shows them). Absolute: it takes no room in the control it is put in.
pub fn caps(spec: &str, on: On) -> Div {
    let _ = on;
    match held_cap(spec) {
        Some(cap) => cap,
        None => div().absolute().size_0(),
    }
}

/// Whether the keyboard's hints show now: ⌘ held a moment. A row of hints (`↑↓ choose ↵ connect`) keeps its room and
/// shows only then (`hint_row`).
pub fn showing() -> bool {
    held().is_some()
}

/// A row of hints, words and their keys (`caps_shown`): drawn while ⌘ is held, its room kept otherwise.
pub fn hint_row(row: Div) -> Div {
    match showing() {
        true => row,
        false => row.invisible(),
    }
}

/// A shortcut as one cap, its keys side by side in it (`⌘[`, `⇧⌘↵`): a list of shortcuts (Settings → Keyboard).
pub fn cap_one(spec: &str) -> Div {
    let shown = if platform::MAC {
        split(spec).concat()
    } else {
        pc_split(spec).join("+")
    };
    crate::components::keycap_large(shown)
}

/// The keycaps of `spec`, always drawn where they stand: where the keys are what is said (Settings → Keyboard, the
/// hint after the mouse, a command's key in ⌘K's list, a row of hints while ⌘ is held).
pub fn caps_shown(spec: &str, on: On) -> Div {
    use crate::components::{Cap, keycap, keycap_large};
    let keys = if platform::MAC {
        split(spec)
    } else {
        pc_split(spec)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .children(keys.into_iter().map(move |key| match on {
            // Design's keycap (#277): where the keys are what is said, the 18 px line; on a filled button, its ink.
            On::Plain => keycap_large(key),
            On::Filled => keycap(key, Cap::InFilled),
        }))
}

#[cfg(test)]
mod tests {
    use super::{pc_split, pc_text, split};

    #[test]
    fn modifiers_are_caps_of_their_own() {
        assert_eq!(split("⇧⌘↵"), ["⇧", "⌘", "↵"]);
        assert_eq!(split("⌥M"), ["⌥", "M"]);
        assert_eq!(split("r"), ["R"]);
        assert_eq!(split("Tab"), ["Tab"]);
        assert_eq!(split("⌘F3"), ["⌘", "F3"]);
    }

    #[test]
    fn windows_and_linux_spell_shortcuts_out() {
        assert_eq!(pc_text("Post  ⇧⌘↵"), "Post  Ctrl+Shift+Enter");
        assert_eq!(pc_text("⌥⌘1 and ⌘1…9"), "Ctrl+Alt+1 and Alt+1…9");
        assert_eq!(pc_text("⌃2, ⌘F3, ⌥↓"), "Ctrl+2, Ctrl+F3, Alt+↓");
        assert_eq!(pc_text("Inbox  ⌃⌘1"), "Inbox  Ctrl+Shift+1");
        assert_eq!(
            pc_text("⌘+ and ⌘− zoom, ⌘0"),
            "Ctrl++ and Ctrl+- zoom, Ctrl+0"
        );
        assert_eq!(pc_text("⌘-click opens it"), "Ctrl-click opens it");
        assert_eq!(pc_text("⌘[ ⌘]"), "Ctrl+[ Ctrl+]");
        assert_eq!(pc_text("no keys ↵"), "no keys ↵");
        // As `pc_keys` binds them (#191, #207).
        assert_eq!(pc_text("Overview ⌥1 · ⌘I"), "Overview Alt+Shift+1 · Ctrl+I");
        assert_eq!(pc_text("⌥⌘→ ⌥⌘←"), "Ctrl+PageDown Ctrl+PageUp");
        assert_eq!(pc_text("Go to line ⌃G"), "Go to line Ctrl+L");
        assert_eq!(pc_split("⇧⌘↵"), ["Ctrl", "Shift", "Enter"]);
        assert_eq!(pc_split("⌘+"), ["Ctrl", "+"]);
        assert_eq!(pc_split("Tab"), ["Tab"]);
    }
}

/// What the keyboard helpers show (#193): every key of what is on screen while ⌘ is held a moment, alone or with ⌃ —
/// a key with no ⌘ in it too (the owner, 2026-12-05: ⌘ held shows every shortcut). Kept for the window as the theme
/// is: drawing reads it without a context.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    Cmd,
    CtrlCmd,
}

thread_local! {
    static HELD: std::cell::Cell<Option<Held>> = const { std::cell::Cell::new(None) };
}

/// The modifiers held now, as the helpers show them.
pub fn held() -> Option<Held> {
    HELD.with(std::cell::Cell::get)
}

/// The modifiers held changed: whether what is shown changed.
pub fn set_held(held: Option<Held>) -> bool {
    HELD.with(|h| h.replace(held) != held)
}

thread_local! {
    static CONTROL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// ⌃ held alone, at once (no moment's wait, as ⌘'s helpers have): over the project's mark it shows the neighbours
/// ⌃ + scroll steps to (Design round 66 B1).
pub fn control() -> bool {
    CONTROL.with(std::cell::Cell::get)
}

/// ⌃ alone held or let go: whether it changed.
pub fn set_control(on: bool) -> bool {
    CONTROL.with(|c| c.replace(on) != on)
}

/// How long the hint after the mouse stays (#193).
pub const HINT: std::time::Duration = std::time::Duration::from_millis(2600);

/// The hint after the mouse (#193).
struct Taught {
    /// The one showing now: what was done, its key, when it began.
    now: Option<(String, String, std::time::Instant)>,
    /// The keys already taught this run.
    keys: Vec<String>,
}

thread_local! {
    static TAUGHT: std::cell::RefCell<Taught> =
        const { std::cell::RefCell::new(Taught { now: None, keys: Vec::new() }) };
}

/// The mouse did what key `spec` does (`what`, as its tooltip says it): a hint at the window's foot says the key a
/// moment, once a run for each key (#193, "a brief hint after the mouse did what a key
/// does"). The window draws again when it has gone.
pub fn teach(what: &str, spec: &str, window: &mut gpui::Window, cx: &mut gpui::App) {
    let fresh = TAUGHT.with(|t| {
        let mut t = t.borrow_mut();
        if t.keys.iter().any(|k| k == spec) {
            return false;
        }
        t.keys.push(spec.to_owned());
        t.now = Some((what.to_owned(), spec.to_owned(), std::time::Instant::now()));
        true
    });
    if fresh {
        window.refresh();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(HINT).await;
                cx.update(|window, _| window.refresh()).ok();
            })
            .detach();
    }
}

/// The hint after the mouse, while it stays (`teach`): what was done and its key's caps, at the window's foot over
/// what is there.
pub fn hint() -> Option<Div> {
    let (what, spec) = TAUGHT.with(|t| {
        (t.borrow().now.as_ref())
            .filter(|(_, _, at)| at.elapsed() < HINT)
            .map(|(what, spec, _)| (what.clone(), spec.clone()))
    })?;
    Some(
        div()
            .absolute()
            .bottom(px(28.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .h(px(crate::height::ROW))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::panel())
                    .shadow_lg()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(what)
                    .child(caps_shown(&spec, On::Plain)),
            ),
    )
}

/// `spec` as a cap over a control's corner while ⌘ is held (#193), whatever modifiers `spec` has: placed over what is
/// there, so nothing moves. The control it is put in must be `relative`.
pub fn held_cap(spec: &str) -> Option<Div> {
    held_badge(spec).map(|cap| cap.top(px(-8.)).right(px(-6.)))
}

/// `held_cap` inside a field: at its right, 6 in, halfway down (The Design's `.inp .kbd`).
pub fn field_cap(spec: &str) -> Option<Div> {
    held_badge(spec).map(|cap| cap.top_0().bottom_0().my_auto().right(px(6.)))
}

/// The Design's held key (round 76, A2): a small dark button in white — 18 high, 5 in, its hairline edge and a shadow
/// under it, 500 at 11 px — opaque over what is under it. What it returns is its place, set by the caller; the cap is
/// drawn last, over everything, and nothing clips it (the owner, 2026-12-19: one was cut by the menu's edge).
fn held_badge(spec: &str) -> Option<Div> {
    held().is_some().then(|| {
        let cap = div()
            .flex_none()
            .h(px(18.))
            .min_w(px(18.))
            .px(px(5.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(theme::overlay(25))
            .bg(theme::chip())
            .shadow(vec![gpui::BoxShadow {
                color: gpui::rgba(0x0000_0099).into(),
                offset: gpui::point(px(0.), px(1.)),
                blur_radius: px(4.),
                spread_radius: px(0.),
                inset: false,
            }])
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::on_accent())
            .whitespace_nowrap()
            // As the caps spell it: a letter in capitals (`A`, `⇧⌘↵`).
            .child(if platform::MAC {
                split(spec).concat()
            } else {
                pc_split(spec).join("+")
            });
        div()
            .absolute()
            .flex()
            .items_center()
            .child(gpui::deferred(cap).with_priority(3))
    })
}
