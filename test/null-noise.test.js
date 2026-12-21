'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeNullNoise } = require('../visual-null');

function findings(source, limit = 3) {
  const found = [];
  analyzeNullNoise(scanLines(source, { languageId: 'dart' }), (rule, count, first, last, message, suggestion) => {
    assert.equal(rule, 'null-safety-noise');
    assert.match(message, /null/);
    assert.match(suggestion, /lazy fallback evaluation/);
    if (count > limit) found.push([count, first, last]);
  });
  return found;
}

test('null noise respects the central threshold and counts each operator once', () => {
  assert.deepEqual(findings('user?.name ?? guest'), []);
  assert.deepEqual(findings('user?.names?[0] ?? guest', 0), [[3, 0, 0]]);
  assert.deepEqual(findings('user?.names?[0] ?? guest'), []);
  assert.deepEqual(findings('user?.names?[0]! ?? guest'), [[4, 0, 0]]);
  assert.deepEqual(findings('(user?.profile ?? guest)?.name!'), [[4, 0, 0]]);
});

test('null noise spans leading and trailing continuations', () => {
  assert.deepEqual(findings(`
final title = user?.profile?.settings?.displayName
  ?? user?.profile?.name
  ?? user?.email
  ?? 'Guest';`), [[9, 1, 4]]);
  assert.deepEqual(findings(`user
  ?.profile?.name ??
  // fallback
  guest?.name;`), [[4, 0, 3]]);
});

test('null noise ignores unrelated punctuation, strings and comments', () => {
  assert.deepEqual(findings(`String? title; Map<String?, int?>? titles;
field!: String; String?[] labels;
return !!ready && !busy && x != y && y !== z;
value ??= ok ? a : b;
print('a?.b! ?? c?[0]'); /* ?[ */ // ??`, 0), []);
});

test('null noise separates arguments, statements, branches and independent lines', () => {
  assert.deepEqual(findings(`show(a?.b?.c, d?.e?.f);
a?.b?.c; d?.e?.f;
ready ? a?.b?.c : d?.e?.f
a?.b?.c
d?.e?.f`), []);
  assert.deepEqual(findings('a?.b?.call(c?.d?.e)?.f?.g'), [[4, 0, 0]]);
});
