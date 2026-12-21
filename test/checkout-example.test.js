'use strict';

const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { join } = require('node:path');
const { test } = require('node:test');

const root = join(__dirname, '..');
const before = 'examples/dart/checkout_nested.dart';
const after = 'examples/dart/checkout_readable.dart';
const run = (command, args) => spawnSync(command, args, { cwd: root, encoding: 'utf8' });

test('checkout refactor removes several distinct layout problems', () => {
  const result = run(process.execPath, ['cli.js', 'check', '--format', 'json', before, after]);
  assert.equal(result.status, 1, result.stderr || result.stdout);
  const { diagnostics, errors } = JSON.parse(result.stdout);
  assert.deepEqual(errors, []);
  assert.ok(diagnostics.every(item => item.path === before));
  const rules = new Set(diagnostics.map(item => item.rule));
  assert.ok(rules.has('nesting'));
  assert.ok(rules.size >= 2);
});

test('both checkout versions produce identical results for the runnable scenarios', t => {
  if (run('dart', ['--version']).status !== 0) return t.skip('Dart SDK not installed');
  const result = run('dart', ['run', 'examples/dart/checkout_compare.dart']);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.stdout.trim().split(/\r?\n/), [
    '(emptyCart, 0, 0, 0, 0)',
    '(missingShippingAddress, 0, 0, 0, 0)',
    '(invalidDiscount, 0, 0, 0, 0)',
    '(invalidItem, 0, 0, 0, 0)',
    '(invalidItem, 0, 0, 0, 0)',
    '(invalidItem, 0, 0, 0, 0)',
    '(accepted, 4000, 400, 499, 4099)',
    '(accepted, 5000, 500, 0, 4500)',
    '(accepted, 5000, 5000, 0, 0)',
  ]);
});
