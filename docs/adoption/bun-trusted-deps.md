# Bun trustedDependencies: not needed

Bun does not run dependency lifecycle scripts (`postinstall` etc.) unless the package is listed in the project's `trustedDependencies` (or is on Bun's built-in default trusted list). Packages that download a binary in `postinstall` therefore break under Bun until users opt in.

If the npm package ships fsr through `optionalDependencies`, this does not apply:

- The main package declares one optional dependency per platform (for example `@scope/fsr-darwin-arm64`), each with `os` and `cpu` fields. The package manager installs only the one matching the machine and skips the rest.
- Each platform package already contains the binary in its tarball. Nothing is downloaded or compiled at install time.
- The main package's launcher (`bin` entry) only resolves and execs that binary at run time.
- So there is **no `postinstall` script**, nothing for Bun to block, and **no request to the Bun team and no `trustedDependencies` entry is needed**. This is the same pattern esbuild, swc and biome use.

Checks before relying on this:

1. `npm/` packages must have no `scripts.postinstall`/`install`/`preinstall`. Verify: `grep -rn '"\(post\|pre\)\?install"' npm/*/package.json`.
2. Test in a clean dir: `bun add <pkg> && bunx fsr -v`.
3. Do not make the launcher fall back to a download-on-first-run without telling users; that reintroduces the problem in a different form.

Note: `--ignore-scripts` installs and Bun both work for the same reason. If optional dependencies are disabled (`--no-optional`), the launcher should print a clear error naming the missing platform package.
