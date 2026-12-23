'use strict';

const tokenPattern = /[\p{ID_Continue}$]+|=>|[=!<>]==?|\?\?=?|\?\.|[+\-*/%]=|\S/gu;
const identifier = /^[\p{ID_Start}_$][\p{ID_Continue}$]*$/u;
const closing = { '(': ')', '[': ']', '{': '}' };
const longestValue = 16;
const hole = '\0';
const constant = /^(?:null|true|false|undefined|None)$/;
// Several strings often map to one constant: 'vscode' and 'vs-code'.
const lookup = /^(?:\p{Lu}[\p{ID_Continue}$]* )?\. \0$/u;

const normalize = name => name.replace(/[_-]/g, '').toLowerCase();
const words = name => name.replace(/([\p{Ll}\d])(\p{Lu})/gu, '$1_$2').toLowerCase().split(/[_-]+/).filter(Boolean);

// Masked strings keep their first column, so a short key such as 'left' can be
// read back from the original row. Longer text stays opaque.
function tokenize(lines) {
  const tokens = [], ends = [], stack = [];
  for (const [row, { code, text }] of lines.entries()) {
    for (const { 0: word, index } of code.matchAll(tokenPattern)) {
      const quoted = word === '@' ? /^r?(['"`])([\p{ID_Start}_][\w$-]*)\1/u.exec(text.slice(index))?.[2] : undefined;
      const name = quoted ?? (identifier.test(word) && !constant.test(word) ? word : undefined);
      const position = tokens.length;
      tokens.push({ word, row, name, quoted: quoted !== undefined, id: name && normalize(name) });
      if (Object.hasOwn(closing, word)) stack.push(position);
      else if (stack.length && word === closing[tokens[stack.at(-1)].word]) ends[stack.pop()] = position;
    }
  }
  return { tokens, ends };
}

function readEntry(tokens, from, to) {
  if (to - from < 3 || to - from > longestValue + 8) return;
  const first = tokens[from];
  if (first.name && tokens[from + 1].word === ':') {
    return { key: first, prefix: '', value: tokens.slice(from + 2, to) };
  }
  let equals = from + 1;
  while (equals < to && tokens[equals].word !== '=') {
    if (!/^[\p{ID_Continue}$.<>?]+$/u.test(tokens[equals].word)) return;
    equals++;
  }
  const key = tokens[equals - 1];
  if (equals >= to - 1 || !key.name || key.quoted) return;
  const path = tokens.slice(from, equals - 1);
  // Declared types may differ. The object receiving the assignments may not.
  const prefix = path.at(-1)?.word === '.' ? path.map(token => token.word).join(' ') : '';
  return { key, prefix, value: tokens.slice(equals + 1, to) };
}

// Replace the given names with holes. Casts may differ between siblings.
function template({ prefix, value }, ...ids) {
  const parts = [prefix];
  for (let i = 0; i < value.length; i++) {
    const { word, id, quoted, name } = value[i];
    parts.push(id && ids.includes(id) ? (quoted ? `'${hole}'` : hole) : quoted ? `'${name}'` : word);
    if (word !== 'as') continue;
    for (let depth = 0; i + 1 < value.length; i++) {
      const next = value[i + 1].word;
      if (next === '<') depth++;
      else if (next === '>') depth--;
      else if (!depth && !/^[\p{ID_Continue}$.?]+$/u.test(next)) break;
    }
  }
  return parts.join(' ').trim();
}

function related(left, right) {
  const a = words(left), b = words(right);
  return a.every(word => b.includes(word)) || b.every(word => a.includes(word));
}

function checkRun(entries, lines, report) {
  if (entries.length < 3) return;
  const patterns = new Map();
  for (const entry of entries) {
    if (!entry.value.some(token => token.id === entry.key.id)) continue;
    entry.shape = template(entry, entry.key.id);
    // Passing one variable to two parameters is normal. In a serialized map or
    // a member assignment the same repetition is much more surprising.
    if (entry.shape === hole && !entry.key.quoted) continue;
    if (entry.shape === `'${hole}'`) continue;
    if (entry.key.quoted && lookup.test(entry.shape)) continue;
    if (!patterns.has(entry.shape)) patterns.set(entry.shape, new Set());
    patterns.get(entry.shape).add(entry.key.id);
  }
  const keys = new Map(entries.map(entry => [entry.key.id, entry.key.name]));
  for (const [shape, matched] of patterns) {
    if (matched.size < 2) continue;
    const odd = [];
    for (const entry of entries) {
      if (entry.shape === shape) continue;
      const other = entry.value.find(({ id }) => id && id !== entry.key.id && keys.has(id) &&
        template(entry, entry.key.id, id) === shape);
      if (other && !related(entry.key.name, other.name)) odd.push({ entry, other });
    }
    // Without a clear majority there is no pattern to break.
    if (odd.length >= matched.size) continue;
    for (const { entry, other } of odd) {
      // A note next to the exception already tells the reader it is deliberate.
      const above = lines[entry.first - 1];
      const explained = lines.slice(entry.first, entry.last + 1).some(line => line.comment) ||
        (above?.comment && !above.code.trim());
      if (explained) continue;
      report('broken-pattern', 1, entry.first, entry.last,
        `${entry.key.name} uses ${other.name} while similar entries use their own name`,
        'Check for a copy mistake. If the difference is intended, set it apart or explain it in a short comment.');
    }
  }
}

function analyzeSiblings(lines, report) {
  const { tokens, ends } = tokenize(lines);
  const frames = [[0, tokens.length]];
  while (frames.length) {
    const [start, end] = frames.pop();
    let run = [];
    let from = start;
    const flush = () => {
      checkRun(run, lines, report);
      run = [];
    };
    const finish = (to, statement) => {
      const entry = readEntry(tokens, from, to);
      if (entry) run.push({ ...entry, first: tokens[from].row, last: tokens[to - 1].row });
      // Other arguments may sit between entries. Another statement ends the run.
      else if (statement && to > from) flush();
    };
    for (let i = start; i < end; i++) {
      const { word, row, name } = tokens[i];
      const previous = tokens[i - 1];
      if (word === ',' || word === ';') {
        finish(i, word === ';');
        from = i + 1;
        continue;
      }
      // Some languages end a statement at the end of the row.
      if (i > from && name && row > previous.row && (previous.name || /^[)\]}@\d]/.test(previous.word))) {
        finish(i, true);
        from = i;
      }
      if (ends[i]) {
        frames.push([i + 1, ends[i]]);
        i = ends[i];
      }
    }
    finish(end, false);
    flush();
  }
}

module.exports = { analyzeSiblings };
