---
name: knowledge-lookup
description: Look up the user's knowledge corpus and kits (nav-kit) BEFORE architecture/auth/infra decisions or building what they may have built; "what did we decide about X", "nav-kit bunu necə edir", "daha önce ne karar vermiştik". Not adding sources.
---

# Knowledge lookup

Reads a personal knowledge corpus from any project. Every command is a git
operation against a repository the machine already has SSH access to.

```
sh <this-skill-dir>/knowledgectl.sh <command>
```

**Dependencies: `git` and a POSIX shell. That is the whole list.** No runtime, no
token, no API — git is already required to reach the corpus at all.

## What the corpus holds, and which one to ask

Three layers, and picking the wrong one is the usual waste:

| Want | Ask | Costs |
|---|---|---|
| Does the corpus cover this subject? | `search <terms>` | ~100 tokens |
| What has the corpus *concluded*? | `threads`, then `thread <slug>` | ~400 tokens |
| The reasoning and the specifics | `get <slug> --section takeaways` | ~300 tokens |
| The whole argument | `get <slug>` | ~1300 tokens |

A **topic** is a subject a note is about. A **thread** is a claim the corpus
itself holds — something no single source said, supported by several notes from
authors who never met, with its qualifications recorded. For a broad design
question ("design a navigation architecture we haven't tried"), threads are the
answer and a pile of note summaries is not.

## Commands

| Want | Command |
|---|---|
| Find anything on a subject | `knowledgectl.sh search <terms...>` |
| The subject vocabulary | `knowledgectl.sh topics [<term>]` |
| What the corpus concluded | `knowledgectl.sh threads` |
| One claim, with evidence | `knowledgectl.sh thread <slug>` |
| One note, or one section | `knowledgectl.sh get <slug> [--section <name>]` |
| Where a claim came from | `knowledgectl.sh cite <slug>` |
| The user's reusable kits | `knowledgectl.sh kits` |
| One kit: what, when, when not | `knowledgectl.sh kit <name>` |
| A kit's file, live | `knowledgectl.sh kit <name> read <path>` |
| Its files · commits · a search | `kit <name> tree [<path>]` · `log [<n>] [<path>]` · `grep <pattern>` |
| Cache state / force refresh | `knowledgectl.sh status` · `sync` |

`search` matches topic **aliases** as well as names, so a near-miss word still
hits — searching "MVI" reaches the state-management topic even with no note named
for it.

### Kit router — which kit for which need

Works with no kit installed; then `kit <name>` for the card, and taking it is skill-manager's `kit install`.

- screens, routes, guards, results, deep links, tabs, back handling → nav-kit
- screen state, intents, effects, loading and domain layering (MVI) → arch-kit
- list or grid loaded page by page, load more, retry → paging-kit
- JSON HTTP calls, token refresh, typed errors → network-kit
- local settings, flags, tokens, secrets (DataStore, Keychain) → storage-kit
- camera, microphone, photo library, notification, location access → permissions-kit
- dialogs, bottom sheets, menus, tooltips, snackbars → overlay-kit
- skeleton and shimmer loading placeholders → shimmer-kit
- pick or take photos, attach files, crop, full-screen image → media-kit
- Firebase: crash, remote config, push, sign-in, app distribution → firebase-kit
- Gradle convention plugins, flavors, signing, Detekt, module reports → build-kit
- package, file and naming rules; code review; building a screen; design-system rules → conventions-kit
- clickable HTML/CSS screens from a brief or idea → design-kit
- Apple Liquid Glass look (HTML spec, SwiftUI/UIKit) or its Android counterpart → liquid-kit
- code design system into a Figma file (variables, styles, components) → figma-kit
- promo, demo or feature video of desktop software → promo-kit

## Prefer `--section`

A whole note is roughly 1300 tokens and most of it is the argument for a
conclusion you can read in 300. Sections are addressed by heading slug
(`takeaways`, `key-idea`, `example`, `connections`, `source`) or by an explicit
anchor id that the note declares. Read the whole note only when the reasoning is
what you actually need — usually when the corpus disagrees with what you were
about to do.


## Index — read when

| When | Read |
|---|---|
| unsure where the cache lives or how to override it (`KNOWLEDGE_CACHE`, `KNOWLEDGE_REPO`) | `references/details.md` (Placement) |
| a search hit is a kit, or you must read a kit's code, docs or history live | `references/details.md` (Kits) |
| offline, a stale-cache message, or how freshness works | `references/details.md` (Freshness) |
| the corpus has nothing, or a claim goes into a commit, PR or document | `references/details.md` (When the corpus has nothing; Citing it) |
