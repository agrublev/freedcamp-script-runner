# Security Policy

## Reporting a vulnerability

Please report security issues privately by emailing **agrublev@gmail.com** rather than
opening a public issue. Include a description of the problem, the affected `fsr` version,
and a minimal reproduction if you have one.

You'll receive an acknowledgement within a reasonable window, and we'll work with you on a
fix and disclosure timeline.

## Supported versions

Security fixes go into the latest release. Update with `fsr self-update`.

## What fsr runs and sends

- **Tasks are code.** `fsr run <task>` runs the code block under that heading with your permissions, like `make` or `npm run`. Read an `fscripts.md` you did not write before running it. `fsr run <task> --dry-run` prints the command without running it.
- **Plugins need your trust.** Plugins in `.fsr/plugins/` and `node_modules/fscr-plugin-*` come with the repository. fsr loads them only after you trust the folder (`fsr plugins trust`, the prompt on a terminal, `--allow-plugins` or `FSR_ALLOW_PLUGINS=1`), and asks again when a plugin file changes.
- **No telemetry.** fsr sends nothing anywhere, with two exceptions that you start yourself: `fsr self-update` downloads a release from GitHub, and `fsr commit` sends your diff to the Anthropic API when `ANTHROPIC_API_KEY` is set. `fsr commit` first shows the host, the model and the size of what it sends, and asks. It never sends the contents of files that look like secrets (`.env`, `*.pem`, `*.key`…), and it refuses a plain `http://` API address unless it is on your own machine.
- **Downloads are checked.** `install.sh`, `install.ps1` and `fsr self-update` compare the download with its SHA-256 checksum and stop when they differ or the checksum is missing. Release files also carry a GitHub build attestation: `gh attestation verify fsr-linux-x64.tar.gz --repo agrublev/freedcamp-script-runner`.

## Encryption note

`fsr encrypt` writes format **v2**: the key comes from **scrypt** (N = 2^17, r = 8, p = 1, a random 16-byte salt) and the file is encrypted with **XChaCha20-Poly1305**. A wrong password or a changed file is detected and nothing is written.

Files written by fsr 7.7.4 and earlier use **AES-256-CBC** with OpenSSL's single-round **MD5** key derivation and no integrity check. fsr still decrypts them, and says so when it does. Re-encrypt them with `fsr encrypt` to move them to v2.

Your password is the limit of either format: use a long random one. `fsr encrypt` is meant for small secrets committed next to the code. For anything that needs rotation, audit logs or per-person access, use a secrets manager.
