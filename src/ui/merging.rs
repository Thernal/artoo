//! Merge, from the request's page (#164 B), the tab's side: what is in the way, listed in a menu with where each
//! is fixed; Merge's card opened with the keyboard (`artoo_requests::merging` draws it and keeps its message);
//! Rebase and Cancel asked of the host; and what follows a merge — a toast, the list read again.

use super::Workspace;
use super::menu::{Act, Entry};
use super::typing::Input;
use crate::mr::Merge;
use artoo_requests_api::{CardLook, Fix, Stand};
use gpui::{Context, KeyDownEvent, Pixels, Point};

/// Rebase's ▾, its rows two lines each (Design `mg-rbmenu`).
const REBASE_WAYS_WIDTH: f32 = 300.;

/// Whether `url` is a pipeline's page on the host, or one of its jobs'.
fn runs_page(url: &str) -> bool {
    ["/pipelines/", "/jobs/", "/actions/runs/"]
        .iter()
        .any(|part| url.contains(part))
}

impl Workspace {
    /// The open repository's host is GitHub: its words in what an action writes, before a frame
    /// has said them (`words::github` is the workspace drawn last).
    pub(super) fn on_github(&self) -> bool {
        self.web.as_ref().is_some_and(|w| w.github)
    }

    /// Reads where merging the current request stands again (`Requests::reload_merge`).
    pub(super) fn reload_merge(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.reload_merge(cx);
        }
    }

    /// Goes where a reason in the way is fixed.
    pub(super) fn go_fix(&mut self, fix: Fix, cx: &mut Context<Self>) {
        match fix {
            Fix::Nowhere => {}
            Fix::Discussions => self.set_tool(Some(artoo_requests_api::DISCUSSIONS), cx),
            // A pipeline's: its runs are in the app, where they are retried, canceled and started.
            Fix::Page(url) if runs_page(&url) => {
                self.shut_merge_menu(cx);
                self.set_tool(Some(artoo_requests_api::PIPELINES), cx)
            }
            Fix::Page(url) => cx.open_url(&url),
            // A comment begun with their names, yours to finish and send.
            Fix::Remind(logins) => {
                let names: String = logins.iter().map(|l| format!("@{l} ")).collect();
                self.shut_merge_menu(cx);
                self.show_section(super::nav::Section::Overview, cx);
                self.start_overview_comment_with(&names, cx);
            }
        }
    }

    /// Merge's menu closed, where the merge stands kept (`drop_merge` forgets that too).
    fn shut_merge_menu(&self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api()
            && requests.merge_card_open(cx)
        {
            let esc = KeyDownEvent {
                keystroke: gpui::Keystroke {
                    key: "escape".to_owned(),
                    ..Default::default()
                },
                is_held: false,
                prefer_character_input: false,
            };
            requests.merge_key(&esc, cx);
        }
    }

    /// Merge, its ▾ or ⌘K's Merge this merge request: its menu, the project's defaults filled in; while something
    /// holds it, what does, and Merge when ready. A second press closes it.
    pub(super) fn open_merge(&mut self, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        let when = match requests.merge_stand(cx) {
            Some(Stand::Ready) => false,
            Some(Stand::Running | Stand::InTheWay(_)) => true,
            _ => return,
        };
        let github = self.on_github();
        if requests.open_merge_card(when, github, cx) {
            self.take_keyboard(Input::Merge, cx);
            cx.notify();
        }
    }

    /// The card's keys (`Requests::merge_key`); ⌘↵ merges.
    pub(super) fn merge_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.requests_api().is_some_and(|r| r.merge_key(event, cx)) {
            self.run_merge(cx);
        }
    }

    /// Sends the merge (`Requests::run_merge`).
    pub(super) fn run_merge(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.run_merge(cx);
        }
    }

    /// A push came after the version on the page: the card goes, the request is read again and
    /// its branch fetched, so the new head shows as its version.
    pub(super) fn show_new_version(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.drop_merge(cx);
        }
        self.load_requests(cx);
        self.fetch_now(cx);
        cx.notify();
    }

    /// The host merged it, or set it to merge when the pipeline succeeds: a toast says which. A request merged keeps
    /// its page and its row as they are, only its state changing (round 41); the next read moves it on.
    pub(super) fn merged(&mut self, iid: u64, merge: &Merge, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        if let Some(text) = requests.merged(iid, merge, self.on_github(), cx) {
            self.toast_info(text.into(), cx);
        }
        if merge.when_pipeline_succeeds {
            self.reload_merge(cx);
        }
    }

    /// Rebase: GitLab puts the commits on top of the target; the pipeline runs again unless `skip_ci` (Rebase without
    /// pipeline, #245). Only while the request is behind on GitLab.
    pub(super) fn rebase_request(&mut self, skip_ci: bool, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api()
            && matches!(requests.merge_stand(cx), Some(Stand::Rebase(_)))
        {
            requests.rebase(skip_ci, cx);
        }
    }

    /// Rebase's ▾ (#245, Design `rmenu=1`): GitLab's two ways, the one taken last ticked, each saying whether the
    /// pipeline runs again.
    pub(super) fn open_rebase_ways(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(requests) = self.requests_api() else {
            return;
        };
        let last = requests.rebase_skips_ci(cx);
        let entries = [true, false]
            .into_iter()
            .map(|skip_ci| {
                let (label, runs) = artoo_requests_api::rebase_way(skip_ci);
                Entry::new(
                    label,
                    Act::new(move |this, _, cx| this.rebase_request(skip_ci, cx)),
                )
                .checked(skip_ci == last)
                .under(runs)
            })
            .collect();
        self.ctx_menu.update(cx, |m, cx| {
            m.open(at, vec![(None, entries)], REBASE_WAYS_WIDTH, cx)
        });
    }

    /// GitLab finished rebasing request `iid` (#244): the page is read again in place, and its versions, whose new
    /// head is fetched and compared (`follow_host_sides`).
    pub(super) fn rebased(&mut self, iid: u64, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.read_open(iid, cx);
        }
        self.load_request_versions(iid, cx);
    }

    /// Cancel: it no longer merges when the pipeline succeeds.
    pub(super) fn cancel_auto_merge(&mut self, cx: &mut Context<Self>) {
        if let Some(requests) = self.requests_api() {
            requests.cancel_auto_merge(cx);
        }
    }

    /// The card before a merge goes, over everything (`Requests::render_merge_card`).
    pub(super) fn render_merge_card(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let look = CardLook {
            commits: self.commit_count(cx),
            github: self.on_github(),
            active: self.has_keyboard(Input::Merge, cx),
            at: self.placed.corner("merge", self.win_width),
        };
        self.requests_api()?.merge_card(look, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::runs_page;

    #[test]
    fn a_pipelines_pages_are_told_from_the_hosts_others() {
        assert!(runs_page("https://gitlab.example.com/a/b/-/pipelines/12"));
        assert!(runs_page("https://gitlab.example.com/a/b/-/jobs/7"));
        assert!(runs_page("https://github.com/a/b/actions/runs/9/job/3"));
        assert!(!runs_page(
            "https://gitlab.example.com/a/b/-/merge_requests/1"
        ));
        assert!(!runs_page("https://github.com/a/b/pull/1/conflicts"));
    }
}
