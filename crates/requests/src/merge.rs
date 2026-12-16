//! Merging a request from Artoo (#164 B): what stands in the way — the host's word with what
//! the page knows already (approvals, discussions, the pipeline) —, the ways the host allows with
//! the project's defaults, and what a merge sends: the head that was reviewed, so that a push
//! nobody has seen is refused rather than merged. The calls are `Host::merge_state` / `Host::merge`
//! (GitLab) and their GitHub twins.

use crate::requests::Requests;
use artoo_hosts_api::{Approvals, MrState, Pipeline};
pub use artoo_hosts_api::{Merge, MergeChoice, MergeState, Method, Squash};
pub use artoo_requests_api::{Block, Fix, Stand};

/// What the page knows besides the host's word: fresher than it after an approval or a
/// discussion resolved here.
pub struct Known<'a> {
    pub draft: bool,
    pub approvals: Option<&'a Approvals>,
    /// Discussions that can be resolved and are not.
    pub open_threads: usize,
    pub pipeline: Option<&'a Pipeline>,
    /// The request's page on the host.
    pub url: &'a str,
    pub target: &'a str,
}

/// GitLab's statuses that `stand` says from what the page knows, or that are no reason at all.
const GITLAB_KNOWN: [&str; 14] = [
    "mergeable",
    "not_approved",
    "discussions_not_resolved",
    "ci_must_pass",
    "ci_still_running",
    "draft_status",
    "conflict",
    "need_rebase",
    "checking",
    "unchecked",
    "preparing",
    "approvals_syncing",
    "requested_changes",
    "not_open",
];

/// The words for a GitLab status `stand` does not say otherwise.
fn gitlab_words(status: &str) -> (&'static str, String) {
    let words = |what, detail: &str| (what, detail.to_owned());
    match status {
        "blocked_status" | "merge_request_blocked" => words("Blocked", "by another merge request"),
        "jira_association_missing" => words("Jira", "the title or description needs its issue"),
        "external_status_checks" | "status_checks_must_pass" => {
            words("Status checks", "the external checks must pass")
        }
        "commits_status" => words("Commits", "a commit breaks the project's push rules"),
        "merge_time" => words("Merge time", "not before the time set for it"),
        "security_policy_violations" => words("Security", "a security policy is not met"),
        "locked_paths" | "locked_lfs_files" => words("Locked", "a path it changes is locked"),
        "title_regex" => words("Title", "it does not match the project's rule"),
        other => ("GitLab", other.replace('_', " ")),
    }
}

/// Whether the pipeline is still on its way.
fn running(p: Option<&Pipeline>) -> bool {
    p.is_some_and(|p| {
        matches!(
            p.status.as_str(),
            "running" | "pending" | "created" | "waiting_for_resource" | "preparing" | "scheduled"
        )
    })
}

/// Where merging stands: every reason in the way, or what can be done.
pub fn stand(host: &MergeState, known: &Known) -> Stand {
    if host.auto_set {
        return Stand::Auto;
    }
    let status = host.status.as_str();
    let page = || Fix::Page(known.url.to_owned());
    let mut blocks = Vec::new();
    let mut block = |what, detail: String, fix, short: String| {
        blocks.push(Block {
            what,
            detail,
            fix,
            short,
        })
    };
    if !host.can {
        block(
            "Permission",
            format!("you may not merge into {}", known.target),
            Fix::Nowhere,
            "not yours to merge".into(),
        );
    }
    if known.draft || status == "draft_status" || (host.github && status == "draft") {
        block(
            "Draft",
            "marked as a draft: ready it first".into(),
            page(),
            "draft".into(),
        );
    }
    if let Some(a) = known.approvals.filter(|a| a.left > 0) {
        let have = a.required.saturating_sub(a.left);
        // Facts, as the list of what is in the way says them (#188): `1 of 2, one more needed`.
        let more = match a.left {
            1 => "one more needed".to_owned(),
            n => format!("{n} more needed"),
        };
        block(
            "Approvals",
            format!("{have} of {}, {more}", a.required),
            Fix::Nowhere,
            format!(
                "needs {} {}",
                a.left,
                if a.left == 1 { "approval" } else { "approvals" }
            ),
        );
    }
    if status == "requested_changes" {
        block(
            "Changes requested",
            "a reviewer asked for changes".into(),
            Fix::Nowhere,
            "changes requested".into(),
        );
    }
    if known.open_threads > 0
        && (host.discussions_must_resolve || status == "discussions_not_resolved")
    {
        block(
            "Discussions",
            format!("{} not resolved", known.open_threads),
            Fix::Discussions,
            format!("{} unresolved", known.open_threads),
        );
    }
    if let Some(p) = known.pipeline
        && matches!(p.status.as_str(), "failed" | "canceled" | "skipped")
        && (host.pipeline_must_pass || status == "ci_must_pass")
    {
        let what = match (p.status.as_str(), p.failed.first()) {
            ("failed", Some((job, _))) => format!("{job} failed"),
            (word, _) => word.to_owned(),
        };
        block("Pipeline", what.clone(), Fix::Page(p.url.clone()), what);
    } else if !host.github && status == "ci_must_pass" && !running(known.pipeline) {
        // None passed for this head: a rebase without a pipeline (#245), or none ran yet.
        let fix = known
            .pipeline
            .map_or_else(page, |p| Fix::Page(p.url.clone()));
        block(
            "Pipeline",
            "none passed for this head: run one".into(),
            fix,
            "no pipeline".into(),
        );
    }
    if host.conflicts || status == "conflict" || (host.github && status == "dirty") {
        block(
            "Conflicts",
            format!("with {}: resolve them on the host", known.target),
            page(),
            "conflicts".into(),
        );
    }
    if host.github && status == "behind" {
        block(
            "Behind",
            format!("{} moved on: update the branch", known.target),
            page(),
            format!("behind {}", known.target),
        );
    }
    if !host.github && !status.is_empty() && !GITLAB_KNOWN.contains(&status) {
        let (what, detail) = gitlab_words(status);
        block(what, detail, page(), what.to_lowercase());
    }
    let running = running(known.pipeline);
    // GitHub says only "blocked": a check still running, or a rule of the branch.
    if host.github && status == "blocked" && blocks.is_empty() && !(running && host.auto_allowed) {
        let (what, detail) = match running {
            true => ("Checks", "still running, and they must pass".to_owned()),
            false => (
                "Branch rules",
                format!("{}'s rules on GitHub block it", known.target),
            ),
        };
        blocks.push(Block {
            what,
            detail,
            fix: page(),
            short: what.to_lowercase(),
        });
    }
    if !blocks.is_empty() {
        return Stand::InTheWay(blocks);
    }
    let checking = match host.github {
        true => status == "unknown",
        false => matches!(
            status,
            "checking" | "unchecked" | "preparing" | "approvals_syncing"
        ),
    };
    if checking {
        return Stand::Checking;
    }
    if status == "need_rebase" {
        return Stand::Rebase(host.behind.max(1));
    }
    let must_wait = host.pipeline_must_pass
        || status == "ci_still_running"
        || (host.github && status == "blocked");
    if running && must_wait && host.auto_allowed {
        return Stand::Running;
    }
    Stand::Ready
}

/// Where a rebase GitLab took stands, by the request read again (#244).
#[derive(Debug, PartialEq)]
pub enum Rebased {
    /// GitLab still rebases in the background.
    Waiting,
    Done,
    /// It failed, and GitLab's reason: a conflict.
    Failed(String),
}

/// How often a rebase is looked at while GitLab is on it, and for how long at most (#244).
pub const REBASE_EVERY: std::time::Duration = std::time::Duration::from_millis(1500);
pub const REBASE_READS: u32 = 80;

/// What request `state` says of the rebase asked for it. GitLab clears `merge_error` as it starts one, so one there
/// once it is done is this rebase's.
pub fn rebased(state: &MergeState) -> Rebased {
    if state.rebasing {
        return Rebased::Waiting;
    }
    match state.merge_error.trim() {
        "" => Rebased::Done,
        why => Rebased::Failed(format!("GitLab could not rebase: {why}")),
    }
}

/// The host refused because the branch moved on since the head that was sent.
pub fn moved_on(error: &str) -> bool {
    let moved = ["SHA does not match", "Head branch was modified", "head sha"];
    moved
        .iter()
        .any(|m| error.to_lowercase().contains(&m.to_lowercase()))
}

/// A refusal in the reviewer's words: a head that moved on since the review is the one to say
/// plainly.
pub fn refusal(error: &str) -> String {
    if moved_on(error) {
        return "A push came after the version you reviewed: it was not merged. Open the new version first."
            .into();
    }
    error.to_owned()
}

impl Requests {
    /// Where merging the request open stands: the host's word with what the page knows, fresher
    /// after an approval or a discussion resolved here.
    pub fn merge_stand(&self) -> Option<Stand> {
        let iid = self.current?;
        let m = self.find(iid).filter(|m| m.state == MrState::Opened)?;
        let host = self.merge.as_ref()?;
        let open_threads = self
            .threads
            .iter()
            .filter(|t| t.resolvable && !t.resolved)
            .count();
        Some(stand(
            host,
            &Known {
                draft: m.draft,
                approvals: self.approvals.as_ref(),
                open_threads,
                pipeline: self.pipeline.as_ref(),
                url: &m.url,
                target: &m.target,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known<'a>(approvals: Option<&'a Approvals>, pipeline: Option<&'a Pipeline>) -> Known<'a> {
        Known {
            draft: false,
            approvals,
            open_threads: 2,
            pipeline,
            url: "https://gitlab.example.com/p/-/merge_requests/7",
            target: "main",
        }
    }

    fn pipeline(status: &str) -> Pipeline {
        Pipeline {
            status: status.into(),
            id: 0,
            url: "https://ci/1".into(),
            updated: 0,
            failed: vec![("lint".into(), "https://ci/job".into())],
            progress: None,
        }
    }

    fn gitlab(status: &str) -> MergeState {
        MergeState {
            status: status.into(),
            can: true,
            auto_allowed: true,
            ..MergeState::default()
        }
    }

    #[test]
    fn every_reason_in_the_way_is_listed_with_where_it_is_fixed() {
        let approvals = Approvals {
            required: 2,
            left: 1,
            ..Approvals::default()
        };
        let failed = pipeline("failed");
        let host = MergeState {
            pipeline_must_pass: true,
            discussions_must_resolve: true,
            ..gitlab("not_approved")
        };
        let Stand::InTheWay(blocks) = stand(&host, &known(Some(&approvals), Some(&failed))) else {
            panic!("not in the way");
        };
        let said: Vec<(&str, &str)> = blocks.iter().map(|b| (b.what, b.detail.as_str())).collect();
        assert_eq!(
            said,
            [
                ("Approvals", "1 of 2, one more needed"),
                ("Discussions", "2 not resolved"),
                ("Pipeline", "lint failed"),
            ]
        );
        // Merge names one by its few words (#188).
        let short: Vec<&str> = blocks.iter().map(|b| b.short.as_str()).collect();
        assert_eq!(short, ["needs 1 approval", "2 unresolved", "lint failed"]);
        assert_eq!(blocks[1].fix, Fix::Discussions);
        assert_eq!(blocks[2].fix, Fix::Page("https://ci/1".into()));
    }

    #[test]
    fn the_page_knows_better_than_a_status_read_before_an_approval() {
        // GitLab said not_approved; the approval given since leaves none missing.
        let approvals = Approvals::default();
        let host = gitlab("not_approved");
        assert_eq!(stand(&host, &known(Some(&approvals), None)), Stand::Ready);
    }

    #[test]
    fn a_running_pipeline_a_rebase_and_auto_merge_are_offered_as_such() {
        let running = pipeline("running");
        let must = MergeState {
            pipeline_must_pass: true,
            ..gitlab("ci_still_running")
        };
        assert_eq!(stand(&must, &known(None, Some(&running))), Stand::Running);
        let behind = MergeState {
            behind: 4,
            ..gitlab("need_rebase")
        };
        assert_eq!(stand(&behind, &known(None, None)), Stand::Rebase(4));
        let set = MergeState {
            auto_set: true,
            ..gitlab("ci_still_running")
        };
        assert_eq!(stand(&set, &known(None, None)), Stand::Auto);
        assert_eq!(
            stand(&gitlab("checking"), &known(None, None)),
            Stand::Checking
        );
        let Stand::InTheWay(other) = stand(&gitlab("merge_time"), &known(None, None)) else {
            panic!("a status of its own is in the way");
        };
        assert_eq!(other[0].what, "Merge time");
    }

    #[test]
    fn github_says_blocked_for_a_rule_or_a_check_on_its_way() {
        let github = |status: &str, auto| MergeState {
            github: true,
            auto_allowed: auto,
            ..gitlab(status)
        };
        let running = pipeline("pending");
        assert_eq!(
            stand(&github("blocked", true), &known(None, Some(&running))),
            Stand::Running
        );
        let Stand::InTheWay(rules) = stand(&github("blocked", false), &known(None, None)) else {
            panic!("a branch rule is in the way");
        };
        assert_eq!(rules[0].what, "Branch rules");
        let Stand::InTheWay(dirty) = stand(&github("dirty", false), &known(None, None)) else {
            panic!("conflicts are in the way");
        };
        assert_eq!(dirty[0].what, "Conflicts");
    }

    #[test]
    fn a_push_after_the_review_is_said_plainly() {
        assert!(
            refusal("GitLab refused it: SHA does not match HEAD of source branch")
                .starts_with("A push came after")
        );
        assert!(moved_on(
            "Head branch was modified. Review and try the merge again."
        ));
        assert_eq!(
            refusal("Branch cannot be merged"),
            "Branch cannot be merged"
        );
    }

    #[test]
    fn a_rebase_waits_while_gitlab_is_on_it_and_ends_done_or_with_its_reason() {
        let on = MergeState {
            rebasing: true,
            ..gitlab("checking")
        };
        assert_eq!(rebased(&on), Rebased::Waiting);
        assert_eq!(rebased(&gitlab("mergeable")), Rebased::Done);
        let failed = MergeState {
            merge_error: "Rebase failed: resolve the conflicts locally".into(),
            ..gitlab("need_rebase")
        };
        assert_eq!(
            rebased(&failed),
            Rebased::Failed(
                "GitLab could not rebase: Rebase failed: resolve the conflicts locally".into()
            )
        );
    }

    #[test]
    fn a_head_no_pipeline_passed_for_is_in_the_way_when_the_project_wants_one() {
        // After a rebase without a pipeline (#245): GitLab says ci_must_pass, and nothing ran for the new head.
        let must = MergeState {
            pipeline_must_pass: true,
            ..gitlab("ci_must_pass")
        };
        let Stand::InTheWay(blocks) = stand(&must, &known(None, None)) else {
            panic!("the pipeline is in the way");
        };
        assert_eq!(
            (blocks[0].what, blocks[0].short.as_str()),
            ("Pipeline", "no pipeline")
        );
        // A failed one says its job, once.
        let failed = pipeline("failed");
        let Stand::InTheWay(blocks) = stand(&must, &known(None, Some(&failed))) else {
            panic!("the failed pipeline is in the way");
        };
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].detail, "lint failed");
    }
}
