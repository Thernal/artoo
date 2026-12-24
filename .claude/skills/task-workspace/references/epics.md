# epics (moved from SKILL.md, verbatim)

## When a task becomes an epic

A task delivers one merge request. When it starts delivering several, each with
its own ticket key, the unit is no longer the task — it is the merge request.

```text
<scratch>/tasks/<EPIC-KEY or EPIC-local>-<slug>/
  epic.md            # the umbrella goal, the split, and its rationale
  progress.md        # the routing table: one row per request — key, branch, state
  decisions.md       # decisions that span requests
  findings.md
  journal/YYYY-MM.md
  tasks/<TICKET>-<slug>/     # each request is an ordinary task directory
```

Shared material lives at the epic; each request gets a plain task directory with
its own `progress.md`, its own single `merge_request.md`, and a `prev:` pointer.
Use the tracker's epic key when there is one, `EPIC-local-<slug>` when there is
not.

### Fire at the boundary, not at a threshold

**Do not predict the split at planning time.** It is not knowable then: keys
arrive late, and a split is typically rebuilt at least once before it settles.

Instead, promote at the next natural boundary — a new ticket key arrives, a new
branch is cut, a new request is about to start. This matters because the cost of
promoting is not constant. At the boundary it is nearly free: nothing that
exists has to move, only the *new* unit is placed differently. After six merged
requests it is a rewrite of everything already written.

The thresholds only tell you a boundary is worth using, and are counted from the
directory itself:

```sh
grep -rhoE '\b[A-Z]{2,}-[0-9]+\b' <task>/ | sort -u     # two or more distinct keys
```

Two or more distinct ticket keys is on its own enough — a second real key in one
task directory already contradicts one task, one request. Everything else (two
non-backup branches, a `Phases` table that will not fit the cap, more than about
six subtasks) is a soft signal: worth acting on at the next boundary, not worth
acting on alone.

Guard against splitting too eagerly: a second key whose scope does not earn its
own plan — a ten-line follow-up — stays in the task it belongs to.

### Never migrate backwards

Promotion places new units. It does **not** move existing files. The current
directory becomes the epic root exactly as it stands; the next request is born
in `tasks/<KEY>-<slug>/`. Paths that already exist keep working, and accepting
the promotion costs seconds rather than an afternoon — which is the only reason
it will actually get accepted.

### The agent splits; it does not ask

The workspace is git-ignored, local, and a wrong placement is one `mv` away from
undone. Placing a new directory is a routine judgment call, not a
restructuring — make it, then **say what was done in one line** and record it in
`progress.md` and the register. A notification, not a question: the developer can
still reverse it, without a blocking round trip.

Approval is required for exactly one thing: **moving files that already exist**.
That changes paths under the developer's own editor and muscle memory, so it is
proposed with the counted evidence and waits. If it is declined, record the
decline and the numbers it was declined at — and ask again only when the evidence
materially worsens, never on the same numbers.

### The chain is the invariant

What makes free-hand splitting safe is not tidy placement, it is reachability. A
resuming session reads the newest surface and steps backwards only as far as the
question needs, so every unit names the one before it:

```markdown
epic: balance-dynamics-compose
prev: DCT-59362-transaction-list-search
```

So the rule that replaces the approval gate:

> **A new unit directory is not created without its `prev` pointer and its
> register line, written in the same breath.** A misplaced unit is still
> reachable; an unlinked one is orphaned, findable only by scanning
> modification times.

