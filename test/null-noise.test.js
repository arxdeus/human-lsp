'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeNullNoise } = require('../visual-null');
const { analyze } = require('../visual');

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

test('flat fallbacks with simple fields stay readable after naming the deep path', () => {
  const title = "return displayName ?? profile?.name ?? user?.email ?? 'Guest';";
  assert.deepEqual(findings(title), []);
  assert.deepEqual(findings(title, 2), [[3, 0, 0]]);
  assert.deepEqual(findings('a ?? b ?? c ?? d ?? e'), [[4, 0, 0]]);
});

test('independent checks stay separate and a row of fallbacks only gets one warning', () => {
  assert.deepEqual(findings('if (a?.x && b?.y && c?.z && d?.t) work();'), []);
  const source = 'return a ?? b ?? c ?? d ?? e;';
  assert.deepEqual(analyze(source).map(d => d.rule), ['null-safety-noise']);
  assert.deepEqual(analyze(source, { rules: { 'null-safety-noise': false } }).map(d => d.rule), ['dense-condition']);
});
