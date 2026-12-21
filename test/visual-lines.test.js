'use strict'

const assert = require('node:assert/strict')
const test = require('node:test')
const { scanLines } = require('../visual-lines')

const blank = text => ' '.repeat(text.length)
const literal = text => '@' + blank(text.slice(1))

function check(lines, expected, options, newline = '\n') {
  assert.deepEqual(scanLines(lines.join(newline), options), lines.map((text, i) => {
    const [code, comment = false] = expected[i]
    assert.equal(code.length, text.length)
    return { text, code, comment }
  }))
}

test('preserves physical CRLF rows, indentation, and UTF-16 columns', () => {
  const quoted = '"😀//{}"'
  const comment = '// 😀'
  check([`\tuse(${quoted}) ${comment}`, '', '\t  next()', ''], [
    [`\tuse(${literal(quoted)}) ${blank(comment)}`, true],
    [''],
    ['\t  next()'],
    [''],
  ], { filename: 'sample.js' }, '\r\n')
})

test('masks JS escapes, ordinary string continuations, and backticks', () => {
  const single = String.raw`'don\'t /* */'`
  const start = '"continued\\'
  const end = 'still quoted"'
  const template = '`first \\` //'
  check([`a(${single});`, `b(${start}`, `${end});`, `c(${template}`, '  ${x} /* fake */', 'end`); // real'], [
    [`a(${literal(single)});`],
    [`b(${literal(start)}`],
    [`${blank(end)});`],
    [`c(${literal(template)}`],
    [blank('  ${x} /* fake */')],
    [`${blank('end`')}); ${blank('// real')}`, true],
  ])
})

test('JS block comments do not nest; Dart block comments do', () => {
  const first = '  /* outer /* inner'
  const second = '  */ visible();'
  const last = '*/ after(); /* again */ done();'
  check([first, second], [[`  ${blank(first.slice(2))}`, true], ['     visible();', true]])
  check([first, '', second, last], [
    [`  ${blank(first.slice(2))}`, true],
    ['', true],
    [blank(second), true],
    [`   after(); ${blank('/* again */')} done();`, true],
  ], { filename: 'nested.dart' })
})

test('masks Dart raw strings and both triple quote styles', () => {
  const raw = 'r"ends with \\"'
  const first = "'''one"
  const middle = '  // only string text'
  const end = "  '''"
  const rawTriple = 'r"""raw \\'
  const closingRawTriple = '  \\"""'
  check([`a(${raw});`, `b(${first}`, middle, `${end});`, `c(${rawTriple}`, `${closingRawTriple});`], [
    [`a(${literal(raw)});`],
    [`b(${literal(first)}`],
    [blank(middle)],
    [`${blank(end)});`],
    [`c(${literal(rawTriple)}`],
    [`${blank(closingRawTriple)});`],
  ], { filename: 'test.dart' })
})

test('recovers after an unfinished ordinary quote and masks unfinished blocks', () => {
  check(['"unfinished', 'next(); /*', '', '  still in comment'], [
    [literal('"unfinished')],
    ['next();   ', true],
    ['', true],
    [blank('  still in comment'), true],
  ])
})
