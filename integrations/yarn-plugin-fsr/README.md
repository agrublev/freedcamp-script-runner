# yarn-plugin-fsr

Yarn Berry (v4) plugin for [fsr](https://github.com/agrublev/freedcamp-script-runner).

- `yarn fsr [args]` runs `fsr` (for example `yarn fsr run test`, `yarn fsr list`).
  If fsr is not installed it prints how to install it and exits 1.
- `yarn fsr-init [args]` runs `fsr init` (convert package.json scripts into `fscripts.md`).
- After `yarn install`, if `package.json` has scripts and there is no `fscripts.md`,
  it prints one hint line. At most once per project (marker file `.yarn/fsr-hint`),
  never when the `CI` env var is set.

The plugin does not bundle fsr. Install the binary separately (see the main Readme).

## Install

```bash
yarn plugin import https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/integrations/yarn-plugin-fsr/bundles/@yarnpkg/plugin-fsr.js
```

This copies the file into `.yarn/plugins/@yarnpkg/` and registers it in `.yarnrc.yml`.
Commit both. Local file instead: add `- ./path/plugin-fsr.js` under `plugins:` in `.yarnrc.yml`.

## Verified

Loaded with Yarn 4.9.2 via `.yarnrc.yml` `plugins:`: `yarn fsr --version` runs fsr,
the hint prints once after `yarn install`, is silent with `CI=1`, and a missing fsr
prints the install message with exit 1. `yarn plugin import <url>` was not run (needs the file pushed).

## Notes

Hand-written CommonJS in the `module.exports = { name, factory }` format.
It `require`s only modules Yarn provides to plugins (`@yarnpkg/cli`, `@yarnpkg/fslib`, `clipanion`),
so it needs no build step. Hook used: `afterAllInstalled(project)`.
