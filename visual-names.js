'use strict';

// Require a declaration marker, recognizable type or short declaration. A plain
// assignment is too ambiguous to establish a new local binding.
const declaration = /^\s*(?:late\s+)?(?:(?:final|const|let|var|val|local)\s+(?:(?:mut|[\w$.]+(?:<[^;=]+>)?\??)\s+)?|(?:int|double|float|num|bool|long|string|auto|dynamic|[A-Z][\w$.]*)(?:<[^;=]+>)?\??\s+|(?=[\w$]+\s*:=))([A-Za-z_$][\w$]*)\s*(?::\s*[\w$.?<>]+\s*)?(?::?=(?!=|>)|$)/;
const negation = /(?:^|[\s(=,:?&|>])(?:!\s*|\bnot\s+)([A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*)*)/g;
const negative = /^(?:not|no|never|disabled|inactive|invalid|unavailable|missing|denied|forbidden|hidden|blocked|unverified|unauthorized)$/;

function checkNegations(code, index, report) {
  for (const match of code.matchAll(negation)) {
    if (/^\s*not/.test(match[0]) && /\bis$/.test(code.slice(0, match.index).trimEnd())) continue;
    const name = match[1].split('.').at(-1);
    const words = name.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase().split('_');
    if (/^(is|has|can|should|was|did)$/.test(words[0])) words.shift();
    if (!negative.test(words[0])) continue;
    report('double-negative', 1, index, index, `Negating ${name} makes the condition harder to read`,
      'Express the condition positively while preserving its truth table.');
  }
}

function analyzeNames(lines, report) {
  const active = new Map();
  const scopes = [];
  // A seven-line initializer followed by an immediate use has no intervening
  // work. Track its closing row rather than counting its own rows as distance.
  const ends = new Map();
  const openings = [];
  const lastWork = [];
  const lastDeclaration = [];
  for (const [index, { code }] of lines.entries()) {
    lastWork[index] = lastWork[index - 1] ?? -1;
    lastDeclaration[index] = lastDeclaration[index - 1] ?? -1;
    if (declaration.test(code)) lastDeclaration[index] = index;
    else if (code.trim()) lastWork[index] = index;
    for (const [symbol] of code.matchAll(/[()[\]{}]/g)) {
      if ('([{'.includes(symbol)) openings.push(index);
      else if (openings.length) ends.set(openings.pop(), index);
    }
  }

  function enter(fields = false) {
    scopes.push({ fields, previous: new Map(), groups: new Map() });
  }

  function leave() {
    const { previous, groups } = scopes.pop();
    for (const [name, binding] of previous) {
      if (binding) active.set(name, binding);
      else active.delete(name);
    }
    for (const group of groups.values()) {
      if (group.size < 2) continue;
      const entries = [...group];
      report('lookalike-names', group.size, entries[0][1], entries.at(-1)[1],
        `Local names ${entries.map(([name]) => name).join(', ')} look alike`,
        'Choose distinct names describing the roles of these values.');
    }
  }

  function statement(code, index) {
    const scope = scopes.at(-1);
    const match = declaration.exec(code);
    if (match && !scope.fields) {
      const name = match[1];
      if (!scope.previous.has(name)) scope.previous.set(name, active.get(name));
      active.set(name, { index });
      // Preserve case everywhere except for narrow strokes and round glyphs.
      const key = name.replace(/[Il1]/g, 'I').replace(/0/g, 'O');
      if (!scope.groups.has(key)) scope.groups.set(key, new Map());
      const group = scope.groups.get(key);
      if (!group.has(name)) group.set(name, index);
    }
    if (!active.size) return;
    const expression = match ? code.slice(match[0].length) : code;
    for (const token of expression.matchAll(/[\p{ID_Continue}$]+/gu)) {
      const name = token[0];
      const binding = active.get(name);
      if (!binding || binding.used) continue;
      if (/(?:\.|->|::)\s*$/.test(expression.slice(0, token.index)) ||
          /^\s*:(?!:)/.test(expression.slice(token.index + name.length))) continue;
      binding.used = true;
      const end = ends.get(binding.index) ?? binding.index;
      if (end > index) continue;
      // Do not undo useful grouping when only other declarations intervene.
      if (lastDeclaration[index - 1] > end && lastWork[index - 1] <= end) continue;
      report('distant-use', index - end, binding.index, index,
        `First visible use of ${name} is far from its declaration`,
        'Clarify the connection with a descriptive name or comment. Preserve evaluation order.');
    }
  }

  enter();
  for (const [index, { code }] of lines.entries()) {
    checkNegations(code, index, report);
    let start = 0;
    for (const delimiter of code.matchAll(/[{};]/g)) {
      const part = code.slice(start, delimiter.index);
      statement(part, index);
      if (delimiter[0] === '{') enter(/\b(?:class|struct|interface|enum|mixin)\s+\w+/.test(part));
      if (delimiter[0] === '}' && scopes.length > 1) leave();
      start = delimiter.index + 1;
    }
    statement(code.slice(start), index);
  }
  while (scopes.length) leave();
}

module.exports = { analyzeNames };
