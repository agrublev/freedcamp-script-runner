#!/bin/sh
# Fill the package-manager templates in packaging/ with a release's version
# and checksums.
#   scripts/packaging.sh <version> <folder with the *.sha256 files> <output folder>
# Writes fsr.rb (Homebrew), fsr.json (Scoop) and winget-*.yaml into the output
# folder. The release workflow attaches them to the GitHub Release.
set -eu
cd "$(dirname "$0")/.."
version="${1:?usage: scripts/packaging.sh <version> <dist> <out>}"
version="${version#v}"
dist="${2:?missing dist folder}"
out="${3:?missing output folder}"

sum() {
  f="$dist/$1.sha256"
  [ -f "$f" ] || { echo "error: $f is missing" >&2; exit 1; }
  cut -d' ' -f1 <"$f"
}

# Read every checksum first: a missing one stops here, before anything is written.
macos_arm64="$(sum fsr-macos-arm64.tar.gz)"
macos_x64="$(sum fsr-macos-x64.tar.gz)"
linux_arm64="$(sum fsr-linux-arm64.tar.gz)"
linux_x64="$(sum fsr-linux-x64.tar.gz)"
windows_x64="$(sum fsr-windows-x64.zip)"
windows_arm64="$(sum fsr-windows-arm64.zip)"

fill() {
  sed \
    -e "s/@VERSION@/$version/g" \
    -e "s/@SHA_MACOS_ARM64@/$macos_arm64/g" \
    -e "s/@SHA_MACOS_X64@/$macos_x64/g" \
    -e "s/@SHA_LINUX_ARM64@/$linux_arm64/g" \
    -e "s/@SHA_LINUX_X64@/$linux_x64/g" \
    -e "s/@SHA_WINDOWS_X64@/$windows_x64/g" \
    -e "s/@SHA_WINDOWS_ARM64@/$windows_arm64/g" \
    "$1" >"$2"
}

mkdir -p "$out"
fill packaging/homebrew/fsr.rb.in "$out/fsr.rb"
fill packaging/scoop/fsr.json.in "$out/fsr.json"
for part in version installer locale.en-US; do
  fill "packaging/winget/Freedcamp.fsr.$part.yaml.in" "$out/winget-Freedcamp.fsr.$part.yaml"
done
echo "wrote fsr.rb, fsr.json and winget-*.yaml to $out"
