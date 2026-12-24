---
name: git-delivery
description: Work leaving the working tree — commit, split changes, branch naming, rebase, squash, push, open an MR/PR, what never to stage. "commit this", "split these changes", "push the branch", "prepare the MR", "branch aç", "push et", "MR hazırla"
---

# Git delivery

Delivery rules are project-specific in ways that matter — a repository with an
enforcing `commit-msg` hook and a rebase policy needs different behavior from
one with neither. So this skill resolves the project's actual conventions once,
records them, and then applies them.

## Placement

| Kind | Default root | Visibility | Ownership |
|---|---|---|---|
| Workspace configuration rows | the project's existing configuration | shared | own |

This skill writes no artifacts of its own — it records its rows in whatever
configuration the project already keeps, and creates the local one only when
none exists.

It **reads** the project's `## Artifact placement` section for one thing that
matters at commit time: **every kind whose visibility is `local` is never
staged.** That single rule replaces a hand-maintained exclusion list and cannot
drift away from it — add a local kind, and it is excluded from commits from that
moment. The `Never staged` config row supplements it for anything no kind covers
(`CLAUDE.local.md`, `.claude/settings.local.json`).

## 2. Committing

Only when the developer has explicitly asked for a commit.

- Split by coherent intent, not by file type. Present the proposed split before
  committing a large change.
- Keep unrelated and generated output out. Preserve a buildable tree between
  commits where practical.
- **Inspect the staged path list before every commit** and unstage anything that
  belongs to a `local` kind or sits on the `Never staged` row — the scratch
  workspace, task material, local-only rules and instructions, local settings.
  These are the paths a `git add -A` sweeps up silently.
- Name the branch and the commit after what actually changed, in plain words. No
  invented umbrella term that hides the change from a reader.
- **Never bypass a hook.** `--no-verify` is not a way past a failing check.

### Verify once, at the end

Run the repository's compile and lint flow **once, immediately before creating
the commit** — not after every individual edit during iterative fixing. Batch
the work, validate at the end of the batch.

Fix every finding the task introduced. Do not regenerate a lint baseline and do
not add a suppression to make new code pass — a baseline exists for debt that
predates the task, not for debt the task is adding.

## Index — read the file when you reach that step

| When | Read |
|---|---|
| First use in a repository: detect and record commit subject format, hook, tracker, base branch, rebase policy | `references/configuration.md` |
| Work with no ticket key yet: the placeholder subject and branch | `references/no-ticket.md` |
| Rebasing, merging, squashing, force-with-lease, pushing, the delivered shape | `references/integration-and-pushing.md` |
| Writing the attribution line or setting | `references/attribution.md` |

## 6. Reporting

For any code change, report: summary, key changed files, verification actually
performed, and remaining risks or skipped checks. Say which checks were skipped
and why — a silent omission reads as a pass.

## Do not

- Do not stage, commit, revert, or reformat the developer's work without
  explicit authorization; leave changes in the working tree until asked.
- Do not commit local agent, task, or settings files.
- Do not use `--no-verify`, or edit a hook, to get a commit through.
- Do not use bare `--force`, on any branch, for any reason.
- Do not force-push in a merge flow.
- Do not push a branch carrying a placeholder subject.
- Do not push a placeholder branch itself, under any authorization.
- Do not invent a ticket key, a base branch, or a target branch — resolve it
  from the repository or ask.
