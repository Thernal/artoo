//! A project's pipelines (#257): GitLab's pipelines and GitHub's workflow runs in one shape — the runs on a branch,
//! a run's jobs —, a new one started on a branch, and a run or a job retried, cancelled or, a manual job, played.
//! A host that has none says so (`NOT_HERE`).

use anyhow::{Result, bail};

/// What a host without pipelines answers.
pub const NOT_HERE: &str = "this host runs no pipelines Artoo can read";

/// A run of the project's CI on a branch: GitLab's pipeline, GitHub's workflow run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    /// GitLab's word — success, failed, running, pending, created, canceled, skipped, manual —; GitHub's said in it.
    pub status: String,
    /// Its workflow on GitHub; none on GitLab, where a branch's pipelines are one kind.
    pub name: String,
    pub branch: String,
    pub sha: String,
    pub url: String,
    /// Seconds since the epoch.
    pub created: i64,
    pub updated: i64,
    /// What started it: a push, the web, a schedule, a merge request — or who, when the host says.
    pub by: String,
}

/// One job of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub name: String,
    /// Its stage on GitLab; none on GitHub.
    pub stage: String,
    /// As a run's (`Run::status`); `manual` waits for a hand to play it.
    pub status: String,
    pub url: String,
    /// How long it ran, in seconds, once it has.
    pub took: Option<u64>,
}

/// What can be started on a branch: GitLab's pipeline (no id: there is one kind), or a GitHub workflow that may be
/// started by hand (`workflow_dispatch`), by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Starter {
    pub id: Option<String>,
    pub name: String,
}

/// What is done to a run or a job, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunAct {
    Retry(u64),
    Cancel(u64),
    RetryJob(u64),
    CancelJob(u64),
    /// A manual job started (GitLab).
    PlayJob(u64),
}

/// The pipelines' side of a host. Every call blocks.
pub trait Pipelines: Send + Sync {
    /// The newest runs on `branch`, newest first.
    fn runs(&self, _branch: &str) -> Result<Vec<Run>> {
        bail!(NOT_HERE)
    }

    /// Run `run`'s jobs, in their order (a stage's together).
    fn jobs(&self, _run: u64) -> Result<Vec<Job>> {
        bail!(NOT_HERE)
    }

    /// Job `job`'s log, whole, as the host keeps it (with its colours and marks).
    fn job_log(&self, _job: u64) -> Result<String> {
        bail!(NOT_HERE)
    }

    /// What may be started by hand on a branch.
    fn starters(&self) -> Result<Vec<Starter>> {
        bail!(NOT_HERE)
    }

    /// Starts `starter` (`Starter::id`) on `branch`.
    fn start(&self, _branch: &str, _starter: Option<&str>) -> Result<()> {
        bail!(NOT_HERE)
    }

    /// Does `act`.
    fn act_on_run(&self, _act: RunAct) -> Result<()> {
        bail!(NOT_HERE)
    }
}
