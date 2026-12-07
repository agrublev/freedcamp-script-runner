'use strict';
const test = require('node:test');
const assert = require('node:assert');
const c = require('../src/core');

const MD = [
  '- [Agent Guide](#agent-guide)',
  '<!-- end toc -->',
  '# Agent Guide',
  '',
  '## Commits',
  '',
  '```bash',
  'echo no',
  '```',
  '',
  '# Build',
  '',
  'Build things.',
  '',
  '## build',
  '',
  'Compiles it.',
  '',
  '```bash',
  'cargo build',
  '```',
  '',
  '## [env:staging]',
  '',
  '## deploy',
  '',
  '```javascript',
  '# not a heading',
  '## nor this',
  'console.log(1)',
  '```',
  '',
  '## lonely',
  '',
  '# Test',
  '## test ##',
  '```bash',
  'cargo test',
  '```',
].join('\n');

test('parses tasks, skipping agent guide, env headings and fenced headings', () => {
  const t = c.parseTasks(MD);
  assert.deepStrictEqual(t.map((x) => x.name), ['build', 'deploy', 'lonely', 'test']);
  assert.strictEqual(t[0].category, 'Build');
  assert.strictEqual(t[0].description, 'Compiles it.');
  assert.strictEqual(t[0].script, 'cargo build');
  assert.strictEqual(t[0].lang, 'bash');
  assert.strictEqual(t[0].env, null);
  assert.strictEqual(t[1].env, 'staging');
  assert.strictEqual(t[1].lang, 'javascript');
  assert.ok(t[1].script.includes('## nor this'));
  assert.strictEqual(t[2].script, '');
  assert.strictEqual(t[3].category, 'Test');
});

test('line numbers are 1-based heading lines', () => {
  const lines = MD.split('\n');
  for (const t of c.parseTasks(MD)) assert.strictEqual(lines[t.line - 1], '## ' + (t.name === 'test' ? 'test ##' : t.name));
  assert.deepStrictEqual(c.taskHeadings(MD)[0], { name: 'build', line: 14 });
});

test('agent guide heading variants', () => {
  assert.ok(c.isAgentGuide('🤖 Agent Guide'));
  assert.ok(c.isAgentGuide('agent guide'));
  assert.ok(!c.isAgentGuide('Agent Guides'));
});

test('env resets on a new category', () => {
  const t = c.parseTasks('# A\n## [env:x]\n## a\n# B\n## b\n');
  assert.strictEqual(t[0].env, 'x');
  assert.strictEqual(t[1].env, null);
});

test('countPackageScripts', () => {
  assert.strictEqual(c.countPackageScripts('{"scripts":{"a":"x","b":"y"}}'), 2);
  assert.strictEqual(c.countPackageScripts('{"scripts":{}}'), 0);
  assert.strictEqual(c.countPackageScripts('{}'), 0);
  assert.strictEqual(c.countPackageScripts('nope'), 0);
  assert.strictEqual(c.countPackageScripts('{"scripts":[1]}'), 0);
});

test('parseListJson', () => {
  const r = c.parseListJson('{"file":"/a/fscripts.md","tasks":[{"name":"b","line":3,"env":null}]}');
  assert.strictEqual(r.tasks[0].line, 3);
  assert.strictEqual(r.file, '/a/fscripts.md');
  assert.strictEqual(c.parseListJson('garbage'), null);
  assert.strictEqual(c.parseListJson('{"x":1}'), null);
});

test('runCommand quoting', () => {
  assert.strictEqual(c.runCommand('fsr', 'test:watch'), 'fsr run test:watch');
  assert.strictEqual(c.runCommand('fsr', "it's me"), "fsr run 'it'\\''s me'");
  assert.strictEqual(c.runCommand('C:\\a b\\fsr', 'x y', true), '"C:\\a b\\fsr" run "x y"');
});
