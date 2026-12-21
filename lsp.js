#!/usr/bin/env node
'use strict';

const { analyze } = require('./analyzer.js');
const { fileURLToPath } = require('node:url');
const { loadConfig, supported, isIgnored } = require('./config');

const documents = new Set();
const headerEnd = '\r\n\r\n';
let pending = Buffer.alloc(0);
let contentLength = null;
let initialized = false;
let shuttingDown = false;
let options = {};
let root = process.cwd();
let config;
let sendVersion = false;

function send(message) {
  const body = JSON.stringify({ jsonrpc: '2.0', ...message });
  process.stdout.write(`Content-Length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
}

function error(id, code, message) {
  send({ id, error: { code, message } });
}

function publish(uri, diagnostics, version) {
  const params = { uri, diagnostics };
  if (sendVersion && Number.isInteger(version)) params.version = version;
  send({ method: 'textDocument/publishDiagnostics', params });
}

function updateDocument({ uri, version }, text) {
  documents.add(uri);
  let filename;
  try { filename = fileURLToPath(uri); } catch { /* Untitled documents have no file path. */ }
  const findings = filename && (!supported.test(filename) || isIgnored(root, filename, config.ignore))
    ? [] : analyze(text, { ...options, filename, throwOnParseError: false });
  const diagnostics = findings.map(diagnostic => ({
    range: {
      start: { line: diagnostic.line - 1, character: diagnostic.column - 1 },
      end: { line: diagnostic.endLine - 1, character: diagnostic.endColumn - 1 },
    },
    severity: 2,
    source: 'human-lsp',
    code: diagnostic.rule,
    message: diagnostic.suggestion
      ? `${diagnostic.message}\nSuggestion: ${diagnostic.suggestion}`
      : diagnostic.message,
  }));
  publish(uri, diagnostics, version);
}

function dispatch(message) {
  if (!message || message.jsonrpc !== '2.0' || typeof message.method !== 'string') {
    error(null, -32600, 'Invalid Request');
    return;
  }
  const { id, method, params } = message;
  const request = Object.prototype.hasOwnProperty.call(message, 'id');
  if (method === 'exit' && !request) {
    // Let stdout drain any responses generated in the same input chunk.
    process.exitCode = shuttingDown ? 0 : 1;
    process.stdin.destroy();
    return;
  }
  if (shuttingDown) {
    if (request) error(id, -32600, 'Server has shut down');
    return;
  }
  if (method === 'initialize' && request && !initialized) {
    try {
      const rootUri = params?.rootUri ?? params?.workspaceFolders?.[0]?.uri;
      root = rootUri?.startsWith('file:') ? fileURLToPath(rootUri) : (params?.rootPath || process.cwd());
      config = loadConfig(root);
    } catch (cause) {
      error(id, -32602, `Could not load human-lsp configuration: ${cause.message}`);
      return;
    }
    initialized = true;
    options = { rules: { ...config.rules, ...params?.initializationOptions?.rules } };
    sendVersion = params?.capabilities?.textDocument?.publishDiagnostics?.versionSupport === true;
    send({ id, result: { capabilities: { textDocumentSync: { openClose: true, change: 1 } } } });
    return;
  }
  if (!initialized) {
    if (request) error(id, -32002, 'Server not initialized');
    return;
  }
  if (request) {
    if (method === 'shutdown') {
      shuttingDown = true;
      documents.clear();
      send({ id, result: null });
    } else if (method === 'initialize') {
      error(id, -32600, 'Server is already initialized');
    } else {
      error(id, -32601, 'Method not found');
    }
    return;
  }

  const document = params?.textDocument;
  if (typeof document?.uri !== 'string') return;
  switch (method) {
    case 'textDocument/didOpen':
      if (typeof document.text === 'string') updateDocument(document, document.text);
      break;
    case 'textDocument/didChange': {
      if (!documents.has(document.uri)) break;
      const changes = params.contentChanges;
      const last = Array.isArray(changes) ? changes[changes.length - 1] : undefined;
      if (typeof last?.text === 'string' && !last.range) updateDocument(document, last.text);
      break;
    }
    case 'textDocument/didClose':
      if (documents.delete(document.uri)) publish(document.uri, []);
      break;
  }
}

process.stdin.on('data', chunk => {
  pending = pending.length ? Buffer.concat([pending, chunk]) : chunk;
  while (!process.stdin.destroyed) {
    if (contentLength === null) {
      const end = pending.indexOf(headerEnd);
      if (end < 0) return;
      const header = pending.toString('ascii', 0, end);
      const match = /^Content-Length:[ \t]*(\d+)[ \t]*$/im.exec(header);
      pending = pending.subarray(end + headerEnd.length);
      contentLength = match ? Number(match[1]) : NaN;
      if (!Number.isSafeInteger(contentLength)) {
        error(null, -32700, 'Invalid Content-Length');
        process.exitCode = 1;
        process.stdin.destroy();
        return;
      }
    }
    if (pending.length < contentLength) return;
    const body = pending.toString('utf8', 0, contentLength);
    pending = pending.subarray(contentLength);
    contentLength = null;
    let message;
    try {
      message = JSON.parse(body);
    } catch {
      error(null, -32700, 'Parse error');
      continue;
    }
    dispatch(message);
  }
});
