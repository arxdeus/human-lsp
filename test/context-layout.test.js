'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeContext } = require('../visual-context');

const limits = { 'mixed-contexts': 2, 'missing-group-gap': 1, 'sparse-declarations': 2 };
function findings(source, languageId = 'dart') {
  const result = [];
  analyzeContext(scanLines(source, { languageId }), (rule, measure, start, end, message, suggestion) => {
    assert.ok(message);
    assert.match(suggestion, /order/);
    if (measure > limits[rule]) result.push([rule, measure, start, end]);
  });
  return result;
}

const user = ['  final String name = user.name;', '  final id = user?.id;', '  final age = user.age;'];
const product = ['  final price = product.price;', '  final sku = product.sku;'];

test('receiver switches count transitions, not rows or unique receivers', () => {
  const rows = ['void show() {', user[0], user[1], product[0], user[2], product[1], '}'];
  assert.deepEqual(findings(rows.join('\n')), [['mixed-contexts', 3, 1, 5]]);
  assert.deepEqual(findings(rows.slice(0, 5).join('\n')), []);
  assert.deepEqual(findings('a.run();\nb.run();\nc.run();\nd.run();'), []);
  assert.deepEqual(findings('a.run()\nb.run()\na.stop()\nb.stop()', 'python'), [['mixed-contexts', 3, 0, 3]]);
});

test('only adjacent substantial declaration groups need a gap', () => {
  assert.deepEqual(findings([...user, ...product].join('\n')), [['missing-group-gap', 2, 0, 4]]);
  for (const separator of ['', '  // products', '  log(name);', '  final x = other.id;']) {
    assert.deepEqual(findings([...user, separator, ...product].join('\n')), []);
  }
  assert.deepEqual(findings([...user, product[0]].join('\n')), []);
  assert.deepEqual(findings('a.run();\na.stop();\nb.run();\nb.stop();'), []);
});

test('sparse declarations require a shared family, indentation and single blank gaps', () => {
  assert.deepEqual(findings(user.join('\r\n  \r\n')), [['sparse-declarations', 3, 0, 4]]);
  assert.deepEqual(findings(user.join('\n')), []);
  assert.deepEqual(findings(user.join('\n\n\n')), []);
  assert.deepEqual(findings(user.join('\n// note\n')), []);
  assert.deepEqual(findings([user[0], product[0], user[2]].join('\n\n')), []);
  assert.deepEqual(findings([user[0], user[1].trim(), user[2]].join('\n\n')), []);
});

test('masked Dart literals and comments cannot supply receivers', () => {
  const rows = [user[0], product[0], user[1], product[1]].join('\n');
  assert.deepEqual(findings(`final sample = r'''\n${rows}\n''';\n/*\n${rows}\n*/`), []);
});
