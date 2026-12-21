'use strict';

// Delimiters preserve the outer call while reading its arguments. A callback
// starts its own sequence: its await is not an input to the enclosing call.
const tokens = /\b(?:Future\s*\.\s*wait|Promise\s*\.\s*all)\b(?:\s*<[^;()]*>)?|\??\.\s*then\s*(?:<[^;()]*>)?\s*(?=\()|=>|\?\?|&&|\|\||[\w$]+|\S/g;

function analyzeAwait(lines, report) {
  const stack = [];
  let frame = {};
  let previous;

  function finish() {
    const sequence = frame.sequence;
    if (!frame.owner && sequence?.depth > 1) {
      report('nested-await', sequence.depth, sequence.first, sequence.last,
        'An awaited call hides another await in its arguments',
        'Name the awaited input before the outer call. Preserve evaluation order and error handling.');
    }
    if (frame.then !== undefined) {
      report('mixed-async-style', 1, frame.start, frame.then,
        'The same step combines await and a then callback',
        'Consider naming the awaited result and the following step. Keep error handling and cleanup in the same scope.');
    }
    frame.sequence = frame.start = frame.then = undefined;
  }

  for (const [row, { code }] of lines.entries()) {
    if (!code.trim()) continue;
    // JS and other languages can terminate a statement without a semicolon.
    if (frame.sequence && previous !== 'await' && /^(?:\)|\]|[\w$]+)$/.test(previous) && /^\s*[\w$]/.test(code)) finish();
    for (const [token] of code.matchAll(tokens)) {
      if (token === 'await' && previous !== '.' && previous !== 'for') {
        finish();
        frame.start = row;
        frame.sequence = frame.owner ?? { first: row, last: row, depth: 1 };
        const depth = (frame.outerDepth ?? 0) + 1;
        if (depth > frame.sequence.depth) {
          frame.sequence.depth = depth;
          frame.sequence.last = row;
        }
      } else if (/^\??\./.test(token) && token.includes('then') && frame.sequence) {
        frame.then ??= row;
      } else if ('([{'.includes(token)) {
        stack.push(frame);
        // The batch rule explains these cases more accurately.
        const isolate = token === '{' || /^(?:Future|Promise)\s*\./.test(previous);
        const owner = frame.sequence ?? frame.owner;
        const outerDepth = (frame.outerDepth ?? 0) + Number(!!frame.sequence);
        frame = isolate ? {} : { owner, outerDepth };
      } else if (')]}'.includes(token)) {
        finish();
        frame = stack.pop() ?? {};
      } else if (token === '=>' || token === ';') {
        finish();
        frame = {};
      } else if (['for', '=', ',', '?', ':', '&&', '||', '??', '+', '-', '*', '/'].includes(token)) {
        finish();
      }
      previous = token;
    }
  }
  finish();
}

module.exports = { analyzeAwait };
