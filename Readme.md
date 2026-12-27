- [⚡ fsr](#%E2%9A%A1-fsr)
  * [📦 install](#%F0%9F%93%A6-install)
  * [🚀 get started in 3 commands](#%F0%9F%9A%80-get-started-in-3-commands)
  * [🤔 what is fscripts.md?](#%F0%9F%A4%94-what-is-fscriptsmd)
  * [build:prod](#buildprod)
  * [🤯 full javascript blocks — yes, really](#%F0%9F%A4%AF-full-javascript-blocks--yes-really)
  * [🎮 commands](#%F0%9F%8E%AE-commands)
  * [⚡ parallel & sequential execution](#%E2%9A%A1-parallel--sequential-execution)
  * [🔐 encryption](#%F0%9F%94%90-encryption)
  * [🔌 plugins](#%F0%9F%94%8C-plugins)
    + [built-in plugins](#built-in-plugins)
    + [project-local plugins](#project-local-plugins)
    + [npm plugins](#npm-plugins)
    + [ai commit plugin](#ai-commit-plugin)
    + [plugin storage](#plugin-storage)
    + [lifecycle hooks](#lifecycle-hooks)
    + [list installed plugins](#list-installed-plugins)
  * [📋 table of contents](#%F0%9F%93%8B-table-of-contents)
  * [🩺 doctor](#%F0%9F%A9%BA-doctor)
  * [🤖 AI agents (Claude Code, Codex, Grok…)](#%F0%9F%A4%96-ai-agents-claude-code-codex-grok)
    + [the Agent Guide section](#the-agent-guide-section)
    + [the summary on open](#the-summary-on-open)
  * [😤 why not just use package.json?](#%F0%9F%98%A4-why-not-just-use-packagejson)
  * [📝 the fscripts.md format](#%F0%9F%93%9D-the-fscriptsmd-format)
  * [another-script](#another-script)
  * [🌍 environment profiles](#%F0%9F%8C%8D-environment-profiles)
    + [syntax](#syntax)
    + [using `--env`](#using---env)
      - [shorthand aliases](#shorthand-aliases)
    + [behaviour at a glance](#behaviour-at-a-glance)
    + [worked example](#worked-example)
  * [[env:staging]](#envstaging)
  * [push](#push)
  * [[env:production]](#envproduction)
  * [push](#push-1)
  * [🆚 fsr vs. the alternatives](#%F0%9F%86%9A-fsr-vs-the-alternatives)
  * [💡 pro tips](#%F0%9F%92%A1-pro-tips)
  * [📄 license](#%F0%9F%93%84-license)
    + [Similar](#similar)
<!-- end toc -->

# ⚡ fsr

> ✨ **Your scripts. Documented. Runnable. In one Markdown file.**

`fsr` is the script runner that lives in your docs — not buried in JSON. 🚀

You know the drill 😤: you clone a repo, there's a `README.md` that vaguely gestures at some scripts, and a `package.json` full of cryptic one-liners. Nobody knows what to run. Nobody knows what anything does. You Slack someone. They don't know either. Someone runs the wrong thing. Staging goes down at 9am. ☠️

**`fsr` fixes this.** It collapses your documentation AND your scripts into a single file — `fscripts.md`. It's Markdown. It's human-readable. And it actually runs. 🎉

---

## 📦 install

One line for every OS — the installer picks the right build, verifies its SHA-256, and puts `fsr` on your PATH:

macOS / Linux (bash, zsh, fish):

```bash
curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.ps1 | iex
```

> ✅ Native builds for **Apple Silicon & Intel Macs, Linux x64 & ARM64 (static musl — works on any distro), Windows x64 & ARM64**.
> Re-run the same line to upgrade. Verify with `fsr -v`. No Node needed — unless you use plugins. 😄

Already use Node (18+)? Install it from npm instead:

```bash
npm i -g fscr
```

> Upgrade an npm install with `npm i -g fscr@latest`, not `fsr self-update`.

Prefer building from source? `cargo install --git https://github.com/agrublev/freedcamp-script-runner --branch Development`

---

## 🚀 get started in 3 commands

```bash
# 1️⃣ install fsr (see 📦 install above)
fsr generate         # ✨ imports your package.json scripts → fscripts.md
fsr                  # 🎯 colour dashboard — press a letter or / to search, then run
```

That's it. Your `package.json` scripts are now **documented, readable, and runnable** from a single Markdown file. No more mystery. No more Slack messages. No more broken staging environments. 🙌

---

## 🤔 what is fscripts.md?

`fscripts.md` is your **new source of truth**. 📖

It's a plain Markdown file where:

-   📝 Each script is a **heading**
-   💬 The **description** is prose right below it
-   ▶️ The actual **command** lives in a code block
-   🟰 The **docs** and the **runner** are the same file — always in sync

```markdown
## start:web
```

🌐 Starts the local dev server on port 3000. Run this first.

```bash
node server.js
```

## build:prod

🏗️ Full production build. Cleans dist/, compiles, minifies. Takes ~2 min.

```bash
npm run clean && npm run compile && npm run minify
```

---

## 🤯 full javascript blocks — yes, really

`fscripts.md` isn't just for bash. You can write **full executable JavaScript** right in your Markdown: 🔥

````markdown
## db:seed

🌱 Seeds the local database with test fixtures. Wipes existing data first — don't run on prod.

```javascript
import { seed } from "./db/seed.js";
await seed({ wipe: true });
```
````

Real Node.js. Executed directly. Documented inline. No extra files. 💥

---

## 🎮 commands

| command              | what it does                                                        |
| -------------------- | ------------------------------------------------------------------- |
| ⚡ `fsr`             | colour dashboard of every command + plugin: press its letter, or `/` to search |
| 🗂️ `fsr start`       | two-pane dashboard of your tasks by group (`1`-`9` pick a group)     |
| 🔍 `fsr list`        | fuzzy search across all tasks (type to filter, Tab completes)       |
| ▶️ `fsr run [task]`  | run a specific named task directly                                  |
| 🔗 `fsr run-s t1 t2` | run tasks sequentially, one after another                           |
| ⚡ `fsr run-p t1 t2` | run tasks in parallel, at the same time                             |
| ✨ `fsr generate`    | import `package.json` scripts → `fscripts.md`                       |
| 🪄 `fsr init`        | convert `package.json` scripts → `fscripts.md` (`--shims` points them at fsr, `--badge` adds a README badge, `--dev-dep` adds `fscr` to devDependencies) |
| 🔁 `fsr sync`        | add new `package.json` scripts to `fscripts.md` (`--check` fails CI when some are missing) |
| 🧾 `fsr list --json` | tasks as JSON (category, script, heading line) for editors and tools |
| 🛰️ `fsr mcp`         | MCP server: AI agents list and run your tasks (`list_tasks`, `run_task`) |
| 📋 `fsr toc`         | generate / update Table of Contents in `fscripts.md`                |
| 📂 `fsr toc-file`    | pick any `.md` file (interactive picker) and generate its TOC        |
| 📦 `fsr scripts`     | interactive picker for `package.json` scripts only                  |
| 🔐 `fsr encrypt`     | password-protect secret file(s)                                     |
| 🔓 `fsr decrypt`     | decrypt secret file(s)                                              |
| 🔒 `fsr encryption`  | interactive encrypt/decrypt menu                                    |
| 🚀 `fsr bump`        | bump version in `package.json` + beautify it                        |
| ⬆️ `fsr upgrade`     | upgrade all packages (respects `ignore-upgrade` list)               |
| 🔄 `fsr self-update` | download, verify, and install the latest fsr release                |
| 🩺 `fsr doctor`      | run diagnostics & health check                                      |
| 💻 `fsr completion`  | shell completions for bash, zsh, fish, powershell                   |
| 🌿 `fsr branch`      | validate you're not on dev, create a new branch                     |
| 🧹 `fsr clear`       | clear recent task history                                           |
| 💬 `fsr commit`      | stage + commit with AI-generated conventional commit messages        |
| 🔌 `fsr plugins`     | list all installed plugins (built-in and npm `fscr-plugin-*`)       |
| 👋 `fsr greet`       | install a shell greeting that reminds you to run `fsr` when `fscripts.md` is present |
| 🤖 `fsr agents`      | make Claude Code, Codex, Grok & co. read `fscripts.md` and its `# Agent Guide` ([details](#-ai-agents-claude-code-codex-grok)) |

### ⌨️ Interactive picker keys

`fsr` and `fsr start` open a two-pane colour dashboard: groups on the left, entries on the right, then the description, a shortcut bar and the exact command.

| key | does |
| --- | --- |
| `Enter` | run the selected entry (left pane: open its list) |
| `←` `→` / `Tab` | switch pane |
| `1`-`9` | jump to a group |
| a letter | run the command with that `[letter]` (`fsr` menu) |
| `/` | search every entry; in search `Tab` completes, `Esc` leaves |
| `y` | copy the command shown at the bottom |
| `?` | every shortcut |
| `Esc` | back to the `fsr` menu on a screen opened from it; quit elsewhere |
| `q` / `Ctrl+C` | quit |

`fsr list`, `fsr scripts` and the file pickers open straight in search. Colours follow your terminal: `NO_COLOR` turns them off, and `FSR_COLOR=none|16|256|truecolor` overrides both.


> ℹ️ `fsr -v` / `fsr --version` prints the installed `fscr` version.

> 🌍 **`--env <name>`** (alias `-e`) is a global flag that works with every command above. It restricts the visible and runnable tasks to a specific [environment profile](#-environment-profiles).

---

## ⚡ parallel & sequential execution

Run multiple scripts **at the same time** 🚀:

```bash
fsr run-p start:web start:desktop start:api
```

Or **one after another** 🔗:

```bash
fsr run-s lint test build
```

No extra config. No setup. Just works. ✅

---

## 🔐 encryption

Keep secrets safe without a third-party vault 🔒:

```bash
fsr encrypt    # 🔐 password-protect any file(s)
fsr decrypt    # 🔓 unlock them when you need them
```

Perfect for `.env` files, credentials, config secrets. Built right in. No extra tools needed. 🛡️

New files use the standard [age](https://age-encryption.org) format (scrypt + ChaCha20-Poly1305), so you can also decrypt them without fsr: `age -d -o config.json config.json.encrypted`. Files from older fsr versions still decrypt, with a warning to re-encrypt them. Details: [SECURITY.md](SECURITY.md).

---

## 🔌 plugins

`fsr` has a **plugin system** 🧩. Plugins hook into execution — fire logic **before or after** any script runs.

Perfect for:

-   🧹 Clearing cache before a build
-   📬 Sending notifications after deploy
-   📊 Logging execution time
-   🔍 Anything your workflow needs

Plugins show up right alongside built-in commands in the **interactive picker**. No extra steps. No ceremony. 🎉

### the plugin contract

A plugin is a folder with an `index.js` that exports a default plugin object:

```js
// .fsr/plugins/my-plugin/index.js
export default {
    name: "my-plugin",
    version: "1.0.0",
    description: "Does something great",

    async init(context) {
        // Hook into lifecycle events
        context.registerHook("post-task", async ({ taskName, duration, success }) => {
            context.logger.info(`[my-plugin] ${taskName} finished in ${duration}ms`);
        });

        // Register new fsr commands
        context.registerCommand({
            name: "my-cmd",
            description: "My custom command",
            handler: async (options, ctx) => {
                ctx.logger.success("Hello from my-plugin!");
            }
        });
    },

    // Optional: appear in the interactive picker
    async run(ctx) {
        ctx.logger.success("Running my-plugin interactively");
    }
};
```

### project-local plugins

Drop a plugin into `.fsr/plugins/<name>/index.js` in your project root — no config, no install step:

```
my-repo/
  .fsr/
    plugins/
      cache-cleaner/
        index.js   ← same export contract as above
```

Useful for repo-specific automation you don't want to publish. Committed to the repo alongside your code.

### npm plugins

Any npm package named `fscr-plugin-*` is **auto-discovered** at startup — no config needed. Just install it:

```bash
npm i fscr-plugin-notify
```

`fsr` picks it up automatically on next run. Same plugin contract.

### ai commit plugin

[`fscr-plugin-ai-commit`](https://www.npmjs.com/package/fscr-plugin-ai-commit) adds `fsr ai-commit`: a terminal UI where you check changed files, let AI split them into commits, then review and commit each one.

**Needs:** Node 24+ and an [OpenRouter](https://openrouter.ai/keys) API key.

1. Install it in your project (fsr finds plugins in the project's `node_modules`):

   ```bash
   npm i -D fscr-plugin-ai-commit
   ```

2. Check that fsr sees it:

   ```bash
   fsr plugins   # lists: [npm] ai-commit
   ```

3. Open it:

   ```bash
   fsr ai-commit              # this repo
   fsr ai-commit -C ../other  # another repo
   ```

   Or run bare `fsr` and pick **ai-commit** under 🧩 Plugins.

4. Press `i`. The first time, it asks for your OpenRouter key and saves it to `~/.gitpanel-cc/openrouter-api-key`. Or set `OPENROUTER_API_KEY` instead.

| Key | Does |
| --- | --- |
| `Space` / `a` | check a file or folder / check all |
| `Enter` | open the diff |
| `i` | ask AI to split the checked files into commits |
| `c` | commit the checked files with your own message |
| `q` | quit |

In the AI plan: `↑` `↓` pick a commit, `e` edit its message, `Enter` commit it, `A` commit all, `Esc` close. Nothing is committed until you press `Enter` or `A`.

Only file paths and short diff excerpts are sent to OpenRouter. Files that look like credentials (`.env`, keys) are left out.

> Not the same as the built-in `fsr commit`: that uses Claude (`ANTHROPIC_API_KEY`) and commits every group after one confirm. `fsr ai-commit` lets you pick the files and review each commit first.

### plugin storage

Plugins get persistent key-value storage scoped to their name, written to `.fscr/<plugin-name>/storage.json`:

```js
async init(context) {
    // Read previously saved data (returns {} if nothing saved yet)
    const data = context.getStorage();

    context.registerHook("post-task", async ({ taskName }) => {
        data.runs = (data.runs || 0) + 1;
        context.setStorage(data); // persists to disk
    });
}
```

### lifecycle hooks

| hook | when it fires |
| ---- | ------------- |
| `pre-task` | before any fsr command or plugin run starts |
| `post-task` | after any fsr command or plugin run completes successfully |
| `post-command` | after any plugin-registered command completes |
| `task-error` | when a command or plugin run throws |

### list installed plugins

```bash
fsr plugins
```

Shows all loaded plugins with their source (`[builtin]`, `[local]`, or `[npm]`) and description.

---

## 📋 table of contents

Your `fscripts.md` grows fast 📈. Keep it navigable:

```bash
fsr toc
```

Generates and updates a **Table of Contents** at the top of your `fscripts.md`. Auto-linked. Always current. ✅

Got other markdown docs? Pick any file with the interactive file picker:

```bash
fsr toc-file
```

Only `.md` files are accepted — pick anything else and the picker re-opens until you choose a markdown file (or cancel). 📂

Both commands are also available straight from the bare `fsr` interactive picker.

---

## 🧲 bring a package.json project over

```bash
fsr init --shims   # fscripts.md from your scripts; `npm run dev` now runs `fsr run dev`
fsr sync --check   # in CI: fail when a new package.json script isn't in fscripts.md
```

- Shims skip npm lifecycle scripts (`prepare`, `postinstall`, `pre*`/`post*` hooks), so `npm install` keeps working on machines without fsr.
- Bare `fsr` offers the same conversion once per repo. Answer "Never" to silence it; `CI=1` or `FSR_NO_NUDGE=1` turns it off.
- Extras live in [`integrations/`](integrations) (GitHub Action, Yarn plugin, devcontainer feature, Claude Code plugin, Cursor rule, Turborepo/Nx generators), [`editors/vscode`](editors/vscode) and [`packaging/`](packaging) (Homebrew, Scoop, winget, AUR, Nix).

---

## 🩺 doctor

Something broken? Run the doc 🏥:

```bash
fsr doctor            # 🔍 check system health
fsr doctor --fix      # 🔧 auto-fix where possible
fsr doctor --json     # 📊 output results as JSON (great for CI)
fsr doctor --verbose  # 🔬 show everything
```

---

## 🤖 AI agents (Claude Code, Codex, Grok…)

Make every coding agent you open in the folder read `fscripts.md`, so you can just say "start the app", "run the tests" or "release" and it runs the right task the way your team works.

```bash
fsr agents install    # 🔌 wire it up (run again any time: it only fixes what's missing)
fsr agents status     # 🔍 what's set up, what's missing (changes nothing)
fsr agents summary    # 📜 the quick summary agents show when they open
fsr agents uninstall  # 🧹 remove what fsr wrote (your own text stays)

fsr agents install --global    # 🌍 just the Claude Code hook, for every project (~/.claude/settings.json)
fsr agents uninstall --global  # 🧹 take it out again
```

`install` does four things:

| file                    | what fsr writes                                                                                     |
| ----------------------- | --------------------------------------------------------------------------------------------------- |
| `fscripts.md`           | an `# Agent Guide` section (only when missing): commits, branches, pull requests, which task answers "start the app" / "release" |
| `AGENTS.md`             | a short block: read `fscripts.md`, follow its `# Agent Guide`, run tasks with `fsr run <task>` (also in sequence, in parallel or per `--env`), offer to move `package.json` scripts into `fscripts.md`, open with a summary. Read by Codex, Grok, Cursor, Copilot, opencode, Amp and most other agents |
| `CLAUDE.md`             | `@AGENTS.md` and `@fscripts.md` imports, so Claude Code loads both files (the whole `fscripts.md`) into every session. Needed because it skips `AGENTS.md` whenever a `CLAUDE.md` exists, even in a parent folder |
| `.claude/settings.json` | a SessionStart hook: Claude Code shows the summary the moment a session opens (`--no-hook` to skip). Your other settings and hooks stay; the file is re-saved with sorted keys |

Add `--gemini` to also write `GEMINI.md` for Gemini CLI. fsr only edits the text between its `<!-- fsr:agents:start -->` markers and its own hook entry; everything else in those files stays yours. Bare `fsr agents` shows the status and offers to install (`-y` skips the question).

`--global` writes nothing in the project: it adds only the hook, to your own Claude Code settings (`$CLAUDE_CONFIG_DIR/settings.json` when that is set; a dotfiles symlink stays a symlink). Every folder with an `fscripts.md` then shows the summary on open and tells Claude where the rules are, even without `AGENTS.md`. Folders without one stay silent. Where a project has its own fsr hook, the global one steps aside, so you never see the summary twice. Your other settings stay, but the file is re-saved with sorted keys, and `uninstall --global` leaves it in place (as `{}` if nothing else was in it).

### the Agent Guide section

`# Agent Guide` is reserved: it's rules for agents, not a task group, so its `##` subsections never show up in the picker. The starter fsr writes detects your main branch and your start / test / build / release / deploy tasks. Edit it to match how you work:

```markdown
# Agent Guide

## Commits

Use Conventional Commits (`feat:`, `fix:`, `docs:`…) with a short imperative subject. Commit only when the user asks.

## Branches

Never commit directly to `main`. Start every new feature or fix on its own branch off `main`, named `feat/<topic>` or `fix/<topic>`.

## Pull requests

Open a pull request into `main` when a branch is ready, and never merge it yourself.

## Running tasks

Run tasks with `fsr run <task>`. When the user asks to:

- start the app: `fsr run start:web`
- release: `fsr run release` (only when asked)
```

### the summary on open

| agent       | when you see the summary                                                                 |
| ----------- | ---------------------------------------------------------------------------------------- |
| Claude Code | the moment a new session opens (SessionStart hook), and again after `/clear`; not on `--resume` / `--continue` |
| Codex, Grok, Gemini, others | at the top of the agent's first reply (they wait for your first message) |

> ℹ️ Agents load project files and hooks only once you trust the folder (each agent asks on first launch). The hook runs `fsr --agents-hook` and stays silent when `fsr` isn't installed or is too old to know it.
>
> ℹ️ Using nested `AGENTS.md` files in subfolders (monorepos)? Claude Code skips every `AGENTS.md` once a `CLAUDE.md` exists above it, so add a `CLAUDE.md` with `@AGENTS.md` next to each of them.
>
> ℹ️ Starting Claude Code in a subfolder? It asks once to **allow external CLAUDE.md imports** (the root `CLAUDE.md` imports files outside that subfolder). Choose yes, or it won't load `AGENTS.md` and `fscripts.md`.
>
> ℹ️ Already have a task named `agents`? Run it with `fsr run agents`.

---

## 😤 why not just use package.json?

`package.json` scripts have **four problems**:

| problem            | reality                                          |
| ------------------ | ------------------------------------------------ |
| 😵 **Invisible**   | cryptic one-liners with zero explanation         |
| 🏝️ **Isolated**    | docs live somewhere else — or nowhere at all     |
| 🚧 **Inflexible**  | no prose, no full scripts, no real structure     |
| 🕵️ **A black box** | every new teammate asks the exact same questions |

`fsr` doesn't replace `package.json`. It makes it **irrelevant as an interface**. 😎

You write in Markdown. Humans read it. `fsr` runs it.

---

## 📝 the fscripts.md format

````markdown
# 🗂️ Group Name

## script-name

Description of what this does, when to run it, any gotchas. ✍️

```bash
your-command --here
```
````

## another-script

```javascript
// 🟨 full Node.js — executed directly
import { deploy } from "./scripts/deploy.js";
await deploy("staging");
```

-   🗂️ **Groups** = top-level `#` headings
-   ▶️ **Tasks** = `##` headings (the script name)
-   💬 **Docs** = prose between the heading and code block
-   🔥 **Runner** = the code block itself (`bash` or `javascript`)
-   🌍 **Env boundary** = `## [env:name]` heading — tags all subsequent tasks in the group with that environment profile (see [environment profiles](#-environment-profiles))

---

## 🌍 environment profiles

Different environments — same `fscripts.md`. Use `## [env:name]` headers inside any group to tag tasks to a specific deployment target, then pass `--env <name>` to surface only those tasks.

### syntax

Add an `## [env:name]` heading anywhere inside a `#` group. Every `##` task that follows it (until the next `## [env:…]` header or the next `#` group) inherits that environment tag:

````markdown
# Deployment

## [env:staging]

## deploy:api

Deploy the API to the staging cluster.

```bash
node deploy.js --env staging
```

## deploy:web

```bash
node web.js --env staging
```

## [env:production]

## deploy:api

Deploy the API to the production cluster.

```bash
node deploy.js --env production
```
````

### using `--env`

Pass `--env <name>` (alias `-e`) to **any** `fsr` command. Only tasks tagged with that profile are shown or executed. Tasks defined before any `## [env:…]` header (i.e. with no profile) are excluded when `--env` is set.

```bash
fsr --env staging          # 🎯 interactive picker — staging tasks only
fsr start --env staging    # 🗂️  browse staging tasks by category
fsr list --env production  # 🔍 fuzzy-search production tasks
fsr run deploy:api --env staging   # ▶️  run the staging variant of deploy:api
fsr run-s deploy:api deploy:web --env staging  # 🔗 sequential, staging only
fsr run-p deploy:api deploy:web --env staging  # ⚡ parallel, staging only
```

The `--env` flag is **global**: it works on every command that reads `fscripts.md`.

#### shorthand aliases

`--prod` and `--dev` are convenience shortcuts that are resolved before yargs parses the command. They map to `--env production` and `--env development` respectively:

```bash
fsr --prod                          # equivalent to: fsr --env production
fsr --dev                           # equivalent to: fsr --env development
fsr run deploy:api --prod           # runs deploy:api with env=production
```

These shortcuts also normalise the `prod` / `dev` shortnames when used with `--env`:

```bash
fsr --env prod    # resolved to: fsr --env production
fsr --env dev     # resolved to: fsr --env development
```

### behaviour at a glance

| scenario | result |
| -------- | ------ |
| No `--env` flag | all tasks returned (env-tagged and plain alike) |
| `--env staging` | only tasks under `## [env:staging]` blocks |
| New `#` group heading | env resets to none for tasks in that group |
| Same task name in two env sections | both preserved; `--env` picks the right one |
| `--env unknown` | empty result — no tasks, no error |

### worked example

```markdown
# Deploy

## build

Build the project (no env tag — always available).

```bash
npm run build
```

## [env:staging]

## push

Push image to staging registry.

```bash
docker push registry/myapp:staging
```

## [env:production]

## push

Push image to production registry.

```bash
docker push registry/myapp:production
```
```

```bash
fsr run push --env staging     # runs: docker push registry/myapp:staging
fsr run push --env production  # runs: docker push registry/myapp:production
```

---

## 🆚 fsr vs. the alternatives

|                              | `fsr` | raw `package.json` | Makefile | nx / turbo |
| ---------------------------- | ----- | ------------------ | -------- | ---------- |
| 📖 Human-readable docs       | ✅    | ❌                 | 😬       | ❌         |
| ▶️ Run from Markdown         | ✅    | ❌                 | ❌       | ❌         |
| 🟨 Full JS script blocks     | ✅    | ❌                 | ❌       | ❌         |
| ⚡ Parallel execution        | ✅    | ⚠️                 | ⚠️       | ✅         |
| 🔐 Built-in encryption       | ✅    | ❌                 | ❌       | ❌         |
| 🎮 Interactive picker        | ✅    | ❌                 | ❌       | ❌         |
| 🔌 Plugin system (npm-based) | ✅    | ❌                 | ❌       | ✅         |
| 🌍 Environment profiles      | ✅    | ❌                 | ❌       | ⚠️         |
| 📦 Zero config               | ✅    | ✅                 | ❌       | ❌         |
| 🚀 3-command onboarding      | ✅    | ❌                 | ❌       | ❌         |

---

## 💡 pro tips

-   🔄 Run `fsr generate` on any existing repo — instant `fscripts.md` from your `package.json`
-   🎯 Just type `fsr` — the interactive picker means you never have to memorize a command name
-   🟨 Use `javascript` blocks for scripts that need real logic — imports, async, conditionals
-   🔌 Build a plugin to clear cache before every run — set it once, forget it forever
-   📦 Publish a plugin as `fscr-plugin-<name>` on npm — anyone who installs it gets it auto-loaded
-   📋 Run `fsr toc` after adding new scripts — keeps your `fscripts.md` navigable
-   🩺 Run `fsr doctor` when something feels off — it'll tell you what's wrong
-   💬 Run `fsr commit` to stage and commit with AI-written conventional commit messages
-   🤖 Run `fsr agents install` once, then tell Claude Code, Codex or Grok "start the app": they follow your `# Agent Guide`
-   🌍 Use `## [env:staging]` / `## [env:production]` sections and `fsr --env staging` in CI — one `fscripts.md`, zero duplicated scripts

---

## 📄 license

MIT 🎉

---

_⚡ Built by the [Freedcamp](https://freedcamp.com) team. Battle-tested on our own repos before unleashing it on yours. We eat our own cooking. 🍳_


### Similar
- https://github.com/egoist/maid
- https://github.com/joerdav/xc
## Installation reference

macOS / Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.ps1 | iex
```

The installer downloads the right binary from the latest [GitHub Release](https://github.com/agrublev/freedcamp-script-runner/releases), verifies its SHA-256, and installs to `~/.local/bin` (Windows: `%LOCALAPPDATA%\Programs\fsr`, added to PATH). It supports Intel and Apple Silicon Macs, Linux x64 and ARM64, and Windows x64 and ARM64. Pin a version with `FSR_VERSION=v7.7.3`, set a custom install directory with `FSR_INSTALL_DIR`, or re-run the same command to upgrade.

npm (any OS, needs Node 18+):

```bash
npm i -g fscr
```

This installs the same binary for your platform, so don't use `--omit=optional`. Upgrade with `npm i -g fscr@latest`.

Installs made with the scripts above (not npm) can update themselves without re-running an installer:

```bash
fsr self-update
```

Use `fsr self-update --yes` for non-interactive automation. It downloads the matching release asset, verifies its SHA-256 checksum, and replaces the current binary in place.

From source (needs Rust): `cargo install --git https://github.com/agrublev/freedcamp-script-runner --branch Development`

The core CLI needs no Node runtime, unless you install it from npm. Plugins run in Node and need Node 22+ installed.

Maintainers: pushing a `v*` tag runs `.github/workflows/release-rust.yml`, which builds all platforms and publishes the release with SHA-256 checksums.

## Building the Rust version

Requires Rust stable (install via [rustup](https://rustup.rs)).

```bash
cargo build --release        # binary at target/release/fsr
cargo test                   # unit + integration tests
cargo clippy -- -D warnings  # lint
./target/release/fsr --help
```

Optional: `cargo install --path .` puts `fsr` on your PATH. Set `FSR_SECRET` to skip the secret key screen. Plugins use the embedded JavaScript host and still require Node 22+.
