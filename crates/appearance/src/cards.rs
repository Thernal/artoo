//! A theme drawn small (Design #12 C, `docs/specs/themes.md`): Appearance's own, so it goes where its page goes — the
//! sample diff under the Theme rows, the editor's preview of a request's header, a piece of diff and a discussion, and
//! the editor's rows of tokens. The screen keeps the theme being edited and what a click does.

use artoo_core::themes::{self, T, TOKENS, Theme};
use artoo_ui_kit::format::plural;
use artoo_ui_kit::hover::Hover as _;
use artoo_ui_kit::{ROW_RADIUS, hover, icons, px, theme};
use gpui::{Div, FontWeight, HighlightStyle, Rgba, StyledText, div, prelude::*, rgba};

pub fn c(t: &Theme, tok: T) -> Rgba {
    rgba(t.get(tok))
}

/// Hue `tok` of `t` at `percent`: tokens.css's `--tint-<hue>-NN`.
pub fn tinted(t: &Theme, tok: T, percent: u32) -> Rgba {
    let v = t.get(tok);
    rgba((v & 0xffffff00) | (((v & 0xff) * percent + 50) / 100))
}

/// The editor's rows: the tokens, then the parse tree's roles (`TOKENS.len()` + n, #13).
pub const ROWS: usize = TOKENS.len() + themes::ROLES;

/// Row `i`'s colour in `t`: a token's, or a role's — the token it falls back to when `t` gives it
/// none.
pub fn value(t: &Theme, i: usize) -> u32 {
    use artoo_core::highlight::role;
    let Some(r) = i.checked_sub(TOKENS.len()) else {
        return t.colors[i];
    };
    t.roles[r].unwrap_or(match role::ROLES[r].token {
        n @ 1..=8 => themes::syntax_token(n).map_or(t.get(T::CodeText), |s| t.get(s)),
        role::MUTED => t.get(T::Text5),
        _ => t.get(T::CodeText),
    })
}

/// Whether `t` sets row `i` itself.
pub fn own(t: &Theme, i: usize) -> bool {
    match i.checked_sub(TOKENS.len()) {
        None => t.own.contains(&i),
        Some(r) => t.own_roles.contains(&r),
    }
}

/// Whether row `i` is text, read on every surface: the text tokens and every role.
pub fn is_text(i: usize) -> bool {
    i >= TOKENS.len() || themes::TEXT.iter().any(|&x| x as usize == i)
}

/// Row `i`'s name and what it is for.
pub fn row_name(i: usize) -> (String, String) {
    use artoo_core::highlight::role;
    match i.checked_sub(TOKENS.len()) {
        None => (TOKENS[i].0.to_owned(), TOKENS[i].2.to_owned()),
        Some(r) => {
            let look = &role::ROLES[r];
            let falls = match look.token {
                n @ 1..=8 => themes::syntax_token(n)
                    .map_or("code-07", |s| TOKENS[s as usize].0)
                    .to_owned(),
                role::MUTED => "content-05".to_owned(),
                _ => "code-07".to_owned(),
            };
            let style = match (look.bold, look.italic) {
                (true, _) => " · semibold",
                (_, true) => " · italic",
                _ => "",
            };
            (
                format!("code.{}", look.name),
                format!("role · falls back to {falls}{style}"),
            )
        }
    }
}

/// Pieces of a sample line and the code token each is drawn in.
pub type Runs = Vec<(std::ops::Range<usize>, T)>;

/// Sample Kotlin coloured as the highlighter would: keywords, types (a capital), calls, members,
/// numbers, strings, comments and operators.
pub fn kotlin_runs(line: &str) -> Runs {
    const KEYWORDS: [&str; 7] = ["class", "private", "val", "var", "fun", "by", "return"];
    let b = line.as_bytes();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        if line[i..].starts_with("//") {
            runs.push((i..b.len(), T::Code6));
            break;
        }
        if b[i] == b'"' {
            i = line[i + 1..].find('"').map_or(b.len(), |e| i + e + 2);
            runs.push((start..i, T::Code2));
        } else if b[i].is_ascii_digit() {
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            runs.push((start..i, T::Code5));
        } else if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            let token = if KEYWORDS.contains(&word) {
                Some(T::Code1)
            } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                Some(T::Code3)
            } else if b.get(i) == Some(&b'(') {
                Some(T::Code4)
            } else if start > 0 && b[start - 1] == b'.' {
                Some(T::Code9)
            } else {
                None
            };
            runs.extend(token.map(|t| (start..i, t)));
        } else {
            if matches!(b[i], b'=' | b'<' | b'>') {
                runs.push((i..i + 1, T::Code8));
            }
            i += 1;
        }
    }
    runs
}

/// The preview's piece of diff (Design #12 C and D's sample): (kind -1 / 0 / 1, old and new
/// numbers, the line, the word marked as changed).
pub const SAMPLE: [(i8, u32, u32, &str, &str); 9] = [
    (0, 12, 12, "class LoginViewModel(", ""),
    (0, 13, 13, "    private val auth: AuthRepository,", ""),
    (0, 14, 14, ") : ViewModel() {", ""),
    (
        -1,
        15,
        0,
        "    var state by mutableStateOf(LoginState())",
        "mutableStateOf",
    ),
    (
        1,
        0,
        15,
        "    private val _state = MutableStateFlow(LoginState())",
        "MutableStateFlow",
    ),
    (
        1,
        0,
        16,
        "    val state: StateFlow<LoginState> = _state",
        "",
    ),
    (0, 16, 17, "    // One source of truth for the screen", ""),
    (0, 17, 18, "    fun submit(email: String) {", ""),
    (
        0,
        18,
        19,
        "        if (email.isBlank()) return show(\"Email is empty\", 3)",
        "",
    ),
];

/// The sample drawn as the diff draws it: the surface and the plain text the window's, the tints
/// and the syntax colours the code theme's (D16).
pub fn sample_diff(window: &Theme, code: &Theme) -> Div {
    let number = |n: u32, tint: Option<Rgba>| {
        div()
            .w(px(34.))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .pr(px(8.))
            .text_color(c(window, T::Text5))
            .when_some(tint, |s, t| s.bg(t))
            .child(if n == 0 { String::new() } else { n.to_string() })
    };
    div()
        .py(px(4.))
        .bg(c(window, T::Bg2))
        .font_family(theme::code_font())
        .text_size(px(12.))
        .text_color(c(window, T::CodeText))
        .children(SAMPLE.iter().map(|&(kind, old, new, text, word)| {
            let (line, gutter, mark) = match kind {
                -1 => (Some(T::Removed1), Some(T::Removed2), T::Removed2),
                1 => (Some(T::Added1), Some(T::Added2), T::Added2),
                _ => (None, None, T::Added2),
            };
            let gutter = gutter.map(|g| c(code, g));
            let runs = sample_runs(text, word, mark, code);
            div()
                .h(px(19.))
                .flex()
                .items_center()
                .when_some(line, |s, l| s.bg(c(code, l)))
                .child(number(old, gutter))
                .child(number(new, gutter))
                .child(
                    div()
                        .pl(px(10.))
                        .whitespace_nowrap()
                        .child(StyledText::new(text).with_highlights(runs)),
                )
        }))
}

/// A sample line's colours: the code theme's syntax, the changed word marked in `mark`.
fn sample_runs(
    text: &str,
    word: &str,
    mark: T,
    code: &Theme,
) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    // Each byte's colour and whether it is the changed word, run together.
    let mut look: Vec<(Option<T>, bool)> = vec![(None, false); text.len()];
    for (r, t) in kotlin_runs(text) {
        for l in &mut look[r] {
            l.0 = Some(t);
        }
    }
    if let Some(at) = (!word.is_empty()).then(|| text.find(word)).flatten() {
        for l in &mut look[at..at + word.len()] {
            l.1 = true;
        }
    }
    let mut runs = Vec::new();
    let mut from = 0;
    for i in 1..=look.len() {
        if i == look.len() || look[i] != look[from] {
            let (color, marked) = look[from];
            if color.is_some() || marked {
                runs.push((
                    from..i,
                    HighlightStyle {
                        color: color.map(|t| c(code, t).into()),
                        background_color: marked.then(|| c(code, mark).into()),
                        ..Default::default()
                    },
                ));
            }
            from = i;
        }
    }
    runs
}

/// The rows of the side-by-side sample (Design's Code theme preview, round 92): `SAMPLE`'s lines by index, the old
/// side's then the new side's; the changed pair in the middle.
const SPLIT: [(usize, usize); 5] = [(0, 0), (1, 1), (3, 4), (6, 6), (7, 7)];

/// The sample side by side, as Design's Code theme row draws it: the old lines at the left, the new at the right, a
/// rule between; the surface and the plain text the window's, the tints and the syntax colours the code theme's.
pub fn sample_split(window: &Theme, code: &Theme) -> Div {
    let half =
        |ix: usize, old: bool| {
            let (kind, from, to, text, word) = SAMPLE[ix];
            let (line, gutter, mark) = match kind {
                -1 => (Some(T::Removed1), Some(T::Removed2), T::Removed2),
                1 => (Some(T::Added1), Some(T::Added2), T::Added2),
                _ => (None, None, T::Added2),
            };
            let n = if old { from } else { to };
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_hidden()
                .when(!old, |s| s.border_l_1().border_color(c(window, T::Border1)))
                .when_some(line, |s, l| s.bg(c(code, l)))
                .child(
                    div()
                        .w(px(44.))
                        .h_full()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_end()
                        .pr(px(12.))
                        .text_color(c(window, T::Text5))
                        .when_some(gutter, |s, g| s.bg(c(code, g)))
                        .child(n.to_string()),
                )
                .child(div().pl(px(8.)).whitespace_nowrap().child(
                    StyledText::new(text).with_highlights(sample_runs(text, word, mark, code)),
                ))
        };
    div()
        .py(px(4.))
        .bg(c(window, T::Bg2))
        .font_family(theme::code_font())
        .text_size(px(12.))
        .text_color(c(window, T::CodeText))
        .children(SPLIT.iter().map(|&(old, new)| {
            div()
                .h(px(20.))
                .flex()
                .child(half(old, true))
                .child(half(new, false))
        }))
}

/// The preview of the editor (Design #12 C): the app in theme `t` — a request's header, the
/// sample diff and a selected discussion.
pub fn theme_preview(t: &Theme) -> Div {
    let header = div()
        .px(px(10.))
        .h(px(40.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(13.))
        .text_color(c(t, T::Text2))
        .child(
            icons::icon("pull-request")
                .size(px(16.))
                .text_color(c(t, T::Text2)),
        )
        .child("!398")
        .child(
            hover::cut("sample-title", "Refactor the login screen state")
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(t, T::Text1)),
        )
        .child(
            div()
                .px(px(10.))
                .h(px(24.))
                .flex()
                .items_center()
                .rounded(px(ROW_RADIUS))
                .bg(c(t, T::Accent))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(t, T::OnAccent))
                .child("Approve"),
        );
    let discussion = div()
        .m(px(10.))
        .p(px(10.))
        .rounded(px(8.))
        .border_2()
        .border_color(c(t, T::AccentMark))
        .bg(c(t, T::Bg3))
        .flex()
        .flex_col()
        .gap(px(8.))
        .text_size(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .size(px(22.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(c(t, T::Code3))
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t, T::Bg1))
                        .child("EL"),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t, T::Text1))
                        .child("Ember Lind"),
                )
                .child(div().text_color(c(t, T::Text5)).child("2 h ago"))
                .child(div().flex_1())
                .child(
                    div()
                        .px(px(6.))
                        .rounded(px(4.))
                        .bg(tinted(t, T::Attention, 12))
                        .text_size(px(11.))
                        .text_color(c(t, T::Attention))
                        .child("open"),
                ),
        )
        .child(
            div()
                .text_color(c(t, T::Text1))
                .child("Does the old state survive a rotation? StateFlow keeps it, but the screen reads it once."),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .rounded(px(ROW_RADIUS))
                        .border_1()
                        .border_color(c(t, T::Border2))
                        .bg(c(t, T::O02))
                        .text_color(c(t, T::Text5))
                        .child("Reply…"),
                )
                .child(
                    div()
                        .px(px(10.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .rounded(px(ROW_RADIUS))
                        .border_1()
                        .border_color(c(t, T::Border2))
                        .bg(c(t, T::O03))
                        .text_color(c(t, T::Text2))
                        .child("Resolve"),
                ),
        );
    div()
        .rounded(px(10.))
        .overflow_hidden()
        .border_1()
        .border_color(c(t, T::Border1))
        .bg(c(t, T::Bg1))
        .child(header)
        .child(
            div()
                .mx(px(8.))
                .rounded(px(6.))
                .overflow_hidden()
                .child(sample_diff(t, t)),
        )
        .child(discussion)
}

pub fn small_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> gpui::Stateful<Div> {
    use artoo_ui_kit::components::{self, Kind, Size};
    components::button(id, Kind::Outlined, Size::Row).child(label.into())
}

/// A theme as Set up's Look offers it: the window in small — its tabs down the left, the first picked, and a few
/// lines of a diff as bars in its code colours and tints —, its name under it, a sun on a light one, a ring on the
/// one in force.
pub fn window_card(ix: usize, t: &Theme, chosen: bool) -> gpui::Stateful<Div> {
    let bar = |tok: T, wide: f32, mark: Option<T>| {
        let bar = div().h(px(5.)).w_full().rounded(px(2.)).bg(c(t, tok));
        div()
            .w(gpui::relative(wide / 100.))
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(3.))
            .when_some(mark, |d, m| d.py(px(2.)).bg(c(t, m)).px(px(2.)))
            .child(bar)
    };
    // (the line's tint and gutter, indented, its bars)
    type Bar = (T, f32, Option<T>);
    let line = |tint: Option<(T, T)>, indented: bool, bars: &[Bar]| {
        div()
            .h(px(13.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .when_some(tint, |d, (back, _)| d.bg(c(t, back)))
            .child(
                div()
                    .flex_none()
                    .w(px(18.))
                    .h_full()
                    .when_some(tint, |d, (_, gutter)| d.bg(c(t, gutter))),
            )
            .children(indented.then(|| div().flex_none().w(px(10.))))
            .children(bars.iter().map(|&(tok, wide, mark)| bar(tok, wide, mark)))
    };
    let removed = Some((T::Removed1, T::Removed2));
    let added = Some((T::Added1, T::Added2));
    let tab = |on: bool| {
        div()
            .h(px(18.))
            .rounded(px(4.))
            .overflow_hidden()
            .bg(c(t, if on { T::O07 } else { T::O03 }))
            .when(on, |d| {
                d.child(div().w(px(2.)).h_full().bg(c(t, T::Accent)))
            })
    };
    let face = div()
        .h(px(132.))
        .flex()
        .rounded(px(ROW_RADIUS))
        .overflow_hidden()
        .border_1()
        .border_color(c(t, T::Border1))
        .bg(c(t, T::Bg1))
        .child(
            div()
                .flex_none()
                .w(px(54.))
                .px(px(5.))
                .py(px(6.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .bg(c(t, T::Bg2))
                .child(tab(true))
                .children((0..3).map(|_| tab(false))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .py(px(6.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .overflow_hidden()
                .bg(c(t, T::Bg2))
                .child(line(
                    None,
                    false,
                    &[
                        (T::Code1, 12., None),
                        (T::Code4, 20., None),
                        (T::CodeText, 10., None),
                    ],
                ))
                .child(line(
                    None,
                    true,
                    &[
                        (T::Code1, 9., None),
                        (T::CodeText, 14., None),
                        (T::Code3, 22., None),
                    ],
                ))
                .child(line(
                    removed,
                    true,
                    &[(T::CodeText, 14., None), (T::Code3, 18., Some(T::Removed2))],
                ))
                .child(line(
                    added,
                    true,
                    &[
                        (T::CodeText, 14., None),
                        (T::Code4, 16., Some(T::Added2)),
                        (T::CodeText, 8., None),
                    ],
                ))
                .child(line(
                    added,
                    true,
                    &[(T::Code5, 10., None), (T::Code2, 26., None)],
                ))
                .child(line(None, true, &[(T::Code6, 40., None)])),
        );
    let default = t.id == themes::BASE;
    let label = t.label.clone();
    div()
        .id(("setup-theme", ix))
        .flex_1()
        .min_w_0()
        .p(px(6.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(10.))
        .border_2()
        .border_color(if chosen {
            theme::accent()
        } else {
            gpui::transparent_black().into()
        })
        .cursor_pointer()
        .when(!chosen, |d| d.hover(|s| s.bg(theme::hover())))
        .child(face)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(hover::cut(("setup-theme-name", ix), label.clone())),
                )
                .children(t.light().then(|| {
                    icons::icon("sun")
                        .flex_none()
                        .size(px(13.))
                        .text_color(theme::muted())
                })),
        )
        .when(default, |d| d.tip(format!("{label}: Artoo’s default")))
}

/// A tag for a theme: default, light, yours, its problems (true: drawn as one).
pub fn tag_of(t: &Theme) -> Option<(String, bool)> {
    if !t.problems.is_empty() {
        return Some((plural(t.problems.len(), "problem"), true));
    }
    let word = if t.id == themes::BASE {
        "default"
    } else if !t.built_in && t.plugin.is_none() {
        "JSON"
    } else if t.light() {
        "light"
    } else {
        return None;
    };
    Some((word.into(), false))
}
