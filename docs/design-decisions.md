# Design decisions

This records what was settled while designing the diff review app, and what
was not. It is the source of truth for product behaviour. The visual reference
is `docs/mockup/main-screen.html`.

Every item carries a status:

- **Decided**: the owner said so explicitly.
- **Assumed**: a default proposed during design that the owner did not object
  to, or was not asked about. Treat as a working default and confirm before
  building much on top of it.
- **Open**: unresolved. Do not pick silently; see section 16.

"App" below means this project. It has no final name yet (Open).

## 1. What this is

A native desktop app for reviewing git changes: several commits, a whole
branch, or a hand-picked subset, with comments and suggestions on any line or
selection. It exists because existing diff viewers are weak at multi-commit
review and at annotating.

Audience (Decided, 2026-12-30): engineers who stay accountable for the code
they merge, whoever or whatever wrote it. Some have no AI in their flow; others
work with agents and care that the output meets their standards and the
architecture they have in mind. Agents make changesets bigger, so the app's job
is to keep big work readable and reviewable, with taste and judgment left to
the reviewer. Copy says read, judge, standards, your call; it never promises
autopilot, and it does not name or mock other audiences.

Baseline (Decided): GitHub's pull request "Files changed" view plus the ideas
of difit, but not in a browser and more ergonomic.

Kept from GitHub: file tree on the left, all files in one scrolling view, split
and unified layouts, expandable context, inline comment threads, suggestion
blocks, a per-file checkbox.

Kept from difit: launch from the terminal with a source and an optional target,
generated files start collapsed, comments can be copied out as a prompt for an
AI agent.

Where it must be better: choosing commits (section 5), keyboard-first use
(section 13), comments on a selection inside a line (section 9), no waiting.

## 2. Constraints

| Constraint | Status |
| --- | --- |
| Rust | Decided |
| macOS, Windows and Linux | Decided |
| No web technology. Native UI on GPUI | Decided |
| GPUI through GPUI Kit (`gpui-kit`, by Longbridge), not raw upstream GPUI | Decided |
| Theme support | Decided |
| UX quality is the priority | Decided |
| Tight, Zed-like density: controls mindful of the space they take | Decided |

A Tauri and Vue prototype was considered to iterate faster and rejected
(Decided). Do not reintroduce web UI, not even for prototyping.

GPUI Kit is the successor umbrella of `gpui-component`, from the same
maintainers. It pins its own GPUI snapshot (`gpui-pre`), so the app lists one
dependency and pins it exactly.

## 3. Architecture

Decided:

- Two crates. `diffie-core` has no UI dependency: repository access, diff
  production, the review file. `diffie` is the GPUI Kit UI. A third,
  `diffie-symbols`, joined on 2026-11-18 for symbol navigation (section
  19): no UI dependency either, and it sits on top of the core.
- The UI talks to the repository only through the `ReviewBackend` trait.
- The first backend is deliberately cheap: it shells out to `git`. The owner
  does not want effort spent there until the UI and flow have settled. A real
  backend (`gix` for repository access, `imara-diff` for diffing) replaces it
  later behind the same trait.
- Diff algorithm: git's `histogram` with the indent heuristic, for hunks that
  stay block-consistent.
- UI first. The UI was designed and iterated before the core.
- The app never writes to the reviewed repository's objects, index or
  working tree; its only writes are review files under `.git/review/`. One
  narrow exception, owner-decided 2026-11-19: while an interrupted merge or
  rebase exists, the app may write resolved content to paths that are
  unmerged in the index, stage exactly those paths, and run continue or
  abort - each only on the reviewer's explicit click (section 20).

Assumed:

- The hand-over format from core to UI is git-format unified patch text. GPUI
  Kit's `Diff` component parses exactly that, and any backend can produce it.
- Backend calls block and always run on a background task.

## 4. Naming the comparison

Decided:

- The UI says "changes in `source` going into `target`", read in the direction
  of the merge. The owner's mental model is a branch and the target it will be
  merged or squashed into.
- A swap button reverses the direction (for example when sitting on `main` and
  comparing with `next`).
- The term "merge-base" confuses the owner. Do not show it in the UI.
- Opened with no revision, the app reviews the
  uncommitted changes (untracked files included) going into the checked-out
  branch, shown as "uncommitted going into `branch`" (owner, 2026-11-11).
  The swap button hides there; the working tree cannot be a target.
- The command line reads in the merge direction, source first (owner,
  2026-11-12; it previously read like `git diff`, which kept surprising the
  owner - `x..main` must mean x going into main): positional revisions,
  `-C <path>` for the project, no positional path. Positional revisions are
  the only spelling: the explicit `--source`/`--target` flags were dropped
  as a superseded second form (owner, 2026-11-12). One revision reviews the
  working tree going into it ("working tree going into `rev`" unless the
  revision is the checked-out branch, which is the uncommitted review); two
  revisions or `A..B` review the first going into the second. Two and three
  dots resolve the same way; the merge-base rule already governs the
  comparison.
- A revision the repository does not have fails on the command line before
  any window opens (owner, 2026-11-12). A branch that only the remotes know
  is accepted when exactly one remote has it, and the review names that
  remote's ref (`o/x` for `x`); with several candidates the app lists them
  and asks the user to say which.
- `diffie --prompt` prints the open review comments headless, exactly as
  the "Copy all as prompt" button renders them (owner, 2026-11-12). The
  agent skill calls the binary instead of shipping its own reader, so the
  rendering cannot drift from the app. A positional name picks the review;
  without one only a sole review prints - several are listed and refused,
  never guessed, because the wrong pick hands out another review's comments
  (owner, 2026-11-12). `--all` includes resolved comments, marked; with
  several reviewers the header names each author. Each comment's header
  carries its short id - the address replies go to.
- Comments thread (owner, 2026-11-13). A reply lives in the replier's own
  file as a `[[reply]]` record pointing at the comment id - the same
  ownership rule as reactions, so nobody ever edits a colleague's file.
  Replies are conversation, never verdict: only a reaction resolves. The
  agent answers headless via `diffie --reply <id> <answer>`, which writes
  the agent's own reviewer file; agents still never touch review TOML
  directly. An open comment answered by someone else shows an "answered"
  tag when its code did not change, because a question can be settled by
  an answer alone; "code changed" outranks it (the fix still needs
  judging), and the thread shows the replies either way.
- An agent's answer names its conversation (owner, 2026-11-13): `--reply
  --session <id>` (default `$CLAUDE_SESSION_ID`) stores the session on the
  reply, and the card renders the author as a robot badge - hover shows
  the id, a click copies `claude --resume <id>` - so the reviewer can dig
  into the reasoning behind an answer or recover a lost conversation.
- Resolving changes nothing but the reaction (owner, 2026-11-13; it
  first folded the body, which read as losing the question under its own
  answers): question, answers and the respond box all stay - the thread
  is the record. Folding long answers GitHub-style is parked until it is
  actually needed.
- A conversation invites the next word (owner, 2026-11-13): an open
  thread with answers always shows a quiet "Respond…" stand-in below; a click
  turns it into the real box (Cmd/Ctrl+Enter sends, Escape closes; one
  box at a time keeps the key-context juggling simple). The reviewer's
  answer is a `[[reply]]` in their own file, exactly like the agent's.
  An explicit Resolve button sits in the actions row of every open
  thread - it is the Done reaction with a door handle on it, never a
  second closure concept. Renaming the "code changed" tag on answered
  changes ("change + feedback") is still being shaped, not settled.
- The comment walk stops at the ends instead of circling (owner,
  2026-11-13): wrapping made it impossible to feel where the list ends.
  `p`, not `shift-n`, steps back.
- `--pr <number|url>` reviews a GitHub pull request (owner, 2026-11-13).
  The GitHub CLI (gh) describes the PR, so authentication and GitHub
  Enterprise hosts stay gh's concern; a URL pins host and repository, a
  bare number resolves against the checkout's remotes. The review pins
  the PR's exact commits, never branch names: the source is the PR's head
  commit (a stale same-named branch can never show other content), and
  the target is the base branch's remote-tracking ref while the PR is
  open, or the PR's recorded base commit (gh's `baseRefOid`) once it is
  merged - the live base already contains a merged PR, and the recorded
  base reproduces the PR page's own comparison even when the base branch
  was rebuilt underneath, where the merge commit's first parent drags
  foreign commits in. The title and the review file keep the PR's branch
  names; the pinned commits ride along on the comparison
  (`Comparison::source_rev`/`target_rev`). The command line never
  fetches (the in-app picker may; see the palette item below): a
  commit that is not here is an error with the copy-pasteable `git fetch`
  to run - the head branch while the PR is open, `refs/pull/<n>/head`
  once it is merged or closed (the head branch is usually deleted; that
  ref always exists on GitHub and also reaches the real commits of a
  squash- or rebase-merged PR, which never land on the base branch).
  Sending comments back to the pull request happens only from a PR entry
  point (section 18).
- Opened plainly on a clean working tree, the review is the branch's own
  work going into the default branch (owner, 2026-11-19): the old
  default - uncommitted going into the checked-out branch - opened an
  empty window right after a commit or in a fresh worktree, where the
  branch review is the one the reviewer plausibly came for
  (`diffie HEAD..main` typed out). The default branch is determined, not
  flagged: what the remotes' HEAD records (`refs/remotes/<remote>/HEAD`,
  written at clone time; the remotes that say must agree), else `main`,
  else `master` - the first that is a revision here or on exactly one
  remote. No network is asked. A `--default-branch` flag was considered
  and deferred until a setup defeats the detection. The uncommitted
  default stays whenever anything is uncommitted (untracked counts), on
  the default branch itself, and when no candidate is in reach: those
  cases keep the old behaviour rather than turning a bare start into an
  error.
- The command palette opens pull requests (owner, 2026-11-19). "Open a
  pull request..." lists the repository's PRs in a popover styled like
  the palette itself, freshly fetched from the forge on every opening:
  open first - drafts after the non-drafts - and merged and closed
  behind a "Show merged and closed" row. Each row shows state, title,
  number, author, age and the checks' verdict in the PR widget's tones.
  Picking one opens it in the current window exactly as `--pr` would
  have. That pick is the one `git fetch` the app ever runs: when the
  PR's commits are not here, it fetches the base branch and
  `refs/pull/<n>/head` from the remote - an explicit, clicked action,
  mirroring "the forge is only reached on the reviewer's click", and the
  only sanctioned write to the repository besides the review files. The
  command line still never fetches, and nothing fetches in the
  background.

Assumed:

- The headless reply writes as author "Claude", not `user.name`: the
  thread must show who wrote the answer, and `user.name` is the human the
  agent works for. A flag can name another agent when one exists.
- The default comparison is "only what the branch adds": from the common
  ancestor to the source tip, ignoring newer work on the target. The UI states
  this in those words.

Open: whether a second mode, "every difference between the two tips", is
exposed. The backend supports it (`CompareMode::EveryDifference`); no control
is designed.

## 5. Scope: what is being diffed

Decided:

- Both the big picture and smaller subsets matter. An explicit selector is
  crucial, and so is "what is new since my last review".
- One scope rules the whole view. Per-file state never overrides it silently.
- Three scopes:
  - **New for me**: each file is compared with the version the reviewer last
    ticked as reviewed. Unticked files show their full diff.
  - **Whole branch**: everything the branch adds.
  - **Custom**: the commits checked in the commit picker.
- The commit picker is a dropdown opened by clicking the range in the scope
  bar. The owner called this design "perfect"; do not redesign it.
  - Every commit is an item with two rows: the title, then author, age and
    hash (owner, 2026-11-11; previously hash and date over the title).
  - Every item leads with a checkbox. The range is composed of individual
    commits.
  - Commits in the middle can be left unchecked, so a review can follow a
    topic that is not one continuous range.
- In an uncommitted review the working-tree changes are one more pickable
  entry, "Uncommitted changes", first under "New since your review", so they
  can be excluded explicitly; a file whose shown diff carries uncommitted
  content says "uncommitted" in its header, where the touched-by text sits
  (owner, 2026-11-12).
- "Commits since last review" must be available as a range definition.
- Only the reviewer's own reviews define "last review". Colleagues' files do
  not.

Assumed:

- The picker groups commits under "New since your review" and "Already
  reviewed". Each heading has a checkbox for the whole group.
- The picker has a search field (message, hash, author) and marks skipped
  commits. Commits that carry open comments show a count.
- Shift-click checks a run of commits; Space toggles one.
- A non-contiguous selection is shown as one combined diff: only the checked
  commits are replayed onto the starting point. When a skipped commit touched
  the same lines, the affected file cannot be combined; that file stops before
  the failing commit and says so. (The alternative, stacking each commit's
  patch one after another, is Open in section 16.)

Rejected along the way, with the reason, so they are not proposed again:

- A horizontal rail of commit cards: unusable at 40 to 60 commits.
- A slider with one tick per commit: scales, but ticks are anonymous and the
  owner found it "not nice".
- A commit list in the left sidebar: duplicated the dropdown and crowded the
  file tree.

## 6. Reviewed ticks and "last review"

Decided:

- The checkbox at the top right of each file's diff marks the file as
  reviewed.
- When every changed file is ticked, the review is done, and that point is the
  "last review" marker. Ticking only some files sets no marker.

Assumed:

- A tick stores the file's content id (blob), not a commit. It clears itself
  when the file changes again and survives rebases that leave the file alone.
- The app remembers the ticked version, so "New for me" can show only what
  changed since.
- Ticking a file collapses it.
- In "New for me", a ticked file with no changes stays visible, collapsed, as
  "no changes since your review".
- The label is "Reviewed", not "Viewed".

## 7. Files

Decided:

- One continuous scroll through all files.
- File boundaries can be expanded and collapsed.
- Collapse all and expand all exist, as icon-only buttons.
- A file tree on the left, hidable, for quick jumps. Jumping scrolls to the
  file and expands it if collapsed. Tree and diff follow one order, the
  classic tree sort: folders on top, the project root's files at the bottom.
  The diff is resorted into it at load, so the file on top of the tree is
  the file on top of the diff (owner, 2026-11-11; first the tree followed
  git's path-sorted patch order, but the tree sort reads better and the
  main content can follow it just as well).
- The file panel runs the full height of the diff view.
- The file panel is condensed, not spacious.
- A changed Markdown file offers a rendered preview of its changes. The
  preview replaces the file's diff while it is on, and only turning it
  off brings the diff back (owner, 2026-12-27; first the preview opened
  above the diff, which the owner found confusing). Lines the reviewer
  disclosed in the diff before switching are part of the preview (the
  owner reported their absence as a bug, 2026-12-26). The control is not
  called "Read": the owner found that name counter-intuitive (2026-12-25).
- A previewed file is still open, only in another view: its header keeps
  the expanded chevron. Collapsing it, from the header or by ticking it
  reviewed, puts it away and keeps the preview for when it opens again
  (owner, 2026-12-27).
- Preview mode is marked: the eye button turns yellow (the theme's
  warning colour) and the file header's bottom border is drawn in the
  same colour from edge to edge, and stays with the pinned header while
  the preview scrolls (owner, 2026-12-27).
- An icon-only eye button beside the file name and the `m` key toggle the
  preview, per file, and it starts closed (owner, 2026-12-27; `p` was
  considered and stays with "previous comment"). It shows the new side
  only, as whole blocks (a table, list or code fence is never cut), with a
  short neighbouring block either side and the heading above; a quiet
  "N unchanged lines" note stands for what lies between excerpts. A long
  table or list shows only its head and the changed rows or items. Lines
  disclosed in the diff bring their whole blocks, untrimmed and without
  neighbours. The preview is a reading surface and the one exception to
  the tight sizing below: 15 px text in the interface font and a column of
  about 70 characters. Dark themes give each heading level a colour, after
  the owner's Obsidian with Gruvbox as the named inspiration (2026-12-25);
  light themes keep headings in the text colour.

Assumed, for the Markdown preview: a jump to one of a previewed file's
lines (a comment, a search hit, a symbol) ends its preview, since the line
has to be shown. Asking for the preview of a collapsed file opens the file.

Assumed: generated files such as lockfiles start collapsed; the tree shows a
status letter, open-comment count, added and removed lines, and a tick for
reviewed files.

Decided: a hide-whitespace toggle (the pilcrow icon in the title bar)
reloads the diff with `--ignore-all-space`; a file whose changes are all
whitespace leaves the view and the reviewed count while the toggle is on
(owner, 2026-11-12; a GitHub-style placeholder row for such files was not
built, git's own `-w` behaviour was kept).

Decided: a block the patch moves verbatim folds behind one labeled row at
both ends ("moved to b.rs:3-8" where it left, "moved from a.rs:3-8" where
it landed); a click reveals the lines, another folds them back (owner,
2026-11-12). Detection is exact-match only - an indentation change is an
edit worth seeing - and needs at least 20 alphanumeric characters, the
`git --color-moved` bar that keeps lone braces from pairing up. Moves
with edits in flight stay ordinary removals and additions for now; the
SemanticDiff-style "show only the in-flight edits" view is future work.
Superseding decision (owner, 2026-11-14, not yet shipped): moves will pair
by token hash, so a re-indented move folds too, with the re-indentation
named in the fold's label - worth seeing, not worth seeing first; see
`docs/superpowers/specs/mechanical-changes-spec.md`. Rewrite this item when
that lands.## 8. Layout

Decided: each split panel is half the window and scrolls its long lines on
its own (owner, 2026-11-12; the Kit strip that scrolled both as one canvas
was rejected, carried in the owner's fork until upstream takes it).

Decided: split view by default, switching to unified automatically when the
window is too narrow; one key toggles it and the choice is remembered. The
control is a segmented icon pair - columns for split, rows for unified,
named on hover (owner, 2026-11-12; the labelled segments moved to icons
with the other title-bar toggles).

Decided: an image file shows its before and after pictures inline, under
its file header (owner, 2026-12-13). Each picture is scaled down to fit
its column, never enlarged; a file with one side (added, removed) shows
that one alone. Assumed: which files are images goes by extension (the
formats GPUI decodes, SVG included, whose text diff stays below); the
pictures sit side by side in split mode; a picture
taller than 480 px scales down further so one screenshot does not push
the review off screen; a collapsed file shows none, and its pictures are
not read until it is expanded; a side that cannot be drawn says why in
place of the picture (content not available, not decodable, larger than
64 MB or 16384 px a side, a Git LFS pointer).

Decided: the pictures follow the diff layout (owner, 2026-12-30, issue 46).
Split shows them side by side. Unified shows a file with both sides as one
swipe frame: old left of a draggable divider, new right of it, with an
accent handle so it reads as draggable. There is no mode switch. Assumed:
the frame takes the card's full width, enlarging the pictures, up to half
the window's height; pictures of different sizes share the frame of the
larger of each dimension, anchored top left at one scale; the divider
starts in the middle, is kept per file for the session only, and a drag
goes on while the pointer is outside the frame, until the button is let go
(2026-12-31; before, it stopped at the frame's edge). A file with one side
keeps the side layout in both modes. Decided (owner, 2026-12-30): in
split, a file with both pictures has an icon button (tooltip) in its
header, left of "Reviewed", that swaps that file to the swipe frame and back; the choice is per file,
for the session, and unified shows no button.

Decided (owner, 2026-12-31, issue 49): the swipe frame zooms and moves, so
a small change in a big picture can be enlarged and still swept with the
divider. Zoom in, zoom out, reset zoom and reset move sit in a control
that floats at the pane's right edge just under the file header and
appears on hover over the picture's row (owner, 2027-01-01; before, it
sat in the frame's corner), and in the frame's context menu;
Cmd + wheel (Ctrl elsewhere) and a trackpad pinch zoom around the pointer,
while a plain wheel still scrolls the review. A drag on the picture moves
it, with a hand for a pointer; zoom and move combine and each has its own
reset. The divider belongs to the frame: zoom and move neither scale nor
shift it. Only its line and grip drag it - this reverses the press
anywhere in the frame that moved the divider there (2026-12-30), a gesture
that now moves the picture. Past one to one the pixels are drawn as hard
squares, as icon editors do, not smoothed. The frame opens on the
whole picture, as large as the pane's width and a height of 70% of the
window allow, so most pictures are seen at a glance and zoomed into as
needed. Only a picture that would open as a sliver, narrower than a third
of the pane, fills the pane's width instead, is cut at that height and is
moved, at any zoom, to see the rest (owner, 2027-01-01; both numbers are
his to try; before, the height stopped at half the window). Zooming out
goes below the size the frame opens at, so a picture can be made to take
less of the review (owner, 2027-01-02; before, zoom stopped at that
size). Assumed: below the opening size the frame itself shrinks, from
its left edge and still filled by the pictures, down to a tenth of its
opening width, or to one layout pixel per picture pixel where that is
smaller still; above it the pictures grow inside the frame, up to 32
layout pixels per picture pixel, and the frame is no wider than that
bound, so a small sprite does not fill the pane; a wheel or pinch zoom
stays with the frame it began on while its events follow within 300 ms,
since a shrinking frame leaves the pointer behind; reset zoom returns to
the opening size from either side; a sliver opens on
its middle, which is also where reset move returns; the two captions sit
side by side at the left, clear of the control; a step is 10% of the
current zoom; the control's label is the real scale, 100% being one
picture pixel on one layout pixel; squares begin where a picture pixel
covers two device pixels, whatever the zoom, so a small sprite the fit
size already enlarges shows them unzoomed; an SVG and an animated picture
stay smoothed (an SVG's raster is not the author's pixels, a still cut
would freeze an animation); both pictures share one zoom and position,
kept per file for the session while the frame is shown, and reset when the
file leaves the swipe frame for the side by side pictures (owner,
2027-01-01); the picture always covers the frame, so
at the fit size only such a sliver moves; no keyboard shortcuts and no
pixel grid.

Decided (owner, 2027-01-01): "Spot the differences" shows for a few
seconds where a file's two pictures differ, so the place to look at is
found in a large picture. In the unified layout it covers the whole swipe
frame, whatever the divider shows of each side; in the split layout it
shows on the new picture alone. The button sits in the swipe frame's
control and context menu, and in the file header for the side-by-side
pictures. Decided (owner, 2027-01-02): what shows is a heat map of the
difference pixel by pixel, on a plain field that is black in a dark theme
and white in a light one, unchanged pixels being the field and the most
changed ones reddish; and it shows calmly - the seven blinks of 300 ms
of the first version were too quick to look at.
Assumed: the map does not blink at all, since a field flashing over the
whole picture is worse than flashing pixels: it fades in, stays and fades
out once, four and a half seconds in all; a pixel's heat is its largest
difference in one channel, alpha included, whatever colours the pixel
had, and shows as one red glow (owner, 2027-01-02: an amber end for
small changes read as the pictures' own colours): the smaller the change
the more of the field shows through, by the root of the change - a step
or two, which is what a re-encoded
picture differs by nearly everywhere, stays a trace and does not flood
the map; no halo is drawn around changed pixels - tried, it buried the
map around the edges of changed text - so a lone changed pixel in a large
picture is found by zooming in;
a small picture's map is
drawn in hard squares like the picture itself; the
field follows the theme at the click; pixels that are invisible on
both sides count as equal, and a picture has nothing outside its own
size; a picture of more than four million pixels gets a coarser map, each
cell as warm as its largest change; two pictures without a differing
pixel say "No pixel differs" for the same time; the first frame of an
animation is what is compared.

Decided: `/` opens a search bar under the scope bar, seeded from the text
selection when there is one (owner, 2026-11-12). It searches the scoped
patch - what the view shows - matching smartcase; enter and shift-enter
walk the matches and tint their lines. An "All commits" checkbox extends
the search over the whole branch; stepping onto a hit the scoped patch
does not hold switches the scope to Whole branch and lands on it after
the reload. Per-file state never changes the scope; this explicit jump
does.

## 9. Comments

Decided:

- Comments and suggestions can be made on any line or selection, including a
  selection inside a line.
- The scope bar counts open comments ("3 open comments" in the comment
  accent, "comments handled" once every thread carries a resolving
  reaction), and `n`/`p` walk the open comments in reading order,
  revealing a collapsed file on landing (owner, 2026-11-12). Resolved
  ones were included from 2026-11-13 ("the walk is for reading") until
  2026-11-16, when the owner reversed it with the fold: the walk is a
  tool for working through what is open - done is done - and a folded
  card is reachable by its line marker instead. The walk also skips
  comments the other-revisions toggle currently hides, because a jump
  must land on something visible.
- Two entry points (owner, 2026-11-12; a + pinned at the pointer after a
  text drag was dropped - it stuck around through clicks and keypresses):
  a + beside the hovered line number for line comments, and the context
  menu's Comment entry (or `c`) for a text selection with real content.
  A click or double click without selected text leaves Comment disabled.
- A comment is written and read inline, directly under the line.
- A comment belongs to the commit that wrote the line (found by blame), not to
  the range that happened to be on screen. It then shows in every scope that
  contains that commit.
- Comments do not have to survive history rewrites, as long as going back to
  the revision still shows them.
- Comments from commits outside the current scope are shown by default
  (settled 2026-11-11; they started out hidden), with a toggle that hides
  them. They appear wherever their line is still unchanged. The toggle is
  an icon button like wrap and hide-whitespace - the dashed comment bubble,
  "Earlier comments - from other revisions" on hover (owner, 2026-11-12;
  first a labelled button, then a switch saying "Outdated comments", which
  was dropped because "outdated" judges relevance while the comments are
  only pinned to another revision).
- Comments can be marked done.
- A resolved thread folds away (owner, 2026-11-16): the card vanishes and
  a checked comment bubble stays in the gutter's marker lane beside the
  line number - faint until the pointer is on the line, full strength
  while the card is open. Clicking it toggles the line's resolved cards.
  The unfold is session state only, never written anywhere, so a restart
  folds everything again. Resolving folds after a three-second grace (the
  last half second a fade), so the verdict is seen landing; clicking the
  marker during the grace folds at once. Unfolded, the thread is still
  the full record: question, answers and respond box. Because the marker
  claims the line, the context menu gains "Comment line" to start a
  fresh thread on such a line without a selection.
- Resolved threads leave every count badge (owner, 2026-11-16): the file
  tree's orange number, the file header's "n comments" and its tooltip
  breakdown, and the commit picker's per-commit count all show open
  threads only, matching the scope bar's open-comments count. A folded
  thread is reachable by its marker; a badge that kept counting it would
  nag about finished work.
- A comment whose code was rewritten since follows the rewrite instead of
  vanishing: blame loses the line, the diff from the comment's commit to the
  view's new side carries it to the replacement, and the card sits there
  tagged "code changed" with the stored snippet quoted - the reviewer sees
  comment and fix together and reacts (owner, 2026-11-12; before this such
  comments dropped out of the view entirely while still counting as open,
  which made them unreachable and let "Copy all as prompt" hand agents
  already-addressed comments with nothing on screen to resolve them with).
  The tag says "code changed", never "addressed" or "fixed": diffie knows the
  lines moved, only the reviewer can judge the fix. A commit git no longer
  has (a rebase dropped it) cannot be followed; the comment stays unplaced
  rather than guessed at.
- The status bar names open comments no row can show ("n not in this
  comparison"), so the open count never promises more than the window
  delivers.
- Archive, on the reviewer's own comments (owner, 2026-11-16): moves the
  whole thread - comment plus the owner's reactions and replies - out of
  the live review file into `archive/<author>.toml` beside it. Final: the
  app never reads the archive back and there is no restore; the file is
  only the record. An archived comment is gone from every view, count and
  prompt, as if it was never written. Colleagues' reactions to it stay in
  their files and simply stop resolving anything.
- An open comment is "new for me" by definition: in the New-for-me scope a
  ticked-unchanged file that carries open comments keeps its branch diff
  (header note "no new changes - shown for its open comments") instead of
  collapsing, so the fix and its comment stay judgeable; resolving the
  comment lets the file fall back to quiet, and the scope empties itself as
  fixes are approved (owner, 2026-11-12). This does not break "one scope
  rules the view": the override is never silent, the header names it.
- The open-comments count is also the way in: clicking it (like `n`) walks
  to the next open comment and clears what hides it - the earlier-comments
  toggle first, then, like a search hit outside the view, the scope widens
  to Whole branch and lands there after the reload (owner, 2026-11-12; a
  count badge on the scope buttons was considered and dropped as
  duplication once nothing stays scope-hidden).
- Orphaned open threads - file in no comparison at all, even Whole branch -
  render as synthetic snippet files in the Diff, behind the earlier-comments
  toggle: a file entry with the note "not in this comparison - shown for its
  open comments" whose content is each comment's stored snippet as addition
  rows (pure context folds away as "unchanged lines" and hides the card),
  the card anchored there with the out-of-scope action
  row, archive as the disposal (owner, 2026-11-17; before this such threads
  counted as open but had no card anywhere, the count-click dead-ended
  after flipping the scope, and the only disposal was hand-editing the
  review TOML. A popover from the count was considered and dropped: cards
  outside the Diff would re-open the comment-box key-context problem).
  Spec: `docs/superpowers/specs/2026-11-17-orphan-comments-design.md`.
- A commit named in a comment or an answer is a link to that commit
  (issue #28). An agent's answer usually names the commit that addressed
  the comment; the link takes the reviewer to it. Only names git confirms
  as commits become links - a word that merely looks like a hash stays
  text - bare or in backticks, never inside a fenced block, a URL or an
  existing link. The link is drawn in the theme's link colour and
  underlined at all times, not only under the pointer (owner, 2026-12-26).
  A plain click follows it, as does Cmd/Ctrl-click (owner, 2026-12-27).
  The rewrite is display only: the review file, the edit box and the
  prompt copies keep the text as written.

Assumed:

- The comment box names the commit it will attach to before saving.
- Following a revision link costs a reload only when the view lacks the
  commit. In the Custom scope a commit outside the picks joins them; New
  for me and Whole branch already cover every commit and keep their
  scope - "one scope rules the view". A name the last load did not know
  is looked up in the branch's current commits first, so a commit gained
  since is found, and one outside the comparison leaves the view - and a
  comment being typed - alone and says so in the status bar. The view
  lands on the first line the commit wrote that is still shown, else on
  the shown change nearest to it.
- A link in comment text opens only `http` and `https` targets. The text
  comes from colleagues' files and from agents, and any other scheme
  would have the system launch something.
- In split view a comment sits under the side it belongs to.
- Other-revision comments are visually quieter (dashed, dimmed). Changed-since
  cards are dashed too, in the warning tint, and keep their reaction and
  copy actions - approving the fix is their point.
- Each comment stores the commented lines as a snippet, so it stays readable
  after a rebase removes its commit.
- A comment on a removed line belongs to the commit that removed it.
- Actions per comment: edit, copy as prompt, archive, delete. Only the author
  can edit, archive or delete. Icon-only with tooltips (owner, 2026-11-16;
  five labels read like a sentence); Resolve keeps its label as the row's
  one verdict, with a tooltip like the rest.
- An out-of-scope (other revision) comment keeps the full actions row -
  being pinned to another revision is no reason it cannot be addressed:
  react, resolve, reply, copy, archive. Only edit and delete render
  disabled there, since the code it was written against is not on screen
  (owner, 2026-11-16; before this the whole row was hidden).

## 10. Reactions

Decided:

- A small, fixed set of emoji reactions, each tied to an agreed action. No
  free-form emoji.
- The four actions: acknowledged, done, won't fix, follow-up.
- Reactions are hidden behind one button, as on GitHub: an emoji icon with a
  plus opens a picker.
- Several reactions are given by pressing that button again; the picker lists
  only what is left, until nothing is left.

Assumed:

- The emoji for each action: 👀 Seen (acknowledged), ✅ Done, 🚫 Won't fix,
  📌 Follow-up.
- Done and Won't fix resolve a comment and fold it. Seen and Follow-up keep it
  open.
- Reactions take the place of replies in the first version (Open, section 16).

## 11. The review file

Decided:

- Local files, no server and no accounts.
- One review file per reviewer, holding all comments, commits and paths. This
  replaced the earlier idea of one sidecar per source file.
- Format: TOML. (KDL was acceptable to the owner; TOML was chosen for its
  mature serde support.)
- A review is shared by sending the file. Whoever has the file and the branch
  sees the comments inline.

Assumed:

- Several colleagues' files can be shown consolidated in one view. The owner
  raised this as a "maybe"; it is intended but not confirmed.

- Location: `.git/review/<branch>/<author>.toml`, inside the git directory so
  it cannot be committed by accident. A colleague's file dropped into the same
  folder is picked up.
- A reviewer only ever writes their own file. A reaction to someone else's
  comment is stored in the reactor's file and points at the comment's id. Files
  therefore never conflict.
- The header records the source, target and source tip. If the branch no
  longer contains that tip, the app warns that the branch has moved.
- Sending by hand is the first sharing route. Committing the file into the
  branch was rejected (pollutes history). A dedicated git ref pushed alongside
  is a possible later route.

The format is defined by `diffie-core/src/review.rs` and versioned
(`version = 1`).

## 12. Comments for AI agents

Decided: comments serve both as the reviewer's own notes and as input for an
AI agent. There is a "copy all as prompt" action and a per-comment one. The
prompt includes the code snippet.

## 13. Keyboard

Decided: Vim-style single keys, with a command palette. The mouse works for
everything.

Assumed key map (the mockup's hint bar):

| Key | Action |
| --- | --- |
| `j` `k` | line down, up |
| `]` `[` | next, previous change |
| `}` `{` | next, previous file |
| `1` `2` `3` | scope: New for me, Whole branch, Custom |
| `g` | open the commit picker |
| `(` `)` | step through the commits that touched this file |
| `r` | mark the file reviewed |
| `v` | extend a selection |
| `c` | comment |
| `e` | react |
| `n` `p` | next, previous comment (the walk stops at the ends) |
| `o` | toggle earlier comments (other revisions') |
| `/` | search the changeset |
| `s` | split or unified |
| `za` `zM` `zR` | fold file, collapse all, expand all |
| `t` | file tree |
| `m` | Markdown preview of the current file |
| Cmd/Ctrl+P | command palette |

Single-letter keys must never fire while the reviewer types in a comment box.

Decided (owner, 2026-11-17): the command palette opens on Cmd/Ctrl+P (not
the mockup's Cmd/Ctrl+K), also while a comment box has focus. It lists what
the reviewer can do in the current state: a command that cannot run now
stays in the list, greyed; the pull request's commands exist only in a
review opened with `--pr`. Enter on an approval sends it at once, as the
click in the title-bar menu does - choosing the command is the reviewer's
click. Closing the palette, by a command or by Escape, returns focus to
where it was. It starts with reload, split or unified, and approving with
or without comments; every new command joins the one list in `palette.rs`.

Decided (owner, 2026-11-16): Cmd/Ctrl+[ goes back to the position the last
jump left, and Cmd/Ctrl+] forward again, as in editors and browsers. Every
jump - change keys, comment walk, file stepper, tree click, search hit -
remembers the page it tears the reader away from, by its top row; plain
scrolling remembers nothing, so an accidental `n` off a scrolled-to spot
still comes back to it. The restore is exact (the page's top row returns to
the top, not the viewport's middle), repeated presses walk further, and a
fresh jump clears the forward trail, as in a browser. The scope bar leads
with icon buttons for back, forward and reload (owner, 2026-11-16) -
tooltips teach the keys, and back and forward disable while their stack
is empty.

## 14. Per-file commit stepper

Assumed: each file header says how many of the scope's commits touched the
file and offers previous and next arrows to walk through only those commits,
with "all together" as the resting state. This came from combining the commit
drawer with per-file history.

Deferred (owner, 2026-11-11): the stepper control was removed from the
header as YAGNI. The touched-by count stays. Revisit when a per-file,
per-commit patch exists in the backend.

## 15. Themes and density

Decided:

- Theme support. The theme button is icon-only and uses a palette icon the
  owner supplied (in the mockup).
- Tight sizing. The owner approved the mockup's sizes: buttons 22 to 26 px
  high, tree rows 22 px, file headers 28 px, 12 px text.

Assumed: additions and deletions carry a `+` or `−` sign so they do not rely
on colour alone. Only a dark theme has been drawn.

## 16. Open questions

Ask the owner; do not decide these silently.

1. **Skipped commits: combined or stacked?** The scaffold builds a combined
   diff and stops a file at the first commit that cannot be replayed. Stacking
   each commit's patch always works but shows a twice-changed line twice.
2. **Anchoring comments in a combined view.** The combined tree exists nowhere
   in history, so blame cannot say which commit wrote a line. During design
   this was wrongly described as "works unchanged". The scaffold falls back to
   the newest checked commit and the displayed line number. A proper fix:
   build the replay as a chain of scratch commits and blame that.
3. **"Every difference" mode.** Expose it or not (section 4).
4. **Comments on unchanged context lines.** Blame attributes such a line to a
   commit older than the branch, so a fresh comment is immediately classified
   as "other revision". Probably the reviewer's own new comments should always
   show.
5. **Replies.** Are reactions enough for the first version, or are threaded
   answers needed?
6. **Who may resolve.** Anyone, or only the comment's author?
7. **Selections inside a line.** GPUI Kit's `Diff` reports selected line
   ranges, not columns. The review file can store the selected text; how the
   app captures and highlights it is undesigned.
8. **Line cursor.** `j` and `k` need a cursor; `Diff` has none. It can perhaps
   be emulated with a one-line selection.
9. **Unchanged reviewed files in the diff list.** They are listed in the file
   panel only; the mockup also shows them as collapsed headers in the diff.
10. **Theme picker.** The scaffold only toggles light and dark. GPUI Kit ships
    a theme registry.
11. **The app's name.** The crates and the binary are `diffie` and
    `diffie-core` (owner, 2026-11-11). The repository name `diff-review`
    remains a placeholder.
12. **Scale.** The commit picker is not virtualized (the file panel is).
    Fine for dozens, not for thousands.

## 17. User settings

Decided (owner, 2026-11-16):

- Machine-wide settings live in one TOML file under the user's config
  directory: `~/.config/diffie/settings.toml` on Linux and macOS alike
  (`dirs-lite` with `favor-xdg-style`; Windows: `%APPDATA%\diffie`).
  Distinct from the review files, which travel with the reviewed
  repository and are shared.
- TOML over KDL, for the mature serde support - the same call the review
  file made.
- Stored so far: the manual split-or-unified choice (the narrow-window
  fallback is a fallback, never stored) and the window's windowed bounds
  with the display they were on - position, size and screen. Maximized
  and fullscreen keep the last windowed bounds instead of overwriting
  them. The display is stored by its persistent id: the origin alone
  does not name the screen, because macOS reports it relative to the
  window's own display (the owner reported windows reopening mostly off
  screen with a second monitor, 2026-12-27).
- A window always reopens wholly on a screen: on its remembered display,
  or on the primary one when that display is gone or was never recorded,
  moved and shrunk to fit if need be.
- Missing or unreadable settings are the defaults, logged, never fatal.
  Unknown keys are ignored and missing ones default, so older and newer
  builds share the file.

Assumed:

- Writes coalesce behind a half-second pause (a window drag reports every
  frame) and run in a background task, like the review file's.
- Panel width and other layout details join the file as the need shows.

## 18. Pull requests and the forge

Decided (owner, 2026-11-16):

- The code host sits behind one trait, `Forge` (`diffie-core/src/forge.rs`),
  so nothing in the review or the UI is tied to GitHub. GitHub through the
  gh CLI (`github.rs`) is the first implementation.
- Started with `--pr`, the review is connected to that pull request, and
  only then: no other entry point guesses one.
- A pull-request icon in the title bar opens a menu: open the pull request
  in the browser, publish the comments to it, approve it with comments,
  approve it without, request changes with comments.
- Requesting changes insists on comments (owner, 2026-11-16): it is only
  offered while at least one new comment of the reviewer's would be
  published with it. Edits and reactions alone do not count, and the core
  refuses the verdict without a comment even if asked.
- Publishing keeps the forge's comment id and URL with the comment in the
  reviewer's own file, so a comment is never posted twice, and every
  published card carries a link icon that opens it on the forge.
- Reactions map to the forge's emoji.
- The app reads where the pull request stands - open, merged or closed,
  the review decision, and the CI state when the head has checks - and
  the menu offers "Open latest CI run", which opens the pipeline in the
  browser.

Assumed (working defaults - none of these were spelled out):

- **When the state is read**: at startup, with every reload (Cmd/Ctrl+R,
  and the reloads a scope change triggers) and after every publish. No
  timer polls the forge.
- **How it shows**: the title-bar button reads icon plus number; the
  icon's shape follows the state (open, merged, closed) and a dot carries
  the loudest news - red for failing checks or requested changes, amber
  for running checks, green for passing ones. The menu opens with three
  fixed rows, State, Review and Checks, each with an icon and a value in
  its colour; the tooltip says the same in words. A failed refresh keeps
  the older answer and adds a line saying so.
- **Menu order**: standing, pages to open, publish, then the verdicts -
  the approvals and the request for changes - apart from the rest.
- A request for changes whose every comment the forge refuses is not
  sent: it would block the merge without saying why.
- **CI verdict**: one failed check makes it failing, even while others
  still run; otherwise one unfinished check makes it running. A check
  word the app does not know counts as running, never as passing.
- **Latest CI run**: the check that started last; a GitHub Actions job
  link is shortened to its run's page, so the whole pipeline shows.

- **What is published**: the reviewer's own open threads. A thread already
  resolved here was settled without the pull request and stays local; a
  colleague's comments are theirs to publish. Replies are not sent.
- **One review, one notification**: a publish is a single forge review
  holding the comments. A line the forge refuses (it is outside the pull
  request's diff) is posted on the file instead, with the lines named and
  the stored snippet quoted; a comment the forge will not take even there
  (its path is not in the pull request) stays out, unpublished, and the
  status bar says so - one bad comment never blocks the rest.
- **Where a comment lands**: on its line as blame finds it at the pull
  request's head, when the whole commented span survives there unbroken;
  otherwise on the file. Comments on removed lines always go on the file:
  their stored line counts in whatever the view's old side was when they
  were made (the base, or an intermediate commit under a narrower scope),
  and a wrong line is worse than none. The status bar counts the comments
  that landed on the file.
- **Reaction emoji on GitHub**, whose set is closed and has no checkmark,
  stop sign or pin: Seen 👀 `EYES`, Done 👍 `THUMBS_UP`, Won't fix 👎
  `THUMBS_DOWN`, Follow-up 🚀 `ROCKET`. A reaction is sent once its comment
  is on the forge - the reviewer's own, or a colleague's whose file carries
  the forge id.
- **Edits follow**: a published comment edited here is marked stale and the
  next publish updates the forge's copy, in the form it was posted (a
  file-level comment keeps its quoted code).
- **Nothing is taken back**: deleting or archiving a published comment, or
  removing a published reaction, changes only the local file. The forge
  keeps its copy.
- **Approving** needs an open pull request; "with comments" puts the
  unpublished comments into the approving review.
- A swapped direction disables publishing and approving: the review file
  on screen then belongs to the reverse comparison.

Open:

- Whether replies should be published as answers in the forge thread.
- Whether Done or Won't fix should also resolve the forge's conversation.
- Whether comments made on the pull request should be read back in.
- Whether removed-line comments should record the old side they were made
  against, so they can be anchored on the pull request's left side.

## 19. Symbol navigation

Decided (owner, 2026-11-18):

- **The gesture is Zed's.** Holding Cmd (Ctrl on Windows and Linux) over
  a name that resolves styles it as a link; Cmd/Ctrl-click jumps to the
  definition. A name that does not resolve gets no styling.
- **Syntax only.** Definitions and references are read from tree-sitter
  trees; there is no type inference and no language server. A name
  resolves by its role (call, type position, field, ...), its qualifier
  and where the candidates live.
- **Several candidates: rank, then ask.** Candidates are ranked - the
  qualifier names the candidate's home, same file, named by an import,
  same package. One winner jumps. Candidates sharing the top rank open a
  list for the reviewer to pick from; the app never guesses between
  equals.
- **Each side resolves in its own revision.** Added and context rows
  resolve in the revision the right side shows (the working tree in an
  uncommitted review), removed rows in the revision the left side shows.
  A removed call to a since-deleted function still finds its definition.
- **The lookup table cannot go stale.** Symbols are kept per blob id; a
  revision is a view over those entries. A new commit parses only the
  blobs it changed.
- **Clickable kinds**: functions, methods, structs, enums, unions,
  traits, type aliases, constants, statics, modules, macros, enum
  variants and struct fields. Not locals, not parameters, nothing from
  the standard library or a dependency.
- **A name from another crate says where it comes from.** Cmd/Ctrl-hover
  on a name the repository does not define, but an import names, shows a
  card at the pointer instead of a link: the full path
  (`gpui_kit::component::diff::DiffSide`) and the crate it starts in.
  No underline, nothing to click.
- **The context menu copies a symbol's full name.** "Copy symbol" sits
  next to Copy and only shows on a name the hover would recognise. A
  name from another crate copies the card's path; one defined here
  copies `crate::module::Type::member`, built from the definition's
  file, the modules written around it and its container.
- **Variants and fields are members by position.** `Scope::NewForMe`
  resolves `Scope` first; only a `NewForMe` inside that enum's lines
  survives. An ambiguous enum offers one variant per candidate enum.
  `value.field` and `value.method()` carry no type and resolve by name
  alone, except on `self`, which is the enclosing type.
- **A definition outside the diff opens as a temporary entry** showing
  the whole item (doc comment included) at its real line numbers, as
  plain code. It has no tick, stays out of the reviewed progress and is
  closed by hand; a reload, a scope change or a new commit closes all of
  them. More items from the same file join the same entry. Names inside
  an entry can be followed in turn.
- **Definition entries are read-only.** No comments there: one would sit
  outside the comparison the moment it is saved.
- **The way back is the existing history**: Cmd/Ctrl+[ and Cmd/Ctrl+].
- **The engine is its own crate**, `diffie-symbols`, with one table
  entry per language; Rust is the first. It depends on `diffie-core` and
  reads the repository only through `ReviewBackend`; the core keeps all
  repository access. This index is a sanctioned exception to "the cheap
  backend stays cheap".

Assumed:

- The list for tied candidates is a dialog over the Kit's command list,
  like the command palette (arrows, Enter, Escape, typing narrows), not a
  popup at the pointer.
- Definition entries sit after the comparison's files, in the diff and
  under the tree in the file panel, in the order they were opened.
- Where a side shows no revision git can list, the nearest real one
  stands in: the branch tip for a combined pick of non-contiguous
  commits, and the comparison's base for the left side of New for me,
  whose files really diff against their ticks. A name is only offered as
  a link where the row on screen spells it at the reference's position,
  so a stand-in never lights up the wrong word.
- A definition in a changed file, but beyond the context the patch
  carries, opens as an entry too ("outside the changed lines").
- Syntax highlighting stays on `syntect`; the tree-sitter trees serve
  navigation only.
- The origin card reads imports only: the name's own `use`, the `use` of
  its qualifier, and through `use super::*` the parent module's imports.
  Other globs are not followed (they pass on `pub use` alone, which is
  not recorded), so a name with no import in reach - prelude names, a
  path written out in place - shows nothing. An import that stays inside
  the package (`crate::`, a module declared beside it) shows nothing
  either: that name should have resolved, and a guess would mislead.
- A copied name of a local definition starts at `crate`, not at the
  crate's real name, which is in a manifest the syntax does not read.
  Tied definitions with different full names offer no "Copy symbol".

Open:

- Whether definition entries should take comments, and what such a
  comment is in terms of section 9.
- Local variables and parameters, find-references, and the next
  languages.

## 20. Merge and rebase conflicts

Decided (owner, 2026-11-19):

- When the repository has an interrupted merge or rebase, the scope bar
  shows a state strip ("Resolving merge: `source` going into `target` -
  2 of 5 files resolved"; a rebase adds its commit progress) and the center
  becomes an either/or: Review or Conflicts, a segmented icon pair in the
  style of the split/unified pair. Conflicts is auto-selected when the
  state is first seen; the manual choice is remembered for the session.
- The Conflicts view is one continuous scroll of conflicted files, each a
  three-pane block: Your changes left, the editable result in the middle,
  Upstream changes right. Conflict blocks stay aligned across the panes via
  spacer rows; the outer column scrolls vertically and each pane scrolls
  its long lines horizontally. A file's block is sized to its folded
  content, fully expanded, so the column is the only vertical scroll -
  as the review view is. A viewport cap that made a tall file scroll
  within its own frame was tried and dropped (owner, 2026-11-21: the
  nested scroll felt wrong). The scrolled-into file's header pins over
  the column's top edge, the review view's pinned-header idiom.
  Unchanged context
  folds behind an
  "N unchanged lines" disclosure (owner nit, 2026-11-20), keeping three
  lines around each block like the Diff keeps around a change; a click
  on the band in any pane opens it.
- Editing in the middle pane is block-scoped (owner, 2026-11-20,
  narrowing the earlier free-typing intent): a block's result region
  becomes editable once it has a pick (take a side, take both), typing
  there flips the block to hand-edited, and Enter at the region's edges
  adds lines above and below. Context lines stay read-only; undo returns
  the block to its base lines, read-only. Raw conflict markers never
  appear in the pane.
- The strings "ours" and "theirs" never appear in the UI. The panes are
  Your changes and Upstream changes, suffixed with the concrete ref. The
  backend maps git's sides to these labels per operation - a rebase swaps
  git's ours and theirs - in one place, `git_cli.rs`.
- The pane labels say which side is fresher: the yours pane carries its
  tip's absolute date on the committer's clock, the upstream pane the
  difference as "5 days newer" or "2 hours older" ("same age" within a
  minute).
- Resolution writes are click-driven and narrow (section 3). Mark resolved
  per file writes the result and stages it; Reopen regenerates the markers
  through git's resolve-undo. Continue and abort run git's own continue and
  abort; both live in the palette, greyed when not applicable, and abort
  confirms first.
- The view is a new Kit-fork component beside `Diff`: the app renders
  `ConflictResolvVirtual`, which virtualizes its rows the way `Diff`
  does and syntax-highlights all three panes (owner, 2026-11-20, after
  measuring it against the retained `ConflictResolv` in the Kit story;
  the retained one stays there as the comparison baseline). `Diff`
  itself stays read-only and untouched.
- While the repository is idle, the review forecasts the merge it feeds
  (owner, 2026-11-20): the backend runs `git merge-tree --write-tree`
  against a scratch object directory - the repository, its index and its
  working tree stay untouched - and every path the merge would collide on
  gets the tree's conflict marker. The file's header says "would conflict
  with `target`" and offers a swap: the diff body becomes git's predicted
  merge of the file, rendered by the Kit Diff's own conflict projection
  with the two branch names as labels, read-only - the Accept commands
  hide, because there is nothing a click could write before the real
  merge. The forecast is advisory: when the backend cannot compute it,
  the review loads without one rather than failing.
- A pull-request review resolves its predicted conflicts in-app (owner,
  2026-11-20): the same three-pane mechanics work on the predicted
  merge, the Resolved tick is in-memory, and the result leaves the app
  only as a merge commit of the base into the PR's head branch - what
  GitHub's own resolve button produces, plain push, no force - built as
  pure objects (no checkout, no index, no working-tree moves) and sent
  by one action in the PR menu and the palette that always confirms
  first, naming the remote, the branch and the pull request number.
  Same-repository PRs only; a fork's PR shows its conflicts read-only
  with the fork named as the place to resolve. A file the app cannot
  resolve (binary, a deleted side) blocks the push, so markered content
  never reaches the pull request. Constraint 5 carries the two
  sanctioned exceptions: the object-database writes and the push.

Assumed:

- Windows too narrow for three panes fall back to the Kit's inline conflict
  UI, relabeled to this section's wording.
- `git checkout -m` regenerates markers reliably even after staging
  (resolve-undo); if not, the fallback is `git merge-file` over the three
  stage texts.

Open:

- A keyboard model for the conflict view beyond the palette and the
  `]`/`[` file jumps it has (owner nit, 2026-11-20; the view also
  filters the file tree down to the conflicted files). Jumps between
  the blocks inside a file need the component to expose block rows.
- Whether comments can attach to lines inside the conflict view.
- The block editor scrolls its long lines within its own width instead
  of following the pane's horizontal scroll, so columns can shear at a
  resolved block; whether the pane should drive one shared offset.
