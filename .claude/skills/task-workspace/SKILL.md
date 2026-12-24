---
name: task-workspace
description: Plan files for large tasks — start, plan, resume, close. "start this task", "plan before implementing", "resume the X task", "where did we leave off", "what is still open", "bu taskı planla", "kaldığımız yerden devam", "açık tasklar neler".
---

# Task workspace

A task's directory is its memory: what was asked, how it will be done, where it
stands, and which decisions were the developer's rather than the agent's. It
exists because the session that finishes a task is usually not the session that
started it.

Two rules shape everything below, and every specific rule here follows from one
of them:

- **A task delivers one merge request.** When it starts delivering several, it
  is an epic, and the unit is the merge request. See *When a task becomes an
  epic*.
- **Files are split by lifetime, not by topic.** What is read on every resume
  lives apart from what is read once a month. Splitting a file because it covers
  a different subject only makes the same content harder to find.

This skill is the single source for that protocol. A repository whose rules
mention a task workspace points here rather than restating it.

## Placement

| Kind | Default root | Visibility | Ownership |
|---|---|---|---|
| Task workspace | `<scratch>/tasks/` | local | own |
| Task register | `<scratch>/tasks/<register>` | local | own |
| Workspace configuration | `<scratch>/workspace.md` | local | own |

Everything this skill writes is **local**: a task directory holds unfinished
judgment, a developer's open questions, and a machine's working state. None of
it is ever committed, and none of it is ever cited as the source of a
repository rule.

The configuration row is a default, not a claim: where a project keeps its
configuration is that project's decision, recorded in its own placement section.
This skill creates the local one only when nothing else exists.


## Index — read the reference when the situation matches

| When | Read |
|---|---|
| Locating the scratch root / workspace (the ladder), or the config rows and what to ask | `references/finding-and-config.md` |
| Writing `task.md` or `plan.md`, or the model-and-effort recommendation | `references/task-and-plan.md` |
| Writing or updating `progress.md` (five headings, `Now / Next`, `State`/`work:` format, 120-line cap, older files) | `references/progress-md.md` |
| Appending to `journal/`, writing `questions.md` / `decisions.md` / `findings.md` | `references/journal-questions-findings.md` |
| Drafting `merge_request.md`, or a unit smaller than a merge request (subtasks) | `references/merge-request-subtasks.md` |
| A second ticket key or branch appears; promoting a task to an epic; `prev:` chains | `references/epics.md` |
| Resuming ("continue that task", or after a compact), or opening / updating the register, or two open tasks depend on each other | `references/resuming-register.md` |
| Starting a file from scratch (skeletons) | `references/templates.md` |

## Procedure in short

1. Find the workspace (never ask before looking); verify with `git check-ignore -v <path>`.
2. `task.md` first, `plan.md` second, `progress.md` as soon as work starts, `questions.md` last and only when needed.
3. `progress.md` is the only mandatory read on resume; it has exactly five headings (`Now / Next`, `State`, `Phases`, `Verification`, `Traps`), is overwritten not appended, stays under 120 lines. An older file's `Next action` is `Now / Next` under its old name: no migration.
4. The task's state lives in that file, not in the conversation. Keep `Now / Next` (`now:`, `next:`, at most ten lines) true as you work: when a step starts or ends, when the developer decides something, before anything long. After a compact, read `progress.md` before the next step; the summary is not the state.
5. Resume: developer-named task, else most recent directory, verified against git (`work:` line), else ask.
6. One task, one merge request; a second ticket key at a natural boundary promotes the task to an epic.

## Ids are for these files, not for the developer

A decision's `D12`, a finding's id, a question's or a phase's number are handles
inside the workspace: they keep one line findable across files and sessions. The
developer does not carry them in their head. Whatever leaves the workspace for a
person — a reply, an issue or its comment, a merge request, a note in their own
planning — names the thing by what it is, the id after it only where they may
want to look it up: "the picker now keeps its state (D12)", never "D12 is done"
or "phase 3 next". A ticket key or a commit sha a reply leans on gets its words
the same way.

## Rules

- Everything here is git-ignored. Task material is never committed and never
  cited as the source of a repository rule. A rule that turns out to be durable
  belongs in the repository's agent rules; durable documentation belongs in
  `docs/`.
- One task, one merge request, one directory. A follow-up is a new directory
  that links back with `prev:`.
- Findings that outlive the task — a mechanism traced, a library behavior
  root-caused — are not task state. They belong wherever the project keeps
  durable notes, and are moved there before the task closes rather than lost
  with it.
- The task directory holds the task's own files, not every by-product. Audits,
  logs, and generated reports follow the scratch workspace's own routing.
- Do not begin implementation while a material question is unanswered.
