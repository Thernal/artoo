//! Over the diff, the summary of each agent's notes on the changes shown (#151): a piece of the item page
//! (`Slot::OverDiff`), drawn as a view of its own so it reads the tab's answers through `NotesHost` — the page's
//! branch, how comments are drawn — and the diff shown through the review's handle; an agent's mark is its chats'.

use crate::chats::Chats;
use crate::notes::{AgentNotes, shown_of};
use crate::view::{self, OnNote};
use artoo_review_api::Review;
use artoo_shell_api::{Frame, Piece, Slot};
use artoo_ui_kit::gap;
use gpui::{AnyView, App, Context, Entity, Render, Window, div, prelude::*};
use std::rc::Rc;

/// What the summary asks of the tab, the contract's.
pub use artoo_agents_api::view::NotesHost;

/// The summary in one tab.
struct Summary {
    notes: Entity<AgentNotes>,
    chats: Entity<Chats>,
    frame: Rc<dyn Frame>,
}

/// The summary as a piece over the diff.
pub fn piece(
    notes: Entity<AgentNotes>,
    chats: Entity<Chats>,
    frame: Rc<dyn Frame>,
    cx: &mut App,
) -> Piece {
    let view: AnyView = cx
        .new(|cx| {
            cx.observe(&notes, |_, _, cx| cx.notify()).detach();
            Summary {
                notes,
                chats,
                frame,
            }
        })
        .into();
    Piece {
        id: "agents.summary",
        slot: Slot::OverDiff,
        draw: Rc::new(move |_, _, _| Some(view.clone().into_any_element())),
    }
}

impl Render for Summary {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let services = self.frame.services();
        let (Some(host), Some(review), Some(selecting)) = (
            services.get::<Rc<dyn NotesHost>>(),
            services.get::<Rc<dyn Review>>(),
            self.frame.selecting(cx),
        ) else {
            return div().into_any_element();
        };
        let Some(diff) = review.shown(cx).filter(|_| host.shows_notes(cx)) else {
            return div().into_any_element();
        };
        let (notes, chats) = (self.notes.read(cx), self.chats.read(cx));
        let shown: Vec<_> =
            artoo_agents_api::notes::shown(&notes.all, &shown_of(&diff), host.branch(cx))
                .into_iter()
                .map(|n| (n, chats.agent_mark(&n.agent)))
                .collect();
        let rich = host.rich(cx);
        // Hide and Undo are the tab's: it says so in a toast.
        let on: OnNote = Rc::new(move |event, cx| host.note(event, cx));
        // A new merge request's form stands in the diff's place: the summary folds to a line so the form keeps the top.
        let folded = self.frame.instead_shown(cx);
        view::notes_summary(&shown, rich, selecting, gap(), folded, on, cx)
            .unwrap_or_else(|| div().into_any_element())
    }
}
