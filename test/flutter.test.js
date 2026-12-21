'use strict';

const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { test } = require('node:test');
const { analyze } = require('../languages');

async function analyzeDart(source, filename = 'sample.dart') {
  return analyze(source, { filename });
}

const load = name => readFileSync(join(__dirname, '../examples/dart', name), 'utf8');

test('deep Flutter widget tree is flagged; the same UI with named subtrees is not', async () => {
  const nested = load('widgets_nested.dart');
  const issues = await analyzeDart(nested);
  assert.ok(issues.some(d => d.rule === 'nested-calls' && d.measure >= 5));
  assert.deepEqual(await analyzeDart(load('widgets_extracted.dart')), []);
});

test('compacting only the widget return expression trades visual depth for row width', async () => {
  const expanded = load('widgets_nested.dart');
  const returnStart = expanded.indexOf('  return Center(');
  const returnEnd = expanded.indexOf(';', returnStart) + 1;
  const compactRow = expanded.slice(returnStart, returnEnd).replace(/\n[ \t]*/g, ' ');
  const compact = expanded.slice(0, returnStart) + compactRow + expanded.slice(returnEnd);
  const expandedIssues = await analyzeDart(expanded);
  const compactIssues = await analyzeDart(compact);

  assert.ok(expandedIssues.some(d => d.rule === 'nested-calls'));
  assert.ok(!expandedIssues.some(d => d.rule === 'line-width'));
  assert.ok(!compactIssues.some(d => d.rule === 'nested-calls' || d.rule === 'nesting'));
  assert.ok(compactIssues.some(d => d.rule === 'line-width' && d.measure === compactRow.length));
});

test('a flat Dart call chain and sibling widget calls stay below visual limits', async () => {
  const source = `
import 'package:flutter/widgets.dart';

Iterable<String> labels(Iterable<String> names) => names
    .map((name) => name.trim())
    .where((name) => name.isNotEmpty)
    .take(20)
    .skip(1)
    .toSet()
    .toList();

Widget buildList() => Column(
  children: [
    Text('a'),
    Text('b'),
    Text('c'),
    Text('d'),
    Text('e'),
  ],
);
`;
  assert.deepEqual(await analyzeDart(source), []);
});
