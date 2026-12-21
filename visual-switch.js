'use strict';

// Only separators at the switch body's own depth delimit arms. In particular,
// commas in records and arrows in callbacks belong to their enclosing group.
function scanArm(body, token, line) {
  if (token === 'case' || token === 'default') {
    body.statement = true;
    body.pattern = { start: line };
    return;
  }
  if (!body.statement && token === ',') {
    body.pattern = {};
    return;
  }
  const pattern = body.pattern;
  if (!pattern) return;
  if (token === '=>' || (body.statement && token === ':')) {
    if (pattern.complex || pattern.start < line) body.count++;
    body.pattern = null;
    return;
  }
  pattern.start ??= line;
  if (token === 'when' || '([{'.includes(token)) pattern.complex = true;
}

function analyzeSwitches(lines, report) {
  const stack = [];
  let keyword;
  let header;
  for (let line = 0; line < lines.length; line++) {
    const code = lines[line].code;
    if (!stack.length && keyword == null && header == null && !code.includes('switch')) continue;
    for (const token of code.match(/=>|[\w$]+|\S/g) ?? []) {
      const parent = stack.at(-1);
      if (parent?.body && token !== '}') scanArm(parent.body, token, line);

      const start = header;
      header = undefined;
      if ('([{'.includes(token)) {
        const frame = {};
        if (token === '(') frame.subject = keyword;
        if (token === '{' && start != null) frame.body = { start, count: 0, pattern: {} };
        stack.push(frame);
      } else if (')]}'.includes(token)) {
        const frame = stack.pop();
        if (token === ')') header = frame?.subject;
        const body = frame?.body;
        if (body?.count) {
          report('busy-switch', body.count, body.start, line,
            'Several switch arms use complex patterns or guards',
            'Move related checks into a named helper or simplify the patterns. Preserve arm order.');
        }
      }
      keyword = token === 'switch' ? line : undefined;
    }
  }
}

module.exports = { analyzeSwitches };
