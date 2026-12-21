'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { analyze } = require('../visual');

function check(rule, source, rules = {}) {
  return analyze(source, { filename: 'sample.dart', rules }).filter(d => d.rule === rule);
}

test('comments repeating call names differ from rationale, documentation and directives', () => {
  const source = `// Get user
final user = getUser();
// Save user
saveUser(user);
// Update UI
updateUI();`;
  const repeated = check('echo-comment', source);
  assert.deepEqual(repeated.map(d => d.line), [1, 3, 5]);
  assert.deepEqual(check('echo-comment', `/// Get user
getUser();
// Save user before the token expires
saveUser(user);
// ignore: deprecated_member_use
updateUI();`), []);
  assert.deepEqual(check('echo-comment', source, { 'echo-comment': false }), []);
});

test('the same literal must occur in several visible comparisons or calculations', () => {
  const source = `if (subtotal >= 5000) ship();
if (order.amount < 5000) charge();
if (cart.total > 5_000) notify();`;
  const [issue] = check('magic-literal', source);
  assert.deepEqual([issue.measure, issue.line, issue.endLine], [3, 1, 3]);
  assert.deepEqual(check('magic-literal', source.replace(/5_?000/g, 'shippingThreshold')), []);
  assert.deepEqual(check('magic-literal', 'if (x > 0) run();\n'.repeat(4)), []);
  assert.deepEqual(check('magic-literal', '// if (x > 5000) run();\n'.repeat(4)), []);
  assert.equal(check('magic-literal', `if (status == 'pending') waiting();\n`.repeat(3)).length, 1);
  assert.deepEqual(check('magic-literal', `print('pending');\n`.repeat(3)), []);
});

test('Dart annotations duplicating constructors differ from explicit interface types', () => {
  const source = `void load() {
  final User user = User();
  final Cart cart = Cart();
  final Price price = Price();
}`;
  assert.equal(check('redundant-type', source)[0].measure, 3);
  assert.deepEqual(check('redundant-type', source.replaceAll('= ', '= Mock')), []);
  assert.deepEqual(check('redundant-type', source.replace(/final \w+ /g, 'final ')), []);
});

test('alternating independent if blocks and actions are explicitly not a problem', () => {
  assert.deepEqual(analyze(`if (enabled) {
  initialize();
}
refresh();
if (authenticated) {
  loadProfile();
}
updateState();
if (mounted) {
  render();
}`), []);
});

test('grouping declarations by receiver does not create distant-use warnings', () => {
  const source = `final name = user.name;
final email = user.email;
final phone = user.phone;

final subtotal = cart.subtotal;
final discount = cart.discount;
final total = subtotal - discount;

sendReceipt(name, email, phone, total);`;
  assert.deepEqual(analyze(source), []);
});
