---
name: artoo
description: Show the reviewer your changes in Artoo without being asked, with your comments on them — after a commit; after a branch is made or rewritten (squash, rebase, cherry-pick, reword); after review comments are addressed; before asking the reviewer to look or to approve. Use whenever Artoo's MCP tools (open_changes) are here and one of these has just happened, a local branch not pushed yet included.
---

# Show your changes in Artoo

Artoo is the reviewer's diff app. The reviewer reads your work there, and sees it only when you open it.

## When

Without being asked, right after:

- a commit;
- a branch made or rewritten: a squash, a rebase, a cherry-pick, a reworded commit;
- review comments addressed (after `address_comment`);

and before you ask the reviewer to look or to approve. A local branch not pushed yet counts: the reviewer reads it in
Artoo before anything is pushed.

## How

Call `open_changes`:

- your branch against its base (`head` the branch, `base` left out for the main line), or `working_tree: true` when
  nothing is committed;
- `general`: a general comment on the whole — what the changes do, in a few sentences;
- `comments`: one on each file whose change the diff alone does not explain — why this way, what you left alone,
  what to look at closely — on a line the change leaves in that file.

They are comments as the reviewer's are, begun by you: the reviewer replies to them in Artoo, and a reply comes back
as a review comment. To comment on changes already opened, call `comment_changes`. When a tool says Artoo is not
running, call `open_artoo` first.

## The reviewer's comments

They reach this chat by themselves: Artoo's hook in this Claude Code profile runs its watcher in the background and
wakes the chat when some arrive. Do not start `agent-watch` yourself, and never with the Monitor tool. Only when the
artoo server's instructions tell you to start it (a profile without the hook), run it with Bash and
`run_in_background`.
