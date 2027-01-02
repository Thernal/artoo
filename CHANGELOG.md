# Changelog

What is new in each release of Artoo. A release's notes on GitHub are its section here, then its commits
(`.github/release-notes.sh`); a release tag whose version has no section here does not build. Write what changed
for someone using the app, not for someone reading the code; the commits follow anyway.

## 2.10.1 — 2027-01-02

- **A panel hidden with ⌘J keeps its name in the folded menu.** With the menu folded and opened by a hover, its row had
  the icon and no word.
- **An agent's tools answer at once.** Each call after the first waited up to two seconds.
- **What an agent offered stays under its question.** Answered with words of your own, its choices went under your
  message; now they come right after what it asked, then your words, and what it had ticked is not shown as your pick.
- **A menu's tick is at its right end**, in every menu, the plugins' too: the left has no empty column any more, and a
  count or a branch keeps its place beside the tick.
- **A tour's card is where you look.** ⌘K's second step stands beside the search field, where it was in the window's
  far corner; the others are right under what they light, or in the middle.
- **Settings → Agents**: the head of the commands by hand stays in place as they fold and open.

## 2.10.0 — 2027-01-02

- **A file named in a comment opens.** A path in an agent's answer, a comment or a description — `/tmp/preview.png`,
  `~/notes/plan.md:12`, `build/preview/Login.png` — is a link while the file is on this computer: a picture opens whole
  over the page, any other file in Code at its line. A path to a file that is not there stays plain words.
- **Shift picks every open page, from the first to the last.** The file open in Code was left out, so a pick that ended
  on it opened it instead. It closes with the others, and its × closes it from any page, where it closed the page on
  screen.
- **Big repositories are lighter.** Your changes open and follow an edit about twice as fast, as every file on the disk
  is looked at once where it was two or three times; and Code no longer reads the whole project again at each edit,
  only when files come or go.
- **A pushed merge request opens at its new commits.** One whose branch is not on this computer was fetched once until
  Artoo was started again, so a push after that was not there.

## 2.9.2 — 2027-01-01

- **A plugin that is not for your system says so.** Discover said only that there was no build yet; it now names the
  systems the plugin is for.
- **A GitHub notification you open stays read, and one you are done with stays gone.** GitHub took both, and Artoo
  said "Not marked read" and put it back in the Inbox.

## 2.9.1 — 2026-12-31

- **The discussions of a GitHub pull request are back.** GitHub refused what Artoo asked for them, on every pull request,
  since 2.1.0; they load now, with their reactions.
- **On GitHub, 👍 and 👎 are shown** as the other reactions are, and a pending comment's text can be changed.

## 2.9.0 — 2026-12-31

- **A link to any place in Artoo.** `artoo://` links open a page at a line: a merge request, a comparison, a commit, the
  working tree, a file, a plugin's page. Copy one from ⌘K (Copy Artoo link), a page's right click in the menu, or a line's
  right click in a diff. It opens from anywhere on the computer, in ⌘K, in a comment, with `artoo <link>` in the terminal,
  and your agent can open one too. The link works for everyone who has the repository.
- **A page that is gone opens what is left of it**: the file at its line as it is now, and says so.

## 2.8.0 — 2026-12-31

- **Artoo updates itself on Windows and Linux too.** Update downloads the newer version, checks that it is Artoo's own and
  puts it in place when you press Restart to update, or when you quit: the folder you unpacked it to, where your own files
  stay as they are, or the AppImage. Where Artoo may not write, Download is there as before. Coming to this version is the
  last time by hand.
- **Download on the card of a newer version has no icon.**

## 2.7.0 — 2026-12-31

- **Artoo updates itself on macOS.** Update on the card of a newer version downloads it, checks that it is Artoo's own and
  puts it in place when you press Restart to update, or when you quit. If it cannot, the card says why and still has Download.
  Nothing is downloaded before you press. Windows and Linux go on with Download.
- **Install on macOS with one line in Terminal**, and macOS opens Artoo without asking:
  `curl -fsSL https://raw.githubusercontent.com/Thernal/artoo/main/install.sh | sh`. The same line brings an older Artoo up to
  date: Update is there from this version on, so coming to it is the last time by hand.

## 2.6.0 — 2026-12-31

- **Antigravity, Google's agent in the terminal (`agy`), works with Artoo** as Claude Code does: Connect in Settings → Agents
  or Set up, and a chat gets your comments, shows you its changes and answers. Antigravity asks you before it runs Artoo's
  watcher and tools, unless its rules allow them.
- **Notifications come at the top right.** The newest is on top and whole; the older ones go under and behind it.
  Their buttons are always at the bottom, and the words have the whole width. ⋯ is gone from
  them: what notifies you is changed in Settings → Notifications.
- **A token that ended says so where you look.** An amber band over the merge requests, the Inbox and a request's page names
  the host and has Sign in; it was a small glyph in the bar.
- **Signing in again is one step.** The account opens on the one way that works here, with one button; the rest stay under
  Other ways. With your SSH key Artoo makes the new token at once. ⋯ no longer offers Change the token where its ways are
  open already and it did nothing.
- **The window comes back as you left it**: its size, its place, its display, full screen too.
- **A notification shows all its words**, on as many lines as they take.
- **Esc ends a tour first, at any step.** The tour of writing to your agent no longer waits for you to send anything, and
  the comment you began stays.
- **The tour of ⌥ ⌥ shows one key down at the first tap, both at the second.**
- **The tour of ⌘V comes only for a screenshot copied while you write a comment**, never for one on its way elsewhere.
- **A plugin you install runs**, though an older build of it is on the Local list or it was turned off before.

## 2.5.0 — 2026-12-30

- **Your projects are a click and a name away.** The project's name lists the others; type and the one you mean is picked, ↵
  opens it. ⌃ + scroll over the name and its box of neighbours are gone.
- **Change a merge request after it is made.** The pencil by Reviewers, Labels and Milestone on its Overview, a click on the
  branch it merges into, and Close in ⋯, each with Undo.
- **Take the last commit back.** ⋯ beside Commit amends it — its message comes back to the field — or undoes it and keeps its
  changes staged. A commit already pushed is not undone.
- **Discard a file's changes** from its right click in the working tree, several files or a folder at once, with Undo.
- **Your stashes, listed.** Beside Stash: look at what one holds as you would at any change, and bring it back.
- **Pull** on the branch you are on when its remote is ahead: fast-forward only, never a merge.
- **Only the files not viewed yet**: the eye over the Changes list, or View ▾.
- **Find a commit by what it changed**: `text:retryCount` or `text:"two words"` in the commits' search, beside `author:`,
  `path:` and `since:`.
- **`artoo .` and `artoo main..feature` in the terminal.** ⌘K → Install the artoo command, once.
- **Bigger icons in the menu and at the window's right edge.**
- **Everything that folds looks and moves alike**: a rounded ground while folded, the chevron turning, the rows growing and going — in Branches, Code, Commits, Inbox, Discussions, Pipelines, Agents and the menu.
- **Filter menus stay open while you choose**: the diff's View, a list's State, Group and Sort, the Inbox's Filter and Display, Commits' order and Plugins' sort; a press outside or esc closes them.
- **Statuses are icons**: Reading, Refreshing, Updated, Can't reach and the like are a glyph, their words in its tooltip.
- **⌥↓ goes on, never back.** It passes a merge request you have read whole and opened since its last reply, and one merged
  or closed while the list still shows it.
- **E goes through the whole Inbox.** After the last of GitLab's rows the selection goes on to the agents' by itself.
- **Esc closes an edit begun by a stray click.** With nothing changed the editor goes; a description you did change is kept
  for when you edit it again.
- **Pinch to zoom a picture or a Mermaid diagram** opened over the window, round the pointer; + − and 0 on a picture too.
  Larger than the window, two fingers or a drag move it any way, and the page behind stays where it is.
- **The folded menu opens in place.** Under the pointer its rows no longer move up or down, not on its way open either:
  titles take the lines' room.
- **A review done says so in a notification**, not in a card of buttons over the diff: comments not sent yet keep Submit
  review on it. The first time, ⌥↓ is shown there instead.
- **Three new tours:** ⌥↓ to the next request, ⌘V for a screenshot in a comment, as you begin one with an image copied, and
  ⌘K with ⇥ through its tabs.
- **⇥ in ⌘K goes to the next tab that found something.** One with nothing is passed; a click still opens it.
- **A tour lights only what its step is about.** Where that is no one place, the whole window is dimmed and nothing is lit.
- **Reply… stays still as you click in and out of it**, and a comment you let go of closes the way it opened.
- **N and P scroll to the change**, they do not jump there, and stay in the file: past its last change they say so, V goes
  on to the next file.
- **Graphite is the theme Artoo starts with**, dark or light as your system is the first time, and it stays what you picked:
  System is no longer a choice. Where you had it, you now have Graphite.
- **A file a plugin draws has its text a press away**: the eye and the code glyph over it, or M, in a diff and in Code.
- **Shift and ⌘ pick any open pages together**: requests, branches, tasks, terminals, in one run down the menu, to close or
  drag as one. A pick used to be lost at the next kind of page.
- **An agent manages your groups whole**: subgroups, the order of rows, pages taken out, whole groups moved, pinned to
  every project, several pages closed at once.
- **A list's filter is a field from the start**: with little room it is a narrower one, no longer an icon that turns into it.
- **A folder turns at every click**, however fast you click, and its rows no longer blink when you do;
  in Code a click on an open folder closes it.
- **A merge request's reviewers, pipeline and labels stay in view** while its page scrolls; longer than the window, they
  scroll by themselves.
- **Mark as unviewed** in a merge request's and a branch's menu takes back every file of it you viewed.
- **Changes says how much there is in all**: the files, the lines added and removed. A folder's own icon says whether it is
  open.
- `:warning:` and its like show as emoji in every comment: in plain words, in tables and other HTML, and read as Raw.
- **Resolve turns into the reply's button** as you begin to write, and back as you leave.
- An agent's comment keeps its ⋯ and chevron where they are as it opens.
- The line of the back and forward gesture fades towards its ends.
- **An agent can do in Artoo what you can, when you ask it to:** move comments to another agent's chat, resolve, archive or
  delete them, mark files viewed, reply in or resolve a discussion of the request on screen, and go through the Inbox.
  Approving, merging and sending a review need your word for exactly that in the chat.
- **A folder has its Viewed box.** One click marks or unmarks every file under it, a line in the box says some are; in the
  working tree it stages them.
- **⌘A picks every file of Changes**, from the diff too when no text is selected, and V marks them all or, when all are
  viewed, none; ⌘A again selects the text.
- **A file an agent answered on asks to be looked at again.** Its box turns to the agent's colour, V goes there first, and
  no notification comes while that file's changes are on screen.
- **From a comment to its code.** Its menu opens the line in the diff or the file in Code, in merge requests, branches and
  the Inbox; in the Inbox the file's name does too.
- **A right click anywhere on a page opens its ⋯ menu** where nothing under the pointer has a menu of its own.
- **A comment in the code folds from where it is.** Shown by a click or by the key, each has its chevron beside it.
- A folded discussion's line ends in an ellipsis where there is more.
- **C writes where the pointer is.** On a line of a diff the comment opens there at once; elsewhere it asks for the line as
  before.
- **⇥ in an agent's comment writes to everyone** on the same line of the merge request, and back, what was typed kept.
- A reaction's tip says people by name, not by username.
- A merged request's branch gone from the remote is no longer said as an error, and the tip over a line number no longer
  stays behind after its line has gone.
- **Signing in is one button.** Artoo offers the easiest way this computer has, with whose account it is; when it does not
  work it says why and offers the next. Every other way is under Other ways, a token you paste connects by itself, and the
  welcome and Settings → Accounts have the same.
- **A token that ended says so where you meet it.** Settings → Accounts marks the account Token expired and opens its ways to
  sign in, Make a token among them; the lists and pages that cannot be read for it have Sign in, not Try again. Every
  field a token is pasted in has a link to where one is made.
- **A plugin's row says what it needs.** One button a row: Update, Install of the plugin it lacks, Enable
  or Disable; why it is not running stands under its name. Its page lists its dependencies and what needs it, each a click
  away, and Disable asks first when another plugin would stop with it.
- **Plugins and the update check use your GitHub sign-in.** Signed in, GitHub allows 5,000 requests an hour, not the 60 it
  gives an address without an account. When those 60 are used up, GitHub's merge requests go on working.
- **GitHub's limit is lifted where you meet it.** When it is used up, Plugins and Settings → About say so and until when, with
  Sign in beside it; what waited goes on once you are signed in, an install too, and by itself when the limit is over.
- **Every dialog dims the rest of the window.** A plain question or an alert is in its middle; one with more in it (a new
  version, opening a project, naming one, the chat to send to, the keyboard card) is a little higher, where ⌘K is. The
  keyboard card's keys are key caps, and Change keys opens
  their settings.
- **A host that does not answer is said in one place**: a band over the list, the Inbox or the request, with when it was read
  and Try again; with nothing to show, the middle of the page says what could not be read, why, and Try again.
- **Several rows picked have buttons**: Done, Snooze and Mark read in the Inbox, Review as one on a branch's commits.
- **Push a branch from its page**: Push 2 commits in its bar, and Push in the toast after a commit. One you rewrote asks
  first, and never goes over a commit you have not seen.
- **Branches already merged have a group of their own**, with one Delete for all of them and Undo.
- **A file's history in Code**: the commits that changed it, beside it; a click opens the commit at that file.
- **Code's first page lists what changed here lately** when the project has no README, and Recent says a file's name first.
- **Naming a new branch is one small form** under the branch, and says in plain words why a name cannot be.
- **Files are viewed, everywhere.** ⌘K, the menus and the keyboard card said reviewed for the same tick.
- **A comment that did not go is not lost.** It stays where you wrote it, says it was not sent and why, and has Try
  again, Edit and Delete there; after a restart, too.
- **A note for your agent goes at once**: Send is the button, to the chat its pill names (⌘↵); Add to drafts is the icon beside
  it (⇧⌘↵), on a line, a paragraph or a discussion.
- **A new comment on a line is as wide as those beside it**, with no picture of you next to it.
- **Comments fold out of the code's way.** ⌥C, or Comments in View: each run of comment lines becomes a small number beside
  the line numbers, green or red when the change wrote or removed it. Rest on it to read them, click it to open them there,
  click again to fold. In every diff, one column or side by side, and in Code; a comment under discussion stays open, one
  beside code on its line too. The first time, a short tour shows it as you press the keys; ⌘K has it as Try folding the
  comments.
- **Short tours show what is easy to miss**, each done by you with the real keys: every key on screen (⌥ twice), a review
  file by file (N, V), and a comment to your agent. At most one a day comes by
  itself, each only once; Esc leaves it, and ⌘K has them under Try.
- **⌥ tapped twice shows every key**, as it says; it did nothing before.
- **Changes open one file at a time.** V marks it viewed and brings the next; View still has all files in one scroll.
- **Every comment has its place.** Your pending reply to a discussion, a comment on a whole file, and one whose line moved or
  is gone show in the diff and on the Overview, in Since you viewed and in a comparison with the newest version too, and in
  rendered Markdown.
- **The + and − of a diff in one column are green and red.**
- **Mermaid diagrams are drawn** wherever Artoo shows Markdown, in the theme's colours: a click opens one over the window, to
  zoom and copy as an image. A commit that changes one shows it before and now, what is new in green. One that cannot be
  drawn stays code, with the line at fault and why.
- **Pictures in a table stay in their cells.** Screenshots a description lays side by side in an HTML table are drawn where
  they stand, as are lists and paragraphs there, and a picture is as wide as its writer has it (`{width=500}`, `50%`),
  never wider than its place. A picture drawn beside words has no link to itself among them any more.
- **An outdated comment is answered and resolved like any other**: Reply stands on it, on its line or, with the line gone,
  in the Discussions window, and once resolved it moves from Outdated to Resolved.
- **Reply and resolve does both**: the reply first, then the resolve, never two at once. A change GitLab does not let you make
  says so, and no longer that it refused the token.
- **A merge request shows its own changes after a comparison**: two branches compared over it left theirs in its place.
- **Why a pipeline failed, without the browser**: a failed job opens the end of its log, the file it names a click away,
  and hands it to your agent.
- **Conflicts name their files**: a click on Conflicts with main lists them, opens them in your editor or asks your agent.
- **A request's discussions go to your agent together**, when its branch is on this Mac.
- **An approval given to an older version says which**, and asks for a new one in a click.
- **A closed merge request can be opened again**, and a branch that already has one shows it, not an empty form.
- **Cherry-pick lists the newest branches first**, with when each last changed.
- **News stays quiet**: a version that arrived and new commits no longer look like a warning, and the way back says where it
  goes: Back to v2.
- **The Inbox fits beside a tool window**: Done is its tick there and Open one word, so the title keeps its room.
- **An answer to a report that did not go stays typed**, says why, and has Try again.
- **Add an account is one small form**: the host and its token together, with a link to the page that makes one.
- **A mistake stands under its field**: a title left empty in a new merge request or a report, an account's host.
- **Warnings can be read in the light theme**, and the time on the chosen row is a step brighter.
- **A request's pipeline is one line on its Overview**, how it went and of how many jobs; its jobs are in the Pipelines window, a click away.
- **`:art:` and the like show as 🎨** in the titles of requests and in commit messages too, as they do in comments.
- **An archived chat's comments leave the count** on the Agents icon; taken out of the archive, they are counted again.
- **Add an account no longer closes Artoo**, nor does a project's own token: the field in Settings → Accounts opens again.
- **⇧↓ and a click with shift pick commits on every branch's page**; after another branch's commit was picked, the first
  one did nothing.
- **⌘A picks every file of a request's Changes** when their list has the keyboard, as ⇧↓ grows the run there; it took the
  code's lines before.
- **Settings → Agents says when Codex is connected**: a tick and Connect again in Connect's place, as for Claude Code.
- **New commits on a branch say so on its Commits page**, too: a line over them, and a click shows them. They waited unsaid
  there until ⌘R.
- **A link's card stays with its link**: clicked before its card came, the page it opens is not covered by it.
- **A comment with your agent is a comment like any other.** Under its line, in the Inbox and in the Agents window it is
  the same card as a merge request's discussion: everything said in its order, Reply… at its foot that grows into the
  words you write, Resolve beside it. ⌘↵ sends the reply to its chat at once, ⇧⌘↵ keeps it with your drafts; what you
  said before stays in the thread, and the agent reads the whole of it. It folds into its first words without a jump.
- **A click on a comment goes to where it was written.** From the Agents window and the Inbox the comparison, commit,
  working tree or merge request it was left on opens on its Changes, at its line, lit for a moment — not the file in
  Code. One on the whole of the changes opens them.
- **A comment goes to the chat you mean, with several open.** Comments on changes a chat opened go back to that chat;
  one you pick stays picked for that page, after a restart too, and a chat that starts or speaks up never takes its
  place. A draft keeps the chat it was written for, named on it: a click there gives it to another. When that chat has
  ended, Artoo asks instead of sending it elsewhere; one that goes on after /clear is followed.
- **Another chat is one click or key away.** The chip over a comment lists the chats, each always at its own place and
  in its own colour; ⌥1 to ⌥9 pick one while you write, and ⇥ goes to the next where only an agent reads the comment.
- **A comparison's Commits and Changes are its tabs, and only its tabs.** The one you are on is the whole side panel,
  with no second Commits and Changes under it to fold; the other fades in where it stands. ⌃⇥ turns them over, as on
  the main line.
- **The path lines up with the page.** In the window's header where you are starts at the page's left line at every
  interface size (at 110 % it stood further in) and moves with the menu as it folds; a double click anywhere empty in
  the header, left of the path too, zooms the window.
- **Merge's menu opens under Merge** at every interface size, a second click on its ▾ closes it, and Merge is green
  only when you can merge: something in the way, or no right to, leaves it outlined.
- **A tool window never changes its width as it opens.** It fades in where it stands and the page moves off it, and
  back over it as it goes. Two fingers over the Agents window go back from a chat to the chats, as over Discussions.
- **Replying is one thing everywhere.** On Overview, in the diff and in the Discussions window Reply… becomes the words
  you write, inside the discussion's card, with no box in a box; a composer's frame is one line, without a ring.
- **Pipelines stay in the app.** A request's pipeline or one of its jobs, and what Merge says of them, opens the
  Pipelines window, where they are run, retried and canceled (⌘-click opens the host's page); a GitLab request's own
  pipelines are listed there too.
- **A request's title is whole** on its Overview, on as many lines as it takes.
- **Images' sizes are no longer words.** `{width=597 height=600}` after an image, as GitLab writes it, is not shown;
  an alert (`> [!NOTE]`) says its name.
- **The folded menu's sections** are closer: their rule, clearer now, has as much room over it as under it. A hover's
  menu and ⌘B from it no longer step sideways.
- **A folder shut in Code stays shut:** it could show its files again for a moment at the end.
- **A discussion folds into itself.** On Overview and in the diff its first comment stays where it is, face, name and
  time, its words closing to their first line and the rest folding away under it; one chevron, always at the same place,
  folds it and opens it again (an open one in the diff had none). Folded, it says how many replied, and a click
  anywhere opens it. There is as much room under a comment as over it, and a
  little between its name and its words, so the reactions a hover brings stay clear of them.
- **What opens in place grows there.** Reply… grows into the field and back, your face staying where it is, the same on
  Overview, in the diff, in the Discussions window and the Inbox; Start a discussion… too, and a comment on a line comes
  out from under it. Another page, or another tab of one, fades in.
- **Your own face is one everywhere:** your picture, or your name's first letter. It was your username's in a reply, a
  digit for some.
- **The menu a hover opens keeps its clicks:** a press on it no longer reaches the page under it, nor does one on a tool
  window over the page.
- **Text reads clearer in every theme.** Graphite's and One Dark's words were dimmer than Linear's and their greys nearly
  one: what is said is brighter now, and each quieter step is told from the next.
- **One way to show projects.** The project heads the menu, a click lists the others; the project rail, the title bar's tabs and Settings' "Show projects as" are gone, and so is Panes: the window's
  panes are always islands.
- **⌘B keeps its choice across projects.** The menu folded or open is the same in every tab, so switching to another
  project no longer folds it.
- **⌘B morphs.** Folded, the menu is the open one narrowed: every row, glyph and the project's mark stay where they
  stand, at the same size, and only the words fade; the rows are as far apart folded and open, as tight as the open
  menu was. It folds and opens in one motion: it no longer stops at the project's name and snaps, and a hover's
  peek no longer moves the page under it. The side panel that folds for room as the menu opens now folds as it
  starts, so the page goes straight to where it ends.
- **⌘K's tabs fade into the window's own colour** at an edge with more tabs beyond it, in one smooth gradient, not a
  darker band.
- **The folded menu's hover is quicker and holds.** It opens after a shorter rest, a menu opened from it (the project
  list, a page's right click) keeps it open, and it folds back with nothing left behind: the project's name goes at
  once, and the ground turns back to the window's colour as it narrows, with no last jump.
- **Folded, pages stand together.** A place's heading under Open takes no room while the menu is folded, so no gap
  shows where its icon would be; ⌘B and the hover grow the headings back in, and the pages no longer vanish and come
  back as the menu opens.
- **Code's folders open and shut in one motion.** A folder's files come in and go behind an edge that moves, and the
  files under them move with it, so the tree's size changes all the way rather than jumping when the motion ends.
- **An agent's comment in the Inbox looks like a merge request's.** Who wrote it and where on one line, then one card
  with the place, the notes and a line to reply on, all on the same edge.
- **Graphite and One Dark, each with its light one.** Besides Linear's two, Appearance offers Graphite Dark and
  Graphite Light (neutral greys, one indigo accent) and One Dark and One Light (Atom's colours); all their text reads
  at 4.5:1 or more. Graphite's and One Dark's code is in the colours the two had before Linear.
- **Code reads on a changed word.** A diff's changed word lays its tint over its line's, and code there fell under
  4.5:1 in Linear: its comments and punctuation in the dark, nearly every colour in the light. They are a step stronger
  now, and Appearance's check and the theme editor count that ground too.
- **Groups in folders.** A group in the menu shows a folder, open while the group is, where a chevron was. Folded to
  icons, the menu keeps each group's folder in the one column with the pages' glyphs, no longer stepping in with
  chevrons inside each other, and Groups sits as close under Open as Open under the places.
- **`c` and the plus on a rendered document.** In a markdown file read as a page, `c` writes on the block under the
  pointer, else on the first block in view (where n and p bring one), and the plus to comment sits in the margin at a
  block's left, as a line's does in code.
- **Search in files opens what you click.** A file's head in the results opens it at its first line found (its
  chevron folds it), and ⌥⌘F with the search open already gives its field the keyboard again, its words selected.
- **⌘R on a comparison reads it again.** Two branches compared are read from where they point now, not from the
  commits they pointed at when the comparison was opened.
- **Settings line up.** The column is a little wider; under Keyboard the filter runs to the cards' edges and each
  row's keys end as far in as its name starts; the theme editor's Save is as tall as Revert and Done.
- **The swipe's light stays inside.** The line along the page's edge while two fingers pull keeps clear of the
  panel's round corners.
- **Rows picked as in any Mac app.** In the Inbox, Changes, a Commits page and a comparison's commits, shift and a
  click picks the run from the last row clicked, ⌘ and a click (Ctrl elsewhere) adds or takes away one, ⇧↑ ⇧↓ (⇧K
  ⇧J) grow or shrink the run and ⌘A picks every row; esc lets them go. E marks every notification picked done, with
  one Undo for them all; v and ⇧V mark every file picked. In the menu ⌘ and a click picks open pages too, for ⌘W or a
  drag. A row's ⌘-click in the Inbox picks it now; its menu and its head's number open it in the browser.
- **A branch's Commits draw a screen at a time.** Its thousand commits were all laid out at every frame, and a
  two-finger swipe over them stalled; only the rows in view are drawn now, as Branches, Changes and the diff already
  were.
- **E is Done for every notification.** Your agent's question or answer leaves the Inbox as a merge request's notice
  and a Jira issue's news do: at once, kept under Done, with Undo in the toast; the agent's next answer brings it back.
  Another project's row under All projects is done in that project too, rather than only skipped.
- **The Inbox's head stays put.** A tab with nothing in it, a filter that leaves nothing, Done and a read that failed
  keep the tabs, Filter and Display over the list, where they always are, instead of across the whole page.
- **A hover on the folded menu opens it** over the page, as the default (Settings → Appearance can still make it name
  the glyph): the menu grows out of its folded column, its glyphs in place, and folds back into it.
- **The keys on screen come up on ⌥ tapped twice,** not on a held ⌘, so a slow ⌘B no longer shows them; they stay
  until the next key.
- **Settings.** Appearance comes first; Review and Projects are one page, General; the page is a little wider; a
  changed setting shows no dot (its undo arrow is still there on a hover), and Keyboard has no "Changed only". "Open
  files in" shows only when more than one editor is found. System notifications' warning goes as soon as macOS allows
  them and you come back to Artoo.
- **Create theme** is a row of Appearance's Theme card again: the theme in force opens in the editor, as a copy of
  your own for a built-in one.
- **Plugins' hosts are apart from Accounts.** A host you sign in to is no longer searched for plugins by itself: add it
  under Plugins' Sources ("Search gitlab.example.com").
- **A branch's last commit** says its code first, then who and when, then its whole message on the lines under it,
  never cut.
- **Fetching is an icon in the title bar,** its state in its tooltip (fetched, fetching, the remote out of reach), and
  a card of an issue that could not be read says when it was read with a clock rather than words.
- **Artoo's settings file opens alone,** in the project you are in, from Settings → About: no tab of Artoo's folder.
- **Plugins can open files of their own.** A plugin offers what opens a kind of file (a Lottie animation, a font), and
  Code's page shows the file with it rather than as text or as a file that cannot be read.
- **Who reads a comment has its colour:** everyone on a request orange, your agent purple; a plugin gives its own
  (everyone on a Jira issue is blue).
- **Pages and cards as The Design's:** a request's Overview runs up to its side panel (a Jira issue's too); the commit
  box, an agent's question card, Settings' commands and the Terminal's path bar take The Design's shades; the line
  marker shows the keys that take a range as caps, without its Enter hint; a plugin's maker is beside its name ("Jira
  by someone"); the Sources badge's number is dark on amber.
- **Tasks:** Labels' list opens under its field, wider and apart from it; a request's title in Development wraps to
  three lines; Link's relation and key line up with the linked rows; the board's columns and a move's fields take The
  Design's shades; an agent's comment waiting for you no longer says "only you see it".
- **Terminal:** closing a page asks over the whole window, dimmed, not over the terminal alone.

- **The welcome in the app's own frame.** With no repository open, the menu heads Artoo with its mark, then the
  repositories opened lately (where each is and its day on a hover) and Settings; the page says "No repository open"
  with Open, Clone and Connect, and a way's card opens where the buttons stood. Plugins is in that menu too, its page
  beside it, so plugins are found and installed before any repository is open.
- **Set up has no Later.** It comes up at every start until its last step's Done; esc puts it off to the next start.
  Its Keys say the words The Design gives them (Comment on a line, Mark viewed, Fold the menu, Side panel, Every key),
  and an agent already connected shows no command to run, Codex saying "Connected in ~/.codex".
- **Connecting a host:** Merge requests with no token says "Connect to see merge requests", and the toast after it
  "Connected to GitLab as @you", the way in, its scope and its days under it.
- **Open in's menu hangs under its button.** Its right edge is on the button's, so it no longer runs past the page; it
  is titled "Open the folder with" (or the file), each app has its glyph, the app it opens in is ticked at the row's
  end, and the button's ▾ stays lit while the menu is open.
- **A comment on a Markdown page shows under its block,** open, as the diff shows one, in place of a count beside it.
- **The Agents window, as The Design draws it.** No "2 drafts" after its title; with no session yet, its glyph in a
  box and what to do: Connect Claude Code, or a terminal here to start one in, and the agents' settings. The chat's
  title ▾ shows the chats over the chat instead of in its place. A question's form: Done filled, "Up to you" on one
  line, the note and Send answer in one row, no count of the picks; once the answer is sent, its choices stay
  dimmed and take no click or key.
- **Settings → Notifications while macOS has them off:** its warning, on a quiet tint, stands where the System
  notifications switch was (it would turn nothing then), and a plugin's group has its plug before its name.
- **An agent comments as you do: no more agent notes.** What it says about its changes is an ordinary comment on
  the line, begun by it — its words first, your reply under them, back to the agent as any comment — and its word on
  the whole is a general comment, in the Agents window. The notes' card, their summary over the window and their own
  look on the diff are gone; `annotate_changes` is now `comment_changes`, and `open_changes` takes `comments` and
  `general` in place of `notes` and `summary`. Plugins: the SDK is 7.0 (its notes and `Comment::answers` went), so
  a plugin is built again for this Artoo.
- **Cards, menus and dialogs stand on their own fills everywhere.** Settings' groups, the Inbox's and a request's
  cards sit on the card fill, menus on the floating one with its ring, dialogs on theirs; before, many were drawn on
  the page's own fill and barely showed.
- **The chats' list as The Design draws it:** each agent's square mark in its name's colour, a green dot while the
  chat is live, the short time at the row's end (where a hover puts Archive and Delete); under the title the agent
  alone, and "needs you" when it does. The Agents window's head names the chat, and a double click renames it.
- **A thread an agent works on says so with its mark:** "Claude Code ⟳ working" in place of "Claude is working on it".
- **The Inbox keeps the right stripe,** with the Agents window in it; an agent's row in the Inbox has its box like
  every other row, and the sources menu opens over the list.
- **Set up's Look:** the window's themes side by side across the row, no code colours (they are in Settings); the boxes on Set up's card are brighter than the card.
- **Connecting a host, as The Design draws it:** the host in a tile with its name, each way in on one line (its
  account, scope and days as pills), "Open" to make a token on the host, "Copy" for the one an IDE keeps, and Paste
  a token on its own row.
- **Settings, closer to The Design.** Review's preview shows the line side by side with its number, Default mode
  says what each mode does on a hover, and "Mark viewed as I scroll past" says when. Keyboard's actions are in a
  card a group (Move, Comment, Find …), the row in hand lit. Agents puts each profile's state before its folder.
  The interface's faces open under their button, the system's first ("System (SF Pro)"). A plugin's fit names
  this Mac ("macOS, Apple silicon"), and Plugins' Sources and order menus hang under their buttons.
- **Plugins' rows say their state in words:** Install filled, Update outlined, and Installed, No build, Not loaded or
  Restart on a button that cannot be pressed, in place of a glyph; who made a plugin is beside its name, its stars
  under the button. A plugin's page centres its button on the head and boxes its fit's check in its colour; a hairline
  parts the tabs from Sources and the order.
- **Settings → Accounts says each host's state under its name** (Signed in, No token, Disabled), the trackers too.
  A chat's Delete is red in the Agents window, and Clone's folder chip is no longer black.
- **The Inbox's sources menu shows no count on the chosen source** (the tab says it), and a general comment's reply
  row has a little more room above it.
- **A question's form says Send.** An upload's bar runs under its name, with its × at the row's far end. A menu's
  tick lines up with the star under it. A comment on a Markdown page shown side by side spans the whole page.

## 2.4.0 — 2026-12-22

- **Plugins keep loading when Artoo's plugin SDK only grows.** The SDK now has a version of its own, `major.minor`
  (6.0 in this release): a plugin built against 6.0 loads into every Artoo with SDK 6.x. Artoo refuses a plugin only
  when it was built for another major, or needs a newer minor than the one Artoo has, and then it says "update
  Artoo". Before, any change to the SDK, even one icon more, turned off every plugin until it was built again.
- **A plugin brings its own icons**, drawn like Artoo's (`icons::add`, `lucide!`); the SDK keeps the icons the app
  and several plugins share.
- **A picture pasted into a comment uploads in a row as wide as the text**: its mark, its name, the upload's bar
  and how far it is, then ✕, as The Design draws it.
- **The Plugins page's rows on the card's fill**, a step over the page, as The Design draws them; they were on the page's own.
- **A page's ⋯ menu hangs under its button**, its right edge on the button's; it opened where the click was.
- **The Agents window's word buttons are outlined**: Done all, Reply, Show the change, Archive quiet ones, Archived, and
  a note's Reply and Hide in the diff. Words are never a bare button.
- **Lines you selected have no toolbar over them.** What a range needs is in its right-click menu: Copy the lines,
  Comment on lines, Suggest a change, Open in the editor at them, Copy link, Copy path:lines and Copy `git show`; the
  comment and the gutter take the whole range.
- **A plugin's Inbox row you read stays read.** A tracker's news (and an agent's answer) came back unread after the
  next read of the merge requests' notices.
- **A plugin page's filter waits as its glyph** in the page bar until ⌘F or a click opens it, as on The Design's board.
- **A plugin's menus are as wide as their words**, up to 420 points: a long path or command is no longer cut short.
- **An open page whose long command ended while you were elsewhere says so on its ×**, in the command's colour, its
  tooltip what ended and when.
- **Terminal is in Plugins' Discover**, with its page: what it does, setting it up, and how each agent asks for you.
- **Suggest is the comment box's first tool.** It puts the lines the comment is on into a suggestion, ready to be edited
  into what they should be. Preview is a tool of its own after the others, and the tools fold into ⋯ only when the box is
  narrower than 360 points. The "On …" words over the box are gone.
- **Code as The Design draws it.** The window's header ends at the file's name: its folders are in the code's own
  header, each one a way to that folder's page. The revision is a chip with its glyph, its × only under the pointer;
  Go to file is a framed field; the tree's rows are 28 high with a gap between them; code is 13 points on 20.
- **A file's find counts every hit** (`4/5`), tints each one and marks the one stepped to; small ticks down the code's
  right edge show where they are. The minimap is gone.
- **By name floats over the code** under the name, as a menu does: the declarations nearest the file first, each with
  its folder folded in the middle, and what ↵, ⌘↵ and ⌥F12 do under them.
- **The project's search** shows each file's glyph, and its lines quiet with their hits tinted.
- **A file's and a folder's ⋯ in Code** copy the path and show it in Finder. A folder's page has its name and a note
  button in its header, then "For your agent" and "Files" with their counts.
- **A README reads as a page**: 14 points on 22, titles of 20 and 15, at most 696 wide.
- **A file that can't be shown as text** names its kind and size in its glyph's tooltip ("Photoshop document · 2.4 MB");
  its page says where it opens, and the bar has no second Open in.

- **The merge requests list as The Design draws it.** Every request is a card of two lines with no unread dot, its
  numbers in one column; a list of one group has no caption. Its preview opens with a bar (number, who, when, ⋯, Open),
  then the title, the branches, the description and the facts as labelled rows; a click on Discussions opens the first
  one waiting for you, so "Waiting for you" and "Open the first" are gone from it. State, Group and Sort each have a
  menu under them, the state's with how many are in each.
- **The list keeps its tabs and menus while it is first read.** They were missing until the requests came.
- **A merge request's page as The Design draws it.** Merge is one button with one menu: what holds the merge, each with
  its way out, then the squash, the branch and the commit's message; the separate list of reasons is gone. "Remind"
  there starts a comment with the names of those waited for, and sends nothing by itself. On your own draft Mark as
  ready stands in Merge's place, with no Submit review or Approve.
- **The description opens for editing with one click**, and an address in a text is written without its `https://`.
- **Cards and menus on links.** A request, a commit, a person, an issue and a web address each have The Design's card and
  right-click menu; an issue's card says when its tracker was not reached, and as of when it was read.
- **☺ in the composer** opens the emoji picker at the caret.
- **Changes as The Design draws them.** Every file is a card, a single one too. A selection over several lines is drawn
  as whole lines, with one toolbar over it: Suggest, ⋯ and Comment (⇥ in the comment sends it to your agent). A suggested change
  reads as a small diff with Apply on it.
- **Since you viewed shows the rest faintly.** Files that did not change since stand dimmed among the ones that did; a
  click opens one in All changes.
- **A folder's box is gone from a request's files.** Right-click the folder: Mark the folder viewed, or Copy path.
- **The agent's questions in a diff as The Design draws them**: its square mark, its choices as rows with their keys,
  "Up to you" with who decides, and Send answer with how many are picked. What the agent ticked itself can be sent as it
  is, with nothing clicked.
- **No ‹ on any page.** Two fingers or ⌘[ go back, as they did; the terminal's ‹ is gone too (⌘J or ▾ show its list).
- **A merge request's state has its own colour**: Open green, Draft orange, Merged purple, Closed red, the same pill in
  the same place on the page, in the list's preview and on its card. A row picked in the State menu has its check alone,
  without the count.
- **Buttons look like buttons.** Resolve, Compare, Discard, Cancel and a suggestion's Add to batch are outlined, the one
  that goes on (Apply, Save) is filled.
- **The comments between in place.** A long discussion on Overview shows its first and last; a line between them says how
  many more there are, opens them there and folds them again.
- **The Discussions window as The Design draws it.** Open, Outdated and Resolved are its tabs; a card says where it is,
  who began it, how many comments it has and its first words, with code in the code's face, and what became of its line
  ("Changed", "Line gone"). Yours not sent yet stand first, under Pending, edged in the colour they have in the diff. Under the pointer a card has
  Reply and Resolve, yours Delete too. A click goes to its line, and the card stays lit while the diff is there; a
  general or a resolved one opens whole in the window. Submit review is in the page's head alone.
- **Report a problem as The Design draws it.** Your reports are its first page, New report in its head; a report has
  Archive and ⋯ under the pointer. What is sent with a report is a list of names, each with its why in a tooltip, and
  the preview folds.
- **A tool window says where you are.** One level down its head is a path ("Discussions › General"), its first part the
  way back; ⌘[ and two fingers over the window go back too. The windows open 340 wide.
- **Toasts as The Design draws them.** One line is 42 high; a button is outlined or filled, never words alone; a longer
  one stands under the words. What a toast is about is bold, news has a blue glyph, and a deck's count sits at its corner.
- **A jump to a line leaves the line in sight.** Going from Overview to a comment's line put it under the file's head.
- **The new merge request's page as The Design draws it.** The likely reviewers stand under Reviewers with why ("Owns
  docs/", "Reviewed 3 of your last 5"), and none is added for you any more. Into opens a list of branches with a filter,
  each saying whether it takes yours cleanly or with how many conflicts. What a template says is faint until you write
  over it. A second click on a chip closes its list.
- **Branches as The Design draws them.** The list is cards under folding heads, and a branch at its remote says "In sync
  with origin". The preview says what the branch tracks and how far it is from main, and an issue's key in a branch's
  name is a link there.
- **A commit's page as The Design draws it.** Its commits are the side panel, its changed files at the panel's foot, as
  tall as they are many. Several commits picked with ⇧ stand as one green block, and "Cherry-pick 2…" makes them all
  again on another branch in one merge request.
- **A rendered document reads as The Design's page.** The old and the new stand in two columns with a rule between them,
  what was added in one go is one block, a side the document is not in says so, and the block you comment on is lit.
  n and p go through its changes in the one scroll too. A note for an agent on one of its blocks is counted there, and
  found again where its line is now.
- **A flat list of files is one line a file**, its folder quiet after the name.
- **Tooltips are quieter**, with their key drawn as a key.
- **Type as thin as The Design's.** On a Mac the app no longer lets the system thicken its type, so every word is
  drawn at The Design's weight.
- **Menus end with their last row.** Every menu ran 7 px past it.
- **The project's menus as The Design draws them.** The list of projects drops the host under each name and the
  ⌃ + scroll hint, and the project's head stays lit while its menu is open. ⌘-click on
  it says where the project lives: the project with its path, then each folder above it (home and disks by their own
  glyph), each opening in Finder.
- **⌘ held shows each key as a small dark button in white** at its control's corner; the side panel's ⌘J and the path
  filter's ⌥⌘P too, the filter's inside the field.
- **Pinned as The Design draws it.** Its pages sit where the places' do, each with its project's mark at its end and
  its news a dot on the mark's corner. A page dragged over Pinned lights the whole section. A group in Pinned or in
  Groups reads as a row: its chevron where a glyph is, its name in the rows' ink. A pinned page of another project
  starts the path with that project's mark and name. Its menu is Rename…, Unpin, Move to, Copy link and Close in
  every project (Close others is gone). A place is no longer lit beside its page lit in Pinned or Groups, and Open's
  pages sit closer together.
- **Toasts at the window's bottom right**, as The Design has them; a deck's cards behind rise above the front one.
- **The side panel as The Design draws it.** 264 wide unless you set it; a section's header is a band only while
  folded, with no rule between sections; the latest version's row is lit while you see all the changes; the files'
  rows are 2 apart and a folder's name in the rows' ink.
- **The folded menu and its peek.** The folded menu's selected glyph is white and its unread dot sits ringed at the
  corner; the peeking menu has The Design's panel and room on the left. The stripe's count is white on the accent at
  its corner. Open's ⋯ stays while its menu is open, and Close all has no extra room under it.
- **A markdown file's changes as The Design's:** a changed block has a rule at its left and a tint that fades, and the
  split view's heads are in the code's face.
- **Customize the bar is simpler.** The sheet holds the tools to drag, then Show and Done: the default set, its
  restore and "For every merge request" are gone, and the ring round the bar being set has no fill. A merged
  request's tools are Revert (with its own glyph) and Cherry-pick, which no longer ends in "…".
- **A reviewer who approved** has the check before the word.
- **Every group lives in Groups.** A group dragged into a space's list, or one an older build kept there, goes to the
  bottom of Groups; two pages dropped on each other make a group there (or a subgroup inside a group). Branches'
  pages show in Open from the start. A row is lit while its menu is open, faint while it is dragged, and tinted for a
  moment after it moved or was pinned; the dragged row's ghost carries its glyph. Groups and Open's places are spaced
  as The Design spaces them, and the rows' glyphs are 15 px.
- **A page's menu as The Design's:** Rename…, Pin to every project, Move to; Copy link and Open in GitLab (or "No
  link: only on this Mac"); Close and Close the others. Move to lists Groups flat under its head, then New group… and
  Pinned. Toasts name a page by its number in bold ("**!412** moved to Release 2.5").
- **Renaming in place** keeps the name's start in sight, picked in the accent's stronger tint, the number beside it a
  space apart; a renamed page's tooltip has its title over "Named by you · Rename…".
- **The project's head drops its chevron**, ⌘-click on it heads its folders "Show in Finder", and a long project name
  is cut in its middle in the list of projects, its whole in the tooltip. Keys held over a page are never clipped.
- **A dragged row is turned 1.5°**, as The Design's ghost is; a group's carries its count, and the group fades with
  everything it holds. Dragged to the list's end, a group lights the whole Groups section with the line where it
  goes. A row's × comes over its dots, count or mark in their place and hides them, so nothing moves under the
  pointer.
- **⌘-click on the project's name ends with Open a project…** (⌘T).
- **The line marker** is a faint ring with an accent bar at its left, and its card sits right under the line, over
  what is said there. In ⌘K, what a scope offers to do (Browse plugins for the words) comes last.
- **⌘K and ⌘E as The Design's.** With nothing typed ⌘K lists what the page can do, then Recent, not what is open.
  Recent writes a request with its number and its author's face, a commit with its short id, a file with its type's
  icon and its line fainter. Keys are written with capital letters (⌥⇧⌘C). ⌘E opens on the place before the one on
  screen without ticking it. The foot, while ⌘ is held, starts with open ↵ and ends with close.

- **The window's sizes, type and colours as The Design draws them.** The menu is 228 wide with 28-high rows (16 px
  icons, 13 px names) and its spaces and their pages in their own colours again; the project's head is 30 high, its
  list of projects has a row for each with its host under the name. The path's separators are chevrons, the page's
  name in it no longer bold. Folded, the menu's glyphs sit in 32 px squares with the count in a chip. Settings has The
  Design's title and spacing, each row's description under its name, and its pickers are one kind of select. Tasks in
  a description are check boxes. A person's colour comes from the name shown, as everywhere in The Design. The tool
  stripe on the right is 40 wide with 28 px buttons, so the page reaches as far as The Design's. A file's path on its
  card is in the code's face, its name in its change's colour, and the working tree's cards drop the staged glyph
  (the files' list says it by its groups). With three projects or more, ⌃ + scroll on the mark goes round.
- **Customize the bar as The Design draws it.** The sheet hangs from the page's header, its tools in framed boxes (the
  filled button's lit), and Show is a select; the bar being set is ringed in the accent. ⌘R's tool is called Fetch,
  and the space Flexible space.
- **The path and the comments as Design draws them.** A page reached from another place has a ‹ at the start of the
  path, "Back to Branches ⌘[" in its tooltip, and the path stays whole: a request's is `payments-service › Merge
  requests › !398`. A commit of the main line sits under the branch's name alone, and Settings' path is theirs
  alone, with no project. The first comment of a discussion has its ⋯ (its right-click menu) in the Inbox and in the
  diff. The Inbox's request facts drop the Author row, and the reply box asks with the first name.
- **A new merge request as Design draws it.** Its changes are one list (the name, its folder under it, the counts),
  with no boxes and no Tree | List, and its commits' head no longer repeats the two branches its pickers show. A
  project with no remote yet still starts the description from its target's template.
- **Overview's discussions as Design's cards.** The head is the place and Changed alone (no count, no Waiting on you,
  no fold chevron: a click on the head still folds the card); the first note holds the discussion's ⋯, the menu its
  right click opens.
- **Plugins carries no count in the menu.** Its page says what waits.
- **Plugins opens with its search not lit.** A click in the field or ⌘F gives it the keyboard.
- **The project heads the menu, as Design draws it.** No column of projects on the left: the project's mark, name and
  ▾ sit at the top of the menu, a click listing the window's projects (⌃ + scroll still steps through them), and the
  header's path starts with the project's name. Folded (⌘B), the mark alone tops the glyphs. The rail and the tabs
  are still in Settings → Show projects as; the choice is asked afresh, Design's first.
- **Open is one list in the order opened.** Its pages no longer stand under their places; Group by space, in Open's
  ⋯, brings that back. Pinned and Groups keep their rows either way.
- **A right click on any comment opens its menu.** A merge request's comment — in the diff, the Discussions window,
  Overview's cards and the Inbox: Reply, Quote reply, Copy link to comment, Copy text, Open in GitLab (GitHub);
  Edit and Delete… on your own (Delete asked on a toast: the host keeps no undo); Resolve or Unresolve thread. Your
  comment to an agent — in the diff, the Agents window and the Inbox: Edit a draft, Copy text, Copy answer, Copy its
  place, Stop listening, Archive, Delete. An agent's note on its change: Reply, Copy text, Copy its place, Hide.
- **The ⋯ in the Inbox's heads has a menu.** An agent's question: Mark unread, Copy question, Copy its place, Stop
  listening, Archive, Delete (with Undo). A merge request's notice: Mark unread, Copy link to comment (GitLab's
  `#note_`, GitHub's `#discussion_r` or `#issuecomment-`), the request's link and number. Mark unread moves to the next
  row, so the one marked stays unread.
- **A plugin's board as wide as Design draws it.** Every list beside a preview but the Inbox's and Plugins' takes the
  rest of the window, the preview keeping its width, as Branches and Merge requests do: a Tasks board's list is
  Design's 750 beside a 460 preview.
- **A discussion in the diff as Design's card.** Its edge all round (an agent's or a pending one's in its colour), a
  20 px face, the name and when, no line between the notes and no fold chevron (O still folds); Reply under a rule
  across the card, with your face and Resolve as a plain button. Every file's card is framed alike (the files'
  list lights the current one); one file shown, its line is its glyph, path, counts and Viewed, with no change
  count or Open in (⌥⌘O and the bar's menu still open it).
- **Design over the older rules.** A request's page has no orange public edge along its top, and its bar no
  pipeline chip (the Overview's pills and the side panel say the pipeline). The Changes' toolbar is All changes,
  Since you viewed and Compare…, then Split · Unified and View: no Commits chip, no files count, Expand all and
  Collapse all in View alone. Each file's card head is the chevron, the file's glyph, its path, its counts and
  Viewed, without the change letter, the change count or Open in.
- **A request's Changes as designed.** No title line over the diff (the title is the Overview's); each file's box
  says Viewed. A version's number is in the body's ink and latest a quiet badge; a note in a discussion tells
  its time short (19h), as the Overview's do.
- **An agent's question as designed.** Its choices sit under its text with no box of their own: a plain number,
  the accent's checkbox or radio, the picked ones lit with the accent's tint, Up to you with who decides at the
  row's end, Send answer in the accent. The Inbox says a failed pipeline as the request's page does (Failed at
  lint), and the Discussions window's comment field has your face before it.
- **Paths and bars as designed.** The Working tree's path names its branch (Branches › main › Working tree), and so
  does a new merge request's (Branches › fix/money-rounding › New merge request). Merge held by something is a split
  button, Merge and its ▾, what holds it in its menu. Change the range is its words alone, and the path filter's
  key shows only while ⌘ is held.
- **A commit's page as designed.** Its bar is Cherry-pick…, the host and ⋯; the previous and the next commit are
  [ and ]. The diff's toolbar starts with the side panel's toggle, lit while it is shown (⌘J).
- **A merged request as designed.** Its state is the merge glyph on the requests' colour, after its number in the
  preview and first among the page's pills; the page says who opened it and the line under says into what. A
  passed pipeline reads "Pipeline passed". In the Inbox, a review asked for shows who asked, the eye on their face.
  A window with no project yet is titled Artoo, plain.
- **A comment's composer as designed.** Who reads it is a pill over the text (Everyone on !398 ▾, or Your agent),
  and its tools are Design's: Bold, Code, Link, List, Mention someone and the clip. The emoji picker (⌃⌘E) and the
  preview (⌘⇧P) stay on their keys and in the folded tools' menu. While it has the keys, a soft ring of its colour
  shows round it.
- **Settings → Accounts as it was designed.** Each account's ⋯ holds Change the token, Sign out, Disable and
  Remove…; + Add an account takes a host and its token; and a project can keep a token of its own, in the keychain on
  macOS, used before the account's.
- **Lists as items.** The merge requests' and the branches' rows are framed items under group heads with no band.
  Working tree, drafts and Local fold like a remote, and a branch's preview has its name to copy, its menu, the
  default branch's commits and New branch from here.
- **Merge opens a menu under it.** Merge ▾ shows what holds it, the route, Squash and Delete, the message and Merge
  as its last row, where a card opened over the page before.
- **The page is one panel.** As Design draws the window: the page's header and its panes in one panel, a rule
  between panes instead of a gap; the tool window a panel of its own beside it, from the top. Branches' and Merge
  requests' list takes the page's width, its tabs and filter at its own head, and the preview keeps 460 with its
  first row on the same line (drag its edge to widen it); the Inbox's tabs and filter head its list too, its rows
  items apart. Flat panes draw the same panel flush.
- **A request's Overview as it was designed.** Under the title, who wants to merge what into what, then its facts
  as pills: its state, the pipeline, approvals, the files you viewed and its version. The description stands bare
  with a pencil to edit it; reviewers, the pipeline's jobs, labels, the milestone and the changes are a column at the
  right, under the description when the page is narrow.
- **Apply a suggested change.** A suggested change in a discussion has Apply, which commits it on the request's
  branch when it is checked out, and Add to the batch, whose suggestions land as one commit. Neither writes over
  changes of your own to the file, nor over lines that changed since.
- **Snooze in the Inbox** (H, or the clock in its head): later today, tomorrow at nine or next Monday at nine; the
  row leaves every list and count until then and comes back unread. Undo in its toast. An agent's answer has the
  clock in its head too.
- **Merge requests' list as designed**: no "Updated" word in its head (the title bar says when it was fetched); a
  draft's row without the "Draft:" its title keeps, its Draft tag saying it.
- **Discussions headed by the file's own icon** (Kotlin's K), on the Overview and in the Discussions window.
- **The Inbox's head as designed**: its tabs at the left, Filter and Display at the right; Filter's field comes with
  ⌘F; no "Updated" word beside the title bar's fetch.
- **Settings at the menu's foot**, under Plugins, in place of the title bar's gear; ⌘, as before.
- **Plugins' list as wide as designed** (600, the Inbox's 500, each kept on its own), each plugin a card of its own.
- **Welcome's recent projects say when** each was last opened: Today, Yesterday, then the date.
- **A draft to your agent in a card**, its trash quiet and red, "Add to it…" under it opening its words.
- **A new Welcome.** Artoo's mark beside its name and what it is for; Start and Recent side by side, each project
  under its initials and its folder; the drop target under them.
- **Plugins' tabs and search head their list**, the search after the tabs, Sources and the order, the plugin's page
  rising beside them; Sources counts the hosts searched in a badge on its glyph.
- **Appearance's code theme shown side by side**, the old lines beside the new, as a split diff draws them.
- **A new request keeps its changes open** beside its commits while you write it.
- **The working tree in two sections.** Not staged and Staged each fold on their own, Staged there at 0 too, each as
  tall as its files; the path filter sits under Not staged's head and filters both. A file's row in every changes
  list is its type's glyph and its name in its change's colour (green added, blue modified), the numbers after it;
  the side's review bar and total line are gone — the head counts the files, the Overview says how many you
  reviewed, ⌥⇧V marks them all.
- **A comparison's tabs.** Commits · Changes in the page's bar take turns: Commits opens the commits and folds the
  changes at the panel's foot under the file shown; Changes folds the commits under the one picked and opens the
  files.
- **A new request's tabs in the bar.** Request · Changes stand where every page's tabs do, Cancel is a word beside
  Push and create.
- **The Inbox as designed.** A row's second line says who did what ("Juniper Hale mentioned you"); the discussion
  is a card headed by its file and line, its author tagged, the reply a quiet line with Resolve at its end. Filter
  and Display head the list, Display holding All projects and Done.
- **Closer to the design, page by page.** No outline marks the pane with the keyboard any more: the row the keys
  are on is ringed, as everywhere. A branch's commits read as two lines, the message and when, then the SHA and
  who. Code's tree puts a folder's chevron before it, and Code's page header says the file's last commit and that
  it is read only, and at which commit. The working tree's tabs count their files.
- **How far a running pipeline is.** A request's preview draws a running pipeline as a wavy line with the stage
  running and its jobs done of all ("test, 2 of 3"): GitLab's jobs read while it runs, GitHub's checks counted.
- **Long project names keep their ends.** In the project's menu a long name is cut in its middle
  (`payments-reconcili…h-worker`), its whole in its hover.
- **A chat heads the Agents window.** With a chat open, the window's head is that chat — its agent, its title and
  ▾ to the chats, its ⋯ — before ×, one row instead of two (`Tool::head` for a tool window's own head).
- **E closes what an agent says it did.** In the Agents window with the keyboard, E closes the first card under
  Needs you; on a request's page E still edits your last comment.
- **Find a chat.** ⌘⇧J opens the Agents window's chats with Find a chat taking the keys; each chat's row says
  who, its branch and whether it needs you, as Design draws it.
- **Copy link works on another project's pinned page** while that project is open in the window.
- **A plugin's row in the Inbox can be done.** E on a Jira row moves it under Done, with Undo in its toast, and it
  stays there after a restart, whatever the plugin reads next. Your answer or comment not sent yet is a draft
  wherever the app names it.
- **One sign-in per host for merge requests.** A fetch your SSH key can't make on its own (a key whose passphrase is
  in neither ssh-agent nor the keychain) is made over HTTPS with the host's token, which never goes into the
  repository. Refused still, it names the key and the command that fixes it. Sign out in Settings → Accounts forgets
  the token Artoo keeps and revokes it on the host when Artoo made it. A CLI's or git's token is never deleted, only
  no longer used. The Signed in tip says what the API and what fetch sign in with.
- **Plugins in ⌘K come first**, each with its stars, and a private one's lock says it is your team's and who made it.
  A team's host whose token was refused, or that can't be reached, is said in a line over Discover's list, with
  Accounts to sign in again; the bar asking to restart for a plugin is the same kind of line. Sources' menu lists
  each host you signed in to with a red bin that takes it out of the search; Search it again brings it back.
- **One look for the same thing everywhere.** A request's branches are two chips, the source filled and the target
  outlined; a source's mark is the same rounded square in the Inbox, a toast, Accounts and Tasks; the small words on
  a head (`latest`, `new`, `dev`, `To your agent`, a line `Changed`) are one badge; status dots are one size; a
  request's facts and an Inbox notice's are the same labelled rows; buttons and icon buttons take Design's three
  heights everywhere (a plugin's Update outlined, Install quiet). An agent's face is its round avatar with the
  agent's glyph, in a chat's list, a thread and a toast; an account's row is one look in Accounts and Settings → Agents.
- **Pipelines on a branch with none run** show it plainly: No pipeline yet, the branch, and Run pipeline to start one.
- **Tab reaches buttons when macOS's Keyboard navigation is on.** With System Settings → Keyboard → Keyboard
  navigation on, Tab goes on past the last list to the buttons, switches, tabs and pickers, each ringed as it gets
  the keyboard; Return or Space presses it, and Tab past the last comes back to the lists. With it off, Tab
  walks the lists as before. A click does not move the keyboard, as in other Mac apps.
- **A Jira issue's news in the Inbox reads like a notification.** Selected, its pane has a head — Jira's letter, the
  key, the title, when (the date on a hover), Done and Open issue — then who did what, what they wrote and the
  issue's facts in rows. Its row has Jira's letter as its face, the person who did it in the line under.
- **⌘K with an issue's key.** Type `PAY-412` and ⌘K lists the issue, then the commits that name it (in their body
  too), then the merge requests that name it in their title, description or branch, with `closes it` on the one that
  closes it.
- **Stage, commit and stash in the working tree.** A file's box in the working tree's Changes stages it, or takes it
  back out; what is not staged is listed first, what is staged under it, and the files on the right follow the same
  order. At the panel's foot: Say what changed…, Commit (⌘↵ in the field) and how many of the files are staged —
  your hooks run, and what git refuses is said. Stash in the bar puts every change away, new files too, and its
  toast's Undo brings them back as they were. Artoo writes only when you press; Viewed stays on each file's card.
- **Your agent can draft the commit.** An agent with Artoo's tools can draft a commit (`draft_commit`): the working
  tree opens with its message in the commit field, the files it picked marked, and Stage them over the field. Nothing
  is staged or committed until you press.
- **Group and Sort for the merged and the closed.** The merged list has Group: Day and Sort: Merged beside its
  State, as the design has them: group by the day merged, by author or not at all, and sort by when merged or by
  the last update. The closed list has the same, by its last update. Each is kept apart from the open list's.
- **Compare two versions of a merge request.** A request's Changes has Compare… beside All changes, Since you
  viewed and Commits, as GitLab compares its versions: its menu lists the pairs, the latest first, and the one you
  pick shows with its own Files and Commits. Commits still steps one commit at a time.
- **Cherry-pick and revert a commit.** A commit's page on a branch has Cherry-pick… and Open in GitLab in its bar,
  and Copy the sha and Revert under ⋯. GitLab makes the branch, as it does for a merged request, and the New merge
  request form opens on it; a commit not pushed yet says so.
- **Branches has Local and Remote tabs.** The local branches and the working tree on one, each remote's branches on
  the other, open; the counts are the tabs', and the filter finds within the tab shown.
- **The project's mark, and switching with it.** The title bar shows the project's mark before its name. A click lists
  the window's projects with the host each is kept on, the one on screen ticked, and Add a project… (the list you type
  in, as ⌘T). ⌃ + scroll over the mark switches projects as over the rail, and while ⌃ is held there the projects
  before and after it show as rows, with how to switch.
- **A swipe back ticks.** On a Force Touch trackpad, a swipe back or forward ticks as it reaches the point where
  letting go goes, or as a flick from short of it goes.
- **A focus ring where the keys are.** In the list that has the keyboard (the requests, the Inbox, Branches, a
  branch's commits, the changed files), the row ↑ ↓ moved to is ringed 1 px inside its edge, as Design's system has
  it, until the pointer moves; Settings' row the keys are on has the same ring on the hover's fill.
- **⌘K as Design draws it.** The window dims under it (not under the themes, which you try on it), it stands 96 from
  the top on the floating surface, its rows 40 high, its field's words larger; a file's folder is in the code's font,
  cut in its middle so its last folders stay.
- **Two headers.** The window's header says where you are — the page's path, starting over the page — with the
  fetch and search at its end; the page's own header keeps its tabs and actions, and a page with neither has none.
  With Settings open the header is Settings and its section alone.
- **An issue key has its tracker's mark.** Wherever a text names a key (a description, a comment, Refs in a commit),
  a small square before it shows where it is kept: the tracker's first letter on its colour, "J" for Jira, as Design
  draws it; the key's card shows the same letter. A copy leaves the mark out.
- **One height for each kind of row.** Rows, bars' controls and small buttons are 28, a tab or a control inside a row
  24, a form's field 32, as Design's system says: no more 26 or 30 here and there (Code's tree, the outline, the
  Changes, menus, the search in the title, the pipelines, the agent's form, Settings).
- **Fold all in Discussions.** The window's head folds Pending and Open and every discussion read whole at once, and
  opens the groups again.
- **Plugins are built again once.** The plugin SDK moves to 6 for the commit's events, the merged list's menus and Compare…; Tasks and Terminal come in
  new builds with the release.

## 2.3.0 — 2026-12-13

- **A merge request that can't be read says why.** Opened while its host can't be reached (or after the host
  turned it away), a request's page showed rows of tints with no end. It now says "Couldn't read !21107", why, and
  Retry, which reads the list again when that failed too.
- **Settings in cards.** Each section's settings stand in groups, as Linear's: a group's name, then its rows in one
  framed card. Review has Changes — the sample on top — and Files; Appearance Theme, The menu, Fonts and size and
  Your own; Agents a card for each agent. Each section's name in the left column has its glyph, the section's title
  is larger, and Done is a plain button at the column's foot. A search that finds nothing says so with its glyph and
  Clear the search.
- **Your agent's question in the Inbox reads as a thread.** Its pane's head names the request and holds Done and
  Open at the question, as a notification's does. Under it, one card headed by the file and line: your note under your
  face, the agent's question with its choices, then Anything to add? and Send answer.
- **Your agent's notes on its changes are in the Agents window.** Above the chats, while the branch it noted is open,
  the agent's card: the branch, how many notes on how many files, and its summary. Show on the notes' toast opens the
  window. Under it the notes, each with its file and line; a click goes to the line. The eye on the card hides them
  all. The card over the diff is gone.
- **Restart Artoo, at the top of the plugins' list.** After an install the band sits over the list, not across the
  page: its glyph, the plugin's name in bold, Restart Artoo. The restart glyph on the row and in the plugin's head is
  the accent's, no longer amber.
- **The Inbox's tabs: All, Mentions, Reviews.** Where it came from and the other kinds are in Filter, the funnel
  beside the tabs: its field finds a source, each with what is new from it, and Kind: holds Asks you and Failures.
  Filter is lit while it narrows the list, and its tooltip says to what. A row from a plugin (Jira, Sentry) shows that
  source's mark before its time.
- **Notifications: Inbox, Banner, Sound.** Settings → Notifications lists each kind's switches as three glyphs: the
  Inbox; a banner — the toast while Artoo is in front and the system's notification while it is not, one switch for
  both —; and a sound, the system's alert sound as the notice comes. Mentions and an agent's question sound by
  default. Each source's kinds are a card; macOS refusing Artoo's notifications is said apart over them, with Open
  System Settings. ⋯ on a notice's toast turns off its kind's banners.
- **Toasts as Linear's.** A toast with one action has it on its words' row, plain words before ✕ (Undo, Open,
  Settings); one with two has them under its words, the main one first and filled (Show, then Stop listening). The bar
  counting down is gone: a toast still leaves on its own, and stays while the pointer is on it. A chat's toast wears
  its agent's glyph. Toasts stay at the top right, a little narrower.
- **The project's search in Code's side panel.** ⌥⌘F opens Code with its side panel searching in place of the files:
  Search at its head, its × back to the tree, where it looked and `5 files · 14 matches` over the lines, a file a
  group. It no longer has an icon on the right edge, and takes no room there.
- **Revert and Cherry-pick… on a merged request.** A merged request's bar has Revert and Cherry-pick…, as Linear's.
  On GitLab, GitLab makes a branch that undoes the request — or makes it again on the branch you pick — and Artoo
  opens the New merge request form for it, filled in; nothing is created until you create it. On GitHub, Revert
  opens GitHub's reverting pull request as a draft (GitHub has no cherry-pick). Artoo itself changes nothing in your
  repository. While the host works, a toast says so with a spinner; when it is done the same toast says how it
  ended — the branch made, or why the host refused.
- **A report's answer as a thread.** A report you sent shows the team's answer under it, as a thread, and you can
  answer back from there. Its page opens where it is public from ↗ in its head.
- **⌘K's field on top.** ⌘K opens with its field first, as Linear's: Search or run an action, then the tabs under it.

## 2.2.0 — 2026-12-13

- **One style: Linear's, dark and light.** Artoo draws in Linear's colours, and follows the system between its dark
  and light unless you pick one. One Dark, Graphite, Darcula, Night, Paper and Colour-blind are no longer built in: a
  setting that named one follows the system. Any other theme comes as a plugin or as your own file in `themes/`.
  The interface is in Inter and code in JetBrains Mono, both built in; a person, a project or a label keeps one
  colour of its own everywhere, from its name; panes open and fold on springs.
- **One set of controls.** Buttons, checkboxes, switches, tabs, segmented switches, fields, menus and keycaps are
  drawn one way everywhere, as Linear's, and answer the pointer the same way: a step lighter under it, one more
  pressed, a filled button brighter. A label is a dot in its name's colour. Headings are no longer in capitals;
  tooltips and toasts float on Linear's raised surface. A view's switches (Split and Unified, Rendered and Source,
  Tree and List) and View are glyphs, named in their tooltips.
- **Back is a swipe.** Swipe right with two fingers on a page to go back, left to go forward: the page follows your
  fingers, its edge lights up as you near the point where it goes, and short of it the page springs back. Code
  scrolled sideways takes the swipe first. ‹ and › are gone from the title bar; ⌘[ ⌘] and a mouse's side buttons
  still go back and forward. ⌃ + scroll over the project rail steps from project to project.
- **The requests list's menus say what they set.** State: Open, Group: Whose turn and Sort: Updated stand under
  the tabs, each a menu of its own; Display is gone. A request ready to merge has Merge in green. A tab with one
  group draws no caption. An empty list takes the page, with no preview beside it: its glyph, what shows there,
  Every state and New merge request. Your own draft has Mark as ready in Merge's place, filled; its title drops
  "Draft:", and its pipeline leaves the bar for the page. A running pipeline is Material's loading indicator, a soft
  seven-lobed shape in Code's colour, no longer an amber spinner. The list's preview reads in order: the number and
  who, ⋯ and Open at the top; the title, the branches, the description; then the facts as labelled rows (Pipeline,
  Approvals, Changes, Files reviewed, Discussions).
- **A new discussion is one quiet line until clicked.** At the end of a request's Overview, "Start a discussion…"
  and who it goes to; a click, C, or files dropped on it open the composer in its place. Each discussion on Overview
  is headed by its place (the file and line, or General); one waiting on you says so in a tag on that head, and its
  reply is a quiet line beside your face, with Resolve.
- **A note to your agent is your comment.** Your face and name, To your agent and Draft as tags, Edit, Delete and
  Send on its head; once sent, You with To Claude. The agent's answers have its face and no line at their left.
  An option of the agent's form no longer turns white in the Linear theme before it is picked.
- **A new merge request looks like the request it will be.** The branches are chips with Merges cleanly and the
  commits beside them, the title is the page's title, and the description has an editor of its own: Write and
  Preview at its head, Bold, Code, Link, List and @ at its foot. Reviewers, Labels, Milestone and When it merges
  stand in a column at the right, Reviewers first: a field to search the members, those chosen under it, and the
  code owners not chosen one click away under Suggested. Template: Default is a chip at the editor's head, its
  menu over the field with what each template asks for and No template; no empty menu opens. Labels' and
  Milestone's menus float from their rows, a filter first, and nothing under them moves; a milestone's due date
  reads Nov 28.
- **Calmer side sections.** Every fold header in a page's side panel is one band: its chevron, its name and count,
  what it holds at its right while folded. Changes opens with one file too. A rendered document's header drops the
  added / changed / removed legend; Rendered and Source stand there alone. A run of commits picked as one diff
  is lit as one block with a green edge, and Commits says how many are picked.
- **Branches reads like the requests' list.** Its groups are bands with a count, a branch of this Mac's has its
  glyph in green, HEAD stands beside its name and the one checked out says so; a branch's request has its glyph.
  A branch's preview leads with its glyph in a green tile and its name, then its facts as labelled rows: what it
  tracks or is counted against, and its last commit.
- **A file's place, as breadcrumbs.** A file open in Code leads its header with its name, then its folders smaller
  after it, the middle ones folded past four, the whole path in the tooltip; Copy path is a button there.
- **The Inbox reads like the requests' list.** Its first row says how many are unread, with Read all beside it, in
  place of New and the bar's ✓✓; the rows read before the Inbox was opened sit under an Earlier band with their
  count; each row is rounded, apart from the list's edges; the header is the Inbox's name alone.
- **A notification's pane says what happened, where.** Its header holds the request — its glyph, number and title
  — with Done, Open request and the request's menu, and stays as the pane scrolls. Under it one line says who did
  what and on which file and line; the note it is about is lit in its discussion; the reply and Resolve share the
  thread's last line; the request's facts follow as labelled rows: state, author, pipeline, approvals, changes.
- **A commit's Overview as Design draws it.** Its subject larger, the page no wider than it reads well, and its
  files one framed row — their count and lines, Changes at its end — that opens them whole.
- **A suggested change reads as a diff.** A comment's suggestion shows the lines it replaces in red over the lines
  it would put in, in green, each with its sign, under Suggested change.
- **A toolbar under the lines you select.** Select lines in a diff, or one line whole, and a toolbar floats under them:
  Ask the agent, Suggest, Copy and ⋯, with Comment filled beside it and how many lines are selected. On a merge
  request, Suggest opens a comment on the lines that holds them as a suggested change, ready to edit.
- **Customize a merge request's bar.** Its ⋯ has Customize bar…: a sheet under the header where you drag what you use
  into the bar and out of it, or click it in. Each state — Open, Draft, Merged, Closed — keeps its own bar and offers
  only what can happen in it; its default set drags back in one go. Show sets the bar's buttons to icon and text, icon
  only or text only. What leaves the bar is still in ⋯.
- **⌘-click the project's name for its folders.** In the title bar, ⌘-clicking the project's name lists the project
  and every folder it lives in, up to the disk, each with where it is; one picked opens in Finder.
- **The working tree's views are its page's tabs.** All changes and Not staged only sit in the page bar beside its
  name; the head over its diff is gone, its counts staying in the side panel.
- **A hover can open the folded menu.** With Settings → Appearance → The menu → A hover on the folded menu set to
  Opens the menu, resting the pointer on the folded menu opens it whole over the page; it folds again once the pointer
  leaves it. The page under it does not move.
- **Open's pages in the order opened, and closed at once.** The ⋯ on Open lists its pages by space or in the order
  they were opened, one list with no place's head, and closes the others or all of them (⌥⌘W), pinned pages apart.
  Settings → Appearance → The menu has the order too.
- **The menu folded shows what is open.** Folded to its glyphs (⌘B), the menu keeps every page open as its glyph
  under the places, past a rule, the one on screen lit; a hover names it, its place over its whole name, and a click
  opens it. Settings → Appearance → The menu folds it too.
- **A chat's toast names its branch in a chip.** When an agent starts listening, the branch under its words is a chip
  with the branch glyph, in the code face.
- **Report a problem lists your reports.** Its window opens on the reports sent from here, Sent and Archived, each
  with what became of it; New report in its head opens the form one level down, and a report opens one level down
  too: what became of it, what you wrote, what went with it. A row's menu archives, deletes or copies its id. The form
  says what goes as Device info, The logs, The screenshot. With nothing sent yet the form is the window.
- **A tool window goes one level down.** Its head can hold a level: a back chevron and the level's name in place of
  the title, ⌘[ back while the window has the keyboard. A general discussion in the Discussions window opens there,
  alone under how many comments and whose turn it is.
- **A long discussion's middle folds.** A general discussion read whole in the Discussions window keeps its first two
  notes and its last two; the ones between fold to "4 more comments", which unfolds them.
- **Your pick, your own note.** Under an agent's question you answered, its choices stand plain, the one picked
  marked, and your answer follows as your own note: "From the toast — keep the toast short."
- **The line marker outlines its line.** After `c`, the line marked is framed in the focus colour across both sides,
  as Design draws it; a range keeps its bar at the left.
- **Changes since you viewed.** A request's ranges read All changes · Since you viewed · Commits; under the toolbar,
  Since says which version you viewed and when, and how many of the request's files changed since, with Every change
  to see them all. The version is marked "you viewed" in Versions.
- **Versions fold on a Commits page.** Each version's head has a chevron: one with commits on the page folds them, a
  replaced version unfolds to the commits it had, read from its tip; a click on one opens its page.
- **Commits newest or oldest first.** A Commits page heads its list with Commits and their count, and a menu at its
  end lists them Newest first or Oldest first, versions and all; ↑ ↓ follow the order.
- **An agent can point at a file git ignores.** The show tool no longer refuses one: Code lists what git ignores,
  faded, and opens it.
- **Recent under Code's files.** The files you opened lately are listed under the tree, each folder cut in its middle and
  its name kept; its head folds them. The tree's own head reads Files with a chevron that folds it.
- **Refresh keeps a comparison and the working tree.** ⌘R on two refs compared or on the working tree reads them
  again as they are; it showed the newest commit of the checked-out branch under their header.
- **Drafts reach the agent from any page.** Drafts written on a branch no agent works on — a compare whose head no
  chat has checked out — are listed in the session's Drafts, and Send all sends them.
- **Hide on an agent's note hides it.** The note leaves the diff at once, and Reply on the others keeps working.
- **Lighter on the battery with agents in worktrees.** Artoo no longer reads every agent worktree's whole file tree
  every 10–40 s; the pencil mark that said another chat is changing a file, the only thing that read it, is gone.
- **Merge remembers how you merge.** The merge card starts from the options this project was last merged with —
  squash, delete the branch, GitHub's method — where the host lets them be chosen; kept only once a merge goes.
- **A chat after /clear gets its comments.** After /clear in Claude Code, a comment or a message sent to the new chat
  reaches it: the agent's list_comments takes what was sent to any session of its own process, and what it says goes
  to the chat it is now.
- **A request gathered again stays closed.** An agent that gathers its whole list again with the same lines no
  longer brings back the requests you closed: only a request new to its gathering, or with a new line, is put back
  and told.
- **A resolved thread no longer waits on you.** A reply in a thread that was then resolved no longer makes a request
  yours to review: Next merge request (⌥↓) skips one you approved and viewed whole.
- **A note on a request goes back to the request.** A note you wrote for your agent on a merge request's diff, once
  answered, opens that request on its diff at the note's line, from the Agents window and from the Inbox, instead of
  the file in Code, which does not draw it.
- **Copy link on a pinned page.** A pinned page's menu has Copy link between Move to and Close in every project:
  its page on the host, for a page of this project.
- **A commit's card in lines, its SHA as code.** A SHA found in a description is drawn as code; its card opens with
  the short SHA, copy and open, then the message, who and exactly when, its refs with +2 −1 in 3 files, and the
  version it was pushed as.
- **A comparison says what it compares.** Its Commits head says base → head while open; one commit picked shows
  as a chip in the accent over the diff, 1a17ce3 alone, its × the whole comparison again.
- **Into's menu in words.** A new request's Into lists origin's branches, then those Only on this Mac, in the
  interface's type; the default says default, one only here says not on origin, and the one chosen is ticked.
- **A resolved discussion opened in its card.** A click on a resolved one in the Discussions window opens it whole
  where it is: who resolved it and when, → to its line, every note, and Reopen.
- **Who merged it, with their face.** A merged request says Into and its branch, by whom with their avatar, how
  long ago, then its commit after a dot with the commit glyph.
- **A host out of reach, said over the list.** While the requests' host does not answer and the list is kept, an
  amber band over it says Can't reach and the host, asks whether the VPN is on and offers Try again; the head says
  only how old the list is, As of 09:30.
- **The line marker's card, quiet.** Under a line marked with C: the comment glyph, Line and its number, then
  comment and range — their keys while ⌘ is held — in a card as wide as its words, without the focus ring.
- **Recent places, plainer.** ⌘E's field says Recent places, no list of kinds after it; a request's number stands in
  bold before its title there and in ⌘K.
- **⌘K's rows without keys at rest.** A row of the search window says its key only while ⌘ is held, in plain
  faint glyphs as a menu's row does, not in boxed caps.
- **Find, compact.** The find field is as wide as a word sought needs, its count and arrows right after it, the
  arrows and the close quiet glyphs.
- **A file that is not text says why.** Under This file can’t be shown as text: images are shown here, other
  binary files open where they belong.
- **Rendered · Source as two glyphs.** A document's page and the project's README switch between an eye and a code
  glyph, the one shown lit, where one glyph stood for both; the README can be read as its source, and reads at the
  width text reads well.
- **Only main, said.** With one local branch, Branches says under it why the list is short — branches made in a
  terminal or an editor show up by themselves — and previews that branch beside it.
- **A comparison's commits in two lines.** Each says its message and when over its SHA and who wrote it, as a
  branch's commits do; without its card, its tooltip says a click takes it alone and ⇧ a range.
- **The Discussions window as Design draws it.** A card says where it is and how many notes first, then who and
  what; the coloured whose-turn glyph is gone (Reply is on the card's hover). Pending and Open fold by their heads,
  and the tabs stand at the left, each its own width. Each card holds who began it and their words over two lines,
  its notes counted beside them; its place's line ends in when. An outdated one says Changed in amber or Line gone,
  without its version, and offers Resolve under the pointer; a resolved one is quieter, with a grey tick.
- **A request's commits by version.** Its Commits list each version newest first — its number, how it came and
  when, its commits counted — with the commits it brought under it; a version whose commits are gone says what
  replaced it. Each commit is two lines, its SHA and message over who wrote it, its size over its time. The list's
  State menu draws each state by its glyph and count, and Every state with all of them.
- **No discussions yet.** A request with none says Discussions 0 and a line with its glyph, and its composer asks to
  start a discussion, the same words as when it has some.
- **A link's tip and a request's card.** ⌘ held over a link says where a click goes in a tip under it — what opens
  it and the address —, no longer at the window's foot, and no card comes over it. A request's card has its glyph,
  number and state at its head, who and when on one line, its branches as chips, and a foot with its pipeline said
  and its approvals counted in words. A commit's SHA written in a text is a link to its page, its card on a long
  hover.
- **The menu in its sections.** The places first, each a row; Pinned after them, before Open; Open with what is open
  in each place under a head of its own — its glyph in its colour, its name, how many pages — which folds it; Groups
  last, while it holds a group. No tree's line under the pages. A page's menu has Rename…, Pin to every project and
  Move to first; a pinned page's Rename…, Unpin and Move to; a group's New subgroup…, Rename…, Move to and Ungroup, then
  Pin to every project, then Close its pages, saying how many.
- **Fewer words at rest.** The Inbox's Read all is a double check, named in its tooltip. The last keys drawn on the
  resting screen — Send answer's ↵, Show it anyway's ↵, the plugins' search's ⌘F — show only while ⌘ is held, as
  every other key does. A menu's keys too, and the last ones left: Save's ⌘S in the theme editor, the commits'
  search's ⌘⇧F, the agent picker's ↑↓ and esc.
- **Chats archived and deleted.** In the Agents window a session's head is the chat you are in — the agent, its
  title, ▾ to the chats — with ⋯ for Rename, Archive and Delete…. In the chats' list a row under the pointer has
  Archive and Delete…; at the foot, Archive quiet ones archives those that ended with nothing waiting, and Archived
  shows the archive, where a row comes back. Delete forgets what Artoo keeps of a chat, not the agent's transcript.
- **A session's discussions, read at a glance.** In the Agents window what needs you comes first, then what the
  agent works on, your drafts and what is done — the rest folded under their counts while something needs you. Each
  card says where it is with its file's glyph and when it last moved, your words as a quote, then the agent by name and
  what it did: asks, or says it did it. What it says it did has Done, Reply and Show the change, and Needs you's header
  Done all; a question stays until you answer it. A question's note and its send are one row: Send answer with a
  choice, Send with the note alone.
- **The Agents window's drafts as items.** With no session to take them, your drafts fold under Drafts and its count,
  why they wait in the tooltip of the ⓘ beside it; each is an item, its words first and where it is under them, its
  branch only when it is not the one open.
- **Keys recorded in place.** In Settings → Keyboard, double-click a row or click its keys and the row records: its
  keys struck, the key you press shown beside them, ↵ keeps it, esc cancels, ⌫ leaves it no key. A key another
  command has is an amber glyph, whose it is on hover; Reset is a glyph before the keys, what it goes back to on
  hover. The Change button is gone.
- **Plugins: Sources and the order as icons, the facts in one row.** Right after the tabs, Sources (how many are
  searched on it) and the order are two icon buttons, named in their tooltips. A plugin's facts — stars, downloads,
  version, license — are one row, each with its glyph and no title over it; whether it has a build for this Artoo is
  a green check or an amber glyph, its words on hover (the Artoo its newest build needs, when it names one). In the
  list such a plugin's button is that amber glyph, and on its page Install waits.
- **Accounts in one card.** Each account is a line: its glyph, the host and who you are there, Signed in or No
  token, and a folder with how many projects use it (their names on hover); Sign in when it has no token, else ⋯
  with Change the token, Test the token and Sign out.
- **About as cards.** Settings → About leads with Artoo's mark and what it is for, then Updates — this release, what
  the last check said and the build under it, Check now, and the automatic check — and Settings files: the settings
  file, opened in your editor, and the folder with its path, revealed in the Finder.
- **Set up is a dialog.** It opens over Welcome or the page, dimmed under it, with its parts as steps on one line —
  the one here filled, one done before it checked — and Back and Next at its foot (Skip went: Next was the same).
  Agents says what Artoo does with them; Codex has Connect as Claude Code has, Artoo running its command, and each
  agent's command stands on its own line with a copy button. Keys says what its switch is for.
- **Clone says where before it clones.** Clone from a URL has no URL label; under its field, Into names the folder
  the clone goes in (the last one picked, else ~/Code) as a chip that picks another, and Clone clones straight there.
  Recent stays under a welcome's card.
- **A note on a rendered document says where.** Its head reads On "Build" after Your agent: the block it is on.
- **Toasts as a deck.** Several toasts fold into one deck, the newest in front and a count on it; point at it and
  it spreads. They leave one at a time, the front first, and the ones behind keep their time until they come to the
  front.
- **Theme plugins.** Share a theme on GitHub as a plugin — its JSON alone, nothing to build — and anyone installs it
  from Plugins → Discover; its themes are in Settings → Appearance under its name, and its updates come as any
  plugin's.
- **Pinned pages.** Pin a page to every project — from its row's menu, its ⋯ or ⌘K — and it stands at the top of the
  menu in each project, marked with its own project's, as you left it. Click it to read it where you are; × or ⌘W
  closes it in every project, Unpin brings it back to its project. Pinned pages drag, group and rename like any
  other.
- **Search the code from ⌘K.** ⌘K has a Code tab, and its All lists the lines of the repository's files that hold
  the words. ⌘⇧F searches the page's own kind of thing: the code in Code, the requests in Merge requests and the
  Inbox, the commits in Branches, the tracker in Tasks.
- **A calmer menu.** ⌘B folds without shaking, and the pages under a space grow back as it opens. The spaces carry
  their icons in their own colours, and a request's page shows its state's colour. The side panel slides out when a
  tool window takes its room. ⌘J hides it in one space and keeps it shown in the others.
- **Move to, one level at a time.** A group's subgroups open beside it on hover. Groups go five deep at most.
- **Pages close as you expect.** ⌘W shows the next open page, never the space's start while a page is left; ⌘⇧T
  opens again the page you closed last.
- **Requests.** A group's heading in the list says it folds. Labels and the milestone are a line of the head, with no
  empty column beside the cards. A discussion's card ends with Reply and Resolve, and an outdated one can be resolved.
- **Inbox.** A notification you looked at is read. Those you mark done stay under the Inbox's Done, newest first.
- **Code.** The tree shows ignored folders such as build and .idea faded, gives each file its type's icon, and opens
  and folds its folders smoothly.
- **Branches.** The working tree's row says clean or changes in colour, and the branch checked out is a chip.
- **Agents.** The Agents window lists every unsent draft, even with no session open, and Done keeps its size as it
  folds. An agent can list the project's merge requests, and, with the Terminal plugin, list, open and read its
  terminals and type a command into one waiting at its prompt.
- **Report a problem** sits on the right stripe after Agents, with less to read and its log folded until opened.
- **Smaller things.** The project rail sits on the window's edge. An empty field's caret stands over its placeholder.
  A plugin's list takes ↑ ↓ ↵ as Branches' does. The Terminal space opens with its list hidden, so a terminal has the
  whole width.
- **Plugins.** The plugin SDK is 4.0.0: plugins are built again for this release.

## 2.1.0 — 2026-12-03

- **Smooth on large projects.** ⌘K and search everywhere stay smooth on a project of tens of thousands of files, and a
  commit or request of thousands of files opens, lists and scrolls without freezing. ⌘F in a request counts the hits
  of the diff on screen.
- **Pipelines in Artoo.** A Pipelines window beside a branch or a request lists its runs and their jobs by stage: run
  a pipeline on the branch (on GitHub, a workflow that may be started by hand), retry or cancel one, play a manual job
  such as a release build, and open a job's log and what it built.
- **Selection as you expect.** A drag or ⇧-click after a double or triple click grows by whole words or lines.
- **Each section keeps its own state.** V on a request's Overview no longer marks a file in Changes, and an agent's
  comment on your branch shows on that branch alone.
- **Reviewed requests.** A request whose every file you viewed on All counts as reviewed.
- **Reply on Overview.** A discussion's card on a request's Overview has its own Reply.
- **Reviewers in the head.** A request's reviewers stand in its head on one line, the rest behind +N.
- **Groups, simpler.** Nothing is written beside a page you drag; a tab's row makes an empty group, and a group stays
  when its last page leaves it. A request an agent opened stays closed once you close it.
- **Agents arrange Artoo.** Asked to, an agent lists the pages open, opens or closes one, makes and changes groups and
  runs ⌘K's commands — never one that sends, approves, merges or marks reviewed.
- **Plugins outlast updates.** A plugin keeps working in every Artoo release whose plugin SDK is the one it was built
  for; a plugin's release can offer one build for all of them.

- **Room for a terminal.** Every theme carries sixteen terminal colours, and a plugin's page can take every key but
  Artoo's ⌘ keys, ask before it closes, mark its row in the menu, add New terminal here to Open in, and list its own
  finds — a terminal's saved commands — in ⌘K. The Terminal plugin uses them.
- **Emoji from the composer.** ☺ beside the formatting buttons, or ⌃⌘E, opens the emoji picker; ↵ puts one where
  you are writing.
- **Comments on a request's Overview.** Its discussions stand after the description as cards, with a comment box
  under them; + beside a paragraph of the description writes a note for your agent on it.
- **Groups of open pages.** Drag one open page onto another, or use Move to in its menu; groups fold, hold groups
  of their own, and pages and groups drag into the order you want — or move with ⌃⌥↑ ⌃⌥↓ —, kept per project. A
  new group goes to the bottom of its list. A group can hold pages of several tabs: it then stands under a Groups
  tab of its own, there while it holds a group, and dragging a group below the last tab takes it there.
- **Edit your own request.** Its title and description change where they stand, and Draft becomes ready from its
  state, or with ⇧⌘R on its Overview; an agent can propose an edit, which you compare and save with its button or
  discard.
- **Links say where they go.** A link to a page no part of Artoo knows shows that page's title on its card, and a
  click on the issue key in a page's title opens the issue.
- **Merged requests.** A menu beside the list's tabs shows the open, merged, closed or all of them; merged ones
  stand by day and say who merged them into what, and when.

## 2.0.0 — 2026-11-17

- **GitLance is now Artoo.** The app, its window and its menus are Artoo's, and it lives at Thernal/artoo. The first
  start takes everything GitLance remembered — the hosts' tokens, the marks of what you reviewed, the settings, the
  keys, the pictures — from GitLance's folder, which stays as it was, so GitLance still opens beside it. Set up →
  Agents connects your agents again under the new name, GitLance's entry and skill removed; Codex is given the
  command that does the same.

- **Plugins.** Artoo loads plugins as it starts: native libraries built against the SDK each release carries.
  Plugins, at the foot of the menu, finds them on GitHub (the `artoo-plugin` topic), installs, updates, turns off and
  removes them, and says why one was not loaded. One built for another Artoo is refused before any of it runs; one
  that stops Artoo is named at the next start, with Turn it off and Report. The first is Tasks
  (Thernal/artoo-tasks): Jira and Trello boards and issues beside the code. A plugin of your own starts from
  Thernal/artoo-plugin-template.

- **A round over the whole app.** The merge requests list says whose turn each one is, a request's Overview what is
  in the way, and coming back after a push shows what changed since you read. Code goes to where a name is declared,
  finds in the file and searches the repository. Settings finds a setting by its words, ⌘K knows where you are,
  holding ⌘ shows the keys, the Inbox says what happened and from where, notifications are switched per source,
  images open whole, and a comment takes a screenshot or a file.

- Every change since GitLance 1.3.0 is told in the release candidates' sections, 2.0.0-rc.1 to 2.0.0-rc.5, and
  listed in the commits.

## 2.0.0-rc.5 — 2026-11-16

- **A narrow window's side panel is solid.** Opened over the page as a drawer, a plugin's panel (Tasks' boards) is
  drawn on the window's ground; the page showed through its rows before.
- **Plugins can bring the side panel back, and refresh ⌘K.** `Frame::side_shown` and `Frame::show_side` let a
  plugin's key into its panel's list show the panel hidden with ⌘J, or open the drawer in a narrow window;
  `SearchWindow::again` finds again for the text typed when a scope's finds have changed. For plugins built with
  this release's SDK.
- **⌘Z undoes a plugin's toast too.** A toast a plugin raises with Undo (Tasks' reassignment) is undone by ⌘Z as
  the app's own are; ⌘Z pressed only those before.
- **The last folds that snapped move.** An update's commits, a remote's branches and a file's lines in Search open
  and shut in size and alpha as every other fold does, their chevrons turning, the requests list's groups' too.
- **⌘K's tabs scroll.** When they do not fit, they scroll sideways: the tab you step to with ⇥ stays in sight,
  and an edge with more tabs beyond it fades. Actions ran past the window's edge before.
- **Commits folds as it moves.** On the branch checked out, the Commits section folds and opens moving, its rows
  fading, as every other section does; it snapped shut before.
- **The way to connect an agent stays.** Settings → Agents keeps it once an agent is connected: `Connect again` for
  Claude Code (a profile added since, or Artoo moved), and Codex's command to copy.

## 2.0.0-rc.4 — 2026-11-14

- **Plugins: a page of their own.** Plugins left Settings for their own page, at the foot of the menu under the
  spaces: `Discover` finds plugins on GitHub (the `artoo-plugin` topic) with their stars, downloads and last release,
  `Installed` lists yours with the updates waiting (`Update all`), `Local` the folders you build from. A plugin's page
  has its README, its versions and its one action (`Install`, `Update to 1.3.0`, `Turn off`, `Remove`). A first
  install from an author asks once whether you trust them; a restart bar says what waits for the next start. ⌘F is the
  page's search, ⌘K lists plugins under `Plugins`, and Settings' search finds the way there.
- **A screenshot in a comment.** Every comment composer takes an image or a file: paste a screenshot with ⌘V, drop a
  file on it, or pick one with its clip (⇧⌘A). Each is a tile under the text with its upload's progress and ✕;
  `Comment` waits until every upload is done, and a failed one turns amber with `Try again`. A GitLab merge request's
  comment uploads it to the project; a note for an agent keeps it on this Mac and gives the agent its path. A GitHub
  request offers no clip: GitHub has no upload for a comment's image.
- **No copies of a tab in the rail.** A project an agent had left news for opened in one more tab every 30 seconds
  while the window's tabs were still loading (on a first start, while macOS asked whether Artoo may read a folder),
  until the rail was full of copies; a tab still loading now counts as open.

## 2.0.0-rc.3 — 2026-11-13

- **The Inbox needs no GitLab.** Its news comes from plugins and agents too, so it opens without a token, a remote
  or git, and lists what they bring at once; with nothing from any of them it says `Nothing needs you`.
- **Plugins: a page's own `⋯` rows, and ⌘S in a plugin's card.** A plugin page's `⋯` holds its own rows (Copy key,
  Copy branch name) though no button folds into it; ⌘S reaches a card a plugin shows over the window (New task keeps
  a draft) unless a theme is being edited.
- **Plugins: a space's own keys, its ⌘K Here, its page bar, its Inbox rows' facts.** A plugin binds bare letters to
  its own space (`space == tasks` in the key's context), where they win over the app's; its pages say what ⌘K lists
  under `Here` before anything is typed; its page bar holds its own path, view switch, filter (⌘F, ↑ ↓ ↵ in it) and
  buttons, folding into `⋯` as the app's do; and a row it lists in the Inbox shows its item's id, where it is, its facts labelled and
  `Open PAY-412`, with Done. Settings → Accounts heads the hosts `Code hosts`, for a plugin's trackers to follow.
- **MCP: a plugin's own tools.** A plugin gives agents tools of its own — a tracker's plugin reads an issue whole, or
  searches — and Artoo's MCP server lists them beside its own while Artoo runs with the plugin on; the agent's call
  runs in Artoo, in the plugin. A plugin that stops as it installs takes its tools with it, and one turned off in
  Settings takes them at once, the agent told its list changed. A tool's name is the plugin's namespace and a name
  (`jira.issue`), which the agent calls as `jira_issue`.
- **Agents: a note for an agent on what a plugin shows, not only on a line.** A plugin declares kinds of place — an
  issue's paragraph, a board as it is filtered — and a note written there waits, works and finishes in the Agents
  window beside the others, read by the plugin's words (`PAY-412 · description · ¶4`). The agent gets the plugin's
  context for it and the name of the plugin's tool that reads more; a click opens the plugin's page. The Agents
  window is in a plugin's space too, so a note added there opens it beside the page.
- **A plain folder and a repository with no remote: every page opens and says what is missing.** The menu no longer
  greys Branches and Merge requests or writes under them; each opens like any page. A plain folder's say `Not a git
  repository`, `notes has no .git folder`; a repository with no remote says `No remote` once, on Merge requests, with
  what they need it for. The bar over such a page is its name alone.
- **Branches: a Viewed box on every file, kept while an agent commits.** A commit's, a branch's and the working
  tree's files each have a `☐ Viewed` box on their card instead of Mark reviewed; a tick folds the card to its head,
  and the list over them counts `1 of 3 viewed` (⌥⇧V still ticks them all). A tick stays while commits leave the file
  alone; when one changes it, the file unticks itself and carries `↻`, `Changed since you ticked it`. Each commit row
  says how much of it you viewed — `1 of 3`, `✓ viewed` — counting a change you ticked before it was committed. Folders
  carry no box, `Filter by path` shows over three files, a click on a commit's id copies the whole of it, `Message ▾`
  says `4 more lines ▾`, and `231a547 · against its parent` and a branch's `Since merge base · Direct · Swap` went.
  A merge request's own diff keeps Mark reviewed. The branch checked out has one page, the Working tree: its commits
  over every file it changed since main, committed or not, `Checked out feature/login-state` first in its facts.
- **Code reads any revision, and says which once; main's page is laid out like a branch's.** The chip over Code's
  tree, `working tree ▾`, drops a list under `Filter, or a commit id`: the working tree, HEAD, the branches, origin's
  and every tag, highest version first, in a list that scrolls; what you type filters it, and any id or `HEAD~3` is
  offered with its message. At another revision the chip is tinted, `release/2.4 ×`, and × goes back to the
  working tree; a file's head says only `19 lines`, without `read only` or the revision again. A commit's and a
  branch's menus gain `Browse files here`. main's page offers a quiet `Compare… ⌥⌘C` instead of Create merge request,
  has the tabs `Commits 10 · Changes 3` (⌃⇥ turns them over) with the commits running to the column's foot, and a row
  `Remote origin · in sync · Latest 231a547 · 25 d ago`; a section's key is a keycap, `⌃2`. A run of commits is
  called `2 commits` in the path, and a branch's remote reads `origin · in sync`.
- **Code goes from a name to where it is declared, to a line, and says where you are.** ⌘-click a name, or put the
  caret on it and press F12: a card opens under the line, `By name · 3`, the declaration in this file first and then
  the others, `LoginState.kt:3` with its line and folder, the name underlined in the accent; ↑ ↓ ↵ open one in the
  preview tab, ⌘↵ in a tab of its own, ⇧F12 searches the word in the repository. A card opened at the window's foot
  scrolls into view. Holding ⌘ underlines a name under the pointer that is declared somewhere. A name declared once
  elsewhere opens straight away. There is no language server: the repository's declarations are read by their keyword
  (`fun`, `class`, `enum class`, `struct` …) the first time you ask, and a file you or an agent changed since is read
  again at the next ask — Java's methods, which no keyword declares, are not found. ⌃G (or a click on the file's
  `N lines`) puts `Line` in the file's head; ↵ goes there, `42:7` to its seventh character with the caret. Over the code, a line names the declarations you are
  inside — `class LoginViewModel › fun submit` —, and a click goes to one.
- **Code finds in the file you read, and the repository has a search.** ⌘F on a file in Code opens a find bar under
  its head — `amount`, `.*`, `1 of 2`, ↑ ↓ × — with the hits tinted in the lines and the current one filled. A minimap
  at the code's right draws the file small, each run of characters in its colours, marks the find's hits where they
  stand in their lines and the lines that differ from HEAD (they have a bar
  beside their numbers too), and shows what is on screen as you point at it; a click or a drag scrolls there. ⌥⌘F
  opens `Search in payments-service`, a window on the right with its icon first on the stripe: every file of the
  repository, `capture · 37 in 4 files · working tree`, the lines grouped by file — a file's head folds them —, each
  in its colours with every hit on it marked. ↑ ↓ ↵ or a click open a line in the diff when it changes that file, else
  in Code at its line, in the preview tab, and the window stays for the next one; closed and opened again, it has your words and what it
  found. It reads nothing as it opens and searches while you type, in the background, hits coming in as they are found
  (`Searching… 240 of 587 files`); typing on narrows the last search, so a large repository stays quick.
- **A setting changes where it annoys you.** Right-click a button in the title bar — a plugin's too — and `Hide` it;
  Settings → Appearance lists what is hidden with `Show all`. Right-click the fetch status for `Retry` and `Stop
  fetching this repository`. Settings asks less: generated files always start folded — those the repository's
  `.gitattributes` marks `linguist-generated` too, and not those it marks `-linguist-generated` — and tabs are as wide
  as each project's `.editorconfig` says, with no option for either; the projects inside the menu of spaces went (Rail and
  Tabs stay, and a Menu kept opens as Tabs); About gains `Open settings folder`. A `Colour-blind` theme ships: One
  Dark with blue for added lines and orange for removed ones.
- **Themes are one row each, and plugins can bring them.** Settings → Appearance says `Theme  ● One Dark ▾` and
  `Code theme  ● Same as Theme ▾` instead of two walls of cards, so the fonts are on the first screen. Either row drops
  every theme in one list under it — `Filter 30 themes`, grouped `Built in 6 · From plugins 22 · Yours 2`, each with
  its swatch and the one in force checked; ↑↓ tries the theme on the whole window, ↵ keeps it, esc goes back to the one
  you had, and `Edit` sits on the row you are on. A code theme's contrast on the window's diff is a muted fact on its
  row (`2 under 4.5:1`) rather than red on the page. Your themes and the file icons fold into one `Your own · 2 themes
  · 4 file icons` row, and Set up's Look shows the same two rows. A plugin brings its themes as theme files
  (`artoo_ui_kit::theme::add_plugin_themes`); editing one makes a copy of your own.
- **Settings finds a setting by its words.** `Search settings` heads the left column (⌘F while Settings is open):
  typing lists the hits under their sections, each with its own switch or chips, and every section counts its hits;
  ⌘K lists settings too — `font` finds the faces, `notifications` what Notifications holds. The sections say what is
  in them — `Review · Appearance · Keyboard · Notifications · Projects · Accounts · Agents · Plugins · About` —:
  where files and repositories open moved to Projects, with this repository's own settings under its name, and Check
  for updates to About. Rows are 44 px in one 640 column, a row off its default has a dot and `Reset` on hover, `Done`
  sits at the foot of the left column, one editor found is said in plain words, and `Format comments as markdown`
  left (its key, ⌥M, stays).
- **A setting found is its own row, with what found it marked.** Search settings shows every setting live where it can —
  `dark` the Theme row, `claude` Claude Code's, `notif` System notifications and the Dock's count — with the words you
  typed marked and, when a row was found by a word it does not show, that word under it (`dark`, `In Notifications`).
  A setting picked in ⌘K lights its row. Settings walks by keys: ↑ ↓ change the section, ⇥ rings a row, space flips
  it, ← → step its choice.
- **A failed fetch reads as a fact.** The title bar says `Can't reach origin · fetched 14:32` beside an amber dot, the
  remote by its own name (the one git could not reach, of several), with `Retry` as its own button, instead of a red
  sentence; its tooltip names the host, the likely cause and the last fetch. Sentences that described a page went — how
  Artoo signs in, the faces, Raw / Rich's key, Merge's warning, the Agents setup line, the Inbox preview repeating its
  row — and the layout's fold widths moved to the interface size's tooltip. A row's tooltip says what the row does not —
  `Juniper Hale · feature/login-state → main`, `updated Thu 15 Oct 2026, 16:25` — and the title or a part only when the
  row cut it, in the merge requests list, a request's commits, its versions and the Inbox. Every tooltip now opens after
  the same 800 ms, and the merge card's × is named.
- **The Agents window is grouped by what you owe.** `Needs you`, `Working` and `Done` replace the filters; a row is the
  agent's own last words — `One sealed class, or a sealed class and a separate error type?` — with where and how long
  ago under them — a comment of yours says how long ago from when you wrote it —, and one button for the one thing to do
  (`Answer`, `Send`); the rest is in its right click. An answer you picked and have not sent yet is said under the
  question: `Your answer: From the toast`. The header names the chat your notes go to. The stripe counts what needs you,
  a tab behind another takes its agents' answers too — the rail counts them and `Claude asks you` arrives as a
  notification —, and Settings → Agents says which profiles are connected (`~/.claude connected · ~/.claude-work not
  yet`), showing the command by hand only when connecting failed.
- **The composer opens public on a merge request.** A comment on a line of a request's diff starts orange, for everyone
  on it — `To: Everyone on !398` over the text, `Comment on this line`, and `Add to review` beside a filled `Comment`. ⇥
  turns it into a note for the chat working on this branch and back; the chip's ▾ lists everyone on the request and
  every agent chat of the project — its letter on its hue, its name over its branch, whether it listens — and the note
  goes to the chat picked. A reply says who reads it the same way, `To: Everyone on !398` over its text, and ⇥ turns it
  into a note for your agent. ⇧⌘↵ in a reply keeps it pending with your review instead of posting it, and a pending
  comment can be edited before the review is sent.
- **Discussions count the work left.** The window says `Discussions · 3 open`, each row ends with who moves — `waiting
  on you` or `waiting on Ember` —, pending comments come first and resolved ones fold under `Resolved · 4`; its icon
  counts open and pending, and ⇧N walks only the open ones. A general comment opens whole in the window, every note,
  with Reply… and Resolve under it, and the reply is written right there. Its foot is a field, `Comment on !398 ⌘↵`,
  that writes a comment on the whole request; ⌘↵ with nothing being typed opens it. A pending comment's right click and
  ⌘K offer Send now; Reply has its own ▾, `Reply and resolve ⌥⌘↵` or, on a resolved discussion, `Reply and reopen`. A
  comment to your agent goes away by its state: a draft is deleted with Undo, a sent one withdrawn, one the agent read
  archived, under an archive icon — never erased. A comment changed after it was written says so: `20 min ago · edited`.
  Edit and Delete on your own note sit in its hover bar beside ☺+.
- **The diff keeps its room.** The narrow steps measure the diff, not only the window: when it would fall under 480
  px the side panel folds into the menu's column first, and only then does a tool window float. The room is measured
  as the window lays it out, so with projects as tabs, or in zen, the side panel stays where it fits. At 1 100 px with
  Discussions open that is about 590 px of diff instead of 305. The right stripe holds the windows you work in —
  Discussions, Agents, Outline —; Report a Problem… is in Help, ⌘K and ⌥⌘/, and the Inbox has no stripe at all.
- **Back goes where you jumped.** A file picked, ⌘P or a line gone to is a stop of its own, so ⌘[ after a jump in a long
  review scrolls back to where you were instead of leaving the request; scrolling is not a stop. ‹ says where it goes —
  `Back to !415` — and holding it or its right click lists the last places, a place by its file and line
  (`LoginViewModel.kt:46 · place`). ⌘E lists what is open first, the latest first (`!398 … 3 of 8 reviewed`) with the
  menu's dots for drafts and news, then the places you chose, and opens on the second row, so ⌘E ↵ returns you. A
  request only looked at is one italic row in the menu that the next one replaces; marking a file, a comment or an
  approval keeps it. An open row's right click closes it, the others, all of them or the merged ones.
- **Hold ⌘ to see the keys.** Held a moment, ⌘ shows each repository's ⌘1…, and ⌘B ⌘[ ⌘] on the title bar's buttons; ⌃⌘
  shows the spaces'. One of these done with the mouse says its key a moment at the window's foot — `Collapse the menu
  ⌘B` —, once for each key. Settings → Keyboard turns these helpers off. Settings → Keyboard reads by headings — Move,
  Comment, Find, View, Requests, App, each command under the one it says — with the menu's names, Change on the row you
  point at and on the one ↑ ↓ from the filter are on (↵ changes its key), and a clash says which command it shares the
  key with. Create merge request moves to ⇧⌘M, its key in its tooltip.
- **⌘K knows where you are.** Opened empty it lists `Here` — on a request `Approve this merge request`, `Submit review`,
  `Merge…`, `Copy link`, `Next merge request`, each with its key — then `Recent`, the places you last chose, a file with
  the request it was in and the line you left it at (`AuthApi.kt !398 · line 23`), each row with its icon. Approve,
  reply, resolve, edit, react and the other acts are in it now, and a command that matches what you typed comes first.
  The title bar's field reads `Search or run an action`, and ⌘K's own field `Search`.
- **The keyboard goes further in a request.** `c` with nothing typed stands on the change you are at — `Comment on line
  47`, ↵ writes there —, ⇧↑ ⇧↓ stretch it over lines, and `n` `p` (and F7) carry on into the next file. The discussion
  the keys act on wears a ring: a click or ⇧N gives it, esc lets it go, and `x` on it says `Resolved ·
  LoginViewModel.kt:47` with Undo — ⌘Z undoes the newest toast's. ⌥1 ⌥2 ⌥3 go to Overview, Commits and Changes. On the
  merge requests list ⌃⇥ steps All · To review · Mine, whose counts follow the filter — a merged or closed list reads
  on to its end while you filter, so `30+` becomes `75` —, and in the Inbox its kinds; the
  filter finds an author by username too and marks what it matched, the starts of words included (`juha` marks
  **Ju**niper **Ha**le). On Windows and Linux a tooltip spells a key as it is bound there: `Overview Alt+Shift+1 ·
  Ctrl+I`.
- **A request's Overview shows what is in the way.** `In the way of merging` lists each reason under the facts —
  `Approvals 1 of 2, one more needed`, `Pipeline lint failed  Pipeline →` — without opening Merge. The author and the
  branches are said once, beside the title; `Your review 0 of 8 files` replaces "Reviewed", and the facts end with
  `Commits 3`. The column beside the description adds Labels, Milestone and `Discussions 1 open · 1 resolved →`.
- **A new request can ask anyone in the project to review.** Reviewers lists everyone in the project by name as it
  is focused; type to find a member by name or username; ↵ adds them. The list opens over the field where there is no
  room under it. With nothing to merge, Create reads `Create · Nothing to merge` and cannot be pressed. ⌘K's
  Create merge request… opens the same form; the one-question-at-a-time card is gone.
- **The merge requests list says whose turn each one is.** Groups are `Waiting on you`, `Waiting on others`, `Yours` and
  `Done`, from what happened on the request: a comment hands it to the author, a push or a reply brings it back,
  approving ends it until the next push. Each row ends with the turn — `Waiting on you · 1 reply`, `Waiting on Juniper ·
  1 thread`, `You approved` — and its second line reads `!398 · Juniper Hale · ✗ lint · 1 of 2 · +120 −34 · 2 open · ⚠
  conflicts`, a target other than the main line last; a narrow list drops the least needed parts whole,
  measured in the face you chose. `New` marks a
  request you never opened, `Draft` a draft, which sorts last. The preview shows Size, Pipeline, Approvals, Reviewers,
  In the way, Discussions and Your review as labelled rows. `Display ▾` groups by author or not at all, and sorts by the
  oldest opened (`opened 12 d ago`) or by size. A request's facts are read a few at a time, the one you pick first, and
  kept for the next start. A reviewer is called what GitLab or GitHub calls them, not by their username, and a request
  whose branch you have not fetched still shows its size, as the host counts it.
- **A request's Changes is one bar, one toolbar row, then the files.** The title sits in the page bar after `!398`, with
  the failed job (`✗ lint`) beside Submit review; the row over the diff and the file row are gone. The current file's
  header holds `1 change ↑ ↓`, Open in Zed and Mark reviewed, and stays at the top while you scroll through it.
- **The description is a click away.** `Description ▾` after the title opens it over the diff, with the issue it is
  for above it (`PAY-123 ↗`). In Commits, a commit with a body shows its first line under the subject.
- **Merge says what is in the way.** `Merge · needs 1 approval`, `· lint failed` or `· conflicts`; more than one reads
  `Merge · 2 in the way`, and its list links each to its fix (`Pipeline →`).
- **Done reviewing sends what is pending.** When every file is reviewed, the card's green `Submit review · 3 ⇧⌘↵`
  sends your comments, with your approval when you may give it. `a` with comments pending opens Submit review on
  Approve instead of approving without them.
- **Coming back after a push shows what changed since you read.** A request you read before its last push opens on
  `Since v2`: only the files that push changed, each marked `↻ v2`, `3 files` beside the switch and `5 unchanged` at
  the foot of the list. `All · Since v2 · Commits` takes you to the whole request or one commit at a time, and `s`
  goes between All and Since. Versions tags v2 `you read`. The request's compare sides moved into View ▾.
- **The diff's toolbar and the page bar fold instead of cutting.** As the window narrows, Submit review keeps only its
  icon and Approve drops its key; Collapse all, then Split · Unified, go into View ▾.
- **A toast says who sent it, and you can hold it or turn it off.** It reads top to bottom: `GitLab · Ember Lind
  mentioned you`, the request under it, then `Open ⌥↵` and `⋯`; a plugin's starts with its name, `Jira · Assigned to
  you`. A bar shows the time left and stops while the pointer is on the toast. `⋯` turns that kind's toasts off —
  `Toasts for Mentions are off · Undo` — or opens Settings → Notifications. Toasts sit under the page bar, no longer
  over its buttons.
- **The Inbox says what happened, and from where.** Its filters are what happened — `All 7 · Mentions 1 · Review
  requests 1 · Asks you 1 · Failures 3` — whichever source it came from, and `Source: All ▾` lists every source, a
  plugin's too, each with what is new in it; type to find one. Each row names its source before its time
  (`GitLab · 6 min ago`), a failed pipeline reads `Pipeline failed` and an assignment `Juniper Hale assigned you`
  instead of both "has a to-do for you", and a row from GitHub no longer starts with a blank. New rows come first under
  `New 7`, then `Read`. ⌘F filters the Inbox by its words.
- **Nothing in a narrow window is cut off.** At 700 px the title bar keeps its search and its gear, its fetch status
  shortened to `Fetch failed · Retry`; what the page bar has no room for goes into its `⋯` — Merge, Open in GitLab,
  Copy link —, and `Approve 1/2` drops its key. Split is marked only while the diff is split: a diff under 700 px is
  unified, Split dimmed with its tip `Split needs 700 px`, and a diff that wide splits whatever the window. The menu's
  edge drags, from 216 to 360 px.
- **A list that could not be read says so.** It reads `Couldn't read the merge requests` instead of "No merge requests
  yet", under `Can't reach gitlab.example.com · list from 14:32`. An empty list is its state and its button —
  `Nothing to review`, `No mentions`, `No open merge requests` — without a sentence on what it is for; a filter that
  finds nothing says where it looked and clears with a click. Agents says `No chat listens here` with `Set up…`.

- **Cut text keeps what tells it apart.** A path is cut at its front, so its file name always shows
  (`…/viewmodel/impl/LoginViewModelImpl.kt`), and a name too long alone loses its middle; two branches that start
  alike keep their endings. Every cut ends in `…`, two-line text too, and F1 (or ⌘K's Show the whole text) opens the
  whole text of the row picked at the row, where ⌘C copies it. An agent's form options wrap instead of being
  clipped, and a plugin's crash reads whole.
- **Keys that no longer misfire.** ⌥ and a letter type a character in a comment instead of changing the diff; the
  composer's button shows ⌘↵; bookmarks are B and ⇧B, leaving F3 to macOS; ⌥⌘3, ⇧⌘N and ⌥⌘L are gone (⌃⌘1 is the
  Inbox, ⌘K leaves a merge request).
- **A file you read counts wherever you read it.** A file marked in Since v2, in a comparison of the same change or in
  every commit touching it counts in the merge request; a rebase that leaves a file's change alone keeps its mark,
  and a file changed by a push says the version you read it at, `↻ v2`.

- **Settings → Notifications.** Each kind of news — six from merge requests, four from agents, and a plugin's — has
  its own switches for the Inbox, a toast and the system's notifications. System notifications moved here from
  General, and say so when macOS has them off for Artoo, with a way to its settings. The Dock's icon counts what
  waits in the Inbox. A failed pipeline or a request that can't merge is its own kind, apart from other to-dos, and
  an agent asking you something now shows a toast. Plugins add their kinds, and their own rows in the Inbox.

- **Images open whole.** A click on an image in a merge request's description or comments, or on an image in a diff,
  opens it over the window with its name, size, who added it and when; ← → go through the page's other images,
  Download saves it to Downloads, Open in GitLab (or GitHub) shows it there, esc closes. Plugins open their images
  in the same viewer.

- **Try a plugin you are writing.** Settings → Plugins → Local takes a plugin's project folder or its library, with
  no repository or release. After each build, Restart Artoo runs what you built, and its row says why if it was not
  loaded.

## 2.0.0-rc.2 — 2026-11-09

- **Plugins can be built for Windows.** What a plugin is built against now holds everything a Windows build links
  with.

## 2.0.0-rc.1 — 2026-11-09

- **Plugins.** Artoo loads plugins as it starts: libraries built against its SDK. Settings → Plugins finds them on
  GitHub, installs, updates and removes them, says why one was not loaded, and turns one off for the next start. One built for another Artoo is refused before any of it runs, and one that fails as it installs leaves
  the app running. A plugin that stops Artoo is named at the next start, with a way to turn it off and to report
  it to its own repository; one that stops it twice as it starts is turned off.

- **GitLance is now Artoo.** The app, its window and its menus are Artoo's. The first start takes everything
  GitLance remembered — the hosts' tokens, the marks of what you reviewed, the settings, the keys, the pictures
  — from GitLance's folder, which stays as it was, so GitLance still opens beside it. Agents are connected
  again under the new name: the first start offers Set up's Agents, and Connect moves every Claude Code profile
  over, GitLance's entry and skill removed; Codex is given the command that does the same. Open chats need a
  restart to see Artoo's tools. macOS asks again before notifications and before a JetBrains IDE's token is
  copied, as it does for any new app.

- **A commit of the main line is a page of its own.** Picking one in the side panel opens it as a commit's page,
  as a commit of a branch with its own commits already was: Previous and Next in its bar, esc back to the branch
  (its newest commit), ⌘[ and ⌘] through the commits you looked at.

## 1.3.0 — 2026-10-29

- **Pin a tab in Code.** Pin tab — in a tab's right click, ⌘K or ⌥⌘P — keeps a file or a folder first among the
  tabs, a pin where its × was and a line after the last one. A preview is never put in its place, Close others,
  Close to the right and Close all leave it, ⌘W leaves it too, and it is there again after a restart. A click on
  its pin unpins it. Close to the right is new in a tab's right click.
- **What is beside a folder, from Code's path.** A click on a folder's name in the path over a file lists what
  is beside it — folders first, then files, the one you came through saying "here" — and typing filters it. ↑ ↓
  and ↵ open a folder's page or a file's tab; the first row opens the folder itself, as the click used to.
- **A comparison's commits.** Comparing two branches, tags or commits lists the commits it holds over its
  files, newest first. A click shows one commit's own changes, a ⇧-click a run of them, ↑ ↓ step through them;
  "a41f9c0 only" says so over the diff, and esc or its × bring the whole comparison back.
- **Merge, from the request's page.** Merge is beside Approve. While something stands in the way it is quiet and
  says how many — "3 in the way" —, and its ▾ lists each reason with where it is fixed: the approvals still
  needed, the discussions not resolved (they open), the pipeline that must pass (its page opens), a draft,
  conflicts. Rebase is offered when the branch is behind and GitLab needs it rebased, "Merge when the pipeline
  succeeds…" while the pipeline runs, and Cancel once that is set. Merge… opens a card: from → into, squash and
  delete the branch as the project has them (GitHub: merge commit, squash or rebase, as the repository allows),
  the commit message, and ⌘↵ merges. It sends the version you have, so a push nobody has seen is refused — the
  card says so and shows the new version. ⌘K has Merge this merge request.
- **Set up GitLance.** The first start opens a page of three tabs before the welcome: Agents connects Claude
  Code's profiles and gives Codex its command, Keys picks GitLance's, Android Studio's or VS Code's keys and shows
  the ones that matter, Look picks the theme, the code's colours, the panes, the faces and the sizes. Each is
  what Settings does, at its shortest; a tab is ticked once it is set. Later or Done brings the welcome back, and
  Help → Set Up GitLance… opens it again.
- **Fonts and size.** Settings → Appearance → Fonts and size picks the interface's face and the code's from
  every face installed, each drawn in its own type: a few in the menu, Other… for all of them, filtered as you
  type. The code's size is in points there, beside the interface size, which moved from Settings → Diff too. At a
  larger interface size the narrow layout comes sooner, as the text needs more room — at 115 % the menu folds
  under 1 472 px instead of 1 280 —, and a line under the rows says where.
- **Staged and not staged, apart.** The working tree's files are in two groups, Staged and Not staged, each under
  a header that folds it and says how many; the filter is over both. A file partly staged is in each with its
  own part's lines, and every file's card says which part it is. Not staged only shows that group alone.
- **Pictures in comments, kept.** An image in a comment or a merge request's description — a screenshot uploaded
  to GitLab, a picture from the web — is drawn under its words, and a click opens it; a document's web images and
  badges are drawn too, not only named. Each is fetched once and kept on disk with people's pictures, so it shows at
  once the next time, offline too; a private project's uploads are asked with your GitLab token.
- **A field keeps what you wrote, not the keyboard.** Click outside a comment, a filter or the find bar, press esc
  in one that holds text, or go to another file or page, and it keeps its text, dimmed, while the keys go back to
  the diff: V marks the file you are on, j and k move. Click in it, press `c` beside an unfinished comment, or come
  back to its page, and you go on typing. A file with an unfinished comment shows a pencil in the files list; a
  filter left with text clears with a second esc.
- **Links without the browser.** A merge request's right click — in the list, the Inbox, its row in the menu, its
  page — copies its link or its number; a branch's, a commit's and a comparison's copy their page on the host, a
  run of commits or two versions of a request their comparison there, and a file's in a request's diff its place
  there. ⌥⇧⌘C, or Copy link to this … in ⌘K, copies the page on screen's. A toast says what was copied; a branch
  or a commit not pushed yet says it has no link instead of copying a dead one.
- **Every cut text gives the whole of it.** A name, a title, a path or a line cut short shows all of it on a long
  hover, everywhere — only when it was cut.
- **The size of the whole change.** Over the files, a row says how many there are and their lines added and
  removed, in the column of each file's own; with a path typed, of the files shown. The review line says only
  the numbers: 4/8.
- **An agent's work leaves a dot.** What an agent puts for you — its changes opened, a merge request drafted,
  requests gathered, pending comments, notes — marks its row with an orange dot until you open it, and the
  Branches or Merge requests row while their rows are folded. A row it left comments on comes under Merge
  requests by itself.
- **The New merge request card is easier to correct.** From can be changed to another branch, keeping what is
  written; From's and Into's lists open under their field, over the form, and ↑ ↓ walk them (they moved the
  commits behind the card); esc closes the list, not the card. A list of labels or milestones keeps the wheel
  instead of scrolling the form with it. An agent's draft opens with its branch however you get there, not only
  from its toast.
- **An agent shows you its changes without being asked.** It opens them in GitLance, with a summary and a note on
  each file the diff alone does not explain, after a commit, after it makes or rewrites a branch (a squash, a
  rebase, a cherry-pick, a reworded commit), after it addresses your comments, and before it asks you to look or to
  approve — a local branch not pushed yet included. Settings → Agents → Connect also gives Claude Code a `gitlance`
  skill saying the same; press it again to add the skill to a profile connected before.
- **Every way in, easiest first.** A repository whose host GitLance has no token for lists the ways this computer
  offers, each with the account it signs in as and a button named for what it does: the GitLab or GitHub CLI's
  token (Use — nothing is asked, nothing copied), the one git keeps, one made with your SSH key (read-only under
  ▾), one copied from IntelliJ IDEA, Android Studio or another JetBrains IDE signed in to the host (Copy… — macOS
  asks once; an OAuth sign-in is not taken), or one made on the host's page and pasted. ↑ ↓ choose, ↵ connects,
  ⌘V pastes a token. A way found that cannot be used says why underneath — a token for cloning only, a key the
  host refused, a CLI signed in elsewhere. The way picked is remembered for the host; Settings → Merge requests
  lists the same ways, the one in use tagged, to change it.
- **A token found is no longer used without a word.** git's token and the GitHub CLI's were taken as they were
  found; they are now listed with whose they are, so a second account is not used by mistake. Once picked they
  are used as before.
- **The window never waits on the GitHub CLI.** Its token was asked for each time the window drew; it is read once
  a run, in the background, and again when GitHub refuses it.
- **A file marked reviewed stays marked.** Once 300 diffs had marks, marking a file in a new one could do nothing
  (V and its box alike) or wipe another one's marks; now the diff marked longest ago makes room, never the one
  being marked. A merge request's ✓ in the lists, and how far you got in it, no longer drop away the same way.
- **A pending reply sits under its discussion.** A reply written in review but not sent yet shows right under the
  discussion it answers, on that discussion's line, saying whose it answers — in the diff, in Pending comments
  and to an agent — instead of somewhere else or nowhere.
- **V reaches every file.** V goes on to the next file not reviewed in the files' own order, opening a folded
  folder to get there, and goes round to the first ones when it reaches the end.
- **An agent can point you at a place.** When it says where something is — a file and a line, a commit, a comment
  on a merge request — a toast says so, "Claude Code points at nav.rs:785 · Show", and Show takes you there: the
  line in the diff on screen when the file is in it, else in Code. A file opened at a line from a note now shows
  that line, not the file's top.
- **The whole history, not its newest 5000.** A branch's commits come a thousand at a time as you scroll down,
  the count saying 1000+ while there are more; a search reads on through older ones until it has looked at all of
  them, and a link to an old commit reads down to it.
- **News reaches you in the background.** Settings → General → System notifications (off unless you turn it
  on) sends what comes while GitLance is not in front to the system's notifications, on macOS, Windows and
  Linux: a mention, a review asked, a reply, a to-do; an agent's pending comments, its changes, its answers. One
  click brings GitLance forward with it open. Many at once come as one; nothing comes while GitLance is in front.
- **Mine and To review, merged or closed, end where yours end.** The host picks them, so the list stops at your
  last one instead of reading the whole project to find it, and All · To review · Mine say how many there are in
  all.

## 1.2.0 — 2026-10-27

- **The background fetch runs from the start.** A repository just opened showed Fetch in the background off and
  fetched nothing until it loaded again; it is on from the first moment now, as it has been meant to be since 1.0.1.
- **A merge request shows its own commits.** It was compared from its target branch as this clone last fetched it,
  so a request rebased onto newer commits showed every target commit since as its own, and one merged by a
  fast-forward showed no changes at all. It is now compared from the base and head GitLab or GitHub gives it; a
  commit of them that is not here yet is fetched once.
- **A comparison stays as you left it.** Its Swap, Direct and Use origin/… were undone when you came back to it
  from another space, and its side panel listed the commits and versions of the branch or merge request opened
  before it. It now comes back as it was, with only its own changes beside it; the working tree too.
- **The menu scrolls.** With many merge requests or branches open under it, the rows that did not fit were cut off
  at the window's bottom; the menu now scrolls, and brings the page on screen into view when you go to it.
- **v opens the file it moves to.** A generated or lock file it went to stayed folded, and the file it marked
  opened again when you had folded it; the next file now opens at its first lines, and the one marked stays as
  you left it unless View → Fold reviewed files folds it.
- **Send one pending comment now.** A comment kept for the review (⇧⌘↵) can go on its own, the others still
  pending: Send this now beside its Delete, and on its row in Discussions and Submit review. On GitLab; GitHub
  sends pending comments only with the review.
- **An agent can open GitLance.** Its MCP server's new `open_gitlance` starts GitLance on the agent's repository,
  or opens the repository in a tab behind the one you are on when GitLance runs without it, with a note saying
  which agent did. Agents are told to do it only when their work needs you to look.
- **An agent can review a merge request with you.** Through GitLance's MCP server it reads the request as GitLab
  or GitHub compares it and leaves pending comments on its lines, with GitLance's own token; a line not in the
  diff is refused. They show at once, marked with the agent's name, and a note offers Review, which opens the
  first. They stay pending, only yours to send, delete or submit.
- **An agent can gather the merge requests it reviewed.** They come in quietly under Merge requests, in its
  order, each with the agent's mark, how many of its comments wait there and its line on what it did; opened
  from there, a request starts at the agent's first comment.
- **Comparisons and the working tree stay in the menu.** One you open with ⌥⌘C, or the working tree, becomes a
  row under Branches as a branch does, kept until you close it (× or ⌘W); Swap and Direct keep the same row. An
  agent can open its changes there too, as a comparison or the working tree, with a note offering Show.
- **What you change on a merge request shows at once.** A comment, a reply, an edit, a deletion, a resolve, a
  pending comment, Send this now, an approval or a submitted review used to read the whole request again, its
  discussions, pipeline and Overview going back to loading and the page jumping. It now shows where you made it,
  faded and saying what it waits for, and becomes the real one when GitLab or GitHub answers; nothing else
  reloads. If the host refuses, it is taken back and says why, your text back in its field. The Inbox's reply,
  resolve and Mark done do the same.
- **An agent can explain its changes.** Its notes sit under the lines they are about, in the agent's colour and
  apart from your comments, with its summary over the diff, wherever you open those changes: the working tree,
  its branch, a comparison or a merge request of that branch. Answer on a note writes a comment for the agent on
  that line; dismiss one, or all of them. They stay on this Mac and never go to GitLab or GitHub.
- **An agent can draft a merge request.** It writes the title and description from what it did, with reviewers
  and labels if it knows them, and a note offers Open: the New merge request card for its branch, filled in, for
  you to check, edit and create. Nothing is created until you do, and GitLance never pushes; a branch only on
  your Mac says to push it first, as before.
- **Connect GitLab with your SSH key.** Merge requests no longer wait for a token pasted from GitLab's site. A
  token git already keeps for the host, in the remote's URL or its credential helper, is used for the session
  when GitLab takes it, and never copied. Otherwise, when your SSH key reaches GitLab, Merge requests offer
  Connect: a token for this computer made with the key, for 30 days and renewed before it ends (or Read only,
  or Not now); Settings → Merge requests has Use SSH key. A host key not yet known is never accepted for you,
  and nothing asks for a password.
- **Less text.** The app no longer explains what a reviewer already knows: a pending comment does not say who sees
  it, Submit review just counts them, the comment box says "Comment" or "Note for your agent", the Discussions
  panel says "Pending" once, Settings rows keep a line only where it adds something (Codex's limits are in a
  tooltip), and the connect panel and Settings → Merge requests say in a line which token they need.

## 1.1.0 — 2026-10-26

- **A newer release is announced.** GitLance asks GitHub for its releases when it starts and every 6 hours, and
  when one is out, a card says what is new in it and in every release in between, with its commits. Download
  opens the release page; Skip this version keeps quiet until the next one. After that, a mark in the title bar
  opens the card again. Settings → General turns it off; GitLance → Check for Updates… asks right away. Nothing
  is downloaded or installed by itself.
- Every release now says what is new in it, followed by its commits by kind.
- **⌥↓ goes on down the list.** The next merge request is the first one below the open one that is not reviewed
  and not yours, counted from where the open one was — not from Reviewed, where reviewing it to the end moved it;
  with none below, it starts again at the top, once round.
- A request's Overview lists its reviewers beside the description, and nothing else: the discussions are in the
  Discussions window on the right.

## 1.0.1 — 2026-10-24

- **The background fetch is on by default.** Every repository with a remote is fetched in the background, so one
  opened for the first time sees other people's pushes and force pushes as versions. Settings → Repository turns
  it off for one; repositories turned on before stay on. A plain folder or a repository without a remote does not
  fetch.

## 1.0.0 — 2026-10-24

GitLance 1.0 is a new window, built around what a review is made of.

- **Four spaces** in the menu on the left — Inbox, Code, Branches and Merge requests (⌃⌘1…4). Each keeps the page
  it was left on, with a bar over it; esc goes one page up, ⌘[ ⌘] go back and forward across spaces.
- **Inbox**: mentions, review requests, replies and discussions resolved by someone else, and what your agents
  answered — each answerable in place.
- **Code**: the project's tree at the working tree, `HEAD`, a branch or a commit; files and folders open as tabs;
  a note for your agent on a line, a file or a folder. A folder that is not a git repository opens too.
- **Merge requests** grouped by what each needs from you; a request as Overview · Commits · Changes; merged and
  closed ones too; what changed since the version you viewed. A branch off the main line is a page of its own.
- **GitHub pull requests**, at parity with GitLab merge requests.
- **Creating a merge request** in place of the diff: the target's template, reviewers from CODEOWNERS, labels,
  milestone — or the quick way from ⌘K.
- **Reviewing**: every file of a diff in one scroll, reviewed marks that move on, zen with one file at a time at a
  reading width, regular expressions in find, a changed Markdown file read as a page.
- **Discussions**: mentions with people's names and pictures, reactions, editing and deleting your own notes,
  completion of people and emoji, an outdated comment followed line by line across versions.
- **Agents**: several chats at once, each in its own worktree; a note goes to the chat on its branch; the agent can
  ask back with a form; a file another chat is changing says so. Codex chats are listened to too (limited).
- **Look and feel**: five themes and your own, with an editor that checks contrast; tree-sitter highlighting for
  the main languages; IntelliJ's file icons; motion; narrow windows that fold; key presets — GitLance, Android
  Studio, VS Code.
- A welcome window that connects GitLab or GitHub and clones from a URL; a project's own name and colour.
- **Report a problem** from the app (⌥⌘/).

## 0.2.0 — 2026-10-14

- **Comments for your agent go to its chat and come back answered.** GitLance is an MCP server for Claude Code and
  Codex: send the purple comments to a chat, the agent changes the code and answers each one, and you resolve or
  reopen them in GitLance. Settings → Agents connects Claude Code.
- On Windows and Linux the shortcuts use Ctrl, not the Windows key.

## 0.1.0 — 2026-10-14

The first release.

- Browse a repository's branches and commits, the working tree against `HEAD`, and compare any two revisions.
- **Versions of a rewritten branch**: its earlier versions from the reflogs, any two of them compared — a plain
  diff on the same base, the two patches on a moved one.
- Diff options: split or unified; lines, words or structural (difftastic); wrap, all lines, hide whitespace;
  changed images shown as images.
- Review aids: reviewed marks per file, find in the diff and in all of its files, who wrote each line, the
  functions a file changes, bookmarks, recent places, generated files folded, zen, the keyboard card.
- **GitLab merge requests**: discussions on the lines, replies, resolving, pending comments, approving and
  submitting a review, the pipeline, versions, creating one; GitLab links open in the app; a bell for mentions,
  review requests and replies.
- Comments for an agent, copied as markdown.
- Repository tabs, a command palette, rebindable keys, ⌘+ ⌘− ⌘0 for the whole interface.
- Builds for macOS (universal), Windows and Linux.
