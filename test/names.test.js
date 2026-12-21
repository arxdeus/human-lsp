'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeNames } = require('../visual-names');

function reports(source, filename = 'example.dart') {
  const results = [];
  analyzeNames(scanLines(source, { filename }), (rule, measure, start, end, message, suggestion) => {
    assert.ok(message && suggestion);
    results.push([rule, measure, start, end]);
  });
  return results;
}

test('first visible local use counts physical rows, not members, keys or masked text', () => {
  assert.deepEqual(reports(`void run() {
  final String id = read();
  // print(id);
  print('id');

  log(id: other.id);
  print(idSuffix);
  print(id);
  print(id);
}`), [['distant-use', 6, 1, 7]]);
});

test('passes exact distance to coordinator, ignores unused locals and class fields', () => {
  assert.deepEqual(reports(`class Sample {
  final int field = 1;
  void run() {
    final unused = field;
    int count = 0;




    print(count);
  }
  void other() { print(unused); }
}`), [['distant-use', 5, 4, 9]]);
});

test('nested shadowing restores outer binding and sibling scopes stay separate', () => {
  assert.deepEqual(reports(`final userId = read();
if (ready) {
  final userId = other();
  print(userId);
}
if (done) {
  final userld = read();
  print(userId);
}`), [['distant-use', 1, 2, 3], ['distant-use', 7, 0, 7]]);
});

test('negation uses the terminal predicate and word boundaries', () => {
  assert.deepEqual(reports(`if (!user.isNotVerified) return;
if (!account.isDisabled()) return;
if (!user.isVerified || !notice || !isNotable) return;
if (user!.isDisabled != true) return;
print('!isDisabled'); // !isNotReady
if (!disabled.isReady) return;`), [
    ['double-negative', 1, 0, 0], ['double-negative', 1, 1, 1],
  ]);
});

test('only exact glyph collisions form groups, not prefixes or ordinary numbering', () => {
  assert.deepEqual(reports(`final userId = read();
final userName = read();
var userld = read();
final item0 = read();
final item1 = read();
final itemO = read();`), [
    ['lookalike-names', 2, 0, 2], ['lookalike-names', 2, 3, 5],
  ]);
});

test('other languages use the same masked line contract', () => {
  assert.deepEqual(reports(`const item0: number = 1;
let itemO = 2;`, 'sample.ts'), [['lookalike-names', 2, 0, 1]]);
  assert.deepEqual(reports('if not is_disabled: # !isDisabled', 'sample.py'),
    [['double-negative', 1, 0, 0]]);
});

test('a multiline initializer is not work between declaration and first use', () => {
  const source = `void show() {
  final values = [
    read(),
    read(),
    read(),
    read(),
    read(),
  ];
  print(values);
}`;
  assert.deepEqual(reports(source), [['distant-use', 1, 1, 8]]);
});
