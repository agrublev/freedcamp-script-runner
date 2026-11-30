#!/usr/bin/env node
// Launcher for the native fsr binary.
//
// fsr is a Rust program. This package holds no binary: on the first run it
// downloads the build for this machine from the GitHub Release with the same
// version, checks its SHA-256, keeps it in ~/.fsr/npm/<version>/ and runs it.
// Later runs start the binary directly. Nothing runs at install time, so it
// works with npm, yarn, pnpm and bun whatever their install-script settings.
"use strict";

const fs = require("fs");
const os = require("os");
const path = require("path");
const crypto = require("crypto");
const { spawnSync } = require("child_process");
const { asset, url, parseChecksum } = require("../lib.js");
const { version } = require("../package.json");

const want = process.env.FSR_VERSION ? process.env.FSR_VERSION.replace(/^v/, "") : version;
const a = asset(process.platform, process.arch);
const dir = path.join(process.env.FSR_NPM_CACHE || path.join(os.homedir(), ".fsr", "npm"), want);
const binary = path.join(dir, a.bin);

async function get(u) {
    const res = await fetch(u, { redirect: "follow" });
    if (!res.ok) throw new Error(`${res.status} ${res.statusText} for ${u}`);
    return Buffer.from(await res.arrayBuffer());
}

async function download() {
    const file = `${a.name}.${a.ext}`;
    const base = process.env.FSR_BASE_URL;
    process.stderr.write(`fsr: downloading ${file} (v${want})...\n`);
    const [archive, sum] = await Promise.all([get(url(want, file, base)), get(url(want, `${file}.sha256`, base))]);
    const expected = parseChecksum(sum.toString("utf8"));
    const actual = crypto.createHash("sha256").update(archive).digest("hex");
    if (expected !== actual) {
        throw new Error(`checksum mismatch for ${file} (expected ${expected}, got ${actual}): nothing was installed`);
    }
    fs.mkdirSync(dir, { recursive: true });
    const tmp = fs.mkdtempSync(path.join(dir, ".download-"));
    try {
        const archivePath = path.join(tmp, file);
        fs.writeFileSync(archivePath, archive);
        // tar reads .tar.gz everywhere and .zip on Windows 10+ (bsdtar).
        const tar = spawnSync("tar", ["-xf", archivePath, "-C", tmp], { stdio: "inherit" });
        if (tar.status !== 0) throw new Error("could not unpack the download (is `tar` installed?)");
        fs.copyFileSync(path.join(tmp, a.inner), binary);
        fs.chmodSync(binary, 0o755);
    } finally {
        fs.rmSync(tmp, { recursive: true, force: true });
    }
}

(async () => {
    if (!fs.existsSync(binary)) {
        try {
            await download();
        } catch (e) {
            process.stderr.write(
                `fsr: ${e.message}\n` +
                    "Install fsr another way: https://fscr.one/docs/install/\n"
            );
            process.exit(1);
        }
    }
    const run = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
    if (run.error) {
        process.stderr.write(`fsr: could not start ${binary}: ${run.error.message}\n`);
        process.exit(1);
    }
    // A task killed by a signal reports 128 + the signal number, like a shell.
    process.exit(run.status === null ? 128 + (os.constants.signals[run.signal] || 1) : run.status);
})();
