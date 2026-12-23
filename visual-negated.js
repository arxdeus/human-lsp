'use strict';

const tokens = /[\p{ID_Continue}$]+|[!=]==?|&&|\|\||\S/gu;
const operand = /^(?:[\p{ID_Continue}$]+|[)\]}@>])$/u;
const keyword = /^(?:return|throw|yield|await|case|typeof|void|in|is|as|if|elif|while|assert|and|or|not|when|else|do)$/;
const styles = {
  '!': { and: '&&', or: '||' },
  not: { and: 'and', or: 'or' },
};
const empty = /^(?:null|undefined|None|nil)$/;

// !(a && b) reads as "not all" and !(a || b) as "none". Only report groups
// where another negation or mixed operators must be inverted in the head.
function analyzeNegatedGroups(lines, report) {
  const stack = [];
  let previous = '';
  let beforePrevious = '';

  for (const [row, { code }] of lines.entries()) {
    for (const [token] of code.matchAll(tokens)) {
      const afterOperand = operand.test(previous) && !keyword.test(previous);
      const group = stack.at(-1)?.group;
      if (token === '(') {
        // In callback!(value) the mark asserts non-null instead of negating.
        const asserted = previous === '!' && operand.test(beforePrevious) && !keyword.test(beforePrevious);
        const style = Object.hasOwn(styles, previous) && !asserted ? styles[previous] : undefined;
        if (style && !group) {
          stack.push({ owner: true, group: { mark: previous, style, row, negations: 0, and: false, or: false } });
        } else {
          // Plain parentheses belong to the group. Call arguments do not.
          stack.push({ group: afterOperand || asserted ? undefined : group });
        }
      } else if (token === '[' || token === '{') {
        stack.push({});
      } else if (/^[)\]}]$/.test(token)) {
        const closed = stack.pop();
        if (closed?.owner) {
          const { negations, and, or, row: start } = closed.group;
          const mixed = and && or;
          if ((and || or) && (negations || mixed)) {
            report('negated-group', negations + Number(mixed), start, row,
              'A negated group must be inverted mentally before it can be understood',
              'State the condition directly or name the positive case. Check every combination and keep short-circuit order.');
          }
        }
      } else if (group) {
        if (token === group.style.and) group.and = true;
        if (token === group.style.or) group.or = true;
        // "x != null" reads as "x is set", so it is not another inversion.
        const compared = /^!==?$/.test(previous) || (previous === 'not' && beforePrevious === 'is');
        if (compared && !empty.test(token)) group.negations++;
        if (token === group.mark && previous !== 'is' && !(token === '!' && afterOperand)) group.negations++;
      }
      beforePrevious = previous;
      previous = token;
    }
  }
}

module.exports = { analyzeNegatedGroups };
