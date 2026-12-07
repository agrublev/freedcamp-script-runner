# Agent instructions

<!-- fsr:agents:start · managed by `fsr agents install`; edit fscripts.md instead -->
## Tasks and workflow: fscripts.md

This project keeps its runnable tasks and its workflow rules in [`fscripts.md`](fscripts.md), run by [fsr](https://github.com/agrublev/freedcamp-script-runner).

- **Session start:** when you are the main agent in an interactive session with a person (not a subagent, and not a one-shot run such as `codex exec` or `claude -p`), open your first reply with a quick summary of `fscripts.md` (8 lines at most): the task groups with their main tasks, then the rules from its `# Agent Guide` section. Skip it when the conversation already has fsr's session-start summary.
- **Read `fscripts.md` before you start the app, run tests or builds, commit, branch, open a pull request, release or deploy**, unless it is already in your context. Follow its `# Agent Guide` section: it overrides your defaults.
- **Tasks:** every other `## name` heading in `fscripts.md` is a task and the code block under it is its script. Run tasks with `fsr run <name>` from the folder that holds `fscripts.md` (`fsr list --plain` lists them) instead of retyping their commands. When the user asks to start the app, test, build, release or deploy, run the matching task.
- **Several tasks:** `fsr run-s <a> <b>` runs them in order and stops at the first failure; `fsr run-p <a> <b>` runs them together.
- **Environments:** tasks under a `## [env:name]` heading belong to that environment. Run one with `--env <name>` (shortcuts: `--prod`, `--dev`), which hides every task outside it.
- **Long-running tasks** (dev servers, watchers) never exit: run them in the background.
- **New or changed task:** under a fitting `# Group` in `fscripts.md`, write `## name`, a short description and a `bash` or `javascript` block. If the file has a table of contents, update it with `fsr toc`.
- **Offer to move `package.json` scripts.** Whenever you add a script to `package.json`, or see one there that `fscripts.md` lacks, offer to move it and say why in a line or two: in `fscripts.md` the command sits next to its description and runs with `fsr run <name>`. Offer once per conversation, not again after a no, and never move one unasked. After a yes: add the task as above, remove the old entry and update its callers (`npm run <name>` becomes `fsr run <name>`). Leave in `package.json` lifecycle scripts (`prepare`, `postinstall`, `pre…`, `post…`) and scripts that CI or other tools call by name. Don't use `fsr generate` for this: it overwrites `fscripts.md`.
- **Checks:** `fsr doctor --json` diagnoses the setup, `fsr plugins` lists plugins, `fsr agents status` shows the agent setup, `fsr --help` lists everything this version has.
- **Only when the user asks:** `fsr upgrade` (packages), `fsr doctor --fix`, `fsr self-update --yes`, `fsr encrypt <file>` / `fsr decrypt <file>` (the password comes from `FSR_SECRET`: without it they need a terminal; never invent or print it), `fsr deploy --files <path> --subdomain <name>` (the built-in surge.sh deploy; a task named `deploy` is `fsr run deploy`).
- **Interactive fsr commands** (`fsr` alone, `fsr start`, `fsr scripts`, `fsr commit`, `fsr bump`, `fsr branch`, `fsr encryption`, `fsr toc-file`) need a terminal: don't run them. Use `fsr run <name>`, and git for commits and branches.
- **No `fsr`?** Run the task's code block yourself from that folder, with `node_modules/.bin` on your PATH: `bash` blocks in a shell, `javascript` blocks with `node`.
<!-- fsr:agents:end -->
