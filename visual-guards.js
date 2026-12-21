'use strict';

// Work on masked code so parentheses inside strings and comments never count.
function guardEnd(rows, start) {
  const header = /^if\s*\(/.exec(rows[start]);
  if (!header) return -1;

  let depth = 1;
  let i = start;
  let rest = rows[i].slice(header[0].length);
  while (depth) {
    let column = 0;
    for (; column < rest.length && depth; column++) {
      if (rest[column] === '(') depth++;
      if (rest[column] === ')') depth--;
    }
    if (!depth) {
      rest = rest.slice(column).trim();
      break;
    }
    if (++i === rows.length) return -1;
    rest = rows[i];
  }

  if (!rest) rest = rows[++i] || '';
  const braced = rest.startsWith('{');
  if (braced) rest = rest.slice(1).trim() || rows[++i] || '';
  if (!/^(?:return|throw|continue|break)\b/.test(rest)) return -1;

  // Allow a wrapped result call, but not additional statements in the body.
  while (true) {
    for (const ch of rest) {
      if (ch === '(') depth++;
      if (ch === ')') depth--;
    }
    if (depth <= 0) break;
    if (++i === rows.length) return -1;
    rest = rows[i];
  }
  if (depth !== 0 || !/^[^;{}]*;?\s*\}?$/.test(rest)) return -1;
  if (braced && !rest.endsWith('}')) return rows[i + 1] === '}' ? i + 1 : -1;
  return braced === rest.endsWith('}') ? i : -1;
}

function analyzeGuards(lines, report) {
  const rows = lines.map(line => line.code.trim());
  let run;
  function flush() {
    if (!run) return;
    const { rule, count, first, last } = run;
    const heavy = rule === 'guard-wall';
    report(rule, count, first, last,
      `Consecutive ${heavy ? 'multiline' : 'one-line'} guards delay the main path`,
      heavy ? 'Keep simple exits compact or extract related checks into a named validator.'
        : 'Group related checks by purpose in a named validator.');
    run = undefined;
  }

  for (let i = 0; i < rows.length; i++) {
    const end = guardEnd(rows, i);
    if (end < 0) {
      flush();
      continue;
    }
    const rule = end === i ? 'guard-run' : 'guard-wall';
    if (run?.rule !== rule) flush();
    run ??= { rule, first: i, count: 0 };
    run.count++;
    run.last = end;
    i = end;
  }
  flush();
}

module.exports = { analyzeGuards };
