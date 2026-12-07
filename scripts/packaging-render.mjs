#!/usr/bin/env node
// Renders packaging/**/*.tmpl into packaging/dist/ for a given fsr release.
//   node scripts/packaging-render.mjs --version X.Y.Z (--sha-dir <dir> | --fetch)
import { readFileSync, writeFileSync, mkdirSync, readdirSync, statSync, existsSync } from 'node:fs';
import { join, dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PKG = join(ROOT, 'packaging');
const REPO = 'agrublev/freedcamp-script-runner';

/** Placeholder key -> release asset file name. */
export const ASSETS = {
  LINUX_X64: 'fsr-linux-x64.tar.gz',
  LINUX_ARM64: 'fsr-linux-arm64.tar.gz',
  MACOS_X64: 'fsr-macos-x64.tar.gz',
  MACOS_ARM64: 'fsr-macos-arm64.tar.gz',
  WINDOWS_X64: 'fsr-windows-x64.zip',
  WINDOWS_ARM64: 'fsr-windows-arm64.zip',
};

/** Hex sha256 -> Nix SRI string (`sha256-<base64>`). */
export function hexToSri(hex) {
  if (!/^[0-9a-fA-F]{64}$/.test(hex)) throw new Error(`invalid sha256 hex: ${hex}`);
  return 'sha256-' + Buffer.from(hex, 'hex').toString('base64');
}

/** Parses `<hex>  <file>` (sha256sum/shasum format) and returns the lowercase hex. */
export function parseSha(text, label = 'sha256 file') {
  const m = /^\s*([0-9a-fA-F]{64})\b/.exec(text);
  if (!m) throw new Error(`${label}: cannot parse sha256 from ${JSON.stringify(text.slice(0, 80))}`);
  return m[1].toLowerCase();
}

/** Builds the placeholder map from `{ KEY: hex }`. Throws if any asset is missing. */
export function buildVars(version, hashes, date = new Date().toISOString().slice(0, 10)) {
  if (!/^\d+\.\d+\.\d+([-.+][0-9A-Za-z.-]+)?$/.test(version)) throw new Error(`invalid version: ${version}`);
  const vars = { VERSION: version, DATE: date };
  const missing = [];
  for (const key of Object.keys(ASSETS)) {
    const hex = hashes[key];
    if (!hex) { missing.push(ASSETS[key] + '.sha256'); continue; }
    vars[`SHA_${key}`] = hex.toLowerCase();
    vars[`SHA_UPPER_${key}`] = hex.toUpperCase();
    vars[`SRI_${key}`] = hexToSri(hex);
  }
  if (missing.length) throw new Error(`missing sha256 for: ${missing.join(', ')}`);
  return vars;
}

/** Replaces `{{KEY}}`; throws on any unknown placeholder. */
export function renderTemplate(text, vars) {
  return text.replace(/\{\{([A-Z0-9_]+)\}\}/g, (_, k) => {
    if (!(k in vars)) throw new Error(`unknown placeholder {{${k}}}`);
    return vars[k];
  });
}

function readShaDir(dir) {
  const out = {};
  for (const [key, asset] of Object.entries(ASSETS)) {
    const f = join(dir, asset + '.sha256');
    if (existsSync(f)) out[key] = parseSha(readFileSync(f, 'utf8'), f);
  }
  return out;
}

async function fetchShas(version) {
  const out = {};
  for (const [key, asset] of Object.entries(ASSETS)) {
    const url = `https://github.com/${REPO}/releases/download/v${version}/${asset}.sha256`;
    const res = await fetch(url, { redirect: 'follow' });
    if (res.ok) out[key] = parseSha(await res.text(), url);
  }
  return out;
}

function* walk(dir) {
  for (const name of readdirSync(dir)) {
    if (name === 'dist' || name === 'test' || name === 'node_modules') continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) yield* walk(p);
    else if (name.endsWith('.tmpl')) yield p;
  }
}

/** Renders every template under packaging/ into `outDir`; returns written paths. */
export function renderAll(vars, outDir = join(PKG, 'dist'), srcDir = PKG) {
  const written = [];
  for (const file of walk(srcDir)) {
    const rel = relative(srcDir, file).replace(/\.tmpl$/, '');
    const dest = join(outDir, rel);
    mkdirSync(dirname(dest), { recursive: true });
    writeFileSync(dest, renderTemplate(readFileSync(file, 'utf8'), vars));
    written.push(dest);
  }
  return written;
}

function parseArgs(argv) {
  const a = { version: null, shaDir: null, fetch: false };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--version') a.version = argv[++i];
    else if (argv[i] === '--sha-dir') a.shaDir = argv[++i];
    else if (argv[i] === '--fetch') a.fetch = true;
    else throw new Error(`unknown argument: ${argv[i]}`);
  }
  if (!a.version || (!a.shaDir && !a.fetch)) {
    throw new Error('usage: packaging-render.mjs --version X.Y.Z (--sha-dir <dir> | --fetch)');
  }
  return a;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const hashes = args.shaDir ? readShaDir(resolve(args.shaDir)) : await fetchShas(args.version);
  const vars = buildVars(args.version, hashes);
  for (const f of renderAll(vars)) console.log('wrote', relative(ROOT, f));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => { console.error('error:', e.message); process.exit(1); });
}
