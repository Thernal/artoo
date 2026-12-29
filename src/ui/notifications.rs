//! Notifications for the open repository's project, read for the Inbox (`super::inbox`, ⌘⇧N) and the menu's
//! count (#72): what they are, what was seen of them and reading them are the requests' (`Requests::read_notices`);
//! the tab says what is new to the system (#26) and opens one.

use super::Workspace;
use crate::links::Target;
use artoo_requests_api::{InboxRow, News};
use gpui::Context;

impl Workspace {
    /// Reads the to-dos and the discussions of the user's requests again, in the background.
    pub(super) fn load_notices(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.read_notices(&self.me, cx);
        }
    }

    /// The Inbox opened: everything read afresh, not only what reports a change.
    pub(super) fn refresh_notices(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.refresh_notices(&self.me, cx);
        }
    }

    /// The notifications were read: what is new is said to the system; the Inbox, on screen, reads
    /// the code of the one selected.
    pub(super) fn notices_read(&mut self, news: &[News], cx: &mut Context<Self>) {
        self.notify_notices(news, cx);
        if self.inbox
            && let Some(requests) = self.requests_api()
        {
            requests.read_excerpt(cx);
        }
    }

    /// Opens notice `ix`: its request, at its comment.
    pub(super) fn open_notice(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some((iid, note)) = self.requests_api().and_then(|r| r.open_notice(ix, cx)) else {
            return;
        };
        // On an outdated comment it opens on the diff since it, once that is known (#46).
        self.since_on_open = note.map(|note| (iid, note));
        // The keyboard goes to what was opened.
        self.set_zone(super::zones::Zone::Diff, cx);
        self.go_to(
            Target::Request {
                iid,
                note,
                line: None,
            },
            cx,
        );
    }

    /// `e`: done with notice `ix`, said with Undo; once its toast has gone, a to-do is marked done
    /// on the host, a comment counts as read from now on.
    pub(super) fn dismiss_notice(&mut self, ix: usize, cx: &mut Context<Self>) {
        // The row below it in the list as shown, whatever its kind: E goes on from the notices to an agent's answers and
        // the parts' rows by itself (the owner, 2026-12-29).
        let row = InboxRow::Notice(ix);
        let next = (self.inbox_current(cx) == Some(row))
            .then(|| super::inbox::row_beside(&self.inbox_rows(cx), row))
            .flatten()
            .map(|next| match next {
                // This one taken out, those after it in the notices' own list move up.
                InboxRow::Notice(n) if n > ix => InboxRow::Notice(n - 1),
                next => next,
            });
        let done = (self.requests_api()).and_then(|requests| requests.dismiss_notice(ix, cx));
        if done.is_some()
            && let Some(next) = next
        {
            self.inbox_select(next, cx);
        }
        self.toast_done(done, cx);
    }

    /// Everything listed counts as read.
    pub(super) fn read_all_notices(&mut self, cx: &mut Context<Self>) {
        let agents = self.agents.inbox_answers(cx).into_iter().map(|a| a.key);
        // The parts' rows too (a plugin's, #196).
        let parts = artoo_shell_api::notices::Listers::of(&self.services)
            .rows(cx)
            .into_iter()
            .map(|r| r.key);
        if let Some(requests) = self.requests_api() {
            requests.read_all_notices(agents.chain(parts).collect(), cx);
        }
        cx.notify();
    }
}
