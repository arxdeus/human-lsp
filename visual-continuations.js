'use strict';

const tokens = /\??\.{2,}|\?\.|[\p{ID_Continue}$]+|\S/gu;
const continuation = /^(?:then|catchError|whenComplete|catch|finally)$/;

function analyzeContinuations(lines, report) {
  const stack = [];
  let chain;
  let dot;
  let method = false;
  let angles = 0;

  function finish() {
    if (chain) {
      report('async-chain', chain.count, chain.start, chain.end,
        'Many async continuations make error handling and cleanup hard to follow',
        'Name the stages or use await with matching error and finalization scopes. Preserve concurrency.');
    }
    chain = undefined;
    dot = undefined;
    method = false;
    angles = 0;
  }

  for (const [row, { code }] of lines.entries()) {
    for (const [token] of code.matchAll(tokens)) {
      // Keep a pending call head across rows, including nested Dart type arguments.
      if (method && token === '<') {
        angles++;
        continue;
      }
      if (angles && token === '>') {
        angles--;
        continue;
      }
      if (angles && /^[\p{ID_Continue}$.,?]+$/u.test(token)) continue;
      if (dot !== undefined && !method && continuation.test(token)) {
        method = true;
        continue;
      }
      if (method && !angles && token === '(') {
        // Suspend the receiver until its matching close. Callback chains are independent.
        stack.push(chain ?? { start: dot, count: 0 });
        chain = undefined;
        dot = undefined;
        method = false;
        continue;
      }
      if (dot === undefined && (token === '.' || token === '?.')) {
        dot = row;
        continue;
      }
      finish();
      if (token === '(') stack.push(undefined);
      if (token === ')') {
        chain = stack.pop();
        if (chain) {
          chain.count++;
          chain.end = row;
        }
      }
    }
  }
  finish();
}

module.exports = { analyzeContinuations };
