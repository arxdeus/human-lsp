'use strict';

// Pair delimiters once so nested calls and callback bodies can be skipped whole.
function tokenize(lines) {
  const words = [], rows = [], ends = [], stack = [];
  const closing = { '(': ')', '[': ']', '{': '}' };
  lines.forEach(({ code }, row) => {
    for (const word of code.match(/[\w$]+|=>|\S/g) || []) {
      const index = words.length;
      words.push(word);
      rows.push(row);
      if (Object.hasOwn(closing, word)) stack.push(index);
      if (word === closing[words[stack.at(-1)]]) ends[stack.pop()] = index;
    }
  });
  return { words, rows, ends };
}

function asyncCallback(words, ends, first) {
  if (words[first] === '(') {
    const after = ends[first] + 1;
    return words[after] === 'async' && ['{', '=>'].includes(words[after + 1]);
  }
  if (words[first] !== 'async') return false;
  const parameter = first + 1;
  if (words[parameter] === 'function') return true;
  if (words[parameter] === '(') return words[ends[parameter] + 1] === '=>';
  return /^[\w$]+$/.test(words[parameter]) && words[parameter + 1] === '=>';
}

function skipType(words, start) {
  if (words[start] !== '<') return start;
  let depth = 1;
  for (let i = start + 1; i < words.length && words[i] !== ';'; i++) {
    if (words[i] === '<') depth++;
    if (words[i] === '>' && --depth === 0) return i + 1;
  }
  return -1;
}

// Only count awaits leading an element, not those inside a deferred callback.
function awaitedElements(words, ends, list) {
  let count = 0;
  for (let i = list + 1; i < ends[list]; i++) {
    if (words[i] === 'await' && (i === list + 1 || words[i - 1] === ',')) count++;
    if (ends[i]) i = ends[i];
  }
  return count;
}

function analyzeAsyncGroups(lines, report) {
  const { words, rows, ends } = tokenize(lines);
  for (let i = 1; i < words.length; i++) {
    if (words[i] !== '.') continue;
    const receiver = words[i - 1], method = words[i + 1];
    if (method === 'forEach' && receiver !== 'Future' && words[i + 2] === '(' &&
        ends[i + 2] && asyncCallback(words, ends, i + 3)) {
      report('async-for-each', 1, rows[i], rows[ends[i + 2]],
        'An async forEach callback makes it unclear whether the caller waits for completion',
        'Check this API’s callback contract. Make completion explicit while preserving order, timing and error handling.');
    }
    if (!(receiver === 'Future' && method === 'wait') && !(receiver === 'Promise' && method === 'all')) continue;
    const call = skipType(words, i + 2);
    if (words[call] !== '(' || !ends[call]) continue;
    const list = skipType(words, call + 1);
    if (words[list] !== '[') continue;
    const count = awaitedElements(words, ends, list);
    if (count) {
      report('await-in-batch', count, rows[i - 1], rows[ends[call]],
        `Awaiting entries before ${receiver}.${method} runs can obscure the intended sequence`,
        'Make required sequencing explicit. Preserve order, timing and error handling before considering concurrent work.');
    }
  }
}

module.exports = { analyzeAsyncGroups };
