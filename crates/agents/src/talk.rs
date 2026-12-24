//! The agent's words and its plans as a session's discussions draw them (`crate::threads`): each `path:line` in its
//! words drawn in its sentence (hovered, the lines around; a click opens it in Code), a plan's steps with Approve.

use crate::review::Comment;
use artoo_agents_api::view::{Act, AgentsHost};
use artoo_ui_kit::{format, hover, icons, markdown, px, theme};
use gpui::{AnyElement, App, SharedString, div, prelude::*};
use std::rc::Rc;

/// The open request a comment was written on: the one its branch is the source of. A plugin's place names none.
pub(crate) fn request_of(c: &Comment, host: Option<&Rc<dyn AgentsHost>>, cx: &App) -> Option<u64> {
    let branch = c.branch.as_deref().filter(|_| c.on.is_none())?;
    host?.request(branch, cx)
}

/// A comment's place, short: `LoginViewModel.kt:51`, on a request `!398 · LoginViewModel.kt:51`.
pub(crate) fn place(c: &Comment, request: Option<u64>) -> String {
    match request {
        Some(n) => format!("{} · {}", artoo_ui_kit::words::number(n), c.reads()),
        None => c.reads(),
    }
}

/// The agent's words, each `path:line` of the folder they name drawn in its sentence: hovered, the lines around;
/// a click opens it in Code.
pub(crate) fn words(
    text: &str,
    key: String,
    rich: bool,
    folder: &std::path::Path,
    host: Option<Rc<dyn AgentsHost>>,
    sel: Option<markdown::Selecting>,
    cx: &App,
) -> AnyElement {
    let text = crate::cites::inline(text, folder);
    let (open, card) = (host.clone(), host);
    let folder = folder.to_path_buf();
    let cites = markdown::Cites {
        open: Rc::new(move |address, cx| {
            if let (Some(host), Some(cite)) = (&open, crate::cites::of_address(address)) {
                host.act(
                    Act::OpenCode {
                        path: cite.path,
                        line: cite.line,
                    },
                    cx,
                );
            }
        }),
        card: Rc::new(move |address, cx| {
            let cite = crate::cites::of_address(address).unwrap_or(crate::cites::Cite {
                path: String::new(),
                line: 0,
            });
            let changed = card
                .as_ref()
                .and_then(|h| h.commented(&cite.path, cite.line, cx));
            let lines = crate::cites::around(&folder, &cite);
            cx.new(|_| CiteCard {
                foot: foot(cite.line, changed),
                path: cite.path,
                lines,
            })
            .into()
        }),
    };
    markdown::body_citing(&text, rich, key, sel, cites, cx)
}

/// The card's last line: when the agent's own comment on its changes is on the line, that; always what a click does.
fn foot(line: u32, changed: Option<i64>) -> String {
    match changed {
        Some(at) => format!(
            "Claude changed line {line} at {} · a click opens it in Code",
            format::clock(at)
        ),
        None => "A click opens it in Code".to_owned(),
    }
}

/// The hover card of a `path:line`: the path, the lines around it with the named one marked.
struct CiteCard {
    path: String,
    lines: Vec<(u32, String, bool)>,
    foot: String,
}

impl Render for CiteCard {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        hover::card_frame()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(theme::muted())
                    .child(icons::icon("file").size(px(13.)).text_color(theme::faint()))
                    .child(SharedString::from(self.path.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(self.lines.iter().map(|(n, text, own)| {
                        div()
                            .flex()
                            .gap(px(8.))
                            .font_family(theme::code_font())
                            .text_size(px(11.))
                            .when(*own, |d| d.bg(theme::agent_bg()))
                            .child(
                                div()
                                    .w(px(28.))
                                    .flex_none()
                                    .text_color(theme::faint())
                                    .child(SharedString::from(n.to_string())),
                            )
                            .child(SharedString::from(text.clone()))
                    })),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::faint())
                    .child(SharedString::from(self.foot.clone())),
            )
    }
}
