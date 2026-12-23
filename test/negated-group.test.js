'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { analyze } = require('../visual');

const check = (source, filename = 'a.dart', rules) => analyze(source, { filename, rules })
  .map(d => [d.rule, d.measure, d.line, d.endLine]);

test('a negated group with another negation or mixed operators gets one warning', () => {
  assert.deepEqual(check('if (!(isGuest || !hasAccess)) open();'), [['negated-group', 1, 1, 1]]);
  assert.deepEqual(check('if (!(a && b || c)) open();'), [['negated-group', 1, 1, 1]]);
  assert.deepEqual(check('if (!(a && (b || !c))) open();'), [['negated-group', 2, 1, 1]]);
  assert.deepEqual(check('if (!(mode != other && ready)) open();'), [['negated-group', 1, 1, 1]]);
  assert.deepEqual(check('final ok = !(isGuest ||\n    !hasAccess);'), [['negated-group', 1, 1, 2]]);
});

test('groups that read as "not all", "none" or "not both set" stay quiet', () => {
  for (const source of [
    'if (!(a && b)) return;',
    'if (!(a || b)) return;',
    'if (!(x is User)) return;',
    'if (!(a == b)) return;',
    'assert(!(label != null && labelText != null));',
    'if (!isGuest && hasAccess) open();',
  ]) assert.deepEqual(check(source), [], source);
});

test('call arguments, null assertions, callbacks and masked text are not negated groups', () => {
  for (const source of [
    'if (!check(a || !b)) return;',
    'callback!(a || !b);',
    'if (!(items.any((x) => !x.ok) || ready)) go();',
    "print('!(a || !b)'); // !(a || !b)",
  ]) assert.deepEqual(check(source), [], source);
});

test('Python groups follow the same rule and the limit can be changed', () => {
  assert.deepEqual(check('if not (is_guest or not has_access):', 'a.py'), [['negated-group', 1, 1, 1]]);
  assert.deepEqual(check('if not (a is not None and b):', 'a.py'), []);
  assert.deepEqual(check('if (!(a || !b)) go();', 'a.js', { 'negated-group': 1 }), []);
  assert.deepEqual(check('if (!(a || !b)) go();', 'a.js', { 'negated-group': false }), []);
});
