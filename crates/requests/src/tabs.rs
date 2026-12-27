//! A merge request's Overview and Commits (#73), a view the tab puts under the request's bar while one of them is
//! its section on screen: Overview the requests' (`page`) with its facts from the branches' and the review's
//! contracts, Commits the request's line over the branch's commits, each with the version it came with
//! (`artoo_branches_api::Branches::commits_page`). Skeleton rows until the request is the one loaded.

use crate::page::{Facts, OverviewLook};
use crate::requests::{Act, Acts, Requests};
use artoo_branches_api::Branches;
use artoo_hosts_api::Mr;
use artoo_review_api::Review;
use artoo_review_api::diff::Header;
use artoo_shell_api::Frame;
use artoo_ui_kit::controls::skeleton;
use artoo_ui_kit::markdown;
use artoo_ui_kit::{island, px};
use gpui::{AnyElement, App, Context, Entity, Render, Window, div, prelude::*};
use std::rc::{Rc, Weak};

/// The request's Overview or Commits in one tab.
pub struct Tabs {
    requests: Entity<Requests>,
    frame: Weak<dyn Frame>,
    /// The request on screen.
    pub number: Option<u64>,
    /// Its Overview is the section on screen, else its Commits.
    pub overview: bool,
}

/// Why request `number` cannot be shown, once the reads are over: the host did not answer for it, or the list it would
/// be in was not read. `None` while it may still come (report #32: its page stayed rows of tints).
fn unread(rq: &Requests, number: u64) -> Option<String> {
    if rq.find(number).is_some() {
        return None;
    }
    if let Some(why) = rq.unread.get(&number) {
        return Some(why.clone());
    }
    (rq.error.is_some() && !rq.loading).then(|| match rq.refused {
        true => "The host refused the token".to_owned(),
        false => rq.error.clone().unwrap_or_default(),
    })
}

/// The tab's view of them, made with its parts, among its services.
pub fn view(requests: Entity<Requests>, frame: &Rc<dyn Frame>, cx: &mut App) -> Entity<Tabs> {
    let frame = Rc::downgrade(frame);
    cx.new(|_| Tabs {
        requests,
        frame,
        number: None,
        overview: false,
    })
}

impl Render for Tabs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(frame) = self.frame.upgrade() else {
            return div().flex_1().into_any_element();
        };
        let m = self.number.and_then(|number| {
            let rq = self.requests.read(cx);
            rq.find(number)
                .filter(|_| rq.current == Some(number))
                .cloned()
        });
        let Some(m) = m else {
            if let Some(number) = self.number
                && let Some(why) = unread(self.requests.read(cx), number)
            {
                return self.not_read(number, why, cx);
            }
            return island()
                .flex_1()
                .px(px(28.))
                .py(px(26.))
                .child(skeleton("request-loading", 4))
                .into_any_element();
        };
        let offline = (frame.services().get::<artoo_requests_api::Acts>())
            .and_then(|acts| crate::reach::over_page(self.requests.read(cx), &acts));
        let page = if self.overview {
            self.overview(&m, &frame, cx)
        } else {
            self.commits(&m, &frame, cx)
        };
        // Its host away: one band over what was kept of it (Design round 95).
        match offline {
            None => page,
            Some(band) => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(band)
                .child(page)
                .into_any_element(),
        }
    }
}

impl Tabs {
    /// Request `number` not read: why, and Try again.
    fn not_read(&self, number: u64, why: String, cx: &mut Context<Self>) -> AnyElement {
        let github = (self.requests.read(cx).web.as_ref()).is_some_and(|w| w.github);
        let name = match github {
            true => format!("#{number}"),
            false => format!("!{number}"),
        };
        let requests = self.requests.clone();
        let retry = move |cx: &mut App| {
            requests.update(cx, |rq, cx| {
                if let Some(host) = rq.host(cx) {
                    rq.retry_one(number, host, cx);
                }
            })
        };
        let acts = (self.frame.upgrade()).and_then(|frame| frame.services().get::<Acts>());
        island()
            .flex_1()
            .child(match acts.filter(|_| crate::reach::is_refused(&why)) {
                Some(acts) => crate::reach::signed_out(&name, move |cx| acts(Act::RenewToken, cx)),
                None => crate::reach::not_read(&name, &why, retry),
            })
            .into_any_element()
    }

    /// Overview (`Requests::render_overview`): how far your review is, the versions since the one you marked at.
    fn overview(&self, m: &Mr, frame: &Rc<dyn Frame>, cx: &mut Context<Self>) -> AnyElement {
        let services = frame.services();
        let (review, branches) = (
            services.get::<Rc<dyn Review>>(),
            services.get::<Rc<dyn Branches>>(),
        );
        let head = git2::Oid::from_str(&m.head).ok();
        let reviewed = review.as_ref().and_then(|rv| {
            rv.progress(cx)
                .or_else(|| head.and_then(|h| rv.head_part(h, cx)))
        });
        let tips = branches.as_ref().map_or_else(Vec::new, |b| b.versions(cx));
        let latest = tips.last().map(|(number, _)| *number);
        let heads = review
            .as_ref()
            .map_or_else(Vec::new, |rv| rv.request_heads(m.iid, cx));
        let marked = tips
            .iter()
            .filter(|(_, tip)| heads.contains(tip))
            .map(|(number, _)| *number)
            .max();
        let versions = match (marked, latest) {
            (Some(at), Some(latest)) if at < latest => format!("v{at} → v{latest}"),
            (_, Some(latest)) => format!("v{latest}"),
            _ => "—".to_owned(),
        };
        // A picture clicked opens the request's images whole (#211).
        let selecting =
            (frame.selecting(cx)).map(|s| crate::images::viewing(&self.requests, s, cx));
        let composers = services.get::<artoo_requests_api::OverviewComposers>();
        let composer = composers.map_or_else(Default::default, |c| (c.0)(m.iid, cx));
        let look = OverviewLook {
            composer,
            // A draft's title without its "Draft:": its state says it (Design round 69 B3).
            title: markdown::body(
                &artoo_core::emoji::shown(&crate::bar::bare_title(m)),
                false,
                format!("title-{}", m.iid),
                None,
                selecting.clone(),
                cx,
            ),
            base: frame.places(cx).web.map(|w| w.base),
            selecting,
            facts: Facts {
                commits: branches.as_ref().map_or(0, |b| b.commit_count(cx)),
                reviewed,
                diff_reading: !review.as_ref().and_then(|rv| rv.shown(cx)).is_some_and(|d| {
                    matches!(d.header, Header::Compare { request: Some(iid), .. } if iid == m.iid)
                }),
                versions,
            },
            discussions: {
                let frame = frame.clone();
                Rc::new(move |cx: &mut App| {
                    frame.show_tool(Some(artoo_requests_api::DISCUSSIONS), cx)
                })
            },
            show: match services.get::<artoo_requests_api::TabActs>() {
                Some(tab) => crate::requests::acts(&self.requests, tab),
                None => Rc::new(|_, _| {}),
            },
            editor: services
                .get::<artoo_branches_api::EditorName>()
                .and_then(|e| e.0.get()),
            here: branches.as_ref().is_some_and(|b| {
                (b.list(cx).iter())
                    .any(|b| b.kind == artoo_core::git::RefKind::Local && b.name == m.source)
            }),
        };
        self.requests.read(cx).render_overview(m, look, cx)
    }

    /// Commits: the branch's commits, each with the version it came with; the request's title is the page bar's
    /// (#188).
    fn commits(&self, _: &Mr, frame: &Rc<dyn Frame>, cx: &mut Context<Self>) -> AnyElement {
        let services = frame.services();
        let commits = services
            .get::<Rc<dyn Branches>>()
            .map(|b| b.commits_page(true, cx));
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .children(commits)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::unread;
    use crate::requests::Requests;

    #[test]
    fn a_request_not_read_says_why_once_the_reads_are_over() {
        let mut rq = Requests::default();
        assert_eq!(unread(&rq, 21107), None, "still to come");
        rq.loading = true;
        rq.error = Some("Can't reach gitlab.example.com — is the VPN on?".into());
        assert_eq!(unread(&rq, 21107), None, "the list is being read again");
        rq.loading = false;
        assert_eq!(
            unread(&rq, 21107).as_deref(),
            Some("Can't reach gitlab.example.com — is the VPN on?")
        );
        rq.error = None;
        rq.unread.insert(21107, "404 Not Found".into());
        assert_eq!(unread(&rq, 21107).as_deref(), Some("404 Not Found"));
        assert_eq!(unread(&rq, 21091), None);
    }
}
