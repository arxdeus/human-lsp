'use strict'

const assert = require('node:assert/strict')
const test = require('node:test')
const { scanLines } = require('../visual-lines')
const { analyzeFlags } = require('../visual-flags')

function reports(source) {
  const results = []
  analyzeFlags(scanLines(source), (...args) => results.push(args))
  return results
}

test('inline checks report once and preserve evaluation semantics in advice', () => {
  const results = reports('var canSubmit = true; if (a) { canSubmit = false; } if (b) { canSubmit = false; } if (canSubmit) { submit(); } if (canSubmit) log();')
  assert.equal(results.length, 1)
  assert.deepEqual(results[0].slice(0, 4), ['flag-driven-flow', 2, 0, 0])
  assert.match(results[0][5], /order and side effects/)
})

test('wrapped checks count both braced and unbraced flips, in physical rows', () => {
  const [result] = reports(`function save() {
  let blocked: boolean = false
  if (check(
    value)) {
    log()
    blocked = true
  }
  if (other)
    blocked = true
  if (
    !blocked) saveNow()
}`)
  assert.deepEqual(result.slice(0, 4), ['flag-driven-flow', 2, 1, 10])
})

test('duplicate writes in one check stay at the central limit of one', () => {
  const [result] = reports('bool ok = true; if (a) { ok = false; ok = false; } if (ok) go();')
  assert.equal(result[1], 1)
})

test('ignore unrelated writes, shadowing, masked code and resets', () => {
  for (const body of [
    'if (a) state.ok = false;',
    'if (a) { let ok = other(); ok = false; }',
    'function nested() { if (a) ok = false; }',
    '/* if (a) ok = false; */ print("if (b) ok = false;");',
    'if (a) ok = false; ok = true;',
    'if (a) ok = false || other;',
    'if (a) ok = true;',
  ]) assert.deepEqual(reports(`let ok = true; ${body} if (ok) go();`), [], body)
})

test('requires literal initialization and a later branch on that flag', () => {
  const checks = 'if (a) ok = false; if (b) ok = false;'
  assert.deepEqual(reports(`var ok = valid(); ${checks} if (ok) go();`), [])
  assert.deepEqual(reports(`var ok = true; ${checks} if (other) go(); return ok;`), [])
})
