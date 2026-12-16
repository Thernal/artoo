//! A world's merge requests written as the GitLab fixture answers them (`ARTOO_MR_FIXTURE`, `crates/hosts`): the
//! lists, each request's details, versions (hashes of the built repository), discussions, approvals and pipeline,
//! the to-dos and the user.

use crate::repo::{Built, PROJECT};
use crate::world::{NOW, Person, State, World, YOU};
use anyhow::Result;
use serde_json::{Value, json};
use std::path::Path;

/// `ago` seconds before now, as GitLab writes a time.
pub fn when(ago: i64) -> String {
    chrono::DateTime::from_timestamp(NOW - ago, 0)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

fn person(p: Person) -> Value {
    json!({ "username": p.login, "name": p.name })
}

fn url(path: &str) -> String {
    format!("https://gitlab.example.com/{PROJECT}/-/{path}")
}

fn write(dir: &Path, name: &str, value: &Value) -> Result<()> {
    std::fs::write(dir.join(name), serde_json::to_string_pretty(value)?)?;
    Ok(())
}

const LABELS: &[(&str, &str)] = &[
    ("android", "#3ddc84"),
    ("refactor", "#6f42c1"),
    ("network", "#1f75cb"),
    ("docs", "#8fbc8f"),
    ("needs-design-review", "#e9be74"),
    ("blocked-by-backend", "#dd2b0e"),
    ("sprint-48", "#5843ad"),
];

/// Writes `world`'s host into `dir`, which must exist.
pub fn write_fixture(dir: &Path, world: &World, built: &Built) -> Result<()> {
    write(dir, "user.json", &person(YOU))?;
    let labels: Vec<Value> = LABELS
        .iter()
        .map(|(n, c)| json!({ "name": n, "color": c }))
        .collect();
    write(dir, "labels.json", &Value::Array(labels))?;
    write(
        dir,
        "milestones.json",
        &json!([{ "id": 1, "title": "Sprint 48", "due_date": "2026-11-28", "state": "active" }]),
    )?;
    write(
        dir,
        "members.json",
        &Value::Array(
            std::iter::once(YOU)
                .chain(crate::world::TEAM)
                .map(|p| json!({ "username": p.login, "name": p.name, "access_level": 30 }))
                .collect(),
        ),
    )?;
    let (mut open, mut merged, mut closed) = (Vec::new(), Vec::new(), Vec::new());
    for r in &world.requests {
        let pushes = built.pushes.get(&r.iid).cloned().unwrap_or_default();
        let head = pushes.last().map(|p| p.head.clone()).unwrap_or_default();
        let notes = r.discussions.iter().map(|d| d.notes.len()).sum::<usize>();
        let mut row = json!({
            "iid": r.iid,
            "title": if r.draft { format!("Draft: {}", r.title) } else { r.title.clone() },
            "source_branch": r.branch,
            "target_branch": r.target,
            "web_url": url(&format!("merge_requests/{}", r.iid)),
            "updated_at": when(r.updated()),
            "created_at": when(r.created),
            "sha": head,
            "user_notes_count": notes,
            "draft": r.draft,
            "author": person(r.author),
            "reviewers": r.reviewers.iter().map(|p| person(*p)).collect::<Vec<_>>(),
            "assignees": [person(r.author)],
            "description": r.description,
            "labels": r.labels,
            "has_conflicts": r.conflicts,
            "state": match r.state { State::Opened => "opened", State::Merged => "merged", State::Closed => "closed" },
        });
        if let Some((title, due)) = r.milestone {
            row["milestone"] = json!({ "title": title, "due_date": due });
        }
        if r.state == State::Merged {
            row["merged_at"] = json!(when(r.updated()));
            // Who approved it merged it: you, where nobody did.
            row["merge_user"] = person(r.approved_by.first().copied().unwrap_or(YOU));
            row["merge_commit_sha"] = json!(head);
        }
        write(dir, &format!("mr-{}.json", r.iid), &row)?;
        if r.state == State::Opened {
            // What GitLab says of merging it, read by Merge's card and the page's Merge (`merge_state`): a conflict
            // as GitLab words one, else nothing in the way.
            let status = if r.conflicts { "conflict" } else { "mergeable" };
            let merge = json!({
                "detailed_merge_status": status,
                "has_conflicts": r.conflicts,
                "user": { "can_merge": true },
            });
            write(dir, &format!("merge-{}.json", r.iid), &merge)?;
        }
        match r.state {
            State::Opened => open.push(row),
            State::Merged => merged.push(row),
            State::Closed => closed.push(row),
        }
        // Versions, newest first as GitLab lists them.
        let versions: Vec<Value> = pushes
            .iter()
            .enumerate()
            .rev()
            .map(|(k, p)| {
                json!({
                    "id": r.iid * 100 + k as u64 + 1,
                    "head_commit_sha": p.head,
                    "base_commit_sha": p.base,
                    "start_commit_sha": p.base,
                    "created_at": when(NOW - p.at),
                })
            })
            .collect();
        write(
            dir,
            &format!("versions-{}.json", r.iid),
            &Value::Array(versions),
        )?;
        let discussions: Vec<Value> = r
            .discussions
            .iter()
            .enumerate()
            .map(|(k, d)| {
                let on = d
                    .version
                    .unwrap_or(pushes.len())
                    .clamp(1, pushes.len().max(1))
                    - 1;
                let position = match (&d.at, pushes.get(on)) {
                    (Some((path, line)), Some(p)) => json!({
                        "new_path": path, "old_path": path, "new_line": line, "old_line": null,
                        "head_sha": p.head, "base_sha": p.base, "start_sha": p.base,
                    }),
                    _ => Value::Null,
                };
                let last = d.notes.len().saturating_sub(1);
                let notes: Vec<Value> = d
                    .notes
                    .iter()
                    .enumerate()
                    .map(|(n, note)| {
                        let mut v = json!({
                            "id": r.iid * 1000 + (k * 10 + n) as u64,
                            "body": note.body,
                            "author": person(note.who),
                            "created_at": when(note.ago),
                            "system": false,
                            "resolvable": true,
                            "resolved": d.resolved.is_some(),
                            "position": position,
                        });
                        if let (Some(by), true) = (d.resolved, n == last) {
                            v["resolved_by"] = person(by);
                            v["resolved_at"] = json!(when(note.ago - 600));
                        }
                        v
                    })
                    .collect();
                json!({ "id": format!("d{}-{k}", r.iid), "notes": notes })
            })
            .collect();
        write(
            dir,
            &format!("discussions-{}.json", r.iid),
            &Value::Array(discussions),
        )?;
        let left = r
            .approvals_required
            .saturating_sub(r.approved_by.len() as u32);
        write(
            dir,
            &format!("approvals-{}.json", r.iid),
            &json!({
                "approved_by": r.approved_by.iter().map(|p| json!({ "user": person(*p) })).collect::<Vec<_>>(),
                "approvals_required": r.approvals_required,
                "approvals_left": left,
                "user_has_approved": r.approved_by.contains(&YOU),
                "user_can_approve": r.author != YOU,
            }),
        )?;
        let pipelines = match r.pipeline {
            Some((status, failed)) => {
                let mut p = json!({
                    "id": 9000 + r.iid,
                    "status": status,
                    "web_url": url(&format!("pipelines/{}", 9000 + r.iid)),
                    "updated_at": when(r.updated()),
                });
                if let Some(job) = failed {
                    p["failed_job"] = json!({ "name": job, "web_url": url("jobs/1") });
                }
                // A running one's jobs: two done, the test stage running (Design round 69 A5).
                if status == "running" {
                    p["jobs"] = json!([
                        { "name": "compile", "stage": "build", "status": "success" },
                        { "name": "lint", "stage": "test", "status": "success" },
                        { "name": "unit", "stage": "test", "status": "running" },
                    ]);
                }
                json!([p])
            }
            None => json!([]),
        };
        write(dir, &format!("pipeline-{}.json", r.iid), &pipelines)?;
        // Its jobs, which a request's Overview lists (Design round 86), newest first as GitLab gives them.
        if let Some((status, failed)) = r.pipeline {
            let job = |id: u64, name: &str, stage: &str, status: &str, took: Option<u64>| {
                json!({ "id": id, "name": name, "stage": stage, "status": status, "duration": took,
                    "web_url": url(&format!("jobs/{id}")) })
            };
            let base = (9000 + r.iid) * 10;
            let jobs = match (status, failed) {
                ("failed", Some(name)) => vec![
                    job(base + 3, "build", "build", "skipped", None),
                    job(base + 2, "test", "test", "skipped", None),
                    job(base + 1, name, "lint", "failed", Some(38)),
                ],
                ("running", _) => vec![
                    job(base + 3, "unit", "test", "running", None),
                    job(base + 2, "lint", "test", "success", Some(31)),
                    job(base + 1, "compile", "build", "success", Some(52)),
                ],
                _ => vec![
                    job(base + 3, "test", "test", status, Some(84)),
                    job(base + 2, "lint", "lint", status, Some(31)),
                    job(base + 1, "build", "build", status, Some(52)),
                ],
            };
            write(
                dir,
                &format!("jobs-{}.json", 9000 + r.iid),
                &Value::Array(jobs),
            )?;
        }
    }
    write(dir, "mrs.json", &Value::Array(open))?;
    write(dir, "mrs-merged.json", &Value::Array(merged))?;
    write(dir, "mrs-closed.json", &Value::Array(closed))?;
    let todos: Vec<Value> = world
        .todos
        .iter()
        .map(|t| {
            let request = world.requests.iter().find(|r| r.iid == t.iid);
            let title = request.map(|r| r.title.clone()).unwrap_or_default();
            // A note's to-do links to it, as GitLab's do (`#note_…`), and carries its words.
            let (target_url, body) = match t.note {
                Some((k, n)) => {
                    let body = (request.and_then(|r| r.discussions.get(k)))
                        .and_then(|d| d.notes.get(n))
                        .map(|note| note.body.clone())
                        .unwrap_or_default();
                    let id = t.iid * 1000 + (k * 10 + n) as u64;
                    (url(&format!("merge_requests/{}#note_{id}", t.iid)), body)
                }
                None => (url(&format!("merge_requests/{}", t.iid)), String::new()),
            };
            json!({
                "id": t.id,
                "action_name": t.action,
                "author": person(t.who),
                "project": { "path_with_namespace": PROJECT },
                "target": { "iid": t.iid, "title": title },
                "created_at": when(t.ago),
                "body": body,
                "target_url": target_url,
            })
        })
        .collect();
    write(dir, "todos.json", &Value::Array(todos))?;
    Ok(())
}
