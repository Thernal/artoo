# 4. Integration and pushing

**Never rewrite a protected or shared branch.** That holds under every strategy
below, and no authorization overrides it.

### Rebase flow (preferred)

Rewriting *your own* task branch is normal here — that is what the strategy is
for.

- `git fetch` immediately before pushing, so the lease is measured against what
  the remote actually holds.
- Push with `--force-with-lease`. **Never bare `--force`.**
- If the lease fails, the remote moved: **stop and report it.** Do not escalate
  to `--force`, and do not retry until you know what moved and why.
- Amend and squash freely among the task's own commits; preserve base history
  and anything that is not the task's.

### Merge flow

A task branch that is merged is not rewritten after it is shared, so **there is
nothing to force-push**. Amend and squash before the first push, and after that
add commits rather than rewriting them.

If a force push looks necessary in a merge flow, that is a signal something else
went wrong — a wrong base, an accidental rewrite, a diverged branch. Stop and
report it rather than forcing.

### Delivered shape

When the configuration says one squashed commit per task, squash the task's own
commits before delivery — rewording any placeholder subjects as part of that
squash — and leave unrelated history untouched. When it says preserve, deliver
the commits as they are; a readable sequence is the point of that policy.

Stop if the worktree holds overlapping user changes, or the remote branch moved
unexpectedly.
