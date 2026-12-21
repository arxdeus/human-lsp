'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeStages } = require('../visual-stages');

function findings(source, limits = { 'fragmented-helpers': 2, 'mixed-abstraction': 1 }) {
  const found = [];
  analyzeStages(scanLines(source, { languageId: 'dart' }), (rule, measure, start, end, message, suggestion) => {
    assert.ok(message && suggestion);
    if (measure > limits[rule]) found.push([rule, measure, start, end]);
  });
  return found;
}

const pair = `String getName() => user.name;
String getTrimmed() => getName().trim();`;

test('reports a maximal chain, including the first helper', () => {
  assert.deepEqual(findings(pair), []);
  assert.deepEqual(findings(pair, { 'fragmented-helpers': 1 }), [['fragmented-helpers', 2, 0, 1]]);
  assert.deepEqual(findings(`class UserView {
  ${pair.replace('\n', '\n  ')}
  String getLowercase() => getTrimmed().toLowerCase();
  String getNormalized() { return getLowercase(); }
}`), [['fragmented-helpers', 4, 1, 4]]);
});

test('independent, masked, and non-adjacent helpers do not extend a chain', () => {
  assert.deepEqual(findings(`${pair}
String getEmail() => user.email;
String getPhone() => user.phone;
String getLabel() => 'getPhone()';
// String getLowercase() => getTrimmed();`), []);
  assert.deepEqual(findings(`${pair}\nfinal separator = 1;\nString next() => getTrimmed();`), []);
});

const request = `  final body = jsonEncode(order);
  final response = await http.post(url, body: body);
  final result = jsonDecode(response.body);`;

test('counts transport steps between application operations', () => {
  assert.deepEqual(findings(`Future<void> checkout() async {
  await validateOrder();
${request}
  await notifyCustomer(result);
}`), [['mixed-abstraction', 3, 1, 5]]);
});

test('plain API helpers, separate blocks and masked calls stay quiet', () => {
  assert.deepEqual(findings(`Future<Result> send() async {
${request}
  return Result.fromJson(result);
}`), []);
  assert.deepEqual(findings(`  await validateOrder();
  // jsonEncode(order);
  print('http.post(url)');
  final result = jsonDecode(body);
  await notifyCustomer(result);`), []);
  assert.deepEqual(findings(`  await validateOrder();
${request}
}
void other() {
  notifyCustomer(result);
}`), []);
});
