# fsr for VS Code

Run the tasks in your `fscripts.md` with [fsr](https://github.com/agrublev/freedcamp-script-runner).

<!-- TODO: screenshots (CodeLens, status bar quick pick) -->

## Features

- **CodeLens**: "Run" and "Run in terminal" above each `## task` heading in `fscripts.md`. Runs `fsr run <name>` in a terminal named `fsr`.
- **Tasks**: type `fsr` in `tasks.json`, or use Terminal > Run Task.
- **Status bar**: `fsr` appears when an `fscripts.md` exists; click to pick a task.
- **Convert**: `fsr: Convert package.json scripts to fscripts.md` runs `fsr init`. You are offered this once per folder that has package.json scripts and no `fscripts.md`.
- **Install help**: if `fsr` is missing, buttons install it via npm (`npm i -g fscr`) or the install script.

## Settings

| Setting | Default | Meaning |
| --- | --- | --- |
| `fsr.path` | `fsr` | Path to the fsr executable |

## Requirements

`fsr` on your PATH (`npm i -g fscr`). Tasks are read with `fsr list --json`; older versions fall back to a built-in parser.

## License

MIT
