# Security Policy

## Reporting a vulnerability

Please report security issues privately by emailing **agrublev@gmail.com** rather than
opening a public issue. Include a description of the problem, the affected `fsr` version,
and a minimal reproduction if you have one.

You'll receive an acknowledgement within a reasonable window, and we'll work with you on a
fix and disclosure timeline.

## Encryption note

`fsr encrypt` and `fsr encryption` write a standard **age** passphrase file in ASCII
armor (`-----BEGIN AGE ENCRYPTED FILE-----`): scrypt key derivation with work factor 18
(N=2^18, about 256 MiB of memory) and ChaCha20-Poly1305. The file is **authenticated**:
a wrong password or any change to the file is rejected. fsr refuses files that ask for
a work factor above 18, before running scrypt.

Older files still decrypt with no flag, but their formats are weak and fsr prints a
warning for them:

- **v1** (`U2FsdGVkX1…` base64): AES-256-CBC with OpenSSL `EVP_BytesToKey` (one round
  of MD5). Unauthenticated, and the key derivation is fast to brute-force.
- **legacy** (hex): AES-192-CBC with scrypt and a fixed salt. Unauthenticated.

To upgrade a file: `fsr decrypt` it, then `fsr encrypt` it again. The old ciphertext
stays in git history, so then also change the password and rotate the secrets inside.

Set `FSR_REQUIRE_V2=1` (for example in CI, once every file is upgraded) to refuse v1 and
legacy files.

The new files no longer need fsr: `age -d -o config.json config.json.encrypted` decrypts
them with the [age](https://age-encryption.org) CLI.

Encryption does not make a weak password strong: anyone who can read the repo can try
passwords offline. Use a long, random password. For high-threat secrets, use a
dedicated secrets manager.
