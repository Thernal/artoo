//! Every write Artoo makes on GitHub, tried on a real repository of one's own (#15). Ignored: it opens, reviews, merges
//! and closes pull requests there. The repository is named by `ARTOO_LIVE_REPO` (`https://github.com/o/r`) and has the
//! branches named here; each step says how it went and the test fails at its end, so one refusal hides no other.
//!
//! `ARTOO_LIVE_REPO=… cargo test -p artoo-hosts live_writes -- --ignored --nocapture`

use crate::git::{DiffLine, LineKind, WebRemote};
use crate::github as gh;
use anyhow::{Result, ensure};
use artoo_hosts_api::{Edits, Label, Merge, Method, MrState, NewOptions, Place, Verdict, Whose};
use std::fmt::Debug;

fn repository() -> WebRemote {
    let base = std::env::var("ARTOO_LIVE_REPO").expect("ARTOO_LIVE_REPO names the repository");
    WebRemote { base, github: true }
}

/// The steps that failed.
#[derive(Default)]
struct Steps(Vec<String>);

impl Steps {
    fn of<T: Debug>(&mut self, name: &str, step: Result<T>) -> Option<T> {
        match step {
            Ok(value) => {
                let said: String = format!("{value:?}").chars().take(230).collect();
                println!("PASS {name}: {said}");
                Some(value)
            }
            Err(e) => {
                println!("FAIL {name}: {e}");
                self.0.push(name.to_owned());
                None
            }
        }
    }

    fn end(self) {
        assert!(self.0.is_empty(), "failed: {}", self.0.join(", "));
    }
}

fn at(path: &str, new: Option<u32>, old: Option<u32>) -> Place<'_> {
    Place {
        path,
        old_path: path,
        new_line: new,
        old_line: old,
        range: None,
    }
}

fn settle() {
    std::thread::sleep(std::time::Duration::from_secs(4));
}

#[test]
#[ignore]
fn live_writes() {
    let r = repository();
    let r = &r;
    let mut t = Steps::default();
    let labels = t.of("labels", gh::labels(r)).unwrap_or_default();
    let milestones = t.of("milestones", gh::milestones(r)).unwrap_or_default();
    t.of("members", gh::members(r));
    let options = NewOptions {
        draft: true,
        labels: vec!["refunds".into()],
        milestone: milestones.first().map(|m| m.id),
        ..Default::default()
    };
    let made = t.of(
        "create a draft",
        gh::create(
            r,
            "fix/rounding",
            "main",
            "Give back every cent",
            "A refund lost the *remainder*.",
            &options,
        ),
    );
    let Some(made) = made else { return t.end() };
    let n = made.iid;
    settle();
    t.of(
        "the list has it",
        gh::list(r).and_then(|l| {
            ensure!(
                l.iter().any(|p| p.iid == n && p.draft && !p.fork),
                "not there: {l:?}"
            );
            Ok(l.len())
        }),
    );
    t.of(
        "details",
        gh::details(r, n).and_then(|d| {
            ensure!(
                d.can_edit && d.labels.len() == 1 && d.milestone.is_some(),
                "{d:?}"
            );
            Ok(d)
        }),
    );
    t.of("size", gh::size(r, n));
    t.of(
        "edit title, text, labels; ready",
        gh::edit_request(
            r,
            n,
            &Edits {
                title: Some("Give back every cent of a refund".into()),
                description: Some("A refund lost the remainder.".into()),
                draft: Some(false),
                labels: Some(
                    labels
                        .iter()
                        .filter(|l| ["refunds", "bug"].contains(&l.name.as_str()))
                        .cloned()
                        .collect::<Vec<Label>>(),
                ),
                ..Default::default()
            },
        ),
    );
    settle();
    t.of(
        "it is as edited",
        gh::one(r, n).and_then(|m| {
            ensure!(!m.draft && m.title.ends_with("of a refund"), "{m:?}");
            Ok(())
        }),
    );
    let head = made.head.as_str();
    let file = "src/refund.py";
    t.of(
        "comment on a new line",
        gh::post_discussion(
            r,
            n,
            head,
            &at(file, Some(5), None),
            "Is `rest` ever negative?",
            false,
        ),
    );
    t.of(
        "comment on a removed line",
        gh::post_discussion(
            r,
            n,
            head,
            &at(file, None, Some(6)),
            "This lost the remainder.",
            false,
        ),
    );
    let line = |kind, old, new| DiffLine {
        kind,
        old_line: old,
        new_line: new,
    };
    let range = Place {
        range: Some((
            line(LineKind::Added, None, Some(5)),
            line(LineKind::Added, None, Some(6)),
        )),
        ..at(file, Some(6), None)
    };
    t.of(
        "comment on two lines",
        gh::post_discussion(r, n, head, &range, "A test for these two?", false),
    );
    t.of(
        "comment on an unchanged line",
        gh::post_discussion(
            r,
            n,
            head,
            &at(file, Some(4), Some(4)),
            "A docstring here?",
            false,
        ),
    );
    t.of(
        "an old head is refused",
        match gh::post_discussion(r, n, "0000000", &at(file, Some(5), None), "no", false) {
            Err(e) if e.to_string().contains("fetch first") => Ok(e.to_string()),
            other => Err(anyhow::anyhow!("{other:?}")),
        },
    );
    t.of(
        "comment on the request",
        gh::comment(r, n, "Thanks, looking at it."),
    );
    let first = t
        .of(
            "pending comment",
            gh::post_discussion(r, n, head, &at(file, Some(22), None), "Pending one", true),
        )
        .flatten();
    let second = t
        .of(
            "another pending",
            gh::post_discussion(r, n, head, &at(file, Some(5), None), "Pending two", true),
        )
        .flatten();
    if let Some(id) = first {
        t.of(
            "edit a pending comment",
            gh::edit_draft(r, n, id, "Pending one, written again"),
        );
    }
    if let Some(id) = second {
        t.of("delete a pending comment", gh::delete_draft(r, n, id));
    }
    let threads = t.of("threads", gh::threads(r, n)).unwrap_or_default();
    let on = |body: &str| {
        threads
            .iter()
            .find(|x| x.notes[0].body.contains(body))
            .cloned()
    };
    let (Some(new), Some(old), Some(talk)) = (on("negative"), on("lost the"), on("Thanks")) else {
        println!("FAIL the comments are not among the threads");
        t.0.push("threads".into());
        return t.end();
    };
    t.of(
        "sides are kept",
        (|| {
            ensure!((new.new_line, new.old_line) == (Some(5), None), "{new:?}");
            ensure!((old.new_line, old.old_line) == (None, Some(6)), "{old:?}");
            Ok(())
        })(),
    );
    t.of(
        "pending reply",
        gh::reply_draft(r, n, &new.id, "Pending reply"),
    );
    t.of(
        "the pending ones",
        gh::drafts(r, n).and_then(|d| {
            ensure!(
                d.len() == 2
                    && d.iter().any(|x| x.body.ends_with("again"))
                    && d.iter().any(|x| x.reply_to.is_some()),
                "{d:?}"
            );
            Ok(d)
        }),
    );
    t.of(
        "submit them with words",
        gh::submit(r, n, head, "Two small things.", Verdict::Comment),
    );
    t.of(
        "none is pending",
        gh::drafts(r, n).and_then(|d| {
            ensure!(d.is_empty(), "{d:?}");
            Ok(())
        }),
    );
    t.of("reply", gh::reply(r, n, &old.id, "Yes, fixed here."));
    t.of(
        "reply on the conversation",
        gh::reply(r, n, &talk.id, "Done looking."),
    );
    t.of(
        "edit a comment",
        gh::edit_note(r, n, &new.id, new.notes[0].id, "Can `rest` be negative?"),
    );
    t.of(
        "edit a conversation comment",
        gh::edit_note(
            r,
            n,
            &talk.id,
            talk.notes[0].id,
            "Thanks, looking at it now.",
        ),
    );
    t.of("resolve", gh::resolve(r, n, &old.id, true));
    t.of("resolve another", gh::resolve(r, n, &new.id, true));
    t.of("open it again", gh::resolve(r, n, &new.id, false));
    for (what, note, issue) in [
        ("a line's comment", new.notes[0].id, false),
        ("a conversation comment", talk.notes[0].id, true),
    ] {
        let id = t.of(
            &format!("react to {what}"),
            gh::react(r, n, note, issue, "thumbsup"),
        );
        t.of(
            &format!("the reaction to {what} is read"),
            gh::awards(r, n, &[(note, issue)]).and_then(|a| {
                ensure!(
                    a.get(&note)
                        .is_some_and(|l| l.len() == 1 && Some(l[0].id) == id),
                    "{a:?}"
                );
                Ok(a)
            }),
        );
        if let (Some(id), false) = (id, issue) {
            t.of(
                &format!("take it back from {what}"),
                gh::unreact(r, n, note, issue, "thumbsup", id),
            );
        }
    }
    t.of(
        "the threads after",
        gh::threads(r, n).and_then(|l| {
            let find = |id: &str| l.iter().find(|x| x.id == id);
            let (o, w) = (find(&old.id), find(&new.id));
            ensure!(
                o.is_some_and(|x| x.resolved && x.resolved_by.is_some() && x.notes.len() == 2),
                "resolved: {o:?}"
            );
            ensure!(
                w.is_some_and(|x| !x.resolved && x.notes[0].edited && x.notes.len() == 2),
                "open: {w:?}"
            );
            Ok(l.len())
        }),
    );
    let doomed = gh::threads(r, n).ok().and_then(|l| {
        l.into_iter()
            .find(|x| x.notes[0].body.contains("docstring"))
    });
    if let Some(d) = doomed {
        t.of(
            "delete a comment",
            gh::delete_note(r, n, &d.id, d.notes[0].id),
        );
    }
    t.of(
        "one's own is not approved",
        match gh::submit(r, n, head, "", Verdict::Approve) {
            Err(e) => Ok(e.to_string()),
            Ok(()) => Err(anyhow::anyhow!("GitHub took it")),
        },
    );
    t.of(
        "approvals",
        gh::approvals(r, n).and_then(|a| {
            ensure!(!a.can && !a.mine, "{a:?}");
            Ok(a)
        }),
    );
    t.of(
        "retarget",
        gh::edit_request(
            r,
            n,
            &Edits {
                target: Some("feature/notes".into()),
                ..Default::default()
            },
        ),
    );
    t.of(
        "and back",
        gh::edit_request(
            r,
            n,
            &Edits {
                target: Some("main".into()),
                ..Default::default()
            },
        ),
    );
    t.of(
        "no milestone, no label",
        gh::edit_request(
            r,
            n,
            &Edits {
                milestone: Some(None),
                labels: Some(vec![]),
                ..Default::default()
            },
        ),
    );
    t.of(
        "they are gone",
        gh::details(r, n).and_then(|d| {
            ensure!(d.labels.is_empty() && d.milestone.is_none(), "{d:?}");
            Ok(())
        }),
    );
    // The others, for what comes after.
    for (branch, title) in [
        ("feature/currency", "The currency before the sum"),
        ("feature/fee", "A larger fee"),
        ("feature/moved", "Money moves into the shop"),
        ("feature/notes", "More notes"),
    ] {
        t.of(
            &format!("create {branch}"),
            gh::create(r, branch, "main", title, "", &NewOptions::default()).map(|m| m.iid),
        );
    }
    t.end();
}

/// The steps a run found broken, on the open request of `fix/rounding`.
#[test]
#[ignore]
fn live_pending_and_reactions() {
    let r = repository();
    let r = &r;
    let mut t = Steps::default();
    let list = gh::list(r).unwrap();
    let pull = list.iter().find(|p| p.source == "fix/rounding").unwrap();
    let n = pull.iid;
    let place = at("src/refund.py", Some(22), None);
    if let Some(id) = t
        .of(
            "pending comment",
            gh::post_discussion(r, n, &pull.head, &place, "Pending", true),
        )
        .flatten()
    {
        t.of(
            "edit it",
            gh::edit_draft(r, n, id, "Pending, written again"),
        );
        t.of(
            "it is written again",
            gh::drafts(r, n).and_then(|d| {
                ensure!(d.len() == 1 && d[0].body.ends_with("again"), "{d:?}");
                Ok(())
            }),
        );
        t.of("delete it", gh::delete_draft(r, n, id));
    }
    let threads = gh::threads(r, n).unwrap();
    for x in [
        threads.iter().find(|x| x.path.is_some()),
        threads.iter().find(|x| x.path.is_none()),
    ]
    .into_iter()
    .flatten()
    {
        let (note, issue) = (x.notes[0].id, x.path.is_none());
        for name in ["thumbsup", "thumbsdown", "heart"] {
            let id = t.of(&format!("react {name}"), gh::react(r, n, note, issue, name));
            t.of(
                "it is read",
                gh::awards(r, n, &[(note, issue)]).and_then(|a| {
                    ensure!(
                        a.get(&note)
                            .is_some_and(|l| l.iter().any(|a| Some(a.id) == id && a.name == name)),
                        "{a:?}"
                    );
                    Ok(())
                }),
            );
            if let Some(id) = id {
                t.of("take it back", gh::unreact(r, n, note, issue, name, id));
            }
        }
    }
    t.end();
}

/// After `live_writes`, its checks done and `fix/rounding` pushed over once: what GitHub worked out, then the merges.
#[test]
#[ignore]
fn live_merges() {
    let r = repository();
    let r = &r;
    let mut t = Steps::default();
    let list = t.of("list", gh::list(r)).unwrap_or_default();
    let by = |branch: &str| {
        list.iter()
            .find(|p| p.source == branch)
            .unwrap_or_else(|| panic!("no request for {branch}"))
    };
    let round = by("fix/rounding");
    t.of(
        "versions after a force push",
        gh::versions(r, round.iid).and_then(|v| {
            ensure!(v.len() == 2 && v[1].head == round.head, "{v:?}");
            Ok(v)
        }),
    );
    t.of(
        "its comments after it",
        gh::threads(r, round.iid).map(|l| {
            l.iter()
                .map(|x| (x.path.clone(), x.new_line, x.old_line, x.outdated))
                .collect::<Vec<_>>()
        }),
    );
    t.of(
        "checks pass",
        gh::pipeline(r, round.iid).and_then(|p| {
            ensure!(p.as_ref().is_some_and(|p| p.status == "success"), "{p:?}");
            Ok(p)
        }),
    );
    let fee = by("feature/fee");
    t.of(
        "checks fail",
        gh::pipeline(r, fee.iid).and_then(|p| {
            ensure!(p.as_ref().is_some_and(|p| p.status == "failed"), "{p:?}");
            Ok(p)
        }),
    );
    if let Some(jobs) = t.of("jobs", gh::check_jobs(r, fee.iid))
        && let Some(job) = jobs.iter().find(|j| j.name == "lint")
    {
        t.of(
            "a job's log",
            crate::runs::github::log(r, job.id).and_then(|l| {
                ensure!(l.contains("FIXME"), "{l}");
                Ok(l.len())
            }),
        );
    }
    let money = by("feature/currency");
    t.of(
        "conflicts are told",
        gh::merge_state(r, money.iid).and_then(|m| {
            ensure!(m.conflicts, "{m:?}");
            Ok(m.status)
        }),
    );
    let merge = |sha: &str, method, delete_branch, message: &str| Merge {
        sha: sha.into(),
        squash: false,
        delete_branch,
        method,
        message: message.into(),
        when_pipeline_succeeds: false,
    };
    let refused = |step: Result<()>| match step {
        Err(e) => Ok(e.to_string()),
        Ok(()) => Err(anyhow::anyhow!("GitHub took it")),
    };
    t.of(
        "a conflict is not merged",
        refused(gh::merge(
            r,
            money.iid,
            &merge(&money.head, Method::Merge, false, "no"),
        )),
    );
    t.of(
        "an old head is not merged",
        refused(gh::merge(
            r,
            round.iid,
            &merge(&money.head, Method::Merge, false, "no"),
        )),
    );
    t.of("merge state", gh::merge_state(r, round.iid));
    // Auto-merge is not there for a private repository of a free plan, and Artoo does not offer it then.
    if gh::merge_state(r, fee.iid).is_ok_and(|m| m.auto_allowed) {
        t.of(
            "merge when checks pass",
            gh::merge(
                r,
                fee.iid,
                &Merge {
                    when_pipeline_succeeds: true,
                    ..merge(&fee.head, Method::Squash, false, "A larger fee")
                },
            ),
        );
    }
    t.of(
        "squash",
        gh::merge(
            r,
            round.iid,
            &merge(
                &round.head,
                Method::Squash,
                true,
                "Give back every cent (squashed)\n\nIts body.",
            ),
        ),
    );
    settle();
    let notes = by("feature/notes");
    t.of(
        "rebase",
        gh::merge(r, notes.iid, &merge(&notes.head, Method::Rebase, true, "")),
    );
    settle();
    let moved = by("feature/moved");
    t.of(
        "merge commit",
        gh::merge(
            r,
            moved.iid,
            &merge(&moved.head, Method::Merge, false, "Money moves (merged)"),
        ),
    );
    settle();
    t.of(
        "it is merged",
        gh::one(r, round.iid).and_then(|m| {
            ensure!(
                m.state == MrState::Merged && m.merged_with.is_some() && m.merged_by.is_some(),
                "{m:?}"
            );
            Ok(m)
        }),
    );
    t.of(
        "close",
        gh::edit_request(
            r,
            money.iid,
            &Edits {
                close: true,
                ..Default::default()
            },
        ),
    );
    t.of(
        "open again",
        gh::edit_request(
            r,
            money.iid,
            &Edits {
                reopen: true,
                ..Default::default()
            },
        ),
    );
    t.of(
        "close it for good",
        gh::edit_request(
            r,
            money.iid,
            &Edits {
                close: true,
                ..Default::default()
            },
        ),
    );
    t.of("revert", gh::revert(r, moved.iid));
    settle();
    for state in [MrState::Merged, MrState::Closed] {
        t.of(
            &format!("past: {state:?}"),
            gh::list_past(r, state, &Whose::All, None).map(|p| {
                p.list
                    .iter()
                    .map(|m| (m.iid, m.title.clone()))
                    .collect::<Vec<_>>()
            }),
        );
    }
    t.of("notifications", gh::todos(r));
    t.end();
}

/// The first line a pull request adds: its file and its number there.
fn first_added(r: &WebRemote, n: u64) -> Result<(String, u32)> {
    let files = gh::get(r, &format!("pulls/{n}/files"))?;
    for file in files.as_array().into_iter().flatten() {
        let mut line = 0;
        for row in file["patch"].as_str().unwrap_or_default().lines() {
            if let Some(at) = row.strip_prefix("@@ ") {
                let new = at.split('+').nth(1).unwrap_or_default();
                let start = new.split([',', ' ']).next().unwrap_or_default();
                line = start.parse()?;
            } else if row.starts_with('+') {
                return Ok((file["filename"].as_str().unwrap_or_default().into(), line));
            } else if !row.starts_with('-') {
                line += 1;
            }
        }
    }
    anyhow::bail!("{n} adds no line")
}

/// With a second person, who opened a pull request that names one and asks for one's review, and asked for changes with
/// a line's comment on one's own of `feature/receipt`: theirs is commented on, refused and approved, on
/// one's own they are answered and asked again. `live_second_person_approved` follows their approval.
#[test]
#[ignore]
fn live_second_person() {
    let r = repository();
    let r = &r;
    let mut t = Steps::default();
    let me = gh::username(r).unwrap();
    let list = t.of("list", gh::list(r)).unwrap_or_default();
    let theirs = list
        .iter()
        .find(|p| p.author_login != me)
        .expect("no request of another person");
    let ours = list
        .iter()
        .find(|p| p.source == "feature/receipt")
        .expect("no request for feature/receipt");
    let (them, n) = (theirs.author_login.as_str(), theirs.iid);
    t.of("my review is asked for", {
        let asked = theirs.reviewers.contains(&me);
        asked
            .then_some(())
            .ok_or_else(|| anyhow::anyhow!("{:?}", theirs.reviewers))
    });
    t.of(
        "the inbox has both",
        gh::todos(r).and_then(|l| {
            let of = |iid| l.iter().find(|x| x.iid == iid);
            ensure!(
                of(n).is_some_and(|x| ["review_requested", "mentioned"].contains(&&*x.action)),
                "theirs: {l:?}"
            );
            ensure!(of(ours.iid).is_some(), "ours: {l:?}");
            Ok(l)
        }),
    );

    t.of(
        "it can be approved",
        gh::approvals(r, n).and_then(|a| {
            ensure!(a.can && !a.mine, "{a:?}");
            Ok(a)
        }),
    );
    if let Some((path, line)) = t.of("a line of theirs", first_added(r, n)) {
        t.of(
            "a pending comment on it",
            gh::post_discussion(
                r,
                n,
                &theirs.head,
                &at(&path, Some(line), None),
                "Why this change?",
                true,
            ),
        );
    }
    t.of(
        "ask for changes",
        gh::submit(
            r,
            n,
            &theirs.head,
            "One question first.",
            Verdict::RequestChanges,
        ),
    );
    settle();
    t.of(
        "I asked for changes",
        gh::details(r, n).and_then(|d| {
            ensure!(d.changes_requested.len() == 1, "{d:?}");
            Ok(d.changes_requested)
        }),
    );
    t.of(
        "approve",
        gh::submit(r, n, &theirs.head, "", Verdict::Approve),
    );
    settle();
    t.of(
        "it is approved, no changes are asked for",
        gh::approvals(r, n).and_then(|a| {
            let left = gh::details(r, n)?.changes_requested;
            ensure!(
                a.mine && a.mine_at.is_some() && left.is_empty(),
                "{a:?} {left:?}"
            );
            Ok(a)
        }),
    );

    let n = ours.iid;
    t.of(
        "they asked for changes",
        gh::details(r, n).and_then(|d| {
            ensure!(d.changes_requested.len() == 1, "{d:?}");
            Ok(d.changes_requested)
        }),
    );
    let threads = t.of("threads", gh::threads(r, n)).unwrap_or_default();
    let thread = threads
        .iter()
        .find(|x| x.path.is_some() && x.notes[0].login == them);
    if let Some(x) = thread {
        t.of("answer them", gh::reply(r, n, &x.id, "Good point, done."));
        t.of("resolve theirs", gh::resolve(r, n, &x.id, true));
    } else {
        t.of::<()>(
            "a line's comment of theirs",
            Err(anyhow::anyhow!("{threads:?}")),
        );
    }
    t.of("ask again", gh::ask_again(r, n, them));
    settle();
    t.of(
        "they are asked",
        gh::one(r, n).and_then(|m| {
            ensure!(m.reviewers.iter().any(|x| x == them), "{m:?}");
            Ok(m.reviewers)
        }),
    );
    t.end();
}

/// After `live_second_person`, once the second person approved the request of `feature/receipt`.
#[test]
#[ignore]
fn live_second_person_approved() {
    let r = repository();
    let r = &r;
    let mut t = Steps::default();
    let list = gh::list(r).unwrap();
    let ours = list.iter().find(|p| p.source == "feature/receipt").unwrap();
    let n = ours.iid;
    t.of(
        "they approved, no changes are asked for",
        gh::approvals(r, n).and_then(|a| {
            let left = gh::details(r, n)?.changes_requested;
            ensure!(
                a.by.len() == 1 && a.at[0] > 0 && !a.mine && left.is_empty(),
                "{a:?} {left:?}"
            );
            Ok(a)
        }),
    );
    let todos = t.of("the inbox", gh::todos(r)).unwrap_or_default();
    if let Some(x) = todos.iter().find(|x| x.iid == n) {
        t.of("read it", gh::mark_todo_read(r, x.id));
        t.of(
            "it left the inbox",
            gh::todos(r).and_then(|l| {
                ensure!(!l.iter().any(|y| y.id == x.id), "{l:?}");
                Ok(l.len())
            }),
        );
    }
    t.end();
}
