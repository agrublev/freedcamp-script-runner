#!/bin/sh
# fsr installer for macOS and Linux.
#   curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh
# Options (env): FSR_VERSION=v7.7.0 (default: latest), FSR_INSTALL_DIR=~/.local/bin
set -eu

REPO="agrublev/freedcamp-script-runner"
VERSION="${FSR_VERSION:-latest}"
DIR="${FSR_INSTALL_DIR:-$HOME/.local/bin}"
while [ "${DIR%/}" != "$DIR" ] && [ "$DIR" != / ]; do DIR="${DIR%/}"; done

# Colour and the progress bar only on a terminal; output stays on stderr so `curl | sh` is clean.
interactive=false
if [ -t 2 ] && [ "${TERM:-}" != dumb ]; then interactive=true; fi
reset='' bold='' red='' green='' muted='' accent=''
if "$interactive" && [ -z "${NO_COLOR:-}" ]; then
  reset="$(printf '\033[0m')"; bold="$(printf '\033[1m')"; red="$(printf '\033[31m')"
  green="$(printf '\033[32m')"; muted="$(printf '\033[2m')"; accent="$(printf '\033[94m')"
fi

err() { printf '%serror:%s %s\n' "$red" "$reset" "$1" >&2; exit 1; }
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

if command -v curl >/dev/null 2>&1; then downloader=curl
elif command -v wget >/dev/null 2>&1; then downloader=wget
else err "curl or wget is required"; fi
need tar
if command -v sha256sum >/dev/null 2>&1; then
  checksum() { sha256sum <"$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
  checksum() { shasum -a 256 <"$1" | cut -d' ' -f1; }
else
  err "sha256sum or shasum is required"
fi

# Retry 408, 429, 5xx and network errors after 1, 2, then 4 s. $1 = HTTP status, $2 = attempt.
backoff() {
  case "$1" in 408 | 429 | 5?? | 000 | "") ;; *) return 1 ;; esac
  [ "$2" -lt 4 ] || return 1
  sleep "$((1 << ($2 - 1)))"
}

# fetch URL FILE: one request; sets $status to the HTTP code ("000" on a network error).
fetch_once() {
  status=000
  if [ "$downloader" = curl ]; then
    status="$(curl -sSL -w '%{http_code}' -D "$2.headers" "$1" -o "$2" 2>"$2.errors")" || true
  else
    wget -q --server-response "$1" -O "$2" 2>"$2.headers" || true
    status="$(sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9][0-9]\).*/\1/p' "$2.headers" | tail -n 1)"
    cp "$2.headers" "$2.errors"
  fi
  [ -n "$status" ] || status=000
}

mb() { t=$((($1 * 10 + 524288) / 1048576)); printf '%s.%s' "$((t / 10))" "$((t % 10))"; }

# Draw a bar from the bytes on disk and Content-Length, while the request runs in the background.
progress() {
  pid=$1 file=$2 cr="$(printf '\r')" previous=-1
  while kill -0 "$pid" 2>/dev/null; do
    bytes=0 total=0
    [ -f "$file" ] && bytes="$(wc -c <"$file" | tr -d ' ')"
    if [ -f "$file.headers" ]; then
      while read -r key value; do
        case "$key" in
          HTTP/*) total=0 ;;
          [Cc]ontent-[Ll]ength:) total="${value%"$cr"}" ;;
        esac
      done <"$file.headers"
    fi
    case "$total" in '' | *[!0-9]*) total=0 ;; esac
    if [ "$bytes" -ne "$previous" ]; then
      if [ "$total" -gt 0 ]; then
        pct=$((bytes * 100 / total)); [ "$pct" -le 100 ] || pct=100
        filled=$((pct * 30 / 100)) bar='' rest='' n=0
        while [ "$n" -lt 30 ]; do
          if [ "$n" -lt "$filled" ]; then bar="${bar}■"; else rest="${rest}·"; fi
          n=$((n + 1))
        done
        printf '\r\033[2K  %s%s%s%s%s %3d%%  %s%s / %s MB%s' "$accent" "$bar" "$reset$muted" "$rest" "$reset" \
          "$pct" "$muted" "$(mb "$bytes")" "$(mb "$total")" "$reset" >&2
      else
        printf '\r\033[2K  %sDownloading%s %s MB' "$muted" "$reset" "$(mb "$bytes")" >&2
      fi
      previous=$bytes
    fi
    sleep 0.1
  done
}

# download URL FILE [bar]: retries transient failures; returns 44 on 404.
download() {
  attempt=1
  while :; do
    if [ "${3:-}" = bar ] && "$interactive"; then
      fetch_once "$1" "$2" &
      bg=$!
      progress "$bg" "$2"
      wait "$bg" || true
      # fetch_once ran in a subshell: read its status back from the headers.
      status="$(sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9][0-9]\).*/\1/p' "$2.headers" 2>/dev/null | tail -n 1)"
      [ -n "$status" ] || status=000
      printf '\r\033[2K' >&2
    else
      fetch_once "$1" "$2"
    fi
    case "$status" in 2??) rm -f "$2.headers" "$2.errors"; return 0 ;; 404) return 44 ;; esac
    backoff "$status" "$attempt" || break
    attempt=$((attempt + 1))
  done
  printf 'GET %s failed (HTTP %s)\n' "$1" "$status" >&2
  [ -s "$2.errors" ] && cat "$2.errors" >&2
  return 1
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
trap 'printf "\n" >&2; exit 130' INT
trap 'printf "\n" >&2; exit 143' TERM

printf '  %sInstalling%s %s%s%s (%s)\n' "$muted" "$reset" "$bold" "$name" "$reset" "$VERSION" >&2

rc=0; download "$base/$name.tar.gz.sha256" "$tmp/sum" || rc=$?
[ "$rc" -eq 44 ] && err "no release for $os-$arch at $base ($name.tar.gz.sha256 not found)"
[ "$rc" -eq 0 ] || err "could not download the checksum: $base/$name.tar.gz.sha256"
want="$(cut -d' ' -f1 <"$tmp/sum")"
[ -n "$want" ] || err "checksum file is empty: $base/$name.tar.gz.sha256"

rc=0; download "$base/$name.tar.gz" "$tmp/$name.tar.gz" bar || rc=$?
[ "$rc" -eq 0 ] || err "download failed: $base/$name.tar.gz"
printf '  %s✓%s downloaded %s MB\n' "$green" "$reset" "$(mb "$(wc -c <"$tmp/$name.tar.gz" | tr -d ' ')")" >&2

got="$(checksum "$tmp/$name.tar.gz")"
[ "$want" = "$got" ] || err "checksum mismatch (expected $want, got $got)"
printf '  %s✓%s checksum verified\n' "$green" "$reset" >&2

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
new="$tmp/$name/fsr"
chmod 755 "$new"
# Downloaded binaries can carry macOS quarantine; clear it so Gatekeeper doesn't block.
if [ "$os" = macos ]; then xattr -d com.apple.quarantine "$new" 2>/dev/null || true; fi
# Check the new binary runs before it replaces the old one.
installed_version="$("$new" --version 2>/dev/null)" || err "the downloaded fsr does not run on this machine"

# Stage in the target folder, then rename: the swap is atomic and a running fsr keeps working.
mkdir -p "$DIR"
staged="$(mktemp "$DIR/.fsr.XXXXXX")"
trap 'rm -rf "$tmp" "$staged"' EXIT
cp "$new" "$staged"
chmod 755 "$staged"
mv -f "$staged" "$DIR/fsr"
printf '  %s✓%s installed %s%s%s -> %s\n\n' "$green" "$reset" "$bold" "$installed_version" "$reset" "$DIR/fsr" >&2

# Another fsr earlier on PATH (npm, Homebrew) would run instead of this one.
first="$(command -v fsr 2>/dev/null | tr -s / || true)"
case ":$PATH:" in
  *":$DIR:"* | *":$DIR/:"*)
    if [ -n "$first" ] && [ "$first" != "$DIR/fsr" ]; then
      printf '  %swarning:%s %s comes first on your PATH, so fsr runs that one.\n' "$red" "$reset" "$first" >&2
      printf '  Remove it (npm uninstall -g fscr / brew uninstall fsr) or move %s earlier on PATH.\n\n' "$DIR" >&2
    fi
    ;;
  *)
    printf '  %s is not on your PATH. Add it:\n' "$DIR" >&2
    printf "    bash/zsh: echo 'export PATH=\"%s:\$PATH\"' >> ~/.zshrc   (or ~/.bashrc)\n" "$DIR" >&2
    printf '    fish:     fish_add_path %s\n\n' "$DIR" >&2
    ;;
esac
command -v node >/dev/null 2>&1 || printf '  note: plugins need Node 22+ (core fsr works without it)\n' >&2
