'use strict';

const assert = require('node:assert/strict');
const test = require('node:test');
const { analyzeDeclarations } = require('../visual-declarations');

function analyze(source) {
  const lines = source.split('\n').map(text => {
    const code = text.replace(/"[^"]*"|\/\/.*$/g, match => ' '.repeat(match.length));
    return { text, code, comment: text.slice(code.trimEnd().length) };
  });
  const reports = [];
  analyzeDeclarations(lines, (...diagnostic) => reports.push(diagnostic));
  return reports;
}

const diagnostics = (source, rule, limit) => analyze(source)
  .filter(([name, count]) => name === rule && count > limit)
  .map(([, count, start, end]) => [count, start, end]);
const scattered = source => diagnostics(source, 'scattered-declarations', 3);
const mixed = source => diagnostics(source, 'mixed-declarations', 1);

test('Dart declaration runs are separated by work, not blank lines or comments', () => {
  const source = `void process() {
  final a = load();
  // More setup.

  var alias = a;
  use(alias);
  Map<String, List<int>>? items = loadItems();
  use(items);
  const c = 3;
  use(c);
  final String d = label();
  use(d);
}`;
  assert.deepEqual(scattered(source), [[4, 1, 10]]);
  assert.deepEqual(scattered(source.replace('  use(items);\n', '')), []);
  assert.match(analyze(source).at(-1)[5], /preserves scope, control flow, and initialization order/);
});

test('sibling indentation regions do not share declaration runs', () => {
  assert.deepEqual(scattered(`function process() {
  if (first) {
    let a = one();
    use(a);
    const b = two();
  }
  if (second) {
    var c = three();
    use(c);
    const d = four();
  }
}`), []);
});

test('same physical line counts independent bindings rather than all commas', () => {
  assert.deepEqual(mixed(`void process() {
  final Map<String, int> a = load<String, int>(1, 2), b = other(a);
  var (x, y) = pair(3, 4);
  final map = <String, int>{};
  int low = 0, high = 5;
  final items = <List<int>>[[1, 2]];
  const Widget(); final item = Widget();
}`), [[2, 1, 1], [2, 4, 4]]);
  assert.deepEqual(mixed(`function process() {
  const {name, age} = person, [x, y] = coords;
  const mapper: Map<string, number> = new Map<string, number>();
  const result = run<Type<A, B>, C>(1, 2);
  let a = x < y, b = 2;
  const message = "let x = 1, y = 2"; // var x = 1, y = 2;
  for (let i = 0, j = 1; i < j; i++) step();
  let first = 1; const second = 2;
}`), [[2, 1, 1], [2, 4, 4], [2, 7, 7]]);
});

test('wrapping bindings changes the diagnostic and preserves physical indices', () => {
  assert.deepEqual(mixed('let first = load(), second = load(first);'), [[2, 0, 0]]);
  assert.deepEqual(mixed('let first = load(),\n    second = load(first);'), []);
  assert.deepEqual(mixed('let first = load(),\n    second = load(first), third = load(second);'), [[2, 1, 1]]);
  assert.deepEqual(mixed('const a = load(\n  { x: 1, y: 2 }, z\n);'), []);
});

test('JavaScript runs change when work moves onto a declaration line', () => {
  const source = `function process() {
  const a = load();
  use(a);
  let b = load();
  use(b);
  var c = load();
  use(c);
  const d = load();
}`;
  assert.deepEqual(scattered(source), [[4, 1, 7]]);
  assert.deepEqual(scattered(source.replace('\n  use(b);', ' use(b);')), []);
});
