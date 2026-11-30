# setup-fsr

Installs [fsr](https://fscr.one) on a GitHub Actions runner (Linux, macOS, Windows) and puts it on `PATH`. The download is checked against its SHA-256 checksum.

```yaml
steps:
  - uses: actions/checkout@v4
  - uses: agrublev/freedcamp-script-runner/setup-fsr@v7.8.0
  - run: fsr run test
```

Pin the tag to the fsr release you want the action from. To install a different fsr version than the action's own, pass it:

```yaml
  - uses: agrublev/freedcamp-script-runner/setup-fsr@v7.8.0
    with:
      version: v7.8.0   # default: latest
```

Plugins in the repository (`.fsr/plugins`) do not load in CI until you allow them: set `FSR_ALLOW_PLUGINS: "1"` in the job's `env`.
