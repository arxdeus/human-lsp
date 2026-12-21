'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeAsyncGroups } = require('../visual-async-groups');

function findings(source, languageId = 'javascript') {
  const found = [];
  analyzeAsyncGroups(scanLines(source, { languageId }), (rule, count, first, last, message, suggestion) => {
    assert.match(message, /unclear|obscure/);
    assert.match(suggestion, /order.*timing.*error/);
    found.push([rule, count, first, last]);
  });
  return found;
}

test('async callbacks span the forEach call', () => {
  assert.deepEqual(findings(`items.forEach(async item => save(item));
items.forEach(async ({ id }) => {
  await save(id);
});
items.forEach(async function saveItem(item) { await save(item); });`), [
    ['async-for-each', 1, 0, 0], ['async-for-each', 1, 1, 3], ['async-for-each', 1, 4, 4],
  ]);
  assert.deepEqual(findings(`items.forEach(
  (Item item) async { await save(item); }
);
items.forEach((item) async => save(item));`, 'dart'), [
    ['async-for-each', 1, 0, 2], ['async-for-each', 1, 3, 3],
  ]);
});

test('ignore Future.forEach, synchronous callbacks and lookalikes', () => {
  assert.deepEqual(findings(`Future.forEach(items, (x) async => save(x));
Future.forEach((x) async {});
items.forEach((x) { schedule(() async => save(x)); });`, 'dart'), []);
  assert.deepEqual(findings(`items.forEach(async => save(async));
items.forEach(async);
items.forEach(x => run(async () => save(x)));
// items.forEach(async x => save(x));
log('Promise.all([await x()])');`), []);
});

test('count only immediate awaits and report inclusive batch ranges', () => {
  assert.deepEqual(findings(`await Future.wait<List<T>>([
  await foo(), /* ] */
  ...items.map((x) async => await save(x)),
  await bar(),
], eagerError: true);`, 'dart'), [['await-in-batch', 2, 0, 4]]);
  assert.deepEqual(findings(`await Promise.all([foo(), await bar(), async () => await baz()]);`),
    [['await-in-batch', 1, 0, 0]]);
});

test('outer awaits, deferred callbacks and unrelated APIs are not batch entries', () => {
  assert.deepEqual(findings(`await Promise.all([foo(), bar()]);
await Promise.all(items.map(async x => await save(x)));
Promise.all([async () => { await run(); }, ...items.map(async x => await save(x))]);
other.all([await foo()]);`), []);
  assert.deepEqual(findings('await Future.wait(items.map((x) async => await save(x)));', 'dart'), []);
});
