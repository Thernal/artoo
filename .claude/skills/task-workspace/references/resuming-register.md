# resuming-register (moved from SKILL.md, verbatim)

## Resuming

"Continue that task" has to resolve to one directory without guessing. Work down
this ladder; each step confirms the one before rather than replacing it:

1. **The developer named it.** Match it in the register and stop.
2. **Recency.** The most recently modified task directory is the candidate:
   ```sh
   ls -dt <scratch>/tasks/*/ | head -3
   ```
   This is the primary signal because it is the only one that survives every
   case — no branch cut yet, work stashed, detached HEAD, a separate worktree, a
   scratch branch whose name carries no key.
3. **Verify against git.** Read that candidate's `progress.md` `State` and check
   it: `git branch --show-current`, `git log -1`, `git status --porcelain`,
   `git stash list`. If `work:` matches, resume. **If it does not, do not
   proceed** — recency alone will silently resume the wrong task, and this step
   is the only thing that catches it.
4. **Ask.** Offer the top two candidates from the register. With a register
   capped at two lines per task, asking is cheap; resuming the wrong task is not.

Branch names are a verification signal, never the primary key: backup and scratch
branches outnumber real ones, several branches can belong to one task, and a
branch gets renamed the moment its ticket key arrives.

Once resolved, read `progress.md` and nothing else by default. Open `plan.md`
when the next step needs its detail, `task.md` when scope is in question,
`decisions.md` when something settled is being reopened, and the last journal
entry only when step 3 left something unexplained. Do not report a task's state
from memory when its progress file says otherwise — correct the file first.

### After a compact

The same task goes on, so the ladder is not needed, but the summary is not the
task's state. Before the next step, read the task's `progress.md` and check its
`work:` line, then go on from `Now / Next`. Where the summary and the file
disagree, git decides what was done, and what the developer said after the file
was last written still stands: correct the file first, then work.

## The register

When more than one task can be open, `tasks/` gets a register (the filename is
in the config table; `INDEX.md` and `README.md` are the usual choices) with an
`## Open` and a `## Closed` section.

**Two lines per task, and it is a pointer, not a report.** It carries the
directory, a one-phrase goal, the ticket keys it covers, and what it is waiting
on. Anything longer is progress duplicated into the file every session opens
first — the most expensive place in the workspace to put narrative.

```markdown
- `DCT-59416-viewmodel-paging` — screen contract and paging for balance dynamics
  keys: DCT-59416 · next: chart assembly (MR 6, unkeyed)
```

The keys are what let step 1 of the resume ladder match a branch name to a task
without reading anything else.

- A task joins `Open` when its directory is created.
- **Only the developer moves a task to `Closed`**, with the date. Never do it
  from your own reading of the work.
- It is the first file a session opens when it does not already know which task
  it is on, and the last file it updates when a task's state changes.
- If it disagrees with the directories on disk, reconcile it first and say what
  changed.

## Multiple open tasks

A dependency between two open tasks is recorded on **both** sides — the blocked
one in its `progress.md`, the blocking one in its `plan.md` `Sequencing`. A file
that two open tasks both edit is named in both plans. A task written before its
sibling existed gets the back-reference added when the sibling is created, not
when the collision is discovered.

