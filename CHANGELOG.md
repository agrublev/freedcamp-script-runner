# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- The Readme now points to `fscr-plugin-ai-commit`, an npm plugin that adds `fsr ai-commit`: check changed files, let AI split them into commits, then review and commit each one.

## [7.7.13] - 2026-12-16

- `install.sh` is sturdier: it stops when the release checksum is missing instead of installing unverified, retries failed downloads (HTTP 408, 429, 5xx or network errors) after 1, 2 and 4 s, checks that the new `fsr` runs before it replaces the old one and swaps it in atomically, shows a download progress bar on a terminal, uses colour only on a terminal (and never with `NO_COLOR`), and warns when another `fsr` (npm, Homebrew) comes first on your PATH.
- The `fsr` menu no longer lists `run`, `run-s` and `run-p`. They need arguments, so picking them from the menu did nothing; they still work on the command line.
- The bare `fsr` menu is now a two-pane dashboard in colour: categories (🚀 Run, 📦 Project, 🔧 Tools, 🧩 Plugins) on the left, commands with emoji on the right, and a header with the project, fsr version and fscripts.md task count. Every built-in command has a one-letter shortcut (`s` start, `l` list, `d` doctor…), `1`–`3` pick a category (`1`–`4` when plugins are installed), `/` searches with Tab completion, `y` copies the command, `?` lists every shortcut, and `q` or `Esc` quits. Set `NO_COLOR` or `FSR_COLOR=none|16|256|truecolor` to change the colours.
- Typing no longer filters the `fsr` menu directly (changes the 7.7.12 behaviour): letters are shortcuts now, press `/` to search.
- `fsr start` now opens the same dashboard: ★ Recent first, then one group per fscripts.md category with an emoji (🔨 Build, 🧪 Testing…). The right pane shows each task's description, the detail strip its script, and the footer the exact `fsr run <task>` command (with `--env` when needed) that `y` copies. `1`–`9` pick a group and `/` searches every task.
- `fsr list`, `fsr scripts` and the file pickers (`encrypt`, `decrypt`, `toc-file`) now use the same look as a search list: they open straight in search with a ghost completion (Tab), an `n/total` count, result columns, a shortcut bar and the command (`fsr run <task>`, `yarn <script>` or the file path) in the footer.
- Pickers show a coloured frame with emoji and symbols, and adapt to small terminals. Mouse clicks and the wheel still work.
- `Esc` now goes back to the `fsr` menu instead of quitting when you opened a screen from it (`start`, `list`, `scripts`, `toc-file`, the encryption file picker, and the first question of `encryption`, `bump`, `generate`, `completion`, `agents` and `greet`). The menu comes back with the same command selected. On fsr screens `q` and `Ctrl+C` still quit, and screens opened from the command line (`fsr list`…) still exit on `Esc`.
- Every question fsr asks (which direction, which files, the secret key, overwrite and publish confirmations, bump kind, branch name, commit message, untracked files and more) now uses the same framed screens as the menu, with a shortcut bar, the equivalent command in the footer and a one-line receipt afterwards. Secret keys show only dots and are never printed. `Esc` goes back to the menu from questions asked before anything changes; `q` and `Ctrl+C` stop the command right there (exit code 1, as before), so nothing more is written. fsr no longer uses the old plain prompts.
- fsr pickers now exit when fsr receives SIGTERM or SIGHUP (for example when the terminal window closes), with the terminal restored. Before, a picker ignored the signal and could keep running.

## [7.7.12] - 2026-12-08

- The `fsr` command menu can now be filtered by typing, with Tab to complete and Esc to clear.

## [7.7.11] - 2026-12-08

- `fsr encrypt` and `fsr encryption` now write the standard age format (scrypt work factor 18 + ChaCha20-Poly1305, authenticated). A wrong password or a changed file is always rejected, and `age -d` can decrypt the files without fsr.
- Files in the old formats (v1 OpenSSL/CryptoJS `Salted__`, and legacy hex) still decrypt with no flag, and fsr prints a warning to re-encrypt them and change the password.
- New `FSR_REQUIRE_V2=1` environment variable: refuse to decrypt old-format files.
- `fsr decrypt` refuses encrypted files over 64 MiB.
- New encrypted files are no longer OpenSSL/CryptoJS-compatible, and fsr versions before this one cannot read them.

## [7.7.10] - 2026-12-08

- `fsr encryption` now asks which files to use: the `package.json` list or one picked file. With no list it opens the file picker instead of doing nothing, and it prints each file it encrypts.

## [7.7.9] - 2026-12-08

- npm: the `fscr` package page now shows the full README, with npm install commands.

## [7.7.8] - 2026-12-08

## [7.7.7] - 2026-12-08

## [7.7.6] - 2026-12-08

## [7.7.5] - 2026-12-08

### Added

- Added `fsr agents`: coding agents (Claude Code, Codex, Grok, Gemini, Cursor, Copilot…) now read `fscripts.md`, so you can ask them to "start the app", "run the tests" or "release" and they run the right task, following your team's rules.
  - `fsr agents install` adds an `# Agent Guide` section to `fscripts.md` (commit style, a branch per feature, pull-request rules, which task answers which request). It points `AGENTS.md` and `CLAUDE.md` at it (and `GEMINI.md` with `--gemini`).
  - The `AGENTS.md` block teaches agents to run tasks in sequence, in parallel or per environment, to add tasks, and which commands need your OK or a terminal. When a script lands in `package.json`, they offer once to move it into `fscripts.md` and never move it unasked. Run `fsr agents install` again to update an existing block.
  - Agents open with a quick summary of `fscripts.md`. Claude Code shows it the moment a session starts, through a SessionStart hook in `.claude/settings.json` (`--no-hook` to skip). Other agents put it at the top of their first reply.
  - `fsr agents install --global` puts only the hook in your Claude Code user settings (`~/.claude/settings.json`), so every project with an `fscripts.md` shows the summary. A project's own hook takes precedence, so it never shows twice.
  - `fsr agents status` shows what is set up without changing anything. `fsr agents summary` prints the summary. `fsr agents uninstall` removes only what fsr wrote.
  - fsr edits only the text between its `<!-- fsr:agents -->` markers and its own hook entry. It never changes which tasks `fscripts.md` defines, never replaces symlinks, and keeps CRLF files CRLF.

- Added `fsr init`: turns `package.json` scripts into a documented `fscripts.md`, or adds the ones it is missing. Options:
  - `--shims` rewrites the scripts to `fsr run <name>`, so `npm run dev` still works. Lifecycle scripts (`prepare`, `postinstall`, `pre*`/`post*` hooks…) and tasks that call their own script are left alone.
  - `--badge` adds a "tasks: fscripts.md" badge to the README. `--dev-dep` adds `fscr` to devDependencies.
  - New files end with a "Run these tasks with fsr" footer (`--no-footer` to skip it).
- Added `fsr sync`, which adds new `package.json` scripts to `fscripts.md`. `fsr sync --check` exits 1 when some are missing, for CI.
- Bare `fsr` now offers to convert a repo's `package.json` scripts, or to add new ones. You can answer Yes, Not now or Never for this repo. It only asks on a terminal, and never when `CI` or `FSR_NO_NUDGE` is set.
- Added `fsr list --json`: tasks with their category, script and heading line, for editors and tools.
- Added `fsr mcp`, an MCP server over stdio. AI agents can list and run your tasks with the `list_tasks` and `run_task` tools.
- `fsr run <task> [args…]` passes extra arguments to single-line shell tasks, so `npm run dev -- --port 3000` works through a shim.
- The `fsr greet` shell greeting gives a one-time tip in folders with `package.json` scripts and no `fscripts.md`. Reinstall it with `fsr greet install --force`.
- New ways to get fsr, which are built but not published yet:
  - npm packages `fscr` (native binary per platform, no postinstall) and `create-fsr` (`npm init fsr`).
  - A VS Code extension (`editors/vscode`).
  - A `setup-fsr` GitHub Action, a Yarn plugin, a devcontainer feature, a Claude Code plugin, a Cursor rule, and Turborepo/Nx generators (`integrations/`).
  - Homebrew, Scoop, winget, AUR and Nix manifests (`packaging/`).

### Changed

- `# Agent Guide` in `fscripts.md` is now reserved for agent rules: it is no longer a category and its `##` headings are not tasks.
- `fsr agents` is now a built-in command; a task named `agents` still runs with `fsr run agents`.
- `init`, `sync` and `mcp` are now built-in commands. A task with one of those names still runs with `fsr run <name>`.
- `fsr run <task> -- …` passes everything after `--` to the task, including `--env`, `--prod` and `--dev`. Without `--`, those flags still select an environment profile.
- JSON edits now keep key order. `fsr agents install` no longer sorts the keys of `.claude/settings.json`, and `fsr init` also keeps `package.json`'s indentation.
- The website now shows the macOS/Linux and Windows install commands instead of download buttons that linked to GitHub. The footer "Downloads" link is now "Install" and jumps to those commands.
- The website shows v7.7.4, and its `llms.txt` now describes `fsr agents`.
- `fsr publish` is now an alias of `fsr deploy` (Surge), as in the Node CLI. Publishing a package to npm moved to `fsr npm-publish`.
- `fsr doctor --json` now prints an object with `passed`, `summary` and `results`, as the Node CLI did, instead of a bare array. Each result keeps its `name` id and adds `label` and `details`.
- `scripts/release.sh` now turns the `## [Unreleased]` notes in `CHANGELOG.md` into the new version's dated section.

### Fixed

- Fixed `fsr -v` so it prints the version again, as in the Node CLI; `-V` and `--version` still work.
- Restored `fsr completion install` and `uninstall`, which add or remove fsr's completions in your shell config (`--shell` picks the shell, `--force` reinstalls), plus `status` and `generate`. `fsr completion <shell>` still prints that shell's script.
- Fixed bare `fsr completion` and the `completion` item in the `fsr` menu failing; in a terminal they now offer to install completions for your shell (`fsr completion --yes` skips the prompt).
- Fixed `fsr doctor`: `--fix` (`-f`) now creates a starter `fscripts.md` when it is missing, and `--verbose` shows check ids, paths and versions. The report uses readable check names and ends with a summary.
- Fixed `fsr encrypt` and `fsr decrypt` so leaving out the file opens a file picker in a terminal, as in the Node CLI. Without a terminal the file argument is still required.

## [7.7.4] - 2026-10-27

### Added

- Added `fsr self-update` (alias `fsr update`), which checks the latest GitHub Release and installs it over your current binary. It downloads the build for your OS and CPU, verifies its SHA-256 checksum, and asks before replacing; use `--yes` to skip the prompt.

### Changed

- `fsr update` and `fsr self-update` are now built-in commands; a task named `update` still runs with `fsr run update`.
- The website's install steps now use the `install.sh` / `install.ps1` installers and GitHub Release downloads instead of `npm i -g fscr`. The README now lists the supported platforms (Intel and Apple Silicon Macs, Linux x64/ARM64, Windows x64/ARM64).

### Fixed

- Fixed the landing page showing raw `{{ }}` template text in the hero task-picker demo and the comparison table.

## [7.7.3] - 2026-10-27

### Added

- Added native Windows ARM64 builds (`fsr-windows-arm64`); `install.ps1` picks the x64 or ARM64 build for your CPU automatically.

### Changed

- Changed the one-line install URLs and the `cargo install --git ... --branch` value from `feature/rust` to `Development`; use the new commands from the Readme.
- The `fsr greet` shell greeting now tells you to run `fsr` instead of `yarn fsr`. Run `fsr greet install --force` to replace a greeting you installed earlier.

### Removed

- Removed the JavaScript implementation: fsr is now a single Rust binary that you install with the one-line installers or `cargo install` (not `npm i -g fscr`) and run as `fsr` (not `yarn fsr`). Node is still needed for plugins and `javascript` task blocks.

### Fixed

- Fixed `install.ps1` failing with a false checksum mismatch on Windows PowerShell 5.1, and aborting on PowerShell 7 when a release has no checksum file (it now warns instead).

## [7.7.2] - 2026-10-26

### Fixed

- Fixed prebuilt binaries not being published: 7.7.0 and 7.7.1 got no GitHub Release because their Intel Mac build needed the retired `macos-13` runners. 7.7.2 is the first version with downloadable binaries, so the one-line installers work from 7.7.2 on.

## [7.7.1] - 2026-10-26

- No user-facing changes.

## [7.7.0] - 2026-10-26

### Added

- Added one-line installers: `curl -fsSL .../install.sh | sh` for macOS/Linux and `irm .../install.ps1 | iex` for Windows. They pick the right prebuilt binary, verify its SHA-256, and install to `~/.local/bin` (Windows: `%LOCALAPPDATA%\Programs\fsr`, added to PATH); pin a version with `FSR_VERSION`, change the folder with `FSR_INSTALL_DIR`, and re-run to upgrade.

### Changed

- `fsr bump` now also updates the version in `Cargo.toml` and `Cargo.lock` when the project has them, so Rust projects stay in sync with `package.json`.

## [7.6.3] - 2026-10-26

### Added

- Added a native Rust build of `fsr`, built from source with `cargo`, that runs the same `fscripts.md` tasks and reads the same encrypted files as the Node version. It needs Node only for plugins and `javascript` task blocks; the npm `fscr` package still runs the Node version.
- Added mouse click selection to the `fsr start`, `fsr list` and `fsr scripts` pickers and the bare `fsr` menu.
- Added type-to-filter to the `fsr start` task picker, and pasting into the `fsr list` and `fsr scripts` filter now works. In the native build, pickers also list fuzzy matches after the exact substring hits.
- Added `fsr decrypt -o`/`--out`, `-y` and `FSR_SECRET` (password without a prompt) to the native build, where `fsr encrypt <file>` and `fsr decrypt <file>` take the file as an argument instead of opening a file picker. Without `-o`, decrypt strips `.encrypted` or decrypts in place, and a wrong password fails before any overwrite prompt or file change.
- Added `fsr toc-file` command — pick any markdown file with the interactive file picker (`.md` files only, powered by fc-filepick) and generate its Table of Contents. Also available from the bare `fsr` interactive menu and shell completions.

### Changed

- `q` no longer quits the `fsr start` picker, because typing now filters the list; press `Esc` to quit.
- In the native build, a failing task makes `fsr` exit with that task's exit code (the Node version exits 0), `fsr run-s` stops at the first failure and `fsr run-p` stops the other tasks. On macOS and Linux, Ctrl-C and other stop signals are passed on to running tasks.
- In the native build, `fsr commit` asks for a commit message when `ANTHROPIC_API_KEY` is not set, instead of stopping with an error.
- In the native build, `fsr completion <shell>` prints a completion script (bash, zsh, fish, PowerShell or elvish) instead of installing it, and `fsr publish` runs `npm publish` instead of deploying with surge like `fsr deploy`.

### Fixed

- Fixed `fsr greet` exiting with an error before you could answer its install prompt when it was picked from the bare `fsr` menu.

## [7.6.0] - 2026-09-15

### Fixed

- Fixed interactive prompts failing with an `ExitPromptError` right after the picker menu closes, because the process could exit before the prompt received input.

## [7.5.1] - 2026-09-15

### Added

- Added `fscr` as a second command name for the CLI, so `fscr` works the same as `fsr`.

## [7.5.0] - 2026-09-14

### Added

- Added `greet` command to install a shell greeting that reminds users to run `yarn fsr` when fscripts.md is present in a directory.
- Added `-v` as a short alias for `--version`. `fsr doctor -v` no longer turns on verbose output; use `fsr doctor --verbose`.

### Changed

- `--prod` and `--dev` (and `--env prod` / `--env dev`) now limit tasks to the `## [env:production]` / `## [env:development]` sections. Before, `--prod` / `--dev` only set `NODE_ENV` and `FSR_ENV`, and `--env prod` / `--env dev` matched `## [env:prod]` / `## [env:dev]`.
- `fsr doctor` now recommends Node.js 22 or newer (was 18), and the package declares `engines.node >=22`.

### Removed

- Removed the outdated `chalk@^4.1.2` peer dependency from the `fscr` package; fsr already depends on chalk 5.

### Fixed

- Fixed `fsr --version` to print fsr's own version, read from the fscr `package.json`, whether fsr runs from source or from an npm install.
- Fixed the built-in `deployment` and `task-notifier` plugins (`fsr deploy`, `fsr notify`) missing when fsr was installed from npm. They now ship in the package with the shared modules they import.
- Fixed `fsr generate` showing an error instead of a success message after writing `fscripts.md`.

## [7.4.3] - 2026-06-19

### Added

- Added support for -e as a short alias for the --env flag.
- **Environment profiles**: group tasks by deployment target directly in `fscripts.md` using `## [env:name]` section headers (e.g. `## [env:staging]`, `## [env:production]`). Every `##` task that follows such a header—until the next env header or a new `#` group—is tagged with that environment. Pass `--env <name>` (alias `-e`) to any command (`fsr`, `fsr start`, `fsr list`, `fsr run`, `fsr run-s`, `fsr run-p`) to restrict the visible and runnable tasks to the named profile. Tasks defined before any env header are unaffected when no `--env` is supplied, preserving full backward compatibility.

### Fixed

- Fixed argv.env not being set in command handlers by preserving original process.argv.
- Fixed an issue where the first keypress was intermittently swallowed when selecting commands from the interactive menu.
- Fixed malformed task notification log messages.
- Added wrap-around navigation when scrolling past the first or last item in pickers.

## [7.4.2] - 2026-06-19

### Fixed

- Fixed table of contents generation failing when bundled with esbuild due to lazy-cache dependency.

## [7.4.1] - 2026-06-19

### Added

- Added a hello-world example plugin demonstrating basic plugin features.
- Added plugin lifecycle hooks and improved plugin loader functionality.
- Added --plugin flag support for running CLI commands with specific plugins.
- Added cache system with CRUD operations for reading, writing, editing, and deleting cache entries.
- Added `test:coverage:open` script that generates the V8 coverage report and opens the HTML dashboard (`coverage/index.html`) cross-platform.
- Expanded the test suite to ~99.8% statement / 100% function / 99.7% branch coverage across every module (utils, parsers, generators, running, cache, completions, doctor, plugins, release, git, encryption, startScripts, and the index.js CLI), and raised coverage thresholds to 99/100/99/99.

### Fixed

- Fixed shell completions to handle missing fscripts.md file gracefully
- Fixed plugin loader to search multiple candidate directories and validate plugin structure before selecting the plugins directory.
- Fixed cache writes to merge object values by default instead of dropping existing keys, and added an explicit replace-value mode to overwrite stored values when needed.
- Fixed landing page SEO markup so metadata and schema are rendered in `<head>` instead of `<body>`, and added AI-crawler allow rules via `website/public/robots.txt`.
- Added freshness markers (`Last updated`) to machine-readable `llms.txt` and `pricing.md` files used by AI systems.
- Enabled `reportOnFailure` for coverage so the HTML report is written even when tests fail or thresholds are not met.
- Removed dead code surfaced by full coverage: an unused `logInfo` helper in `upgradePackages.js` and an unreachable `fs.writeFile` after `return` in the doctor cache check.
- Fixed completion scripts not being found when running from bundled distribution.
- Added clear error message when ANTHROPIC_API_KEY environment variable is missing.
- Fixed completions generator to work with updated module structure

## [7.4.0] - 2026-06-18

### Added

- Added confirmation prompt when fscripts.md already exists and improved generation to write directly to fscripts.md.

### Fixed

- Improved diagnostics in the doctor command for better performance insights.
- Fixed cross-platform compatibility issues by using cross-spawn instead of child_process spawn/execFileSync.
- Fixed PATH environment variable construction to work correctly on Windows.

## [7.3.10] - 2026-06-18

- No user-facing changes.

## [7.3.9] - 2026-06-18

- No user-facing changes.

## [7.3.8] - 2026-06-18

- No user-facing changes.

## [7.3.6] - 2026-06-18

### Added

- Added the `fsr commit` command, which runs the AI commit helper (before, it only ran as a script).

## [7.3.5] - 2026-06-18

### Added

- Added AI-powered smart commit command that analyzes changes and proposes logical commit groupings.
- LICENSE, CHANGELOG, editorconfig, and GitHub issue/PR templates.

### Fixed

- JavaScript task blocks now support top-level `await` and ESM `import` (previously crashed via `require`).
- `fsr scripts` no longer crashes when selecting a package.json script.
- Timestamps in task output now show minutes correctly (were showing the month).
- `fsr bump` no longer creates an unwanted git commit/tag when you decline tagging.
- Shell completions now resolve task names correctly.
- Removed a large amount of dead/orphaned code and a destructive `doctor --fix` path that ran `npm install` without consent.

## [7.3.4] - 2026-06-17

- Baseline release.
