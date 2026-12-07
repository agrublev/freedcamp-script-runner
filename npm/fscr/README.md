# fscr

Native `fsr` (freedcamp-script-runner) installed through npm. Runs the tasks in your `fscripts.md`.

```sh
npx fscr init
bunx fscr
pnpm dlx fscr
yarn dlx fscr
npm i -g fscr   # gives you `fsr` and `fscr`
```

The binary ships in a per-platform package (`fscr-<os>-<cpu>`, installed as an optional
dependency). No install scripts run, so pnpm 10 and Bun work out of the box.

No binary for your platform? Use the installer:

```sh
curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh
```

Docs: https://github.com/agrublev/freedcamp-script-runner
