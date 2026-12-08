-   [Agent Guide](#agent-guide)
    -   [Commits](#commits)
    -   [Branches](#branches)
    -   [Pull requests](#pull-requests)
    -   [Running tasks](#running-tasks)
    -   [Releases and deploys](#releases-and-deploys)
-   [Fun](#fun)
    -   [awesome](#awesome)
    -   [env:test](#envtest)
-   [Build](#build)
    -   [build](#build)
    -   [watch](#watch)
-   [Development](#development)
    -   [fsr](#fsr)
    -   [start](#start)
-   [Release](#release)
    -   [release](#release)
    -   [release:tag](#releasetag)
    -   [self-update](#self-update)
-   [Testing](#testing)
    -   [test](#test)
    -   [test:watch](#testwatch)
-   [Website](#website)
    -   [website:deploy](#websitedeploy)
    <!-- end toc -->

# Agent Guide

Rules for AI coding agents (Claude Code, Codex, Grok, Gemini, Cursor…) working in this repo; `fsr agents install` points them here. Every other section of this file is a group of runnable tasks.

## Commits

Use Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`…) with a short imperative subject. Commit only when the user asks: stage the files you changed by name with `git add` and write the message yourself. Before committing, run `cargo fmt`, `cargo clippy` and `fsr run test`; every change to `src/` needs a test. Add each user-facing change as a line under `## [Unreleased]` in `CHANGELOG.md`.

## Branches

Never commit directly to `Development`. Start every new feature or fix on its own branch off `Development`, named `feat/<topic>` or `fix/<topic>`.

## Pull requests

Open a pull request into `Development` when a branch is ready, and never merge it yourself. Use `gh pr create --base Development --fill`.

## Running tasks

Run tasks with `fsr run <task>` instead of retyping their commands. When the user asks to:

-   start the app: `fsr run start`
-   run the tests: `fsr run test`
-   build: `fsr run build`
-   release: `fsr run release` (patch) or `fsr run release:tag` (minor), only when asked
-   deploy the website (fscr.one): `fsr run website:deploy`, only when asked

## Releases and deploys

Only when the user explicitly asks, from a clean `Development` after the PR is merged. Both release tasks run `scripts/release.sh`: it bumps the version, dates the `[Unreleased]` notes in `CHANGELOG.md` as that version, then commits, tags and pushes. The tag runs GitHub Actions, which tests, builds, publishes the GitHub Release and publishes to npm. Confirm the version bump first.

The website is deployed separately: a release does not update fscr.one. `website:deploy` publishes whatever is in `website/` right now, so run it from a clean, up-to-date `Development` too. Setup is in `website/README.md`.

# Fun

## awesome

```bash
echo "Start Awesome:"
sleep 2
echo "End Awesome"
```

## env:test

```javascript
console.log(`The process.env.NODE_ENV is ${process.env.NODE_ENV}`);
```

# Build

Everything needed to compile the Rust binary — from a full clean rebuild to incremental compilation and file watching.

## build

Compiles the release binary to `target/release/fsr`. Run this after pulling changes or before shipping a binary locally.

```bash
cargo build --release
```

## watch

Starts `cargo watch` so every change to `src/` is recompiled and the debug binary is rebuilt automatically. Requires `cargo install cargo-watch`.

```bash
cargo watch -c -x "build --quiet"
```

# Development

Run and explore the CLI during day-to-day development.

## fsr

Launches the debug binary directly. Use after a `cargo build` to smoke-test the CLI or to open the interactive task picker.

```bash
./target/debug/fsr
```

## start

Compiles the debug binary and immediately launches the interactive CLI. The safe all-in-one command for starting a fresh development session.

```bash
cargo run
```

# Release

Scripts for cutting and publishing new versions of the binary.

## release

Bumps the version in `Cargo.toml`, `Cargo.lock`, and `package.json`, turns the `## [Unreleased]` notes in `CHANGELOG.md` into `## [X.Y.Z] - <date>`, then commits, tags `vX.Y.Z` and pushes. No local tests or builds: the tag triggers `.github/workflows/release-rust.yml`, which tests, builds every platform, publishes the GitHub Release and publishes to npm.

```bash
sh scripts/release.sh patch
```

## release:tag

Alias for `release` — same as above, spelled for muscle memory.

```bash
sh scripts/release.sh minor
```

## self-update

Checks GitHub Releases for a newer fsr binary for the current OS and CPU. The
download is SHA-256 verified before it replaces the installed binary. Add
`--yes` to skip the confirmation prompt in automation.

```bash
fsr self-update
```

# Testing

All Cargo-based test commands, from a single CI pass to targeted test modules.

## test

Runs the full test suite once (unit + integration + UI snapshots). Exits with a non-zero code on failure, making it safe for CI pipelines.

```bash
cargo test
```

## test:watch

Starts the test runner in watch mode — re-runs only the affected tests on every file save. Requires `cargo install cargo-watch`.

```bash
cargo watch -c -x test
```

# Website

The landing page at https://fscr.one, hosted on Firebase (project `fscr-4a87c`, site `fscr`).

## website:deploy

Installs the site's packages, builds it into `website/dist/` and publishes it to fscr.one. Stops at the first failing step. Needs a one-time Firebase login: see `website/README.md`.

```bash
cd website &&
yarn install --frozen-lockfile &&
yarn build &&
firebase deploy --only hosting
```

## find-scripts-in-fscripts

you can find all scripts in fscripts.md

```bash
echo "fscripts.md"
```
