//! What of an open request is changed after it was made (the owner, 2026-12-25; built 2026-12-30): who reviews it, its
//! labels and its milestone from the pencil by each on Overview, the branch it merges into from its chip, and Close.
//! Each is the person's own press, only where the host lets them, and says itself in a toast with Undo. A list that
//! takes several is sent once, as it closes.

use super::Workspace;
use super::menu::{Act, Entry, Live, Titled};
use super::px;
use artoo_core::mr::{Edits, Label, Milestone, MrState};
use artoo_requests_api::PickOf;
use artoo_ui_kit::toast::Words;
use gpui::{App, Context, Pixels, Point};
use std::rc::Rc;

/// A fact being picked from its list.
pub(super) struct FactPick {
    iid: u64,
    of: PickOf,
    /// As the request has it, and as picked so far.
    was: Edits,
    now: Edits,
    lists: Lists,
    /// The menu it is picked in: another opened in its place ends it too.
    live: Option<Live>,
}

/// What a fact is picked from; none while it is read.
#[derive(Default)]
struct Lists {
    people: Vec<(String, String)>,
    labels: Option<Vec<Label>>,
    milestones: Option<Vec<Milestone>>,
}

impl Workspace {
    /// The pencil by a fact pressed: its list under it, what the request has ticked.
    pub(super) fn pick_fact(&mut self, of: PickOf, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some((iid, now)), Some(host)) = (self.editable(cx), self.host.clone()) else {
            return;
        };
        let mut was = Edits::default();
        let mut lists = Lists::default();
        match of {
            PickOf::Reviewers => {
                let author = self.find_request(iid, cx).map(|m| m.author_login);
                // Who is asked already first, then everyone by name: they keep their places while ticked.
                let mut people = now.reviewers.clone();
                let mut rest: Vec<(String, String)> = (self.requests_api())
                    .map(|r| r.members(cx))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(login, _)| Some(login) != author.as_ref())
                    .filter(|(login, _)| !people.iter().any(|(l, _)| l == login))
                    .collect();
                rest.sort_by_key(|(login, name)| said(login, name).to_lowercase());
                people.extend(rest);
                lists.people = people;
                was.reviewers = Some(now.reviewers);
            }
            PickOf::Labels => was.labels = Some(now.labels),
            PickOf::Milestone => {
                // Its id is not known here; its title finds it in the project's list.
                was.milestone = Some(now.milestone.map(|title| Milestone {
                    id: 0,
                    title,
                    due: None,
                }))
            }
        }
        self.fact_pick = None;
        let live: Live = Rc::new(|this: &Self, _: &App| this.fact_rows());
        self.fact_pick = Some(FactPick {
            iid,
            of,
            now: was.clone(),
            was,
            lists,
            live: Some(live.clone()),
        });
        self.open_live(at, 260., live, cx);
        // Letters go to a name in the list.
        self.ctx_menu.update(cx, |m, _| m.finds());
        if of == PickOf::Reviewers {
            return;
        }
        let read = cx.background_executor().spawn(async move {
            match of {
                PickOf::Labels => (host.labels().ok(), None),
                _ => (None, host.milestones().ok()),
            }
        });
        cx.spawn(async move |this, cx| {
            let (labels, milestones) = read.await;
            this.update(cx, |this, cx| {
                let Some(pick) = this.fact_pick.as_mut().filter(|p| p.of == of) else {
                    return;
                };
                pick.lists.labels = Some(labels.unwrap_or_default());
                let milestones = milestones.unwrap_or_default();
                // The one it has by its id: Undo sends it again.
                if let Some(Some(has)) = &pick.was.milestone
                    && let Some(known) = milestones.iter().find(|m| m.title == has.title)
                {
                    pick.was.milestone = Some(Some(known.clone()));
                    pick.now.milestone = pick.was.milestone.clone();
                }
                pick.lists.milestones = Some(milestones);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The rows of the list open.
    fn fact_rows(&self) -> Titled {
        let Some(pick) = &self.fact_pick else {
            return Vec::new();
        };
        let none = |words: &str| vec![(None, vec![Entry::off(words)])];
        let change = |change: Rc<dyn Fn(&mut Edits)>| {
            Act::new(move |this, _, cx| {
                if let Some(pick) = this.fact_pick.as_mut() {
                    change(&mut pick.now);
                    // One value: picked, the list has nothing more to ask.
                    if pick.of == PickOf::Milestone {
                        this.close_menu(cx);
                    }
                }
            })
        };
        match pick.of {
            PickOf::Reviewers => {
                let asked = pick.now.reviewers.clone().unwrap_or_default();
                if pick.lists.people.is_empty() {
                    return none("No one else in this project");
                }
                let rows = (pick.lists.people.iter())
                    .map(|person| {
                        let (login, name) = person;
                        let person = person.clone();
                        let turn = change(Rc::new(move |e: &mut Edits| {
                            toggle(e.reviewers.get_or_insert_default(), &person, |a, b| {
                                a.0 == b.0
                            })
                        }));
                        let on = asked.iter().any(|(l, _)| l == login);
                        let row = Entry::new(said(login, name), turn).checked(on);
                        match name.is_empty() {
                            true => row,
                            false => row.detail(format!("@{login}")),
                        }
                    })
                    .collect();
                vec![(None, rows)]
            }
            PickOf::Labels => {
                let Some(all) = &pick.lists.labels else {
                    return none("Reading the labels\u{2026}");
                };
                let has = pick.now.labels.clone().unwrap_or_default();
                // One it has that the project's list does not name (a group's) can be taken off too.
                let own = (pick.was.labels.iter().flatten())
                    .filter(|l| !all.iter().any(|a| a.name == l.name));
                let rows: Vec<Entry> = (all.iter().chain(own))
                    .map(|label| {
                        let on = has.iter().any(|l| l.name == label.name);
                        let color = label.color;
                        let name = label.name.clone();
                        let label = label.clone();
                        let turn = change(Rc::new(move |e: &mut Edits| {
                            toggle(e.labels.get_or_insert_default(), &label, |a, b| {
                                a.name == b.name
                            })
                        }));
                        let row = Entry::new(name, turn).checked(on);
                        match color {
                            Some(c) => row.lead(artoo_ui_kit::menu::Lead::Dot(gpui::rgb(c))),
                            None => row,
                        }
                    })
                    .collect();
                match rows.is_empty() {
                    true => none("No labels in this project"),
                    false => vec![(None, rows)],
                }
            }
            PickOf::Milestone => {
                let Some(all) = &pick.lists.milestones else {
                    return none("Reading the milestones\u{2026}");
                };
                let has = pick.now.milestone.clone().flatten().map(|m| m.title);
                let set = |to: Option<Milestone>| {
                    change(Rc::new(move |e: &mut Edits| e.milestone = Some(to.clone())))
                };
                let rows: Vec<Entry> = (all.iter())
                    .map(|m| {
                        let row = Entry::new(m.title.clone(), set(Some(m.clone())))
                            .picked(has.as_ref() == Some(&m.title));
                        match &m.due {
                            Some(due) => row.detail(format!("due {due}")),
                            None => row,
                        }
                    })
                    .collect();
                if rows.is_empty() && has.is_none() {
                    return none("No open milestones");
                }
                let off = Entry::new("No milestone", set(None)).picked(has.is_none());
                vec![(None, rows), (None, vec![off])]
            }
        }
    }

    /// Each frame: the list closed, what was picked in it goes to the host.
    pub(super) fn settle_fact_pick(&mut self, cx: &mut Context<Self>) {
        let open = self.menu_live.as_ref();
        let same = (self.fact_pick.as_ref())
            .and_then(|p| p.live.as_ref())
            .is_some_and(|live| open.is_some_and(|open| Rc::ptr_eq(open, live)));
        if same {
            return;
        }
        let Some(pick) = self.fact_pick.take() else {
            return;
        };
        if pick.now == pick.was {
            return;
        }
        let what = match pick.of {
            PickOf::Reviewers => "Reviewers",
            PickOf::Labels => "Labels",
            PickOf::Milestone => "Milestone",
        };
        let tab = cx.weak_entity();
        // Once this frame is drawn: sending asks for another.
        cx.defer(move |cx| {
            tab.update(cx, |this, cx| {
                this.save_fact(pick.iid, pick.now, Some((what, pick.was)), cx)
            })
            .ok();
        });
    }

    /// `edits` sent for request `iid`; with `said` a toast says what changed and Undo sends what was.
    fn save_fact(
        &mut self,
        iid: u64,
        edits: Edits,
        said: Option<(&'static str, Edits)>,
        cx: &mut Context<Self>,
    ) {
        // The target moved, its diff and what stands in a merge's way are others.
        let moved = edits.target.is_some();
        let done = move |this: &mut Self, cx: &mut Context<Self>| {
            if moved {
                this.load_requests(cx);
                if let Some(requests) = this.requests_api() {
                    requests.read_open(iid, cx);
                }
            }
            let Some((what, was)) = said else {
                return;
            };
            let words = Words::new(format!("{what} saved")).about(super::words::number(iid));
            this.toast_undo(
                words,
                move |this, cx| this.save_fact(iid, was.clone(), None, cx),
                cx,
            );
        };
        self.send_edits(iid, edits, done, cx);
    }

    /// A toast with Undo doing `undo` in this tab.
    pub(super) fn toast_undo(
        &mut self,
        words: impl Into<Words>,
        undo: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let tab = cx.weak_entity();
        let undo = Rc::new(move |cx: &mut App| {
            tab.update(cx, |this, cx| undo(this, cx)).ok();
        });
        (self.toasts).update(cx, |t, cx| t.show_with(words, "Undo", undo, cx));
    }

    /// Whether the request on screen can be closed and its target changed: open, and yours to edit.
    pub(super) fn can_edit_request(&self, cx: &App) -> bool {
        self.editable(cx).is_some()
    }

    /// Close: the request closed without merging, its Undo the bar's Reopen.
    pub(super) fn close_request(&mut self, cx: &mut Context<Self>) {
        let Some((iid, _)) = self.editable(cx) else {
            return;
        };
        let edits = Edits {
            close: true,
            ..Default::default()
        };
        let done = move |this: &mut Self, cx: &mut Context<Self>| {
            this.load_requests(cx);
            if let Some(requests) = this.requests_api() {
                requests.read_open(iid, cx);
            }
            let words = Words::new(format!("Closed {}", super::words::number(iid)));
            this.toast_undo(words, move |this, cx| this.reopen(iid, cx), cx);
        };
        self.send_edits(iid, edits, done, cx);
    }

    /// The branch it merges into picked from a list dropped from `under`, or alone.
    pub(super) fn change_target(
        &mut self,
        under: Option<gpui::Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        if self.editable(cx).is_none() {
            return;
        }
        match under {
            Some(under) => self.search_under(super::palette_lists::TARGET, under, cx),
            None => self.search(super::palette_lists::TARGET, cx),
        }
    }

    /// Branch `name` picked as what the request merges into.
    pub(super) fn set_target(&mut self, name: String, cx: &mut Context<Self>) {
        let Some((iid, now)) = self.editable(cx).filter(|(_, now)| now.target != name) else {
            return;
        };
        let to = |target: String| Edits {
            target: Some(target),
            ..Default::default()
        };
        self.save_fact(iid, to(name), Some(("Target branch", to(now.target))), cx);
    }

    /// Whether request `iid` is closed, not merged.
    pub(super) fn is_closed(&self, iid: u64, cx: &App) -> bool {
        (self.find_request(iid, cx)).is_some_and(|m| m.state == MrState::Closed)
    }
}

/// A person as a row says them: by name, else by username.
fn said(login: &str, name: &str) -> String {
    match name.is_empty() {
        true => format!("@{login}"),
        false => name.to_owned(),
    }
}

/// `one` taken out of `list` when it is there, else added at its end.
fn toggle<T: Clone>(list: &mut Vec<T>, one: &T, same: impl Fn(&T, &T) -> bool) {
    match list.iter().position(|x| same(x, one)) {
        Some(at) => {
            list.remove(at);
        }
        None => list.push(one.clone()),
    }
}

/// Where a list drops from a press at `at`: a hand's breadth under it.
pub(super) fn drop_at(at: Point<Pixels>) -> gpui::Bounds<Pixels> {
    gpui::Bounds::new(at, gpui::size(px(1.), px(8.)))
}
