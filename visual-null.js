'use strict';

const tokens = /\?\?=|\?\?|\?\.(?!\d)|\?\[(?!\s*\])|!==?|===?|=>|&&|\|\||[\p{ID_Continue}$]+|\S/gu;
const operand = /^(?:[\p{ID_Continue}$]+|[@)\]}])$/u;
const prefix = /^(?:return|throw|yield|await|case|typeof|void|new|in|is|as)$/;
const continues = /^(?:\?\?|\?\.|\?\[|\.)$/;

function analyzeNullNoise(lines, report) {
  const stack = [];
  let expression;
  let previous = '';
  let value = false;

  function finish() {
    if (expression?.count) {
      // Flat alternatives like name ?? profile?.name ?? user?.email are
      // still easy to scan. Count decisions, not each single field access.
      const flat = expression.fallbacks >= 2 && !expression.complex;
      const measure = flat ? expression.fallbacks : expression.count;
      report('null-safety-noise', measure, expression.start, expression.end,
        'Many null checks and assertions obscure which value is used',
        'Name an intermediate value or use a guard, preserving lazy fallback evaluation.');
    }
    expression = undefined;
  }

  for (const [row, { code }] of lines.entries()) {
    let first = true;
    for (const match of code.matchAll(tokens)) {
      const token = match[0];
      if (first && !continues.test(token) && !continues.test(previous) && !/^[)\]}]$/.test(token)) {
        finish();
        value = false;
      }
      first = false;
      if (/^(?:[,;?:=]|=>|\?\?=|&&|\|\|)$/.test(token)) {
        finish();
        value = false;
      } else {
        if (/^[)\]}]$/.test(token) && stack.length) {
          const frame = stack.pop();
          if (!frame.group) {
            finish();
            expression = frame.outer;
          }
        }
        expression ??= { start: row, count: 0, fallbacks: 0, fields: 0 };
        expression.end = row;
        const assertion = token === '!' && value && !/^\s*:/.test(code.slice(match.index + 1));
        if (token === '??') {
          expression.count++;
          expression.fallbacks++;
          expression.fields = 0;
        } else if (token === '?.') {
          expression.count++;
          if (++expression.fields > 1) expression.complex = true;
        } else if (assertion || (token === '?[' && value)) {
          expression.count++;
          expression.complex = true;
        }
        // Calls and indexes suspend their receiver. Plain parentheses keep
        // the same expression, as in (user?.profile ?? guest)?.name!.
        if (/^(?:\?\[|[({\[])$/.test(token)) {
          const group = token === '(' && !value && previous !== '?.';
          stack.push({ group, outer: expression });
          if (!group) expression = undefined;
        }
        value = assertion || (operand.test(token) && !prefix.test(token));
      }
      previous = token;
    }
  }
  finish();
  while (stack.length) {
    const frame = stack.pop();
    if (!frame.group) {
      expression = frame.outer;
      finish();
    }
  }
}

module.exports = { analyzeNullNoise };
