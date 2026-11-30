#!/bin/sh
# Print the CHANGELOG.md section of one version, for the GitHub Release body.
#   scripts/release-notes.sh 7.8.0
set -eu
cd "$(dirname "$0")/.."
version="${1:?usage: scripts/release-notes.sh X.Y.Z}"
version="${version#v}"
notes="$(awk -v v="$version" '
  /^## \[/ { on = (index($0, "## [" v "]") == 1); next }
  on { print }
' CHANGELOG.md)"
if [ -z "$(printf '%s' "$notes" | tr -d '[:space:]')" ]; then
  echo "See [CHANGELOG.md](https://github.com/agrublev/freedcamp-script-runner/blob/v$version/CHANGELOG.md)."
else
  printf '%s\n' "$notes"
fi
cat <<NOTES

## Install

\`\`\`sh
curl -fsSL https://fscr.one/install.sh | sh        # macOS, Linux
\`\`\`

\`\`\`powershell
irm https://fscr.one/install.ps1 | iex             # Windows
\`\`\`

Already installed: \`fsr self-update\`. Every download has a \`.sha256\` file and a build attestation (\`gh attestation verify <file> --repo agrublev/freedcamp-script-runner\`).
NOTES
