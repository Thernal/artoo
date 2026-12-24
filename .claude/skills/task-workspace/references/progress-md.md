# progress-md (moved from SKILL.md, verbatim)

## `progress.md`

The handover surface, written for a session that has none of the current
conversation. It is the **only** file a resuming session is required to read;
everything else it points at.

Exactly five headings, and never a sixth:

```text
## Now / Next   ## State   ## Phases   ## Verification   ## Traps
```

**Never add a dated section.** `## Status (2026-09-04, later)` is how this file
turns into a journal, and a journal cannot be trusted to say where the work
stands — the reader has to diff four of them to find out.

**It is overwritten, not appended.** A new session replaces `Now / Next`,
`State`, `Phases` and `Verification` with what is true now. Nothing is kept for
context: narrative goes to `journal/`, defects to `findings.md`, settled
questions to `decisions.md`. A file with two `Now / Next` sections has already
failed at its one job.

### `Now / Next` is written as the work goes

The task's state lives in this file, not in the conversation. A context can be
compacted at any moment and without warning, and the summary that replaces it
keeps what it happens to keep. So this section, first in the file, is always
enough to go on from:

```text
now: <the step in hand, the file or command it is in, how far it got>
next: <the one step after it, concrete enough to start without the conversation>
waiting: <what it waits on, and from whom; left out when nothing>
```

**The test:** a session that has read only this file can take the next step. What
so far exists only in the conversation belongs here in a few words: an approach
just chosen, a check still running and where its output goes, what the developer
just asked for.

- Write it when a step starts or ends, when the developer decides something, and
  before anything long: a full build, a wait, a question to the developer. Not
  after every tool call.
- Edit this section alone, in place, in at most ten lines. The other sections and
  the register keep their own, slower rhythm.
- A finished step leaves it. What it proved goes to `Phases` or `Verification`.
- In an epic, the running step is in the request's own `progress.md`; the epic's
  names the request in hand.

### An older file works as it is

Files written before this section have `## Next action` instead. It is the same
section under its old name: read it as `next:`. The next time you update that
file for work that goes on, replace it with `Now / Next` in place, wherever it
stands, and leave the rest of the file alone. Never keep both, and never open a
closed task to convert it.

### `State` is machine-verifiable, and that is what makes overwriting safe

Appending is a hedge: the file may be stale, but the older truth is still in it.
Overwriting removes that hedge, so the current state must instead be *checkable*
in one command. Every field is something git can confirm:

```text
work: branch feature/DCT-59416-viewmodel-paging @ 96758bed02 · pushed: no · tree: clean
phase: 3 of 5
```

`work:` records where the work physically is, because git alone cannot say which
task a change belongs to. One of:

```text
work: branch <name> @ <sha> · pushed: <yes|no> · tree: <clean|dirty>
work: stash@{0} "<KEY> : <what>" · base <branch> @ <sha>
work: uncommitted on <branch> · no branch cut yet
work: worktree <path> @ <branch>
```

The workspace is the source of truth for `work:`; git is the verifier, never the
other way round. Branches get renamed, stashes get popped, backup branches
multiply — the file records the intent, and the resuming session checks it.

Where a stash holds the work, write the stash message as `<KEY> : <what>` so
`git stash list` resolves to a task on its own.

### The 120-line cap, and what a breach means

`progress.md` stays under 120 lines. When it will not fit, ask **what is
overflowing** — the answer picks the fix, and getting this backwards makes the
skill propose restructuring at every long file:

- **The journal is overflowing** — dated narrative, superseded verification
  numbers, git operation history. Trim it into `journal/`. This is the usual
  case.
- **The state itself is overflowing** — the `Phases` table alone does not fit,
  because the task is tracking several merge requests. That is structural: read
  *When a task becomes an epic*.

`Traps` is the one section that accumulates, and it accumulates slowly: one line
per trap, for things a resuming session would otherwise rediscover the hard way
— inherited breakage, approaches already ruled out and why.

Update the file whenever the answer to "where does this stand" changes — a phase
finishes, a decision lands, commits are made, a verification result moves — and
before ending a session with work still open. **A stale `progress.md` is worse
than none, because the next session trusts it.**

