# fsr growth plan: what to do to get popular, and what to fix or add

Date: 2026-11-30. Based on fsr 7.7.4 and the unreleased `Development` code.

This plan merges seven audits: Rust engineering, QA, code review, product marketing, content and SEO, community, and growth analytics. Every audit was read-only. Nothing was changed, posted or published.

Effort is S (small), M (medium) or L (large). Impact is H (high), M (medium) or L (low).

- [Summary](#summary)
- [1. Fix before any launch](#1-fix-before-any-launch)
- [2. Bugs and rough edges](#2-bugs-and-rough-edges)
- [3. Features to add](#3-features-to-add)
- [4. Easier install](#4-easier-install)
- [5. Message and brand](#5-message-and-brand)
- [6. Docs, website and SEO](#6-docs-website-and-seo)
- [7. GitHub repo readiness](#7-github-repo-readiness)
- [8. Launch plan](#8-launch-plan)
- [9. Numbers and goals](#9-numbers-and-goals)
- [10. Money](#10-money)
- [11. Not checked](#11-not-checked)

## Summary

fsr is not ready to launch yet. The order is:

1. Fix the trust and first-run problems (sections 1 and 2).
2. Add the features every rival has, starting with task arguments (section 3).
3. Release `fsr agents`. It is the news, and the one thing rivals do not lead with.
4. Fix the message, the docs and the repo page (sections 5 to 7).
5. Launch over 4 weeks with zero spend (section 8).
6. Measure installs from day one (section 9).

A fair goal is 100 GitHub stars in 90 days and 300 in 180. The closest rivals, `mask` and `xc`, have about 1,500 stars after years. One launch will not produce 1,000 stars.

Where fsr stands today: 2 stars, 1 fork, 18 binary downloads in total, about 3 installs a week, and no website analytics.

## 1. Fix before any launch

These would embarrass the project once many people look at it. Items marked "confirmed" were re-checked in the code after the audits.

| # | Problem | Fix | Where | Effort |
|---|---|---|---|---|
| 1 | The Windows installer ignores a bad checksum. The mismatch error is thrown inside the `try` and the bare `catch` turns it into a warning, so the install continues. Confirmed. | Download in the `try`, compare outside it, and stop on a mismatch. | `install.ps1:21-31` | S |
| 2 | `install.sh` installs anyway when the `.sha256` file cannot be fetched. Confirmed. | Fail unless the user sets `FSR_SKIP_VERIFY=1`. | `install.sh:53` | S |
| 3 | npm `fscr` (7.6.2) is still the old Node CLI. `llms.txt` and `pricing.md` tell people to install it. Confirmed. | Make npm ship the Rust binary (a small wrapper or per-platform packages), or mark the package as legacy. Fix both files. | npm, `website/public/llms.txt`, `website/public/pricing.md` | M |
| 4 | Encryption is weak: AES-256-CBC with no tamper check, and the key comes from one round of MD5. Passwords can be guessed offline at GPU speed. | Add a v2 format (scrypt or argon2id, then AES-256-GCM or XChaCha20-Poly1305). Keep the old format for decrypt only. Until then, do not promote encryption. | `src/crypto.rs:21-77` | M |
| 5 | A wrong password passes the padding check about 1 time in 256. `fsr decrypt file` without a `.encrypted` suffix then overwrites the file with garbage. `encrypt` asks for the password only once, so a typo loses the file. | Never decrypt in place without a backup. Ask for the password twice on encrypt. The v2 format fixes the rest. | `src/encryption.rs:38-67` | S |
| 6 | `fsr commit` uploads up to 60k characters of `git diff` to Anthropic with no prompt and no filter for `.env`-like files. `ANTHROPIC_BASE_URL` can point at any host, including plain http, and the API key is sent there. | Show what will be sent and ask first. Skip secret-looking paths. Require https or warn. Make the model name configurable. | `src/ai_commit.rs:122-215` | M |
| 7 | `bash` blocks run through `sh -c` with no `set -e`. Bash syntax fails on macOS, and a failing line does not stop the script. The exit code is that of the last line only, so CI can pass when a step failed. On Windows the block goes to `cmd /C`. | Run bash blocks with `bash -e`, with `pipefail` as an option. Decide the Windows behaviour. | `src/runner.rs:155` | M |
| 8 | A `=` in a multi-line script can break it. The whole script is split on spaces and leading tokens with `=` are read as env vars. `pwd` / `X=1` / `echo hi` fails with `sh: hi: command not found`. Confirmed. | Only parse `KEY=value` from the first line. | `src/task.rs:37-44` | S |
| 9 | `NODE_ENV` is always overwritten with the profile, or `development`. `NODE_ENV=production fsr run x` still sees `development`. Confirmed. | Keep the user's value when it is set. | `src/runner.rs:147` | S |
| 10 | A stray `v8.0.0` tag is on GitHub. It has no release and sorts above 7.7.4, which can confuse version-picking tools. Confirmed. | Remove or rename the tag. | git remote | S |
| 11 | CI runs `cargo test` on Linux only. macOS and Windows get `cargo check`. There is no clippy step and no `cargo audit`. The release workflow has `contents: write` for the whole file and pins actions by tag. | Run tests on all three systems. Add `cargo clippy -D warnings` and `cargo audit`. Scope the permissions to the release job and pin actions by commit. | `.github/workflows/` | S |
| 12 | `fsr self-update` moves the new binary from `/tmp` with a rename. That fails across filesystems. On Windows a failed second rename leaves the old exe moved aside. From reading the code, not run. | Copy into a temp file next to the exe, rename from there, and roll back on failure. | `src/selfupdate.rs:195-216` | M |
| 13 | Plugins in `.fsr/plugins/*/index.js` or `node_modules/fscr-plugin-*` run as JavaScript with no trust prompt. Cloning a repo and running fsr runs its plugins. | Ask once per folder (store a hash of the plugin files), or require `--allow-plugins`. | `src/plugins.rs:50-67` | M |
| 14 | Issue #34 ("qA.success is not a function") is the only open issue, has no reply, and comes from the old Node build. | Reply now. Close it once npm ships the Rust binary. | GitHub | S |

Lower priority from the code review:

- `fsr greet install` replaces a symlinked `.zshrc` with a regular file (`src/builtins.rs:309`). Resolve the symlink first, or refuse. S.
- JavaScript tasks write `.fsr-task-*.mjs` into the project folder. If fsr is killed hard, the file stays and can be committed (`src/runner.rs:109-114`). Write it to the temp dir. S.
- `FSR_SECRET` stays in the environment, so every task and plugin inherits it (`src/encryption.rs:14`). Remove it before starting children. S.
- `fsr agents install` rewrites `~/.claude/settings.json` with no backup and probably re-sorts the keys (`src/agents/plan.rs`). Write a `.bak` first and enable `preserve_order`. S.
- Tests are thin in `runner.rs` (1 test) and `env.rs` (1). `selfupdate.rs` has no test for a checksum mismatch. There are no Windows tests. M.
- Releases are checked with a checksum from the same release, so there is no signature. Sign them later (GitHub attestations, minisign or cosign). S.
- The release workflow builds all 6 platforms on every push to `Development`. Use PR builds or a nightly. S.

Health check results: `cargo test` passes (127 tests, 0 failures). `cargo clippy --all-targets` has 2 warnings (`doctor.rs:403`, `selfupdate.rs:169`). No source file is over 800 lines.

## 2. Bugs and rough edges

Found by testing fsr as a new user on macOS, in a fresh folder.

### Bugs

| # | Severity | What happens |
|---|---|---|
| 1 | Major | `fsr run build -- --watch` and `fsr run build extra` fail with `unexpected argument`. A task cannot take arguments. |
| 2 | Major | `bash` blocks run with `sh`. `arr=(a b c); [[ 1 -eq 1 ]]` fails with a syntax error. |
| 3 | Major | A `python` block is fed to `sh` with no warning. Unsupported languages should be rejected or run properly. |
| 4 | Major | `NODE_ENV` is always set to `development`, even when the user set it. |
| 5 | Minor | `fsr generate` with an existing `fscripts.md` prints `error: IO error: not a terminal`. The real cause is an overwrite prompt. `-y` exists but the error does not say so. `fsr encrypt` on an existing `.encrypted` file does the same. |
| 6 | Minor | `fsr generate` writes placeholder text. Each description is the command repeated. The group is called "First category of scripts". |
| 7 | Minor | `fsr generate` with no `package.json` prints an OS error and no next step. |
| 8 | Minor | `fsr toc-file` with no terminal panics instead of printing an error. |
| 9 | Minor | Every run prints a stray backtick before `✓ Task Started`. A failed task prints the error twice. |
| 10 | Minor | Ctrl-C works (exit 130) but is reported as a task error with a notification. |
| 11 | Minor | `run-p` output is interleaved. Only the first line has a task prefix. |
| 12 | Minor | The same task name under two `[env:…]` sections silently runs the first one. |
| 13 | Minor | `fsr doctor` fails (exit 1) when there is no `package.json`, which fsr does not need. `doctor --fix` still marks the check failed. |
| 14 | Minor | A JavaScript syntax error shows a Node stack trace with a temp file path, not the line in `fscripts.md`. |
| 15 | Minor | `encrypt` prints nothing on success. It leaves the plaintext `.env` in place with no warning. |

### Confusing moments

- With no `fscripts.md`, `fsr`, `fsr list` and `fsr run x` only say `No fscripts.md file found`. There is no hint to run `fsr generate`. `doctor --fix` is the only way to get a starter file.
- `fsr run nope` says `Task not found: nope`. It does not list tasks or suggest a close match.
- An empty `fscripts.md` gives silent output and exit 0. A task with no code block starts, then errors.
- `fsr --env nope list` shows nothing and no message.
- JavaScript blocks need Node 22+, though the Readme says "No Node needed — unless you use plugins".
- Duplicate task names and tasks with no group are allowed with no warning.
- The `Task Started` and `Task End` banners look noisy when piped.

### Top 5 first-impression fixes

1. Fix every page that says `npm i -g fscr`.
2. Add `fsr init` to write a starter file. Make "no `fscripts.md`" and "Task not found" say what to do next.
3. Run bash blocks with `bash`, reject unsupported languages clearly, and stop overriding `NODE_ENV`.
4. Let tasks take arguments.
5. Clean the run output: no stray backtick, no duplicate error, a prefix on every `run-p` line, real descriptions from `generate`, and "use `--yes`" in the terminal errors.

## 3. Features to add

Compared with `just`, Task, `mise`, `make`, npm scripts, `mask` and `xc`. The comparison is from the engineer's knowledge of those tools, not their current docs.

| # | Feature | Why | Effort | Impact |
|---|---|---|---|---|
| 1 | Task arguments: pass `fsr t a b` on as `$@` and `$1`, plus named args | Every rival has this | M | H |
| 2 | Task dependencies, for example a `requires: build` line under the heading | `xc`, `just` and Task have it | M | H |
| 3 | Load `.env` and `.env.<profile>` | Fits the existing `--env` profiles | S | H |
| 4 | `fsr list --json` | For editors, agents and CI. Strengthens the agent pitch | S | H |
| 5 | More script languages from the code fence or a shebang (`python`, `ts`, `ruby`, `zsh`, `pwsh`) | `mask` and `just` do this | M | H |
| 6 | Find `fscripts.md` in parent folders, and allow nested files | Run from subfolders, monorepos | M | H |
| 7 | `--dry-run` that prints the resolved command and env | Trust and debugging | S | M |
| 8 | Per-task working folder, for example `dir: packages/web` | `xc` and Task have it | S | M |
| 9 | Watch mode (`fsr run t --watch` with file globs) | Task and `mise` have it | M | M |
| 10 | Variables and templating (`{{VAR}}`) | Common request in rivals | M | M |
| 11 | `fsr init` that imports a justfile, Makefile or Taskfile | Lowers the cost of switching | M | M |
| 12 | Re-run only when inputs change (`sources` / `generates`) | Task has it | L | L |

Engineer's top 5: task arguments, npm shipping the Rust binary, a Homebrew tap, `list --json` with dependencies, `.env` loading with more languages.

## 4. Easier install

The release platforms are already good: Linux x64 and ARM64, macOS x64 and ARM64, Windows x64 and ARM64, each with a `.sha256` file.

| # | Channel | State today | Effort | Impact |
|---|---|---|---|---|
| 1 | Homebrew tap (`agrublev/tap/fsr`) | Missing | S | H |
| 2 | npm `fscr` shipping the Rust binary (`npx fscr`) | Ships the old Node CLI | M | H |
| 3 | Install from a tagged release, not the `Development` branch | The install line curls `Development` | M | H |
| 4 | crates.io | `fsr` is taken by another crate. Publish as `fscr` or `fsr-cli`. Only `cargo install --git` works today | S | M |
| 5 | `cargo-binstall` metadata in `Cargo.toml` | Missing. Works off the existing release assets | S | M |
| 6 | `setup-fsr` GitHub Action | Missing | S | M |
| 7 | Scoop bucket and winget manifest | Missing | S | M |
| 8 | Signed releases | Checksums only | S | M |
| 9 | Nix flake and a Docker image | Missing | M | L |

Small installer gaps: `install.ps1` would write a leading `;` to an empty user PATH. Neither installer warns when an older `fsr` earlier on PATH shadows the new one. On Unix the installer does not tell the user to open a new terminal.

## 5. Message and brand

### Audience

Lead with small product teams, about 2 to 15 people, who already use a coding agent on a shared repo. They lose time when "start the app" or "release" means something different to each person and each agent.

Second audience: teams with a fat `package.json`. Third and weakest: people shopping for a Markdown runner, because `mask` and `xc` already own that.

### Positioning

fsr is the Markdown file a team writes once, so people and coding agents run the same tasks under the same rules.

Proof points:

- A `##` heading is the task, the prose under it is the docs, and the code block is what runs.
- `fsr agents install` points Claude Code, Codex, Cursor, Copilot and others at that file and a short Agent Guide.
- One free MIT Rust binary, installed in one line, with no new syntax.

**Tagline: "Write the task once. People and agents both run it."**

The current site line ("Your scripts. Documented. Runnable. In one Markdown file.") is clear but generic, and `xc` says the same thing. The current GitHub line ("The README lies. The package.json is cryptic.") is a joke that hides the product.

This pitch is only true after `fsr agents` is released.

### How to frame fsr against each rival

| Rival | What it is | Frame fsr as |
|---|---|---|
| `just` (about 36.9k stars) | A command runner with its own `justfile` syntax | Markdown a person and an agent can read, with no new syntax |
| Task (about 16.4k stars) | A YAML build tool and task runner | A written playbook, not a YAML build tool |
| `mise` (about 36.6k stars) | Dev tools, env vars and tasks in one CLI. Has `mise mcp` for assistants | The playbook. `mise` keeps toolchains and env. They can sit side by side |
| `make` | Rebuilds files from other files | Named, explained tasks. Not a build system |
| npm scripts | A map of names to command strings | The documented front door, filled by `fsr generate` |
| `mask` (about 1.6k stars) | A Markdown `maskfile.md` that is both doc and command | Agent wiring and team rules. Do not claim "tasks in Markdown" as unique |
| `xc` (about 1.4k stars) | Markdown task runner inside the README, with a picker | A separate `fscripts.md` plus the agent install. Do not claim the picker or "docs cannot drift" as unique |

### Naming

Use **fsr** everywhere a person looks: site title, GitHub, social cards. Put "by the Freedcamp team" in the footer. Keep **fscr** only as the old npm name and the domain `fscr.one`, and say so once in the install section. A new domain and npm name would reset links and search for a 2-star repo, so leave that for later.

### Brand actions

| # | Action | Effort | Impact |
|---|---|---|---|
| 1 | Release `fsr agents` before the new headline goes live | M | H |
| 2 | Put the new tagline on the site hero, the Readme top and the GitHub about line | S | H |
| 3 | Add a 15-second recording: the Markdown task, the picker, then an agent told "start the app" | M | H |
| 4 | Rebuild the comparison table around the seven frames above. The current one awards fsr wins that rivals also have | M | H |
| 5 | Cut the first screen to one idea. Move encryption, plugins, doctor and bump down | S | H |
| 6 | Replace the before/after sample. It still shows the Node CLI (`yarn fsr`, `dist/index.js`) | S | H |
| 7 | Make the main button a copy of the install command. Delete the "nobody had heard of it" quote | S | H |
| 8 | Lock the public name to fsr | S | H |
| 9 | Open the Readme with the same short pitch and one real sample | M | M |
| 10 | Use a calmer first screen: fewer emoji, no disaster story | S | M |
| 11 | Make the launch images: social card 1200×630, a still from the demo, SVG logo, favicon, square avatar | M | M |
| 12 | Show a released install command, not a raw `Development` URL | S | M |

Missing assets today: demo GIF, social image (`/og-image.png` is referenced but the file does not exist), SVG logo, favicon set, one-color mark, square avatar, real screenshots, a comparison graphic, and a share card showing a 6-line `fscripts.md`.

## 6. Docs, website and SEO

### Wrong or stale content

Line numbers are from the checkout on 2026-11-30. "Both llms files" means `website/llms.txt` and `website/public/llms.txt`. "Both pricing files" means `website/pricing.md` and `website/public/pricing.md`.

| # | Where | What to change | Effort | Impact |
|---|---|---|---|---|
| 1 | Both llms files 2, 5, 16, 22, 74. Both pricing files 2, 9 | Replace `npm i -g fscr` with the installer commands from `Readme.md` 60 and 66. Say the npm package is the legacy Node CLI. Update the date. Keep one source per published file | S | H |
| 2 | `Readme.md` 55, 642. `website/index.html` 13, 126, 173, 728 | Do not claim the download is "verified" until the installers stop on a bad or missing checksum | S | H |
| 3 | `Readme.md` 69–70, 134, 518, 654. `CONTRIBUTING.md` 16. Both llms files 31, 65. `website/index.html` 1278 | Say: "fsr is a native Rust binary. JavaScript task blocks run in Node. JavaScript plugins require Node 22+." Remove the "JS / Node native" checkmark and the `yargs` reference | S | H |
| 4 | `Readme.md` 165, 345–355, 611. Both llms files 41 | Label `fsr agents` as unreleased until it ships. Keep it out of the stable quick start | S | H |
| 5 | `Readme.md` 70, 167 | Replace "`fsr -v` prints the installed `fscr` version" with "Run `fsr --version`". Lowercase `-v` only works after 7.7.4 | S | H |
| 6 | Both llms files 39, 45. Both pricing files 25, 30. `Readme.md` 159, 340. `website/index.html` 922 | For 7.7.4 show `fsr doctor`, `doctor --json`, `doctor --fix` and `fsr completion zsh`. Move `doctor --verbose` and completion `install` / `uninstall` / `status` / `generate` to the next version | S | H |
| 7 | `Readme.md` 152–154, 196–197. `website/index.html` 897–899. Both llms files 37–38 | Use `fsr encrypt .env` and `fsr decrypt .env.encrypted`. 7.7.4 needs a filename | S | H |
| 8 | `Readme.md` 81, 142, 151. Both llms files 24, 29–30. `website/index.html` 747–749, 772–789 | Say: "`fsr` opens the command menu. `fsr list` searches tasks. `fsr start` browses by group." Say that `fsr scripts` runs the script with Yarn | S | H |
| 9 | `Readme.md` 80–84, 603. Both llms files 23, 32. `website/index.html` 136, 735–739, 1109 | Explain that `fsr generate` needs a `package.json`, uses the command as starter text, and asks before overwriting. Show a hand-written task for other repos | S | H |
| 10 | `Readme.md` 5, 11, 24, 31–34, 99–109, 435–453. `website/index.html` 181, 808–814, 1121 | Show `# Group`, `## task-name`, a description and a fenced script. The site's `### check-env` example is not runnable. Remove the old "built-in plugins" link | S | H |
| 11 | `website/index.html` 874–882. `Readme.md` 228–231 | The site's `hooks: { … }` plugin example is wrong. Use `init(context)` and `context.registerHook("pre-task", handler)` | S | M |
| 12 | `website/index.html` 421–432, 497–519. `Readme.md` 155 | The demo uses fscr 7.3.4 and `node dist/index.js`. Use the current repo's `cargo test` task | S | M |
| 13 | `Readme.md` 97, 591. Both llms files 5, 61, 66. `website/index.html` 313, 1274, 1279 | Replace "docs can never drift" with "The command you run is the code block beside its description." Credit `make -j` with parallel runs | S | M |
| 14 | `Readme.md` 162, 610. Both llms files 40. Both pricing files 26. `website/index.html` 938 | Say that `fsr commit` uses an Anthropic API key, and that without one you type the message | S | M |
| 15 | `CONTRIBUTING.md` 24, 42, 65, 86 | Point contributors at the Rust source. Say "Run `fsr run test`, `cargo fmt` and `cargo clippy`." Describe `lib/` as the old code | S | M |

Also missing from the Readme: `deploy` / `ship` / `publish`, `deploy-history`, `notify`, `npm-publish`, `plugin <name>` and `--agents-hook`. The Readme shows `fsr run [task]` as optional, but the task is required. `llms.txt` pins `FSR_VERSION=v7.7.3`.

### Readme first screen

The Readme is 669 lines and the project name first appears at line 41. Put this on the first screen (M / H):

1. The full name and one sentence about `fscripts.md`.
2. The macOS/Linux and Windows install commands.
3. One complete example file, then `fsr run hello` and its output.
4. Two links: "Import npm scripts" and "Browse the command reference".

Move the command table, file format, environment profiles, plugins, encryption, troubleshooting and agent setup to their own docs pages (M / M).

### SEO fixes

| # | Problem and fix | Effort | Impact |
|---|---|---|---|
| 1 | Both "Docs" buttons point to the footer. Add real `/docs/` and `/docs/install/` pages | M | H |
| 2 | `/sitemap.xml` and any made-up path return the homepage with status 200. Narrow the Firebase rewrite, serve a real 404, publish a sitemap and name it in `robots.txt` | M | H |
| 3 | The title leads with npm and the H1 lacks the product name. Use "fsr — Markdown Task Runner for macOS, Linux and Windows" | S | H |
| 4 | Shorten the meta description to: "Run shell and JavaScript tasks from fscripts.md. Install fsr on macOS, Linux or Windows, write your first task, or import existing npm scripts." | S | M |
| 5 | Add a canonical tag and `og:url` for `https://fscr.one/` | S | M |
| 6 | Both social image tags point to `/og-image.png`, which returns the homepage. Publish a real 1200×630 image with alt text | S | M |
| 7 | The FAQ is hidden, duplicated, and differs from the structured data. Make it visible and keep one copy. Remove the "two-minute setup" claim | S | M |
| 8 | The page loads a 54 KB script in the head, which then loads React from a CDN, plus three font families. Render the copy as static HTML and load the picker demo separately | M | H |

### Content plan

1. Publish the "migrate from npm scripts" guide first. It answers an existing search and shows `fsr generate` with a before and after.
2. Then an "AI agents + `fscripts.md`" guide, timed with the `fsr agents` release.
3. Then comparison pages: fsr vs `just`, fsr vs `make`, fsr vs `mask` and `xc`, and "Markdown task runner".

Search terms worth targeting: `markdown task runner`, `run code blocks from markdown cli`, `document npm scripts`, `npm scripts alternative`, `migrate npm scripts to task runner`. Search volumes were not checked.

The Content Lead's full keyword list and 10-piece content plan were cut off in the report. Ask for them again before writing.

## 7. GitHub repo readiness

Already in place: issue and PR templates, `CONTRIBUTING.md`, `SECURITY.md`, a good `CHANGELOG.md`.

| # | Gap | Effort | Impact |
|---|---|---|---|
| 1 | No custom social card | S | M |
| 2 | No badges and no demo GIF in the Readme | M | H |
| 3 | Topics are `npm`, `developer-tools`, `runner`, `script`. Use `rust`, `cli`, `task-runner`, `markdown`, `developer-tools` | S | M |
| 4 | Release notes are empty. v7.7.4 is only a compare link, and `fsr agents` is unreleased | M | H |
| 5 | Discussions are off and there is no code of conduct. No issue uses `good first issue` | S | M |
| 6 | Issue #34 is the only open issue and has no reply | S | H |
| 7 | GitHub shows the main language as HTML, so the repo looks like a website. Mark `website/` so it shows Rust | S | M |
| 8 | People can still install the old tool from npm. No Homebrew formula. `fsr` is taken on crates.io | M | H |
| 9 | The install line curls the `Development` branch | M | H |
| 10 | No `FUNDING.yml` | S | L |

## 8. Launch plan

Zero spend. Do not post anything until steps 1 to 5 are done.

### Channels, in order

| # | Channel | Why | Rule to respect | When |
|---|---|---|---|---|
| 1 | Show HN | Best free room for an installable CLI. `xc` got 113 points in 2023 | Something people can run. Stay in the thread. No vote asks. Plain title | Tue–Thu, 8–9am US Eastern, the day after the release |
| 2 | r/commandline | People who already compare `just` and Make | List similar tools and how fsr differs. State ties. Lead with the task runner, not AI | The day after Show HN |
| 3 | r/ClaudeAI | `fsr agents` is the hook rivals lack | Say how Claude is involved. Free to try. Use the flair. Under 50 karma, use the megathread | Two days after Show HN, as its own post |
| 4 | Freedcamp blog, newsletter, in-app | The only audience already owned | One useful note and the install line. No "please star" | Same morning as Show HN |
| 5 | dev.to | A real post gets shared for months | A full post, not an ad | The day after Show HN |
| 6 | X, Bluesky, Mastodon | The clip and link travel with the HN post | One post from a person. No star ask | Same hour as Show HN |
| 7 | Changelog News | Editors accept self-submitted news | Make the release the news, not a tutorial | Week 2 |
| 8 | Console.dev | A short editorial mention | One email to hello@console.dev. One follow-up at most | Week 2 |
| 9 | This Week in Rust | Brings Rust contributors | Needs real `good first issue` tasks | The week those issues open |
| 10 | Lobsters | Small, high trust | Invite only. Needs an old account and a write-up, not a repo link | Only if an account exists |
| 11 | Product Hunt | Free but a weak fit for a CLI | Needs gallery images. No upvote asks | Week 3, only if the gallery exists |
| 12 | r/rust | Right language, wrong post type | Repo links are removed. Use the weekly thread | Week 2, a short comment |

Skip as launch posts: r/programming, r/node, paid newsletters, and Discord or Slack DMs.

On every channel: reply the same day, say you built it and that it comes from the Freedcamp team, say what it will not do, and do not ask for stars or votes.

### Lists to get into

1. [toolleeo/awesome-cli-apps-in-a-csv](https://github.com/toolleeo/awesome-cli-apps-in-a-csv): edit `data/apps.csv`. No star minimum.
2. [AlternativeTo](https://alternativeto.net/manage-item/): list beside `just`, Task, `mask`, `xc` and npm scripts.
3. [rust-unofficial/awesome-rust](https://github.com/rust-unofficial/awesome-rust/blob/main/CONTRIBUTING.md): needs 50 stars or 2,000 crates.io downloads. Wait.
4. [rentprompts/awesome-agent-md](https://github.com/rentprompts/awesome-agent-md): Tools section, for `fsr agents`.
5. [llmstxt.site/submit](https://llmstxt.site/submit): only after `llms.txt` is fixed.

Do not use `agarrharr/awesome-cli-apps`. It was archived in October 2026.

### 4-week sequence

1. Cut a release that includes `fsr agents`. Paste the changelog into the GitHub Release body. L / H.
2. Put a 20-second picker GIF and CI, license and release badges on the Readme. M / H.
3. Set the topics and upload a 1280×640 social card on GitHub and the site. S / M.
4. Point `install.sh` at a tagged release, make GitHub show Rust, and reply on issue #34. M / H.
5. Open five real `good first issue` tasks, add a short code of conduct, and turn Discussions on. M / M.
6. Week 1, Tuesday: Freedcamp blog, newsletter and a light in-app note. M / H.
7. Week 1, Wednesday: Show HN. Post the first comment within five minutes: what it is, what it is not, the install line, one line on agents. M / H.
8. Week 1, Thursday: r/commandline, naming `just`, Task, `mask` and `xc`. M / H.
9. Week 1, Friday: r/ClaudeAI, about `fsr agents` only. M / H.
10. Week 2: the dev.to post, then one post each on X, Bluesky and Mastodon with the GIF. A short comment in the r/rust weekly thread. M / M.
11. Week 2: Changelog News, Console.dev, and This Week in Rust with the five issues. S / M.
12. Week 3, Tuesday: Product Hunt, only if the gallery exists. M / L.
13. Week 3: ask the first users for an `fscripts.md` they are willing to show. Collect three. S / M.
14. Week 4: submit the toolleeo CSV and AlternativeTo entries. S / M.
15. From week 4: one user-visible release every 2 to 4 weeks, issues answered within two business days, and the three examples linked from the Readme. M / H.

### Draft titles

Do not post these yet.

- Show HN: `Show HN: fsr, a task runner that lives in one Markdown file`
- r/commandline: `fsr — a Rust task runner where each Markdown heading is a task (just, mask, xc)`

### What the rivals did

- `just`: its first Show HN got 3 points. The jumps came years later (482 and 610 points), both pointing at a plain site. Copy the site and the second wave.
- Task: early Show HN posts got 2 and 13 points. Stars came from years as the Make alternative, with clear topics.
- `mise`: the author stays in HN threads. One front-page day brought thousands of stars, on top of Homebrew. Ship the feature before announcing it.
- `mask`: same idea as fsr. Show HN got 2 and 3 points, and there was no second act.
- `xc`: 113 points with a docs site and a one-sentence difference from Make. This is the realistic good outcome.

## 9. Numbers and goals

### Baseline on 2026-11-30

| Metric | Today |
|---|---|
| GitHub stars / forks / watchers | 2 / 1 / 2 |
| Release binary downloads | 18 total (v7.7.4: 8, v7.7.3: 3, v7.7.2: 7) |
| By platform | macOS 7, Windows 6, Linux 5 |
| GitHub views, last 14 days | 10 views, 4 unique |
| GitHub clones, last 14 days | 76 clones, 39 unique (likely bots and CI) |
| npm `fscr` downloads | 102 a week, 350 a month. This is the old Node CLI, mostly mirrors and bots |
| fscr.one visits | Not available. The site has no analytics |
| `install.sh` runs | Not available. It is served from `raw.githubusercontent.com` |

The CLI sends no telemetry. That is a trust asset and should stay true unless a user opts in.

### Main metric and goals

**Main metric: weekly installs** (installer hits on fscr.one plus release binary downloads).

The targets are assumptions, based on `mask` and `xc` and one decent launch post.

| KPI | Today | 30 days | 90 days | 180 days |
|---|---|---|---|---|
| Weekly installs | about 3 | 20 | 60 | 150 |
| GitHub stars | 2 | 25 | 100 | 300 |
| Unique site visitors a week | not available | 150 | 500 | 1,200 |
| Install-copy rate (copies ÷ visitors) | not available | 8% | 10% | 12% |
| Issues or discussions from outsiders (total) | about 0 | 3 | 10 | 25 |
| Public repos with an `fscripts.md` | not available | 5 | 25 | 100 |

### Tracking fixes

| # | Fix | Effort | Impact |
|---|---|---|---|
| 1 | Add cookieless site analytics (Plausible, Umami or GoatCounter). No cookie banner needed | S | H |
| 2 | Track clicks on the install-copy buttons, one event per OS | S | H |
| 3 | Track outbound clicks to GitHub, Releases and Freedcamp | S | H |
| 4 | Serve the installers from `fscr.one/install.sh` and `/install.ps1` so installs can be counted | M | H |
| 5 | Use UTM tags on every link posted | S | M |
| 6 | Save GitHub traffic weekly. GitHub keeps only 14 days | S | M |
| 7 | Save release download counts weekly, without the `.sha256` files | S | M |
| 8 | Add Search Console for fscr.one | S | M |

### Funnel and biggest leaks

| Step | How to measure | Biggest leak |
|---|---|---|
| Sees fsr | Referrers, UTM tags | Almost nobody sees it today |
| Visits site or repo | Site analytics, GitHub traffic | 2 stars looks abandoned |
| Installs | Copy events, installer hits, downloads | Piping curl to a shell makes people hesitate. No Homebrew, cargo or npm path |
| Runs first task | Not measurable without opt-in telemetry | The first run has no `fscripts.md` |
| Keeps using | Public repos with `fscripts.md` | Teams will not leave `package.json`. CI use decides this |
| Tells others | Stars, forks, mentions | No share loop. A "Powered by fsr" Readme badge would add one |

Opt-in usage stats inside the CLI are worth adding later, not now. If added, they must be off by default, ask first, send only a random ID, version, OS and command name, and have `fsr telemetry off`.

## 10. Money

- **Stay free.** Use fsr as a brand and lead source for Freedcamp. `mask` has no revenue either.
- **Freedcamp tie-in:** a "Built by Freedcamp" footer link with a UTM tag, a landing page at `freedcamp.com/fsr`, and a doc page on running fsr from Freedcamp tasks. Count signups with `utm_source=fsr`.
- **No paid ads now.** With about 3 installs a week and no analytics, results cannot be measured. Revisit after 90 days with one small newsletter slot (about $100–300).
- **GitHub Sponsors:** enable later as a trust signal. Expect about $0 at this size.
- **Paid team or cloud features:** too early. Revisit at 1,000 stars.

## 11. Not checked

- Windows and Linux behaviour. All testing was on macOS.
- `cargo audit` (not installed).
- Terminal-only commands: `fsr` alone, `fsr start`, the pickers, the `fsr encryption` menu.
- `fsr commit`, `bump`, `upgrade`, `deploy`, `self-update` and plugins with a real plugin.
- The rivals' current feature docs. The feature comparison is from memory.
- Search volumes, and the full rule text of some subreddits.
- Whether `fscr` or `fsr-cli` is free on crates.io.
- Whether the 18 downloads include the team's own.
- The Content Lead's full keyword list and content plan, and the end of the Community Manager's top 5. Both reports were cut off.
