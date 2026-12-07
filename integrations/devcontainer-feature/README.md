# fsr devcontainer Feature

Installs [fsr](https://github.com/agrublev/freedcamp-script-runner) (SHA-256 verified) into `/usr/local/bin`.
Linux, x64 and arm64.

```json
{
  "features": {
    "ghcr.io/agrublev/freedcamp-script-runner/fsr:1": { "version": "latest" }
  }
}
```

Option `version`: `latest` (default), `v7.7.4` or `7.7.4`.

## Test locally

```bash
cd integrations/devcontainer-feature
devcontainer features test -f fsr -i mcr.microsoft.com/devcontainers/base:ubuntu .
```

## Publish to ghcr.io

`devcontainers/action` expects `src/<feature>/` at the repo root of a repo it runs in, with its own
workflow. Either copy `src/` and `test/` to a dedicated repo (for example `agrublev/devcontainer-features`),
or point `base-path-to-features` at this folder. Workflow:

```yaml
name: Release devcontainer features
on:
  workflow_dispatch:
permissions:
  contents: read
  packages: write
jobs:
  deploy:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: devcontainers/action@v1
        with:
          publish-features: "true"
          base-path-to-features: integrations/devcontainer-feature/src
          generate-docs: "false"
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

After the first publish, open the package on GitHub (Packages) and set its visibility to **public**,
otherwise nobody can pull it. Bump `version` in `devcontainer-feature.json` for every release.
