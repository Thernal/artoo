# journal-questions-findings (moved from SKILL.md, verbatim)

## `journal/`

Append-only, and the counterweight that lets `progress.md` be overwritten
without losing history. One file per month, `journal/YYYY-MM.md`, newest entry
at the bottom.

An entry is **three to five lines**: the date, what changed, the resulting sha
or artifact, and nothing else. It is a record, not a report.

What does **not** go here, because it is already recorded somewhere better:

- Git operation narrative — rebases, backups, squashes, which branch was cut
  from which. `git log`, `git reflog` and the backup branches themselves already
  hold it, and hold it more accurately.
- Verification results that a later commit has already invalidated. Only the
  current numbers matter, and they live in `progress.md`'s `Verification`.
- Anything a later entry supersedes. Correct the record; do not stack a
  correction on top of it.

**The journal is never read on resume.** It is read when someone asks when or
why something happened, and then usually only its last entry.

## `questions.md` and `decisions.md`

Two files because they have opposite lifetimes: an open question is read on
every resume, an answered one almost never.

`questions.md` holds **only open questions**. Write one when the answer changes
the work *and* cannot be settled from the repository's rules, its documentation,
or its code. Routine judgment calls are made in the plan under a stated
assumption instead — a question file full of things the agent could have decided
is a way of not working.

One block per question:

```markdown
## 1. <question>

**Status:** Open

**Context:** why this is undecided and what it blocks.

**Options:** A — … / B — … (with the agent's recommendation and its reason)

**Answer:**
```

Agent side: leave `Answer` empty, never guess it, never edit a developer's
answer. Set `task.md` to `Status: Awaiting answers`, report the file path, and
**keep working on every part of the plan the answer does not block**.

Developer side: answer in place under each question, then say the answers are
in. An unanswered question stays `Open` and its part of the work stays untouched.

When the developer reports back, re-read the whole file, then for each answered
question: copy what it decided into `plan.md`'s `Decisions` if it changed the
approach, append one line to `decisions.md`, and remove the block from
`questions.md`. **Moved, never deleted** — the decision survives in a form that
costs one line to carry:

```markdown
- **D12 · 2026-09-04 — picker view model gets `SavedStateHandle`.** Project
  convention; this module was the outlier. (was question 12)
```

## `findings.md`

Only when a review pass or a device pass produces a defect list. One line per
finding, with a **stable id** and a state:

```markdown
- **D12 · open · HIGH** — currency popup row width wrong against `item_currency.xml`.
- **D13 · fixed 2026-09-02 · LOW** — balance badge should animate in.
```

The id is assigned once and never reused. A finding that reappears in a later
pass **reopens its existing id** — it does not get a new one. Renumbering the
same defect on every pass is how one issue becomes three entries that no one can
reconcile.

## Ids are for these files, not for the developer

A decision's `D12`, a finding's id, a question's or a phase's number are handles
inside the workspace: they keep one line findable across files and sessions. The
developer does not carry them in their head. Whatever leaves the workspace for a
person — a reply, an issue or its comment, a merge request, a note in their own
planning — names the thing by what it is, the id after it only where they may
want to look it up: "the picker now keeps its state (D12)", never "D12 is done"
or "phase 3 next". A ticket key or a commit sha a reply leans on gets its words
the same way.

