'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolveLimits } = require('../rules');
const { scanLines } = require('../visual-lines');
const { analyzeGuards } = require('../visual-guards');

function findings(source, overrides) {
  const limits = resolveLimits(overrides);
  const found = [];
  analyzeGuards(scanLines(source, { languageId: 'dart' }), (rule, count, first, last, message, suggestion) => {
    if (limits[rule] === false || count <= limits[rule]) return;
    assert.ok(message && suggestion);
    assert.doesNotMatch(suggestion, /switch/i);
    found.push([rule, count, first, last]);
  });
  return found;
}

const short = 'if (bad) return error;\n';
const heavy = 'if (bad) {\n  return error;\n}\n';

test('guard shapes have independent limits and inclusive ranges', () => {
  assert.deepEqual(findings(short.repeat(3) + heavy), []);
  assert.deepEqual(findings(heavy.repeat(2) + short.repeat(4)), []);
  assert.deepEqual(findings('\n' + heavy.repeat(3) + short.repeat(4) + 'if (done) { return; }'), [
    ['guard-wall', 3, 1, 9], ['guard-run', 5, 10, 14],
  ]);
  assert.deepEqual(findings(short.repeat(3), { 'guard-run': 2 }), [['guard-run', 3, 0, 2]]);
});

test('non-guards interrupt runs and masked punctuation does not', () => {
  for (const gap of ['\n', 'work();\n', 'if (bad) { log(); return error; }\n', '// if (bad) return;\n']) {
    assert.deepEqual(findings(short.repeat(2) + gap + short.repeat(2)), []);
  }
  const wrapped = `if (failed(')') ||
    invalid()) {
  return Error(
    '};'); // )
}`;
  assert.deepEqual(findings(heavy.repeat(2) + wrapped), [['guard-wall', 3, 0, 10]]);
});

test('checkout validation before and after the readable rewrite', () => {
  const old = `CheckoutResult checkoutOrder(CheckoutOrder order) {
  if (order.items.isEmpty) {
    return const CheckoutResult(CheckoutStatus.emptyCart);
  }
  if (!order.hasShippingAddress) {
    return const CheckoutResult(CheckoutStatus.missingShippingAddress);
  }
  if (order.discountPercent < 0 || order.discountPercent > 100) {
    return const CheckoutResult(CheckoutStatus.invalidDiscount);
  }`;
  assert.deepEqual(findings(old), [['guard-wall', 3, 1, 9]]);
  const current = readFileSync(require.resolve('../examples/dart/checkout_readable.dart'), 'utf8');
  assert.deepEqual(findings(current), []);
});
