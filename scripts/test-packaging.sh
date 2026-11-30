#!/bin/sh
# Checks the release helpers: the notes come from CHANGELOG.md and every
# package template is filled (no @PLACEHOLDER@ left, valid JSON).
set -eu
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM
fail() { echo "FAIL: $1" >&2; exit 1; }

# A fake release folder: one checksum file per asset.
i=1
for a in fsr-macos-arm64.tar.gz fsr-macos-x64.tar.gz fsr-linux-arm64.tar.gz fsr-linux-x64.tar.gz fsr-windows-x64.zip fsr-windows-arm64.zip; do
  printf '%064d  %s\n' "$i" "$a" >"$tmp/$a.sha256"
  i=$((i + 1))
done
sh scripts/packaging.sh v9.8.7 "$tmp" "$tmp/out" >/dev/null
for f in fsr.rb fsr.json winget-Freedcamp.fsr.version.yaml winget-Freedcamp.fsr.installer.yaml winget-Freedcamp.fsr.locale.en-US.yaml; do
  [ -s "$tmp/out/$f" ] || fail "$f was not written"
  if grep -q '@[A-Z0-9_]*@' "$tmp/out/$f"; then fail "$f still has a placeholder"; fi
  grep -q '9\.8\.7' "$tmp/out/$f" || fail "$f does not mention the version"
done
grep -q "$(printf '%064d' 1)" "$tmp/out/fsr.rb" || fail "fsr.rb lacks the macOS arm64 checksum"
grep -q "$(printf '%064d' 5)" "$tmp/out/fsr.json" || fail "fsr.json lacks the Windows x64 checksum"
grep -q "$(printf '%064d' 6)" "$tmp/out/winget-Freedcamp.fsr.installer.yaml" || fail "winget lacks the Windows arm64 checksum"
if command -v node >/dev/null 2>&1; then
  node -e 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"))' "$tmp/out/fsr.json" || fail "fsr.json is not valid JSON"
fi
# A missing checksum must stop the script, not write a half-filled manifest.
rm "$tmp/fsr-linux-x64.tar.gz.sha256"
if sh scripts/packaging.sh 9.8.7 "$tmp" "$tmp/out2" >/dev/null 2>&1; then fail "packaging.sh ignored a missing checksum"; fi

# Release notes: a released version prints its own section only.
notes="$(sh scripts/release-notes.sh 7.7.4)"
echo "$notes" | grep -q 'fsr self-update' || fail "notes for 7.7.4 lack its changelog text"
if echo "$notes" | grep -q '^## \[7\.7\.3\]'; then fail "notes for 7.7.4 run into 7.7.3"; fi
echo "$notes" | grep -q 'https://fscr.one/install.sh' || fail "notes lack the install command"
sh scripts/release-notes.sh 0.0.0 | grep -q 'CHANGELOG.md' || fail "unknown version has no fallback"
echo "packaging: all checks passed"
