'use strict';

const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { readFileSync } = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const { analyze } = require('../languages');

function frame(method, params, id) {
  const body = JSON.stringify({ jsonrpc: '2.0', method, params, id });
  return Buffer.from(`Content-Length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
}

function decode(buffer) {
  const messages = [];
  while (buffer.length) {
    const separator = buffer.indexOf('\r\n\r\n');
    assert.notEqual(separator, -1);
    const match = /^Content-Length: (\d+)$/.exec(buffer.toString('ascii', 0, separator));
    assert.ok(match);
    const start = separator + 4;
    const end = start + Number(match[1]);
    assert.ok(end <= buffer.length);
    messages.push(JSON.parse(buffer.toString('utf8', start, end)));
    buffer = buffer.subarray(end);
  }
  return messages;
}

async function runServer(t, chunks, { endInput = false } = {}) {
  const child = spawn(process.execPath, [path.join(__dirname, '../cli.js'), 'lsp']);
  t.after(() => child.kill());
  const output = [];
  const errors = [];
  child.stdout.on('data', chunk => output.push(chunk));
  child.stderr.on('data', chunk => errors.push(chunk));
  const closed = once(child, 'close');
  for (const chunk of chunks) {
    await new Promise((resolve, reject) => child.stdin.write(chunk, error => {
      if (error) reject(error);
      else resolve();
    }));
  }
  // By default, keep the input pipe open so exit must terminate the server on its own.
  if (endInput) child.stdin.end();
  const [code, signal] = await closed;
  assert.equal(signal, null);
  assert.equal(Buffer.concat(errors).toString(), '');
  return { code, messages: decode(Buffer.concat(output)) };
}

test('stdio LSP opens, changes, closes, and shuts down', { timeout: 5000 }, async t => {
  const uri = 'file:///test.js';
  const text = [
    'function run() {',
    '  if (a) {',
    '    if (b) {',
    '      if (c) {',
    '        if (d) {',
    '          act("😀");',
    '        }',
    '      }',
    '    }',
    '  }',
    '}',
  ].join('\n');
  const expected = await analyze(text, { filename: 'test.js' });
  assert.ok(expected.some(item => item.rule === 'nesting'), 'fixture should trigger visual nesting');
  const open = frame('textDocument/didOpen', { textDocument: { uri, version: 1, text } });
  const split = open.indexOf(Buffer.from('😀')) + 1;
  const { code, messages } = await runServer(t, [
    frame('initialize', { capabilities: { textDocument: { publishDiagnostics: { versionSupport: true } } } }, 0),
    open.subarray(0, 10),
    open.subarray(10, split),
    Buffer.concat([
      open.subarray(split),
      frame('textDocument/didChange', { textDocument: { uri, version: 2 }, contentChanges: [{ text: 'act();' }] }),
      frame('textDocument/didClose', { textDocument: { uri } }),
      frame('example/unknown', {}, 1),
      frame('shutdown', undefined, 'stop'),
      frame('example/unknown', {}, 2),
      frame('exit'),
    ]),
  ]);
  assert.equal(code, 0);
  assert.equal(messages.length, 7);
  assert.deepEqual(messages[0], {
    jsonrpc: '2.0', id: 0, result: { capabilities: { textDocumentSync: { openClose: true, change: 1 } } },
  });
  assert.equal(messages[1].method, 'textDocument/publishDiagnostics');
  assert.equal(messages[1].params.uri, uri);
  assert.equal(messages[1].params.version, 1);
  assert.equal(messages[1].params.diagnostics.length, expected.length);
  messages[1].params.diagnostics.forEach((diagnostic, index) => {
    const original = expected[index];
    assert.equal(diagnostic.source, 'human-lsp');
    assert.equal(diagnostic.code, original.rule);
    assert.ok(diagnostic.message.includes(original.message));
    if (original.suggestion) assert.ok(diagnostic.message.includes(original.suggestion));
    assert.deepEqual(diagnostic.range, {
      start: { line: original.line - 1, character: original.column - 1 },
      end: { line: original.endLine - 1, character: original.endColumn - 1 },
    });
  });
  assert.deepEqual(messages[2].params, { uri, version: 2, diagnostics: [] });
  assert.deepEqual(messages[3].params, { uri, diagnostics: [] });
  assert.equal(messages[4].error.code, -32601);
  assert.deepEqual(messages[5], { jsonrpc: '2.0', id: 'stop', result: null });
  assert.equal(messages[6].error.code, -32600);
});

test('Dart LSP publishes four decision warnings and clears them after refactoring', { timeout: 5000 }, async t => {
  const uri = 'file:///decisions.dart';
  const fixture = layout => readFileSync(path.join(__dirname, `../examples/dart/decisions_${layout}.dart`), 'utf8');
  const { code, messages } = await runServer(t, [
    frame('initialize', { capabilities: {} }, 0),
    frame('textDocument/didOpen', { textDocument: { uri, version: 1, languageId: 'dart', text: fixture('dense') } }),
    frame('textDocument/didChange', { textDocument: { uri, version: 2 }, contentChanges: [{ text: fixture('clear') }] }),
    frame('shutdown', undefined, 1),
    frame('exit'),
  ]);
  assert.equal(code, 0);
  assert.deepEqual(messages[1].params.diagnostics.map(d => d.code), [
    'null-safety-noise', 'async-argument-soup', 'flag-driven-flow', 'negative-first-branch',
  ]);
  assert.deepEqual(messages[2].params.diagnostics, []);
});

test('Dart LSP publishes hidden detail warnings and clears them', { timeout: 5000 }, async t => {
  const uri = 'file:///details.dart';
  const fixture = name => readFileSync(path.join(__dirname, `../examples/dart/details_${name}.dart`), 'utf8');
  const { code, messages } = await runServer(t, [
    frame('initialize', { capabilities: {} }, 0),
    frame('textDocument/didOpen', { textDocument: { uri, version: 1, languageId: 'dart', text: fixture('hidden') } }),
    frame('textDocument/didChange', { textDocument: { uri, version: 2 }, contentChanges: [{ text: fixture('clear') }] }),
    frame('shutdown', undefined, 1),
    frame('exit'),
  ]);
  assert.equal(code, 0);
  assert.deepEqual(messages[1].params.diagnostics.map(d => [d.code, d.range.start.line]),
    [['broken-pattern', 7], ['negated-group', 12]]);
  assert.deepEqual(messages[2].params.diagnostics, []);
});

test('stdio LSP exits with status 1 before shutdown', { timeout: 5000 }, async t => {
  const { code, messages } = await runServer(t, [frame('exit')]);
  assert.equal(code, 1);
  assert.deepEqual(messages, []);
});

async function checkDartDiagnostics(t, uri, options) {
  const text = 'void run(bool flag) {\n  print(flag);\n}';
  const { code, messages } = await runServer(t, [Buffer.concat([
    frame('initialize', {
      initializationOptions: { rules: { nesting: 0 } },
      capabilities: { textDocument: { publishDiagnostics: { versionSupport: true } } },
    }, 0),
    frame('textDocument/didOpen', { textDocument: { uri, languageId: 'dart', version: 1, text } }),
    frame('textDocument/didChange', { textDocument: { uri, version: 2 }, contentChanges: [{ text }] }),
    frame('textDocument/didChange', {
      textDocument: { uri, version: 3 },
      contentChanges: [{ text: 'void run() { print(1); }' }],
    }),
    frame('textDocument/didClose', { textDocument: { uri } }),
    frame('shutdown', undefined, 1), frame('exit'),
  ])], options);
  assert.equal(code, 0);
  assert.equal(messages.length, 6);
  assert.equal(messages[1].method, 'textDocument/publishDiagnostics');
  const { diagnostics } = messages[1].params;
  assert.deepEqual(diagnostics.map(item => item.code), ['nesting']);
  assert.equal(diagnostics[0].range.start.line, 1);
  assert.deepEqual(messages[1].params, { uri, version: 1, diagnostics });
  assert.deepEqual(messages[2].params, { uri, version: 2, diagnostics });
  assert.deepEqual(messages[3].params, { uri, version: 3, diagnostics: [] });
  assert.deepEqual(messages[4].params, { uri, diagnostics: [] });
  assert.deepEqual(messages[5], { jsonrpc: '2.0', id: 1, result: null });
}

test('stdio LSP publishes Dart file diagnostics in document version order', { timeout: 10000 },
  t => checkDartDiagnostics(t, 'file:///test.dart', { endInput: true }));

test('stdio LSP retains the Dart language ID for changes to untitled buffers', { timeout: 10000 },
  t => checkDartDiagnostics(t, 'untitled:Untitled-1'));

test('stdio LSP uses workspace configuration and ignores configured paths', { timeout: 5000 }, async t => {
  const fs = require('node:fs');
  const os = require('node:os');
  const { pathToFileURL } = require('node:url');
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'human-lsp-workspace-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.writeFileSync(path.join(root, '.human-lsp.json'), JSON.stringify({ rules: { nesting: 0 }, ignore: ['generated'] }));
  const open = file => frame('textDocument/didOpen', { textDocument: {
    uri: pathToFileURL(path.join(root, file)).href,
    text: 'const x = <number>value;\nif (x) {\n  act();\n}',
  } });
  const { code, messages } = await runServer(t, [Buffer.concat([
    frame('initialize', { rootUri: pathToFileURL(root).href }, 0),
    open('source.ts'), open('generated/source.ts'),
    frame('shutdown', undefined, 1), frame('exit'),
  ])]);
  assert.equal(code, 0);
  assert.deepEqual(messages[1].params.diagnostics.map(item => item.code), ['nesting']);
  assert.deepEqual(messages[2].params.diagnostics, []);
});
