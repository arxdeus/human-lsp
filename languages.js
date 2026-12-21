'use strict';

const { extname } = require('node:path');
const { analyze: analyzeVisual } = require('./visual');

// Selection for directory scans and editor buffers, not dispatch to parsers.
const extensions = new Set(('.dart .js .jsx .cjs .mjs .ts .tsx .cts .mts .py .rs .go .java .kt .kts .swift .c .h .cc .cpp .hpp .cs .rb .php .lua .sh .bash .zsh .scala .sql .css .scss .html .vue .svelte .zig .ex .exs').split(' '));
const ignoredIds = new Set(['plaintext', 'markdown', 'log']);

function supports(filename, languageId) {
  return Boolean((filename && extensions.has(extname(filename).toLowerCase())) ||
    (languageId && !ignoredIds.has(languageId)));
}

async function analyze(source, options = {}) {
  return analyzeVisual(source, options);
}

module.exports = { supports, analyze };
