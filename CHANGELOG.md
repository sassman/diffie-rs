# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.1](https://github.com/sassman/diffie-rs/compare/v0.8.0...v0.8.1) - 2027-01-02


### Bug Fixes

- Bump zbus and zgvariant past the D-Bus advisories

  RUSTSEC-2026-0752 (zbus, both major lines) and RUSTSEC-2026-0751 (zgvariant) failed the deny check. Lock file only: zbus 5.19.3 and 6.12.0, zgvariant 2.1.0.


## [0.8.0](https://github.com/sassman/diffie-rs/compare/v0.7.0...v0.8.0) - 2027-01-02


### Features

- Add zoom, move and a difference heat map to the image swipe frame ([#51](https://github.com/sassman/diffie-rs/pull/51)) by @sassman in [#51](https://github.com/sassman/diffie-rs/pull/51)

  A small change in a big picture was hard to review: the swipe frame
  showed both versions, but you could not get closer, and nothing told you
  where to look. The frame now zooms and moves, and a heat map points at
  the pixels that changed. Closes #49.

  **Zoom and move.** Cmd + wheel (Ctrl elsewhere) and a trackpad pinch
  zoom at the pointer, a drag moves the picture, and a plain wheel still
  scrolls the review. Past one to one, pixels are drawn as hard squares,
  as an icon editor does. Zooming out goes below the opening size: the
  frame shrinks, so a large picture can take less of the page. Zoom in,
  zoom out, reset zoom and reset move sit in a small bar that floats under
  the file header while you hover the picture's row, and in the context
  menu. Switching a file back to the side by side pictures resets its zoom
  and position.

  **The divider is dragged by its line and grip only.** A press anywhere
  else in the frame now moves the picture, where it used to move the
  divider.

  **Spot the differences.** A button in the bar, and in the file header
  for side by side pictures, lays a heat map over the picture for a few
  seconds: black where nothing changed (white in a light theme), and a red
  glow that grows with the size of the change, whatever colour the pixel
  had. It fades in and out once and never blinks. In unified it covers the
  whole frame; in split it shows on the new picture only.

  **The frame opens on the whole picture.** It is as large as the pane's
  width and 80% of the window's height allow, so most pictures are seen at
  a glance. A picture that would open as a narrow sliver fills the width
  instead and is moved through. "Before" and "After" sit at the two ends
  of the line above the frame.

  The website's image diff clip is re-recorded to show all of this, and
  its text describes it.

  ---------


## [0.7.0](https://github.com/sassman/diffie-rs/compare/v0.6.2...v0.7.0) - 2026-12-31


### Features

- Add a draggable swipe compare for image diffs ([#47](https://github.com/sassman/diffie-rs/pull/47)) by @sassman in [#47](https://github.com/sassman/diffie-rs/pull/47)

  Changed pictures can now be compared in one frame: old on the left of a
  divider, new on the right, and you drag the divider to reveal more of
  either side. Spotting what moved in a screenshot or an icon no longer
  means scanning two panes.

  **The unified layout shows the swipe frame.** Both pictures share one
  frame at one scale, anchored at the top left, so a resized image lines
  up with its predecessor instead of being squeezed into half a pane. The
  frame takes the full card width, pictures are enlarged to fill it, and
  it stops at half the window height so a tall screenshot cannot push the
  rest of the review off screen. The divider carries an accent handle with
  arrows, so it reads as something to grab.

  **The split layout keeps side by side.** A button in the file header,
  left of "Reviewed", swaps a single file over to the swipe frame and
  back, so one image can be compared closely without leaving split. The
  choice is per file and lasts for the session.

  A file with only one side (added or removed), or a side that cannot be
  drawn, keeps the side layout in both modes.

  The website's image diff section now plays a short clip of both layouts
  in place of the still picture, and its text describes the swipe.


## [0.6.2](https://github.com/sassman/diffie-rs/compare/v0.6.1...v0.6.2) - 2026-12-30


### Miscellaneous Tasks

- Update Cargo.lock dependencies


## [0.6.1](https://github.com/sassman/diffie-rs/compare/v0.6.0...v0.6.1) - 2026-12-27


### Bug Fixes

- Start the app again and let the footer shortcuts work anywhere ([#39](https://github.com/sassman/diffie-rs/pull/39)) by @sassman in [#39](https://github.com/sassman/diffie-rs/pull/39)

  - The app crashed on launch (`the embedded themes must parse: duplicate
  field 'link'`): the light theme carried the `link` colour twice after
  two merged changes. The duplicate is gone.
  - The footer shortcuts (`] [`, `} {`, `1 2 3`, `r`, `c`, `n p`, `/`,
  `s`, `o`, `t`, `m`, `zM zR`, back and forward) now work after a click
  anywhere in the window, not only once the diff has focus. They stay
  inert while a text box has focus: the commit picker, the search, or a
  comment or answer box.
  - `AGENTS.md` now records that the single-letter keys are no longer
  Diff-only.

  ---------


## [0.6.0](https://github.com/sassman/diffie-rs/compare/v0.5.0...v0.6.0) - 2026-12-27


### Features

- Add a rendered Markdown preview so changed prose reads like a page ([#31](https://github.com/sassman/diffie-rs/pull/31)) by @sassman in [#31](https://github.com/sassman/diffie-rs/pull/31)

  ## Why

  Reviewing a changed Markdown file as raw diff rows means reading markup
  instead of prose. This adds a rendered preview that stands in for such a
  file's diff until it is turned off. Closes #30

  ## What changed

  - An icon-only eye button beside the file name shows the preview; `m`
  and the command palette ("Preview rendered Markdown") toggle it for the
  current file.
  - The preview replaces the file's diff, and the same control brings the
  diff back. While it is on, the eye is yellow and the file header's
  bottom border is yellow from edge to edge, on the pinned header too.
  - A previewed file stays open: its header keeps the expanded chevron.
  Collapsing it, from the header or by ticking it reviewed, keeps the
  preview for when it opens again.
  - The preview shows the new side as whole blocks: a code fence, table or
  list is never rendered from its middle. Each change brings a short
  neighbouring block and the heading above it, and a quiet "N unchanged
  lines" note stands for what lies between excerpts. A long table or list
  shows only its head and the changed rows or items.
  - Unchanged lines disclosed in the diff before switching are part of the
  preview.
  - A reader style: 15 px text on a column of about 70 characters, a
  colour per heading level on dark themes, set-in code blocks with syntax
  colours, tinted inline code and list markers.
  - The themes named the link colour `link.foreground`, a key the Kit does
  not read, so links fell back to the text colour. Fixed for all three
  themes; this also colours symbol links and links in comments.

  ## Also in this PR

  - **Kit fork.** `main` already moved to Kit 1.1.0 on the fork branch
  `diffie-kit-1.1`. This PR adds three things there for the preview:
  `DiffState::expanded_lines`, `Diff::header_accent` and
  `DiffState::set_file_rows_hidden`.
  - **Window placement.** macOS reports a window's origin relative to its
  own display, and only the origin was remembered, so a window left on a
  second monitor reopened mostly off screen. The display is now stored
  with the bounds, and restored bounds are fitted to it, or to the primary
  display when it is gone.
  - Inter Italic is embedded, so emphasis slants. The font is registered
  app-wide.
  - The product page gets a feature card and a showcase clip for the
  preview; the README feature list names it. The page script threw on the
  image row and skipped every clip after it; fixed here.

  ## Verification

  - `just ci-check` passes (fmt, clippy with `-D warnings`, cargo deny,
  cargo shear, cargo doc, tests).
  - Seen on screen on macOS on Kit 1.1.0, dark theme: the preview
  replacing the diff and `m` bringing it back, the yellow eye and header
  border, the chevron staying expanded, a file ticked reviewed collapsing
  and coming back in preview, and a preview grown by lines disclosed
  through a search jump.
  - Seen on Kit 0.9.1 before the bump, in Gruvbox Dark, Light and
  Midnight: the reader style, italics in a paragraph, heading, quote,
  list, link and table cell, and the command palette entry.
  - Window placement was checked with a laptop display and an external
  monitor by reading the window's frame after launch: a position saved on
  the external monitor reopens there, one hanging off its display is
  pulled back whole, an unknown display and a file without one fall back
  to the primary display.
  - Excerpt rules, the disclosed-lines cut and the fit of remembered
  bounds are unit-tested.
  - The product page was rendered headless at 1400, 800 and 400 px.

  Not exercised:

  - The marker staying while a long preview scrolls, the header chevron's
  click, expand all and collapse all on a previewed file, and a preview
  ended by a jump to one of its lines.
  - On Kit 1.1.0: split view, comments, conflicts, symbol navigation and
  the light themes.
  - The eye button's click, Windows, Linux (font matching of the italic
  cut and window placement included), emphasis in a comment body.

  ## Known gaps

  - Emphasis inside a heading or inside strong text slants but drops to
  the regular weight: only the regular italic cut of Inter is embedded.
  - Relative links and images do not resolve.

  ---------

- Add links on commits named in comments to jump to their changes ([#37](https://github.com/sassman/diffie-rs/pull/37)) by @sassman in [#37](https://github.com/sassman/diffie-rs/pull/37)

  ## Summary
  - A commit named in a comment or an answer is now a link to that commit,
  bare or in backticks. It is drawn in the theme's link colour and
  underlined at all times, not only under the pointer.
  - Only names git confirms as commits become links. A word that merely
  looks like a hash stays text, and so does a name inside a code block, a
  URL or an existing link.
  - A click (plain or Cmd/Ctrl) lands on the first line that commit wrote.
  In the Custom scope the commit joins the picks first; New for me and
  Whole branch keep their scope and need no reload.
  - A commit the branch gained after the window opened is found: the
  commit range is read again behind the scenes.
  - A commit outside the comparison leaves the view, and a comment being
  typed, alone and says so in the status bar.
  - The rewrite is display only: review files, the edit box and the prompt
  copies keep the text as written.

  ## Why
  An agent answering a comment usually names the commit that addressed it.
  Getting from that name to the change meant finding the commit in the
  picker by hand. Closes #28.

  ## Also in this PR
  - **GPUI Kit 1.1.0.** The build moves to the fork's rebase on the 1.1.0
  release (`diffie-kit-1.1`); two call sites in `main.rs` follow the new
  window-opening API.
  - **Theme keys.** Both dark themes misspelled their link keys, so links,
  symbol links included, were drawn in body colour. The same themes
  misspelled the keys for the progress bar, sliders, the drag border and
  description-list labels. All are fixed, so those colours change. The
  Light theme gains a link colour.
  - **Links in comments open the web only.** A link in comment text opens
  `http` and `https` addresses; any other scheme does nothing. Before,
  every scheme went to the system opener.
  - **Hardening against hostile comment text.** All hash-shaped words of a
  review are checked against the repository in one git call rather than a
  process each, and a hand-written link in the private scheme is refused
  unless it carries a hash-shaped name.
  - **Dependency advisory.** `zbus` 6 moves to 6.9.0, which fixes
  RUSTSEC-2026-0724. The advisory is ignored for `zbus` 5, which has no
  fixed release and comes in through GPUI's Linux platform.
  - `rstest` joins `diffie-core` as a dev-dependency; the link rewrite
  tests are tables of named cases.

  ## Verified
  - Unit tests for the rewrite rules and tests against a throwaway
  repository for the commit lookup.
  - `just ci-check` passes.
  - Seen on screen on macOS through the Kit's in-process driver, on a demo
  repository, before the hardening and test commits: link colour and
  underline in Gruvbox Dark and Light; bare and backticked names;
  non-commits left as text; the click in Custom scope and in New for me;
  jump-back; the notice for a commit outside the comparison; a typed
  comment surviving a click; a commit gained after launch.

  ## Not verified
  - The window after the hardening commits (covered by tests only).
  - The Midnight theme, a click while a load is in flight, a Whole branch
  click, Windows and Linux.

  ## Known issues
  - On Kit 1.1 the first frame after the first load can lay the diff body
  out with no width; the next frame is correct. Seen through the driver
  only, not in a visible window (noted in `docs/HANDOFF.md`).
  - A link to a merge commit answers "nothing of it in this view", because
  the backend lists no paths for a merge.

  ---------


## [0.5.0] - 2026-12-25


### Bug Fixes

- Correct the review-loop example phrases in site and readme copy (#21) by @sassman in [#21](https://github.com/sassman/diffie-rs/pull/21)

  ## Summary
  - Website and README examples said "review my changes" / "I want to
  review" and "address the review" - neither matches the phrase people
  actually say, and "address the review" read as reviewing again rather
  than acting on the findings.
  - Changed both to "Let me review" and "address the findings", keeping
  the terminal example block's column alignment.

  ## Why
  Leftover from the product-page review (PR #19); three comments on that
  review were never addressed before merge.

- Retry pages deploy against deploy-pages' artifact-lookup race

- Potential fix for code scanning alert no. 2: Workflow does not contain permissions


### Documentation

- Lead the README with why and the review loop, not contributor docs (#22) by @sassman in [#22](https://github.com/sassman/diffie-rs/pull/22)

  ## Summary
  - Moved the contributor docs (HANDOFF, design-decisions, mockup,
  AGENTS.md) and the crate layout out of the top of the README into a new
  "Development" section near the bottom - a first-time visitor isn't a
  contributor yet, and those were the first thing before this.
  - Added one line stating why diffie over a GitHub PR page or an editor
  diff: neither comments on a line and hands the fix to the agent in
  place.
  - Promoted the agent-answers-in-place feature to the first bullet; it
  was fifth.
  - Moved Install ahead of the crate layout, so people learn how to get it
  before reading about internal crates.
  - Replaced the click-through demo link with an inline, autoplaying GIF
  (`docs/screenshots/comment-resolve.gif`, generated from the existing
  `comment-resolve.mp4`) so the review loop is visible without a click.

  ## Why
  Visitor feedback: the README led with internal docs and crate structure
  instead of the pitch, buried the strongest feature, never said why
  diffie over the alternatives, and hid the one demo that sells it behind
  a click.

  ---------

- License the project under MIT

  Without a license file the source is readable but not usable: default
  copyright reserves every right, which is the opposite of what an install
  page and a public repository invite people to do.


### Features

- Add inline before and after pictures for image files (#32) by @sassman in [#32](https://github.com/sassman/diffie-rs/pull/32)

  ## Summary
  - An image file in the diff now shows its before and after picture under
  the file header, scaled down to the width of the column (capped at 480
  px high).
  - Added and removed images show the one side that exists; an SVG shows
  its picture above its text diff.
  - Formats are recognised by extension: PNG, JPEG, WebP, GIF, SVG, BMP,
  TIFF, ICO and the PNM family.
  - Pictures are read only for expanded files, and each is tied to the
  content ids it was read for, so a scope switch or reload never shows a
  stale pair.
  - A side that cannot be shown says why: not available, not decodable,
  too large (over 64 MB or 16384 px a side), or stored in Git LFS.
  - The website's feature cards and the README's feature list name the
  image preview.
  - The backend now reports the content ids of both sides per file
  (`FileSummary::old_blob` / `new_blob`); the ids shown in the patch text
  stay 7 characters.

  ## Why
  A changed image was only a "binary file" notice, so a reviewer had to
  leave the review to see what actually changed. Closes #34.

  ## Known issue
  The pinned header of a text file disappears about a picture's height
  early when an image file follows. The cause is in the locked GPUI Kit
  revision and is fixed upstream; it goes away with the next Kit bump
  (noted in `docs/HANDOFF.md`).

  ---------

- Footer indicator for background work (symbol loading first) (#29) by @sassman in [#29](https://github.com/sassman/diffie-rs/pull/29)

  - Adds a reusable footer indicator: a labelled chip with an
  indeterminate bar for each in-flight background activity.
  - First user is the symbol-index build — it now shows "Loading Symbols"
  while running, so the several-second build is visible instead of silent.
  - The review stays fully interactive during the build (the work was
  already off the UI thread; only feedback was missing).
  - Reloads and PR operations can reuse the same indicator later.

- Add the product page and publish it to diffie.app (#19) by @sassman in [#19](https://github.com/sassman/diffie-rs/pull/19)

  - diffie has a product page: what it is, what it does, the agent loop,
  how to
  install it, the roadmap and the questions people ask first. It lives in
    `website/` and goes live at [diffie.app](https://diffie.app/).
  - It shows the real thing. The hero is diffie's own window reviewing
  this
  repository, and the three clips are screen captures of the review loop,
    symbol navigation and conflict resolution - no mock-ups, no stock art.
  - Static HTML and CSS, no build step and no framework. The only script
  keeps
  the nav in sync with the section you are in, plays a clip while it is on
  screen and stops it on click. 1.3MB for the whole page, videos included.
  - Every claim is checked against the docs: no licence is named because
  the
  repository has none yet, no speed numbers because none were measured,
  and
    the platform line reads "tested on macOS only", which is the truth.
  - A Pages workflow deploys the folder on every push to `main`, so the
  page
    cannot drift behind the app. `just release-prepare` now also moves the
  version the hero shows, and the Rust matrix no longer runs for a change
    that only touches the page.

  ---------


### Miscellaneous Tasks

- Enable the sponsor button

- Name the license the project now has

  The page could only say the source was public, which reads as "look, do not
  touch" to anyone who has been bitten by a repository without a license.

## [0.4.0] - 2026-11-23


### Documentation

- Add a feature list so the README shows the user's perspective (#10) by @sassman in [#10](https://github.com/sassman/diffie-rs/pull/10)

  The README went from the pitch line straight into developer territory
  (docs, layout, build). A reviewer landing on the page had to read the
  handoff to learn what the app actually does for them. A plain bullet
  list after the screenshot answers that first.

- Update the README screenshot and add the review-loop demo (#8) by @sassman in [#8](https://github.com/sassman/diffie-rs/pull/8)

  - the old screenshot predates the PR picker and v0.3.0; readers deserve
  the current window
  - a still image cannot show the review loop - clicking the screenshot
  opens the comment-answer-resolve clip in GitHub's video player

  ---------


### Features

- Resolve a pull request's conflicts in-app and push the merge (#16) by @sassman in [#16](https://github.com/sassman/diffie-rs/pull/16)

  - Your PR conflicts with its base: until now diffie could only warn you
  (the forecast). Now you fix it without leaving the review - open the
  Conflicts view, pick sides or hand-edit in the familiar three panes,
  tick each file, and push.
  - The push is one action in the PR menu or the palette. It always
  confirms first, naming exactly what will happen: which remote, which
  branch, which pull request. What lands is the same thing GitHub's own
  "Resolve conflicts" button produces - a merge commit of the base into
  your PR branch, plain push, never forced.
  - Your checkout stays yours: no branch switch, no index or working-tree
  change. The merge commit is built from git objects alone, so a dirty
  worktree or a different checked-out branch never gets in the way.
  - Guard rails: a PR from a fork, a binary conflict or a deleted-side
  conflict blocks the push with the reason spelled out, so a half-resolved
  or markered file can never reach the PR. If the PR branch moved since
  you opened the review, the push comes back rejected instead of
  overwriting newer work.
  - After the push the review re-pins onto the merge commit, so the reload
  shows the PR as it now is - conflict-free.

  ---------

- Add conflict forecasting so a review warns before the merge (#14) by @sassman in [#14](https://github.com/sassman/diffie-rs/pull/14)

  Reviewing a branch now warns about merge conflicts before the merge,
  instead of letting the rebase catch you by surprise.

  While a review is idle, diffie asks git for a merge prediction in the
  background; the repository, index and working tree stay untouched. When
  a file would collide with the target branch:

  - the file tree marks it with a conflict glyph,
  - the file header says "would conflict with `target`" and offers **Show
  conflict**,
  - clicking that swaps the file's body to git's predicted merge, conflict
  markers included, read-only - so the collision can be judged without
  leaving the review.

  A collision in a file outside the current scope warns from the sidebar
  header, so it cannot stay invisible.

  ---------

- Update the conflict result with block-scoped hand edits (#11) by @sassman in [#11](https://github.com/sassman/diffie-rs/pull/11)

  Conflict resolution learns hand edits: after picking a side (or both),
  the block's result can now be adjusted in place.

  - The picked block becomes an embedded editor that grows as you type;
  Enter at its edges adds lines above or below.
  - A hand-edited block is tinted so it reads differently from a plain
  pick; undo returns it to its base state and read-only.
  - Context lines stay read-only - only the conflicted blocks are
  editable.

  Known limitation: the block editor's horizontal scroll is not yet synced
  with the pane's.

  ---------

- Resolve merge and rebase conflicts without leaving the review (#9) by @sassman in [#9](https://github.com/sassman/diffie-rs/pull/9)

  An interrupted merge or rebase now surfaces in diffie itself instead of
  forcing a switch to the terminal: a state strip, a Review | Conflicts
  center switch, and for each conflicted file a JetBrains-style three-pane
  resolver - Your changes, Result, Upstream changes.

- Add --version so an installed binary can say what it is (#13) by @sassman in [#13](https://github.com/sassman/diffie-rs/pull/13)

  The CLI had no way to report its version - with prebuilt binaries and a
  Homebrew tap out there, "which diffie am I running" had no answer short
  of reinstalling. `--version` / `-V` prints `diffie <version>` and exits
  before any window or git work; the help text mentions it.

  Verified by running the binary (`-V`, `--version`, `--help`); fmt and
  workspace clippy with `-D warnings` are clean.

- Add a PR picker so a pull request opens from the palette (#7) by @sassman in [#7](https://github.com/sassman/diffie-rs/pull/7)

  <img width="536" height="299" alt="image"
  src="https://github.com/user-attachments/assets/a6148c7a-36c9-4132-94e0-0d5e49eb79b9"
  />

  <img width="561" height="247" alt="image"
  src="https://github.com/user-attachments/assets/d9821361-dbfb-4a1d-9f5a-603902ae9779"
  />
 
  - "Open a pull request…" in the palette lists the repo's PRs (open
  first, drafts marked, merged/closed behind "Show merged and closed…",
  each row with state, author, age and checks verdict) and opens the pick
  in the current window, exactly as `--pr` would - no more leaving the app
  to switch reviews.
  - The pick may run the one sanctioned `git fetch` when the PR's commits
  are missing (`refs/pull/<n>/head` + base branch, explicit click only);
  the CLI still never fetches. Carve-out recorded in AGENTS.md and the
  design doc.
  - Bare `diffie` on a clean tree now reviews the branch going into the
  default branch (remotes' HEAD, else main, else master) instead of an
  empty window; the palette also stays reachable over empty/error states.
  - `--pr` resolution moved to core (`pr::open`) so CLI and picker share
  one flow; CLI error wording is byte-identical.
  - Per-review state gathered into one `PerReview` struct that `adopt`
  swaps wholesale - the compiler now enforces a complete reset on review
  switch (a field leak the code review caught motivated this).
  - Verified on screen on macOS against this repo's real PRs; core
  behaviours tested against throwaway repositories and a fake gh.

  ---------


### Miscellaneous Tasks

- Render conflicts virtualized so big files scroll smoothly (#17) by @sassman in [#17](https://github.com/sassman/diffie-rs/pull/17)

  Scrolling the conflicts view through a big file was slow, and its code
  was the one place in the app without syntax highlighting. Both are gone:

  - The three-pane resolver now draws only the rows on screen, so
  scrolling a large conflicted file feels like scrolling the diff.
  - All three panes are syntax highlighted, prepared in the background -
  the view never waits for it.
  - A file taller than the window scrolls inside its own frame; shorter
  files take exactly their height, and the view still reads top to bottom
  through all files.
  - Picks, hand edits, folds and the resolve-and-push flow are unchanged -
  the same state drives the new renderer, chosen after a side-by-side
  against the retained one in the Kit story.

  ---------

- Update url past RUSTSEC-2026-0592 so cargo deny passes (#18) by @sassman in [#18](https://github.com/sassman/diffie-rs/pull/18)

  The dependency gate fails on every branch: RUSTSEC-2026-0592 reports a
  stack
  overflow in `Url::origin()` on nested `blob:` URLs, present in `url
  2.5.8`.
  The crate arrives transitively under GPUI's http client, so no manifest
  in
  this repo asks for it.

  The lockfile now pins `url 2.5.9`, together with the `form_urlencoded
  1.2.3`
  that it requires. Manifests are untouched and the minimum supported Rust
  version is unaffected.

## [0.3.0] - 2026-11-18


### Documentation

- Add install note for Homebrew's Xcode preflight error


### Features

- Add symbol navigation so a name leads to its definition (#6) by @sassman in [#6](https://github.com/sassman/diffie-rs/pull/6)


### Miscellaneous Tasks

- Release prep v0.3.0


### Ci

- Update cargo-dist to 0.34.0

## [0.2.1] - 2026-11-18


### Miscellaneous Tasks

- Release prep v0.2.1


### Ci

- Fix mac arm64 release build by moving off the retired macos-14 runner

## [0.2.0] - 2026-11-17


### Bug Fixes

- Resolved threads still counted in tree, header and picker badges

  The cards fold away on a verdict, but the orange numbers kept ticking,
  nagging about finished work. Every count badge now shows open threads
  only, matching the scope bar's open-comments count.

- Stop long diff lines stretching comment cards in unified view

  The unwrapped unified strip is as wide as its longest line, and the
  annotation wrapper filled it. The Kit fork now pins line annotation
  cards to the viewport's width and offset, the same treatment the pinned
  file header gets; this bump picks that revision up. Verified on screen
  on a demo repository; split view is untouched.


### Documentation

- Settle how open comments outside every comparison surface and die

  A thread whose file is in no comparison counted as open but had no card,
  so no resolve and no archive - the count-click dead-ended after flipping
  the scope. Settled: synthetic snippet files behind the earlier-comments
  toggle, archive as the disposal.

- Update the review skill to offer --pr and cost fewer tokens

  - a branch with a pull request now gets both ways offered, --pr
    recommended: its window publishes comments to the PR and approves it
  - the skill loads at roughly half the size; what `diffie --prompt`
    shows anyway is no longer spelled out
  - a failed launch keeps its message, so the `git fetch` a PR commit
    needs is not lost to /dev/null
  - the upstream example says origin/main, not the author's own remote name
  - the README says how to install binary and skill, and how to link the
    skill from a checkout so it follows `git pull`


### Features

- Surface open comments no comparison can show (#5) by @sassman in [#5](https://github.com/sassman/diffie-rs/pull/5)

  - "n open comments" counted threads whose file is in no comparison,
  while the click dead-ended and the only disposal was hand-editing the
  review TOML
  - such threads now render as synthetic snippet files (stored snippet as
  addition rows), behind the earlier-comments toggle, with the full
  out-of-scope action row - archive is the way out
  - the count click and `n` land on them by clearing the toggle; the
  label, reviewed progress and file tree treat the entries as what they
  are: not part of the changeset
  - design decision recorded in docs/design-decisions.md;
  toggle/jump/label flows verified on screen, the archive click path only
  compiled

  ---------

- Add a command palette so actions are reachable without the mouse (#4) by @sassman in [#4](https://github.com/sassman/diffie-rs/pull/4)

  ## Why

  Actions like approving a pull request sit behind menus. A palette on
  Cmd/Ctrl+P makes them reachable from the keyboard and gives new commands
  one place to join.

  ## What changed

  - Cmd/Ctrl+P (also View > Command palette) opens the Kit's `Command` in
  a dialog.
  - Commands: Reload, split or unified, and in a `--pr` review Approve
  with / without comments, greyed by the same `can_approve` check the
  title-bar menu now uses.
  - Rows show their shortcut; keywords widen the search ("lgtm", "split").
  - Focus returns to where it was on close; a reopened palette starts on
  the first row.
  - Gruvbox `accent.background` is one step lighter: it equalled the
  popover colour, hiding the highlighted row.
  - `docs/design-decisions.md` records Cmd/Ctrl+P (was Cmd/Ctrl+K) and the
  palette rules; `docs/HANDOFF.md` is updated.

  ## Verified

  - On macOS by screenshot: open, key hints, keyword search, arrow keys,
  Enter, focus return after Enter and Escape.
  - Not seen: the approval rows and an approval going out (no `--pr`
  review was run); Linux and Windows.
  - `just ci-check` is clean.


### Miscellaneous Tasks

- Release prep v0.2.0

- Keep local superpowers notes out of the repo

## [0.1.0] - 2026-11-17


### Bug Fixes

- Let r tick the first open file before any navigation

  On a fresh load current_file was empty, so r on the opening screen did
  nothing until the reader jumped somewhere. The first expanded, unticked
  file - the page the view opens on - is now current; the collapsed
  headers that can lead the list are not being read and never soak up
  the first r.

- Let r tick the file the change keys' mark landed in

  The change keys move the focus mark inside the Kit, but r acts on
  current_file, which only selection, file stepping, comment jumps and
  search hits updated - after ]/[ it ticked the file the reader had left,
  or nothing.

- Keep the warning triangle out of the files tree

  The changed-since triangle made tree rows noisy, and the file header
  already carries the "changed since your review" note. Tree rows stay
  quiet; on-demand detail lives in the header.

- Align picker rows, catch Quit globally and use bar change marks

  Four small fixes gathered from review sessions: the picker checkbox
  rode 2px high, group headings only toggled on their checkbox, Cmd+Q
  died when focus sat in an overlay, and the diff's +/- signs give way
  to the Kit's bar indicator.

- Stop racing background work from losing review edits

  A reaction, tick or comment landing while a reload was in flight was
  wiped from memory and then deleted on disk by the next save. The
  reviewer's own file is now generation-stamped, a reload that lost the
  race keeps the live version, and saves go through a single writer so
  disk order equals mutation order. A stale blame can no longer label
  the wrong draft, side-task failures show a status-bar notice instead
  of replacing a working diff, and search scans left the UI thread.

  The file header rework rides in the same file: the touched-by note
  sits behind an info icon, and a removed file starts collapsed, names
  itself in the danger color and dates its deletion on the D badge.
  Duplicated toggle, side-mapping and theme-palette logic collapsed
  into single helpers along the way.

- Keep revisions out of git's option parsing

  A commit id read from a colleague's review file reaches git verbatim,
  so an option-shaped value could act as an option instead of failing as
  a revision. Every call now passes --end-of-options before revisions -
  except blame, which acts on option-shaped revisions even behind that
  guard (seen on git 2.54), so it refuses dash-led revisions outright.

  Also in this file: a ticked file whose only change since the tick is
  whitespace no longer resurfaces as changed with branch-level counts
  under ignore-whitespace, and the scratch-object environment that keeps
  the reviewed repository untouched now lives in one place instead of
  two. Regression tests cover both fixes plus the previously untested
  every-difference mode, missing merge base, and rename tracking.

- --prompt refuses to guess between several reviews

  The latest-written pick could hand out another review's comments.
  Without a name only a sole review prints; several are listed by name
  and refused.

- Drop the sticky floating comment button for the context menu

  The + pinned at the drag release stuck around through clicks and
  keypresses. The context menu's Comment entry and `c` take over, acting
  on the same payload snapshot.

- Search jumps landed under the pinned header bar

- Reveal the fold hiding a search or comment jump target

- Moved detection pairs whole runs, a partial match is an edit

- Search hits drowned in the diff line fills

- A stray r keypress must not clear the reviewed tick

- Stop marking uncommitted-review comments as other revision

  An uncommitted review has no in-scope commits, so every fresh comment
  fell to the branch-tip fallback and dimmed to "other revision" at
  once - and a reload dropped it from view entirely. The working tree
  is exactly the revision under review there, so its comments are
  current: both the add path and place_all now say so.

- Quit when the last window closes

  macOS keeps a windowless process alive, but a review tool with no way
  to reopen a window is just a stuck process.

- Drop the current-file bar over the diff

  Each file's own header already names it; a second line repeating the
  selected path on top of the content carried no information.

- Sort the diff into the file tree's order

  The panel following the patch's path-sorted order kept the two columns
  in step but read wrong: a tree puts folders on top and the root's files
  at the bottom. Now both lists are resorted into that classic tree order
  at load, so the tree look wins and the diff walks with it.

- Keep the folder tree, ordered like the diff

  The flat list took the owner's metaphor literally. The tree look stays;
  it is built in one pass over the patch order, opening a folder row when
  the chain changes, instead of sorting folders ahead of files.

- List files in the diff's order

  The folder tree sorted the panel one way and the patch another, so the
  top file in the panel was not the top file in the diff. The panel is now
  a flat list in the patch's own order, the folder muted before the name.

- Stop the comment button from pinning on empty selections

  A double click reports a selection without real text, which pinned the
  floating + at arbitrary spots. Now only a selection worth quoting pins
  it, and line comments start from the diff's own + beside the hovered
  line number (the Kit button, without its permanent marker lane).

- A second press on the active layout segment kept flipping

  The Kit's single toggle group clears itself when the checked segment
  is clicked again; Split/Unified is an either-or choice, so the
  clearing click now keeps the current mode.

- Keep title bar buttons from minimizing the window

  Two quick clicks on a control bubbled to the title bar as a double
  click, which runs the macOS title bar action. The control clusters now
  swallow their clicks; the empty strip keeps the native double click.


### Documentation

- Small rewording

- The app crate and binary are named diffie

  The rename had landed while the docs, justfile and the naming decision
  still said review-app; `just run` was broken by it.


### Features

- Add pull request actions behind a forge trait (#2) by @sassman in [#2](https://github.com/sassman/diffie-rs/pull/2)

  - A `--pr` review is connected to its pull request; a title-bar icon
  opens it, publishes comments, and approves with or without them.
  - The code host sits behind a `Forge` trait, so nothing outside
  `github.rs` names GitHub.
  - Published comments keep their forge id and URL in the reviewer's own
  file: never posted twice, and each card links to its comment.
  - One review per publish, so one notification; a refused line lands on
  the file, a refused path stays out without blocking the rest.
  - Shows the pull request's state, review decision and CI, with "Open
  latest CI run".
  - Reactions map to GitHub's nearest emoji.
  - Not yet run against a real pull request or on screen; tested against a
  fake forge and a stand-in gh.

  ---------

- Update other-revision cards to keep their actions

  Being pinned to another revision is no reason a comment cannot be
  addressed: react, resolve, reply, copy and archive all work there now.
  Only edit and delete render disabled, with the tooltip saying why -
  the code the comment was written against is not on screen. Before
  this the whole actions row was hidden.

- Fold resolved threads behind a quiet line marker

  A verdict should take the thread out of the way: the card stays a
  three-second grace so the click is seen landing, fades, and folds into
  a checked comment bubble in the gutter lane - faint until the pointer
  is on its line, a click away from showing the cards again for the
  session. Nothing is persisted, so a restart folds every resolved
  thread. The n/p walk now skips resolved comments for the same reason:
  it is a tool for working through what is open, and done is done. The
  context menu gains Comment line, so a line whose threads folded can
  start a fresh one without a selection.

- Update the comment actions to icons with tooltips

  Five labels read like a sentence. Resolve keeps its word as the row's
  one verdict; pencil, clipboard, archive box and trash carry the rest,
  each named by its tooltip.

- Add jump back and forward to undo an accidental navigation

  Cmd/Ctrl+[ returns to the page the last jump left - its top row
  restored exactly by the Kit's new scroll_to_top_line - and Cmd/Ctrl+]
  retraces the steps; a fresh jump clears the forward trail, as in a
  browser. Plain scrolling pushes nothing, so the spot being read before
  an accidental n or ] is what comes back. Carries the Kit pin with
  scroll_to_top_line.

- Add an Archive action so finished threads stop making noise

  Archiving moves the whole thread - the comment plus the owner's own
  reactions and replies - into archive/<author>.toml beside the live
  review file, which nothing reads back: final, no restore. The archive/
  folder keeps the record out of colleague discovery, and the archive
  write lands before the live file forgets the comment, so a failed
  write never loses the thread.

- Update jump landings to center the mark and spotlight the comment

  The Kit pin moves to 1cccf3c4: change keys and scroll_to_line center
  the reached group in the viewport instead of tucking it under the top
  edge, and n/p ride on scroll_to_line, so comment jumps center the same
  way for free. The landed comment was still easy to lose among its
  neighbours, so while the focus mark stays on the jumped-to line its
  card carries a 2px primary border; a change-key press replaces the
  mark and the card falls back in line.

- Update the file header to hide comment breakdown on hover

- Update reload to pin the base and take in new commits

  Cmd+R re-resolved the typed target, so `diffie HEAD~1` drifted with every
  new commit and a branch target swallowed exactly the commits a reload
  should add. The target is now pinned to its startup commit while the head
  side keeps moving, and an all-picked custom scope re-picks the fresh
  commit list; hand-picked subsets stay untouched.

- Add the application menu bar

  GPUI installs no default bar, so an app without set_menus has an
  empty one. Letter-bound actions sit behind unbound menu-only wrappers
  handled by the root: a bare-letter NSMenuItem key equivalent would
  swallow the key while the reviewer types a comment. Edit rides the
  native selectors via OsAction, About is the standard AppKit panel
  with the icon passed explicitly because an unbundled binary shows a
  generic folder otherwise. HANDOFF covers this and the icon work.

- Show the brand mark as window and Dock icon

  GPUI reads WindowOptions::icon on X11 alone and never touches the
  macOS app icon, so the Dock gets a runtime setApplicationIconImage:
  call - the dev binary has no bundle to carry an .icns. The image
  crate is pinned to the version gpui already carries so the RgbaImage
  types unify; the objc2 crates ride in at the versions gpui-pre-macos
  locked. Wayland waits for a .desktop entry, Windows for an embedded
  .ico, both packaging-time.

- Add the eagle brand mark

  The reviewer's gaze on the README, and a 1024 px master from which
  packaging-time icons (.icns, .ico) get generated rather than stored.

- Add --pr to review a GitHub pull request by number or URL

  gh names the branches, but the review pins the PR's exact commit ids:
  branch names go stale locally and vanish on merge, while headRefOid and
  baseRefOid reproduce what GitHub's own Files-changed view shows, merged
  or open. The merge commit's first parent was rejected as the merged
  target: a base rebuilt under the PR drags foreign commits into the
  picker. Diffie never fetches; a missing object names the fetch to run.

- Comments follow rewritten code and the review talks back

  A second review round used to lose its first: blame missed rewritten
  lines, so addressed comments vanished while still counting open, and
  an answer to a question had nowhere to live. A comment whose code
  changed now follows the rewrite to the replacement, tagged "code
  changed" with its stored snippet - never "addressed", judging stays
  human. A ticked file with open comments stays visible in New for me,
  and the open-comments count and n/p walk every comment, clearing
  whatever hides a stop and stopping at the ends.

  Comments thread: replies live in the replier's own file like
  reactions; diffie --prompt prints each comment's id and diffie
  --reply answers headless as "Claude", optionally naming the agent
  conversation behind a robot badge that hands back `claude --resume`.
  In the app a thread invites the next word with a Respond box and an
  explicit Resolve button - the Done reaction with a door handle on it -
  and resolving changes nothing but the reaction. Quoted snippets follow
  the wrap toggle and scroll on their own past the Diff's wheel mask.

- Drop the --source/--target flags, revisions are the one spelling

  A superseded second form for the same comparison. The prompt mode
  follows: the review to print is a positional name, not --source.

- Read the review back with diffie --prompt, not a shipped script

  The skill needs diffie installed anyway, and its bundled python reader
  duplicated the app's prompt rendering - a drift waiting to happen. The
  rendering stays in the core (`review::prompt`), headless behind
  `--prompt`/`--source`/`--all`, and gains author names when reviewers
  differ and a [resolved] mark for included closed threads.

- Add the diffie-review agent skill to the repository

  The user-local skill becomes a vendored copy anyone can install
  (npx skills add, or plain cp). Its launch table now reads revisions in
  the merge direction and mentions the single-remote fallback, matching
  the CLI change.

- Highlight the matched string inside a search-hit line

- Read positional revisions in the merge direction

  `diffie x..main` reviews x going into main; reading like git diff kept
  surprising. A revision unknown locally resolves through the remotes
  when exactly one has it, otherwise the CLI fails before a window opens.

- Add a context menu with Copy and Comment on the selection

- Sticky file header while the file's content scrolls

  The implementation lives in the Kit fork's sticky-file-headers branch,
  stacked on folded-ranges; the app only moves the pin there.

- Add uncommitted changes as a pickable commit-picker layer

- Add changeset search with an all-commits extension

  Finding every place the changeset touches a name meant eyeballing the
  whole diff. `/` opens a search bar seeded from the text selection;
  smartcase matches over the scoped patch tint their lines and
  enter/shift-enter walk them. "All commits" extends the search over the
  whole branch in the background, and stepping onto a hit the scoped
  view does not hold switches the scope to Whole branch and lands on it
  after the reload - an explicit jump may change the scope, per-file
  state never does.

- Add an open-comments counter and n/N jumps

  "Am I done?" was answered by rescrolling the whole review. The scope
  bar now counts open comments in the comment accent and flips to
  "comments handled" when every thread carries a resolving reaction;
  n and N walk the open comments in reading order, revealing collapsed
  files on landing. The walk skips comments the other-revisions toggle
  hides, because a jump must land on something visible.

- Fold verbatim-moved blocks behind labeled rows

  A moved block reads as a removal plus an addition, so reviewers study
  code that only changed address. Both ends now collapse to one row -
  "moved to b.rs:3-8" where the block left, "moved from a.rs:3-8" where
  it landed - and a click reveals the lines when the move itself needs a
  look. Rendering rides the fork's new DiffFold rows, so the Kit patch
  moves to the folded-ranges branch (stacked on the earlier fork work).

- Detect blocks a patch moves verbatim

  A moved block reads as a removal plus an addition, so reviewers study
  code that only changed address. The detector pairs runs of removed
  lines with identical runs of added lines across the whole patch,
  exact-match only (an indentation change is an edit worth seeing) and
  above git's --color-moved bar of 20 alphanumeric characters, so lone
  braces cannot pair up. The UI will fold such blocks behind a label.

- Add a hide-whitespace toggle to the title bar

  Re-indents and formatter runs bury the lines a reviewer actually has
  to read. The pilcrow button reloads the diff with --ignore-all-space;
  a file whose changes are all whitespace drops out of the view and the
  reviewed count until the toggle goes off. The file list for scopes and
  blob maps stays complete, so ticks and scopes are unaffected.

- Update the prompt header to the compiler-style path:line form

  "path (line 13, as of commit b0fc4ba)" said in prose what
  "path:13 at b0fc4ba" says in the location syntax every tool and
  agent already parses.

- Replace the other-revisions button with an outdated comments switch

  The labelled button spelled its state out ("...: on" / "...: off") and
  read as a mode choice. Showing comments from other revisions is an
  overlay on the view, so the Kit Switch carries the state in the knob
  and the label shrinks to "Outdated comments".

- Fold folders in the file panel

  A folder row now carries an open or closed folder icon and a click
  collapses its subtree in the panel; the first collapsed ancestor hides
  everything beneath it. Panel only - the diff keeps showing every file.

- Split panels scroll their long lines separately

  Split wrapped as an interim because the Kit scrolled both columns as
  one strip. The fork branch split-panel-scroll makes each panel half
  the viewport with its own offset, so the wrap toggle now only wraps
  and split scrolls per panel; gutters stay put while the code shifts.

- Read the comparison like git diff

  - Positional revisions borrow git's muscle memory: none is the
    uncommitted review, one diffs the working tree against it, two
    (or A..B) review the second going into the first.
  - -C <path> picks the project, so a bare word is always a revision
    and a folder named like a branch cannot collide; a path-looking
    directory argument errors with a -C hint.
  - The caption says "everything the working tree adds" when the target
    is not the checked-out branch, where "uncommitted" would understate
    the diff.

- Add uncommitted review as the plain-open default

  - Opening a folder with neither --source nor --target now reviews the
    working tree's uncommitted changes going into the checked-out branch,
    the review one most often wants before committing.
  - Untracked files count as uncommitted: the diff runs against a scratch
    index with intent-to-add entries, so the real index is never touched.
  - Reviewed ticks hash the file on disk instead of a tree, so ticking and
    New for me behave as everywhere else; deletions tick blobless as usual.
  - Uncommitted lines exist in no commit, so the patch's new side is
    Synthetic and comments cannot name the writing commit there.
  - The swap button hides in this mode; the working tree cannot be a
    target.

- Add commenting, reviewed ticks, themes and fast large loads

  - Comments attach to the commit that wrote the line; a selection stays
    visibly marked after posting and bodies render Markdown, so a thread
    still reads like the code it discusses.
  - A reviewed tick stores an optional content id, so a deleted file can
    be ticked off like any other.
  - `r` collapses the file and moves the marker without scrolling, to
    avoid jumping around while working down the list.
  - One `ls-tree` pass replaces a subprocess per file and the file panel
    is virtualized, so a several-thousand-file commit loads in seconds
    instead of minutes.
  - Unified diffs scroll right by default with a wrap toggle; split wraps
    until gpui-kit grows per-panel horizontal scrolling.
  - Title bar names project, worktree and branches; commit picker rows
    lead with the title; themes and bundled fonts ship with the app.


### Miscellaneous Tasks

- Add a changelog for first release v0.1.0

- Update the Kit pin so change navigation stops at the ends

  The fork's change keys no longer wrap past the terminal group, matching
  the comment walk the app already clamps.

- Update the Kit pin for the louder change-navigation mark

  The owner found the mark too subtle live. The fork widens the edge bar
  to 3px, raises the row wash to 0.14 primary and tints the marked rows'
  gutter cells so the landing reads at a glance.

- Let navigation mark where it lands and guide within the page

  The change and comment keys scrolled with nothing pointing at the
  target - under the pinned header for changes - and after paging away
  they yanked back to wherever the walk had stopped, which read as
  dizzying. The reached stop now carries the Kit fork's focus marker and
  is the anchor while visible; scrolled off the page, the walk re-anchors
  at the viewport. Kit pin moves to f9e19fbc for the marker and the
  anchored stepping.

- Move the Kit pin to the rebased fork branches

  Upstream merged the bulk-collapse PR (longbridge/gpui-kit#3935), so the
  fork stack rebased onto upstream main; the lock follows the rewritten
  folded-ranges head. The pin stays =0.9.1 - upstream has not released
  since - and the patch now carries three commits instead of four.

- Let the diff follow folder folds in the file panel

  Shutting a folder only tidied the tree while the main view kept every
  file expanded, so the two walked out of step. A shut folder now
  collapses its files in the diff in one rebuild, and reopening frees
  only the files not still under another shut folder, so nested folds
  survive the round trip.

- Add the just ci-check gate

  One command now runs the whole sweep: fmt, clippy -D warnings, cargo
  deny, cargo shear, doc build and all tests including doc tests. The
  deny policy allows permissive licenses only, flags unmaintained crates
  only when they are direct dependencies (GPUI's snapshot tree is not
  ours to fix), and sanctions the one git source, the owner's Kit fork.
  Shear's first catch, the unused anyhow dependency, is dropped.

- Pull the pinned file headers into the build


### Performance

- Collapse and expand all files in one rebuild

  Collapse all looped set_file_collapsed, and every call rebuilt the
  whole row model: minutes on a several-thousand-file review. The load's
  reviewed/generated collapse had the same loop. Both now use the fork's
  DiffState::set_files_collapsed (one rebuild), wired via patch.crates-io
  on the owner's gpui-kit fork until upstream takes the PR.


### Refactor

- Let thiserror carry the error boilerplate

  Two error enums hand-rolled Display and Error while the crate already
  depends on thiserror; the derive keeps the exact wording with far less
  to drift. Alongside: unused helpers removed, the oid newtype's field
  made private so the hex invariant is enforceable and short() cannot
  panic, and reply matching no longer clones whole review files.

- Walk unified diffs in one place

  Search and moved-code detection each carried their own copy of the
  patch-walking state machine, down to the comments; a drifted copy was
  only a matter of time, and both shared a latent panic on a malformed
  hunk header. One crate-private walker now emits per-line events and
  both consume it.

- Route diagnostics through tracing

  Ad-hoc eprintln probes and a /tmp file writer for the selection flow
  served one debugging session each and leaked into every run. The app
  now installs a tracing-subscriber fmt layer filtered by RUST_LOG
  (default diffie=warn), the selection flow logs at trace level, and the
  load pipeline at debug. CLI usage and error texts stay plain prints:
  they are the interface, not diagnostics.

- Finish the rename to diffie and diffie-core

  The owner renamed the crates; this carries the imports, docs and the
  naming decision along.


### Styling

- Split and unified as icons in the segmented control

- The outdated comments switch becomes an earlier comments toggle

  "Outdated" judges relevance, while the comments are only pinned to
  another revision. An icon toggle like wrap and hide-whitespace, the
  dashed bubble the diff already draws them with, named in the tooltip.

- Slightly larger file tree text

- More air between indent guides and file names

- Add indent guides to the file tree

  Nested rows floated in space once a tree grew a few levels deep; a
  faint vertical line per ancestor level, as Zed draws them, lets the
  eye walk a folder's contents without re-reading indentation. Absolute
  segments per 22px row keep the virtualized list layout untouched and
  stack into continuous lines.

- Make changed-since-your-review impossible to miss

  The note sat in the same muted grey as ordinary metadata and the tree
  row showed nothing at all - a vanished tick is invisible unless the
  reviewer remembers it was there. The note now renders in the warning
  amber with medium weight, and the tree row carries a small amber
  triangle, mirroring how reviewed files carry their check.

- Clippy

- Square the floating comment button

  The circle looked foreign next to the Kit's square-ish add-annotation
  look the owner liked; back to theme radius at control height.


### Testing

- Pin that one revision reads like git diff

  A report said `diffie HEAD~1` leaves out the commits since the revision
  or the uncommitted layer. The backend provably includes both; this pins
  it so the single-revision promise in the usage text cannot rot silently.


### Ci

- Add checks for main and PRs, and a tag-driven release (#3) by @sassman in [#3](https://github.com/sassman/diffie-rs/pull/3)

  ## Why

  Nothing checks `main` or a PR today, and a release is manual. This makes
  the gate automatic and turns a pushed `v*` tag into the whole release,
  as on amoxide.

  ## What changed

  - **CI** (`build.yml`): pushes to `main`, PRs and merge groups. Linux
  runs `just ci-check`; macOS and Windows run clippy and the tests.
  Docs-only changes are skipped.
  - **Release** (`release.yml`, `dist-workspace.toml`): cargo-dist 0.32
  builds macOS (arm, Intel), Linux x86_64 and Windows x86_64, creates the
  GitHub Release and commits the formula to `sassman/homebrew-tap`.
  - **Changelog**: git-cliff (`cliff.toml`), not release-plz - the tag is
  set by hand and nothing goes to a registry. `just release-prepare
  <version>` bumps the version and rewrites `CHANGELOG.md`.
  - **No crates.io publish.** The README's new Install section offers
  `brew install sassman/tap/diffie` and `cargo install --locked --git`.
  - **README header**: centred title, tagline and badges.

  ## Before the first tag

  - [ ] Add the `BOT_APP_ID` and `BOT_PRIVATE_KEY` secrets (the tap push
  needs them)
  - [ ] Windows was never built; this PR's run is the first evidence
  - [ ] The repo is private: brew, `cargo install --git` and the release
  badge only work for people with access

  ## Verified

  - Locally: `actionlint` (only shellcheck notes in dist's generated
  shell), `dist plan`, `cargo deny check`, `cargo shear`, `cargo fmt
  --check`, and a dry run of `release-prepare`.
  - Not verified: the full `just ci-check` in this branch, and any run on
  GitHub before this PR.

  ---------

