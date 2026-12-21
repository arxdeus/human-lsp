'use strict';
const assert = require('node:assert/strict');
const { test } = require('node:test');
const { compareReports } = require('../gate');

const item = (fingerprint, measure = 4) => ({ path: 'a.js', rule: 'nesting', fingerprint, measure });
const compare = (before, after) => compareReports({ diagnostics: before }, { diagnostics: after });

test('regression outweighs resolution and duplicate fingerprints retain multiplicity', () => {
  const result = compare([item('a'), item('b')], [item('a'), item('a')]);
  assert.equal(result.status, 'regressed');
  assert.deepEqual(result.added, [item('a')]);
  assert.deepEqual(result.resolved, [item('b')]);
});

test('compares measurements but ignores diagnostic positions', () => {
  assert.equal(compare([item('a')], [{ ...item('a'), line: 42 }]).status, 'unchanged');
  assert.equal(compare([item('a')], [item('a', 5)]).status, 'regressed');
  assert.equal(compare([item('a', 5)], [item('a')]).status, 'improved');
});
