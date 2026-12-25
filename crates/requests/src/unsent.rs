//! Comments the host did not take (Design round 96, R1): each stays where it was written, says that it was not sent
//! and why, and is sent again, written again or thrown away there. They are kept on disk for the project, so a restart
//! loses none.

use crate::requests::Requests;
use artoo_core::git::{DiffLine, LineKind};
use artoo_requests_api::Change;
use artoo_ui_kit::components::{Kind, Size, bin_button, button_with, icon_button};
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{icons, px, theme, tokens};
use gpui::{App, ClickEvent, Div, ElementId, div, prelude::*};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// The file they are kept in, every project's.
const FILE: &str = "unsent-comments.json";

/// A comment's words and its place, as they are sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Words {
    Reply {
        thread: String,
        body: String,
        pending: bool,
    },
    Comment {
        body: String,
        pending: bool,
    },
    Line {
        head: String,
        path: String,
        old_path: String,
        new_line: Option<u32>,
        old_line: Option<u32>,
        range: Option<(Point, Point)>,
        body: String,
        pending: bool,
    },
}

/// An end of the lines a comment is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    old: Option<u32>,
    new: Option<u32>,
    kind: Side,
}

/// What the line is in the diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Side {
    Context,
    Added,
    Removed,
}

impl Words {
    /// The words `change` sends; `None` for a change that writes nothing new.
    pub fn of(change: &Change) -> Option<Self> {
        let point = |l: &DiffLine| Point {
            old: l.old_line,
            new: l.new_line,
            kind: match l.kind {
                LineKind::Context => Side::Context,
                LineKind::Added => Side::Added,
                LineKind::Removed => Side::Removed,
            },
        };
        Some(match change {
            Change::Reply { thread, body } => Self::Reply {
                thread: thread.clone(),
                body: body.clone(),
                pending: false,
            },
            Change::ReplyDraft { thread, body } => Self::Reply {
                thread: thread.clone(),
                body: body.clone(),
                pending: true,
            },
            Change::Comment { body } => Self::Comment {
                body: body.clone(),
                pending: false,
            },
            Change::CommentDraft { body } => Self::Comment {
                body: body.clone(),
                pending: true,
            },
            Change::OnLine {
                head,
                path,
                old_path,
                new_line,
                old_line,
                range,
                body,
                draft,
            } => Self::Line {
                head: head.clone(),
                path: path.clone(),
                old_path: old_path.clone(),
                new_line: *new_line,
                old_line: *old_line,
                range: range.as_ref().map(|(a, b)| (point(a), point(b))),
                body: body.clone(),
                pending: *draft,
            },
            _ => return None,
        })
    }

    /// The change that sends them.
    pub fn change(self) -> Change {
        let line = |p: Point| DiffLine {
            kind: match p.kind {
                Side::Context => LineKind::Context,
                Side::Added => LineKind::Added,
                Side::Removed => LineKind::Removed,
            },
            old_line: p.old,
            new_line: p.new,
        };
        match self {
            Self::Reply {
                thread,
                body,
                pending: false,
            } => Change::Reply { thread, body },
            Self::Reply { thread, body, .. } => Change::ReplyDraft { thread, body },
            Self::Comment {
                body,
                pending: false,
            } => Change::Comment { body },
            Self::Comment { body, .. } => Change::CommentDraft { body },
            Self::Line {
                head,
                path,
                old_path,
                new_line,
                old_line,
                range,
                body,
                pending,
            } => Change::OnLine {
                head,
                path,
                old_path,
                new_line,
                old_line,
                range: range.map(|(a, b)| (line(a), line(b))),
                body,
                draft: pending,
            },
        }
    }

    /// The same comment in other words.
    pub fn saying(mut self, said: String) -> Self {
        match &mut self {
            Self::Reply { body, .. } | Self::Comment { body, .. } | Self::Line { body, .. } => {
                *body = said
            }
        }
        self
    }
}

/// One of them on disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The project's address on its host, and the request.
    pub project: String,
    pub number: u64,
    pub at: i64,
    pub why: String,
    pub words: Words,
}

fn kept() -> Vec<Kept> {
    serde_json::from_str(&artoo_core::storage::read(FILE)).unwrap_or_default()
}

fn keep(all: &[Kept]) {
    if let Ok(body) = serde_json::to_string(all) {
        artoo_core::storage::save_private(FILE, body);
    }
}

/// Why it was not sent, short enough for its band: a host that does not answer is no connection.
fn reason(error: &str) -> String {
    match error.starts_with("Can't reach ") {
        true => "no connection".to_owned(),
        false => error.trim_end_matches('.').replace(" — ", ", "),
    }
}

impl Requests {
    /// The project's comments that did not go, read from disk once for each project opened.
    pub(crate) fn read_unsent(&mut self) {
        let Some(project) = self.web.as_ref().map(|w| w.base.clone()) else {
            return;
        };
        if self.unsent_of.as_ref() == Some(&project) {
            return;
        }
        self.unsent_of = Some(project.clone());
        for k in kept().into_iter().filter(|k| k.project == project) {
            let (ops, _) = self.ops_of(k.number, k.words.clone().change());
            self.waiting.hold(k, ops);
        }
    }

    /// Change `key` was refused: a comment stays, marked, on disk too (`true`); anything else is taken back.
    pub(crate) fn not_sent(&mut self, key: u64, error: &str) -> bool {
        let project = self.web.as_ref().map(|w| w.base.clone());
        let Some(k) = self
            .waiting
            .not_sent(key, project.unwrap_or_default(), reason(error))
        else {
            self.waiting.refused(key);
            return false;
        };
        let mut all = kept();
        all.push(k);
        keep(&all);
        true
    }

    /// What `change` is once the comments that did not go are looked at: one sent again or written again is the
    /// comment itself; one deleted is let go here (`None`), the host never had it.
    pub(crate) fn over_unsent(&mut self, change: Change) -> Option<Change> {
        let (note, said) = match &change {
            Change::Again(note) => (*note, None),
            Change::Edit { note, body, .. } | Change::EditDraft { id: note, body } => {
                (*note, Some(body.clone()))
            }
            Change::Delete { note, .. } | Change::DropDraft(note) => (*note, None),
            _ => return Some(change),
        };
        let Some(k) = self.waiting.take_unsent(note) else {
            return match change {
                Change::Again(_) => None,
                change => Some(change),
            };
        };
        let mut all = kept();
        // Another window of the project may have sent it or let it go since.
        let here = all.iter().position(|a| *a == k);
        if let Some(ix) = here {
            all.remove(ix);
            keep(&all);
        }
        let gone = matches!(change, Change::Delete { .. } | Change::DropDraft(_));
        (!gone).then(|| match said {
            Some(said) => k.words.saying(said).change(),
            None => k.words.change(),
        })
    }

    /// Why the open request's comment `id` was not sent, when it was not.
    pub fn unsent(&self, id: u64) -> Option<&str> {
        self.waiting.unsent(id)
    }
}

type Press = Rc<dyn Fn(&mut App)>;

/// Under a comment that did not go: that it was not sent and why, its words written again (`edit`), the bin, Try again.
pub(crate) fn band(note: u64, why: &str, edit: Option<Press>, bin: Press, again: Press) -> Div {
    let id = |what: &'static str| ElementId::from((what, note as usize));
    let press = |press: Press| {
        move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            cx.stop_propagation();
            press(cx)
        }
    };
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(10.))
        .pr(px(6.))
        .py(px(6.))
        .rounded(px(tokens::RADIUS_SM))
        .bg(theme::tint(theme::T::Danger, 8))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .text_color(theme::danger_text())
        .child(
            icons::icon("alert")
                .flex_none()
                .size(px(13.))
                .text_color(theme::danger_text()),
        )
        .child(div().flex_1().min_w_0().child(format!("Not sent: {why}")))
        .children(edit.map(|edit| {
            icon_button(id("unsent-edit"), "pencil", Size::Row)
                .tip("Edit")
                .on_click(press(edit))
        }))
        .child(
            bin_button(id("unsent-bin"), Size::Row)
                .tip("Delete")
                .on_click(press(bin)),
        )
        .child(
            button_with(
                id("unsent-again"),
                Kind::Outlined,
                Size::Bar,
                None,
                "Try again",
            )
            .on_click(press(again)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pending: bool) -> Change {
        let end = |new| DiffLine {
            kind: LineKind::Added,
            old_line: None,
            new_line: Some(new),
        };
        Change::OnLine {
            head: "1a17ce3".into(),
            path: "a.kt".into(),
            old_path: "b.kt".into(),
            new_line: Some(4),
            old_line: None,
            range: Some((end(2), end(4))),
            body: "Why?".into(),
            draft: pending,
        }
    }

    #[test]
    fn a_comment_comes_back_from_disk_as_it_was_written() {
        for change in [
            line(false),
            line(true),
            Change::Reply {
                thread: "t".into(),
                body: "Yes".into(),
            },
            Change::CommentDraft { body: "All".into() },
        ] {
            let words = Words::of(&change).unwrap();
            let disk = serde_json::to_string(&words).unwrap();
            let back: Words = serde_json::from_str(&disk).unwrap();
            assert_eq!(back, words);
            assert_eq!(Words::of(&back.change()), Some(words));
        }
        assert!(Words::of(&Change::Unapprove).is_none());
    }

    #[test]
    fn a_host_that_does_not_answer_is_no_connection() {
        assert_eq!(
            reason("Can't reach gitlab.example.com — is the VPN on?"),
            "no connection"
        );
        assert_eq!(
            reason("Line is not in the diff."),
            "Line is not in the diff"
        );
    }
}
