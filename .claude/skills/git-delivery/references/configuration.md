# 1. Read or resolve the configuration

Read `.agents/workspace.md`. The rows this skill owns:

| Row | Meaning |
|---|---|
| Commit subject | the format a subject must take |
| Subject enforcement | the hook and its pattern, or none |
| Placeholder branch | prefix for work that must never reach the remote |
| Placeholder subject | the token used until a real key or description exists |
| Integration | `rebase` (preferred) or `merge` |
| Delivered shape | one squashed commit, or preserved commits |
| Protected branches | never rewritten, never force-pushed |
| Commit attribution | on/off, and where it is configured |
| Never staged | paths that must not enter a commit |

If those rows are absent, look before asking: a `## Workspace Configuration`
section in `AGENTS.md`, then the repository's own rule files
(`grep -rniE 'commit|branch|force|attribution' AGENTS.md CLAUDE.md .agents`),
then git itself. Only then run the detection below, ask what it cannot answer,
and write the table — creating `.agents/workspace.md` if the repository has no
rule hub yet. Do this **before** the first commit, not after.

A convention the repository already follows wins over a derived one, even when
nothing wrote it down: git history is a record of a decision.

### Detect

```sh
git log --format='%s' -n 100          # subject convention, and how consistent
git log --oneline --merges -n 50      # merge commits on the mainline -> merge flow
ls githooks .githooks .husky 2>/dev/null
grep -rhoE '\^?\[?A-Z.*\{[0-9],\}' githooks/* .githooks/* .husky/* 2>/dev/null
git branch -r --format='%(refname:short)'   # existing prefixes, protected names
git remote show origin | sed -n 's/.*HEAD branch: //p'
```

Report counts, not just labels: "47 of the last 50 subjects are
`<KEY> : text`" tells the developer something a bare classification does not.
A hook that enforces a pattern is decisive — it is a constraint, not a
convention, and every rule below bends to it.

### Ask, with a recommendation

1. **Integration strategy.** Recommend rebase; merge commits on the mainline are
   evidence of a merge flow. This choice decides everything in section 4.
2. **Delivered shape** — one squashed commit per task, or preserved commits.
3. **Placeholder convention** — confirm the derivation in section 3.
4. **Attribution** — see section 5.
5. **Protected branches** — confirm the detected list.
