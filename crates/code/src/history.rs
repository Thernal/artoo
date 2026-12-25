//! The History tool window (Design round 96, C1): the commits that changed the file read in Code, newest first, through
//! its renames, read from git here (`artoo_core::git::file_log`). A click opens the commit's diff at the file
//! (`Host::open_commit_at`).

use crate::space::CodeSpace;
use artoo_code_api::Host;
use artoo_core::git::file_log::{FileCommit, file_log};
use artoo_shell_api::Tool;
use artoo_ui_kit::{discussion, format, hover, icons, px, theme, tokens};
use git2::Oid;
use gpui::{
    App, ClickEvent, Context, Entity, FontWeight, SharedString, Task, WeakEntity, Window, div,
    prelude::*,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// The window's id: the layout keeps it open by it, and the file's ⋯ opens it.
pub(crate) const ID: &str = artoo_code_api::HISTORY;

/// The newest commits listed.
const MOST: usize = 200;

/// What was read: the file, the revision Code reads it at, and how many times its files were read again.
type Of = (PathBuf, String, Option<Oid>, u64);

struct FileHistory {
    code: WeakEntity<CodeSpace>,
    host: Rc<dyn Host>,
    of: Option<Of>,
    read: Option<Result<Vec<FileCommit>, String>>,
    task: Option<Task<()>>,
    /// The commit opened from here last, its row marked as you come back.
    opened: Option<Oid>,
}

/// The History tool window in a tab: in Code, its count after the title, nothing on its icon.
pub(crate) fn tool(code: WeakEntity<CodeSpace>, host: Rc<dyn Host>, cx: &mut App) -> Tool {
    let view = cx.new(|_| FileHistory {
        code,
        host,
        of: None,
        read: None,
        task: None,
        opened: None,
    });
    let counting = view.clone();
    Tool {
        id: ID,
        icon: "history",
        tip: "History",
        title: "History",
        heading: None,
        spaces: &[artoo_code_api::SPACE],
        not_in: &[],
        on_pages: false,
        stripe: true,
        // Right under the Outline: about the page.
        order: 11,
        badge: None,
        count: Some(Rc::new(move |cx| counting.read(cx).count())),
        view: view.into(),
        opened: Rc::new(|_| {}),
        closed: Rc::new(|_| {}),
        typing: Rc::new(Cell::new(false)),
        key: Rc::new(|_, _, _| {}),
        list_key: None,
        level: None,
        actions: None,
        head: None,
    }
}

impl FileHistory {
    fn count(&self) -> Option<String> {
        match self.read.as_ref()?.as_ref().ok()?.len() {
            0 => None,
            MOST => Some(format!("{MOST}+")),
            n => Some(n.to_string()),
        }
    }

    /// The history of the file Code shows, read once for it; what was read of the same file stays while it is read
    /// again.
    fn read_shown(&mut self, view: &Entity<Self>, cx: &mut App) {
        let of = (self.code.upgrade()).and_then(|code| code.read(cx).history_of());
        if self.of == of {
            return;
        }
        let same = matches!((&self.of, &of), (Some(a), Some(b)) if (&a.0, &a.1) == (&b.0, &b.1));
        if !same {
            (self.read, self.opened) = (None, None);
        }
        self.of = of.clone();
        self.task = None;
        let Some((root, path, at, _)) = of else {
            return;
        };
        let read = cx.background_executor().spawn(async move {
            let rev = match at {
                Some(rev) => rev,
                // No commit yet: no history.
                None => {
                    match (artoo_core::git::Repo::open(&root).ok()).and_then(|r| r.head_tip()) {
                        Some(head) => head,
                        None => return Ok(Vec::new()),
                    }
                }
            };
            file_log(&root, rev, &path, MOST)
        });
        let view = view.downgrade();
        self.task = Some(cx.spawn(async move |cx| {
            let read = read.await;
            view.update(cx, |this, cx| {
                this.task = None;
                this.read = Some(read);
                cx.notify();
            })
            .ok();
        }));
    }
}

impl Render for FileHistory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        self.read_shown(&view, cx);
        let said = |text: String| {
            div()
                .px(px(12.))
                .py(px(10.))
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::muted())
                .child(text)
        };
        let Some((_, path, ..)) = &self.of else {
            return said("Open a file to see the commits that changed it.".to_owned())
                .into_any_element();
        };
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .mx(px(12.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(theme::island_border())
            .child(icons::file_icon(path, 14.))
            .child(
                hover::name("history-file", name)
                    .min_w_0()
                    .text_size(px(tokens::FONT_SIZE_SMALL))
                    .font_family(theme::code_font())
                    .text_color(theme::text()),
            );
        let (mut rows, mut words) = (Vec::new(), None);
        match &self.read {
            None => {}
            Some(Err(e)) => words = Some(e.clone()),
            Some(Ok(log)) if log.is_empty() => words = Some("In no commit yet.".to_owned()),
            Some(Ok(log)) => {
                rows = (log.iter())
                    .map(|c| commit_row(c, self.opened == Some(c.id), cx))
                    .collect();
            }
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .id("history-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.))
                    .pt(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(rows)
                    .children(words.map(said)),
            )
            .into_any_element()
    }
}

/// A commit: its title and when, then who and what it added and took out of the file.
fn commit_row(c: &FileCommit, on: bool, cx: &Context<FileHistory>) -> gpui::Stateful<gpui::Div> {
    let (id, path) = (c.id, c.path.clone());
    let small = || div().flex_none().text_size(px(tokens::FONT_SIZE_SMALL));
    div()
        .id(SharedString::from(format!("history-{id}")))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(tokens::RADIUS_MD))
        .cursor_pointer()
        .when(on, |s| s.bg(theme::hover()))
        .hover(|s| s.bg(theme::hover()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    hover::cut("title", c.summary.clone())
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text()),
                )
                .child(
                    small()
                        .text_color(theme::muted())
                        .child(format::short_ago(c.time)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(discussion::avatar(&c.author, false, 16.))
                .child(
                    hover::cut("author", c.author.clone())
                        .flex_1()
                        .min_w_0()
                        .text_size(px(tokens::FONT_SIZE_SMALL))
                        .text_color(theme::muted()),
                )
                .child(
                    small()
                        .text_color(theme::added())
                        .child(format!("+{}", c.added)),
                )
                .child(
                    small()
                        .text_color(theme::removed())
                        .child(format!("−{}", c.removed)),
                ),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.opened = Some(id);
            this.host.open_commit_at(id, path.clone(), cx);
            cx.notify();
        }))
}
