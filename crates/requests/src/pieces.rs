//! The requests' pieces of the item page (#165 I5c): over it while a request is being written, its header, its
//! switch at the top of the diff's column, and its form in the diff's place; over a request's diff reviewed to its
//! last file, the card of what next. They read the review's diff and the tab's
//! answers to the requests' acts from the tab's services.

use crate::create::{self, CreateLook};
use crate::requests::{Acts, Requests};
use artoo_branches_api::Branches;
use artoo_core::route::{Place, Route};
use artoo_requests_api::{
    RequestCommitRoute, RequestCommitsRoute, RequestRoute, RequestVersionsRoute,
};
use artoo_shell_api::{Frame, Piece, Slot, input_box};
use artoo_ui_kit::island;
use gpui::{Entity, prelude::*};
use std::rc::Rc;

/// The form in the diff's place while a request is written there (`Requests::render_create_form`); the page bar's
/// Changes tab shows the diff again. A press in it gives it the keyboard, one outside takes it away.
pub fn create_form(requests: Entity<Requests>, frame: Rc<dyn Frame>) -> Piece {
    let services = frame.services();
    Piece {
        id: "requests.create-form",
        slot: Slot::Instead,
        draw: Rc::new(move |_, drawing, cx| {
            let github = {
                let rq = requests.read(cx);
                if !rq.create_in_place() || rq.create_shows_changes() {
                    return None;
                }
                rq.creating.as_ref()?.github
            };
            let branches = services.get::<Rc<dyn Branches>>()?.list(cx);
            let acts = services.get::<Acts>()?;
            let look = CreateLook {
                typing: drawing.typing == Some(create::INPUT),
                github,
                base: drawing.web.as_ref().map(|w| w.base.clone()),
                selecting: Some(drawing.selecting.clone()),
                branches: &branches,
            };
            let form = requests.update(cx, |rq, cx| rq.render_create_form(&look, acts, cx));
            let form = input_box(form?, create::INPUT, &frame);
            Some(island().flex_1().min_w_0().child(form).into_any_element())
        }),
    }
}

/// The request a route of the requests' kinds is of.
pub(crate) fn request_of(route: &Route) -> Option<u64> {
    RequestRoute::from_route(route)
        .map(|r| r.number)
        .or_else(|| RequestCommitRoute::from_route(route).map(|r| r.number))
        .or_else(|| RequestCommitsRoute::from_route(route).map(|r| r.number))
        .or_else(|| RequestVersionsRoute::from_route(route).map(|r| r.number))
}
