# merge-request-subtasks (moved from SKILL.md, verbatim)

## `merge_request.md`

Only when enabled, and it describes **one** merge request — the one this task
delivers. Sections `Added:` / `Changed:` / `Fixed:` / `Removed:`, only the ones
that apply, each a bullet list where every item is one short line, no wrapped
sentences.

A change a reviewer sees at a glance in the diff (a mechanical rename, a type
swap rippling through call sites, a parameter-count change) gets a word or a
phrase, never a bullet per touched file. Spend the fuller sentence only on what
the diff alone will not tell a reviewer: a behavior change, an added or removed
case, a visibility change with a consumer-facing effect.

Write it once the change set is settled, before opening the request.

**One file may hold two requests, and only in one case**: a single ticket on a
single branch split into two for review size. Then two headings in this file are
correct. Several requests with *different ticket keys* are not that case — they
are an epic, and each belongs to its own task directory. A file accumulating
request after request is the same failure as a `progress.md` accumulating status
sections: no rule said when the unit ended.

The rationale that spans requests — why the split is shaped this way, what order
they must merge in, which trade-offs the developer accepted — is not a request
description. It belongs in `epic.md`.

## Subtasks

Rare, and smaller than they sound. A subtask is a bounded unit of work *inside
one merge request*. It is not a merge request, and never carries a ticket key.

`subtasks/NN-<slug>/subtask.md`, one file, about 40 lines: `Status`,
`Depends on`, `Scope`, `Validation`, `Result`. When one is dropped, keep the file
and head it with why and when — a superseded subtask explains a gap in the
numbering that would otherwise be re-investigated.

A subtask never owns a branch, a merge request, or a `progress.md` of its own.
Its state is one row in the task's `Phases` table. A second progress file is a
second answer to "where does this stand", and the two will disagree.

If subtasks start acquiring ticket keys or branches of their own, they are merge
requests wearing the wrong name — read the next section.

