# Placement, kits, freshness, misses and citing

## Placement

**This skill writes nothing into the project being worked in.** Its only artifact
is a read cache outside every repository:

| Kind | Default root | Visibility | Ownership |
|---|---|---|---|
| Corpus read cache | `${XDG_CACHE_HOME:-~/.cache}/knowledge-corpus/` | local | foreign — the corpus repo, pinned to a commit |
| Kit mirrors | `${XDG_CACHE_HOME:-~/.cache}/knowledge-corpus/kits/` | local | foreign — each kit repo, at its HEAD |

The cache is one copy per machine rather than per project, because the corpus is
the same for all of them. Override with `KNOWLEDGE_CACHE`; point at a different
corpus with `KNOWLEDGE_REPO`. Nothing is committed anywhere, so there is no
placement row for a consuming project to override.

## Kits: the user's own code

`search` also lists **kits** — repositories of the user's reusable code that apps
copy (nav-kit: Compose Multiplatform navigation). A kit hit means *they already
built this*: before designing navigation, guards or deep links from scratch in a
project that fits the kit, say that the kit exists and what its card says it is
for and not for. Taking it into the project is skill-manager's `kit install`, not
this skill's.

`kit <name> read|tree|log|grep` reads the kit repository itself, live — the
answer to "how does nav-kit do X" is in its `navigation/api/README.md` and its
code, and the reason is usually in `log`. Only what is read is transferred.


## Freshness, and working offline

Every command first asks the remote for its default-branch commit — one
`git ls-remote`, no clone. If it matches the cached copy, nothing is fetched and
the command is local. This is deliberately *not* the per-skill version-ref scheme
`skill-manager` uses: a corpus only needs "is my copy current", which `HEAD`
answers with nothing to publish, and therefore nothing anyone can forget to
publish.

When the remote is unreachable and a cache exists, the command answers from cache
and says so on stderr. It never silently serves a stale answer, and it never
fails a question it could still answer.

The fetch is shallow, blobless and sparse, restricted to `notes/` and `kits/`. The corpus's
`raw/` directory is its audit trail of full source captures and is never needed
to answer a question, so it is never transferred — which is what keeps the cost
flat as the corpus grows.

## When the corpus has nothing

Say so and carry on with the task. A miss means either the corpus genuinely does
not cover this, or it uses different words for it — and the second case is worth
reporting to the corpus so the wording becomes an alias. Do not treat a miss as a
reason to stop, and do not pad an answer with corpus material that only loosely
matches; the value of this corpus is that its claims were actually read and
judged, and diluting them with near-misses spends that.

## Citing it

Notes are syntheses, not sources. When a claim from here ends up in a commit
message, a PR description or a document, cite the original with
`knowledgectl.sh cite <slug>` — the note names the publisher URL, and merged
notes list every source they absorbed.
