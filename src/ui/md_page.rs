//! A changed markdown file read as a page, the review's (`artoo_review::md_page`): the tab gives it what goes under
//! its blocks (the composer, the comments of a block opened), the marks on its lines and Split's heads, and answers
//! its clicks and its switch's (`PageEvent`).

use super::{Selection, Workspace, px};
use crate::markdown;
use crate::mddiff::Row;
use artoo_core::anchor::{Place, find_line};
use artoo_review_api::NoteTone;
use artoo_review_api::{PageEvent, PageLook};
use gpui::{AnyElement, App, Context, WeakEntity, div, prelude::*};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What goes under a page's blocks, by side and first line.
type Under = HashMap<(bool, u32), Vec<AnyElement>>;

/// The source lines of the block of `rows` line `line` is in, on its side.
fn span(rows: &[Row], old: bool, line: u32) -> Option<(u32, u32)> {
    rows.iter()
        .filter_map(|r| if old { r.old.as_ref() } else { r.new.as_ref() })
        .map(|(_, l)| *l)
        .find(|(a, b)| (*a..=*b).contains(&line))
}

impl Workspace {
    /// How a page's clicks come to the tab.
    fn page_on(this: WeakEntity<Self>) -> artoo_review_api::OnPage {
        Rc::new(move |event, cx| {
            this.update(cx, |this, cx| this.page_event(event, cx)).ok();
        })
    }

    /// A click on a document's page or its switch.
    pub(super) fn page_event(&mut self, event: PageEvent, cx: &mut Context<Self>) {
        match event {
            PageEvent::Source { path, to } => self.set_page_source(&path, to, cx),
            PageEvent::Notes { ix, old, first } => self.toggle_page_notes(ix, old, first, cx),
            PageEvent::Comment { ix, old, first } => self.start_page_comment(ix, old, first, cx),
            PageEvent::Fold(path, line) => {
                self.rv().flip_page_fold((path, line), cx);
                cx.notify();
            }
        }
    }

    /// What file `ix`'s page is drawn with: the marks on its lines, what goes under its blocks,
    /// Split's heads.
    fn page_look(&self, ix: usize, this: WeakEntity<Self>, cx: &App) -> PageLook {
        let diff = self.shown_diff(cx);
        let mut lit = None;
        let (notes, under) = match diff.as_ref().and_then(|d| d.files.get(ix)) {
            Some(file) => {
                let rows = self.rv().page_rows(ix, cx);
                let path = file.path().to_owned();
                let pins = self.pins_of(&path, cx);
                let (under, drawn) = self.page_under(ix, file, &rows, &this, cx);
                // No count on a line whose comments are drawn under its block already.
                let notes = (self.rv().pin_marks(&pins, file))
                    .into_iter()
                    .filter(|n| n.tone != NoteTone::Bookmark && !drawn.contains(&(n.old, n.line)))
                    .collect();
                lit = (self.page_compose().filter(|(f, _, _)| *f == ix))
                    .and_then(|(_, old, line)| Some((old, span(&rows, old, line)?.0)))
                    .zip(self.compose.as_ref().map(|c| c.tone()));
                (notes, under)
            }
            None => (Vec::new(), HashMap::new()),
        };
        PageLook {
            notes,
            under,
            heads: self.page_heads(cx),
            absent: self.page_absent(cx),
            lit,
            selecting: self.selecting(this.clone()),
            coming: self.motion.recent(&format!("page-{ix}")),
            on: Self::page_on(this),
        }
    }

    /// File `ix` as a page in the list of every file (`Review::render_page`).
    pub(super) fn render_page(&self, ix: usize, this: WeakEntity<Self>, cx: &App) -> AnyElement {
        let look = self.page_look(ix, this, cx);
        self.rv().render_page(ix, look, cx)
    }

    /// File `ix` alone as a page that scrolls on its own (`Review::render_page_alone`).
    pub(super) fn render_page_alone(
        &self,
        ix: usize,
        this: WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let look = self.page_look(ix, this, cx);
        self.rv().render_page_alone(ix, look, cx)
    }

    /// n / p on a page viewed alone (`Review::step_page`). Whether the page took the keys.
    pub(super) fn step_page(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        match self.rv().step_page(forward, cx) {
            None => false,
            Some(went) => {
                if went {
                    cx.notify();
                }
                true
            }
        }
    }

    /// Space and ⇧space on a page viewed alone (`Review::scroll_page`). Whether the page took it.
    pub(super) fn scroll_page(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let took = self.rv().scroll_page(down, cx);
        if took {
            cx.notify();
        }
        took
    }

    /// Document `path` read Rendered or as Source.
    pub(super) fn set_page_source(&mut self, path: &str, source: bool, cx: &mut Context<Self>) {
        if let Some(root) = &self.root {
            self.rv().load_pages(&crate::comment::key(root), cx);
        }
        if !self.rv().set_page_source(path, source, cx) {
            return;
        }
        // The other form fades in: Source's rows as a file just opened, the page as a page
        // (#56, 15).
        if let Some(ix) = self
            .shown_diff(cx)
            .as_ref()
            .and_then(|d| d.files.iter().position(|f| f.path() == path))
        {
            self.mark_motion(&format!("file-{ix}"), cx);
            self.mark_motion(&format!("page-{ix}"), cx);
        }
        self.rv().sync_stack(cx);
        self.build_stack(cx);
        if !self.rv().stacked(cx) {
            self.relayout(cx);
        }
        cx.notify();
    }

    /// Whether a plugin's viewer draws `file`, its text diff a press away.
    fn plugin_draws(file: &artoo_core::git::FileDiff, cx: &App) -> bool {
        artoo_review_api::viewers::of(&artoo_review_api::viewers::all(cx), file)
            .is_some_and(|v| !v.id.starts_with("review."))
    }

    /// The active file read as its text diff when a plugin draws it: what a jump goes to is a line of it.
    pub(super) fn show_text_of_drawn(&mut self, cx: &mut Context<Self>) {
        let path = (self.shown_diff(cx).as_ref())
            .and_then(|d| d.files.get(self.diff_file(cx)))
            .filter(|f| Self::plugin_draws(f, cx))
            .map(|f| f.path().to_owned());
        if let Some(path) = path
            && !self.rv().page_is_source(&path, cx)
        {
            self.set_page_source(&path, true, cx);
        }
    }

    /// M: the active file, when it is a document or a plugin draws it, turns Rendered or Source; in Code, the file a
    /// plugin shows turns to its text and back.
    pub(super) fn toggle_page_source(&mut self, cx: &mut Context<Self>) {
        if !self.diff_on_screen(cx) {
            return self.toggle_opened(cx);
        }
        let Some(path) = self
            .shown_diff(cx)
            .as_ref()
            .and_then(|d| d.files.get(self.diff_file(cx)))
            .filter(|f| markdown::is_document(f.path()) || Self::plugin_draws(f, cx))
            .map(|f| f.path().to_owned())
        else {
            return;
        };
        let source = self.rv().page_is_source(&path, cx);
        self.set_page_source(&path, !source, cx);
    }

    /// The comment button of file `ix`'s third block (a snapshot's way in).
    #[cfg(feature = "snapshot")]
    pub(super) fn page_block_comment(&mut self, ix: usize, cx: &mut Context<Self>) {
        let rows = self.rv().page_rows(ix, cx);
        if let Some((_, (line, _))) = rows.get(2).and_then(|r| r.new.clone()) {
            self.start_page_comment(ix, false, line, cx);
        }
    }

    /// The count of file `ix`'s third block opened (a snapshot's way in).
    #[cfg(feature = "snapshot")]
    pub(super) fn page_block_notes(&mut self, ix: usize, cx: &mut Context<Self>) {
        let rows = self.rv().page_rows(ix, cx);
        if let Some((_, (line, _))) = rows.get(2).and_then(|r| r.new.clone()) {
            self.toggle_page_notes(ix, false, line, cx);
        }
    }

    /// A block's count: its comments shown under it on the page, or hidden again.
    fn toggle_page_notes(&mut self, ix: usize, old: bool, first: u32, cx: &mut Context<Self>) {
        let Some(path) = self
            .shown_diff(cx)
            .as_ref()
            .and_then(|d| d.files.get(ix))
            .map(|f| f.path().to_owned())
        else {
            return;
        };
        self.rv().flip_page_notes(path, old, first, cx);
        self.rv().remeasure_pages(cx);
        cx.notify();
    }

    /// What goes under each block of file `ix` (by side and first line): the composer written on it, and every comment
    /// on its lines, open as the diff draws them (the owner, 2026-12-22: a count beside the block was "very bad"); and
    /// the lines whose comments it draws.
    fn page_under(
        &self,
        ix: usize,
        file: &crate::git::FileDiff,
        rows: &[Row],
        this: &WeakEntity<Self>,
        cx: &gpui::App,
    ) -> (Under, HashSet<(bool, u32)>) {
        let path = file.path();
        let span = |old: bool, line: u32| span(rows, old, line);
        let mut under: Under = HashMap::new();
        let mut drawn = HashSet::new();
        if let Some((_, old, line)) = self.page_compose().filter(|(f, _, _)| *f == ix)
            && let Some((first, _)) = span(old, line)
            && let Some(composer) = self.compose_box(this.clone(), cx)
        {
            under
                .entry((old, first))
                .or_default()
                .push(div().mt(px(8.)).child(composer).into_any_element());
        }
        let section = self.diff_section(cx);
        // The request's discussions first, then the comments for the agent, each on the line it is on now.
        let mut notes: Vec<(bool, u32, AnyElement)> = Vec::new();
        if self.showing_request(cx)
            && let Some(requests) = self.requests_api()
        {
            let threads = requests.threads_in(path, cx);
            notes.extend(
                (threads.into_iter())
                    .map(|(t, o, n)| (o, n, self.render_request_thread(t, 0., this.clone(), cx))),
            );
            // The pending ones after them, a reply's under its discussion.
            let drafts = requests.drafts_in(path, cx);
            notes.extend(
                (drafts.into_iter())
                    .map(|(d, o, n)| (o, n, self.render_draft(d, 0., this.clone(), cx))),
            );
        }
        let lines = |old: bool| -> Vec<&str> {
            let text = if old { &file.old_text } else { &file.new_text };
            text.as_deref().unwrap_or_default().lines().collect()
        };
        let (old_lines, new_lines) = (lines(true), lines(false));
        for c in self
            .comments(cx)
            .iter()
            .filter(|c| !c.archived && c.path == path && c.drawn_in(&section))
        {
            let lines = if c.old { &old_lines } else { &new_lines };
            // Where its line is now, as its mark has it (`Review::pin_marks`).
            let at = match find_line(c.line, &c.code, lines.len() as u32, |n| {
                lines.get(n as usize - 1).copied().unwrap_or_default()
            }) {
                Place::Line(n) => Some(n),
                Place::Outdated => self.agents.comment_line(c.id, cx),
            };
            if let Some(n) = at {
                notes.push((c.old, n, self.render_thread(c.id, 0., this.clone(), cx)));
            }
        }
        for (old, line, note) in notes {
            // One between two blocks goes with the block over it, one over the page with its first.
            let near = || {
                let over = (1..line).rev().find_map(|n| span(old, n));
                over.or_else(|| (line + 1..line + 200).find_map(|n| span(old, n)))
            };
            let Some((first, _)) = span(old, line).or_else(near) else {
                continue;
            };
            drawn.insert((old, line));
            under
                .entry((old, first))
                .or_default()
                .push(div().mt(px(8.)).child(note).into_any_element());
        }
        (under, drawn)
    }

    /// What Split says on a side the document is not in.
    fn page_absent(&self, cx: &App) -> (String, String) {
        let (old, new) = match self.selection(cx) {
            Selection::Versions { from, to } => {
                match (self.version_at(from, cx), self.version_at(to, cx)) {
                    (Some(a), Some(b)) => {
                        return (
                            format!("Not in v{}", a.number),
                            format!("Not in v{}", b.number),
                        );
                    }
                    _ => ("Not there before", "Not there now"),
                }
            }
            Selection::WorkingTree => ("Not in HEAD", "Not in the working tree"),
            Selection::Commit(_) | Selection::Commits { .. } => {
                ("Not in this commit's parent", "Not in this commit")
            }
            Selection::None => match self.shown_diff(cx).as_ref().map(|d| &d.header) {
                Some(super::Header::Compare { base, head, .. }) => {
                    return (format!("Not in {}", base.0), format!("Not in {}", head.0));
                }
                _ => ("Not there before", "Not there now"),
            },
        };
        (old.into(), new.into())
    }

    /// The column heads of Split: the versions compared.
    fn page_heads(&self, cx: &App) -> (String, String) {
        match self.selection(cx) {
            Selection::Versions { from, to } => {
                match (self.version_at(from, cx), self.version_at(to, cx)) {
                    (Some(a), Some(b)) => (
                        format!("v{} · before", a.number),
                        format!("v{} · now", b.number),
                    ),
                    _ => ("Before".into(), "Now".into()),
                }
            }
            Selection::WorkingTree => ("HEAD · before".into(), "Working tree · now".into()),
            Selection::Commit(ix) => match self.commit_info(ix, cx) {
                Some(c) => {
                    let sha = super::format::short(c.id);
                    (format!("{sha}^ · before"), format!("{sha} · now"))
                }
                None => ("Before".into(), "After".into()),
            },
            Selection::Commits { newest, oldest } => {
                match (self.commit_info(oldest, cx), self.commit_info(newest, cx)) {
                    (Some(a), Some(b)) => (
                        format!("{}^ · before", super::format::short(a.id)),
                        format!("{} · now", super::format::short(b.id)),
                    ),
                    _ => ("Before".into(), "After".into()),
                }
            }
            // Two refs compared, or one of their commits alone.
            Selection::None => match self.shown_diff(cx).as_ref().map(|d| &d.header) {
                Some(super::Header::Compare { base, head, .. }) => {
                    (format!("{} · before", base.0), format!("{} · now", head.0))
                }
                _ => ("Before".into(), "After".into()),
            },
        }
    }
}
