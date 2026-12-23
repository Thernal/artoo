//! Themes as data (#12, #275): a theme is the colours of Design's `design/system/linear/tokens.css` by name, read
//! from JSON — the contract a theme plugin or a person's own file fills. Linear Dark and Linear Light ship inside the
//! app (`assets/themes/`, written from `tokens.css` by Design's `design/system/linear/tools/export.py`), and beside
//! them Graphite and One Dark, each with its light one (Graphite's greys from Design's `design/system/themes.css`,
//! Atom's One Dark and One Light on Linear's keys, every text raised to 4.5:1); a user's
//! themes are the `.json` files in the data folder's `themes/`, a plugin's come through `add_plugin_themes`. A file:
//!
//! ```json
//! { "name": "mine", "extends": "linear-dark",
//!   "colors": { "interactive-01": "#5e6ad2", "code.parameter": "#d19a66" },
//!   "shadows": { "elevation-05": "0 12px 32px #00000080" },
//!   "identity": { "lightness": 0.75, "chroma": 0.125, "tint": 0.16 } }
//! ```
//!
//! `colors` sets any token of `TOKENS` (or `window` and `code` set those parts apart); a tint (`tint-<hue>-NN`) is
//! not a key — the app mixes it from its hue. A theme extends another (Linear Dark by default) and sets only what
//! differs; what cannot be read is listed as its problems, and the rest still loads. `ui::theme` draws with the one
//! in use.

use crate::highlight::role;
use serde_json::{Map, Value};
use std::path::PathBuf;

/// How many roles a theme may colour by name (`code.parameter` …, #13).
pub const ROLES: usize = role::ROLES.len();

/// The tokens a theme sets, in the editor's order: (name, group, what it is for). The code part — what the Code
/// choice brings (D16) — is the diff, the syntax and the terminal, from `diff-added-01` on.
pub const TOKENS: [(&str, &str, &str); 101] = [
    (
        "background-01",
        "Surfaces",
        "the ground: the window behind the menu",
    ),
    (
        "background-02",
        "Surfaces",
        "a page: the panel inset on the ground, the diff, a terminal",
    ),
    (
        "background-03",
        "Surfaces",
        "a card or a block raised on the page",
    ),
    (
        "background-04",
        "Surfaces",
        "what floats: a menu, a tooltip, a popover",
    ),
    (
        "background-05",
        "Surfaces",
        "a hover card, a floating bar of actions",
    ),
    (
        "background-06",
        "Surfaces",
        "a dialog laid over the page; a board's group head",
    ),
    (
        "background-07",
        "Surfaces",
        "a chip on what floats: a count, a keycap while ⌘ is held",
    ),
    ("content-01", "Text", "a title, a name, what is chosen"),
    ("content-02", "Text", "body: a row's text, what is said"),
    (
        "content-03",
        "Text",
        "secondary on a dialog or a chosen row",
    ),
    (
        "content-04",
        "Text",
        "quiet words on a card or a board's band",
    ),
    ("content-05", "Text", "secondary: labels, glyphs, meta"),
    (
        "content-06",
        "Text",
        "quiet: on the page and the ground only",
    ),
    (
        "content-on-accent",
        "Text",
        "text on the accent's fill and on every filled button",
    ),
    ("code-07", "Text", "code's plain text (the window's, D16)"),
    ("border-01", "Edges", "a hairline that parts a page"),
    ("border-02", "Edges", "a control's edge"),
    ("border-03", "Edges", "the ring of what floats"),
    ("overlay-02", "Overlays", "a field's fill, a quiet block"),
    (
        "overlay-03",
        "Overlays",
        "an outlined button's fill, a select; a plain list's row under the pointer",
    ),
    (
        "overlay-04",
        "Overlays",
        "a row under the pointer, a group's head, an empty box under the pointer",
    ),
    ("overlay-05", "Overlays", "a quiet button under the pointer"),
    (
        "overlay-06",
        "Overlays",
        "a chosen tab, inline code, an outlined button under the pointer",
    ),
    ("overlay-07", "Overlays", "a chosen row in a menu or a list"),
    (
        "overlay-08",
        "Overlays",
        "a chosen segment, a separator; a button pressed",
    ),
    (
        "overlay-10",
        "Overlays",
        "a keycap on a button, a pressed half of a split",
    ),
    ("overlay-12", "Overlays", "a switch's track off"),
    (
        "overlay-14",
        "Overlays",
        "a spinner's ring, a drop zone's edge",
    ),
    (
        "overlay-15",
        "Overlays",
        "the lit top edge of a filled button",
    ),
    (
        "overlay-18",
        "Overlays",
        "the edge of an empty avatar; a field under the pointer",
    ),
    (
        "overlay-20",
        "Overlays",
        "a path's separator, a mark's ring",
    ),
    ("overlay-22", "Overlays", "a checkbox's edge"),
    ("overlay-25", "Overlays", "a radio's edge"),
    (
        "overlay-40",
        "Overlays",
        "an empty box's or ring's edge under the pointer",
    ),
    (
        "underlay-25",
        "Underlays",
        "a well sunk into what it sits on: a command, a keys field",
    ),
    (
        "underlay-35",
        "Underlays",
        "a soft scrim over part of the window",
    ),
    ("underlay-94", "Underlays", "a lightbox round a picture"),
    ("scrim", "Underlays", "what lies under a dialog"),
    (
        "interactive-01",
        "Accent",
        "the primary button, a switch on, the chosen state's fill",
    ),
    (
        "interactive-02",
        "Accent",
        "the accent on text: a dot, a caret",
    ),
    ("interactive-03", "Accent", "a link"),
    (
        "interactive-04",
        "Accent",
        "a mark in the accent: a chosen ring, a field focused",
    ),
    (
        "interactive-05",
        "Accent",
        "your own words on the accent's tint",
    ),
    ("focus-ring", "Accent", "focus from the keyboard"),
    (
        "success",
        "Status",
        "passed, open, merged; the go button's hue",
    ),
    ("success-text", "Status", "done, as words"),
    ("success-fill", "Status", "the go button (Merge)"),
    (
        "success-fill-dim",
        "Status",
        "the menu half of a split go button",
    ),
    ("danger", "Status", "failed; what destroys"),
    ("danger-text", "Status", "blocked, as words"),
    ("danger-mark", "Status", "a bug's mark"),
    ("danger-fill", "Status", "a button that destroys"),
    ("attention", "Status", "in progress; a wait"),
    ("attention-text", "Status", "a wait, as words"),
    ("warning", "Status", "needs the person"),
    ("info", "Status", "a fact to know: a sync, a link out"),
    ("info-text", "Status", "a fact to know, as words"),
    ("state-todo", "Issues", "to do: a dashed ring"),
    (
        "state-progress",
        "Issues",
        "in progress: the ring half filled",
    ),
    ("state-review", "Issues", "in review: three quarters"),
    ("state-done", "Issues", "done: the disc with a tick"),
    ("type-bug", "Issues", "a bug's mark"),
    ("type-story", "Issues", "a story's mark"),
    ("type-task", "Issues", "a task's mark"),
    ("type-sub", "Issues", "a sub-task's mark"),
    ("area-inbox", "Areas", "Inbox's glyph and its pages'"),
    ("area-code", "Areas", "Code's; a search hit's tint"),
    ("area-branches", "Areas", "Branches'"),
    (
        "area-requests",
        "Areas",
        "Merge requests'; a request merged",
    ),
    ("agent", "Agent", "the agent's mark and words"),
    ("agent-fill", "Agent", "a button that sends to the agent"),
    ("brand-01", "Brand", "Artoo's mark: its ground, its top"),
    ("brand-02", "Brand", "Artoo's mark: its foot"),
    ("diff-added-01", "Diff", "an added line"),
    (
        "diff-added-02",
        "Diff",
        "an added line's gutter, a changed word",
    ),
    ("diff-removed-01", "Diff", "a removed line"),
    (
        "diff-removed-02",
        "Diff",
        "a removed line's gutter, a changed word",
    ),
    ("code-01", "Code", "keyword"),
    ("code-02", "Code", "string"),
    ("code-03", "Code", "type"),
    ("code-04", "Code", "function"),
    ("code-05", "Code", "number, constant"),
    ("code-06", "Code", "comment"),
    ("code-08", "Code", "punctuation, operator"),
    ("code-09", "Code", "a key in JSON or YAML, a member"),
    ("ansi-0", "Terminal", "black"),
    ("ansi-1", "Terminal", "red"),
    ("ansi-2", "Terminal", "green"),
    ("ansi-3", "Terminal", "yellow"),
    ("ansi-4", "Terminal", "blue"),
    ("ansi-5", "Terminal", "magenta"),
    ("ansi-6", "Terminal", "cyan"),
    ("ansi-7", "Terminal", "white"),
    ("ansi-8", "Terminal", "bright black"),
    ("ansi-9", "Terminal", "bright red"),
    ("ansi-10", "Terminal", "bright green"),
    ("ansi-11", "Terminal", "bright yellow"),
    ("ansi-12", "Terminal", "bright blue"),
    ("ansi-13", "Terminal", "bright magenta"),
    ("ansi-14", "Terminal", "bright cyan"),
    ("ansi-15", "Terminal", "bright white"),
];

/// A token's place in `TOKENS`, named as its key reads (`Bg1` `background-01`, `O05` `overlay-05`).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum T {
    Bg1,
    Bg2,
    Bg3,
    Bg4,
    Bg5,
    Bg6,
    Bg7,
    Text1,
    Text2,
    Text3,
    Text4,
    Text5,
    Text6,
    OnAccent,
    CodeText,
    Border1,
    Border2,
    Border3,
    O02,
    O03,
    O04,
    O05,
    O06,
    O07,
    O08,
    O10,
    O12,
    O14,
    O15,
    O18,
    O20,
    O22,
    O25,
    O40,
    U25,
    U35,
    U94,
    Scrim,
    Accent,
    AccentText,
    Link,
    AccentMark,
    AccentWords,
    Focus,
    Success,
    SuccessText,
    SuccessFill,
    SuccessFillDim,
    Danger,
    DangerText,
    DangerMark,
    DangerFill,
    Attention,
    AttentionText,
    Warning,
    Info,
    InfoText,
    StateTodo,
    StateProgress,
    StateReview,
    StateDone,
    TypeBug,
    TypeStory,
    TypeTask,
    TypeSub,
    AreaInbox,
    AreaCode,
    AreaBranches,
    AreaRequests,
    Agent,
    AgentFill,
    Brand1,
    Brand2,
    Added1,
    Added2,
    Removed1,
    Removed2,
    Code1,
    Code2,
    Code3,
    Code4,
    Code5,
    Code6,
    Code8,
    Code9,
    Ansi0,
    Ansi1,
    Ansi2,
    Ansi3,
    Ansi4,
    Ansi5,
    Ansi6,
    Ansi7,
    Ansi8,
    Ansi9,
    Ansi10,
    Ansi11,
    Ansi12,
    Ansi13,
    Ansi14,
    Ansi15,
}

/// The tokens the Code choice brings (#12 D, D16): the diff's tints, the syntax colours and the terminal's. The
/// surface they are drawn on and the code's plain text (`code-07`) stay the window's.
pub fn is_code(i: usize) -> bool {
    i >= T::Added1 as usize
}

/// The syntax colours (the code's plain text, `code-07`, is the window's).
pub const SYNTAX: [T; 8] = [
    T::Code1,
    T::Code2,
    T::Code3,
    T::Code4,
    T::Code5,
    T::Code6,
    T::Code8,
    T::Code9,
];

/// The highlighter's code token `n` (`highlight::palette`, 1–8) as the theme's: keyword, function, string, number,
/// type, comment, member, operator.
pub fn syntax_token(n: u32) -> Option<T> {
    Some(match n {
        1 => T::Code1,
        2 => T::Code4,
        3 => T::Code2,
        4 => T::Code5,
        5 => T::Code3,
        6 => T::Code6,
        7 => T::Code9,
        8 => T::Code8,
        _ => return None,
    })
}

/// A surface text is read on: a token, with what is laid over it, in order — an overlay for a row under the pointer or
/// chosen (Design's `foundation.html` → Contrast), a line's diff tint and its changed word's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground(pub T, pub &'static [T]);

impl Ground {
    /// As the editor says it: `background-04`, `background-04 + overlay-05`.
    pub fn name(&self) -> String {
        std::iter::once(self.0)
            .chain(self.1.iter().copied())
            .map(|t| TOKENS[t as usize].0)
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// Its colour in `theme`, opaque.
    pub fn color(&self, theme: &Theme) -> u32 {
        self.color_on(theme, theme)
    }

    /// Its colour with its token from `base` and what is laid over it from `layers`: a window's page under a code
    /// theme's diff tints (D16).
    pub fn color_on(&self, base: &Theme, layers: &Theme) -> u32 {
        (self.1.iter()).fold(base.get(self.0) | 0xff, |ground, &o| {
            over(layers.get(o), ground)
        })
    }
}

/// Every surface text sits on: the ground, a page, a card, a menu, a chosen menu row, a dialog, and the hovered and
/// chosen rows of a page, a card and a menu.
pub const GROUNDS: [Ground; 10] = [
    Ground(T::Bg1, &[]),
    Ground(T::Bg2, &[]),
    Ground(T::Bg3, &[]),
    Ground(T::Bg4, &[]),
    Ground(T::Bg5, &[]),
    Ground(T::Bg6, &[]),
    Ground(T::Bg2, &[T::O05]),
    Ground(T::Bg2, &[T::O07]),
    Ground(T::Bg3, &[T::O05]),
    Ground(T::Bg4, &[T::O05]),
];

/// The quiet grey's: the page and the ground alone (`tokens.css`: it fails 4.5:1 on a menu).
const QUIET_GROUNDS: [Ground; 2] = [Ground(T::Bg1, &[]), Ground(T::Bg2, &[])];

/// Where code is read: the page (the diff, Code's file) and a card (a suggestion in a comment), and on either a changed
/// word of an added or a removed line — its line's tint with the word's over it, the most a diff lays under code (the
/// owner, 2026-12-23: code read under 4.5:1 there).
pub const CODE_GROUNDS: [Ground; 6] = [
    Ground(T::Bg2, &[]),
    Ground(T::Bg3, &[]),
    Ground(T::Bg2, &[T::Added1, T::Added2]),
    Ground(T::Bg2, &[T::Removed1, T::Removed2]),
    Ground(T::Bg3, &[T::Added1, T::Added2]),
    Ground(T::Bg3, &[T::Removed1, T::Removed2]),
];

/// Where the terminal's colours are read: its page, and a card.
pub const TERMINAL_GROUNDS: [Ground; 2] = [Ground(T::Bg2, &[]), Ground(T::Bg3, &[])];

/// The tokens that are text or a mark read as text, each at 4.5:1 on every ground it sits on.
pub const TEXT: [T; 21] = [
    T::Text1,
    T::Text2,
    T::Text3,
    T::Text4,
    T::Text5,
    T::Text6,
    T::CodeText,
    T::AccentText,
    T::Link,
    T::AccentMark,
    T::AccentWords,
    T::Success,
    T::SuccessText,
    T::Danger,
    T::DangerText,
    T::Attention,
    T::AttentionText,
    T::Warning,
    T::Info,
    T::InfoText,
    T::Agent,
];

/// The grounds the token or role row `i` is read on (a role is code): the terminal's colours and the diff's tints on
/// the page and a card alone.
pub fn grounds_of(i: usize) -> &'static [Ground] {
    let syntax = T::Code1 as usize..T::Ansi0 as usize;
    if i == T::Text6 as usize {
        &QUIET_GROUNDS
    } else if i == T::CodeText as usize || syntax.contains(&i) || i >= TOKENS.len() {
        &CODE_GROUNDS
    } else if i >= T::Added1 as usize {
        &TERMINAL_GROUNDS
    } else {
        &GROUNDS
    }
}

/// The terminal's sixteen colours (Design round 33, open question 7), in their order: black, red, green, yellow,
/// blue, magenta, cyan, white, then the bright ones. Code tokens: they follow the Code choice, as the syntax does.
pub const ANSI: [T; 16] = [
    T::Ansi0,
    T::Ansi1,
    T::Ansi2,
    T::Ansi3,
    T::Ansi4,
    T::Ansi5,
    T::Ansi6,
    T::Ansi7,
    T::Ansi8,
    T::Ansi9,
    T::Ansi10,
    T::Ansi11,
    T::Ansi12,
    T::Ansi13,
    T::Ansi14,
    T::Ansi15,
];

/// The surfaces from the ground up.
pub const SURFACES: [T; 7] = [T::Bg1, T::Bg2, T::Bg3, T::Bg4, T::Bg5, T::Bg6, T::Bg7];

/// The shadows under what is raised, from the lowest (`elevation-01` … `07`).
pub const ELEVATIONS: [&str; 7] = [
    "elevation-01",
    "elevation-02",
    "elevation-03",
    "elevation-04",
    "elevation-05",
    "elevation-06",
    "elevation-07",
];

pub fn index(name: &str) -> Option<usize> {
    TOKENS.iter().position(|(n, _, _)| *n == name)
}

/// The theme every other extends unless it names one.
pub const BASE: &str = "linear-dark";
/// The light one, chosen by the system when it is light.
pub const LIGHT: &str = "linear-light";

/// The built-in themes: (id, file), Linear's dark first; each dark one with its light one after it.
const BUILT_IN: [(&str, &str); 6] = [
    (
        "linear-dark",
        include_str!("../../../assets/themes/linear-dark.json"),
    ),
    (
        "linear-light",
        include_str!("../../../assets/themes/linear-light.json"),
    ),
    (
        "graphite-dark",
        include_str!("../../../assets/themes/graphite-dark.json"),
    ),
    (
        "graphite-light",
        include_str!("../../../assets/themes/graphite-light.json"),
    ),
    (
        "one-dark",
        include_str!("../../../assets/themes/one-dark.json"),
    ),
    (
        "one-light",
        include_str!("../../../assets/themes/one-light.json"),
    ),
];

/// One shadow of an elevation, in px: CSS's `x y blur spread color`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    /// 0xRRGGBBAA.
    pub color: u32,
}

/// How what a person brings in (a person, a project, a label) is coloured: one hue from its name, drawn at this
/// lightness and chroma in oklch; a mark's ground the hue at `tint` (0–1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Identity {
    pub lightness: f32,
    pub chroma: f32,
    pub tint: f32,
}

impl Default for Identity {
    fn default() -> Self {
        Self {
            lightness: 0.75,
            chroma: 0.125,
            tint: 0.16,
        }
    }
}

/// A theme ready to draw with: every token, 0xRRGGBBAA.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Its id: the built-in's, or the file's `name`.
    pub id: String,
    /// As shown: "Linear Dark", or the user's name.
    pub label: String,
    pub colors: [u32; TOKENS.len()],
    /// Each elevation's shadows, from the lowest.
    pub shadows: [Vec<Shadow>; 7],
    pub identity: Identity,
    /// The parse tree's roles it gives a colour of their own (`code.parameter`); the rest are drawn
    /// with their code token (#13, X45).
    pub roles: [Option<u32>; ROLES],
    /// Offered as a window theme: its file sets `colors` or `window`, or neither part apart.
    pub window: bool,
    /// Offered as a code theme: its file sets `colors` or `code`, or neither part apart.
    pub code: bool,
    /// Its file sets `window` and `code` apart, and is written back so.
    pub split: bool,
    /// Shipped with the app.
    pub built_in: bool,
    /// The plugin that brought it, by its name (#204).
    pub plugin: Option<String>,
    /// The theme it extends.
    pub extends: Option<String>,
    /// The tokens it sets itself (the rest come from `extends`).
    pub own: Vec<usize>,
    /// The roles it colours itself.
    pub own_roles: Vec<usize>,
    /// Its file sets its shadows or its identity itself.
    pub own_shadows: bool,
    pub own_identity: bool,
    /// What could not be read, and text under 4.5:1.
    pub problems: Vec<String>,
    /// The file it was read from (a user theme).
    pub file: Option<PathBuf>,
}

impl Theme {
    pub fn get(&self, t: T) -> u32 {
        self.colors[t as usize]
    }

    /// Light: its ground is lighter than its text.
    pub fn light(&self) -> bool {
        luminance(self.get(T::Bg1)) > luminance(self.get(T::Text1))
    }

    /// The theme as a JSON file: every token when `full`, else the ones it sets itself — in
    /// `window` and `code` when its file had them apart, else in `colors`.
    pub fn to_json(&self, full: bool) -> String {
        // The tokens written: every one, or the code part's (`Some(true)`), or the window's.
        let colors = |part: Option<bool>| {
            let mut colors = Map::new();
            for (i, (name, _, _)) in TOKENS.iter().enumerate() {
                if (full || self.own.contains(&i)) && part.is_none_or(|code| code == is_code(i)) {
                    colors.insert((*name).to_owned(), Value::String(hex(self.colors[i])));
                }
            }
            // Roles are code: in `colors` or `code`.
            if part != Some(false) {
                for (r, look) in role::ROLES.iter().enumerate() {
                    if let Some(c) = self.roles[r].filter(|_| full || self.own_roles.contains(&r)) {
                        colors.insert(format!("code.{}", look.name), Value::String(hex(c)));
                    }
                }
            }
            Value::Object(colors)
        };
        let mut root = Map::new();
        root.insert("name".into(), Value::String(self.id.clone()));
        if !full && let Some(e) = &self.extends {
            root.insert("extends".into(), Value::String(e.clone()));
        }
        if self.split && !full {
            let sets = |code: bool| {
                self.own.iter().any(|&i| is_code(i) == code) || (code && !self.own_roles.is_empty())
            };
            if self.window || sets(false) {
                root.insert("window".into(), colors(Some(false)));
            }
            if self.code || sets(true) {
                root.insert("code".into(), colors(Some(true)));
            }
        } else {
            root.insert("colors".into(), colors(None));
        }
        if full || self.own_shadows {
            let mut shadows = Map::new();
            for (name, list) in ELEVATIONS.iter().zip(&self.shadows) {
                shadows.insert((*name).to_owned(), Value::String(shadow_text(list)));
            }
            root.insert("shadows".into(), Value::Object(shadows));
        }
        if full || self.own_identity {
            let Identity {
                lightness,
                chroma,
                tint,
            } = self.identity;
            root.insert(
                "identity".into(),
                serde_json::json!({ "lightness": lightness, "chroma": chroma, "tint": tint }),
            );
        }
        serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default() + "\n"
    }

    /// The text tokens under 4.5:1 on a ground they sit on: (token, the lowest ratio, on which ground). The terminal's
    /// colours are read on code's grounds alone, a light theme's whites and a dark one's black left out.
    pub fn low_contrast(&self) -> Vec<(T, f32, Ground)> {
        let lowest = |t: T| {
            let (ratio, g) = grounds_of(t as usize)
                .iter()
                .map(|g| (contrast(self.get(t), g.color(self)), *g))
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
            (ratio < 4.5).then_some((t, ratio, g))
        };
        (TEXT.iter().chain(&SYNTAX).filter_map(|&t| lowest(t)))
            .chain(ansi_text(self.light()).filter_map(lowest))
            .collect()
    }
}

/// An elevation as its file writes it: `0 4px 16px #0000004d`, several joined by `, `.
fn shadow_text(list: &[Shadow]) -> String {
    let px = |v: f32| {
        if v == 0. {
            "0".to_owned()
        } else {
            format!("{v}px")
        }
    };
    list.iter()
        .map(|s| {
            let spread = if s.spread == 0. {
                String::new()
            } else {
                format!(" {}", px(s.spread))
            };
            format!(
                "{} {} {}{spread} {}",
                px(s.x),
                px(s.y),
                px(s.blur),
                hex(s.color)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `0 4px 16px #0000004d`, or several joined by commas: CSS's box-shadow with a hex colour.
pub fn parse_shadows(text: &str) -> Option<Vec<Shadow>> {
    let text = text.trim();
    if text == "none" {
        return Some(Vec::new());
    }
    text.split(',')
        .map(|one| {
            let mut nums = Vec::new();
            let mut color = None;
            for word in one.split_whitespace() {
                if word.starts_with('#') {
                    color = Some(parse_hex(word)?);
                } else {
                    nums.push(
                        word.strip_suffix("px")
                            .unwrap_or(word)
                            .parse::<f32>()
                            .ok()?,
                    );
                }
            }
            let (x, y, blur, spread) = match nums[..] {
                [x, y] => (x, y, 0., 0.),
                [x, y, blur] => (x, y, blur, 0.),
                [x, y, blur, spread] => (x, y, blur, spread),
                _ => return None,
            };
            Some(Shadow {
                x,
                y,
                blur,
                spread,
                color: color?,
            })
        })
        .collect()
}

/// A theme file as read: its fields, before `extends` is followed.
#[derive(Clone, Debug, Default)]
struct Raw {
    id: String,
    label: String,
    extends: Option<String>,
    colors: Vec<(usize, u32)>,
    roles: Vec<(usize, u32)>,
    shadows: Vec<(usize, Vec<Shadow>)>,
    identity: Option<Identity>,
    problems: Vec<String>,
    built_in: bool,
    plugin: Option<String>,
    file: Option<PathBuf>,
    window: bool,
    code: bool,
    split: bool,
}

fn label_of(id: &str) -> String {
    match id {
        "linear-dark" => "Linear Dark".into(),
        "linear-light" => "Linear Light".into(),
        "graphite-dark" => "Graphite Dark".into(),
        "graphite-light" => "Graphite Light".into(),
        "one-dark" => "One Dark".into(),
        "one-light" => "One Light".into(),
        other => other.to_owned(),
    }
}

/// Reads one theme file; `fallback` names it when it has no `name`.
fn read_raw(text: &str, fallback: &str) -> Raw {
    let mut raw = Raw {
        id: fallback.to_owned(),
        label: label_of(fallback),
        window: true,
        code: true,
        ..Raw::default()
    };
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            raw.problems.push(format!("Not JSON: {e}"));
            return raw;
        }
    };
    let Some(obj) = value.as_object() else {
        raw.problems.push("Not a JSON object".into());
        return raw;
    };
    if let Some(name) = obj
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.is_empty())
    {
        raw.id = name.to_owned();
        raw.label = label_of(name);
    }
    raw.extends = obj
        .get("extends")
        .and_then(Value::as_str)
        .map(str::to_owned);
    for key in obj.keys() {
        match key.as_str() {
            "name" | "extends" | "colors" | "window" | "code" | "shadows" | "identity" => {}
            // The panes are always islands: a theme does not change them.
            "islands" => raw
                .problems
                .push("“islands” is not a theme's: the panes are always islands".into()),
            _ => raw.problems.push(format!("Unknown field “{key}”")),
        }
    }
    // A file may set the window and the code apart; a theme with one of them is offered there only.
    let (window, code) = (obj.contains_key("window"), obj.contains_key("code"));
    if window || code {
        let both = obj.contains_key("colors");
        raw.window = window || both;
        raw.code = code || both;
        raw.split = true;
    }
    // Each field and the part it may set: any token, the window's, the code's.
    for (field, part) in [
        ("colors", None),
        ("window", Some(false)),
        ("code", Some(true)),
    ] {
        let Some(colors) = obj.get(field) else {
            continue;
        };
        let Some(colors) = colors.as_object() else {
            raw.problems.push(format!("“{field}” is not an object"));
            continue;
        };
        for (name, value) in colors {
            // A role by name (`code.parameter`): its own colour (#13, X45).
            if let Some(r) = name.strip_prefix("code.") {
                if part == Some(false) {
                    raw.problems.push(format!("“{name}” belongs in “code”"));
                    continue;
                }
                let Some(r) = role::named(r) else {
                    raw.problems.push(format!("No role “{name}”"));
                    continue;
                };
                match value.as_str().and_then(parse_hex) {
                    Some(c) => raw.roles.push((r, c)),
                    None => raw.problems.push(format!(
                        "{name}: “{value}” is not #rgb, #rrggbb or #rrggbbaa"
                    )),
                }
                continue;
            }
            let Some(i) = index(name) else {
                raw.problems.push(format!("No token “{name}”"));
                continue;
            };
            if let Some(code) = part
                && code != is_code(i)
            {
                let home = if is_code(i) { "code" } else { "window" };
                raw.problems.push(format!("“{name}” belongs in “{home}”"));
                continue;
            }
            match value.as_str().and_then(parse_hex) {
                Some(c) => raw.colors.push((i, c)),
                None => raw.problems.push(format!(
                    "{name}: “{value}” is not #rgb, #rrggbb or #rrggbbaa"
                )),
            }
        }
    }
    match obj.get("shadows").map(Value::as_object) {
        None => {}
        Some(None) => raw.problems.push("“shadows” is not an object".into()),
        Some(Some(shadows)) => {
            for (name, value) in shadows {
                let Some(i) = ELEVATIONS.iter().position(|e| e == name) else {
                    raw.problems.push(format!("No shadow “{name}”"));
                    continue;
                };
                match value.as_str().and_then(parse_shadows) {
                    Some(list) => raw.shadows.push((i, list)),
                    None => raw
                        .problems
                        .push(format!("{name}: “{value}” is not “x y blur [spread] #hex”")),
                }
            }
        }
    }
    if let Some(identity) = obj.get("identity") {
        let num = |k: &str| identity.get(k).and_then(Value::as_f64).map(|v| v as f32);
        match (num("lightness"), num("chroma"), num("tint")) {
            (Some(lightness), Some(chroma), Some(tint)) => {
                raw.identity = Some(Identity {
                    lightness,
                    chroma,
                    tint,
                })
            }
            _ => raw
                .problems
                .push("“identity” needs “lightness”, “chroma” and “tint”, as numbers".into()),
        }
    }
    raw
}

/// The built-in themes and the user's (`user`: (file, text)), each with `extends` followed.
pub fn resolve(user: &[(PathBuf, String)]) -> Vec<Theme> {
    resolve_with(&[], user)
}

/// The built-in themes, the plugins' (`plugins`: (the plugin's name, a theme file's text), #204) and the user's, each
/// with `extends` followed. A plugin's theme that takes a name already taken is left out.
pub fn resolve_with(plugins: &[(String, String)], user: &[(PathBuf, String)]) -> Vec<Theme> {
    let mut raws: Vec<Raw> = BUILT_IN
        .iter()
        .map(|(id, text)| Raw {
            built_in: true,
            ..read_raw(text, id)
        })
        .collect();
    for (plugin, text) in plugins {
        let raw = Raw {
            plugin: Some(plugin.clone()),
            ..read_raw(text, &format!("{plugin}-theme"))
        };
        if !raws.iter().any(|r| r.id == raw.id) {
            raws.push(raw);
        }
    }
    for (file, text) in user {
        let stem = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("theme")
            .to_owned();
        let mut raw = read_raw(text, &stem);
        raw.file = Some(file.clone());
        // A user theme may not take a built-in's name: it would hide it.
        if BUILT_IN.iter().any(|(id, _)| *id == raw.id) {
            raw.problems
                .push(format!("“{}” is a built-in theme's name", raw.id));
            raw.id = stem.clone();
            raw.label = stem;
        }
        if raws.iter().any(|r| r.id == raw.id) {
            raw.problems
                .push(format!("Another theme is called “{}”", raw.id));
            continue;
        }
        raws.push(raw);
    }
    let mut out = Vec::new();
    for (k, raw) in raws.iter().enumerate() {
        let mut problems = raw.problems.clone();
        // The chain of themes it extends, nearest first; Linear Dark under them all.
        let mut chain: Vec<&Raw> = vec![raw];
        let mut next = if k == 0 {
            None
        } else {
            Some(raw.extends.clone().unwrap_or_else(|| BASE.into()))
        };
        while let Some(id) = next {
            match raws.iter().find(|r| r.id == id) {
                Some(r) if chain.iter().any(|c| c.id == r.id) => {
                    problems.push(format!("“extends” goes round in a circle through “{id}”"));
                    break;
                }
                Some(r) => {
                    chain.push(r);
                    next = (r.id != BASE).then(|| r.extends.clone().unwrap_or_else(|| BASE.into()));
                }
                None => {
                    problems.push(format!("“extends”: no theme “{id}”"));
                    chain.push(&raws[0]);
                    break;
                }
            }
        }
        // The base is drawn whole: what it lacks is said, and the rest stays black.
        if k == 0 {
            let missing: Vec<&str> = (0..TOKENS.len())
                .filter(|i| !raw.colors.iter().any(|(j, _)| j == i))
                .map(|i| TOKENS[i].0)
                .collect();
            if !missing.is_empty() {
                problems.push(format!("No colour for {}", missing.join(", ")));
            }
        }
        let mut colors = [0u32; TOKENS.len()];
        let mut shadows: [Vec<Shadow>; 7] = Default::default();
        let mut identity = Identity::default();
        let mut roles = [None; ROLES];
        for r in chain.iter().rev() {
            for &(i, c) in &r.colors {
                colors[i] = c;
            }
            for &(i, c) in &r.roles {
                roles[i] = Some(c);
            }
            for (i, list) in &r.shadows {
                shadows[*i] = list.clone();
            }
            if let Some(id) = r.identity {
                identity = id;
            }
        }
        let mut theme = Theme {
            id: raw.id.clone(),
            label: raw.label.clone(),
            colors,
            shadows,
            identity,
            roles,
            window: raw.window,
            code: raw.code,
            split: raw.split,
            built_in: raw.built_in,
            plugin: raw.plugin.clone(),
            extends: raw.extends.clone(),
            own: raw.colors.iter().map(|(i, _)| *i).collect(),
            own_roles: raw.roles.iter().map(|(i, _)| *i).collect(),
            own_shadows: !raw.shadows.is_empty(),
            own_identity: raw.identity.is_some(),
            problems: Vec::new(),
            file: raw.file.clone(),
        };
        for (t, ratio, on) in theme.low_contrast() {
            problems.push(format!(
                "{} is {ratio:.1}:1 on {}; text needs 4.5:1",
                TOKENS[t as usize].0,
                on.name()
            ));
        }
        theme.problems = problems;
        out.push(theme);
    }
    out
}

/// The folder of the user's themes.
pub fn folder() -> Option<PathBuf> {
    Some(crate::platform::data_dir()?.join("themes"))
}

/// Every `.json` file of the themes folder, by name.
pub fn read_folder() -> Vec<(PathBuf, String)> {
    let Some(dir) = folder() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(PathBuf, String)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| std::fs::read_to_string(&p).ok().map(|t| (p, t)))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// The terminal's colours read as text on a theme light (`light`) or dark: a dark theme's black and a light one's two
/// whites are grounds a program paints behind text (Design, 2026-12-03), not text that needs 4.5:1.
pub fn ansi_text(light: bool) -> impl Iterator<Item = T> {
    let ground: &[T] = if light {
        &[T::Ansi7, T::Ansi15]
    } else {
        &[T::Ansi0]
    };
    ANSI.into_iter().filter(move |t| !ground.contains(t))
}

/// The syntax and terminal colours of `code` under 4.5:1 where the Code choice draws them (D16): on `window`'s page and
/// card, under `code`'s own diff tints. (token, its lowest ratio)
pub fn code_on(code: &Theme, window: &Theme) -> Vec<(T, f32)> {
    (SYNTAX.into_iter())
        .chain(ansi_text(window.light()))
        .map(|t| {
            let worst = grounds_of(t as usize)
                .iter()
                .map(|g| contrast(code.get(t), g.color_on(window, code)))
                .fold(f32::MAX, f32::min);
            (t, worst)
        })
        .filter(|(_, ratio)| *ratio < 4.5)
        .collect()
}

/// When the themes folder last changed (its files' times, summed), to notice an edit.
pub fn folder_stamp() -> u128 {
    let Some(Ok(entries)) = folder().map(std::fs::read_dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .fold(1, |a, b| a.wrapping_add(b))
}

/// `#rgb`, `#rrggbb` or `#rrggbbaa` as 0xRRGGBBAA.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        3 => {
            let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
            Some((r * 0x11) << 24 | (g * 0x11) << 16 | (b * 0x11) << 8 | 0xff)
        }
        6 => Some(v << 8 | 0xff),
        8 => Some(v),
        _ => None,
    }
}

/// 0xRRGGBBAA as `#rrggbb`, or `#rrggbbaa` when not opaque.
pub fn hex(c: u32) -> String {
    if c & 0xff == 0xff {
        format!("#{:06x}", c >> 8)
    } else {
        format!("#{c:08x}")
    }
}

/// `c` as hue (0–360), saturation, value and alpha (0–1): the colour picker's terms.
pub fn to_hsva(c: u32) -> [f32; 4] {
    let ch = |shift: u32| ((c >> shift) & 0xff) as f32 / 255.;
    let (r, g, b, a) = (ch(24), ch(16), ch(8), ch(0));
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d == 0. {
        0.
    } else if max == r {
        60. * ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        60. * ((b - r) / d + 2.)
    } else {
        60. * ((r - g) / d + 4.)
    };
    let s = if max == 0. { 0. } else { d / max };
    [h, s, max, a]
}

/// The colour of hue, saturation, value and alpha.
pub fn from_hsva([h, s, v, a]: [f32; 4]) -> u32 {
    let c = v * s;
    let at = h.rem_euclid(360.) / 60.;
    let x = c * (1. - (at % 2. - 1.).abs());
    let (r, g, b) = match at as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let byte = |f: f32| ((f + v - c).clamp(0., 1.) * 255.).round() as u32;
    byte(r) << 24 | byte(g) << 16 | byte(b) << 8 | (a.clamp(0., 1.) * 255.).round() as u32
}

pub fn luminance(c: u32) -> f32 {
    let ch = |shift: u32| {
        let v = ((c >> shift) & 0xff) as f32 / 255.;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(24) + 0.7152 * ch(16) + 0.0722 * ch(8)
}

/// `top` laid over `under` (opaque).
fn over(top: u32, under: u32) -> u32 {
    let a = (top & 0xff) as f32 / 255.;
    let mix = |shift: u32| {
        let t = ((top >> shift) & 0xff) as f32;
        let u = ((under >> shift) & 0xff) as f32;
        ((t * a + u * (1. - a)).round() as u32) << shift
    };
    mix(24) | mix(16) | mix(8) | 0xff
}

/// The WCAG contrast of text `ink` on `ground`.
pub fn contrast(ink: u32, ground: u32) -> f32 {
    let ink = over(ink, ground);
    let (a, b) = (luminance(ink), luminance(ground));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `ink` moved toward white on a dark theme, black on a light one, until it reads at 4.5:1 on every ground of
/// `grounds` — the editor's "Raise to 4.5:1".
pub fn raise(theme: &Theme, grounds: &[Ground], ink: u32) -> u32 {
    let worst = |c: u32| {
        grounds
            .iter()
            .map(|g| contrast(c, g.color(theme)))
            .fold(f32::MAX, f32::min)
    };
    let target: u32 = if theme.light() {
        0x000000ff
    } else {
        0xffffffff
    };
    let mut c = ink | 0xff;
    for step in 1..=20 {
        if worst(c) >= 4.5 {
            break;
        }
        let k = step as f32 / 20.;
        let mix = |shift: u32| {
            let a = ((ink >> shift) & 0xff) as f32;
            let b = ((target >> shift) & 0xff) as f32;
            ((a + (b - a) * k).round() as u32) << shift
        };
        c = mix(24) | mix(16) | mix(8) | 0xff;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_to_the_pickers_terms_and_back() {
        for c in [
            0xff0000ff, 0x61afefff, 0x282c34ff, 0x00000000, 0xffffff80, 0x98c37940,
        ] {
            assert_eq!(from_hsva(to_hsva(c)), c, "{c:08x}");
        }
        let [h, s, v, a] = to_hsva(0x00ff00ff);
        assert_eq!((h, s, v, a), (120., 1., 1., 1.));
        // A grey has no hue: any gives it back.
        assert_eq!(from_hsva([200., 0., 0.5, 1.]), 0x808080ff);
    }

    #[test]
    fn every_built_in_sets_every_token_and_reads_at_four_and_a_half_to_one() {
        let themes = resolve(&[]);
        assert_eq!(themes[0].id, BASE);
        for t in &themes {
            assert!(t.problems.is_empty(), "{}: {:?}", t.id, t.problems);
            assert!(t.shadows.iter().all(|s| !s.is_empty()), "{}", t.id);
        }
        let light = themes.iter().find(|t| t.id == LIGHT).unwrap();
        assert!(light.light() && !themes[0].light());
        // Every token is set: none extends another. Each dark one has its light one.
        for (id, _) in BUILT_IN {
            let t = themes.iter().find(|t| t.id == id).unwrap();
            assert_eq!(t.own.len(), TOKENS.len(), "{id}");
            assert_eq!(t.light(), id.ends_with("-light"), "{id}");
            let pair = match id.strip_suffix("-dark") {
                Some(family) => format!("{family}-light"),
                None => id.replace("-light", "-dark"),
            };
            assert!(BUILT_IN.iter().any(|(p, _)| *p == pair), "{id}");
        }
    }

    #[test]
    fn a_user_theme_extends_and_lists_its_problems() {
        let text = r##"{ "name": "mine", "extends": "linear-light", "islands": false,
            "colors": { "interactive-01": "#e5c07b", "nope": "#fff", "code-01": "blue", "code.parameter": "#d19a66" } }"##;
        let themes = resolve(&[(PathBuf::from("/t/mine.json"), text.into())]);
        let light = themes.iter().find(|t| t.id == LIGHT).unwrap();
        let mine = themes.iter().find(|t| t.id == "mine").unwrap();
        assert_eq!(mine.get(T::Accent), 0xe5c07bff);
        assert_eq!(mine.get(T::Bg1), light.get(T::Bg1));
        assert_eq!(mine.shadows, light.shadows);
        assert!(mine.window && mine.code);
        // A role by name keeps its colour (#13).
        let parameter = role::named("parameter").unwrap();
        assert_eq!(mine.roles[parameter], Some(0xd19a66ff));
        assert!(
            mine.to_json(false)
                .contains("\"code.parameter\": \"#d19a66\"")
        );
        // `islands` is no theme's: the panes are always islands, and the file is told so.
        let read = mine.problems.iter().filter(|p| !p.contains(":1 on"));
        assert_eq!(read.count(), 3, "{:?}", mine.problems);
        assert!(mine.problems.iter().any(|p| p.contains("always islands")));
        let json = mine.to_json(false);
        assert!(json.contains("\"extends\": \"linear-light\""));
        assert!(!json.contains("islands") && !json.contains("shadows"));
    }

    #[test]
    fn shadows_and_the_identity_are_read_and_written_back() {
        let text = r##"{ "name": "deep",
            "shadows": { "elevation-05": "0 12px 32px #00000080, 0 0 0 1px #ffffff1a", "elevation-09": "0 1px #000" },
            "identity": { "lightness": 0.6, "chroma": 0.1, "tint": 0.2 } }"##;
        let themes = resolve(&[(PathBuf::from("/t/deep.json"), text.into())]);
        let deep = themes.iter().find(|t| t.id == "deep").unwrap();
        assert_eq!(
            deep.shadows[4],
            [
                Shadow {
                    x: 0.,
                    y: 12.,
                    blur: 32.,
                    spread: 0.,
                    color: 0x00000080
                },
                Shadow {
                    x: 0.,
                    y: 0.,
                    blur: 0.,
                    spread: 1.,
                    color: 0xffffff1a
                },
            ]
        );
        assert_eq!(deep.shadows[0], themes[0].shadows[0]);
        assert_eq!(deep.identity.lightness, 0.6);
        assert_eq!(deep.problems, ["No shadow “elevation-09”"]);
        let json = deep.to_json(false);
        assert!(json.contains("\"elevation-05\": \"0 12px 32px #00000080, 0 0 0 1px #ffffff1a\""));
        let again = resolve(&[(PathBuf::from("/t/deep.json"), json)]);
        let again = again.iter().find(|t| t.id == "deep").unwrap();
        assert_eq!(
            (&again.shadows, again.identity),
            (&deep.shadows, deep.identity)
        );
    }

    #[test]
    fn a_plugins_theme_comes_after_the_built_in_ones_and_before_yours() {
        let plugins = [
            (
                "catppuccin".to_owned(),
                r##"{ "name": "mocha", "colors": { "code-01": "#f38ba8" } }"##.to_owned(),
            ),
            // A built-in's name is not a plugin's to take.
            (
                "thief".to_owned(),
                r##"{ "name": "linear-light" }"##.to_owned(),
            ),
        ];
        let user = [(
            PathBuf::from("/t/mine.json"),
            r##"{ "name": "mine", "extends": "mocha" }"##.into(),
        )];
        let themes = resolve_with(&plugins, &user);
        let ids: Vec<&str> = themes.iter().map(|t| t.id.as_str()).collect();
        let (mocha, mine) = (
            ids.iter().position(|&i| i == "mocha"),
            ids.iter().position(|&i| i == "mine"),
        );
        assert_eq!(mocha, Some(BUILT_IN.len()));
        assert_eq!(mine, Some(BUILT_IN.len() + 1));
        let mocha = &themes[BUILT_IN.len()];
        assert_eq!(mocha.plugin.as_deref(), Some("catppuccin"));
        assert!(!mocha.built_in);
        assert_eq!(mocha.get(T::Code1), 0xf38ba8ff);
        // Yours may build on a plugin's.
        assert_eq!(themes[BUILT_IN.len() + 1].get(T::Code1), 0xf38ba8ff);
        let light = themes.iter().find(|t| t.id == LIGHT).unwrap();
        assert!(light.built_in && light.plugin.is_none());
    }

    #[test]
    fn window_and_code_set_their_parts_apart() {
        let text =
            r##"{ "name": "ink", "code": { "code-01": "#ff9e64", "background-01": "#000" } }"##;
        let themes = resolve(&[(PathBuf::from("/t/ink.json"), text.into())]);
        let ink = themes.iter().find(|t| t.id == "ink").unwrap();
        assert!(ink.code && !ink.window);
        assert_eq!(ink.get(T::Code1), 0xff9e64ff);
        assert_eq!(ink.get(T::Bg1), themes[0].get(T::Bg1));
        assert_eq!(ink.problems, ["“background-01” belongs in “window”"]);
        let json = ink.to_json(false);
        assert!(
            json.contains("\"code\"")
                && !json.contains("\"colors\"")
                && !json.contains("\"window\"")
        );
        // Read back, it is the same theme.
        let again = resolve(&[(PathBuf::from("/t/ink.json"), json)]);
        let again = again.iter().find(|t| t.id == "ink").unwrap();
        assert_eq!(
            (again.colors, again.window, again.code),
            (ink.colors, false, true)
        );
        let both = resolve(&[(
            PathBuf::from("/t/both.json"),
            r##"{ "name": "both", "window": { "interactive-01": "#5e6ad2" }, "code": {} }"##.into(),
        )]);
        let both = both.iter().find(|t| t.id == "both").unwrap();
        assert!(both.window && both.code && both.problems.is_empty());
    }

    #[test]
    fn light_code_on_a_dark_window_is_said() {
        let themes = resolve(&[]);
        let find = |id: &str| themes.iter().find(|t| t.id == id).unwrap();
        assert!(code_on(find(BASE), find(BASE)).is_empty());
        assert!(!code_on(find(LIGHT), find(BASE)).is_empty());
    }

    #[test]
    fn the_quiet_grey_is_read_on_the_page_and_the_ground_alone() {
        assert_eq!(grounds_of(T::Text6 as usize), &QUIET_GROUNDS);
        assert_eq!(grounds_of(T::Code1 as usize), &CODE_GROUNDS);
        assert_eq!(grounds_of(T::CodeText as usize), &CODE_GROUNDS);
        assert_eq!(grounds_of(T::Ansi1 as usize), &TERMINAL_GROUNDS);
        assert_eq!(grounds_of(TOKENS.len()), &CODE_GROUNDS);
        assert_eq!(grounds_of(T::Text5 as usize).len(), GROUNDS.len());
        assert_eq!(
            Ground(T::Bg4, &[T::O05]).name(),
            "background-04 + overlay-05"
        );
        assert_eq!(
            CODE_GROUNDS[2].name(),
            "background-02 + diff-added-01 + diff-added-02"
        );
    }

    #[test]
    fn the_highlighters_tokens_land_on_their_jobs() {
        let job = |n: u32| TOKENS[syntax_token(n).unwrap() as usize].2;
        let palette = crate::highlight::palette::KEYWORD;
        assert_eq!(job(palette), "keyword");
        assert_eq!(job(crate::highlight::palette::GREEN), "string");
        assert_eq!(job(crate::highlight::palette::YELLOW), "type");
        assert_eq!(job(crate::highlight::palette::BLUE), "function");
        assert_eq!(job(crate::highlight::palette::COMMENT), "comment");
        assert_eq!(syntax_token(0), None);
    }

    #[test]
    fn a_broken_file_or_a_circle_is_a_problem_not_a_failure() {
        let themes = resolve(&[
            (
                PathBuf::from("/t/a.json"),
                r#"{ "name": "a", "extends": "b" }"#.into(),
            ),
            (
                PathBuf::from("/t/b.json"),
                r#"{ "name": "b", "extends": "a" }"#.into(),
            ),
            (PathBuf::from("/t/c.json"), "{ not json".into()),
        ]);
        let a = themes.iter().find(|t| t.id == "a").unwrap();
        assert!(a.problems.iter().any(|p| p.contains("circle")));
        let c = themes.iter().find(|t| t.id == "c").unwrap();
        assert!(c.problems[0].starts_with("Not JSON"));
        assert_eq!(c.colors, themes[0].colors);
    }

    #[test]
    fn hex_reads_three_six_and_eight_digits() {
        assert_eq!(parse_hex("#fff"), Some(0xffffffff));
        assert_eq!(parse_hex("#61afef"), Some(0x61afefff));
        assert_eq!(parse_hex("#98c3791f"), Some(0x98c3791f));
        assert_eq!(parse_hex("61afef"), None);
        assert_eq!(hex(0x98c3791f), "#98c3791f");
    }

    #[test]
    fn raising_a_dim_label_reaches_the_bar() {
        let base = &resolve(&[])[0];
        let raised = raise(base, &GROUNDS, 0x3c4048ff);
        assert!(
            GROUNDS
                .iter()
                .all(|g| contrast(raised, g.color(base)) >= 4.5)
        );
    }
}
