// Run with `node --test npm/lib.test.js` (no packages needed).
"use strict";
const test = require("node:test");
const assert = require("node:assert");
const { asset, url, parseChecksum } = require("./lib.js");

test("every released platform maps to its asset", () => {
    assert.deepStrictEqual(asset("linux", "x64"), {
        name: "fsr-linux-x64",
        ext: "tar.gz",
        bin: "fsr",
        inner: "fsr-linux-x64/fsr",
    });
    assert.strictEqual(asset("darwin", "arm64").name, "fsr-macos-arm64");
    assert.strictEqual(asset("darwin", "x64").inner, "fsr-macos-x64/fsr");
    assert.deepStrictEqual(asset("win32", "arm64"), {
        name: "fsr-windows-arm64",
        ext: "zip",
        bin: "fsr.exe",
        inner: "fsr.exe",
    });
});

test("an unsupported platform says how to build from source", () => {
    assert.throws(() => asset("freebsd", "x64"), /no build for freebsd\/x64.*cargo install/s);
    assert.throws(() => asset("linux", "ia32"), /no build/);
});

test("urls point at the release with the package's version", () => {
    assert.strictEqual(
        url("7.8.0", "fsr-linux-x64.tar.gz"),
        "https://github.com/agrublev/freedcamp-script-runner/releases/download/v7.8.0/fsr-linux-x64.tar.gz"
    );
    assert.strictEqual(url("7.8.0", "x.zip", "http://127.0.0.1:1"), "http://127.0.0.1:1/x.zip");
});

test("only a real SHA-256 is accepted as a checksum", () => {
    const hash = "a".repeat(64);
    assert.strictEqual(parseChecksum(`${hash}  fsr-linux-x64.tar.gz\n`), hash);
    assert.strictEqual(parseChecksum(hash.toUpperCase()), hash);
    for (const bad of ["", "<html>Not Found</html>", "abc", "z".repeat(64)]) {
        assert.throws(() => parseChecksum(bad), /SHA-256/);
    }
});
