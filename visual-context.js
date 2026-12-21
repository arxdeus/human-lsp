'use strict';

const { displayWidth } = require('./visual-lines');

// Only consider simple, complete rows. Ambiguous expressions break a run.
const binding = /^(?:(?:export|static|late)\s+)*(?!(?:return|throw|yield|case|if|while|for|else|await)\b)(?:(?:final|const|let|var|val)\s+)?(?:[\w$.]+(?:<[^;=]+>)?\??\s+)?([a-zA-Z_$][\w$]*)\s*(?::\s*[\w$.?<>]+\s*)?=\s*(?!=|>)(.+)$/;
const member = /^([a-zA-Z_$][\w$]*)\s*(?:\?\.|\.|->)[a-zA-Z_$][\w$]*/;

function context({ code, text }, index) {
  const row = code.trim().replace(/;$/, '').trimEnd();
  if (!row || /[;{}]|[,(.=+*/-]$/.test(row)) return null;
  const match = binding.exec(row);
  const expression = (match?.[2] ?? row).replace(/^await\s+/, '');
  const receiver = member.exec(expression)?.[1];
  if (!match && (!receiver || !/(?:\)|\s=\s*.+)$/.test(expression))) return null;
  const prefix = match && /^([a-z]{2,})(?=[A-Z_])/.exec(match[1])?.[1];
  if (!receiver && !prefix) return null;
  return {
    index, receiver, declaration: !!match,
    family: receiver ? `receiver:${receiver}` : `name:${prefix}`,
    indent: displayWidth(text.match(/^\s*/)[0]),
  };
}

function analyzeContext(lines, report) {
  // Run-length encode adjacent receivers. A transition to a new receiver
  // isn't interleaving unless a previous receiver comes back.
  let groups = [];
  let sparse = [];
  function finishGroups() {
    if (!groups.length) return;
    const seen = new Set(groups.map(group => group.receiver));
    if (seen.size > 1 && seen.size < groups.length) {
      report('mixed-contexts', groups.length - 1, groups[0].index, groups.at(-1).end,
        'Repeated receiver switches interrupt this sequence',
        'Mark the phases with spacing or comments. Preserve execution order.');
    }
    let first = 0;
    for (let i = 0; i <= groups.length; i++) {
      const group = groups[i];
      if (group?.declaration && group.end > group.index) continue;
      if (i - first > 1) {
        report('missing-group-gap', i - first, groups[first].index, groups[i - 1].end,
          'Distinct declaration groups run together',
          'Add a blank line between receiver groups without changing declaration order.');
      }
      first = i + 1;
    }
    groups = [];
  }
  function finishSparse() {
    if (sparse.length > 1) report('sparse-declarations', sparse.length, sparse[0].index, sparse.at(-1).index,
      'Single blank lines separate related declarations',
      'Remove the intervening blank lines and keep initialization order.');
    sparse = [];
  }

  for (const [index, line] of lines.entries()) {
    const current = context(line, index);
    const last = groups.at(-1);
    if (!current?.receiver || last && (last.indent !== current.indent || last.declaration !== current.declaration)) {
      finishGroups();
    }
    if (current?.receiver) {
      if (groups.at(-1)?.receiver === current.receiver) last.end = index;
      else groups.push({ ...current, end: index });
    }
    if (!line.text.trim()) continue;
    const previous = sparse.at(-1);
    if (!current?.declaration || previous && (previous.index !== index - 2 ||
        previous.indent !== current.indent || previous.family !== current.family)) finishSparse();
    if (current?.declaration) sparse.push(current);
  }
  finishGroups();
  finishSparse();
}

module.exports = { analyzeContext };
