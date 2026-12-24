//! A session's discussions (the owner, 2026-11-27: no chat): each comment written for the agent is a discussion of its
//! own, drawn as a request's are in its Discussions window — your words, then each thing the agent said on them, a
//! question with its form open where it waits for you. What needs you comes first, the newest on top (a question it
//! asks, a comment it says it did); then your drafts, which Send all at the foot sends; then what the agent has; the
//! done ones folded at the end. Pure grouping (`grouped`) and the drawing of it (`view`).

use crate::agents::Chat;
use crate::review::{Comment, State};
use artoo_agents_api::comment::{Kind, kind_of};
use artoo_agents_api::view::{Act, AgentsHost};

use artoo_ui_kit::hover::{self, Hover as _};
use artoo_ui_kit::{ROW_RADIUS, format, icons, px, theme};
use gpui::{AnyElement, App, ClickEvent, FontWeight, SharedString, div, prelude::*};
use std::collections::HashSet;
use std::rc::Rc;

/// A group of the session's discussions, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// The agent asked something, or says it did what you asked: yours to answer or to close.
    NeedsYou,
    /// Written, not sent: what Send all sends.
    Drafts,
    /// Sent: the agent has it, or its chat has not taken it yet.
    WithAgent,
    /// Closed by you.
    Done,
}

impl Group {
    pub fn word(self) -> &'static str {
        match self {
            Group::NeedsYou => "Needs you",
            Group::Drafts => "Drafts",
            Group::WithAgent => "Working on",
            Group::Done => "Done",
        }
    }
}

/// When a comment last moved: the agent's last word on it, else when it was sent, else written.
fn last_moved(c: &Comment) -> i64 {
    let sent = c.sent.as_ref().map_or(0, |s| s.at);
    c.replies
        .iter()
        .map(|r| r.at)
        .chain([sent, c.written])
        .max()
        .unwrap_or(0)
}

/// The session's comments by group, each group in the order it is drawn, the empty ones left out: what needs you the
/// newest first, the drafts as written, what the agent has the newest first, the done ones the newest first. A sent
/// comment is the session's when it went to it, or to no chat in particular; a draft when it goes to it (its branch).
pub fn grouped<'a>(
    comments: &'a [Comment],
    chat: &Chat,
    chats: &[Chat],
    alive: &dyn Fn(&str) -> bool,
) -> Vec<(Group, Vec<&'a Comment>)> {
    let ours = |c: &&Comment| {
        !c.archived
            && c.sent
                .as_ref()
                .is_some_and(|s| s.session.is_empty() || s.session == chat.session)
    };
    let mut needs: Vec<&Comment> = Vec::new();
    let mut with: Vec<&Comment> = Vec::new();
    let mut done: Vec<&Comment> = Vec::new();
    for c in comments.iter().filter(ours) {
        match kind_of(c, alive) {
            Kind::Asks | Kind::Addressed => needs.push(c),
            Kind::Sent | Kind::Working | Kind::Waiting => with.push(c),
            Kind::Resolved => done.push(c),
            Kind::Draft => {}
        }
    }
    for list in [&mut needs, &mut with, &mut done] {
        list.sort_by_key(|c| std::cmp::Reverse(last_moved(c)));
    }
    let drafts = crate::sessions::drafts_of(comments, chat, chats);
    // Design round 75: what needs you, what the agent works on, your drafts, what is done.
    [
        (Group::NeedsYou, needs),
        (Group::WithAgent, with),
        (Group::Drafts, drafts),
        (Group::Done, done),
    ]
    .into_iter()
    .filter(|(_, list)| !list.is_empty())
    .collect()
}

/// What the discussions are drawn with that the window knows.
pub struct Look {
    /// The agent's name (`Claude Code`).
    pub agent: String,
    pub host: Option<Rc<dyn AgentsHost>>,
    pub session: String,
    /// The groups folded (Done starts folded: the window keeps which are flipped).
    pub folded: HashSet<Group>,
    /// A group's heading clicked.
    pub fold: OnGroup,
    /// What the window does itself to a comment: closed, opened again, taken back.
    pub own: OnOwn,
}

/// What a group's heading does when clicked.
pub type OnGroup = Rc<dyn Fn(Group, &mut App)>;
/// What the window does to a comment itself.
pub type OnOwn = Rc<dyn Fn(Own, &mut App)>;

/// What the window does to a comment itself, not the tab.
#[derive(Clone, Copy, Debug)]
pub enum Own {
    /// You agree it is done.
    Close(u64),
    /// Sent and not taken yet: a draft again.
    TakeBack(u64),
}

impl Look {
    /// The agent's short name: `Claude`.
    fn short(&self) -> &str {
        self.agent.trim_end_matches(" Code")
    }

    fn act(&self, act: Act, cx: &mut App) {
        if let Some(host) = &self.host {
            host.act(act, cx);
        }
    }
}

/// The groups drawn: each a heading that folds it (its chevron at the row's far end) over its cards.
pub fn view(groups: &[(Group, Vec<&Comment>)], look: &Rc<Look>, cx: &App) -> Vec<AnyElement> {
    let mut out = Vec::new();
    for (group, list) in groups {
        let open = !look.folded.contains(group);
        // Each keeps its own height: the scrolling column shrank them to fit as a group opened (the owner,
        // 2026-12-03: Done's heading changed size as it folded and opened).
        let whole = |e: AnyElement| div().flex_none().child(e).into_any_element();
        out.push(whole(heading(*group, list, open, look)));
        if open {
            out.extend(list.iter().map(|c| whole(card(c, *group, look, cx))));
        }
    }
    out
}

/// A group's heading (Design round 75): the chevron first, its word and count; Needs you's Done all at the far end,
/// closing what the agent says it did (a question stays until answered). The whole row folds it, lit under the
/// pointer.
fn heading(group: Group, list: &[&Comment], open: bool, look: &Rc<Look>) -> AnyElement {
    let fold = look.fold.clone();
    let did: Vec<u64> = list
        .iter()
        .filter(|c| c.state == State::Addressed)
        .map(|c| c.id)
        .collect();
    let own = look.own.clone();
    div()
        .id(SharedString::from(format!("agents-group-{}", group.word())))
        .mx(px(8.))
        .mt(px(6.))
        .mb(px(4.))
        .h(px(28.))
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .hover(|d| d.bg(theme::hover()))
        .child(
            icons::icon(if open {
                "chevron-down"
            } else {
                "chevron-right"
            })
            .size(px(14.))
            .text_color(theme::muted()),
        )
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(group.word()),
        )
        .child(artoo_ui_kit::components::count(list.len().to_string()))
        .child(div().flex_1())
        .children((group == Group::NeedsYou && !did.is_empty()).then(|| {
            artoo_ui_kit::components::button_with(
                "agents-done-all",
                // Words are outlined, never bare (the owner, 2026-12-20).
                artoo_ui_kit::components::Kind::Outlined,
                artoo_ui_kit::components::Size::Inner,
                Some("check-check"),
                "Done all",
            )
            .tip("Close what it says it did; a question stays until answered")
            .on_click(move |_: &ClickEvent, _, cx| {
                cx.stop_propagation();
                for id in &did {
                    own(Own::Close(*id), cx);
                }
            })
        }))
        .tip(if open {
            format!("Fold {}", group.word())
        } else {
            format!("Show {}", group.word())
        })
        .on_click(move |_: &ClickEvent, _, cx| fold(group, cx))
        .into_any_element()
}

/// One discussion: where it was written, the whole row a way there, over its thread, the card the tab draws under its
/// line (the owner, 2026-12-24: one comment everywhere); under it where it stands with the agent.
fn card(c: &Comment, group: Group, look: &Rc<Look>, cx: &App) -> AnyElement {
    let id = c.id;
    let request = crate::talk::request_of(c, look.host.as_ref(), cx);
    let place = crate::talk::place(c, request);
    let (show, menu) = (look.clone(), look.clone());
    div()
        .id(("agent-thread", id as usize))
        .on_mouse_down(
            gpui::MouseButton::Right,
            move |e: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                menu.act(Act::Menu(id, e.position), cx)
            },
        )
        .mx(px(8.))
        .mb(px(8.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            // Where it is, the whole row a way to its line.
            div()
                .id(("agent-thread-place", id as usize))
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(4.))
                .cursor_pointer()
                .text_color(theme::faint())
                .hover(|d| d.text_color(theme::text()))
                .child(if c.path.is_empty() {
                    icons::icon(if c.is_general() && c.by.is_some() {
                        "branch"
                    } else if c.thread.is_some() || request.is_some() {
                        "pull-request"
                    } else {
                        "file"
                    })
                    .flex_none()
                    .size(px(12.))
                    .text_color(theme::faint())
                    .into_any_element()
                } else {
                    icons::file_icon(&c.path, 12.)
                })
                .child(
                    hover::cut(("agent-thread-where", id as usize), place)
                        .flex_1()
                        .min_w_0()
                        .font_family(theme::code_font())
                        .text_size(px(11.)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child(format::short_ago(last_moved(c))),
                )
                .tip("Go to where it was written")
                .on_click(move |_: &ClickEvent, _, cx| show.act(Act::Show(id), cx)),
        )
        .children(look.host.as_ref().and_then(|host| host.thread(id, cx)))
        .children(foot(c, group, look, cx.reduce_motion()))
        .into_any_element()
}

/// A small framed button of a card's foot: a glyph and its words.
fn small(
    id: (&'static str, u64),
    glyph: &'static str,
    label: &'static str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id((id.0, id.1 as usize))
        .h(px(artoo_ui_kit::height::ROW))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ROW_RADIUS))
        .border_1()
        .border_color(theme::island_border())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|d| d.bg(theme::hover()))
        .child(icons::icon(glyph).size(px(13.)).text_color(theme::muted()))
        .child(label)
}

/// An agent at work on a thread (The Design's 210): its mark — the bot on a square in its name's hue —, its name, a
/// ring turning once a second (`still` where motion is reduced, a snapshot's too), `working`.
fn working(agent: &str, id: u64, still: bool) -> gpui::Div {
    let (hue, _) = theme::identity(agent);
    let ring = icons::icon("loader")
        .size(px(12.))
        .text_color(theme::accent());
    let ring = match still {
        true => ring.into_any_element(),
        false => gpui::AnimationExt::with_animation(
            ring,
            ("agent-thread-spin", id as usize),
            gpui::Animation::new(std::time::Duration::from_secs(1)).repeat(),
            |ring, t| {
                ring.with_transformation(gpui::Transformation::rotate(gpui::radians(
                    t * std::f32::consts::TAU,
                )))
            },
        )
        .into_any_element(),
    };
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(px(12.5))
        .child(artoo_ui_kit::monogram::monogram_glyph("bot", hue, 20.))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(agent.to_owned()),
        )
        .child(ring)
        .child(div().text_color(theme::quiet()).child("working"))
}

/// Under a card the agent has: that it works on it; take back what it has not taken, send again what a gone chat never
/// took.
fn foot(c: &Comment, group: Group, look: &Rc<Look>, still: bool) -> Option<AnyElement> {
    let id = c.id;
    let row = || div().flex().items_center().gap(px(6.));
    let alive = c.sent.as_ref().is_some_and(|s| s.delivered);
    match group {
        Group::WithAgent => {
            let gone = !alive
                && c.sent
                    .as_ref()
                    .is_some_and(|s| !s.session.is_empty() && s.session != look.session);
            let (back, again) = (look.own.clone(), look.clone());
            // At work, as The Design's 210 says it: the agent's mark and name, a turning ring, `working`; not taken
            // yet, in words.
            let said = match alive {
                true => working(&look.agent, id, still).into_any_element(),
                false => div()
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(format!("Not taken by {} yet", look.short()))
                    .into_any_element(),
            };
            Some(
                row()
                    .child(div().flex_1().min_w_0().child(said))
                    .children((!alive).then(|| {
                        small(("agent-thread-back", id), "undo", "Take back")
                            .tip("Back to your drafts")
                            .on_click(move |_: &ClickEvent, _, cx| back(Own::TakeBack(id), cx))
                    }))
                    .children(gone.then(|| {
                        small(("agent-thread-again", id), "send", "Send again")
                            .on_click(move |_: &ClickEvent, _, cx| again.act(Act::Resend(id), cx))
                    }))
                    .into_any_element(),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::{Form, Reply};
    use artoo_agents_api::comment::Sent;

    fn chat() -> Chat {
        Chat {
            session: "s1".to_owned(),
            ..Default::default()
        }
    }

    fn sent(id: u64, at: i64) -> Comment {
        Comment {
            id,
            state: State::Sent,
            written: at - 10,
            sent: Some(Sent {
                session: "s1".to_owned(),
                delivered: true,
                at,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn asked(mut c: Comment, at: i64) -> Comment {
        c.replies.push(Reply {
            uid: format!("r{}", c.id),
            body: "Which?".to_owned(),
            form: Some(Form::default()),
            at,
            answered: None,
        });
        c
    }

    #[test]
    fn what_needs_you_comes_first_the_latest_answer_on_top() {
        let mut done = sent(4, 50);
        done.state = State::Addressed;
        let comments = vec![
            asked(sent(1, 10), 20),
            sent(2, 30),
            asked(sent(3, 40), 90),
            done,
            Comment {
                id: 5,
                ..Default::default()
            },
        ];
        let groups = grouped(&comments, &chat(), &[], &|_| true);
        let order: Vec<(Group, Vec<u64>)> = groups
            .iter()
            .map(|(g, l)| (*g, l.iter().map(|c| c.id).collect()))
            .collect();
        assert_eq!(
            order,
            vec![
                (Group::NeedsYou, vec![3, 4, 1]),
                (Group::WithAgent, vec![2]),
                (Group::Drafts, vec![5]),
            ]
        );
    }

    #[test]
    fn another_sessions_comments_are_not_listed() {
        let mut other = sent(1, 10);
        other.sent.as_mut().unwrap().session = "s2".to_owned();
        let all = [other];
        let groups = grouped(&all, &chat(), &[], &|_| true);
        assert!(groups.is_empty());
    }
}
