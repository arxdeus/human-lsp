'use strict'

const assert = require('node:assert/strict')
const test = require('node:test')
const { analyze } = require('../analyzer')

const OFF = Object.fromEntries([
  'nesting', 'callback-nesting', 'complexity', 'dense-condition', 'nested-ternary',
].map(rule => [rule, false]))
const only = (rule, limit, filename) => ({ filename, rules: { ...OFF, [rule]: limit } })

test('control nesting ignores plain blocks, else-if chains and enclosing function scope', () => {
  const source = `if (a) {
  {
    function helper() { if (x) return 1 }
    if (b) work()
    else if (c) while (d) finish()
  }
}`
  const diagnostics = analyze(source, only('nesting', 2))
  assert.equal(diagnostics.length, 1)
  assert.deepEqual(diagnostics[0], {
    rule: 'nesting',
    measure: 3,
    limit: 2,
    message: 'Control flow is deeply nested (3, limit 2).',
    suggestion: 'Use guard clauses or extract a named function to flatten this control flow.',
    line: 5,
    column: 17,
    endLine: 5,
    endColumn: 35,
    fingerprint: diagnostics[0].fingerprint,
  })
  assert.ok(diagnostics[0].fingerprint)
})

test('callback nesting counts function arguments, including optional calls and TS wrappers', () => {
  const source = `outer(() => {
    next?.(function () { last((() => done()) as () => void) })
    function helper() { separate(() => done()) }
  })`
  const diagnostics = analyze(source, only('callback-nesting', 2, 'file.ts'))
  assert.equal(diagnostics.length, 1)
  assert.equal(diagnostics[0].line, 2)
  assert.match(diagnostics[0].message, /\(3, limit 2\)/)
})

test('cyclomatic complexity is calculated independently per function', () => {
  const source = `function outer(a, b) {
    if (a && b) return inner(a)
    function inner(x) {
      switch (x) { case 1: break; case 2: break; default: break }
      try { return x ? a : b } catch { return 0 }
    }
  }`
  const diagnostics = analyze(source, only('complexity', 3))
  assert.equal(diagnostics.length, 1)
  assert.equal(diagnostics[0].line, 3)
  assert.match(diagnostics[0].message, /\(5, limit 3\)/)
})

test('density reports a logical chain once and nested ternaries separately', () => {
  const source = 'if ((a && b) || (c && (d ?? e))) f(x ? y : z ? u : v)'
  const diagnostics = analyze(source)
  assert.deepEqual(diagnostics.map(d => d.rule), ['dense-condition', 'nested-ternary'])
  assert.match(diagnostics[0].message, /\(4, limit 3\)/)
  assert.equal(diagnostics[0].column, 5)
  assert.deepEqual(analyze(source, { rules: OFF }), [])
  assert.deepEqual(analyze(source, { rules: { 'dense-condition': 4, 'nested-ternary': 2 } }), [])
})

test('fingerprints ignore layout and syntax trivia without conflating repeated diagnostics', () => {
  const original = `const greet = (x) => x ? 'open' : x ? 'closed' : 'unknown'
const duplicate = (x) => x ? 'open' : x ? 'closed' : 'unknown'`
  const formatted = `// Greeting labels

const greet = x => (
  x ? "open" : (x ? "closed" : "unknown")
);

const duplicate = x => x ? "open" : x ? "closed" : "unknown";`
  const before = analyze(original)
  const after = analyze(formatted)
  assert.equal(before.length, 2)
  assert.notEqual(before[0].fingerprint, before[1].fingerprint)
  assert.notEqual(before[0].line, after[0].line)
  assert.deepEqual(after.map(d => d.fingerprint), before.map(d => d.fingerprint))
  assert.deepEqual(analyze(`const note = 'added';\n${formatted}`).map(d => d.fingerprint),
    before.map(d => d.fingerprint))
})

test('parses JS, JSX, TS, and TSX with filename-specific syntax', () => {
  const sources = {
    'index.js': 'const label = a ? b : c ? d : e',
    'index.jsx': 'const label = <div>{a ? b : c ? d : e}</div>',
    'index.ts': 'const label = <string>(a ? b : c ? d : e)',
    'index.tsx': 'const label: JSX.Element = <div>{a ? b : c ? d : e}</div>',
    'index.cts': "import module from 'x'; const label: string = a ? b : c ? d : e",
  }
  for (const [filename, source] of Object.entries(sources)) {
    assert.deepEqual(analyze(source, { filename }).map(d => d.rule), ['nested-ternary'], filename)
    assert.deepEqual(analyze(source).map(d => d.rule), ['nested-ternary'], `no filename: ${filename}`)
  }
  assert.deepEqual(analyze('const  x    = 1 ;\n\n'), [])
})

test('malformed editor input is ignored by default but strict parsing throws', () => {
  const filename = 'index.tsx'
  assert.deepEqual(analyze('if (', { filename }), [])
  assert.throws(() => analyze('if (', { filename, throwOnParseError: true }),
    error => error instanceof SyntaxError && error.loc.line === 1 && error.loc.column === 4)
})
