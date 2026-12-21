'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeNegativeBranches } = require('../visual-negative');

function findings(source, languageId = 'javascript') {
  const found = [];
  analyzeNegativeBranches(scanLines(source, { languageId }), (rule, count, first, last, message, suggestion) => {
    if (count <= 3) return;
    assert.match(message, /main path/);
    assert.match(suggestion, /positive.*avoid double negatives/);
    found.push([rule, count, first, last]);
  });
  return found;
}

const body = 'open();\nread();\nwrite();\nclose();';

test('measures code rows inside else, including inline endpoints', () => {
  assert.deepEqual(findings(`if (!ready) { warn(); } else { ${body} }`),
    [['negative-first-branch', 4, 0, 3]]);
  assert.deepEqual(findings(`if (!ready) { warn(); } else {
    open();
    // read();

    write();
    close();
  }`), []);
});

test('pairs nested braces across masked strings and comments in Dart', () => {
  assert.deepEqual(findings(`// if (!other) {
if (!user.isReady())
{
  warn();
  return;
}
else {
  print('}');
  /* } */
  if (active) {
    run();
  }
}`, 'dart'), [['negative-first-branch', 4, 1, 12]]);
});

test('ignores comparisons, compound tests, long first branches and guards', () => {
  for (const condition of ['ready', 'ready != null', '!ready === false', '!!ready', '!ready && active']) {
    assert.deepEqual(findings(`if (${condition}) { warn(); } else { ${body} }`), []);
  }
  assert.deepEqual(findings(`if (!ready) { log();\nwarn();\nreturn; } else { ${body} }`), []);
  assert.deepEqual(findings(`if (!ready) { return; }\n${body}`), []);
  assert.deepEqual(findings(`if (!ready) { return; } else if (active) { ${body} }`), []);
  assert.deepEqual(findings(`if (active) { return; } else\nif (!ready) { warn(); } else { ${body} }`), []);
});
