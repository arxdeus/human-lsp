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
    rule: 'nesting',
    startsAt: "return 'ready to ship';",
  },
  {
    name: 'named callbacks flatten a receipt copy',
    nested: 'callback_nested.dart',
    readable: 'callback_named.dart',
    rule: 'callback-nesting',
    startsAt: 'return writtenFile.length().then((byteCount) {',
  },
]

async function analyzeExample(file) {
  const filename = join(examples, file)
  const source = await readFile(filename, 'utf8')
  return { source, diagnostics: await analyze(source, { filename }) }
}

for (const { name, nested, readable, rule, startsAt } of cases) {
  test(`Dart readability: ${name}`, async () => {
    const before = await analyzeExample(nested)
    const after = await analyzeExample(readable)

    const sourceLines = before.source.split('\n')
    assert.ok(before.diagnostics.some(d => d.rule === rule && d.measure > d.limit &&
      sourceLines[d.line - 1]?.slice(d.column - 1).startsWith(startsAt)),
    `expected ${rule} at ${startsAt}`)
    assert.deepEqual(after.diagnostics, [])
  })
}
