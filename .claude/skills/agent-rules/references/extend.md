# Stage 2 — Extend: route a new rule

A rule arrives — from a repeated mistake, from the `doc-feedback-loop`, or
because the developer says so. The work is deciding **which tier it belongs to**,
not writing it down wherever the conversation happens to be.

Apply the four-way test:

| Where it belongs | Test |
|---|---|
| `.agents/AGENTS.md` | every session must respect it, whatever the task |
| an instruction | needed only for one class of task, procedural, specific to this repository |
| a skill | a procedure that would still be valid in a different repository |
| `docs/` | the audience is a developer, not an agent |

Then:

1. **If it belongs to an installed companion skill's area, do not write it
   locally.** A local rule about commit subjects or task files diverges from the
   skill the moment either changes. Report it upstream instead
   (`skillctl.sh report <skill> --title … --body …`) and say that is what you
   did.
2. Write it in the file the test chose. Add a `session-rules.md` row only when a
   new `session/*.md` file was created; add an `.agents/AGENTS.md` task-router
   row only when a new instruction was created.
3. If the rule implies a setting — a path, a naming convention, an on/off
   choice — add the row to the config table too. A rule whose parameter lives
   only in prose cannot be read by a skill.
4. **If it introduces a new kind of artifact, add a `## Artifact placement`
   row** before anything writes one: root, visibility, ownership. A kind that
   gets written before it is placed lands wherever the first session guessed,
   and a `foreign` kind written without provenance cannot be updated later.
   Put the row in the shared table when it is part of the team contract, in the
   local one when the path must not leave the machine.
5. **Keep the always-loaded set short.** `AGENTS.md` plus `.agents/AGENTS.md`
   are paid for by every session. When they grow, the excess moves down a
   tier — that is a normal outcome of this stage, not a failure.
