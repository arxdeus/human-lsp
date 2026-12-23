'use strict';

const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { test } = require('node:test');
const prettier = require('prettier');

const cli = path.resolve(__dirname, '../cli.js');
const nested = 'function processItem(){if(a){if(b){if(c){if(d){if(e){work()}}}}}}';
const flat = 'function processItem(){if(!(a && b && c && d))return;if(!e)return;work()}';
const nestedDart = 'void run(bool a,bool b,bool c,bool d){if(a){if(b){if(c){if(d){print("ok");}}}}}';
const flatDart = 'void run(bool a,bool b,bool c,bool d){if(!a || !b || !c || !d)return;print("ok");}';

function project(t) {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'human-lsp-'));
  t.after(() => fs.rmSync(cwd, { force: true, recursive: true }));
  const write = (file, contents) => {
    const filename = path.join(cwd, file);
    fs.mkdirSync(path.dirname(filename), { recursive: true });
    fs.writeFileSync(filename, contents);
  };
  const run = (...args) => spawnSync(process.execPath, [cli, ...args], { cwd, encoding: 'utf8' });
  return { write, run };
}

function dartFormat(source) {
  const result = spawnSync('dart', ['format', '--output=show', '--summary=none'], { input: source, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout;
}

test('four Dart readability diagnostics survive formatting and resolve without replacements', t => {
  if (spawnSync('dart', ['--version']).status !== 0) return t.skip('Dart SDK not installed');
  const { write, run } = project(t);
  const fixture = layout => fs.readFileSync(path.join(__dirname, `../examples/dart/decisions_${layout}.dart`), 'utf8');
  const check = () => run('check', '--format', 'json');
  const gate = () => run('gate', '--baseline', 'before.json');
  const dense = dartFormat(fixture('dense'));
  write('sample.dart', dense);
  const baseline = check();
  assert.equal(baseline.status, 1, baseline.stderr);
  const issues = JSON.parse(baseline.stdout).diagnostics;
  assert.deepEqual(issues.map(d => [d.rule, d.measure]), [
    ['null-safety-noise', 9], ['async-argument-soup', 2],
    ['flag-driven-flow', 2], ['negative-first-branch', 4],
  ]);
  write('before.json', baseline.stdout);
  write('sample.dart', dartFormat(dense));
  assert.equal(JSON.parse(gate().stdout).status, 'unchanged');
  write('sample.dart', dartFormat(fixture('clear')));
  const accepted = gate();
  assert.equal(accepted.status, 0, accepted.stderr || accepted.stdout);
  assert.equal(JSON.parse(accepted.stdout).resolved.length, 4);
  assert.equal(check().status, 0);
});

test('hidden Dart details survive formatting and pass the gate once they are clear', t => {
  if (spawnSync('dart', ['--version']).status !== 0) return t.skip('Dart SDK not installed');
  const { write, run } = project(t);
  const fixture = name => dartFormat(fs.readFileSync(path.join(__dirname, `../examples/dart/details_${name}.dart`), 'utf8'));
  write('sample.dart', fixture('hidden'));
  const baseline = run('check', '--format', 'json');
  assert.equal(baseline.status, 1, baseline.stderr);
  assert.deepEqual(JSON.parse(baseline.stdout).diagnostics.map(d => [d.rule, d.line]),
    [['broken-pattern', 8], ['negated-group', 13]]);
  write('before.json', baseline.stdout);
  write('sample.dart', fixture('clear'));
  const accepted = run('gate', '--baseline', 'before.json');
  assert.equal(accepted.status, 0, accepted.stderr || accepted.stdout);
  assert.equal(JSON.parse(accepted.stdout).resolved.length, 2);
  assert.equal(run('check').status, 0);
});

test('agent gate evaluates persisted layout after running Prettier', async t => {
  const { write, run } = project(t);
  const format = source => prettier.format(source, { parser: 'babel', semi: true });
  const normalized = await format(nested);
  write('item.js', normalized);
  const baseline = run('check', '--format', 'json');
  assert.equal(baseline.status, 1, baseline.stderr || baseline.stdout);
  const before = JSON.parse(baseline.stdout);
  assert.ok(before.diagnostics.some(d => d.rule === 'nesting'));
  assert.ok(before.diagnostics.every(d => d.fingerprint && d.suggestion && d.path === 'item.js'));
  write('baseline.json', baseline.stdout);

  const gate = () => run('gate', '--baseline', 'baseline.json');
  write('item.js', await format(flat));
  const improved = gate();
  assert.equal(improved.status, 0, improved.stderr || improved.stdout);
  assert.equal(JSON.parse(improved.stdout).status, 'improved');

  // A whitespace-only change reverting to the baseline when Prettier reruns is not progress.
  write('item.js', await format(nested.replaceAll('{', '{\n')));
  const reverted = gate();
  assert.equal(reverted.status, 1, reverted.stderr || reverted.stdout);
  assert.equal(JSON.parse(reverted.stdout).status, 'unchanged');
});

test('scan skips configured and generated directories and rejects a different file scope', t => {
  const { write, run } = project(t);
  write('.human-lsp.json', JSON.stringify({ ignore: ['ignored.js'] }));
  write('ignored.js', '  a()\n'.repeat(30));
  write('.dart_tool/generated.dart', '  a()\n'.repeat(30));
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

test('runs visual analysis across Dart and JavaScript with real dart format stability', t => {
  if (spawnSync('dart', ['--version']).status !== 0) return t.skip('Dart SDK not installed');
  const { write, run } = project(t);
  write('sample.dart', dartFormat(nestedDart));
  write('sample.js', 'const value = 42;');
  const baseline = run('check', '--format', 'json');
  assert.equal(baseline.status, 1, baseline.stderr || baseline.stdout);
  const before = JSON.parse(baseline.stdout);
  assert.deepEqual(before.files, ['sample.dart', 'sample.js']);
  assert.ok(before.diagnostics.some(item => item.path === 'sample.dart' && item.rule === 'nesting'));
  write('baseline.json', baseline.stdout);
  const gate = () => run('gate', '--baseline', 'baseline.json');
  write('sample.dart', dartFormat(nestedDart.replaceAll('{', '{\n')));
  const reverted = gate();
  assert.equal(reverted.status, 1, reverted.stderr || reverted.stdout);
  assert.equal(JSON.parse(reverted.stdout).status, 'unchanged');
  write('sample.dart', dartFormat(flatDart));
  const improved = gate();
  assert.equal(improved.status, 0, improved.stderr || improved.stdout);
  assert.equal(JSON.parse(improved.stdout).status, 'improved');
});

test('Dart formatter and gate accept grouped independent reads without a new warning', t => {
  if (spawnSync('dart', ['--version']).status !== 0) return t.skip('Dart SDK not installed');
  const { write, run } = project(t);
  const file = 'summary.dart';
  const signature = 'String label(({String name, String email}) user, ({int price, int qty}) product) {';
  const name = 'final name = user.name;';
  const email = 'final email = user.email;';
  const price = 'final price = product.price;';
  const qty = 'final qty = product.qty;';
  const result = "return '$name ($email): ${price * qty}';\n}";
  const show = (...rows) => dartFormat([signature, ...rows, result].join('\n'));
  write(file, show(name, price, email, qty));
  const before = run('check', '--format', 'json');
  assert.equal(before.status, 1, before.stderr || before.stdout);
  assert.deepEqual(JSON.parse(before.stdout).diagnostics.map(d => d.rule), ['mixed-contexts']);
  write('before.json', before.stdout);
  write(file, show(name, email, '', price, qty));
  const gate = run('gate', '--baseline', 'before.json');
  assert.equal(gate.status, 0, gate.stderr || gate.stdout);
  assert.equal(JSON.parse(gate.stdout).status, 'improved');
});
