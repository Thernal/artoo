//! The Branches list (#72): the working tree first, then the local branches with how far they are from the main
//! line and their request, a remote's branches folded under its name; the row picked previewed beside it. The tab
//! draws the list's island, its handle and the preview's around them; a click asks it an `Act`.

use crate::history::{Act, Acts, History};
use crate::roots::{BranchRow, remote_key};
use artoo_core::git::{ChangeKind, RefKind};
use artoo_ui_kit::controls::{danger_button, outline_button, primary_button, progress_badge};
use artoo_ui_kit::format::{self, plural};
use artoo_ui_kit::hover::{self, CutInTip, Hover, RowTip};
use artoo_ui_kit::marked::{self, Marked};
use artoo_ui_kit::menu::OwnMenu;
use artoo_ui_kit::room::Room;
use artoo_ui_kit::{components, discussion, icons, motion, px, theme, tokens, words};
use gpui::{
    AnyElement, AnyView, App, ClickEvent, Div, FontWeight, MouseButton, MouseDownEvent, Rgba,
    SharedString, Window, div, prelude::*,
};

/// A branch's card on a long hover.
pub type Card = Box<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// What a branch's row and preview show that other features know.
#[derive(Default)]
pub struct Beside {
    /// How far your review of its tip is: files done of all (`artoo-review`).
    pub part: Option<(u32, u32)>,
    /// Your review of its tip is whole.
    pub reviewed: bool,
    /// Its request: its number and title.
    pub request: Option<(u64, String)>,
    pub card: Option<Card>,
}

/// What the list is drawn with that is not the history's.
pub struct ListLook<'a> {
    /// The room its rows have (#79).
    pub room: Room,
    /// The working tree's changes.
    pub changes: usize,
    /// The filter typed, trimmed: while there is one, the list is the matching branches alone.
    pub filter: &'a str,
    pub picked: Option<BranchRow>,
    /// The editor the working tree's page can open it in, by name.
    pub editor: Option<&'a str>,
    /// What other features know of branch `ix`.
    pub beside: &'a dyn Fn(usize) -> Beside,
    /// For the preview: the new branch's name field (Design round 72 A1, New branch from here).
    pub naming: Option<NameField<'a>>,
}

/// What the preview's New branch from here needs: whether its field has the keyboard, the history its text is in,
/// the frame that gives the keyboard.
pub struct NameField<'a> {
    pub active: bool,
    pub this: gpui::WeakEntity<History>,
    pub frame: &'a std::rc::Rc<dyn artoo_shell_api::Frame>,
}

/// One line of the list, as the virtual list holds it: what is drawn is only the lines on screen (report 8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    /// A group of the Local tab that folds (Design round 72 A1): the Working tree, the request drafts, Local; `key`
    /// what keeps it shut (`TREE`, `DRAFTS`, `LOCAL`).
    Group {
        key: &'static str,
        name: &'static str,
        count: Option<usize>,
        open: bool,
    },
    Row {
        row: BranchRow,
        flat: bool,
    },
    /// A remote's name over its branches: its chevron turns as they fold.
    Remote {
        remote: String,
        count: usize,
        open: bool,
    },
    /// A remote's branches while they fold in or out (#110): one line, drawn as the fold moves.
    Fold {
        remote: String,
        open: bool,
    },
    NoMatch(String),
    /// The Remote tab of a project with no remote.
    NoRemote,
    /// Under the one local branch: why the list is short (Design round 89, A2).
    OnlyOne(String),
    /// The room under the last row.
    Tail,
}

/// What keeps the Local tab's groups shut, beside the remotes' names (no remote's name starts with `@`).
pub const TREE: &str = "@working-tree";
pub const DRAFTS: &str = "@drafts";
pub const LOCAL: &str = "@local";
pub const MERGED: &str = "@merged";

/// The list's lines, `rows` in the order it shows them: under a filter the matching branches, else the working
/// tree, the local branches and each remote under its name. Built from the data, not drawn: a remote's branches
/// are lines of their own while it is open and still.
pub fn items(h: &History, rows: &[BranchRow], filter: &str) -> Vec<Item> {
    let row = |row: BranchRow, flat: bool| Item::Row { row, flat };
    let mut list: Vec<Item> = Vec::new();
    if !filter.is_empty() {
        list.extend(rows.iter().map(|r| row(*r, true)));
        if rows.is_empty() {
            list.push(Item::NoMatch(filter.to_owned()));
        }
        list.push(Item::Tail);
        return list;
    }
    // The Remote tab (Design round 89, A2): each remote's name over its branches, open until folded.
    if h.roots.tab == artoo_branches_api::BranchTab::Remote {
        let remotes = h.remote_branches();
        if remotes.is_empty() {
            list.push(Item::NoRemote);
        }
        for (remote, ixs) in remotes {
            let open = !h.roots.shut_remotes.contains(&remote);
            let moving = h.roots.remote_motion.recent(&remote_key(&remote));
            list.push(Item::Remote {
                remote: remote.clone(),
                count: ixs.len(),
                open,
            });
            // Its branches fold under it as one, in size and alpha (#110); shut and still, none is drawn.
            if moving {
                list.push(Item::Fold { remote, open });
            } else if open {
                list.extend(ixs.into_iter().map(|ix| row(BranchRow::Branch(ix), false)));
            }
        }
        list.push(Item::Tail);
        return list;
    }
    // Each group under its fold head, its rows while it is open (Design round 72 A1).
    let group =
        |list: &mut Vec<Item>, key: &'static str, name: &'static str, count: Option<usize>| {
            let open = !h.roots.shut_remotes.contains(key);
            list.push(Item::Group {
                key,
                name,
                count,
                open,
            });
            open
        };
    if group(&mut list, TREE, "Working tree", None) {
        list.push(row(BranchRow::WorkingTree, false));
    }
    // The new requests kept as drafts: a group of their own between the working tree and the branches (#222).
    if !h.roots.drafts.is_empty()
        && group(
            &mut list,
            DRAFTS,
            "Request drafts",
            Some(h.roots.drafts.len()),
        )
    {
        list.extend((0..h.roots.drafts.len()).map(|ix| row(BranchRow::Draft(ix), false)));
    }
    let (going, merged) = h.local_groups();
    if group(&mut list, LOCAL, "Local", Some(going.len())) {
        list.extend((going.iter()).map(|ix| row(BranchRow::Branch(*ix), false)));
        if let ([only], []) = (&going[..], &merged[..]) {
            list.push(Item::OnlyOne(h.branches[*only].name.clone()));
        }
    }
    // Those a merge or a merged request is done with, deleted together (Design round 96, B2).
    if !merged.is_empty() && group(&mut list, MERGED, "Merged", Some(merged.len())) {
        list.extend((merged.into_iter()).map(|ix| row(BranchRow::Branch(ix), false)));
    }
    list.push(Item::Tail);
    list
}

/// What of the old lines the new keep: the new ones' range to splice in over the old's, the lines before and after
/// it staying as they are.
pub fn changed(old: &[Item], new: &[Item]) -> (std::ops::Range<usize>, usize) {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (head..old.len() - tail, new.len() - tail - head)
}

/// Line `item` of the list, drawn.
pub fn draw(h: &History, item: &Item, look: &ListLook, acts: &Acts) -> AnyElement {
    let row = |row: BranchRow, flat: bool| {
        branch_row(h, look, row, look.picked == Some(row), flat, acts).into_any_element()
    };
    match item {
        Item::Group {
            key,
            name,
            count,
            open,
        } => {
            let (key, acts) = (*key, acts.clone());
            let delete = (key == MERGED).then(|| {
                let acts = acts.clone();
                components::button(
                    "branches-delete-merged",
                    components::Kind::Outlined,
                    components::Size::Bar,
                )
                .child(
                    icons::icon("trash")
                        .flex_none()
                        .size(px(14.))
                        .text_color(theme::danger_text()),
                )
                .child(format!("Delete {}", count.unwrap_or_default()))
                .tip("Delete them from this Mac")
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    acts(Act::DeleteMerged, cx)
                })
            });
            div()
                .px(px(components::LIST_SIDE))
                // Its button stands off the first row under it.
                .when(delete.is_some(), |s| s.pt(px(6.)).pb(px(8.)))
                .child(
                    components::fold_head(*name, count.map(|n| n.to_string()), Some(!*open))
                        .child(div().flex_1())
                        .children(delete),
                )
                .id(SharedString::from(format!("branches-group{key}")))
                .cursor_pointer()
                .on_click(move |e: &ClickEvent, _, cx| {
                    if e.click_count() < 2 {
                        acts(Act::ToggleRemote(key.to_owned()), cx)
                    }
                })
                .into_any_element()
        }
        Item::Row { row: r, flat } => row(*r, *flat),
        Item::NoMatch(filter) => div()
            .px(px(16.))
            .py(px(10.))
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(format!("No branch matches “{filter}”."))
            .into_any_element(),
        Item::NoRemote => div()
            .px(px(16.))
            .py(px(10.))
            .text_size(px(12.))
            .text_color(theme::muted())
            .child("No remote branches: they show up here once fetched from a remote.")
            .into_any_element(),
        // The Design's `.cz-only`.
        Item::OnlyOne(name) => div()
            .w_full()
            .px(px(22.))
            .pt(px(14.))
            .child(
                div()
                    .w_full()
                    .px(px(13.))
                    .pt(px(13.))
                    .pb(px(13.))
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .rounded(px(tokens::RADIUS_LG))
                    .border_1()
                    .border_color(theme::island_border())
                    .whitespace_normal()
                    .child(
                        icons::icon("branch")
                            .flex_none()
                            .mt(px(1.))
                            .size(px(16.))
                            .text_color(theme::added()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .text_size(px(12.5))
                            .child(
                                div()
                                    .line_height(px(20.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("Only {name}")),
                            )
                            .child(
                                div()
                                    .line_height(px(18.))
                                    .text_color(theme::quiet_on_card())
                                    .child(
                                        "Branches you make in your terminal or editor show up here by themselves.",
                                    ),
                            ),
                    ),
            )
            .into_any_element(),
        Item::Tail => div().h(px(6.)).into_any_element(),
        Item::Remote {
            remote,
            count,
            open,
        } => {
            let (key, open) = (remote_key(remote), *open);
            let (name, acts) = (remote.clone(), acts.clone());
            // The chevron turns as its branches fold (#56, 1).
            let chevron = motion::toward(
                icons::icon("chevron")
                    .size(px(12.))
                    .text_color(theme::muted()),
                SharedString::from(format!("{key}-chevron")),
                open,
                false,
                motion::FAST,
                |chevron, v| {
                    chevron.with_transformation(gpui::Transformation::rotate(gpui::radians(
                        -std::f32::consts::FRAC_PI_2 * (1. - v),
                    )))
                },
            );
            group_band(chevron, remote.clone(), Some(count.to_string()))
                .id(SharedString::from(key.clone()))
                .cursor_pointer()
                .on_click(move |e: &ClickEvent, _, cx| {
                    if e.click_count() < 2 {
                        acts(Act::ToggleRemote(name.clone()), cx)
                    }
                })
                .into_any_element()
        }
        Item::Fold { remote, open } => {
            let ixs = h.remote_branches().remove(remote).unwrap_or_default();
            let key = remote_key(remote);
            let rows = div()
                .flex()
                .flex_col()
                .children(ixs.into_iter().map(|ix| row(BranchRow::Branch(ix), false)));
            motion::folding(
                &h.roots.remote_folds,
                &h.roots.remote_heights,
                true,
                key,
                *open,
                rows,
            )
            .unwrap_or_else(|| div().into_any_element())
        }
    }
}

/// Beside the list: the row picked previewed, or, with one local branch and none picked, that branch (Design round
/// 89, A2; the list says why it is short).
pub fn preview(h: &History, look: &ListLook, acts: &Acts) -> AnyElement {
    let mut local = (h.branches.iter().enumerate()).filter(|(_, b)| b.kind == RefKind::Local);
    let alone = (look.filter.is_empty() && local.clone().count() == 1)
        .then(|| local.next().map(|(ix, _)| ix))
        .flatten();
    match look.picked.or(alone.map(BranchRow::Branch)) {
        Some(BranchRow::WorkingTree) => {
            tree_preview(h, look.changes, look.editor, acts).into_any_element()
        }
        Some(BranchRow::Branch(ix)) => {
            let own = acts.clone();
            div()
                .min_h_full()
                .own_menu(move |at, _, cx| own(Act::BranchMenu { ix, at }, cx))
                .child(branch_preview(
                    h,
                    ix,
                    (look.beside)(ix).request,
                    look.naming.as_ref(),
                    acts,
                ))
                .into_any_element()
        }
        Some(BranchRow::Draft(ix)) => draft_preview(h, ix, acts),
        None => div().into_any_element(),
    }
}

/// `n` with its thousands parted by commas: 12,480.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What follows a path's last `/`.
fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A row of Branches: the working tree's, or a branch's name, when, how far from the main
/// line, its request. `flat` (filtered) names a remote branch with its remote. Its anatomy
/// (#79): the name and ↑ ↓ always; its request and when while the list has 260 px; HEAD and
/// how far your review is under 360 px leave first; its card holds it all.
fn branch_row(
    h: &History,
    look: &ListLook,
    row: BranchRow,
    picked: bool,
    flat: bool,
    acts: &Acts,
) -> Div {
    let room = look.room;
    // The one local branch there is.
    let alone = (h.branches.iter())
        .filter(|b| b.kind == RefKind::Local)
        .nth(1)
        .is_none();
    let head_name = h
        .branches
        .iter()
        .find(|b| b.is_head)
        .map(|b| b.name.clone());
    let mut card = None;
    // The row's glyph is faint but the working tree's: clean in green, with changes in amber.
    let mut glyph = theme::faint();
    let (id, icon, line1, line2): (SharedString, &'static str, AnyElement, Option<AnyElement>) =
        match row {
            BranchRow::WorkingTree => {
                let files = h.roots.tree.as_ref().map(|t| &t.1);
                glyph = if look.changes == 0 {
                    theme::added()
                } else {
                    theme::warning()
                };
                let line1 = div()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_none().font_weight(FontWeight::MEDIUM).child(
                        match look.changes {
                            0 => "No changes".to_owned(),
                            n => plural(n, "change"),
                        },
                    ))
                    .child(div().flex_1())
                    // The branch checked out, as a request's source is drawn (Design round 72 A1).
                    .children(head_name.filter(|_| room.second()).map(|n| {
                        hover::ref_chip("branch-row-wt-head", Some("branch"), n, true).flex_none()
                    }))
                    .into_any_element();
                // Base names only, and how many more (the whole paths are the row's tooltip).
                let line2 = files.filter(|f| !f.is_empty()).map(|f| {
                    let more = f.len().saturating_sub(2);
                    div()
                        .flex()
                        .gap(px(10.))
                        .min_w_0()
                        .children(f.iter().take(2).map(|f| {
                            div()
                                .min_w_0()
                                .cut_in_tip()
                                .child(base_name(&f.path).to_owned())
                        }))
                        .children((more > 0).then(|| div().flex_none().child(format!("+{more}"))))
                        .into_any_element()
                });
                let icon = if look.changes == 0 {
                    "circle-check"
                } else {
                    "files"
                };
                ("branch-row-wt".into(), icon, line1, line2)
            }
            BranchRow::Draft(ix) => {
                let Some(d) = h.roots.drafts.get(ix) else {
                    return div();
                };
                let title = if d.title.trim().is_empty() {
                    "New merge request".to_owned()
                } else {
                    d.title.clone()
                };
                let line1 = div()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .cut_in_tip()
                            .child(title),
                    )
                    // Kept, not created: the draft's dot.
                    .child(
                        div()
                            .flex_none()
                            .size(px(6.))
                            .rounded_full()
                            .bg(theme::warning()),
                    )
                    .children(room.second().then(|| {
                        div()
                            .flex_none()
                            .text_size(px(tokens::FONT_SIZE_SMALL))
                            .text_color(theme::muted())
                            .child(format::short_ago(d.saved))
                    }))
                    .into_any_element();
                let line2 = div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .font_family(theme::code_font())
                    .child(icons::icon("branch").size(px(12.)).flex_none())
                    .child(
                        div()
                            .cut_in_tip()
                            .child(format!("{} → {}", d.source, d.target)),
                    )
                    .into_any_element();
                (
                    SharedString::from(format!("branch-row-draft-{ix}")),
                    "pull-request",
                    line1,
                    Some(line2),
                )
            }
            BranchRow::Branch(ix) => {
                let b = &h.branches[ix];
                let beside = (look.beside)(ix);
                card = beside.card;
                // A branch of this Mac's in green, as Design draws it (round 72 A1); a remote's faint.
                if b.kind == RefKind::Local {
                    glyph = theme::added();
                }
                let name = match (b.kind, flat) {
                    (RefKind::Remote, false) => {
                        b.name.split_once('/').map_or(b.name.as_str(), |(_, n)| n)
                    }
                    _ => b.name.as_str(),
                };
                let fact = h.roots.facts.get(&b.refname);
                let line1 = div()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    // A key in it is plain here: the name beside the list has it as a link (Design round 89, A1).
                    .child(
                        hover::name(
                            SharedString::from(format!("branch-name-{ix}")),
                            name.to_owned(),
                        )
                        .min_w_0()
                        .flex_shrink(1.)
                        .font_family(theme::code_font())
                        .when(b.kind == RefKind::Local, |s| {
                            s.font_weight(FontWeight::MEDIUM)
                        })
                        .when(b.kind == RefKind::Remote, |s| s.text_color(theme::muted())),
                    )
                    // HEAD beside the name.
                    .children((b.is_head && room.third()).then(|| {
                        div()
                            .flex_none()
                            .h(px(18.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .rounded(px(tokens::RADIUS_XS))
                            .border_1()
                            .border_color(theme::border())
                            .text_size(px(tokens::FONT_SIZE_CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::body())
                            .child("HEAD")
                    }))
                    .child(div().flex_1())
                    .children(
                        beside
                            .part
                            .filter(|_| room.third())
                            .map(|(done, total)| progress_badge(done, total)),
                    )
                    .children((room.third() && beside.reviewed).then(|| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .text_size(px(11.))
                            .text_color(theme::added())
                            .child(
                                icons::icon("check")
                                    .size(px(11.))
                                    .text_color(theme::added()),
                            )
                            .child("viewed")
                    }))
                    .children(fact.filter(|_| room.second()).map(|f| {
                        format::time_cell(f.time)
                            .text_size(px(tokens::FONT_SIZE_SMALL))
                            .text_color(theme::muted())
                    }))
                    .into_any_element();
                // The second line: checked out, how far it is, or in step with what it is counted against; at its end
                // its request's number.
                let mut parts: Vec<AnyElement> = Vec::new();
                let mut end: Vec<AnyElement> = Vec::new();
                let merged = h.is_merged(ix);
                let request = match merged {
                    true => h.merged_by(ix),
                    false => beside.request.as_ref().map(|(iid, _)| *iid),
                };
                let against = fact
                    .and_then(crate::roots::Fact::counted)
                    .filter(|_| !merged);
                if merged {
                    let into = fact.and_then(|f| f.against.as_ref()).map(|a| a.0.as_str());
                    parts.push(
                        div()
                            .child(format!("Merged into {}", into.unwrap_or("the main line")))
                            .into_any_element(),
                    );
                }
                match against {
                    // The branch alone here and its upstream's (Design round 89, A2), or another one no commit apart.
                    Some((up, 0, 0)) if !b.is_head || alone => {
                        parts.push(in_sync(ix, &b.name, up).into_any_element())
                    }
                    _ if b.is_head => parts.push(div().child("Checked out").into_any_element()),
                    _ => {}
                }
                if let Some((_, ahead, behind)) = against.filter(|a| (a.1, a.2) != (0, 0)) {
                    parts.push(
                        div()
                            .child(format!("↑{ahead} ↓{behind}"))
                            .into_any_element(),
                    );
                }
                if let Some(iid) = request.filter(|_| room.second()) {
                    let (acts, menu) = (acts.clone(), acts.clone());
                    end.push(
                        div()
                            .id(SharedString::from(format!("branch-mr-{ix}")))
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                move |e: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    menu(
                                        Act::RequestMenu {
                                            iid,
                                            at: e.position,
                                        },
                                        cx,
                                    )
                                },
                            )
                            .link_mark(format!("branch-card-request-{iid}"), marked::request(iid))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_color(theme::area(theme::Area::Requests))
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .child(
                                icons::icon(if merged { "merge" } else { "pull-request" })
                                    .size(px(12.))
                                    .text_color(theme::area(theme::Area::Requests)),
                            )
                            .child(words::number(iid))
                            .on_click(move |e: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                // ⌘/Ctrl-click: the request in the browser.
                                acts(
                                    if e.modifiers().secondary() {
                                        Act::ShowRequestOnWeb(iid)
                                    } else {
                                        Act::ShowRequest(iid)
                                    },
                                    cx,
                                )
                            })
                            .into_any_element(),
                    );
                }
                let line2 = (!parts.is_empty() || !end.is_empty()).then(|| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .children(parts)
                        .child(div().flex_1())
                        .children(end)
                        .into_any_element()
                });
                (
                    SharedString::from(format!("branch-row-{ix}")),
                    "branch",
                    line1,
                    line2,
                )
            }
        };
    // The working tree has no card: its tooltip names its files.
    let tree_tip = (row == BranchRow::WorkingTree).then(|| {
        let mut tip = vec![if look.changes == 0 {
            "Clean: nothing to commit".to_owned()
        } else {
            format!("{}, not committed", plural(look.changes, "change"))
        }];
        if let Some(files) = h.roots.tree.as_ref().map(|t| &t.1) {
            tip.extend(files.iter().take(12).map(|f| f.path.clone()));
            if files.len() > 12 {
                tip.push(format!("and {} more", files.len() - 12));
            }
        }
        tip.join("\n")
    });
    let (menu, pick) = (acts.clone(), acts.clone());
    // The last of its group stands closer to what follows.
    let last = match row {
        BranchRow::WorkingTree => true,
        BranchRow::Draft(ix) => ix + 1 == h.roots.drafts.len(),
        BranchRow::Branch(_) => alone,
    };
    div()
        .px(px(components::LIST_SIDE))
        .pb(px(if last { 4. } else { components::LIST_ITEM_GAP }))
        .child(
            div()
                .id(id)
                // An item of the list, as the requests' (Design round 72 A1).
                .map(|s| components::list_item(s, picked))
                .flex()
                .items_start()
                .gap(px(8.))
                .cursor_pointer()
                // The keys on it: Design's focus ring inside its edge, until the pointer moves.
                .when(
                    picked && artoo_ui_kit::focus::ringed(artoo_ui_kit::focus::LIST),
                    artoo_ui_kit::components::focus_ring,
                )
                .child(
                    icons::icon(icon)
                        .flex_none()
                        .mt(px(if row == BranchRow::WorkingTree {
                            4.
                        } else {
                            3.
                        }))
                        .size(px(14.))
                        .text_color(glyph),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(line1)
                        .children(line2.map(|l| {
                            div()
                                .h(px(18.))
                                .line_height(px(18.))
                                .text_size(px(tokens::FONT_SIZE_SMALL))
                                .text_color(theme::muted())
                                .child(l)
                        })),
                )
                .when_some(card, |s, card| s.card(card))
                .when_some(tree_tip, |s, tip| s.row_tip(picked, tip))
                .when_some(
                    match row {
                        BranchRow::Branch(ix) => Some(ix),
                        BranchRow::WorkingTree | BranchRow::Draft(_) => None,
                    },
                    |s, ix| {
                        s.on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                            menu(
                                Act::BranchMenu {
                                    ix,
                                    at: event.position,
                                },
                                cx,
                            )
                        })
                    },
                )
                .on_click(move |event: &ClickEvent, _, cx| {
                    let clicks = event.click_count();
                    pick(Act::PickRow { row, clicks }, cx)
                }),
        )
}

/// Branch `name` in step with `up`, what it is counted against: `In sync with origin` for its own upstream.
fn in_sync(ix: usize, name: &str, up: &str) -> gpui::Stateful<Div> {
    let with = (up
        .strip_suffix(name)
        .and_then(|remote| remote.strip_suffix('/')))
    .unwrap_or(up);
    div()
        .id(SharedString::from(format!("branch-synced-{ix}")))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(
            icons::icon("circle-check")
                .size(px(12.))
                .text_color(theme::added()),
        )
        .child(format!("In sync with {with}"))
        .tip(format!("Up to date with {up}"))
}

/// The working tree picked, its `changes`: what is not committed, read only, and the way to its diff.
fn tree_preview(h: &History, changes: usize, editor: Option<&str>, acts: &Acts) -> Div {
    let head = h
        .branches
        .iter()
        .find(|b| b.is_head)
        .map(|b| b.name.clone());
    let files = h
        .roots
        .tree
        .as_ref()
        .map(|t| t.1.clone())
        .unwrap_or_default();
    let props = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(
            icons::icon("files")
                .size(px(15.))
                .text_color(theme::muted()),
        )
        .child("Working tree")
        .children(head.map(|n| {
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .font_family(theme::code_font())
                .child(
                    icons::icon("branch")
                        .size(px(13.))
                        .text_color(theme::muted()),
                )
                .child(n)
        }))
        .child(
            div()
                .id("tree-read-only")
                .child(icons::icon("lock").size(px(14.)).text_color(theme::faint()))
                .tip("Read only · commit in your editor or terminal"),
        );
    let title = div()
        .text_size(px(19.))
        .line_height(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(if changes == 0 {
            "Nothing to commit".to_owned()
        } else {
            format!("{} not committed", plural(changes, "change"))
        });
    let list = (!files.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .py(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme::island_border())
            .bg(theme::card())
            .children(files.into_iter().take(40).map(|f| {
                let (letter, color) = change_letter(f.change);
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .h(px(28.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .w(px(14.))
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color)
                            .child(letter),
                    )
                    .child(
                        hover::path(SharedString::from(format!("wt-file-{}", f.path)), f.path)
                            .flex_1(),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(11.))
                            .child(
                                div()
                                    .text_color(theme::added())
                                    .child(format!("+{}", f.added)),
                            )
                            .child(
                                div()
                                    .text_color(theme::removed())
                                    .child(format!("−{}", f.removed)),
                            ),
                    )
            }))
    });
    let acts = acts.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(24.))
        .pb(px(20.))
        .max_w(px(820.))
        .child(preview_head(props))
        .child(title)
        .children(list)
        .children((changes > 0).then(|| {
            let open = acts.clone();
            div()
                .flex()
                .gap(px(10.))
                .child(primary_button("tree-open", "Open the diff", "↵").on_click(
                    move |_: &ClickEvent, _, cx| open(Act::OpenRow(BranchRow::WorkingTree), cx),
                ))
                .children(editor.map(|name| {
                    outline_button(&format!("Open in {name}"))
                        .id("tree-editor")
                        .on_click(move |_: &ClickEvent, _, cx| acts(Act::OpenInEditor, cx))
                }))
        }))
}

/// Branch `ix` picked: its last commit, how far it is from the main line, its `request`, Open.
fn branch_preview(
    h: &History,
    ix: usize,
    request: Option<(u64, String)>,
    naming: Option<&NameField>,
    acts: &Acts,
) -> AnyElement {
    let Some(b) = h.branches.get(ix) else {
        return div().into_any_element();
    };
    let fact = h.roots.facts.get(&b.refname);
    let local = b.kind == RefKind::Local;
    let ink = if local {
        theme::added()
    } else {
        theme::muted()
    };
    let props = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icons::icon("branch").size(px(13.)).text_color(ink))
                .child(match b.kind {
                    RefKind::Local => "Local branch",
                    RefKind::Remote => "Remote branch",
                    RefKind::Request => "A merge request's head",
                })
                .when(b.kind == RefKind::Local && b.is_head, |s| {
                    s.child("·").child("checked out")
                }),
        )
        // Its name copied, its menu (Design round 72 A1).
        .child(div().flex_1())
        .child({
            let name = b.name.clone();
            components::icon_button("branch-copy", "copy", components::Size::Bar)
                .tip("Copy branch name")
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(name.clone()))
                })
        })
        .child({
            let acts = acts.clone();
            components::icon_button("branch-more", "ellipsis", components::Size::Bar)
                .tip("More")
                .on_click(move |e: &ClickEvent, _, cx| {
                    acts(
                        Act::BranchMenu {
                            ix,
                            at: e.position(),
                        },
                        cx,
                    )
                })
        });
    // Its glyph in a tile of its colour, then its name (round 72 A1).
    let title = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .flex_none()
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_MD))
                .bg(if local {
                    theme::tint(theme::T::Success, 12)
                } else {
                    theme::hover()
                })
                .child(icons::icon("branch").size(px(17.)).text_color(ink)),
        )
        .child(
            div()
                .min_w_0()
                .text_size(px(20.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .font_family(theme::code_font())
                .child(crate::key::title("branch-preview-name", b.name.clone())),
        );
    // Its facts as labelled rows, a hairline under each.
    // A value of several lines keeps its label by its first (a commit's whole message).
    let fact_row = |label: &'static str, value: AnyElement| {
        div()
            .min_h(px(40.))
            .py(px(8.))
            .flex()
            .items_start()
            .border_b_1()
            .border_color(theme::island_border())
            .child(
                div()
                    .w(px(120.))
                    .h(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .text_size(px(tokens::FONT_SIZE_BODY))
                    .text_color(theme::faint())
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .text_color(theme::body())
                    .child(value),
            )
    };
    let mut rows: Vec<Div> = Vec::new();
    if let Some((upstream, ahead, behind)) = fact.and_then(|f| f.tracks.as_ref()) {
        let said = match (*ahead, *behind) {
            (0, 0) => "up to date".to_owned(),
            (ahead, 0) => format!("{ahead} ahead"),
            (0, behind) => format!("{behind} behind"),
            (ahead, behind) => format!("{ahead} ahead, {behind} behind"),
        };
        rows.push(fact_row(
            "Tracks",
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(hover::ref_chip("branch-tracks", None, upstream.clone(), false).min_w_0())
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(said),
                )
                .into_any_element(),
        ));
    }
    // The tip's code, who and when on its first line, then its whole message on the lines under it: a fact that
    // seldom changes, read whole, never cut (the owner, 2026-12-22).
    if let Some(f) = fact {
        // Its title first, then who, its code and when, the rest of its message under them (Design round 96, A6).
        let message = match f.message.is_empty() {
            true => artoo_core::emoji::shown(&f.summary),
            false => artoo_core::emoji::shown(&f.message),
        };
        let (title, body) = message.split_once('\n').unwrap_or((&message, ""));
        let small = || {
            div()
                .flex_none()
                .text_size(px(12.))
                .text_color(theme::muted())
        };
        rows.push(fact_row(
            "Last commit",
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .line_height(px(20.))
                        .text_color(theme::text())
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(discussion::avatar(&f.author, false, 16.))
                        .child(small().child(f.author.clone()))
                        .child(
                            small()
                                .font_family(theme::code_font())
                                .child(format::short(b.tip)),
                        )
                        .child(small().child(format::short_ago(f.time))),
                )
                .children((!body.trim().is_empty()).then(|| {
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .line_height(px(19.))
                        .text_color(theme::muted())
                        .children(
                            (body.trim().lines()).map(|l| div().min_h(px(19.)).child(l.to_owned())),
                        )
                }))
                .into_any_element(),
        ));
    }
    // A branch's commits: how far it is from the main line (Design round 89, A1); the main line's, how many there are
    // (round 72, A1: "128 · the default branch").
    if let Some((main, ahead, behind)) = fact.and_then(|f| f.against.as_ref()) {
        let said = match (*ahead, *behind) {
            (0, 0) => format!("None ahead of {main}"),
            (ahead, 0) => format!("{ahead} ahead of {main}"),
            (ahead, behind) => format!("{ahead} ahead of {main}, {behind} behind"),
        };
        rows.push(fact_row("Commits", said.into_any_element()));
    } else if let Some(n) = fact.and_then(|f| f.commits) {
        rows.push(fact_row(
            "Commits",
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(if n >= 100_000 {
                    "100,000+".to_owned()
                } else {
                    grouped(n)
                })
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child("the default branch"),
                )
                .into_any_element(),
        ));
    }
    let open = acts.clone();
    let mut actions: Vec<AnyElement> = vec![
        primary_button("branch-open", "Open", "↵")
            .on_click(move |_: &ClickEvent, _, cx| open(Act::OpenRow(BranchRow::Branch(ix)), cx))
            .into_any_element(),
    ];
    // A new branch from its tip, named where it stands (Design round 72 A1).
    let typing = naming.and(h.roots.naming.as_ref()).filter(|n| n.from == ix);
    if let Some(field) = naming.filter(|_| typing.is_none() && b.kind != RefKind::Request) {
        let (this, frame) = (field.this.clone(), field.frame.clone());
        actions.push(
            components::button_with(
                "branch-new",
                components::Kind::Outlined,
                components::Size::Bar,
                Some("plus"),
                "New branch from here",
            )
            .on_click(move |_: &ClickEvent, _, cx| {
                this.update(cx, |h, cx| {
                    h.start_naming(ix);
                    cx.notify();
                })
                .ok();
                frame.take_keyboard(crate::roots::NAME_INPUT, cx);
            })
            .into_any_element(),
        );
    }
    let name_field = naming.zip(typing).map(|(field, n)| {
        let input = components::field_frame("branch-name", field.active, artoo_ui_kit::height::ROW)
            .flex_1()
            .min_w_0()
            .child(
                icons::icon("branch")
                    .flex_none()
                    .size(px(14.))
                    .text_color(theme::faint()),
            )
            .child(n.area.field_of(
                &n.text,
                field.active,
                "Its name",
                false,
                |h: &mut History| h.roots.naming.as_mut().map(|n| &mut n.area),
                field.this.clone(),
            ));
        let (make, stop, frame) = (field.this.clone(), field.this.clone(), field.frame.clone());
        let ready = !n.text.trim().is_empty() && n.said.is_none();
        div()
            .mt(px(6.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(format!("New branch from {}", b.name)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(artoo_shell_api::input_box(
                        input,
                        crate::roots::NAME_INPUT,
                        field.frame,
                    ))
                    .child(
                        components::button_with(
                            "branch-name-create",
                            components::Kind::Primary,
                            components::Size::Bar,
                            None,
                            "Create",
                        )
                        .map(|s| match ready {
                            true => s.on_click(move |_: &ClickEvent, _, cx| {
                                make.update(cx, |h, cx| h.create_named(cx)).ok();
                            }),
                            false => components::off(s),
                        }),
                    )
                    .child(
                        components::button_with(
                            "branch-name-cancel",
                            components::Kind::Outlined,
                            components::Size::Bar,
                            None,
                            "Cancel",
                        )
                        .on_click(move |_: &ClickEvent, _, cx| {
                            stop.update(cx, |h, cx| {
                                h.roots.naming = None;
                                cx.notify();
                            })
                            .ok();
                            frame.leave_keyboard(crate::roots::NAME_INPUT, cx);
                        }),
                    ),
            )
            .children(n.said.clone().map(components::mistake))
    });
    if let Some((iid, _)) = &request {
        let (iid, acts, menu) = (*iid, acts.clone(), acts.clone());
        actions.push(
            div()
                .id("branch-request")
                .link_mark("branch-request", marked::request(iid))
                .child(outline_button(&format!("{} →", words::number(iid))))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    move |e: &gpui::MouseDownEvent, _, cx| {
                        menu(
                            Act::RequestMenu {
                                iid,
                                at: e.position,
                            },
                            cx,
                        )
                    },
                )
                .on_click(move |e: &ClickEvent, _, cx| {
                    // ⌘/Ctrl-click: the request in the browser.
                    acts(
                        if e.modifiers().secondary() {
                            Act::ShowRequestOnWeb(iid)
                        } else {
                            Act::ShowRequest(iid)
                        },
                        cx,
                    )
                })
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(24.))
        .pb(px(20.))
        .max_w(px(820.))
        .child(preview_head(props))
        .child(title)
        .child(
            div()
                .flex()
                .flex_col()
                .pt(px(7.))
                .border_t_1()
                .border_color(theme::island_border())
                .children(rows),
        )
        .child(
            div()
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .children(actions),
        )
        .children(name_field)
        .into_any_element()
}

/// A preview's first row as a bar as tall as the list's head, on its line, its rule going on from the list's
/// (Design round 72 A2); the text keeps the preview's 24 on the left.
fn preview_head(row: Div) -> Div {
    row.flex_none()
        .h(px(44.))
        .mx(px(-24.))
        .mb(px(6.))
        .pl(px(24.))
        .pr(px(14.))
        .border_b_1()
        .border_color(theme::island_border())
}

/// A kept draft picked (#222): what it holds, a way back into its form and a way to discard it.
fn draft_preview(h: &History, ix: usize, acts: &Acts) -> AnyElement {
    let Some(d) = h.roots.drafts.get(ix) else {
        return div().into_any_element();
    };
    let props = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(
            icons::icon("pull-request")
                .size(px(15.))
                .text_color(theme::muted()),
        )
        .child("New merge request")
        .child(div().flex_1())
        .child(
            div()
                .text_color(theme::faint())
                .child(format!("kept on this Mac {}", format::ago(d.saved))),
        );
    let title = div()
        .text_size(px(19.))
        .line_height(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(if d.title.trim().is_empty() {
            "No title yet".to_owned()
        } else {
            d.title.clone()
        });
    let pair = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .font_family(theme::code_font())
        .text_color(theme::muted())
        .child(icons::icon("branch").size(px(13.)))
        .child(format!("{} → {}", d.source, d.target));
    let mut held: Vec<String> = Vec::new();
    if !d.description.trim().is_empty() {
        held.push("description".to_owned());
    }
    if !d.reviewers.is_empty() {
        held.push(plural(d.reviewers.len(), "reviewer"));
    }
    if !d.labels.is_empty() {
        held.push(plural(d.labels.len(), "label"));
    }
    let gone = !h.branches.iter().any(|b| {
        b.kind != RefKind::Request
            && (b.name == d.source
                || (b.kind == RefKind::Remote
                    && b.name.split_once('/').is_some_and(|(_, s)| s == d.source)))
    });
    let (open, delete) = (acts.clone(), acts.clone());
    let actions = div()
        .flex()
        .items_center()
        .gap(px(10.))
        // A gone branch's draft has nothing to open: its note says why.
        .children((!gone).then(|| {
            primary_button("draft-open", "Open", "↵")
                .on_click(move |_: &ClickEvent, _, cx| open(Act::OpenRow(BranchRow::Draft(ix)), cx))
        }))
        .child(
            div()
                .id("draft-delete")
                .child(danger_button("Delete the draft"))
                .tip("Delete the draft  ⌫")
                .on_click(move |_: &ClickEvent, _, cx| delete(Act::DeleteDraft(ix), cx)),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(24.))
        .pb(px(20.))
        .max_w(px(820.))
        .child(preview_head(props))
        .child(title)
        .child(pair)
        .when(!held.is_empty(), |s| {
            s.child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(format!("Holds {}.", held.join(", "))),
            )
        })
        .when(gone, |s| {
            s.child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(format!("The branch {} is not here any more.", d.source)),
            )
        })
        .child(actions)
        .into_any_element()
}

/// A remote's fold head, the kit's `fold_head` with a chevron of its own that turns (`lead`).
fn group_band(lead: impl IntoElement, name: String, count: Option<String>) -> Div {
    div().px(px(components::LIST_SIDE)).child(
        div()
            .h(px(34.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(lead)
            .child(
                hover::cut(SharedString::from(format!("group-{name}")), name)
                    .min_w_0()
                    .text_size(px(tokens::FONT_SIZE_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::body()),
            )
            .children(count.map(|n| {
                div()
                    .flex_none()
                    .text_size(px(tokens::FONT_SIZE_SMALL))
                    .text_color(theme::faint())
                    .child(n)
            })),
    )
}

fn change_letter(change: ChangeKind) -> (&'static str, Rgba) {
    match change {
        ChangeKind::Added => ("A", theme::added()),
        ChangeKind::Deleted => ("D", theme::removed()),
        ChangeKind::Modified => ("M", theme::accent()),
        ChangeKind::Renamed => ("R", theme::renamed()),
        ChangeKind::Copied => ("C", theme::renamed()),
        ChangeKind::TypeChanged => ("T", theme::warning()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artoo_core::git::BranchRef;
    use git2::Oid;

    fn history(local: usize, remote: usize) -> History {
        let branch = |name: String, kind| BranchRef {
            refname: format!("refs/{name}"),
            name,
            kind,
            tip: Oid::ZERO_SHA1,
            time: 0,
            is_head: false,
        };
        History {
            branches: std::sync::Arc::new(
                (0..local)
                    .map(|i| branch(format!("local-{i}"), RefKind::Local))
                    .chain(
                        (0..remote).map(|i| branch(format!("origin/remote-{i}"), RefKind::Remote)),
                    )
                    .collect(),
            ),
            ..History::default()
        }
    }

    #[test]
    fn a_count_is_parted_by_thousands() {
        assert_eq!(super::grouped(128), "128");
        assert_eq!(super::grouped(12480), "12,480");
        assert_eq!(super::grouped(1_000_000), "1,000,000");
    }

    #[test]
    fn a_shut_group_leaves_its_rows_out_of_the_list_and_the_keys() {
        let mut h = history(3, 0);
        h.roots.shut_remotes.insert(super::LOCAL.to_owned());
        let items = items(&h, &h.rows(""), "");
        // Working tree (its head, a row), Local (its head alone), the tail.
        assert_eq!(items.len(), 2 + 1 + 1);
        assert_eq!(h.rows(""), [BranchRow::WorkingTree]);
        h.roots.shut_remotes.insert(super::TREE.to_owned());
        assert!(h.rows("").is_empty());
    }

    #[test]
    fn two_thousand_branches_are_lines_made_once_and_none_of_them_is_drawn_here() {
        let mut h = history(200, 1800);
        let items = items(&h, &h.rows(""), "");
        // Local: Working tree (its head, a row), Local (its head, 200), the tail.
        assert_eq!(items.len(), 2 + 1 + 200 + 1);
        assert_eq!(items.last(), Some(&Item::Tail));
        // Remote: origin (header, 1800), the tail; folded, its header alone.
        h.roots.tab = artoo_branches_api::BranchTab::Remote;
        assert_eq!(super::items(&h, &h.rows(""), "").len(), 1 + 1800 + 1);
        h.roots.shut_remotes.insert("origin".to_owned());
        assert_eq!(super::items(&h, &h.rows(""), "").len(), 1 + 1);
    }

    #[test]
    fn a_change_splices_only_the_lines_that_differ() {
        let mut h = history(10, 10);
        h.roots.tab = artoo_branches_api::BranchTab::Remote;
        let open = items(&h, &h.rows(""), "");
        h.roots.shut_remotes.insert("origin".to_owned());
        let shut = items(&h, &h.rows(""), "");
        let (old, new) = changed(&shut, &open);
        // The remote's header changes (its chevron), its ten branches come in; the tail stays.
        assert_eq!(old, 0..1);
        assert_eq!(new, 11);
        assert_eq!(changed(&open, &open), (open.len()..open.len(), 0));
    }

    #[test]
    fn each_tab_lists_its_own_branches_and_finds_among_them() {
        let mut h = history(3, 2);
        let names = |h: &History, filter: &str| -> Vec<String> {
            (h.rows(filter).into_iter())
                .filter_map(|r| match r {
                    BranchRow::Branch(ix) => Some(h.branches[ix].name.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(names(&h, ""), ["local-0", "local-1", "local-2"]);
        assert_eq!(names(&h, "remote"), Vec::<String>::new());
        h.roots.tab = artoo_branches_api::BranchTab::Remote;
        assert_eq!(names(&h, ""), ["origin/remote-0", "origin/remote-1"]);
        assert_eq!(names(&h, "local"), Vec::<String>::new());
        assert_eq!(
            h.tab_counts(),
            (artoo_branches_api::BranchTab::Remote, 3, 2)
        );
    }
}
