'use strict';

const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { test } = require('node:test');
const prettier = require('prettier');

const cli = path.resolve(__dirname, '../cli.js');
const nested = `function processItem(){if(a){if(b){if(c){if(d){if(e){if(f){if(g){if(h){work()}}}}}}}}}`;
const flat = `function processItem() { if (!(a && b)) return; if (!(c && d)) return; if (!(e && f)) return; if (!(g && h)) return; work(); }`;

function project(t) {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'human-lsp-'));
  t.after(() => fs.rmSync(cwd, { force: true, recursive: true }));
  const write = (file, contents) => fs.writeFileSync(path.join(cwd, file), contents);
  const run = (...args) => spawnSync(process.execPath, [cli, ...args], { cwd, encoding: 'utf8' });
  return { write, run };
}

test('agent gate evaluates persisted output after formatting', async t => {
  const { write, run } = project(t);
  write('item.js', nested);
  const baseline = run('check', '--format', 'json');
  assert.equal(baseline.status, 1, baseline.stderr);
  const before = JSON.parse(baseline.stdout);
  assert.ok(before.diagnostics.length);
  assert.ok(before.diagnostics.every(d => d.fingerprint && d.suggestion && d.path === 'item.js'));
  write('baseline.json', baseline.stdout);

  const formatted = await prettier.format(nested, { parser: 'babel', semi: true });
  write('item.js', formatted);
  const gate = () => run('gate', '--baseline', 'baseline.json');
  const unchanged = gate();
  assert.equal(unchanged.status, 1, unchanged.stderr);
  assert.equal(JSON.parse(unchanged.stdout).status, 'unchanged');

  write('item.js', await prettier.format(flat, { parser: 'babel', semi: true }));
  const improved = gate();
  assert.equal(improved.status, 0, improved.stderr || improved.stdout);
  assert.equal(JSON.parse(improved.stdout).status, 'improved');

  // Model a third-party fixer reintroducing exactly the shape the agent removed.
  write('item.js', formatted);
  const reverted = gate();
  assert.equal(reverted.status, 1, reverted.stderr);
  assert.equal(JSON.parse(reverted.stdout).status, 'unchanged');

  write('item.js', 'function {');
  const invalid = gate();
  assert.equal(invalid.status, 2, invalid.stderr);
  assert.equal(JSON.parse(invalid.stdout).status, 'invalid');
});

test('scan skips configured and generated directories and rejects a different file scope', t => {
  const { write, run } = project(t);
  write('.human-lsp.json', JSON.stringify({ ignore: ['ignored.js'] }));
  write('ignored.js', 'not valid code !');
  write('one.ts', 'const count: number = 1;');
  const checked = run('check', '--format', 'json');
  assert.equal(checked.status, 0, checked.stderr);
  assert.deepEqual(JSON.parse(checked.stdout).files, ['one.ts']);
  write('baseline.json', checked.stdout);
  write('two.ts', 'const second = true;');
  const wrongScope = run('gate', '--baseline', 'baseline.json');
  assert.equal(wrongScope.status, 2, wrongScope.stderr);
  assert.equal(JSON.parse(wrongScope.stdout).status, 'invalid');
});
