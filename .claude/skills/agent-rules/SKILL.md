---
name: agent-rules
description: Set up, extend, audit or reconfigure a repo's agent rules (AGENTS.md). "set up agent rules", "no AGENTS.md", "where should this rule go", "add a rule about X", "audit the agent rules", "bu kural nereye yazılmalı", "kurallar eskimiş"
---

# Agent rules

This skill owns the *workflow* half of a repository's agent guidance: where
work-in-progress lives, how a task is written down, how commits and delivery are
handled, what an agent must never touch, and how a session finds the rule that
applies to it. It does not write the architecture half — that comes from reading
the codebase, and a template that guesses at it is worse than an empty section.

## Placement

What this skill writes into a consuming project. A project overrides any row in
its `## Artifact placement` section; this skill reads the override and never
hardcodes a path.

| Kind | Default root | Visibility | Ownership |
|---|---|---|---|
| Agent entry point | repository root | shared | own |
| Workspace configuration | `.agents/workspace.md`, `<scratch>/workspace.md`, or split | shared | own |
| Workflow rules | `.agents/` | shared | own |
| Instructions | `<scratch>/instructions/` | local | own |
| Skill sync script | the project's script directory | shared | own |
| Tech debt register | `docs/tech-debt.md` | shared | own |

Defaults lean local: promotion to `shared` is a commit, and a commit is not
undone by deleting the file. The entry point is the exception — something has to
be findable.

## Which stage is this?

| The ask | Stage |
|---|---|
| No agent rules yet, or only an entry point with nothing behind it | **1 — Setup** |
| A new rule exists and needs a home; or a session keeps re-explaining something | **2 — Extend** |
| Rules are suspected stale, contradictory, or unread | **3 — Audit** |
| A recorded setting must change — scratch root, task naming, an optional file | **4 — Reconfigure** |

Stages 2–4 all begin by reading `.agents/workspace.md` and the existing rule
files. Never re-run setup over a configured repository to get at one of them.

Two properties matter more than the file list:

1. **Detected, not asked.** Most settings are already decided by the repository —
   `.gitignore` says what is ignored, `git log` says what a commit message looks
   like, `githooks/` may enforce a ticket prefix. Read them and ask the developer
   to *confirm*, one line each. Blind-asking ten questions that the repo already
   answers is the failure mode this skill exists to avoid.
2. **One recorded config.** Every resolved choice lands in a table at
   `.agents/workspace.md` (or, at the minimal tier, a section of `AGENTS.md`).
   That table is the contract: other skills read it instead of re-interviewing,
   and re-running this skill re-reads it instead of starting over.
## Index — read the file when you reach that step

| When | Read |
|---|---|
| Stage 1: choosing the tier (step 0), interview, config table, placement section, companion skills, generating files, instruction candidates, two-way discovery (steps 0-7) | `references/setup.md` |
| Step 1, detecting scratch root, task naming, tracker, commit style, protected paths, second runtime | `references/detection.md` |
| Step 5, what to write per file and per tier | `references/generation.md` |
| Stage 2: a new rule needs a home (four-way test) | `references/extend.md` |
| Stage 3: auditing the rules | `references/audit.md` |
| Stage 4: changing a recorded setting | `references/reconfigure.md` |
| Writing the final report for any stage | `references/report.md` |

## Do not

- Do not write rules the repository has not decided. An unpopulated section
  marked `TODO` is honest; a plausible invention is a rule someone will follow.
- Do not touch `.gitignore`, `.claude/settings.json`, or any existing rule file
  without showing the change and getting approval.
- Do not set up a scratch root that git does not ignore.
- Do not replace an existing `AGENTS.md`/`CLAUDE.md` — extend it.
- Do not copy the example asset's module names, commands, or risk areas into a
  different project.
- Do not install the sync script for a repository with only one agent runtime.
- Do not restate a companion skill's content in a generated rule file. If the
  skill is installed, point at it; if it is not, leave the area to the skill
  rather than writing a divergent local copy of its protocol.
- Do not create an empty instructions tree, and do not publish instructions to
  the remote when the developer chose to keep them local.
- Do not hardcode a path that a placement row should decide, and do not write an
  artifact of an unplaced kind — add the row first.
- Do not edit a `foreign` artifact in place, and do not record one without its
  source and pinned revision.
- Do not promote a `local` artifact to `shared` without the developer's
  approval. Promotion is a commit; it is not reversible by deleting the file.
