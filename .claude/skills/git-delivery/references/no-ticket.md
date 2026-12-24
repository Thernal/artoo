# 3. Work with no ticket yet

A branch whose work has no ticket or no final description still needs commits,
and those commits must be impossible to deliver by accident.

**Derive the placeholder from what the repository enforces**, then show the
derivation and let the developer override — an already-established token wins
over a derived one:

| Enforced subject rule | Placeholder branch | Placeholder subject |
|---|---|---|
| none | `draft/<slug>` | `draft: <description>` |
| Conventional Commits | `draft/<slug>` | `chore(draft): <description>` |
| ticket key, e.g. `[A-Z]{2,}-[0-9]+ : ` | `draft/<slug>` | `DRAFT-0 : <description>` |
| some other hook pattern | `draft/<slug>` | the shortest token that satisfies the pattern and is obviously not a real one |

The placeholder has three jobs, and a candidate that fails any one of them is
the wrong token: it must **satisfy the hook** (a rejected commit is not a
workflow), it must be **obviously not real** so it cannot pass review unnoticed,
and it must be a **single fixed string** so `git log` can be grepped for it.

Rules:

- A placeholder branch is **local-only and is never pushed**, regardless of any
  delivery authorization already given. If its work must reach the remote,
  branch from it and push the new branch — and only when the developer asks for
  that specific push.
- **Before pushing any branch, scan its history for placeholder subjects**
  (`git log <base>..HEAD`). They travel: a branch cut from a draft branch
  carries them along. If the real key or description is now known, reword every
  one of them before pushing. If it is not, stop and ask — never push a
  placeholder subject, and never invent a key to replace it.
