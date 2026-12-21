'use strict'

const assert = require('node:assert/strict')
const test = require('node:test')
const { analyze } = require('../analyzer')

const clutterRules = ['statement-load', 'scattered-declarations', 'mixed-declarations']
const clutter = (source, options) => analyze(source, { throwOnParseError: true, ...options })
  .filter(diagnostic => clutterRules.includes(diagnostic.rule))
const measures = diagnostics => diagnostics.map(({ rule, measure, limit }) => [rule, measure, limit])
const calls = count => 'step(); '.repeat(count)

test('statement load counts direct statements in functions and control bodies, not lines', () => {
  const source = `${calls(13)} class Example { static { ${calls(13)} } }
    function run() { ${calls(12)} ; ; if (ready) { ${calls(14)} } }
    function withinLimit() { ${calls(12)} ; /* no statement */ }
    const expression = () => veryLongCall(1, 2, 3, 4, 5);
    switch (status) { case 1: ${calls(13)} }`
  assert.deepEqual(measures(clutter(source)), [
    ['statement-load', 13, 12], ['statement-load', 14, 12], ['statement-load', 13, 12],
  ])
  assert.deepEqual(measures(clutter('if (ready) step(); else ;', { rules: { 'statement-load': 0 } })), [
    ['statement-load', 1, 0],
  ])
})

test('scattered declarations counts runs separated by work in the same block', () => {
  const source = `function scattered() {
    const a = first(); /* same run */ ; let extra = a;
    consume(extra); const b = second();
    consume(b); const c = third();
    consume(c); const d = fourth(); return d;
  }
  function withinLimit() {
    const a = first(); consume(a);
    const b = second(); consume(b);
    const c = third(); return c;
  }
  function separateScopes() {
    { const a = first(); consume(a); }
    { const b = second(); consume(b); }
    { const c = third(); consume(c); }
    { const d = fourth(); consume(d); }
  }
  const a = first(); consume(a); const b = second(); consume(b);
  const c = third(); consume(c); const d = fourth(); consume(d);`
  assert.deepEqual(measures(clutter(source)), [['scattered-declarations', 4, 3]])
  assert.deepEqual(clutter('function run() { const a = 1; type Alias = number; const b = 2; }', {
    filename: 'example.ts', rules: { 'scattered-declarations': 1 },
  }), [])
})

test('mixed declarations counts declarators, not destructured names or loop initializers', () => {
  const source = `const first = next(), second = next(first), third = next(second);
    function run() {
      const { name, age } = person;
      const [x, y] = coords;
      for (let i = 0, j = 1; i < j; i++) step();
      for (const [k, v] of entries) step(k, v);
      for (const k in person) step(k);
      const { key, value } = entry, label = format(key, value);
    }`
  const diagnostics = clutter(source)
  assert.deepEqual(measures(diagnostics), [['mixed-declarations', 3, 1], ['mixed-declarations', 2, 1]])
  assert.match(diagnostics[0].suggestion, /scope, control flow, and initialization order/)
  assert.deepEqual(clutter('const first = next(); const second = next(first);'), [])
})

test('clutter measures and fingerprints are stable across formatting and trivia', () => {
  const compact = 'function run(){let a=f(),b=g(a);use(b);let c=h();use(c);}'
  const formatted = `function run() {
    ; // ignored trivia
    let a = f(),
        b = g(a);
    use(b);
    let c = h();
    use(c);
  }`
  const options = { rules: { 'statement-load': 3, 'scattered-declarations': 1 } }
  const signature = source => clutter(source, options).map(({ rule, measure, fingerprint }) => [rule, measure, fingerprint])
  assert.equal(signature(compact).length, 3)
  assert.deepEqual(signature(compact), signature(formatted))
  assert.deepEqual(clutter(compact, { rules: Object.fromEntries(clutterRules.map(rule => [rule, false])) }), [])
})
