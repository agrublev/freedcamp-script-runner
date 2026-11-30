# fscr: the npm launcher for fsr

fsr is a Markdown task runner: write the task once, and people and coding agents both run it. It is a native Rust binary. This package is a small launcher for it.

```sh
npx fscr init        # or: bunx fscr init
npx fscr run hello
```

Installed globally (`npm i -g fscr`, `bun add -g fscr`), the command is `fsr`.

On the first run the launcher downloads the fsr build for your OS and CPU from the [GitHub Release](https://github.com/agrublev/freedcamp-script-runner/releases) with the same version as this package, checks its SHA-256, and keeps it in `~/.fsr/npm/<version>/`. Nothing runs at install time.

| Variable | What it does |
|---|---|
| `FSR_VERSION` | Run another release, for example `7.7.4` |
| `FSR_NPM_CACHE` | Keep the binaries somewhere else than `~/.fsr/npm` |
| `FSR_BASE_URL` | Download from a mirror |

Versions before 8 of this package were the original Node CLI. For other ways to install (one-line installer, Homebrew, Scoop, cargo) see <https://fscr.one/docs/install/>.

Docs: <https://fscr.one/docs/> · Source: <https://github.com/agrublev/freedcamp-script-runner>
