'use strict'

const assert = require('node:assert/strict')
const test = require('node:test')
const { analyze } = require('../dart')

const filename = 'widget.dart'
const strict = { filename, throwOnParseError: true }
const measures = (findings, rule) => findings.filter(d => d.rule === rule).map(d => d.measure)

test('reports all five structural rules from Dart AST nodes', async () => {
  const source = `
void run() {
  if ((a && b) || (c && (d || e))) {
    for (final item in items) {
      while (ready) {
        if (item != null) {
          load(() {
            runLater(action: () => queue(() => x ? y ? z : w : v));
          });
        }
      }
    }
  }
}`
  const findings = await analyze(source, { ...strict, rules: { complexity: 7 } })
  assert.deepEqual(findings.map(d => [d.rule, d.measure, d.limit, d.line, d.column]), [
    ['complexity', 9, 7, 2, 1],
    ['dense-condition', 4, 3, 3, 7],
    ['nesting', 4, 3, 6, 9],
    ['callback-nesting', 3, 2, 8, 42],
    ['nested-ternary', 2, 1, 8, 52],
  ])
  for (const diagnostic of findings) {
    assert.match(diagnostic.fingerprint, /^[\da-f]{64}$/)
    assert.match(diagnostic.message, /\(\d+, limit \d+\)\.$/)
    assert.ok(diagnostic.suggestion)
    assert.ok(diagnostic.endLine >= diagnostic.line)
    assert.ok(diagnostic.endColumn > 0)
  }
})

test('resets scope depths and complexity and does not count else-if as another nesting level', async () => {
  const findings = await analyze(`
class Screen {
  Screen() : label = ready ? 'yes' : 'no' {
    if (ready) {} else if (pending) { while (busy) {} }
  }
  final String label;
  int get count => ready ? 1 : 0;
  void render() {
    if (ready) {
      int local() { if (pending) return 1; return 0; }
      renderWith(() {
        final notACallback = () => ready;
        if (pending) renderWith((() => ready));
      });
    }
  }
}`, { ...strict, rules: { nesting: 1, complexity: 1, 'callback-nesting': 0 } })
  assert.deepEqual(measures(findings, 'nesting'), [2])
  assert.deepEqual(measures(findings, 'complexity'), [5, 2, 2, 2, 2])
  assert.deepEqual(measures(findings, 'callback-nesting'), [1, 2])
})

test('counts collection control flow, try/catch and guarded switch arms', async () => {
  const findings = await analyze(`
List<int> values() {
  try {
    return [if (ready) for (final value in items) switch (value) {
      0 => 1,
      _ when ready => 2,
      _ => 3,
    }];
  } on StateError catch (error) {
    return [];
  }
}`, { ...strict, rules: { nesting: 2, complexity: 5 } })
  assert.deepEqual(measures(findings, 'nesting'), [3, 4])
  assert.deepEqual(measures(findings, 'complexity'), [6])
})

test('keeps fingerprints across whitespace, comments, and trailing commas', async () => {
  const compact = 'void run(){if(a&&b&&c&&d){for(final n in ns){while(e){if(f){load(()=>next(task:()=>queue(()=>a?b?c:d:e)));}}}}}'
  const formatted = `
void run() {
  // Formatting does not change diagnostic identity.
  if (a && b && c && d) {
    for (final n in ns) {
      while (e) {
        if (f) {
          load(
            () => next(
              task: () => queue(() => a ? b ? c : d : e),
            ),
          );
        }
      }
    }
  }
}`
  const rules = { complexity: 0, 'dense-condition': 2 }
  const [before, after] = await Promise.all([
    analyze(compact, { ...strict, rules }),
    analyze(formatted, { ...strict, rules }),
  ])
  assert.ok(new Set(before.map(d => d.rule)).size === 5)
  const identities = findings => findings.map(({ rule, measure, fingerprint }) => [rule, measure, fingerprint])
  assert.deepEqual(identities(before), identities(after))
  assert.notDeepEqual(before.map(d => d.line), after.map(d => d.line))
})

test('ignores comments and strings as syntax and uses UTF-16 diagnostic columns', async () => {
  const source = 'void f() { /* if (a && b) {} */ print("😀 if (a && b) {} "); if (ready) {} }'
  const findings = await analyze(source, { ...strict, rules: { nesting: 0, 'dense-condition': 0, complexity: 2 } })
  assert.deepEqual(findings.map(d => [d.rule, d.column, d.endColumn]), [
    ['nesting', source.indexOf('if (ready)') + 1, source.lastIndexOf('}')],
  ])
  assert.deepEqual(await analyze(source, { ...strict, rules: { nesting: false, complexity: -1 } }), [])
})

test('discards recovered trees in lenient mode and rejects ERROR or MISSING in strict mode', async () => {
  for (const source of ['void f() { if (ready) {', 'void f() {\n  final x = 1\n}']) {
    assert.deepEqual(await analyze(source, { filename, rules: { nesting: 0, complexity: 0 } }), [])
    await assert.rejects(analyze(source, strict), error => {
      assert.ok(error instanceof SyntaxError)
      assert.ok(error.loc.line >= 1)
      assert.ok(error.loc.column >= 0)
      assert.equal(error.pos, error.loc.index)
      return true
    })
  }
  await assert.rejects(analyze('void f() {\n  final x = 1\n}', strict), { loc: { line: 2, column: 13, index: 24 } })
  assert.deepEqual(await analyze('', strict), [])
})
