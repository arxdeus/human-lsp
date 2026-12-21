'use strict';

const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { test } = require('node:test');
const { analyze } = require('../visual');

const rules = (source, options) => analyze(source, options).map(d => d.rule);
const fixture = file => readFileSync(join(__dirname, '../examples/dart', file), 'utf8');

test('shares structural syntax but reacts to the actual indentation and line wrapping', () => {
  const narrow = 'void run() {\n  log(1);\n}';
  const offset = 'void run() {\n                    log(1);\n}';
  assert.deepEqual(rules(narrow, { filename: 'sample.dart' }), []);
  assert.deepEqual(rules(offset, { filename: 'sample.dart' }), ['visual-indent']);
  assert.deepEqual(rules('func()\n\n\n\nnext()', { filename: 'sample.py' }), ['visual-gap']);
  assert.deepEqual(rules('short()', { rules: { 'line-width': 4 } }), ['line-width']);
});

test('declaration examples distinguish scanning clutter from useful adjacent bindings', () => {
  const options = { filename: 'decls.dart' };
  assert.deepEqual(rules(fixture('declarations_scattered.dart'), options), ['scattered-declarations', 'mixed-declarations']);
  assert.deepEqual(rules(fixture('declarations_grouped.dart'), options), []);
});

test('a tall wall of rows is flagged without interpreting code syntax', () => {
  const rows = Array.from({ length: 14 }, (_, i) => `  op(${i})`);
  const options = { filename: 'sample.py' };
  assert.deepEqual(rules(`def run():\n${rows.join('\n')}`, options), ['statement-load']);
  rows.splice(7, 0, '');
  assert.deepEqual(rules(`def run():\n${rows.join('\n')}`, options), []);
});

test('closure-only and masked comments do not generate fake nesting', () => {
  const text = `void printInfo() {\n  /*\n                    if (a && b && c && d && e) {\n  */\n  print('&& || && ||');\n}`;
  assert.deepEqual(rules(text, { filename: 'sample.dart' }), []);
});

test('Python comments and docstrings do not look like code, and // is not a comment', () => {
  const { scanLines } = require('../visual-lines');
  const [division, , docContent] = scanLines('x = 8 // 2 # explanation\n"""\n    a && b && c && d && e\n"""', { filename: 'example.py' });
  assert.equal(division.code.trimEnd(), 'x = 8 // 2');
  assert.equal(division.comment, true);
  assert.equal(docContent.code.trim(), '');
});
