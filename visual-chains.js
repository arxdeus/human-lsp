'use strict';

// Consume a call head as one token. Keep cascades and spreads distinct from
// ordinary member access, and accept common generic methods like map<T>().
const tokens = /\??\.{2,}|(?:\??\.\s*)?[\p{ID_Start}_$][\p{ID_Continue}$]*(?:<[\p{ID_Continue}$.,?<>\s]+>)?\s*\(|[\p{ID_Continue}$]+|\S/gu;
const group = /^(?:if|while|for|switch|with|catch|return|throw|yield|case|await|assert|in|not|and|or)\s*\($/;

function analyzeChains(lines, report) {
  const stack = [];
  let chain;

  function finish() {
    if (!chain) return;
    report('long-chain', chain.count, chain.start, chain.end,
      'Many chained calls make intermediate results hard to track',
      'Name an intermediate result at a meaningful boundary, preserving evaluation order.');
    chain = undefined;
  }

  for (const [row, { code }] of lines.entries()) {
    let depth = 0;
    let peak = 0;
    for (const [token] of code.matchAll(tokens)) {
      if (token.endsWith('(')) {
        const call = token !== '(' && !group.test(token);
        const method = token.startsWith('.') || token.startsWith('?.');
        if (!method) finish();
        // Suspend the receiver while reading arguments. A callback can have
        // its own chain, but its calls never extend the enclosing one.
        stack.push({ row, call, method, receiver: chain });
        chain = undefined;
        if (call) peak = Math.max(peak, ++depth);
      } else {
        finish();
        if (token !== ')') continue;
        const frame = stack.pop();
        if (!frame) continue;
        if (frame.call && frame.row === row) depth--;
        if (frame.method) {
          chain = frame.receiver ?? { start: frame.row, count: 0 };
          chain.count++;
          chain.end = row;
        }
      }
    }
    if (peak) report('horizontal-nesting', peak, row, row,
      'Nested calls on one row bury the innermost operation',
      'Split nested arguments across rows or name an intermediate value.');
  }
  finish();
}

module.exports = { analyzeChains };
