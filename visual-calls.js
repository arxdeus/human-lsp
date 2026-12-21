'use strict';

// Match only a complete return of a wrapper around a qualified constant.
// Avoid treating arbitrary nested arithmetic or a receipt with data as noise.
const wrappedValue = /\breturn\s+(?:const\s+|new\s+)?([A-Z]\w*)\s*\(\s*([A-Z]\w*)\.([a-zA-Z_]\w*)\s*,?\s*\)\s*;?\s*$/;

function analyzeWrappers(lines, report) {
  const groups = new Map();
  function flush() {
    for (const { count, first, last, wrapper, type } of groups.values()) {
      report('repeated-wrapper', count, first, last,
        `Repeated ${wrapper} calls obscure the distinct ${type} values`,
        'Consider a named result constant or return the value directly if the API allows it. Keep any meaningful payload.');
    }
    groups.clear();
  }

  for (const [index, { code }] of lines.entries()) {
    if (!code.trim()) continue;
    // A new method starts a new group. Sibling if bodies stay together.
    const header = code.trimStart();
    if (!/^(?:if|else|for|while|switch|catch)\b/.test(header) && /\)\s*(?:async\s*)?\{\s*$/.test(header)) flush();
    const match = wrappedValue.exec(code);
    if (!match) continue;
    const [, wrapper, type] = match;
    const key = `${wrapper}:${type}`;
    const previous = groups.get(key);
    if (previous && index - previous.last > 8) flush();
    const group = groups.get(key) ?? { count: 0, first: index, wrapper, type };
    group.count++;
    group.last = index;
    groups.set(key, group);
  }
  flush();
}

// An argument counts only if its entire visible text is true or false.
// Separate calls, named arguments and collection elements are not positional flags.
function analyzeFlags(lines, report) {
  const stack = [];
  function endArgument(frame) {
    if (/^(true|false)$/.test(frame.token)) frame.count++;
    frame.token = '';
  }
  for (const [index, { code }] of lines.entries()) {
    for (let i = 0; i < code.length; i++) {
      const ch = code[i];
      const top = stack.at(-1);
      if ('([{'.includes(ch)) {
        if (top) top.token = '*';
        const name = ch === '(' && code.slice(0, i).match(/([\w$]+|>)\s*$/)?.[1];
        const call = name && !/^(?:return|yield|case|if|for|while|switch|catch)$/.test(name);
        stack.push({ call, start: index, count: 0, token: '' });
      } else if (top && ')]}'.includes(ch)) {
        stack.pop();
        if (!top.call || ch !== ')') continue;
        endArgument(top);
        report('positional-flags', top.count, top.start, index,
          'Multiple boolean arguments hide which options are enabled',
          'Use named options where supported, or name the values locally without changing argument order.');
      } else if (top?.call && ch === ',') {
        endArgument(top);
      } else if (top?.call && !/\s/.test(ch) && top.token.length <= 5) {
        top.token += ch;
      }
    }
  }
}

function analyzeCalls(lines, report) {
  analyzeWrappers(lines, report);
  analyzeFlags(lines, report);
}

module.exports = { analyzeCalls };
