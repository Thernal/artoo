# task-and-plan (moved from SKILL.md, verbatim)

## `task.md`

- A header naming what this task is part of: `epic:` when it belongs to one, and
  `prev:` naming the task it follows. See *The chain is the invariant*.
- `Request` — what the developer asked, in the agent's own words, with anything
  implied made explicit. Where a tracker supplies the description, preserve it
  verbatim; never invent missing ticket content, and say so when the tracker is
  unreachable.
- `Goal` — the end state, in one or two sentences.
- `Scope` — what is in, and *explicitly* what is out.
- `Done when` — the verification that proves the task finished: commands,
  checks, artifacts.
- `Status` — `Planning` / `Awaiting answers` / `In progress` / `Done` /
  `Abandoned`, kept current.

## `plan.md`

- Ordered phases, easiest to hardest. Each states what changes, why, which
  files, and how it is verified.
- `Risk` and `Rollback` for anything touching build logic, routing, networking,
  persistence, or release configuration.
- `Decisions` — the answers that shaped the plan, mirrored from `decisions.md`
  where they changed the approach. **The plan, not the question file, is where a
  decision is read from later.**
- `Sequencing` when another open task depends on this one, or it on another.
- `Delivery` — one line, and it is a **stance, not a forecast**: *one merge
  request until evidence says otherwise*. Do not estimate how many merge
  requests the work will need. That number is not knowable at planning time, it
  arrives with the work, and a wrong estimate written down early is worse than
  none because the split is then measured against it.
- `Model and effort` — close the plan with it, see below.

### Model and effort

End `plan.md` with a recommended model, a reasoning effort, and one or two lines
of justification drawn from three axes: how mechanical the work is, how much
ambiguity survives the plan, and how much a mistake would cost.

- Bounded, mechanical, fully specified → the cheaper model, lower effort.
- Ordinary feature or defect work → the middle tier, medium to high effort.
- Cross-module migration, security-sensitive change, or work where the plan
  itself is uncertain → the strongest model, high effort.
- Recommend separately for **planning** and for **implementing** when they
  differ, and name the condition that should escalate implementation back up —
  usually "execution exposed ambiguity the plan did not have".

Two constraints, and both matter more than the recommendation itself:

- **Name identifiers that exist in the runtime actually executing this task.**
  Read them from the runtime; a remembered "latest" alias is wrong more often
  than it is right, and a plan naming a model that does not exist is worse than
  a plan naming none.
- **This is planning metadata, not an action.** Do not switch the active model
  as a side effect of writing it down. The developer changes runtimes and
  models themselves.

Revisit the recommendation when execution contradicts it, and record the change
with its reason — a plan whose model line was never revisited after the work
turned out to be twice as ambiguous taught the next task nothing.

