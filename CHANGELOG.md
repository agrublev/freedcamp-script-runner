# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Tasks now take arguments. `fsr run build --release extra` passes `--release extra` to the script as `$1`, `$2` and `$@` (JavaScript: `process.argv`, Python: `sys.argv`). Put them after `--` when they look like fsr's own flags: `fsr run build -- --watch`. The bare shorthand works too: `fsr build extra`.
- Added task settings: lowercase `key: value` lines under a task heading.
  - `args: target, tag=latest` names the arguments. The task gets them as `$target` and `$tag`, and `fsr run deploy` without a required one prints the usage.
  - `requires: build, lint` runs those tasks first, each once.
  - `dir: packages/web` runs the task in that folder.
  - `env: NODE_ENV=test PORT=3000` sets variables for the task.
  - `sources: src/**/*.rs` and `generates: target/release/app` skip the task when nothing changed since it last succeeded. `--force` runs it anyway.
- Added `{{NAME}}` placeholders in scripts. They are filled from the task's arguments, its `env:` line, `.env` files and a new ` ```env ` block above the first heading of `fscripts.md`, which holds variables for every task. Unknown names are left as they are.
- `.env` is now loaded for every task, and `.env.<profile>` on top of it with `--env <profile>`. Variables already set in your shell win. `FSR_NO_DOTENV=1` turns this off.
- Added more script languages. The fence language picks the program: `bash`, `sh`, `zsh`, `fish`, `javascript`, `typescript`, `python`, `ruby`, `perl`, `php`, `lua`, `pwsh` and `cmd`. A block that starts with a `#!` line runs with that program, whatever the fence says.
- Added `fsr run <task> --dry-run`, which prints the command, folder and environment of the task and of the tasks it requires, and runs nothing. Values from `.env` are not printed.
- Added `fsr run <task> --watch`, which runs the task again whenever its `sources:` change (or any file in its folder when it has none).
- Added `fsr list --json`: every task with its group, description, arguments, requirements and line number, for editors, agents and CI.
- fsr now finds `fscripts.md` in a parent folder, so tasks run from any subfolder (it stops at the top of the git repository). A subfolder with its own `fscripts.md` uses that one, `fsr run packages/web/dev` runs a task of a nested file, and `fsr list --nested` lists them.
- Added `fsr init`, which creates `fscripts.md`. It imports `package.json` scripts, a `justfile`, a `Makefile` or a `Taskfile.yml` when it finds one (`--from <file>` picks the file), and writes a two-task starter otherwise (`--starter` forces it).
- Added a stronger encryption format. `fsr encrypt` now derives the key with scrypt and encrypts with XChaCha20-Poly1305, so a wrong password or a changed file is always detected. Files encrypted by earlier versions still decrypt, and fsr suggests re-encrypting them.
- `fsr commit` now takes its model from `FSR_COMMIT_MODEL` (or `ANTHROPIC_MODEL`).
- Added more ways to install. Each release now carries `install.sh` and `install.ps1`, a Homebrew formula (`fsr.rb`), a Scoop manifest (`fsr.json`) and winget manifests. The repository also has `cargo binstall` metadata, an npm launcher package (`npm/`, published as `fscr`) that downloads the native binary, a `setup-fsr` GitHub Action, a Nix flake and a Dockerfile.
- Release files now carry a GitHub build attestation: `gh attestation verify <file> --repo agrublev/freedcamp-script-runner`.
- The GitHub Release notes are now the release's `CHANGELOG.md` section.
- Added a trust check for plugins. Plugins in `.fsr/plugins` and `node_modules/fscr-plugin-*` come with the repository, so fsr now loads them only after you trust the folder: answer the prompt on a terminal, run `fsr plugins trust`, pass `--allow-plugins` or set `FSR_ALLOW_PLUGINS=1` (for CI). fsr asks again when a plugin file changes. `fsr plugins status` and `fsr plugins untrust` show and remove the trust.
- Added `fsr agents`: coding agents (Claude Code, Codex, Grok, Gemini, Cursor, Copilot…) now read `fscripts.md`, so you can ask them to "start the app", "run the tests" or "release" and they run the right task, following your team's rules.
  - `fsr agents install` adds an `# Agent Guide` section to `fscripts.md` (commit style, a branch per feature, pull-request rules, which task answers which request). It points `AGENTS.md` and `CLAUDE.md` at it (and `GEMINI.md` with `--gemini`).
  - Agents open with a quick summary of `fscripts.md`. Claude Code shows it the moment a session starts, through a SessionStart hook in `.claude/settings.json` (`--no-hook` to skip). Other agents put it at the top of their first reply.
  - `fsr agents install --global` puts only the hook in your Claude Code user settings (`~/.claude/settings.json`), so every project with an `fscripts.md` shows the summary. A project's own hook takes precedence, so it never shows twice.
  - `fsr agents status` shows what is set up without changing anything. `fsr agents summary` prints the summary. `fsr agents uninstall` removes only what fsr wrote.
  - fsr edits only the text between its `<!-- fsr:agents -->` markers and its own hook entry. It never changes which tasks `fscripts.md` defines, never replaces symlinks, and keeps CRLF files CRLF.

### Changed

- `bash` blocks now run in `bash`, and `bash`, `sh` and `zsh` blocks stop at the first failing line (`-e`), so a failed step fails the task. They used to run in `sh` and report only the last line's exit code. Add `noerrexit` after the fence language (` ```bash noerrexit `) to keep the old behaviour, or `pipefail` to also fail on a failed pipe (`FSR_PIPEFAIL=1` does that for every task). On Windows, shell blocks run in Git Bash when it is installed, and in `cmd` otherwise.
- A code block in a language fsr can't run (for example ` ```json `) is now an error that lists the supported languages. It used to be fed to `sh`.
- `NODE_ENV` and `FSR_ENV` are now set to `development` only when they are not already set. `NODE_ENV=production fsr run build` keeps `production`. `--env <profile>` still sets both.
- Tasks no longer see `FSR_SECRET` unless their script calls `fsr encrypt`, `fsr decrypt` or names the variable. Plugins never see it.
- JavaScript task files are now named `.fsr-task-<pid>-<id>.mjs`, and fsr removes the ones left behind by a run that was killed.
- `fsr generate` now groups the imported scripts (Build, Test, Quality…) and writes a description for each, instead of repeating the command under "First category of scripts".
- `fsr scripts` now runs the picked script with the project's own package manager (`npm run`, `yarn`, `pnpm` or `bun run`) instead of always using Yarn.
- Task banners are plain text without colour codes when the output is piped or `NO_COLOR` is set.
- `fsr encrypt` asks for the password twice, says where it wrote the encrypted file, and reminds you that the plain file is still on disk. Files it writes can't be read by fsr 7.7.4 or the old Node CLI.
- `fsr decrypt` on a file without an `.encrypted` suffix now keeps the encrypted original as `<file>.bak` before replacing it.
- `fsr commit` now shows what it is about to send (the host, the model, the number of files and the size of the diff) and asks first. `--yes` skips the question. The contents of files that look like secrets (`.env`, `*.pem`, `*.key`, `id_rsa`, `.npmrc`, `secrets.*`…) are never sent, only their names.
- `fsr commit` refuses an `ANTHROPIC_BASE_URL` that is plain `http://` unless it points at this machine. `FSR_ALLOW_INSECURE_BASE_URL=1` overrides that.
- `fsr agents install` now keeps the order of the keys in `.claude/settings.json` and `~/.claude/settings.json`, and saves the previous file as `settings.json.bak` when it held settings of your own.
- `fsr doctor` no longer fails in a folder without `package.json`, which fsr does not need. A `package.json` that can't be parsed is still an error.
- `install.sh` and `install.ps1` now stop when the checksum can't be downloaded. `FSR_SKIP_VERIFY=1` installs without it. A checksum that does not match always stops.
- The installers now warn when an older `fsr` earlier on `PATH` would still be the one that runs, and say when a new terminal is needed.
- The Rust crate is now named `fsr-cli` (`fsr` is taken on crates.io). The binary is still `fsr`.
- Release binaries are now built nightly and for tags, not on every push to `Development`.
- `# Agent Guide` in `fscripts.md` is now reserved for agent rules: it is no longer a category and its `##` headings are not tasks.
- `fsr agents` is now a built-in command; a task named `agents` still runs with `fsr run agents`.
- The website now shows the macOS/Linux and Windows install commands instead of download buttons that linked to GitHub. The footer "Downloads" link is now "Install" and jumps to those commands.
- The website shows v7.7.4, and its `llms.txt` now describes `fsr agents`.
- `fsr publish` is now an alias of `fsr deploy` (Surge), as in the Node CLI. Publishing a package to npm moved to `fsr npm-publish`.
- `fsr doctor --json` now prints an object with `passed`, `summary` and `results`, as the Node CLI did, instead of a bare array. Each result keeps its `name` id and adds `label` and `details`.
- `scripts/release.sh` now turns the `## [Unreleased]` notes in `CHANGELOG.md` into the new version's dated section.

### Fixed

- Fixed multi-line scripts breaking when a later line contained `=`. Only a `KEY=value` prefix on the first line is read as an environment variable now.
- Fixed the stray backtick before `✓ Task Started`, and a failed task printing its error twice.
- Fixed Ctrl-C being reported as a task error. The task is now reported as interrupted, and fsr still exits with 130.
- Fixed `run-p` output: every line now starts with `[task-name]`, not only the first.
- Fixed error messages that left you without a next step. A missing `fscripts.md` now points to `fsr init`. An unknown task lists close matches and the available tasks. An unknown `--env` lists the profiles in the file. An empty `fscripts.md` says how to add a task. A task without a code block says where the block must go.
- Fixed `fsr generate`, `fsr init` and other prompts failing with `IO error: not a terminal` when there is no terminal. The error now names `--yes`. `fsr generate` without a `package.json` points to `fsr init`, and `fsr toc-file` without a terminal says to use `fsr toc <file>`.
- Fixed a task that exists in two `[env:…]` sections running the first one silently. fsr now warns and names `--env`.
- `fsr list` now warns about tasks that are defined twice, have no group, have no code block or use a language fsr can't run.
- A JavaScript error now shows the line number in `fscripts.md`, followed by a note that says so.
- Fixed `fsr self-update` failing when the temp folder is on another disk than the fsr binary. The new binary is now copied next to the old one before the swap, and on Windows the old exe is put back if the swap fails.
- Fixed `fsr greet install`, `fsr completion install` and other config writes replacing a symlinked file (a dotfiles-managed `~/.zshrc`) with a regular one. The file the link points to is now updated.
- Fixed `fsr doctor --fix` still reporting the missing `fscripts.md` as failed after creating it. `fsr doctor` also warns about tasks that can't run as written.
- Fixed `install.ps1` installing a download whose checksum did not match: the mismatch was caught and shown as a warning.
- Fixed `install.ps1` writing a leading `;` when the user `PATH` was empty.
- Updated `pulldown-cmark`, `url` and `rustix` to versions without known advisories (`cargo audit` now runs in CI).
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
