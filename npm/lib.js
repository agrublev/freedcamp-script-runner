// Pure helpers for the fscr npm launcher (tested in lib.test.js).
"use strict";

const REPO = "agrublev/freedcamp-script-runner";

/** Release asset for a platform, e.g. { name: "fsr-linux-x64", ext: "tar.gz", bin: "fsr" }. */
function asset(platform, arch) {
    const os = { darwin: "macos", linux: "linux", win32: "windows" }[platform];
    const cpu = { x64: "x64", arm64: "arm64" }[arch];
    if (!os || !cpu) {
        throw new Error(
            `fsr has no build for ${platform}/${arch}. Build it from source: cargo install --git https://github.com/${REPO}`
        );
    }
    const windows = os === "windows";
    return {
        name: `fsr-${os}-${cpu}`,
        ext: windows ? "zip" : "tar.gz",
        bin: windows ? "fsr.exe" : "fsr",
        // The tarballs hold a folder named after the asset; the zips hold fsr.exe at the top.
        inner: windows ? "fsr.exe" : `fsr-${os}-${cpu}/fsr`,
    };
}

/** Where a release file lives. `base` (FSR_BASE_URL) is for mirrors and tests. */
function url(version, file, base) {
    return `${base || `https://github.com/${REPO}/releases/download/v${version}`}/${file}`;
}

/** The hash in the text of a `.sha256` file (`<hex>  <name>`); throws when it is not one. */
function parseChecksum(text) {
    const want = String(text).trim().split(/\s+/)[0].toLowerCase();
    if (!/^[0-9a-f]{64}$/.test(want)) throw new Error("the checksum file does not hold a SHA-256 hash");
    return want;
}

module.exports = { REPO, asset, url, parseChecksum };
