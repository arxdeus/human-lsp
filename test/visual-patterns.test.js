'use strict';

const assert = require('node:assert/strict');
const { test } = require('node:test');
const { analyze } = require('../visual');
const { compareReports } = require('../gate');

function check(rule, source, rules) {
  return analyze(source, { filename: 'example.dart', rules }).filter(d => d.rule === rule);
}

const complexSwitch = `CheckoutResult checkoutOrder(CheckoutOrder order) => switch (order) {
  CheckoutOrder(:final items) when items.isEmpty => CheckoutFailure.emptyCart,
  CheckoutOrder(hasShippingAddress: false) =>
    CheckoutFailure.missingShippingAddress,
  CheckoutOrder(discountPercent: < 0 || > 100) =>
    CheckoutFailure.invalidDiscount,
  _ => _priceCart(order.items, order.discountPercent),
};`;

test('checkout pattern switch yields a single warning for the whole region', () => {
  const [issue] = check('busy-switch', complexSwitch);
  assert.deepEqual([issue.measure, issue.line, issue.endLine], [3, 1, 8]);
  assert.deepEqual(check('busy-switch', complexSwitch, { 'busy-switch': 3 }), []);
  assert.deepEqual(check('busy-switch', complexSwitch, { 'busy-switch': false }), []);
});

test('ordinary enum switches, result expressions and quoted patterns stay quiet', () => {
  const source = `final next = switch (state) {
  State.ready => run(task, () => process()),
  State.waiting => log('when (...) =>'),
  State.finished => null,
  State.failed => fail(),
};`;
  assert.deepEqual(check('busy-switch', source), []);
});

test('separate pattern switches are not added together', () => {
  const one = `final next = switch (state) {
  Ready(:final task) => run(task),
  Waiting(:final id) => wait(id),
  _ => null,
};`;
  assert.deepEqual(check('busy-switch', one + '\n' + one), []);
});

const wrappers = `Result validate(Order order) {
  if (order.empty) return const Result(Status.empty);
  if (order.invalid) return const Result(Status.invalid);
  if (order.expired) return const Result(Status.expired);
  return Result(Status.ok, payload: order);
}`;

test('repeated status wrappers are reported together, not a single payload-bearing result', () => {
  const [issue] = check('repeated-wrapper', wrappers);
  assert.deepEqual([issue.measure, issue.line, issue.endLine], [3, 2, 4]);
  const distinctMethods = `Result example() {\n  return const Result(Status.empty);\n}\n`;
  assert.deepEqual(check('repeated-wrapper', distinctMethods.repeat(3)), []);
  const direct = wrappers.replace(/const Result\((Status\.\w+)\)/g, '$1');
  assert.deepEqual(check('repeated-wrapper', direct), []);
});

test('positional booleans in a multiline call are distinct from collections and named arguments', () => {
  const rule = 'positional-flags';
  const source = 'send(\n  order, true,\n  false, // dry run\n);';
  const [issue] = check(rule, source);
  assert.deepEqual([issue.measure, issue.line, issue.endLine], [2, 1, 4]);
  for (const clean of ['send(order, notify: true, dryRun: false);', 'send([true, false]);',
    'send(true); send(false);', 'return (true, false);', 'send(encode(true), false);',
    'send("true, false", true);', '// send(true, false);']) {
    assert.deepEqual(check(rule, clean), [], clean);
  }
  assert.deepEqual(check(rule, source, { [rule]: false }), []);
});

test('gate rejects replacing two readability problems with one new noisy switch', () => {
  const report = source => ({ diagnostics: analyze(source).map(item => ({ ...item, path: 'example.dart' })) });
  const before = report(wrappers.replace(/(if .+?\)) (return .+;)/g, '$1 {\n    $2\n  }'));
  const delta = compareReports(before, report(complexSwitch));
  assert.deepEqual(delta.resolved.map(item => item.rule), ['guard-wall', 'repeated-wrapper']);
  assert.deepEqual(delta.added.map(item => item.rule), ['busy-switch']);
  assert.equal(delta.status, 'regressed');
});
