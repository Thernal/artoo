//! A request that conflicts with its target (Design rounds 95 R1, and 96 W2): a pill in its head's facts, and under it
//! the files, computed in the clone, with who can fix them. Artoo changes nothing in the folder itself.

use crate::requests::{Act, Acts, Requests};
use artoo_core::git::Repo;
use artoo_hosts_api::{Mr, MrState};
use artoo_ui_kit::components::{self, Kind, Size};
use artoo_ui_kit::format::plural;
use artoo_ui_kit::hover::Hover;
use artoo_ui_kit::{icons, px, theme};
use gpui::{AnyElement, ClickEvent, Context, FontWeight, div, point, prelude::*};
use std::path::Path;

const WIDTH: f32 = 340.;
/// More than this scroll.
const TALL: f32 = 240.;

/// The files of the request open that conflict, and whether they are listed.
#[derive(Default)]
pub struct Clash {
    /// By the request's number and head; none where the clone has not both sides.
    files: Option<(u64, String, Vec<String>)>,
    open: bool,
}

/// The files merging `head` into `target` leaves in conflict, in the clone at `root`; none where a side is not here.
pub(crate) fn read(root: &Path, head: &str, target: &str) -> Option<Vec<String>> {
    let repo = Repo::open(root).ok()?;
    let head = git2::Oid::from_str(head)
        .ok()
        .filter(|h| repo.has_commit(*h))?;
    let target = repo
        .resolve(&format!("origin/{target}"))
        .or_else(|_| repo.resolve(target))
        .ok()?;
    repo.conflicts(target, head).filter(|f| !f.is_empty())
}

impl Requests {
    /// Whether open request `m` conflicts with its target, as the host says it.
    pub(crate) fn conflicts(&self, m: &Mr) -> bool {
        let host = (self.merge.as_ref()).filter(|_| self.current == Some(m.iid));
        m.state == MrState::Opened
            && match host {
                Some(h) => {
                    h.conflicts || h.status == "conflict" || (h.github && h.status == "dirty")
                }
                None => m.conflicts,
            }
    }

    pub(crate) fn clash_read(&mut self, iid: u64, head: String, files: Option<Vec<String>>) {
        self.clash.files = files.map(|files| (iid, head, files));
    }

    pub(crate) fn clash_files(&self, m: &Mr) -> &[String] {
        match &self.clash.files {
            Some((iid, head, files)) if *iid == m.iid && *head == m.head => files,
            _ => &[],
        }
    }

    pub(crate) fn toggle_clash(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.clash.open != open {
            self.clash.open = open;
            cx.notify();
        }
    }

    /// `Conflicts with main` beside the state; a press lists the files, where the clone knows them.
    pub(crate) fn clash_pill(
        &self,
        m: &Mr,
        editor: Option<&str>,
        acts: &Acts,
    ) -> Option<AnyElement> {
        if !self.conflicts(m) {
            return None;
        }
        let files = self.clash_files(m);
        let open = self.clash.open && !files.is_empty();
        let ink = theme::attention_text();
        let show = acts.clone();
        let pill = components::pill("overview-conflicts")
            .border_color(theme::tint(theme::T::Warning, 40))
            .text_color(ink)
            .child(icons::icon("alert").size(px(14.)).text_color(ink))
            .child(format!("Conflicts with {}", m.target))
            .when(!files.is_empty(), |s| {
                s.cursor_pointer()
                    .when(!open, |s| s.tip("Show the conflicting files"))
                    .on_click(move |_: &ClickEvent, _, cx| show(Act::ShowConflicts(!open), cx))
            });
        Some(
            div()
                .relative()
                .child(pill)
                .children(open.then(|| {
                    div().absolute().bottom_0().left_0().size_0().child(
                        gpui::deferred(
                            gpui::anchored()
                                .anchor(gpui::Anchor::TopLeft)
                                .offset(point(px(0.), px(6.)))
                                .snap_to_window_with_margin(px(8.))
                                .child(card(m, files, editor, acts)),
                        )
                        .with_priority(1),
                    )
                }))
                .into_any_element(),
        )
    }
}

fn card(m: &Mr, files: &[String], editor: Option<&str>, acts: &Acts) -> impl IntoElement + use<> {
    let act = |act: fn(Vec<String>) -> Act| {
        let (acts, files) = (acts.clone(), files.to_vec());
        move |_: &ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
            acts(Act::ShowConflicts(false), cx);
            acts(act(files.clone()), cx);
        }
    };
    let away = acts.clone();
    components::floating_card()
        .id("conflicts-card")
        .occlude()
        .w(px(WIDTH))
        .on_mouse_down_out(move |_, _, cx| away(Act::ShowConflicts(false), cx))
        .text_size(px(13.))
        .child(
            div()
                .px(px(12.))
                .pt(px(10.))
                .pb(px(4.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(match files.len() {
                    1 => format!("1 file conflicts with {}", m.target),
                    n => format!("{} conflict with {}", plural(n, "file"), m.target),
                }),
        )
        .child(
            div()
                .id("conflicts-files")
                .max_h(px(TALL))
                .overflow_y_scroll()
                .px(px(6.))
                .pb(px(6.))
                .children(files.iter().enumerate().map(|(ix, path)| {
                    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
                    div()
                        .id(("conflict", ix))
                        .h(px(28.))
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icons::file_icon(path, 14.))
                        .child(
                            div()
                                .flex_none()
                                .text_color(theme::body())
                                .child(name.to_owned()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(theme::muted())
                                .child(folder.to_owned()),
                        )
                        .tip(path.clone())
                })),
        )
        .child(
            div()
                .px(px(12.))
                .py(px(8.))
                .border_t_1()
                .border_color(theme::island_border())
                .flex()
                .justify_end()
                .gap(px(8.))
                .children(editor.map(|editor| {
                    components::button_with(
                        "conflicts-editor",
                        Kind::Outlined,
                        Size::Row,
                        None,
                        &format!("Open in {editor}"),
                    )
                    .on_click(act(Act::OpenFiles))
                }))
                .child(
                    components::button_with(
                        "conflicts-agent",
                        Kind::Agent,
                        Size::Row,
                        Some("bot"),
                        "Ask your agent",
                    )
                    .on_click(act(Act::ConflictsToAgent)),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_hosts_api::MergeState;

    fn mr(conflicts: bool) -> Mr {
        Mr {
            iid: 7,
            head: "abc".into(),
            conflicts,
            ..Default::default()
        }
    }

    #[test]
    fn the_host_s_newer_word_wins_over_the_list_s() {
        let mut rq = Requests {
            current: Some(7),
            ..Default::default()
        };
        assert!(rq.conflicts(&mr(true)));
        rq.merge = Some(MergeState::default());
        assert!(!rq.conflicts(&mr(true)), "resolved since the list was read");
        rq.merge = Some(MergeState {
            conflicts: true,
            ..Default::default()
        });
        assert!(rq.conflicts(&mr(false)));
        let merged = Mr {
            state: MrState::Merged,
            ..mr(true)
        };
        assert!(!rq.conflicts(&merged), "a merged one has none");
    }

    #[test]
    fn files_of_an_older_head_are_not_shown() {
        let mut rq = Requests::default();
        rq.clash_read(7, "old".into(), Some(vec!["a.md".into()]));
        assert!(rq.clash_files(&mr(true)).is_empty());
        rq.clash_read(7, "abc".into(), Some(vec!["a.md".into()]));
        assert_eq!(rq.clash_files(&mr(true)), ["a.md"]);
    }
}
