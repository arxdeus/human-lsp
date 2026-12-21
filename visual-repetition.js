'use strict';

// Match only comments that reproduce the following call's name verbatim
// after splitting camelCase/snake_case. Never suggest removing documentation.
function echoComment(lines, index, report) {
  const { text, code, comment } = lines[index];
  if (!comment || code.trim()) return;
  const words = text.match(/^\s*(?:\/\/(?!\/)|#(?!#)|--)\s+([\p{L}\d_ ]+)\.?\s*$/u)?.[1];
  if (!words || !words.trim().includes(' ')) return;
  const next = lines[index + 1]?.code.trim();
  const name = next?.match(/^(?:(?:final|const|var|let)\s+\w+\s*=\s*)?(?:await\s+)?(?:\w+\.)*(\w+)\s*\(/)?.[1];
  if (!name) return;
  const callWords = name.replace(/([a-z0-9])([A-Z])/g, '$1 $2').replace(/_+/g, ' ');
  if (callWords.toLowerCase() !== words.trim().toLowerCase()) return;
  report('echo-comment', 1, index, index, 'Comment repeats the following call name',
    'Omit the repetition or explain why this step is necessary.', `call:${name}`);
}

// A narrow signal: repeated constants in comparisons and arithmetic, not
// sample data, messages, widget sizes, or literals in a named constant.
function literals({ text, code }) {
  const values = new Set();
  const operand = /(?:[!=]==?|[<>]=?|[*/%])\s*(@|\d[\d_]*(?:\.\d+)?)/g;
  for (const match of code.matchAll(operand)) {
    const token = match[1];
    const end = match.index + match[0].length;
    if (token === '@') {
      const literal = text.slice(end - 1).match(/^(['"])([\w./:-]{3,64})\1/);
      if (literal) values.add(`string:${literal[2]}`);
    } else if (!/[\w.]/.test(code[end] ?? '')) {
      const value = Number(token.replaceAll('_', ''));
      if (value > 1) values.add(`number:${value}`);
    }
  }
  return values;
}

function analyzeRepetition(lines, report) {
  const groups = new Map();
  let types;
  function finishTypes() {
    if (!types) return;
    report('redundant-type', types.count, types.first, types.last,
      'A series of declarations repeats the constructor type on each row',
      'Consider inferred local types only if inference and the project lint policy permit it.');
    types = undefined;
  }
  function finishLiteral(group) {
    report('magic-literal', group.count, group.first, group.last,
      'The same literal recurs in comparisons or calculations nearby',
      'If the values represent one policy, give it a descriptive constant. Do not merge unrelated values.', group.key);
  }

  for (const [i, row] of lines.entries()) {
    echoComment(lines, i, report);
    const type = row.code.match(/^(\s+)(?:final|const)\s+([A-Z]\w*)\s+\w+\s*=\s*(?:new\s+|const\s+)?\2\s*\(/);
    if (!type || type[1] !== types?.indent) finishTypes();
    if (type) {
      types ??= { indent: type[1], first: i, count: 0 };
      types.count++;
      types.last = i;
    }
    for (const key of literals(row)) {
      const previous = groups.get(key);
      if (previous && i - previous.first > 20) {
        finishLiteral(previous);
        groups.delete(key);
      }
      const group = groups.get(key) ?? { key, first: i, count: 0 };
      group.count++;
      group.last = i;
      groups.set(key, group);
    }
  }
  finishTypes();
  for (const group of groups.values()) finishLiteral(group);
}

module.exports = { analyzeRepetition };
