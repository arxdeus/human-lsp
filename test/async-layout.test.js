'use strict';

const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { test } = require('node:test');
const { analyze } = require('../visual');
const { compareReports } = require('../gate');

const fixture = file => join(__dirname, '../examples/dart', file);
const rules = (source, overrides) => analyze(source, { rules: overrides }).map(item => item.rule);

test('awaited arguments count once per sibling, including named and generic calls', () => {
  const source = `await connect<User>(
  id: await readId(),
  // token: await fake(),
  token: await readToken() ?? await fallback(),
  name: await readName(),
);`;
  const diagnostics = analyze(source, { filename: 'session.dart' });
  assert.deepEqual(diagnostics.map(d => [d.rule, d.measure, d.line, d.endLine]), [
    ['async-argument-soup', 3, 1, 6],
  ]);
  assert.match(diagnostics[0].suggestion, /evaluation order/);
  assert.deepEqual(rules(source, { 'async-argument-soup': 3 }), ['nested-await']);
  assert.deepEqual(rules(source, { 'async-argument-soup': false }), ['nested-await']);
  assert.deepEqual(rules(source, { 'nested-await': false }), ['async-argument-soup']);
  assert.deepEqual(rules('send(await a(), await b());'), ['async-argument-soup']);
  assert.deepEqual(rules('await send(await get(await id()), await b());'), ['async-argument-soup', 'nested-await']);
});

test('callback bodies, records, batches and other calls are not sibling arguments', () => {
  for (const source of [
    'send(await id(), () async => await token());',
    'send(async () => await id(), async () => await token());',
    'send(await id(), async () => { await token(); });',
    'send(await id() ?? await fallback());',
    'send(await id(), "await token()");',
    'send(first(await id()), second(await token()));',
    'return (await id(), await token());',
    'final ids = [await first(), await second()];',
  ]) assert.deepEqual(rules(source), [], source);
  assert.deepEqual(rules('send(await a(), () async => await b(), await c());'), ['async-argument-soup']);
  assert.deepEqual(rules('await Future.wait([await a(), await b()]);'), ['await-in-batch']);
});

test('one nested-await points from the outer to the deepest argument, including wrapped calls', () => {
  const source = `await save(
  await load(
    await readId(),
  ),
);`;
  const issues = analyze(source);
  assert.equal(issues.length, 1);
  const [issue] = issues;
  assert.deepEqual([issue.rule, issue.measure, issue.line, issue.endLine], ['nested-await', 3, 1, 3]);
  assert.deepEqual(rules(source, { 'nested-await': 3 }), []);
  assert.deepEqual(rules(source, { 'nested-await': false }), []);
});

test('sequential work, loop bodies, nested callbacks and independent expressions stay quiet', () => {
  for (const source of [
    'await refresh(); await notify();',
    'for (final item in items) { await persist(item); }',
    'await retry(() async => await save());',
    'await withLock(async () => { await save(); });',
    'await Future.forEach(items, (item) async { await save(item); });',
    'await Promise.all(items.map(async item => await save(item)));',
    'final ready = await check() && await confirm();',
    'const label = "await save(await load())"; // await a().then(b)',
    'await load();\nother.then(parse);',
    'await load()\nother.then(parse)',
    'await pending\nother.then(parse)',
    'final same = await load() == other.then(parse);',
    'await for (final item in items) { show(item); }\nother.then(parse);',
    'try { return await read(); } finally { await close(); }',
  ]) assert.deepEqual(rules(source), [], source);
});

test('mixed styles and group calls report only relevant diagnostics at default thresholds', () => {
  assert.deepEqual(rules('await load()\n  .then<int>(parse);'), ['mixed-async-style']);
  assert.deepEqual(rules('await load().then(parse);', { 'mixed-async-style': false }), []);
  assert.deepEqual(rules('await Promise.all([await a(), await b()]);'), ['await-in-batch']);
  assert.deepEqual(rules('items.forEach((item) async => save(item));'), ['async-for-each']);
  assert.deepEqual(rules('read().then(parse).then(save).catchError(fail);'), ['async-chain']);
});

test('gate accepts explicit stages in the formatted receipt example', () => {
  function report(name) {
    const source = readFileSync(fixture(name), 'utf8');
    const diagnostics = analyze(source, { filename: name }).map(d => ({ ...d, path: 'receipt.dart' }));
    return { diagnostics };
  }
  const before = report('async_compact.dart');
  const after = report('async_steps.dart');
  assert.deepEqual(before.diagnostics.map(d => d.rule), ['mixed-async-style', 'nested-await']);
  assert.deepEqual(after.diagnostics, []);
  assert.equal(compareReports(before, after).status, 'improved');
});

test('Dart receipt examples preserve order, cleanup and failure propagation', t => {
  if (spawnSync('dart', ['--version']).status !== 0) return t.skip('Dart SDK not installed');
  const run = spawnSync('dart', ['run', fixture('async_compare.dart')], { encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
  assert.deepEqual(run.stdout.trim().split(/\r?\n/), [
    'id id.done load:42 load:42.done close close.done receipt',
    'id close close.done error:id',
    'id id.done load:42 close close.done error:load:42',
    'id id.done load:42 load:42.done close error:close',
  ]);
});
