#!/usr/bin/env node
// Builds the npm packages (fscr, create-fsr, fscr-<os>-<cpu>) from the release archives.
// Usage: node scripts/npm-build.mjs --artifacts <dir> [--version X.Y.Z] [--dry-run | --publish]

import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
import {
  chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");
const { PLATFORM_PREFIX } = createRequire(import.meta.url)("../npm/fscr/bin/fsr.js");

const OS_ASSET = { darwin: "macos", linux: "linux", win32: "windows" };

/** Every shipped platform: npm os/cpu values and the release asset they come from. */
export const TARGETS = [
  ["darwin", "arm64"], ["darwin", "x64"], ["linux", "x64"],
  ["linux", "arm64"], ["win32", "x64"], ["win32", "arm64"],
].map(([os, cpu]) => {
  const win = os === "win32";
  const asset = `fsr-${OS_ASSET[os]}-${cpu}`;
  return {
    os, cpu, win, asset,
    pkg: `${PLATFORM_PREFIX}-${os}-${cpu}`,
    archive: `${asset}${win ? ".zip" : ".tar.gz"}`,
    binary: win ? "fsr.exe" : "fsr",
  };
});

/** @param {string} cargoToml @returns {string} version of the [package] table */
export function parseCargoVersion(cargoToml) {
  let inPackage = false;
  for (const line of cargoToml.split(/\r?\n/)) {
    const table = line.match(/^\s*\[([^\]]+)\]\s*$/);
    if (table) inPackage = table[1] === "package";
    else if (inPackage) {
      const m = line.match(/^\s*version\s*=\s*"([^"]+)"/);
      if (m) return m[1];
    }
  }
  throw new Error("no version in Cargo.toml [package]");
}

/** @param {string} v */
export function assertVersion(v) {
  if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(v)) throw new Error(`bad version: ${v}`);
  return v;
}

/** @param {string} text contents of a .sha256 file @returns {string} lowercase hex */
export function parseSha256(text) {
  const m = text.trim().match(/^([0-9a-fA-F]{64})\b/);
  if (!m) throw new Error("malformed .sha256 file");
  return m[1].toLowerCase();
}

/** package.json for one platform package. */
export function platformPackageJson(target, version) {
  return {
    name: target.pkg,
    version,
    description: `fsr binary for ${target.os}-${target.cpu} (installed by fscr)`,
    license: "MIT",
    repository: { type: "git", url: "git+https://github.com/agrublev/freedcamp-script-runner.git" },
    os: [target.os],
    cpu: [target.cpu],
    files: ["bin"],
  };
}

/** Stamp the version into fscr (own version + optionalDependencies) and create-fsr. */
export function stampFscr(pkg, version) {
  const out = { ...pkg, version, optionalDependencies: {} };
  for (const t of TARGETS) out.optionalDependencies[t.pkg] = version;
  return out;
}
export function stampCreate(pkg, version) {
  return { ...pkg, version, dependencies: { ...pkg.dependencies, fscr: version } };
}

/** Publish order: platform packages, then fscr, then create-fsr. */
export function publishOrder() {
  return [...TARGETS.map((t) => t.pkg), "fscr", "create-fsr"];
}

function sha256File(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

function run(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { stdio: "inherit", ...opts });
  if (r.error) throw r.error;
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")} exited ${r.status}`);
}

function findFile(dir, name) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) { const f = findFile(p, name); if (f) return f; }
    else if (e.name === name) return p;
  }
  return null;
}

function extractBinary(target, archivePath, outFile) {
  const tmp = mkdtempSync(path.join(tmpdir(), "fscr-"));
  try {
    if (target.win) {
      const r = spawnSync("unzip", ["-q", archivePath, "-d", tmp], { stdio: "inherit" });
      if (r.error || r.status !== 0) run("tar", ["-xf", archivePath, "-C", tmp]); // bsdtar reads zip
    } else {
      run("tar", ["-xzf", archivePath, "-C", tmp]);
    }
    const found = findFile(tmp, target.binary);
    if (!found) throw new Error(`${target.binary} not found in ${archivePath}`);
    mkdirSync(path.dirname(outFile), { recursive: true });
    cpSync(found, outFile);
    if (!target.win) chmodSync(outFile, 0o755);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

const writeJson = (file, obj) => writeFileSync(file, JSON.stringify(obj, null, 2) + "\n");
const readJson = (file) => JSON.parse(readFileSync(file, "utf8"));

/** Builds every package into `dist`. Returns the list of package dirs in publish order. */
export function build({ version, artifacts, dist }) {
  rmSync(dist, { recursive: true, force: true });
  for (const t of TARGETS) {
    const archive = path.join(artifacts, t.archive);
    const sumFile = `${archive}.sha256`;
    if (!existsSync(archive) || !existsSync(sumFile)) throw new Error(`missing ${t.archive} or its .sha256 in ${artifacts}`);
    const want = parseSha256(readFileSync(sumFile, "utf8"));
    const got = sha256File(archive);
    if (want !== got) throw new Error(`SHA-256 mismatch for ${t.archive}: expected ${want}, got ${got}`);
    const dir = path.join(dist, t.pkg);
    extractBinary(t, archive, path.join(dir, "bin", t.binary));
    writeJson(path.join(dir, "package.json"), platformPackageJson(t, version));
    writeFileSync(path.join(dir, "README.md"), `# ${t.pkg}\n\nNative fsr binary for ${t.os}-${t.cpu}. Install \`fscr\` instead.\n`);
    console.log(`ok ${t.pkg}@${version}`);
  }
  cpSync(path.join(root, "npm/fscr"), path.join(dist, "fscr"), { recursive: true });
  writeJson(path.join(dist, "fscr/package.json"), stampFscr(readJson(path.join(root, "npm/fscr/package.json")), version));
  cpSync(path.join(root, "npm/create-fsr"), path.join(dist, "create-fsr"), { recursive: true });
  writeJson(path.join(dist, "create-fsr/package.json"), stampCreate(readJson(path.join(root, "npm/create-fsr/package.json")), version));
  return publishOrder().map((n) => path.join(dist, n));
}

function parseArgs(argv) {
  const o = { dryRun: false, publish: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--version") o.version = argv[++i];
    else if (a === "--artifacts") o.artifacts = argv[++i];
    else if (a === "--dry-run") o.dryRun = true;
    else if (a === "--publish") o.publish = true;
    else throw new Error(`unknown argument: ${a}`);
  }
  if (!o.artifacts) throw new Error("--artifacts <dir> is required");
  if (o.publish && o.dryRun) throw new Error("--publish and --dry-run are exclusive");
  return o;
}

function main() {
  const o = parseArgs(process.argv.slice(2));
  const version = assertVersion(o.version || parseCargoVersion(readFileSync(path.join(root, "Cargo.toml"), "utf8")));
  const dirs = build({ version, artifacts: path.resolve(o.artifacts), dist: path.join(root, "npm/dist") });
  if (!o.publish) { console.log(`built ${dirs.length} packages in npm/dist (not published)`); return; }
  const tag = version.includes("-") ? ["--tag", "next"] : [];
  const prov = process.env.GITHUB_ACTIONS === "true" ? ["--provenance"] : [];
  for (const dir of dirs) {
    const name = readJson(path.join(dir, "package.json")).name;
    // Skip versions already on npm so a failed release job can simply be re-run.
    const seen = spawnSync("npm", ["view", `${name}@${version}`, "version"], { encoding: "utf8" });
    if (seen.status === 0 && seen.stdout.trim() === version) { console.log(`skip ${name}@${version}: already published`); continue; }
    run("npm", ["publish", "--access", "public", ...tag, ...prov], { cwd: dir });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try { main(); } catch (e) { console.error(`npm-build: ${e.message}`); process.exit(1); }
}
