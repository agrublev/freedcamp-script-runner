"use strict";
const test = require("node:test");
const assert = require("node:assert");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { packageName, binaryFile, resolveBinary, missingMessage, INSTALL_CMD } = require("../fscr/bin/fsr.js");

const launcher = path.join(__dirname, "../fscr/bin/fsr.js");
const run = (args, env) =>
  spawnSync(process.execPath, [launcher, ...args], { encoding: "utf8", env: { ...process.env, ...env } });

test("packageName per platform/arch", () => {
  assert.strictEqual(packageName("darwin", "arm64"), "fscr-darwin-arm64");
  assert.strictEqual(packageName("linux", "x64"), "fscr-linux-x64");
  assert.strictEqual(packageName("win32", "arm64"), "fscr-win32-arm64");
});

test("binaryFile", () => {
  assert.strictEqual(binaryFile("win32"), "fsr.exe");
  assert.strictEqual(binaryFile("linux"), "fsr");
});

test("resolveBinary uses the platform package path, null when missing", () => {
  const seen = [];
  const p = resolveBinary("win32", "x64", (id) => (seen.push(id), "/x/" + id));
  assert.deepStrictEqual(seen, ["fscr-win32-x64/bin/fsr.exe"]);
  assert.strictEqual(p, "/x/fscr-win32-x64/bin/fsr.exe");
  assert.strictEqual(resolveBinary("linux", "x64", () => { throw new Error("nope"); }), null);
});

test("missingMessage names package and curl fallback", () => {
  const m = missingMessage("linux", "riscv64");
  assert.match(m, /fscr-linux-riscv64/);
  assert.ok(m.includes(INSTALL_CMD));
});

test("FSR_BINARY runs the given binary with args and passes exit code", () => {
  const r = run(["hello", "world"], { FSR_BINARY: "/bin/echo" });
  assert.strictEqual(r.status, 0);
  assert.strictEqual(r.stdout.trim(), "hello world");
  const fail = run(["-e", "process.exit(7)"], { FSR_BINARY: process.execPath });
  assert.strictEqual(fail.status, 7);
});

test("missing binary exits 1 with message", () => {
  const r = run([], { FSR_BINARY: "" });
  // Platform package is not installed in the repo, so resolution fails.
  assert.strictEqual(r.status, 1);
  assert.match(r.stderr, /curl -fsSL/);
});
