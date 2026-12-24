# 5. Attribution

Whether a co-author trailer and a session URL appear in commits and merge
requests is a **harness setting, not a prose rule**: `attribution` in
`.claude/settings.json` (which deprecates the older `includeCoAuthoredBy`
boolean; `attribution.sessionUrl` controls the session link separately).

Ask the developer once, then read the current schema and write it — through the
`update-config` skill where available — rather than hardcoding keys from this
file; this setting has already been renamed once. Record the outcome in the
config table.

When attribution is off, say so plainly in the configuration and note that **it
overrides the harness default**, so a session carrying an attribution
instruction knows which one wins. Merge request descriptions follow the same
setting; the reviewer-facing write-up belongs in the task workspace's
`merge_request.md`, not repeated in the commit.
