#!/bin/sh
# fsr installer for macOS and Linux.
#   curl -fsSL https://fscr.one/install.sh | sh
# The same file is attached to every GitHub Release:
#   curl -fsSL https://github.com/agrublev/freedcamp-script-runner/releases/latest/download/install.sh | sh
# Options (env):
#   FSR_VERSION=v7.7.4      install that release (default: latest)
#   FSR_INSTALL_DIR=~/bin   install there (default: ~/.local/bin)
#   FSR_SKIP_VERIFY=1       install even when the checksum can't be downloaded
#                           (a checksum that does not match always stops)
set -eu

REPO="agrublev/freedcamp-script-runner"
VERSION="${FSR_VERSION:-latest}"
DIR="${FSR_INSTALL_DIR:-$HOME/.local/bin}"

err() { printf '\033[31merror:\033[0m %s\n' "$1" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || err "$1 is required"; }

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  *) err "unsupported OS $(uname -s) (on Windows use install.ps1)" ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch=x64 ;;
  arm64 | aarch64) arch=arm64 ;;
  *) err "unsupported CPU $(uname -m)" ;;
esac
# Apple Silicon running under Rosetta reports x86_64; prefer the native build.
if [ "$os" = macos ] && [ "$arch" = x64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
  arch=arm64
fi

name="fsr-$os-$arch"
if [ -n "${FSR_BASE_URL:-}" ]; then
  base="$FSR_BASE_URL"
elif [ "$VERSION" = latest ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/$VERSION"
fi

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -qO "$2" "$1"; }
else
  err "curl or wget is required"
fi
need tar

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

printf 'Downloading %s (%s)...\n' "$name" "$VERSION"
fetch "$base/$name.tar.gz" "$tmp/$name.tar.gz" || err "download failed: $base/$name.tar.gz"

if fetch "$base/$name.tar.gz.sha256" "$tmp/sum" 2>/dev/null && [ -s "$tmp/sum" ]; then
  want="$(cut -d' ' -f1 <"$tmp/sum")"
  if command -v sha256sum >/dev/null 2>&1; then
    got="$(sha256sum "$tmp/$name.tar.gz" | cut -d' ' -f1)"
  elif command -v shasum >/dev/null 2>&1; then
    got="$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d' ' -f1)"
  else
    err "sha256sum or shasum is required to check the download (FSR_SKIP_VERIFY=1 skips the check)"
  fi
  [ "$want" = "$got" ] || err "checksum mismatch (expected $want, got $got): the download is damaged or was changed, nothing was installed"
  echo "Checksum OK."
elif [ "${FSR_SKIP_VERIFY:-}" = 1 ]; then
  echo "warning: no checksum for $name.tar.gz, installing without the check (FSR_SKIP_VERIFY=1)" >&2
else
  err "could not download the checksum ($base/$name.tar.gz.sha256), so the download can't be checked. Nothing was installed. Try again, or set FSR_SKIP_VERIFY=1 to install without the check."
fi

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$DIR"
install -m 755 "$tmp/$name/fsr" "$DIR/fsr" 2>/dev/null || { cp "$tmp/$name/fsr" "$DIR/fsr"; chmod 755 "$DIR/fsr"; }
# Downloaded binaries can carry macOS quarantine; clear it so Gatekeeper doesn't block.
[ "$os" = macos ] && xattr -d com.apple.quarantine "$DIR/fsr" 2>/dev/null || true

printf '\033[32m✓\033[0m installed %s\n' "$("$DIR/fsr" --version 2>/dev/null || echo fsr) -> $DIR/fsr"
on_path=1
case ":$PATH:" in
  *":$DIR:"*) ;;
  *)
    on_path=0
    echo
    echo "$DIR is not on your PATH. Add it, then open a new terminal:"
    echo "  bash/zsh: echo 'export PATH=\"$DIR:\$PATH\"' >> ~/.zshrc   (or ~/.bashrc)"
    echo "  fish:     fish_add_path $DIR"
    ;;
esac
# An older fsr earlier on PATH (npm's `fscr`, a cargo build) would still be the one that runs.
first="$(command -v fsr 2>/dev/null || true)"
if [ "$on_path" = 1 ] && [ -n "$first" ] && [ "$first" != "$DIR/fsr" ]; then
  echo
  echo "warning: another fsr comes first on your PATH: $first"
  echo "  ($("$first" --version 2>/dev/null || echo 'version unknown'))"
  echo "  Remove it (for the old npm package: npm uninstall -g fscr), or put $DIR earlier on PATH."
elif [ "$on_path" = 1 ]; then
  echo "Run 'fsr init' in a project to create fscripts.md. (An already-open terminal may need 'hash -r' or a new window to find fsr.)"
fi
command -v node >/dev/null 2>&1 || echo "note: JavaScript task blocks and plugins need Node.js (22+ for plugins); everything else works without it"
