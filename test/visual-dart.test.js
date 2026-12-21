'use strict'

const assert = require('node:assert/strict')
const { readFile } = require('node:fs/promises')
const { join } = require('node:path')
const test = require('node:test')
const { analyze } = require('../languages')

const examples = join(__dirname, '..', 'examples', 'dart')

const cases = [
  {
    name: 'guard clauses flatten nested shipping checks',
    nested: 'control_nested.dart',
    readable: 'control_guards.dart',
    expected: { rule: 'nesting', measure: 4, limit: 3 },
    startsAt: 'if (requested <= inStock)',
  },
  {
    name: 'named callbacks flatten a receipt copy',
    nested: 'callback_nested.dart',
    readable: 'callback_named.dart',
    expected: { rule: 'callback-nesting', measure: 3, limit: 2 },
    startsAt: '(byteCount) {',
  },
]

async function analyzeExample(file) {
  const filename = join(examples, file)
  const source = await readFile(filename, 'utf8')
  return { source, diagnostics: await analyze(source, { filename }) }
}

for (const { name, nested, readable, expected, startsAt } of cases) {
  test(`Dart readability: ${name}`, async () => {
    const before = await analyzeExample(nested)
    const after = await analyzeExample(readable)

    assert.equal(before.diagnostics.length, 1)
    const { rule, measure, limit, line, column } = before.diagnostics[0]
    assert.deepEqual({ rule, measure, limit }, expected)
    assert.ok(before.source.split('\n')[line - 1]?.slice(column - 1).startsWith(startsAt))
    assert.deepEqual(after.diagnostics, [])
  })
}
