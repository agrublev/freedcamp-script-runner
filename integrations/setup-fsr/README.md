# setup-fsr

GitHub Action that installs [fsr](https://github.com/agrublev/freedcamp-script-runner)
from GitHub Releases, verifies the SHA-256, caches it and adds it to `PATH`.
Works on `ubuntu`, `macos` and `windows` runners (x64 and arm64).

```yaml
steps:
  - uses: actions/checkout@v4
  - uses: agrublev/freedcamp-script-runner/integrations/setup-fsr@Development
    with:
      check-sync: true   # fail if package.json scripts are missing from fscripts.md
  - run: fsr run test
```

## Inputs

| input | default | what it does |
| --- | --- | --- |
| `version` | `latest` | release tag, `v7.7.4` or `7.7.4` |
| `check-sync` | `false` | runs `fsr sync --check` (exit 1 lists missing scripts) |
| `doctor` | `false` | runs `fsr doctor` |
| `working-directory` | `.` | folder that holds `fscripts.md` |

## Outputs

`version` (tag installed), `cache-hit`.

## How it works

1. Resolves the tag (`latest` via the `/releases/latest` redirect, no API token needed).
2. `actions/cache` restores `$RUNNER_TEMP/fsr-bin/<tag>`, keyed on OS, arch and tag.
3. On a miss: downloads `fsr-<os>-<arch>.tar.gz` (`.zip` on Windows) and its `.sha256`, fails on mismatch.
4. Appends the folder to `$GITHUB_PATH`.

## Publishing to the Marketplace

A Marketplace listing needs `action.yml` at the **root of its own public repo**
(this subfolder works for `uses:` but cannot be listed). To list it:

1. Create a repo such as `agrublev/setup-fsr` and copy `action.yml` and this README to its root.
2. Tag a release (`v1`), tick "Publish this Action to the GitHub Marketplace" on the release page.
3. Update `uses:` in `integrations/github-workflows/*.yml` to `agrublev/setup-fsr@v1`.
