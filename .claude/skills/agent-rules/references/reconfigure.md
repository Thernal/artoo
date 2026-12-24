# Stage 4 — Reconfigure

Changing a recorded setting is this stage, not a fresh setup. It must:

1. read the existing `workspace.md` and present it as the current state;
2. ask only about what is changing;
3. rewrite the table and **only the rule files affected by the changed rows**;
4. before overwriting any generated file, diff it against what this skill would
   have written — if it has been edited by hand since, show the difference and
   ask, rather than discarding someone's work.

Turning a built-in rule off sets its row to `off` (kept, so an audit does not
offer it again), deletes its `session/` file, or its section at the minimal tier,
and its router row. Its artifacts stay: an off novelty report leaves the
register where it is.

The common cases are the ones called reversible above: a project that starts
without a tracker and later adopts one, or starts pushing directly and later
moves to merge requests.
