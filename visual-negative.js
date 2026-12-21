'use strict';

// Restrict negation to a single flag, member or predicate call.
const negative = /^if\s*\(\s*!\s*[\w$]+(?:\s*\??\.\s*[\w$]+)*(?:\s*\([^()]*\))?\s*\)$/;

function analyzeNegativeBranches(lines, report) {
  const stack = [];
  let previous = '';
  let previousLine;
  let candidate;
  let afterElse = false;
  let row = 0;

  for (const [index, { code }] of lines.entries()) {
    if (!code.trim()) continue;
    row++;
    // Split around braces so inline bodies count, but delimiter rows don't.
    for (const part of code.split(/([{}])/)) {
      const token = part.trim();
      if (!token) continue;
      const parent = stack.at(-1);
      if (parent && token !== '}') parent.firstRow ??= row;
      if (token === '{') {
        const start = !afterElse && negative.test(previous) ? previousLine : undefined;
        const main = previous === 'else' ? candidate : undefined;
        stack.push({ start, main });
      } else if (token === '}') {
        const block = stack.pop();
        candidate = undefined;
        if (block?.firstRow) {
          const size = row - block.firstRow + Number(previousLine === index);
          if (block.start !== undefined && size > 0 && size <= 2) candidate = block.start;
          if (block.main !== undefined && size > 0) {
            report('negative-first-branch', size, block.main, index,
              'A short negated branch puts the longer main path in else',
              'Consider putting the positive case first and swapping the branches. Preserve both outcomes and avoid double negatives.');
          }
        }
      } else if (token !== 'else' || previous !== '}') {
        candidate = undefined;
      }
      afterElse = previous === 'else';
      previous = token;
      previousLine = index;
    }
  }
}

module.exports = { analyzeNegativeBranches };
