# Stage 3 — Audit

Read everything, report findings, fix only what the developer approves. The
checks, in the order they are worth running:

1. **Dead router rows.** Every `session-rules.md` and task-router target
   resolves to a file that exists.
2. **Pointer integrity.** A pointer file exists for each installed companion
   skill and for no uninstalled one. `ls .claude/skills` settles it.
3. **Config drift.** Every row in the table is reflected by the rules, and no
   rule contradicts a row. Common drift: the scratch root moved, optional task
   files were turned on in practice but never recorded, attribution was changed
   in settings but not in the table.
4. **Placement integrity.** For every `## Artifact placement` row: a `local`
   root is still git-ignored (`git check-ignore -v`), a `shared` root has not
   drifted into `.gitignore`, and nothing of a `local` kind is tracked
   (`git ls-files <root>`). **A tracked local artifact is the one finding worth
   interrupting for** — task notes and machine paths are already in the remote
   by the time anyone notices.
5. **Foreign artifacts.** Each `foreign` row names a source and a pinned
   revision, and its files are unmodified since that revision. One edited in
   place is a conflict to report, never something to silently re-mirror.
6. **Unplaced kinds.** Directories on disk that no row covers — invented by some
   session along the way. Propose the row, or propose removing the directory.
7. **`repo-map.md` against reality.** Modules that no longer exist, modules
   missing, and — the usual one — commands that no longer run. Verify the
   commands rather than reading them.
8. **Unfilled `TODO`s**, especially the architecture invariants. Report them as
   open work, not as failures; filling them is a separate task.
9. **Instruction candidates that accumulated.** A subsystem explained inline in
   `.agents/AGENTS.md`, or re-explained across several sessions, has outgrown
   the always-loaded tier.
10. **Skill sync**, where enabled: `scripts/sync-agent-skills.sh --check`.
11. **Size.** If the always-loaded files no longer fit a quick read, say so with
    the line counts and propose what moves down a tier.
12. **Built-in rules.** Each built-in rule's file exists, unless its row says
    `off`. A repository set up before the rule existed has neither: offer it,
    with its parameters, as a fix.
