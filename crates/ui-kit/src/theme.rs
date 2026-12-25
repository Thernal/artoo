//! The colours the window draws with, read from the theme in use (#12, `crate::themes`): each
//! function names the token it reads from `../Design/tokens.css`'s theme layer. The window theme
//! gives the chrome and the diff's surface; the code theme (the window's, unless Settings →
//! Appearance → Code picks another) gives the diff's tints and the syntax colours (D16).

pub use crate::themes::T;
use crate::themes::{self, TOKENS, Theme};
use gpui::{Hsla, Rgba, SharedString, rgba};
use std::sync::RwLock;

/// The interface's face unless another is chosen: Inter (`tokens::FONT_FAMILY_BASE`), bundled with the app.
pub const UI_FONT: &str = crate::tokens::FONT_FAMILY_BASE;
/// The code's face unless another is chosen: JetBrains Mono (`tokens::FONT_FAMILY_CODE`), bundled with the app.
pub const CODE_FONT: &str = crate::tokens::FONT_FAMILY_CODE;

// ---- the faces chosen (#24) -----------------------------------------------------------------

/// The faces chosen in Settings → Appearance → Fonts and size (`fonts.txt`: `ui=` and `code=`
/// lines, a face's family name each; none is the default).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Faces {
    pub ui: Option<String>,
    pub code: Option<String>,
}

impl Faces {
    fn parse(text: &str) -> Self {
        let mut faces = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = Some(value.trim().to_owned()).filter(|v| !v.is_empty());
            match key.trim() {
                "ui" => faces.ui = value,
                "code" => faces.code = value,
                _ => {}
            }
        }
        faces
    }

    fn text(&self) -> String {
        let line =
            |key: &str, face: &Option<String>| format!("{key}={}\n", face.as_deref().unwrap_or(""));
        line("ui", &self.ui) + &line("code", &self.code)
    }
}

/// The interface's face and the code's, as drawn.
static FACES: RwLock<(SharedString, SharedString)> = RwLock::new((
    SharedString::new_static(UI_FONT),
    SharedString::new_static(CODE_FONT),
));

fn draw_faces(faces: &Faces) {
    let face = |chosen: &Option<String>, default: &'static str| {
        chosen
            .clone()
            .map_or(SharedString::new_static(default), SharedString::from)
    };
    if let Ok(mut drawn) = FACES.write() {
        *drawn = (face(&faces.ui, UI_FONT), face(&faces.code, CODE_FONT));
    }
}

/// The face the interface is drawn in.
pub fn ui_font() -> SharedString {
    FACES.read().map_or(UI_FONT.into(), |f| f.0.clone())
}

/// The face the code is drawn in.
pub fn code_font() -> SharedString {
    FACES.read().map_or(CODE_FONT.into(), |f| f.1.clone())
}

/// The faces chosen.
pub fn faces() -> Faces {
    let chosen = |face: SharedString, default: &str| (face != default).then(|| face.to_string());
    Faces {
        ui: chosen(ui_font(), UI_FONT),
        code: chosen(code_font(), CODE_FONT),
    }
}

/// Draws with `faces` and keeps them.
pub fn choose_faces(faces: &Faces) {
    crate::storage::save("fonts.txt", faces.text());
    draw_faces(faces);
}

/// The tokens in use, and the window theme's shadows and identity.
type Colors = [u32; TOKENS.len()];

struct Drawn {
    colors: Colors,
    shadows: [Vec<themes::Shadow>; 7],
    identity: themes::Identity,
}

static CURRENT: RwLock<Option<Drawn>> = RwLock::new(None);

/// Draws with `window`, its code layer from `code` when given.
pub fn set(window: &Theme, code: Option<&Theme>) {
    let code = code.unwrap_or(window);
    let mut colors = [0u32; TOKENS.len()];
    for (i, c) in colors.iter_mut().enumerate() {
        *c = if themes::is_code(i) {
            code.colors[i]
        } else {
            window.colors[i]
        };
    }
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(Drawn {
            colors,
            shadows: window.shadows.clone(),
            identity: window.identity,
        });
    }
    if let Ok(mut roles) = ROLE_COLORS.write() {
        *roles = code.roles;
    }
}

/// Before a theme is set (tests): Linear Dark.
fn base_theme() -> &'static Theme {
    static BASE: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
    BASE.get_or_init(|| themes::resolve(&[]).swap_remove(0))
}

fn raw(i: usize) -> u32 {
    if let Ok(current) = CURRENT.read()
        && let Some(drawn) = current.as_ref()
    {
        return drawn.colors[i];
    }
    base_theme().colors[i]
}

/// Token `t` of the theme in use.
pub fn get(t: T) -> Rgba {
    rgba(raw(t as usize))
}

/// Whether the window's theme is light: its ground lighter than its text.
pub fn light() -> bool {
    themes::luminance(raw(T::Bg1 as usize)) > themes::luminance(raw(T::Text1 as usize))
}

/// A hue at `percent` over whatever is under it: tokens.css's `--tint-<hue>-NN` (`tint(T::Accent, 16)`), so a hue
/// changed carries its tints.
pub fn tint(hue: T, percent: u32) -> Rgba {
    let c = raw(hue as usize);
    let alpha = ((c & 0xff) * percent.min(100) + 50) / 100;
    rgba(c & 0xffffff00 | alpha)
}

// ---- surfaces, text, edges ----------------------------------------------------------------------

/// The ground: the window behind the menu. `--background-01`
pub fn base() -> Rgba {
    get(T::Bg1)
}

/// A page: the panel inset on the ground. `--background-02`
pub fn panel() -> Rgba {
    get(T::Bg2)
}

/// The diff and Code's file: on the page. `--background-02`
pub fn editor() -> Rgba {
    get(T::Bg2)
}

/// A card or a block raised on the page. `--background-03`
pub fn card() -> Rgba {
    get(T::Bg3)
}

/// What floats: a menu, a tooltip, a popover. `--background-04`
pub fn floating() -> Rgba {
    get(T::Bg4)
}

/// A hover card, a floating bar of actions. `--background-05`
pub fn hover_card() -> Rgba {
    get(T::Bg5)
}

/// A dialog laid over the page; a board's group head. `--background-06`
pub fn dialog() -> Rgba {
    get(T::Bg6)
}

/// A chip on what floats: a count, a keycap while ⌘ is held. `--background-07`
pub fn chip() -> Rgba {
    get(T::Bg7)
}

/// Nothing: a border kept for its width, drawn only when it means something (a pane with the keyboard).
pub fn clear() -> Rgba {
    Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 0.,
    }
}

/// A hairline that parts a page: a panel's edge, the rule between panes. `--border-01`
pub fn island_border() -> Rgba {
    get(T::Border1)
}

/// A control's edge. `--border-02`
pub fn border() -> Rgba {
    get(T::Border2)
}

/// The ring of what floats. `--border-03`
pub fn float_ring() -> Rgba {
    get(T::Border3)
}

/// A row under the pointer (round 94: the quietest fill). `--overlay-04`
pub fn hover() -> Rgba {
    get(T::O04)
}

/// A chosen row in a menu or a list. `--overlay-07`
pub fn selected() -> Rgba {
    get(T::O07)
}

/// White (black on a light theme) at a step over any surface: 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 15, 18, 20, 22,
/// 25 or 40. `--overlay-NN`; a step between two is the one under it.
pub fn overlay(step: u32) -> Rgba {
    get(match step {
        ..=2 => T::O02,
        3 => T::O03,
        4 => T::O04,
        5 => T::O05,
        6 => T::O06,
        7 => T::O07,
        8..=9 => T::O08,
        10..=11 => T::O10,
        12..=13 => T::O12,
        14 => T::O14,
        15..=17 => T::O15,
        18..=19 => T::O18,
        20..=21 => T::O20,
        22..=24 => T::O22,
        25..=39 => T::O25,
        _ => T::O40,
    })
}

/// Black over any surface: a well (25), a soft scrim (35), a lightbox (94). `--underlay-NN`
pub fn underlay(step: u32) -> Rgba {
    get(match step {
        ..=25 => T::U25,
        26..=35 => T::U35,
        _ => T::U94,
    })
}

/// What lies under a dialog. `--scrim`
pub fn scrim() -> Rgba {
    get(T::Scrim)
}

/// A title, a name, what is chosen. `--content-01`
pub fn text() -> Rgba {
    get(T::Text1)
}

/// Body: a row's text, what is said. `--content-02`
pub fn body() -> Rgba {
    get(T::Text2)
}

/// Secondary on a dialog or a chosen row. `--content-03`
pub fn secondary() -> Rgba {
    get(T::Text3)
}

/// Quiet words on a card or a board's band. `--content-04`
pub fn quiet_on_card() -> Rgba {
    get(T::Text4)
}

/// Secondary: labels, glyphs, meta — 4.5:1 on every surface. `--content-05`
pub fn muted() -> Rgba {
    get(T::Text5)
}

/// Labels, line numbers: 4.5:1 on every surface. `--content-05`
pub fn faint() -> Rgba {
    get(T::Text5)
}

/// Quiet: on the page and the ground alone (under 4.5:1 on what floats). `--content-06`
pub fn quiet() -> Rgba {
    get(T::Text6)
}

/// Ink on the accent and on every filled button. `--content-on-accent`
pub fn on_accent() -> Rgba {
    get(T::OnAccent)
}

/// The code's own text: the window's (D16). `--code-07`
pub fn code_text() -> Rgba {
    get(T::CodeText)
}

// ---- the accent -------------------------------------------------------------------------------------

/// The accent as a fill: the primary button, a switch on, the chosen state. `--interactive-01`
pub fn accent() -> Rgba {
    get(T::Accent)
}

/// The accent on text: a dot, a caret, a word. `--interactive-02`
pub fn accent_text() -> Rgba {
    get(T::AccentText)
}

/// A link. `--interactive-03`
pub fn link() -> Rgba {
    get(T::Link)
}

/// A mark in the accent: a chosen ring, a field focused. `--interactive-04`
pub fn accent_mark() -> Rgba {
    get(T::AccentMark)
}

/// Your own words on the accent's tint. `--interactive-05`
pub fn accent_words() -> Rgba {
    get(T::AccentWords)
}

/// Focus from the keyboard. `--focus-ring`
pub fn focus() -> Rgba {
    get(T::Focus)
}

/// The tint behind selected lines of a diff: a chosen row in the accent. `--tint-accent-16`
pub fn selection() -> Rgba {
    tint(T::Accent, 16)
}

/// A pane splitter under the pointer or being dragged. `--tint-accent-60`
pub fn splitter() -> Rgba {
    tint(T::Accent, 60)
}

/// A scroll bar's thumb. `--overlay-20`
pub fn scrollbar() -> Rgba {
    get(T::O20)
}

// ---- status: only what waits on the person or failed --------------------------------------------

/// Passed, open, merged; a line added. `--success`
pub fn added() -> Rgba {
    get(T::Success)
}

/// Done, as words. `--success-text`
pub fn success_text() -> Rgba {
    get(T::SuccessText)
}

/// The go button (Merge): white on it at 4.5:1. `--success-fill`
pub fn go_fill() -> Rgba {
    get(T::SuccessFill)
}

/// The menu half of a split go button. `--success-fill-dim`
pub fn go_fill_dim() -> Rgba {
    get(T::SuccessFillDim)
}

/// Failed, removed, what destroys. `--danger`
pub fn removed() -> Rgba {
    get(T::Danger)
}

/// Blocked, as words. `--danger-text`
pub fn danger_text() -> Rgba {
    get(T::DangerText)
}

/// A button that destroys: white on it at 4.5:1. `--danger-fill`
pub fn danger_fill() -> Rgba {
    get(T::DangerFill)
}

/// A renamed file: the type's colour. `--code-03`
pub fn renamed() -> Rgba {
    get(T::Code3)
}

/// In progress; a wait. `--attention`
pub fn warning() -> Rgba {
    get(T::Attention)
}

/// A row's time: quiet, a step brighter on the row chosen, whose ground is lighter (Design round 95).
pub fn time_on(chosen: bool) -> Rgba {
    if chosen { muted() } else { faint() }
}

/// A wait, as words. `--attention-text`
pub fn attention_text() -> Rgba {
    get(T::AttentionText)
}

/// Needs the person. `--warning`
pub fn needs_you() -> Rgba {
    get(T::Warning)
}

/// A fact to know: a sync, a link out. `--info`
pub fn info() -> Rgba {
    get(T::Info)
}

/// A search hit. `--tint-area-code-22`
pub fn warning_bg() -> Rgba {
    tint(T::AreaCode, 22)
}

/// The tint behind a "Resolved" chip: a step done. `--tint-success-16`
pub fn added_bg() -> Rgba {
    tint(T::Success, 16)
}

/// The tint behind the new-commits pill. `--tint-info-18`
pub fn info_bg() -> Rgba {
    tint(T::Info, 18)
}

/// The tint behind a removed line's pill or a failed check. `--tint-danger-18`
pub fn danger_bg() -> Rgba {
    tint(T::Danger, 18)
}

// ---- the agent, the areas, the mark ---------------------------------------------------------------

/// The agent's mark and words. `--agent`
pub fn agent() -> Rgba {
    get(T::Agent)
}

/// A button that sends to the agent: white on it at 4.5:1. `--agent-fill`
pub fn agent_fill() -> Rgba {
    get(T::AgentFill)
}

/// The tint behind an agent's chip and its composer. `--tint-agent-10`
pub fn agent_bg() -> Rgba {
    tint(T::Agent, 10)
}

/// Each space's glyph in its colour (round 67): Inbox, Code, Branches, Merge requests. `--area-*`
pub fn area(area: Area) -> Rgba {
    get(match area {
        Area::Inbox => T::AreaInbox,
        Area::Code => T::AreaCode,
        Area::Branches => T::AreaBranches,
        Area::Requests => T::AreaRequests,
    })
}

/// A space with a colour of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Inbox,
    Code,
    Branches,
    Requests,
}

// ---- the diff and code ----------------------------------------------------------------------------

/// `--diff-added-01`
pub fn added_line() -> Rgba {
    get(T::Added1)
}

/// `--diff-removed-01`
pub fn removed_line() -> Rgba {
    get(T::Removed1)
}

/// A changed token inside an added line. `--diff-added-02`
pub fn added_word() -> Rgba {
    get(T::Added2)
}

/// A changed token inside a removed line. `--diff-removed-02`
pub fn removed_word() -> Rgba {
    get(T::Removed2)
}

/// `--diff-added-02`
pub fn added_gutter() -> Rgba {
    get(T::Added2)
}

/// `--diff-removed-02`
pub fn removed_gutter() -> Rgba {
    get(T::Removed2)
}

/// The colour of code drawn in `role` (`crate::highlight::Span::color`): the highlighter's code token 1–8 as the
/// theme's (`themes::syntax_token`), 0 the code's text; a parse tree's role (`highlight::role::BASE` + n) in the
/// code theme's own colour for it (`code.parameter` …, X45), else in the code token it falls back to.
pub fn code(role: u32) -> Hsla {
    use crate::highlight::role as r;
    let token = |n: u32| match themes::syntax_token(n) {
        Some(t) => get(t).into(),
        None if n == r::MUTED => muted().into(),
        None => code_text().into(),
    };
    if role < r::BASE {
        return token(role);
    }
    let ix = (role - r::BASE) as usize;
    match ROLE_COLORS
        .read()
        .ok()
        .and_then(|c| c.get(ix).copied().flatten())
    {
        Some(c) => rgba(c).into(),
        None => token(r::ROLES.get(ix).map_or(0, |l| l.token)),
    }
}

/// The code theme's own colours for the parse tree's roles.
static ROLE_COLORS: RwLock<[Option<u32>; crate::highlight::role::ROLES.len()]> =
    RwLock::new([None; crate::highlight::role::ROLES.len()]);

/// The terminal's colour `n` (0–15: black, red, green, yellow, blue, magenta, cyan, white, then the bright ones), the
/// code theme's as the syntax is. `--ansi-<n>`
pub fn ansi(n: usize) -> Rgba {
    rgba(raw(T::Ansi0 as usize + n.min(15)))
}

// ---- depth and identities ---------------------------------------------------------------------------

/// The shadow under what is raised, from the lowest (1–7): an outlined control, the page on the ground, a small
/// popover, a tooltip, a menu, a dialog, a dialog over the whole window. `--elevation-0N`
pub fn shadow(level: usize) -> Vec<gpui::BoxShadow> {
    let i = level.clamp(1, 7) - 1;
    let list = CURRENT
        .read()
        .ok()
        .and_then(|c| c.as_ref().map(|d| d.shadows[i].clone()))
        .unwrap_or_else(|| base_theme().shadows[i].clone());
    list.into_iter()
        .map(|s| gpui::BoxShadow {
            color: rgba(s.color).into(),
            offset: gpui::point(crate::px(s.x), crate::px(s.y)),
            blur_radius: crate::px(s.blur),
            spread_radius: crate::px(s.spread),
            inset: false,
        })
        .collect()
}

fn identity_look() -> themes::Identity {
    CURRENT
        .read()
        .ok()
        .and_then(|c| c.as_ref().map(|d| d.identity))
        .unwrap_or(base_theme().identity)
}

/// The hue of a name (0–360): FNV-1a of the name trimmed and lower-cased, mod 360 — Design's `LIN.h.hue`, so a name keeps its
/// colour everywhere and always.
pub fn hue_of(name: &str) -> f32 {
    let mut h: u32 = 0x811c9dc5;
    for unit in name.trim().to_lowercase().encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    (h % 360) as f32
}

/// What a person brings in (a person, a project, a label, an agent, a plugin), told apart by one hue from its name:
/// (its colour, its ground — the hue at the identity's tint). Every hue at the theme's one lightness and chroma, in
/// oklch, so no hue is louder than another.
pub fn identity(name: &str) -> (Rgba, Rgba) {
    let look = identity_look();
    let c = oklch(look.lightness, look.chroma, hue_of(name));
    (
        rgba(c | 0xff),
        rgba(c | (look.tint.clamp(0., 1.) * 255.).round() as u32),
    )
}

/// A colour at `degrees` on the wheel, at the identity's lightness and chroma.
pub fn identity_at(degrees: f32) -> Rgba {
    let look = identity_look();
    rgba(oklch(look.lightness, look.chroma, degrees.rem_euclid(360.)) | 0xff)
}

/// How faint a mark's ground is: the theme's identity tint (0–1).
pub fn identity_tint() -> f32 {
    identity_look().tint
}

/// oklch as 0xRRGGBB00 (sRGB, clipped).
fn oklch(l: f32, c: f32, h: f32) -> u32 {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let bl = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    let gamma = |v: f32| {
        let v = v.clamp(0., 1.);
        let v = if v <= 0.003_130_8 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        };
        (v * 255.).round() as u32
    };
    gamma(r) << 24 | gamma(g) << 16 | gamma(bl) << 8
}

// ---- the themes found and the ones chosen ---------------------------------------------------

/// The window's choice that follows the system: Linear Light while macOS is light, Linear Dark otherwise.
pub const SYSTEM: &str = "system";

/// Which themes are in use (`theme.txt`: the window's id or `system`, then the code's or nothing — the code
/// follows the window). A theme no longer there (One Dark and the others left the app, #275) is the system's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub window: String,
    pub code: Option<String>,
}

impl Choice {
    fn read() -> Self {
        let text = crate::storage::read("theme.txt");
        let mut lines = text.lines().map(str::trim);
        let window = lines
            .next()
            .filter(|l| !l.is_empty())
            .unwrap_or(SYSTEM)
            .to_owned();
        let code = lines.next().filter(|l| !l.is_empty()).map(str::to_owned);
        Self { window, code }
    }

    fn save(&self) {
        crate::storage::save(
            "theme.txt",
            format!("{}\n{}\n", self.window, self.code.as_deref().unwrap_or("")),
        );
    }
}

struct Registry {
    themes: Vec<Theme>,
    choice: Choice,
    /// The themes folder as last read.
    stamp: u128,
}

static REGISTRY: RwLock<Option<Registry>> = RwLock::new(None);

/// The plugins' themes (#204): (the plugin's name, a theme file's text), as they added them.
static PLUGIN_THEMES: RwLock<Vec<(String, String)>> = RwLock::new(Vec::new());

/// Themes a plugin brings (#204): each a theme file's JSON, as the themes folder's (`docs/specs/themes.md`), listed
/// under From plugins between the built-in ones and yours. A plugin calls it from its install; one taking a name
/// already taken is left out.
pub fn add_plugin_themes(plugin: &str, files: &[&str]) {
    if let Ok(mut themes) = PLUGIN_THEMES.write() {
        themes.extend(files.iter().map(|f| (plugin.to_owned(), (*f).to_owned())));
    }
    // Before the themes are read, reading them takes these too.
    if with(|_| ()).is_some() {
        reload();
    }
}

/// Every theme to draw with: the built-in ones, the plugins', the themes folder's.
fn resolve_all() -> Vec<Theme> {
    let plugins = PLUGIN_THEMES.read().map(|p| p.clone()).unwrap_or_default();
    themes::resolve_with(&plugins, &themes::read_folder())
}

/// Reads the themes (built in and the folder's) and the choice, and draws with it.
pub fn load() {
    draw_faces(&Faces::parse(&crate::storage::read("fonts.txt")));
    let registry = Registry {
        themes: resolve_all(),
        choice: Choice::read(),
        stamp: themes::folder_stamp(),
    };
    apply(&registry, &registry.choice);
    if let Ok(mut r) = REGISTRY.write() {
        *r = Some(registry);
    }
}

fn with<R>(f: impl FnOnce(&Registry) -> R) -> Option<R> {
    REGISTRY.read().ok()?.as_ref().map(f)
}

/// Every theme: the built-in ones, the plugins', then the user's.
pub fn all() -> Vec<Theme> {
    with(|r| r.themes.clone()).unwrap_or_else(|| themes::resolve(&[]))
}

/// Theme `id`, if there is one.
pub fn find(id: &str) -> Option<Theme> {
    all().into_iter().find(|t| t.id == id)
}

/// The themes chosen (not one being tried).
pub fn choice() -> Choice {
    with(|r| r.choice.clone()).unwrap_or_else(|| Choice {
        window: SYSTEM.into(),
        code: None,
    })
}

/// Whether the system's appearance is light, as the window last said (`set_system_light`).
static SYSTEM_LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The system's appearance changed (or is first read): a window following it is drawn again in Linear's light or
/// dark. True when the colours changed.
pub fn set_system_light(light: bool) -> bool {
    use std::sync::atomic::Ordering;
    if SYSTEM_LIGHT.swap(light, Ordering::Relaxed) == light {
        return false;
    }
    with(|r| {
        let follows = r.themes.iter().all(|t| t.id != r.choice.window);
        if follows {
            apply(r, &r.choice);
        }
        follows
    })
    .unwrap_or(false)
}

/// The window theme `choice` draws: the one named, else Linear's light or dark by the system.
fn window_of<'a>(themes: &'a [Theme], choice: &Choice) -> &'a Theme {
    let find = |id: &str| themes.iter().find(|t| t.id == id);
    find(&choice.window).unwrap_or_else(|| {
        let light = SYSTEM_LIGHT.load(std::sync::atomic::Ordering::Relaxed);
        (light.then(|| find(themes::LIGHT)).flatten()).unwrap_or(&themes[0])
    })
}

/// The window theme in force: the one chosen, or Linear's light or dark by the system.
pub fn in_force() -> Theme {
    with(|r| window_of(&r.themes, &r.choice).clone()).unwrap_or_else(|| base_theme().clone())
}

/// The theme the system's appearance draws: Linear Light or Dark.
pub fn system_theme() -> Option<Theme> {
    with(|r| {
        let none = Choice {
            window: SYSTEM.into(),
            code: None,
        };
        window_of(&r.themes, &none).clone()
    })
}

fn apply(registry: &Registry, choice: &Choice) {
    let window = window_of(&registry.themes, choice);
    let code = (choice.code.as_deref()).and_then(|id| registry.themes.iter().find(|t| t.id == id));
    set(window, code);
}

/// Draws with `choice` and keeps it.
pub fn choose(choice: Choice) {
    choice.save();
    if let Ok(mut r) = REGISTRY.write()
        && let Some(r) = r.as_mut()
    {
        r.choice = choice;
        apply(r, &r.choice);
    }
}

/// Draws with `choice` for now (⌘K → Theme), without keeping it.
pub fn preview(choice: &Choice) {
    with(|r| apply(r, choice));
}

/// Draws with the chosen themes again, after a preview.
pub fn restore() {
    with(|r| apply(r, &r.choice));
}

/// Reads the themes folder again when it changed; true when it did.
pub fn reload_if_changed() -> bool {
    let stamp = themes::folder_stamp();
    if with(|r| r.stamp == stamp).unwrap_or(true) {
        return false;
    }
    reload();
    true
}

/// Reads the themes folder again (after the editor saved a theme).
pub fn reload() {
    let choice = choice();
    let registry = Registry {
        themes: resolve_all(),
        choice,
        stamp: themes::folder_stamp(),
    };
    apply(&registry, &registry.choice);
    if let Ok(mut r) = REGISTRY.write() {
        *r = Some(registry);
    }
}

#[cfg(test)]
mod tests {
    use super::{Faces, hue_of, oklch};

    #[test]
    fn a_names_hue_is_designs_and_every_hue_is_in_srgb() {
        // As Design's `LIN.h.hue` computes them.
        assert_eq!(hue_of("Eternal"), 186.);
        assert_eq!(hue_of(" eternal "), 186.);
        assert_eq!(hue_of("payments-service"), 72.);
        assert_eq!(hue_of("Juniper Hale"), 240.);
        // tokens.css: at lightness 0.75 and chroma 0.125, every hue is inside sRGB (none clipped to a channel's end).
        for h in 0..360 {
            let c = oklch(0.75, 0.125, h as f32);
            let channels = [c >> 24, (c >> 16) & 0xff, (c >> 8) & 0xff];
            assert!(channels.iter().all(|&v| v > 0 && v < 255), "{h}: {c:08x}");
        }
        // A known point: oklch(0.75 0.125 186) is a teal.
        let teal = oklch(0.75, 0.125, 186.);
        assert!((teal >> 24) < ((teal >> 16) & 0xff), "{teal:08x}");
    }

    #[test]
    fn the_faces_chosen_read_back_as_they_were_kept() {
        let faces = Faces {
            ui: Some("Avenir Next".into()),
            code: None,
        };
        assert_eq!(faces.text(), "ui=Avenir Next\ncode=\n");
        assert_eq!(Faces::parse(&faces.text()), faces);
        assert_eq!(Faces::parse(""), Faces::default());
        assert_eq!(
            Faces::parse("code= JetBrains Mono \nwhat=else"),
            Faces {
                ui: None,
                code: Some("JetBrains Mono".into())
            }
        );
    }
}
