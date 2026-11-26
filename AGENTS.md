# Agent instructions

<!-- fsr:agents:start · managed by `fsr agents install`; edit fscripts.md instead -->
## Tasks and workflow: fscripts.md

This project keeps its runnable tasks and its workflow rules in [`fscripts.md`](fscripts.md), run by [fsr](https://github.com/agrublev/freedcamp-script-runner).

- **Session start:** when you are the main agent in an interactive session with a person (not a subagent, and not a one-shot run such as `codex exec` or `claude -p`), open your first reply with a quick summary of `fscripts.md` (8 lines at most): the task groups with their main tasks, then the rules from its `# Agent Guide` section. Skip it when the conversation already has fsr's session-start summary.
- **Read `fscripts.md` before you start the app, run tests or builds, commit, branch, open a pull request, release or deploy**, unless it is already in your context. Follow its `# Agent Guide` section: it overrides your defaults.
- **Tasks:** every other `## name` heading in `fscripts.md` is a task and the code block under it is its script. Run tasks with `fsr run <name>` from the folder that holds `fscripts.md` (`fsr list --plain` lists them) instead of retyping their commands. When the user asks to start the app, test, build, release or deploy, run the matching task.
- **Long-running tasks** (dev servers, watchers) never exit: run them in the background.
- **Interactive fsr commands** (`fsr` alone, `fsr start`, `fsr commit`, `fsr bump`…) need a terminal: don't run them. Use `fsr run <name>`, and git for commits.
- **No `fsr`?** Run the task's code block yourself from that folder, with `node_modules/.bin` on your PATH: `bash` blocks in a shell, `javascript` blocks with `node`.
<!-- fsr:agents:end -->
