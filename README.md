<div align="center">

<img src="assets/icon.png" width="112" alt="Artoo">

# Artoo

**Review commits, branches, merge requests and what your coding agent changed — in one desktop app.**<br>
No IDE to open, no worktrees to create.

[![Latest release](https://img.shields.io/github/v/release/Thernal/artoo?display_name=release&label=latest&color=4c8bf5)](https://github.com/Thernal/artoo/releases/latest)
[![CI](https://github.com/Thernal/artoo/actions/workflows/ci.yml/badge.svg)](https://github.com/Thernal/artoo/actions/workflows/ci.yml)
![macOS](https://img.shields.io/badge/macOS-universal-6e7781?logo=apple&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-x64-0078d4)
![Linux](https://img.shields.io/badge/Linux-x86__64-e9a23b?logo=linux&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-GPUI-b7410e?logo=rust&logoColor=white)
[![License: MIT](https://img.shields.io/badge/license-MIT-2da44e)](LICENSE)

[**Download**](https://github.com/Thernal/artoo/releases/latest) ·
[What's new](CHANGELOG.md) ·
[Report a problem](https://github.com/Thernal/artoo/issues/new)

</div>

![A commit of a branch in Artoo: its versions, commits and changed files on the left, the split diff with the changed words marked on the right](.github/readme/review.png)

## At a glance

| | | What you can do |
|:-:|---|---|
| 🔍 | **Review any diff** | a commit, a branch, the working tree or any two revisions — every file in one scroll, each marked reviewed as you go |
| 🔀 | **Merge and pull requests** | GitLab's and GitHub's, grouped by what each needs from you; discuss on the lines, approve, submit a review, merge, create one |
| 🕘 | **Versions of a branch** | after an amend, a rebase or a force push: what changed between two versions, without the rebase's noise |
| 🤖 | **Comments for your agent** | write them on lines, files or folders; Claude Code, Codex or Antigravity changes the code and answers each one |
| 📥 | **Inbox** | mentions, review requests, replies and your agents' answers in one list, answered in place |
| 🗂️ | **Code** | the project's tree at the working tree, a branch or a commit; files open as tabs, Markdown rendered, Mermaid drawn |
| 🎨 | **Made yours** | five themes and your own, any installed face for the interface and the code, every key rebindable (Artoo, Android Studio or VS Code keys), zoom |

Artoo reads your repository and writes to it only when you press: a file staged, a commit, a stash in the working
tree; it never checks out ([what it writes](#in-detail)).

## Works with

| | |
|---|---|
| **Code hosts** | GitLab (gitlab.com and self-managed) · GitHub (github.com and Enterprise) |
| **Coding agents** | Claude Code · Antigravity CLI · Codex (limited) |
| **Systems** | macOS 12+ (Apple silicon and Intel) · Windows x64 · Linux x86_64 (X11 and Wayland) |

## Install

On **macOS**, in Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/Thernal/artoo/main/install.sh | sh
```

It puts the newest Artoo in Applications, its signature checked, and macOS opens it without asking.

Or download the file for your system from the [latest release](https://github.com/Thernal/artoo/releases/latest):

| System | File | |
|---|---|---|
| macOS | `Artoo-<v>-macos.dmg` (or `.zip`) | drag Artoo to Applications |
| Windows | `Artoo-<v>-windows-x64.zip` | unzip, run `Artoo.exe` |
| Linux | `Artoo-<v>-x86_64.AppImage` | `chmod +x`, then run it — or the `.tar.gz` with a desktop file |

> [!NOTE]
> The builds are not signed with Apple's or Microsoft's certificates. A build downloaded in a browser is refused by
> **macOS** at its first open: System Settings → Privacy & Security → Open Anyway (or
> `xattr -dr com.apple.quarantine /Applications/Artoo.app`); one from the command above is not. **Windows**
> SmartScreen asks: More info → Run anyway.

Artoo tells you when a newer release is out, with what is new in it (Settings → About → Check for updates). On macOS
**Update** downloads it, checks its signature and puts it in place at the next restart; on Windows and Linux Download
opens its page. Nothing is downloaded before you press.

**Coming from GitLance?** Artoo is its new name. The first start brings over what GitLance remembered — tokens,
marks, settings, keys — and leaves GitLance's own as it was; Set up → Agents connects your agents again under
the new name.

## Your agent in the loop

```mermaid
flowchart LR
    A["💬 You comment<br/>on a line, file or folder"] --> B["📤 Send to a chat<br/>⌥⌘A"]
    B --> C["🤖 The agent<br/>changes the code"]
    C --> D["↩️ It answers each comment<br/>or asks back with a form"]
    D --> E["✅ You resolve<br/>or reopen it"]
    E -.-> A
```

Comments for your agent are purple and stay on your machine; comments on a merge request are orange and go to
GitLab or GitHub. Several chats can work at once, each in its own worktree — a note goes to the chat working on
its branch.

## Merge requests, by whose turn it is

| 🔵 Waiting on you | ⏳ Waiting on others | 👤 Yours | 🟢 Done |
|---|---|---|---|
| asked of you, or pushed or answered since you wrote | you commented, or someone else is still to review | opened by you: who it waits on | you approved it |

Each row says why in one line — the pipeline, approvals, size, open threads, conflicts — and whose turn it is.
Display ▾ groups by author instead, or not at all, and sorts by size.

⌥↓ opens the next one waiting for you. Merged and closed requests are a click away.

## In detail

<details>
<summary><b>🧭 Spaces and navigation</b></summary>

Four spaces in the menu on the left (⌃⌘1…4), each keeping the page it was left on:

| Space | What is in it |
|---|---|
| **Inbox** ⌘⇧N | GitLab to-dos or GitHub notifications, new replies where you wrote, your discussions resolved by someone else, your agents' answers — All · Mentions · Agents · Reviews. Reply (r), resolve, mark done (e) in place. |
| **Code** | the project's tree at the working tree, `HEAD`, a branch or a commit. Files and folders open as tabs, the ones you pin kept first, through every close and a restart; a folder in the path lists what is beside it; a file is highlighted, Markdown rendered. A folder that is not a git repository opens too. |
| **Branches** | the working tree's changes first, then local branches with ahead / behind the main line and their request. A branch opens as Commits · Changes since it forked. |
| **Merge requests** | the groups above; a request opens as Overview · Commits · Changes. |

Several repositories at once — a rail of projects, tabs in the title bar or projects in the menu (⌘T, ⌘1…9);
the session comes back on the next start, and a project can have its own name and colour. ⌘K searches
everything (files ⌘P, commits ⌘⇧C, branches ⌘⇧B, requests ⌘⇧R, actions ⌘⇧P); a pasted GitLab or GitHub link
opens in the app. A two-finger swipe right or left on a page, ⌘[ ⌘] and a mouse's side buttons go back and forward
through every page seen and every jump inside one (a file, ⌘P, a line), esc goes one page up; ⌘E lists what is open, then the places you chose. A request only looked at is one italic row the next one
replaces.

</details>

<details>
<summary><b>🔍 Reviewing a diff</b></summary>

- Every file in one scroll, or one file at a time (⌥A). **v** marks a file reviewed and moves to the next
  unread one; marks are kept per commit, range or request and reset when the file changes.
- View options, in the toolbar and the View menu, remembered between runs:

  | Option | Key | |
  |---|---|---|
  | Split · Unified | ⌥U | side by side, or one column |
  | Lines · Words · Structural | ⌥D | git's line diff, changed words marked, or [difftastic](https://difftastic.wilfred.me.uk)'s syntax-aware diff (`brew install difftastic`) |
  | Wrap | ⌥Z | long lines wrap, or scroll sideways |
  | All lines | ⌥E | every unchanged line, or three around each change |
  | Hide whitespace | ⌥W | whitespace-only changes count as unchanged |

- The working tree against `HEAD` — staged, unstaged and untracked together — refreshed when a file changes.
- Any two revisions compared (⌥⌘C), or from the terminal: `artoo main..feature` as `git diff` compares them,
  `artoo main...feature` since they parted, `artoo .` for the folder. ⌘K → Install the artoo command writes it, once.
- The files viewed already left out of the list (the eye over it), and a commit found by what it changed:
  `text:retryCount` in the commits' search, beside `author:`, `path:` and `since:`.
- A link to what is on screen copied without the browser (⌥⇧⌘C), or from a merge request's, a branch's or a
  commit's right click.
- Images as 2-up, Swipe or Onion skin; an SVG as image or source; a changed Markdown file rendered, its Mermaid diagrams drawn before and now, with its
  changed blocks marked.
- **Zen** (⌘.): the diff alone; ⌥⌘. shows one file at a time at a reading width.
- ⌘F finds in every file, ⌥⌘F in the whole diff, both with regular expressions; ⌥⌘B shows who wrote each line;
  ⌘⇧O lists the declarations; F3 bookmarks a line; lock and generated files fold.

</details>

<details>
<summary><b>🕘 Versions of a rewritten branch</b></summary>

When a branch — typically a single commit — was amended, rebased or force-pushed, Artoo lists its earlier
versions and diffs any two of them:

- an unchanged base: a plain diff between the two versions;
- a moved base (rebase): the two patches are compared, so upstream changes do not show up as noise.

Earlier versions come from the reflogs of the branch and its remote-tracking ref, so Artoo sees the
versions this machine has seen — its own amends and rebases, and every fetch. The background fetch, on for
every repository with a remote, is what brings other people's pushes in. Versions expire with the reflog
(90 days by default).

</details>

<details>
<summary><b>🔀 Merge and pull requests</b></summary>

- Discussions on the lines — replies, reactions, editing and deleting your own notes, resolving (⇧N ⇧P walk
  them, r replies, x resolves, e edits); `@` lists people and `:` lists emoji while you write.
- Pending comments and Submit review (⌘⇧↵): Comment, Approve (a), Request changes (GitLab 17+).
- Merge beside Approve: what stands in the way and where it is fixed, Rebase when that is what is missing, merge
  when the pipeline succeeds; the card sends the head you have, so a push after it is refused.
- The pipeline or checks, approvals, and the reviewers with where each stands.
- What changed since the version you viewed; a comment written on an earlier version is drawn at its line now,
  with that line's history version by version.
- Creating one (⇧⌘M): the target's template, reviewers from CODEOWNERS, labels, milestone, draft, squash. Reviewers,
  labels, milestone and the target branch change later from its Overview; Close is in ⋯.

**Tokens.** GitLab needs one with the `api` scope (`read_api` to only read); GitHub a classic token with the
`repo` scope. With none for the host, Merge requests lists the ways in this computer offers, easiest first, each
with the account it signs in as: the GitLab or GitHub CLI's token (`glab auth login`, `gh auth login`) or the one
git keeps, used where they are; one made with your SSH key (GitLab, renewed by Artoo); one copied once from a
JetBrains IDE signed in to the host (macOS); or one made on the host's page and pasted. Settings → Merge requests
changes the way in use. `GITLAB_TOKEN`, `GITHUB_TOKEN` / `GH_TOKEN` and `~/.config/gitlab-token` are read too.

</details>

<details>
<summary><b>🤖 Agents</b></summary>

A comment for your agent goes at once to the chat its pill names (⌘↵), or waits with your drafts (⇧⌘↵) until you
send them together (⌥⌘A). The agent
changes the code and answers each comment, or asks back with a form (pick one, confirm, a plan, versions of
code…) answered with a click or a key; you resolve or reopen it. The Agents window (⇧⌘A) lists the chats and
their notes, and a file another chat is changing says so over its diff.

| Agent | Setup |
|---|---|
| **Claude Code** | Settings → Agents → Connect adds Artoo's MCP server to every Claude Code profile, with a `artoo` skill telling the agent when to open its changes for you. A hook in the profile keeps each chat listening in the background, with no messages in it, and wakes it when comments arrive; after four hours without a message the chat sleeps, and your next message there wakes it, with what you sent meanwhile. Disconnect takes it all out again. |
| **Antigravity** (its CLI, `agy`) | Settings → Agents → Connect adds Artoo's MCP server, its skill and a hook. At your next message a chat starts Artoo's watcher in the background and is woken when comments arrive; Antigravity asks you before it runs that command and Artoo's tools, unless its rules allow them. Disconnect takes it all out again. Not seen: the Antigravity desktop app. |
| **Codex** (limited) | `codex mcp add artoo -- <Artoo> mcp`. A Codex running in a terminal in the project then listens by itself. Not seen yet: Codex in VS Code or the Codex app. |

</details>

<details>
<summary><b>⌨️ Keys</b></summary>

On Windows and Linux ⌘ is Ctrl. Every key can be rebound in Settings → Keyboard; **?** shows them all.

| | | | |
|---|---|---|---|
| ⌘K | search everywhere | ⌃⌘1…4 | Inbox · Code · Branches · Merge requests |
| v | file reviewed, next | ⌥↓ | next request waiting for you |
| ⇧N ⇧P | next / previous discussion | r · x · e | reply · resolve · edit |
| ⌘⇧↵ | submit review | ⌥⌘A | send comments to your agent |
| ⌘. | zen | ⌥⌘B | who wrote each line |
| ⌘[ ⌘] | back · forward | ⌘+ ⌘− ⌘0 | zoom the interface |

</details>

<details>
<summary><b>🎨 Appearance</b></summary>

- Graphite, Linear and One Dark, each dark and light; other themes come as plugins or your own JSON, with an
  editor that checks contrast. A theme plugin is JSON alone, shared on GitHub and installed from Plugins → Discover.
  The code can follow the window or use another theme. Islands or flat panes.
- File and folder icons in colour (IntelliJ's), replaceable by your own in the data folder's `icons/`.
- A narrow window folds the menu to icons, then the side panel into a drawer; tool windows float.
- Folds and panes move on springs; Settings → Appearance → Animations, or the system's reduced motion, stops them.

</details>

<details>
<summary><b>🐞 Report a problem</b></summary>

Help → Report a Problem… (⌥⌘/) writes a title and a description; the version always goes, the system, the
log's last lines and a picture of the window are ticked to begin with, and the preview is the issue as it will
be filed. Home paths, hosts, project names, tokens and e-mail addresses are taken out before it leaves.

</details>

<details>
<summary><b>🔒 What Artoo writes</b></summary>

Artoo reads git state; it never checks out, merges, rebases or creates worktrees. What it does write:

- in the working tree, a file's box stages or unstages it, Commit commits what is staged (your hooks run) and Stash
  stashes every change, its Undo popping that stash — each only when you press it; an agent can only draft a commit;
- the last commit amended or, not pushed yet, undone with its changes kept; a file's changes discarded; a stash brought
  back; Pull, fast-forward only — each only when you press it, never for an agent;
- the background fetch (Settings → Repository turns it off for one) writes remote-tracking refs and objects;
- a request whose branch is not here (merged and deleted, closed, a fork's) has its head fetched once to
  `refs/artoo/requests/<n>`;
- a clone from the welcome window runs your own `git clone`;
- a comment posted to a merge request goes to GitLab or GitHub, not to the repository.

Settings, the session, themes and comments for agents are kept in `~/Library/Application Support/Artoo/`
(Windows `%APPDATA%\Artoo`, Linux `~/.local/share/artoo`).

</details>

## Why another app

Fork, Sublime Merge and Zed's git panel show diffs, but none compares the versions of a force-pushed branch,
tracks what was reviewed, or sends comments back to an agent.

## Built with

| | |
|---|---|
| UI | [GPUI](https://www.gpui.rs), Zed's GPU-accelerated framework |
| Git | `git2` (libgit2, vendored), read-only; the `git` CLI only to fetch and clone |
| Diagrams | `mermaid-rs-renderer`, Mermaid laid out and drawn with no web view |
| Highlighting | `tree-sitter` for Kotlin, Java, Rust, Swift, TypeScript, JavaScript, Go, Python, JSON, YAML, Markdown; `syntect` for the rest |
| Requests | GitLab's REST API, GitHub's REST and GraphQL |
| Agents | an MCP server on stdio in the same binary (`Artoo mcp`) |

## Building from source

Needs a stable Rust toolchain (`rustup`); on macOS Xcode's command-line tools, on Linux the X11, Wayland, Vulkan
and font headers (`.github/linux-deps.sh` installs them on Debian and Ubuntu).

```sh
./run.sh               # release build; opens the tabs of the last session
./run.sh <path>        # opens only <path>
./run.sh --debug       # a debug build, faster to compile
./bundle.sh            # wraps the release build in target/Artoo.app
```

<details>
<summary><b>Releases (for maintainers)</b></summary>

CI (`.github/workflows/ci.yml`) runs fmt, clippy and the tests on macOS, Windows and Linux for every push. A
`release/v*` tag whose version is `Cargo.toml`'s runs `release.yml`, which builds every system and attaches the
files to a GitHub release. A release's notes are its section of `CHANGELOG.md`, then its commits by kind
(`.github/release-notes.sh`); a tag whose version has no section fails before anything builds.
`release-notes.yml` (run by hand) writes the notes of releases already made again from `CHANGELOG.md`.

</details>

## License

[MIT](LICENSE)
