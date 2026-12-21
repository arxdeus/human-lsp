'use strict';

const tokens = /\?\?=|\?\?|\?\.(?!\d)|\?\[(?!\s*\])|!==?|===?|=>|[\p{ID_Continue}$]+|\S/gu;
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
      report('null-safety-noise', expression.count, expression.start, expression.end,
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
      if (/^(?:[,;?:=]|=>|\?\?=)$/.test(token)) {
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
        expression ??= { start: row, count: 0 };
        expression.end = row;
        const assertion = token === '!' && value && !/^\s*:/.test(code.slice(match.index + 1));
        if (assertion || token === '??' || token === '?.' || (token === '?[' && value)) {
          expression.count++;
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
