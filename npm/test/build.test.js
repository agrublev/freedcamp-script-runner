"use strict";
const test = require("node:test");
const assert = require("node:assert");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { pathToFileURL } = require("node:url");

const load = () => import(pathToFileURL(path.join(__dirname, "../../scripts/npm-build.mjs")).href);

test("parseCargoVersion reads the [package] version only", async () => {
  const { parseCargoVersion } = await load();
  const toml = '[dependencies]\nfoo = { version = "9.9.9" }\nversion = "1.1.1"\n[package]\nname = "fsr"\nversion = "7.7.4"\n[profile.release]\nversion = "0.0.1"\n';
  assert.strictEqual(parseCargoVersion(toml), "7.7.4");
  assert.throws(() => parseCargoVersion("[package]\nname = 'x'"));
});

test("assertVersion", async () => {
  const { assertVersion } = await load();
  assert.strictEqual(assertVersion("1.2.3"), "1.2.3");
  assert.throws(() => assertVersion("v1.2"));
});

test("parseSha256", async () => {
  const { parseSha256 } = await load();
  const h = "A".repeat(64);
  assert.strictEqual(parseSha256(`${h}  fsr-linux-x64.tar.gz\n`), "a".repeat(64));
  assert.throws(() => parseSha256("nope"));
});

test("targets: six unscoped packages, none starting with fscr-plugin-", async () => {
  const { TARGETS } = await load();
  assert.strictEqual(TARGETS.length, 6);
  for (const t of TARGETS) {
    assert.match(t.pkg, /^fscr-(darwin|linux|win32)-(x64|arm64)$/);
    assert.ok(!t.pkg.startsWith("fscr-plugin-"));
  }
  const win = TARGETS.find((t) => t.os === "win32" && t.cpu === "x64");
  assert.strictEqual(win.archive, "fsr-windows-x64.zip");
  assert.strictEqual(win.binary, "fsr.exe");
  const mac = TARGETS.find((t) => t.os === "darwin" && t.cpu === "arm64");
  assert.strictEqual(mac.archive, "fsr-macos-arm64.tar.gz");
});

test("platformPackageJson sets os/cpu/version", async () => {
  const { TARGETS, platformPackageJson } = await load();
  const j = platformPackageJson(TARGETS.find((t) => t.pkg === "fscr-linux-arm64"), "1.2.3");
  assert.deepStrictEqual([j.name, j.version, j.os, j.cpu], ["fscr-linux-arm64", "1.2.3", ["linux"], ["arm64"]]);
});

test("stamping fscr and create-fsr", async () => {
  const { stampFscr, stampCreate } = await load();
  const f = stampFscr({ name: "fscr", version: "0.0.0", optionalDependencies: { stale: "0" } }, "2.0.0");
  assert.strictEqual(f.version, "2.0.0");
  assert.strictEqual(Object.keys(f.optionalDependencies).length, 6);
  assert.ok(Object.values(f.optionalDependencies).every((v) => v === "2.0.0"));
  const c = stampCreate({ name: "create-fsr", dependencies: { fscr: "0.0.0" } }, "2.0.0");
  assert.deepStrictEqual(c.dependencies, { fscr: "2.0.0" });
});

test("publishOrder: platforms, then fscr, then create-fsr", async () => {
  const { publishOrder } = await load();
  const o = publishOrder();
  assert.deepStrictEqual(o.slice(-2), ["fscr", "create-fsr"]);
  assert.strictEqual(o.length, 8);
});

test("create-fsr passes args after init", () => {
  const { initArgs } = require("../create-fsr/bin/create-fsr.js");
  assert.deepStrictEqual(initArgs(["--yes"]), ["init", "--yes"]);
});

test("npm-build refuses bad checksums", async () => {
  const fs = require("node:fs"), os = require("node:os");
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "npmb-"));
  const { TARGETS } = await load();
  for (const t of TARGETS) {
    fs.writeFileSync(path.join(dir, t.archive), "x");
    fs.writeFileSync(path.join(dir, t.archive + ".sha256"), "0".repeat(64) + "  " + t.archive + "\n");
  }
  const r = spawnSync(process.execPath, [path.join(__dirname, "../../scripts/npm-build.mjs"), "--artifacts", dir, "--version", "1.0.0", "--dry-run"], { encoding: "utf8" });
  assert.strictEqual(r.status, 1);
  assert.match(r.stderr, /SHA-256 mismatch/);
});
