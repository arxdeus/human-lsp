'use strict';

const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const path = require('node:path');
const test = require('node:test');
const { analyze } = require('../analyzer.js');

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

async function runServer(t, chunks) {
  const child = spawn(process.execPath, [path.join(__dirname, '../lsp.js')]);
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
  // Keep the input pipe open so exit must terminate the server on its own.
  const [code, signal] = await closed;
  assert.equal(signal, null);
  assert.equal(Buffer.concat(errors).toString(), '');
  return { code, messages: decode(Buffer.concat(output)) };
}

test('stdio LSP opens, changes, closes, and shuts down', { timeout: 5000 }, async t => {
  const uri = 'file:///test.md';
  const text = '😀 In conclusion, it is important to note that we must delve into this multifaceted tapestry.';
  const expected = analyze(text);
  assert.ok(expected.length, 'fixture should trigger the analyzer');
  const open = frame('textDocument/didOpen', { textDocument: { uri, version: 1, text } });
  const split = open.indexOf(Buffer.from('😀')) + 1;
  const { code, messages } = await runServer(t, [
    frame('initialize', { capabilities: { textDocument: { publishDiagnostics: { versionSupport: true } } } }, 0),
    open.subarray(0, 10),
    open.subarray(10, split),
    Buffer.concat([
      open.subarray(split),
      frame('textDocument/didChange', { textDocument: { uri, version: 2 }, contentChanges: [{ text: 'Hi.' }] }),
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

test('stdio LSP exits with status 1 before shutdown', { timeout: 5000 }, async t => {
  const { code, messages } = await runServer(t, [frame('exit')]);
  assert.equal(code, 1);
  assert.deepEqual(messages, []);
});
