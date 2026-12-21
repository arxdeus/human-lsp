'use strict';

const { extname } = require('node:path');

// Adapters translate their own AST into the shared diagnostic contract.
// Lazy loading keeps one language's parser off the startup path of the others.
const web = {
  extensions: ['.js', '.jsx', '.mjs', '.cjs', '.ts', '.tsx', '.mts', '.cts'],
  languageIds: { javascript: '.js', javascriptreact: '.jsx', typescript: '.ts', typescriptreact: '.tsx' },
  load: () => require('./analyzer'),
};
const dart = {
  extensions: ['.dart'],
  languageIds: { dart: '.dart' },
  load: () => require('./dart'),
};

const byExtension = new Map();
const byLanguageId = new Map();
for (const adapter of [web, dart]) {
  for (const ext of adapter.extensions) byExtension.set(ext, adapter);
  for (const [id, ext] of Object.entries(adapter.languageIds)) byLanguageId.set(id, { adapter, ext });
}

function resolve(filename, languageId) {
  const adapter = filename && byExtension.get(extname(filename).toLowerCase());
  if (adapter) return { adapter, filename };
  const fallback = byLanguageId.get(languageId);
  if (fallback) return { adapter: fallback.adapter, filename: `document${fallback.ext}` };
  return null;
}

function supports(filename, languageId) {
  return resolve(filename, languageId) !== null;
}

async function analyze(source, options = {}) {
  const input = resolve(options.filename, options.languageId);
  if (!input) throw new Error(`Unsupported source language: ${options.filename ?? options.languageId ?? 'unknown'}`);
  return input.adapter.load().analyze(source, { ...options, filename: input.filename });
}

module.exports = { supports, analyze };
