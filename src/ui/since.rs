//! Coming back to a request after a push (#187, Design A1): its Changes open on All, always — the unchecked files say
//! what is left —, and the switch `All · Since v2 · Commits` takes them to what changed since the version you read and
//! back; `s` toggles All and Since.
//! What each range shows is the branches' (`Branches::range_pick`); the tab goes to its page.

use super::Workspace;
use super::nav::{Page, Section};
use artoo_branches_api::{Range, RangeOn, Selection};
use artoo_review_api::SinceRead;
use gpui::{App, Context};

impl Workspace {
    /// What the request on screen shows of itself: its range, and the version you read.
    pub(super) fn range_on(&self, cx: &App) -> Option<RangeOn> {
        self.branches()?.range(self.nav_page(), cx)
    }

    /// The request's own Changes are on screen — its whole diff, or what changed since the version you read —: its
    /// bar's actions and its keys (`a`, ⇧⌘↵) are there.
    pub(super) fn on_request_changes(&self, cx: &App) -> bool {
        self.showing_request(cx) || self.range_on(cx).is_some_and(|r| r.on == Range::Since)
    }

    /// What the review is told of the diff in when it is what changed since the version you read: that version's
    /// number, and the request's files it leaves as they were.
    pub(super) fn since_read(&self, cx: &App) -> Option<SinceRead> {
        let on = self.range_on(cx).filter(|r| r.on == Range::Since)?;
        Some(SinceRead {
            version: on.read?,
            still: self.branches()?.still(cx).unwrap_or_default().into(),
        })
    }

    /// Range `range` of the request on screen: All its Changes, Since the version you read against the latest, its
    /// files listed; Commits its first commit after that version.
    pub(super) fn show_range(&mut self, range: Range, cx: &mut Context<Self>) {
        let Some(on) = self.range_on(cx) else {
            return;
        };
        if on.on == range {
            return;
        }
        match range {
            Range::All => self.show_section(Section::Changes, cx),
            Range::Compare => {}
            Range::Since | Range::Commits => {
                let Some(pick) = self.branches().and_then(|b| b.range_pick(range, cx)) else {
                    return;
                };
                self.pick(pick, cx);
                if let (Selection::Versions { .. }, Some(branches)) = (pick, self.branches()) {
                    branches.show_version_files(cx);
                }
            }
        }
        cx.notify();
    }

    /// Compare… on a request's Changes (Design round 87, D1): each pair of its versions, the latest compared first,
    /// a section for each newer side; the pair shown ticked, the version you viewed said. Picked, that pair's files.
    pub(super) fn compare_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        use super::menu::{Act, Entry};
        let Some(versions) = self.branches().map(|b| b.versions(cx)) else {
            return;
        };
        let on = self.range_on(cx);
        let (shown, read) = (on.and_then(|r| r.pair), on.and_then(|r| r.read));
        let sections: Vec<Vec<Entry>> = (1..versions.len())
            .rev()
            .map(|to| {
                (0..to)
                    .rev()
                    .map(|from| {
                        let (a, b) = (versions[from].0, versions[to].0);
                        let entry = Entry::new(
                            format!("v{a} → v{b}"),
                            Act::new(move |this, _, cx| {
                                this.pick(Selection::Versions { from, to }, cx);
                                if let Some(branches) = this.branches() {
                                    branches.show_version_files(cx);
                                }
                                cx.notify();
                            }),
                        )
                        .checked(shown == Some((a, b)));
                        match read == Some(a) {
                            true => entry.quiet("you viewed".to_owned()),
                            false => entry,
                        }
                    })
                    .collect()
            })
            .collect();
        if !sections.is_empty() {
            self.open_menu(at, sections, cx);
        }
    }

    /// A file as it was at the version you read, picked among what changed since: it in All changes.
    pub(super) fn show_still(&mut self, path: String, cx: &mut Context<Self>) {
        self.still_wanted = Some(path);
        self.show_range(Range::All, cx);
        self.go_to_still(cx);
    }

    /// The file `show_still` asked for, once the diff that holds it is on screen.
    pub(super) fn go_to_still(&mut self, cx: &mut Context<Self>) {
        let Some(path) = &self.still_wanted else {
            return;
        };
        let at = (self.shown_diff(cx).as_ref())
            .and_then(|d| d.files.iter().position(|f| f.path() == path));
        if let Some(ix) = at {
            self.still_wanted = None;
            self.jumping(cx, |this, cx| this.select_file(ix, cx));
        }
    }

    /// `s`: All and Since the version you read, in turn, on a request's Changes.
    pub(super) fn toggle_since(&mut self, cx: &mut Context<Self>) {
        let Some(on) = self.range_on(cx).filter(|r| r.read.is_some()) else {
            return;
        };
        self.show_range(
            if on.on == Range::Since {
                Range::All
            } else {
                Range::Since
            },
            cx,
        );
    }

    /// A request opened anew, once its whole diff and its versions are in: the version you read is kept, so `Since`
    /// stays offered while you mark its files. The page stays on All.
    pub(super) fn keep_since_read(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.since_keep else {
            return;
        };
        if self.shown_page() != Some(Page::Request(iid)) {
            self.since_keep = None;
            return;
        }
        let versions_in = (self.requests_api())
            .and_then(|r| r.versions(cx))
            .is_some_and(|(of, _)| of == iid);
        if !versions_in || !self.request_loaded(iid, cx) {
            return;
        }
        self.since_keep = None;
        if let Some(branches) = self.branches() {
            branches.keep_read(cx);
            cx.notify();
        }
    }
}
