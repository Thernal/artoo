//! The pipelines of both hosts (#257, `artoo_hosts_api::Pipelines`): GitLab's pipelines and their jobs, GitHub's
//! workflow runs and theirs, said in GitLab's words. A fixture (`ARTOO_MR_FIXTURE`) answers from `runs-<branch>.json`
//! and `jobs-<id>.json` (GitHub's under `github/`, with its `workflows.json`), and keeps what would have been sent in
//! its trail.

use crate::fixture::{fixture, record};
use crate::git::WebRemote;
use crate::json::epoch;
use anyhow::{Result, bail};
use artoo_hosts_api::{Job, Run, RunAct, Starter};
use serde_json::Value;

/// How many runs a branch lists.
const RUNS: usize = 15;

fn text(value: &Value, key: &str) -> String {
    match &value[key] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// `text` as a query's value: what is not a letter, a digit or `-._~` in `%XX`.
fn query(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The largest log read: a longer one is the host's page to show.
pub(crate) const LOG_BYTES: u64 = 16 * 1024 * 1024;

/// A job's log in the fixture; its error, as a host without one says it.
fn fixture_log(job: u64) -> Option<Result<String>> {
    let file = fixture()?.join(format!("log-{job}.txt"));
    Some(std::fs::read_to_string(file).map_err(|_| anyhow::anyhow!("No log of this job")))
}

/// A fixture's file: its JSON, or `Null` when it has none; `None` without a fixture.
fn fixture_file(name: &str) -> Option<Value> {
    let dir = fixture()?;
    Some(
        std::fs::read_to_string(dir.join(name))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null),
    )
}

/// A branch as a fixture's file names it: `feature/x` → `feature_x`.
fn file_name(branch: &str) -> String {
    branch.replace(['/', ' '], "_")
}

pub mod gitlab {
    use super::*;
    use crate::gitlab::call;

    pub fn runs(remote: &WebRemote, branch: &str) -> Result<Vec<Run>> {
        if let Some(v) = fixture_file(&format!("runs-{}.json", file_name(branch))) {
            return Ok(parse_runs(&v));
        }
        let get = |path: String| call(remote, &path, "GET", &[]);
        // A request's own pipelines run on its ref, not the branch's: a project with those alone would show none.
        let requests = || -> Vec<Run> {
            let open = get(format!(
                "merge_requests?source_branch={}&state=opened&per_page=1",
                query(branch)
            ));
            let Some(iid) = open.ok().and_then(|v| v[0]["iid"].as_u64()) else {
                return Vec::new();
            };
            get(format!("merge_requests/{iid}/pipelines?per_page={RUNS}"))
                .map(|v| parse_runs(&v))
                .unwrap_or_default()
        };
        let (of_branch, of_request) = std::thread::scope(|s| {
            let request = s.spawn(requests);
            let branch = get(format!("pipelines?ref={}&per_page={RUNS}", query(branch)));
            (branch, request.join().unwrap_or_default())
        });
        Ok(together(parse_runs(&of_branch?), of_request))
    }

    /// The branch's runs and its request's, each once, the newest first.
    fn together(mut runs: Vec<Run>, more: Vec<Run>) -> Vec<Run> {
        runs.extend(more);
        runs.sort_by_key(|r| std::cmp::Reverse(r.id));
        runs.dedup_by_key(|r| r.id);
        runs.truncate(RUNS);
        runs
    }

    pub fn parse_runs(value: &Value) -> Vec<Run> {
        (value.as_array().into_iter().flatten())
            .filter_map(|p| {
                Some(Run {
                    id: p["id"].as_u64()?,
                    status: text(p, "status"),
                    name: String::new(),
                    branch: text(p, "ref"),
                    sha: text(p, "sha"),
                    url: text(p, "web_url"),
                    created: epoch(&text(p, "created_at")),
                    updated: epoch(&text(p, "updated_at")),
                    by: text(p, "source").replace('_', " "),
                })
            })
            .collect()
    }

    pub fn jobs(remote: &WebRemote, run: u64) -> Result<Vec<Job>> {
        let value = match fixture_file(&format!("jobs-{run}.json")) {
            Some(v) => v,
            None => call(
                remote,
                &format!("pipelines/{run}/jobs?per_page=100"),
                "GET",
                &[],
            )?,
        };
        Ok(parse_jobs(&value))
    }

    /// The jobs in the order they run: GitLab lists the newest first; a stage's together, the stages as their
    /// first job came.
    pub fn parse_jobs(value: &Value) -> Vec<Job> {
        let mut jobs: Vec<Job> = (value.as_array().into_iter().flatten())
            .filter_map(|j| {
                Some(Job {
                    id: j["id"].as_u64()?,
                    name: text(j, "name"),
                    stage: text(j, "stage"),
                    status: text(j, "status"),
                    url: text(j, "web_url"),
                    took: j["duration"].as_f64().map(|d| d.round() as u64),
                })
            })
            .collect();
        jobs.sort_by_key(|j| j.id);
        let mut stages: Vec<String> = Vec::new();
        for job in &jobs {
            if !stages.contains(&job.stage) {
                stages.push(job.stage.clone());
            }
        }
        jobs.sort_by_key(|j| stages.iter().position(|s| *s == j.stage));
        jobs
    }

    pub fn log(remote: &WebRemote, job: u64) -> Result<String> {
        fixture_log(job)
            .unwrap_or_else(|| crate::gitlab::read_text(remote, &format!("jobs/{job}/trace")))
    }

    pub fn start(remote: &WebRemote, branch: &str) -> Result<()> {
        if record(format!("run pipeline {branch}"))? {
            return Ok(());
        }
        call(remote, "pipeline", "POST", &[("ref", branch.to_owned())])?;
        Ok(())
    }

    pub fn act(remote: &WebRemote, act: RunAct) -> Result<()> {
        let endpoint = match act {
            RunAct::Retry(id) => format!("pipelines/{id}/retry"),
            RunAct::Cancel(id) => format!("pipelines/{id}/cancel"),
            RunAct::RetryJob(id) => format!("jobs/{id}/retry"),
            RunAct::CancelJob(id) => format!("jobs/{id}/cancel"),
            RunAct::PlayJob(id) => format!("jobs/{id}/play"),
        };
        if record(format!("POST {endpoint}"))? {
            return Ok(());
        }
        call(remote, &endpoint, "POST", &[])?;
        Ok(())
    }
}

pub mod github {
    use super::*;
    use crate::github::rest;

    fn fixture_file(name: &str) -> Option<Value> {
        super::fixture_file(&format!("github/{name}"))
    }

    pub fn log(remote: &WebRemote, job: u64) -> Result<String> {
        fixture_log(job).unwrap_or_else(|| {
            crate::github::read_text(remote, &format!("actions/jobs/{job}/logs"))
        })
    }

    pub fn runs(remote: &WebRemote, branch: &str) -> Result<Vec<Run>> {
        let value = match fixture_file(&format!("runs-{}.json", file_name(branch))) {
            Some(v) => v,
            None => rest(
                remote,
                "GET",
                &format!("actions/runs?branch={}&per_page={RUNS}", query(branch)),
                None,
            )?,
        };
        Ok(parse_runs(&value))
    }

    /// A run's or a job's state in GitLab's words.
    pub fn word(status: &str, conclusion: &str) -> &'static str {
        match (status, conclusion) {
            ("completed", "success" | "neutral") => "success",
            ("completed", "skipped") => "skipped",
            ("completed", "cancelled") => "canceled",
            ("completed", "action_required") => "manual",
            ("completed", _) => "failed",
            ("in_progress", _) => "running",
            ("waiting", _) => "manual",
            _ => "pending",
        }
    }

    pub fn parse_runs(value: &Value) -> Vec<Run> {
        (value["workflow_runs"].as_array().into_iter().flatten())
            .filter_map(|r| {
                let who = text(&r["triggering_actor"], "login");
                Some(Run {
                    id: r["id"].as_u64()?,
                    status: word(&text(r, "status"), &text(r, "conclusion")).to_owned(),
                    name: text(r, "name"),
                    branch: text(r, "head_branch"),
                    sha: text(r, "head_sha"),
                    url: text(r, "html_url"),
                    created: epoch(&text(r, "created_at")),
                    updated: epoch(&text(r, "updated_at")),
                    by: if who.is_empty() {
                        text(r, "event").replace('_', " ")
                    } else {
                        who
                    },
                })
            })
            .collect()
    }

    pub fn jobs(remote: &WebRemote, run: u64) -> Result<Vec<Job>> {
        let value = match fixture_file(&format!("jobs-{run}.json")) {
            Some(v) => v,
            None => rest(
                remote,
                "GET",
                &format!("actions/runs/{run}/jobs?per_page=100"),
                None,
            )?,
        };
        Ok(parse_jobs(&value))
    }

    pub fn parse_jobs(value: &Value) -> Vec<Job> {
        (value["jobs"].as_array().into_iter().flatten())
            .filter_map(|j| {
                let (start, end) = (
                    epoch(&text(j, "started_at")),
                    epoch(&text(j, "completed_at")),
                );
                Some(Job {
                    id: j["id"].as_u64()?,
                    name: text(j, "name"),
                    stage: String::new(),
                    status: word(&text(j, "status"), &text(j, "conclusion")).to_owned(),
                    url: text(j, "html_url"),
                    took: (start > 0 && end >= start).then(|| (end - start) as u64),
                })
            })
            .collect()
    }

    /// The workflows that may be started by hand: those on, whose file takes `workflow_dispatch`.
    pub fn starters(remote: &WebRemote) -> Result<Vec<Starter>> {
        if let Some(value) = fixture_file("workflows.json") {
            return Ok(listed(&value)
                .into_iter()
                .map(|(id, name, _)| Starter { id: Some(id), name })
                .collect());
        }
        let value = rest(remote, "GET", "actions/workflows?per_page=100", None)?;
        let mut out = Vec::new();
        for (id, name, path) in listed(&value) {
            let file = rest(remote, "GET", &format!("contents/{path}"), None)?;
            if by_hand(&decoded(&text(&file, "content"))) {
                out.push(Starter { id: Some(id), name });
            }
        }
        Ok(out)
    }

    /// The workflows on: id, name, file.
    fn listed(value: &Value) -> Vec<(String, String, String)> {
        (value["workflows"].as_array().into_iter().flatten())
            .filter(|w| text(w, "state") == "active")
            .map(|w| (text(w, "id"), text(w, "name"), text(w, "path")))
            .filter(|(id, _, path)| !id.is_empty() && !path.is_empty())
            .collect()
    }

    /// Whether a workflow's file says it may be started by hand.
    pub fn by_hand(yaml: &str) -> bool {
        yaml.lines()
            .map(|l| l.split('#').next().unwrap_or_default())
            .any(|l| l.contains("workflow_dispatch"))
    }

    /// GitHub's base64 of a file, its lines broken.
    fn decoded(content: &str) -> String {
        let clean: String = content.chars().filter(|c| !c.is_whitespace()).collect();
        use base64::Engine;
        (base64::engine::general_purpose::STANDARD.decode(clean))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default()
    }

    pub fn start(remote: &WebRemote, branch: &str, workflow: Option<&str>) -> Result<()> {
        let Some(workflow) = workflow else {
            bail!("say which workflow to run");
        };
        if record(format!("run workflow {workflow} {branch}"))? {
            return Ok(());
        }
        rest(
            remote,
            "POST",
            &format!("actions/workflows/{workflow}/dispatches"),
            Some(&serde_json::json!({ "ref": branch })),
        )?;
        Ok(())
    }

    pub fn act(remote: &WebRemote, act: RunAct) -> Result<()> {
        let endpoint = match act {
            RunAct::Retry(id) => format!("actions/runs/{id}/rerun"),
            RunAct::Cancel(id) => format!("actions/runs/{id}/cancel"),
            RunAct::RetryJob(id) => format!("actions/jobs/{id}/rerun"),
            RunAct::CancelJob(_) => bail!("GitHub cancels a whole run, not one job"),
            RunAct::PlayJob(_) => bail!("GitHub has no manual jobs"),
        };
        if record(format!("POST {endpoint}"))? {
            return Ok(());
        }
        rest(remote, "POST", &endpoint, None)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn gitlabs_jobs_run_in_their_stages_order() {
        // GitLab lists the newest first.
        let jobs = gitlab::parse_jobs(&json!([
            {"id": 4, "name": "deploy", "stage": "deploy", "status": "manual", "web_url": "u4", "duration": null},
            {"id": 3, "name": "lint", "stage": "test", "status": "failed", "web_url": "u3", "duration": 12.6},
            {"id": 2, "name": "unit", "stage": "test", "status": "success", "web_url": "u2", "duration": 30.0},
            {"id": 1, "name": "apk", "stage": "build", "status": "success", "web_url": "u1", "duration": 95.2}
        ]));
        let names: Vec<&str> = jobs.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, ["apk", "unit", "lint", "deploy"]);
        assert_eq!(jobs[2].took, Some(13));
        assert_eq!(jobs[3].took, None);
        let runs = gitlab::parse_runs(
            &json!([{"id": 9, "status": "running", "ref": "main", "sha": "abc",
            "web_url": "w", "created_at": "2026-12-01T10:00:00Z", "updated_at": "2026-12-01T10:05:00Z",
            "source": "merge_request_event"}]),
        );
        assert_eq!(runs[0].by, "merge request event");
        assert_eq!(runs[0].updated - runs[0].created, 300);
    }

    #[test]
    fn githubs_runs_are_said_in_gitlabs_words() {
        let runs = github::parse_runs(&json!({"workflow_runs": [
            {"id": 7, "name": "Release", "status": "completed", "conclusion": "failure", "head_branch": "main",
             "head_sha": "abc", "html_url": "h", "event": "workflow_dispatch", "triggering_actor": {"login": "dev"}},
            {"id": 6, "name": "CI", "status": "queued", "conclusion": null, "head_branch": "main",
             "head_sha": "abd", "html_url": "h", "event": "push"}
        ]}));
        assert_eq!(runs[0].status, "failed");
        assert_eq!(runs[0].by, "dev");
        assert_eq!(
            (runs[1].status.as_str(), runs[1].by.as_str()),
            ("pending", "push")
        );
        assert_eq!(github::word("completed", "cancelled"), "canceled");
        assert_eq!(github::word("in_progress", ""), "running");
        let jobs = github::parse_jobs(
            &json!({"jobs": [{"id": 1, "name": "build", "status": "completed",
            "conclusion": "success", "html_url": "j", "started_at": "2026-12-01T10:00:00Z",
            "completed_at": "2026-12-01T10:01:30Z"}]}),
        );
        assert_eq!(
            (jobs[0].status.as_str(), jobs[0].took),
            ("success", Some(90))
        );
    }

    #[test]
    fn a_workflow_started_by_hand_says_so_outside_a_comment() {
        assert!(github::by_hand("on:\n  push:\n  workflow_dispatch:\n"));
        assert!(github::by_hand("on: [push, workflow_dispatch]"));
        assert!(!github::by_hand("on:\n  push: # not workflow_dispatch\n"));
    }

    #[test]
    fn a_branch_is_one_value_of_the_query() {
        assert_eq!(query("feature/DCT-1 x"), "feature%2FDCT-1%20x");
    }
}
