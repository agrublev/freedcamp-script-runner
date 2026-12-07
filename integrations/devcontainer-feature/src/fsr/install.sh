#!/bin/sh
# Devcontainer Feature: install fsr from GitHub Releases into /usr/local/bin.
# Option "version" arrives as $VERSION (latest, v7.7.4 or 7.7.4).
set -eu

REPO="agrublev/freedcamp-script-runner"
VERSION="${VERSION:-latest}"
DIR="/usr/local/bin"

err() { echo "fsr feature: $1" >&2; exit 1; }

[ "$(id -u)" = 0 ] || err "must run as root"
[ "$(uname -s)" = Linux ] || err "Linux only"

case "$(uname -m)" in
  x86_64 | amd64) arch=x64 ;;
  arm64 | aarch64) arch=arm64 ;;
  *) err "unsupported CPU $(uname -m)" ;;
esac

# Make sure curl, tar and CA certificates exist.
if ! command -v curl >/dev/null 2>&1 || ! command -v tar >/dev/null 2>&1; then
  if command -v apt-get >/dev/null 2>&1; then
    apt-get update -y && apt-get install -y --no-install-recommends curl ca-certificates tar
  elif command -v apk >/dev/null 2>&1; then
    apk add --no-cache curl ca-certificates tar
  elif command -v dnf >/dev/null 2>&1; then
    dnf install -y curl ca-certificates tar
  elif command -v microdnf >/dev/null 2>&1; then
    microdnf install -y curl ca-certificates tar
  else
    err "curl and tar are required"
  fi
fi

name="fsr-linux-$arch"
if [ "$VERSION" = latest ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  case "$VERSION" in v*) tag="$VERSION" ;; *) tag="v$VERSION" ;; esac
  base="https://github.com/$REPO/releases/download/$tag"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

echo "Downloading $name ($VERSION)..."
curl -fsSL "$base/$name.tar.gz" -o "$tmp/$name.tar.gz" || err "download failed: $base/$name.tar.gz"
curl -fsSL "$base/$name.tar.gz.sha256" -o "$tmp/sum" || err "checksum file missing: $base/$name.tar.gz.sha256"

want="$(cut -d' ' -f1 <"$tmp/sum")"
if command -v sha256sum >/dev/null 2>&1; then
  got="$(sha256sum "$tmp/$name.tar.gz" | cut -d' ' -f1)"
else
  got="$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d' ' -f1)"
fi
[ "$want" = "$got" ] || err "checksum mismatch (expected $want, got $got)"

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
install -m 755 "$tmp/$name/fsr" "$DIR/fsr"

echo "Installed: $("$DIR/fsr" --version)"
