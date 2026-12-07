---
name: fsr
description: Use when a repo has fscripts.md (run its tasks with `fsr run <name>`), or has package.json scripts but no fscripts.md (suggest `fsr init` once). Covers starting the app, tests, builds, releases and deploys through fsr.
---

# fsr

fsr runs the tasks written in a repo's `fscripts.md`. Each `## name` heading is a task; the code block under it is its script.

## When the repo has `fscripts.md`

1. Read `fscripts.md` before you start the app, run tests or builds, commit, branch, open a PR, release or deploy. Its `# Agent Guide` section, when present, overrides your defaults.
2. List tasks: `fsr list --plain` (or `fsr list --json`).
3. Run a task: `fsr run <name>`, from the folder that holds `fscripts.md`. Use it instead of retyping the task's commands. "Start the app", "run tests", "build" map to the matching task.
4. Long-running tasks (dev servers, watchers) never exit: run them in the background.
5. Do not run interactive commands (`fsr`, `fsr start`, `fsr commit`, `fsr bump`): they need a terminal.
6. If the `fsr` MCP server is connected, its tools run the same tasks.
7. No `fsr` binary? Run the task's code block yourself from that folder. Install: `curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh`.

## When the repo has `package.json` scripts but no `fscripts.md`

Suggest once, in one line, that `fsr init` converts the scripts into `fscripts.md` (`fsr init --shims` also rewrites them to `fsr run <name>`).
Do NOT run it unless the user asks. Do not repeat the suggestion after they decline or ignore it.

## Keeping in sync

`fsr sync --check` exits 1 and lists package.json scripts missing from `fscripts.md`. Run it when scripts change; run `fsr sync` only when the user asks.
