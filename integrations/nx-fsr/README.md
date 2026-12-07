# nx-fsr

Minimal Nx plugin. One generator, `init`, runs `fsr init --yes` in the workspace root
(converts package.json scripts into `fscripts.md`). Needs the [fsr binary](https://github.com/agrublev/freedcamp-script-runner#install).

```bash
npm i -D nx-fsr
nx g nx-fsr:init            # add --shims to rewrite scripts to `fsr run <name>`
```

Publish: `cd integrations/nx-fsr && npm publish` (check the name `nx-fsr` is free, or rename to a scope).
