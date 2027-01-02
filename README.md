<p align="center">
  <img src="assets/logo.svg" width="160" alt="diffie logo: an eagle's eye">
</p>

<h1 align="center">diffie</h1>

<p align="center">
  Read the change yourself. Comment on lines, let your agent answer, decide what is done.
</p>

<p align="center">
  <a href="https://github.com/sassman/diffie-rs/actions/workflows/build.yml"><img src="https://github.com/sassman/diffie-rs/actions/workflows/build.yml/badge.svg" alt="Build status"></a>
  <a href="https://github.com/sassman/diffie-rs/releases/latest"><img src="https://img.shields.io/github/v/release/sassman/diffie-rs?label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-informational" alt="Platforms: macOS, Linux, Windows">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI%20Kit-orange" alt="Built with Rust and GPUI Kit">
</p>

A native desktop app for reviewing git changes across several commits or a
whole branch, with comments on lines and selections. Rust and GPUI Kit, for
macOS, Windows and Linux.

diffie is for engineers who stay accountable for the code they merge, whoever
or whatever wrote it. As changesets grow, it keeps them readable, so the call
on whether a change meets your standards and fits your architecture stays
yours.

A GitHub PR needs the code pushed first, costs your agent tokens fetching
comments through the API, and its replies would land under your own account.
diffie reviews earlier, while changes are still cheap to rework, and your
agent reads and answers a local file directly.

<p align="center">
  <img src="docs/screenshots/comment-resolve.gif" alt="diffie reviewing a pull request: a comment on a line, the agent's answer appearing in the thread under a robot badge, and the thread folding away once resolved">
</p>

## Features

- You decide: your agent can reply in a thread or fix the code, but never
  resolve a comment
- Comment on a line or selection; your agent reads it back and answers, right
  in the thread, no tool switch
- Review a whole branch, a commit range, or uncommitted changes
- Pick and skip commits in the range, gaps allowed
- Comments anchor to the commit that wrote the line and survive rebases
- Mark files reviewed; "New for me" shows only what changed since
- Reviews are TOML files under `.git/review/`, the repository is never touched
- Load GitHub PRs, publish comments, approve - only on your click
- Cmd/Ctrl-click a name to jump to its definition
- A changed image shows before and after, side by side in split or in one frame with a draggable divider in unified; zoom and move in that frame, and a heat map spots where the pixels differ
- A changed Markdown file opens as a rendered page in place of its diff
- Keyboard-driven, with search across all commits and a command palette
- Native Rust/GPUI, macOS, Linux, Windows

## Install

With Homebrew, on macOS and Linux:

```sh
brew install sassman/tap/diffie
```

> [!NOTE]
> On a new macOS with last year's Xcode still installed, Homebrew refuses
> with `Error: Your Xcode (...) is too outdated.` The formula only copies a
> prebuilt binary, but Homebrew checks the developer tools for any formula
> without a bottle. Either update (or delete) Xcode, or skip Homebrew and
> use the installer script, which needs no developer tools:
>
> ```sh
> curl --proto '=https' --tlsv1.2 -LsSf https://github.com/sassman/diffie-rs/releases/latest/download/diffie-installer.sh | sh
> ```

Or build it from source with a recent stable Rust; the first build compiles
GPUI and takes several minutes (Linux needs the packages listed below):

```sh
cargo install --locked --git https://github.com/sassman/diffie-rs diffie
```

Prebuilt binaries for macOS, Linux and Windows are attached to every
[release](https://github.com/sassman/diffie-rs/releases).

## Build and run

Requires a recent stable Rust (edition 2024) and `git` on the PATH.

```sh
cargo test -p diffie-core
cargo run -p diffie -- -C /path/to/repository main
```

The first build compiles GPUI and takes several minutes.

`diffie` reads like `git diff`: no revision reviews the uncommitted changes
going into the checked-out branch, one revision reviews everything the
working tree adds going into it, two revisions (or `A..B`) review the second
going into the first. `-C <path>` picks the project (default: the current
directory).

### Linux packages

Tested on Ubuntu 24.04:

```sh
sudo apt install -y gcc g++ clang libfontconfig-dev libwayland-dev \
  libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev \
  libvulkan1
```

A Vulkan driver is needed to open the window. Without a GPU, Mesa's software
driver works (`mesa-vulkan-drivers`).

## Where reviews are stored

`<repository>/.git/review/<branch>/<your name>.toml`. Nothing else in the
repository is written. To see a colleague's review, put their file in the same
folder.

## Agent skill

`skills/diffie-review/` lets a coding agent (Claude Code and compatible) run
the review loop with you: it opens the right comparison (or `--pr <number>`
when the branch has a pull request), reads your comments back through
`diffie --prompt` and answers each one through `diffie --reply`.

The skill calls `diffie`, so put the binary on the PATH first, then add the
skill:

```sh
cargo install --path crates/app
npx skills add sassman/diffie-rs
```

Working from a checkout, link it instead so `git pull` updates it:

```sh
ln -s "$PWD/skills/diffie-review" ~/.claude/skills/diffie-review
```

The agent does a first pass and answers your comments; judging stays with you.
Then tell the agent "Let me review", and "address the findings" once you are
done commenting.

## Development

diffie is designed and built in the open. Start with:

- `docs/HANDOFF.md`: what exists, what was verified, what is next.
- `docs/design-decisions.md`: how the app is meant to behave.
- `docs/mockup/main-screen.html`: the visual reference (open in a browser).
- `AGENTS.md`: rules for agents working here.

```text
crates/core     diffie-core: repository access, diffs, the review file. No UI.
crates/symbols  diffie-symbols: where a name is defined, from syntax. No UI.
crates/app      diffie: the GPUI Kit window and binary.
docs/           design decisions, handoff, mockup
```

## License

MIT - see [LICENSE](LICENSE).
