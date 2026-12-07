# Install fsr with mise or asdf

Release assets are `fsr-<linux|macos|windows>-<x64|arm64>.tar.gz` (`.zip` on Windows) on
[GitHub Releases](https://github.com/agrublev/freedcamp-script-runner/releases). mise picks the one for your OS and CPU.

## mise (recommended: github backend)

```bash
mise use -g github:agrublev/freedcamp-script-runner
mise exec -- fsr --version
```

Pin a version (the tag without the leading `v`):

```bash
mise use -g github:agrublev/freedcamp-script-runner@7.7.4
```

Per project, in `mise.toml`:

```toml
[tools]
"github:agrublev/freedcamp-script-runner" = "latest"
```

If mise cannot find the executable inside the archive, name it:

```toml
[tools."github:agrublev/freedcamp-script-runner"]
version = "latest"
asset_pattern = "fsr-linux-x64.tar.gz"   # only if autodetection picks wrongly; one value per platform
```

## mise (ubi backend, deprecated)

The `ubi:` backend still works but mise prints a deprecation warning and removes it in mise 2027.1.0.
Its `exe` option names the binary (the repo is called `freedcamp-script-runner`, the binary is `fsr`):

```bash
mise use -g 'ubi:agrublev/freedcamp-script-runner[exe=fsr]'
```

```toml
[tools]
"ubi:agrublev/freedcamp-script-runner" = { version = "latest", exe = "fsr" }
```

## asdf

There is no fsr asdf plugin. Options:

- Use mise (it reads `.tool-versions` too and can install from the `github:` backend).
- Skip a version manager: `curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh`
  (pin with `FSR_VERSION=v7.7.4`, change the folder with `FSR_INSTALL_DIR`).

## Status

Syntax checked against the mise docs (github and ubi backend pages). Not run: mise is not installed on the machine that wrote this.
The archive holds `fsr-<os>-<arch>/fsr`; confirm mise finds the `fsr` executable (`mise exec -- fsr --version`).
