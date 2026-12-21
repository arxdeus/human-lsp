'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeChains } = require('../visual-chains');

function findings(source) {
  const limits = { 'horizontal-nesting': 3, 'long-chain': 6 };
  const results = [];
  analyzeChains(scanLines(source, { languageId: 'dart' }), (rule, count, first, last) => {
    if (count > limits[rule]) results.push([rule, count, first, last]);
  });
  return results;
}

test('horizontal depth counts the deepest path on each physical row', () => {
  assert.deepEqual(findings(`outer(
    a(b(c(d())), e(), f()),
    a(b(c())),
  );`), [['horizontal-nesting', 4, 1, 1]]);
  assert.deepEqual(findings(`if (((a(b(c()))))) return (f(g(h())));
    Row(children: [Text('a'), Text('b'), Text('c'), Text('d')]);`), []);
});

test('method runs resume after lambdas and end on the final closing row', () => {
  const six = `names
    ?.map<String>((name) => name.trim().toLowerCase())
    .where((name) => name.isNotEmpty)
    .take(20).skip(1).toSet().toList()`;
  assert.deepEqual(findings(six), []);
  assert.deepEqual(findings(`${six} // keep going
    .join(
      ',',
    );`), [['long-chain', 7, 1, 6]]);
});

test('single-row chains exclude the factory and report once per run', () => {
  assert.deepEqual(findings('make().a().b().c().d().e().f().g().h();'),
    [['long-chain', 8, 0, 0]]);
});

test('independent expressions, cascades and masked calls do not accumulate', () => {
  assert.deepEqual(findings(`pair(a.b().c().d().e(), f.g().h().i());
    x.a().b().c().d() + y.e().f().g();
    x..a()..b()..c()..d()..e()..f()..g();
    print('a(b(c(d())))'); // x.a().b().c().d().e().f().g()
  `), []);
});
