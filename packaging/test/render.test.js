import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, readFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { ASSETS, hexToSri, parseSha, buildVars, renderTemplate, renderAll } from '../../scripts/packaging-render.mjs';

const hex = (c) => c.repeat(64);
const allHashes = () => Object.fromEntries(Object.keys(ASSETS).map((k, i) => [k, hex('0123456789abcdef'[i])]));

test('hexToSri converts hex to sha256-base64', () => {
  // sha256 of empty string
  const empty = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';
  assert.equal(hexToSri(empty), 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=');
  assert.throws(() => hexToSri('abc'), /invalid sha256/);
});

test('parseSha reads "<hex>  <file>"', () => {
  assert.equal(parseSha(`${hex('A')}  fsr-linux-x64.tar.gz\n`), hex('a'));
  assert.throws(() => parseSha('nope'), /cannot parse/);
});

test('renderTemplate substitutes and rejects unknown keys', () => {
  const vars = buildVars('1.2.3', allHashes(), '2026-01-02');
  assert.equal(renderTemplate('v{{VERSION}} {{DATE}}', vars), 'v1.2.3 2026-01-02');
  assert.equal(renderTemplate('{{SHA_UPPER_LINUX_X64}}', vars), hex('0').toUpperCase());
  assert.match(renderTemplate('{{SRI_MACOS_ARM64}}', vars), /^sha256-[A-Za-z0-9+/]+=*$/);
  assert.throws(() => renderTemplate('{{NOPE}}', vars), /unknown placeholder/);
});

test('buildVars errors on missing asset and bad version', () => {
  const h = allHashes();
  delete h.WINDOWS_ARM64;
  assert.throws(() => buildVars('1.2.3', h), /fsr-windows-arm64\.zip\.sha256/);
  assert.throws(() => buildVars('abc', allHashes()), /invalid version/);
});

test('renderAll writes rendered files and drops .tmpl', () => {
  const src = mkdtempSync(join(tmpdir(), 'src-'));
  const out = mkdtempSync(join(tmpdir(), 'out-'));
  mkdirSync(join(src, 'x'));
  writeFileSync(join(src, 'x', 'f.txt.tmpl'), 'ver={{VERSION}}');
  const written = renderAll(buildVars('9.9.9', allHashes()), out, src);
  assert.equal(written.length, 1);
  assert.equal(readFileSync(join(out, 'x', 'f.txt'), 'utf8'), 'ver=9.9.9');
});
