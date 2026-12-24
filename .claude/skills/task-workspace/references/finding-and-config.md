# finding-and-config (moved from SKILL.md, verbatim)

## Finding the workspace

**Never ask where tasks go until you have looked.** A repository that already
has a scratch convention gets its own convention used, not a second one created
beside it. Work down this ladder and stop at the first step that answers:

1. **The configuration**, wherever the project keeps it — `.agents/workspace.md`
   when shared, `<scratch>/workspace.md` when local, both when split. Read both
   if both exist: **the local table wins on a conflicting value**, because where
   a directory lives on this machine is this machine's business. The entry point
   usually names it.
2. **A `## Workspace Configuration` section in `AGENTS.md`** — the same table at
   the minimal tier.
3. **The repository's own rule files.** Grep them for a scratch path before
   assuming there is none:
   ```sh
   grep -rniE '\.misc|scratch|\.idea/\.misc|tasks/' \
        AGENTS.md CLAUDE.md .agents .cursor 2>/dev/null | head -20
   ```
4. **An existing `tasks/` directory on disk.** If one exists, read the
   directories in it: their naming *is* the convention, whether or not anything
   wrote it down.
   ```sh
   find . -maxdepth 4 -type d -name tasks -not -path '*/node_modules/*' 2>/dev/null
   ```
5. **A scratch-shaped ignored directory** — `.misc`, `.scratch`, `.local`,
   `.notes`, `.idea/.misc`, or whatever the repository ignores:
   ```sh
   git status --porcelain --ignored=matching -- . | awk '$1=="!!"{print $2}'
   ```
6. **Only now, ask** — the three questions below.

Whatever the ladder returns, **verify it before writing into it**:

```sh
git check-ignore -v <path>
```

A directory git tracks is not a scratch root, however scratch-shaped its name
is. If the verification fails, say so and fall back to the question rather than
creating a task directory git will commit.

When the answer came from steps 3–5 rather than from a config table, **record
it** so the next session skips the ladder: extend the existing configuration if
there is one, or create the local one with the rows this skill owns. Discovery that is not
written down is repeated.

## Configuration

The rows this skill uses:

| Row | Used for |
|---|---|
| Scratch root | where `tasks/` lives |
| Task naming | `<TICKET>-<slug>` or `YYYY-MM-DD-<slug>` |
| Task register | the register filename, or none |
| `merge_request.md` | whether the reviewer description is drafted here |
| `assets/` | whether the task directory holds supporting files |
| Remote tracker | whether a ticket description is fetched and preserved |

Ask only what the ladder could not answer:

1. **Scratch root**, when nothing ignored exists. Propose adding `.misc/` to
   `.gitignore` — show the exact line and get approval. If that is refused, list
   what git already ignores and nest under one of those, preferring an IDE
   directory over a build output that tooling wipes.
2. **Ticket keys.** If tasks arrive with a tracker key, naming is
   `<TICKET>-<slug>`; otherwise `YYYY-MM-DD-<slug>`. This is decided per task,
   not per repository — a repository can use both.
3. **`merge_request.md` and `assets/`** — on or off, both reversible later.

When the repository has a rule hub, `agent-rules` writes that table instead, and
this skill only reads it.

Whatever this skill records goes in the table the project's placement section
points at — never a second config file beside an existing one.

