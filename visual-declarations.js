'use strict';

const { displayWidth } = require('./visual-lines');

const identifier = '[A-Za-z_$][\\w$]*';
const keyword = /^(?:(?:export|declare|late|static)\s+)*(?:let|const|var|final)\s+(?=[\w$\[({])/;
const namedType = new RegExp(`^(?:(?:late|static)\\s+)*(?!return\\b|throw\\b|yield\\b|await\\b|new\\b|case\\b|else\\b|break\\b|continue\\b|in\\b|of\\b|type\\b|import\\b|export\\b)(?:${identifier}\\.)*${identifier}(?:\\s*<[\\w$.,?<>\\s]+>)?\\??\\s+(${identifier})(?=\\s*(?:=(?!=|>)|[,;}]|$))`);
const plainBinding = new RegExp(`^${identifier}(?=\\s*(?:[=,:;!?}]|$))`);
const closing = { '(': ')', '[': ']', '{': '}', '<': '>' };

function declarationStart(code) {
  const prefix = keyword.exec(code);
  if (prefix) {
    // Dart final/const can include a type before the binding name.
    const rest = code.slice(prefix[0].length);
    const typed = namedType.exec(rest);
    if (!typed && !plainBinding.test(rest) && !/^[\[{(]/.test(rest)) return null;
    return prefix[0].length + (typed ? typed[0].length - typed[1].length : 0);
  }
  const typed = namedType.exec(code);
  return typed ? typed[0].length - typed[1].length : null;
}

function opensTypeArguments(code, index, inType) {
  const rest = code.slice(index + 1);
  if (!/^\s*[\w$({]/.test(rest)) return false;
  if (inType) return true;
  // In an initializer, require a visible type-argument use, such as a call
  // or Dart collection literal. A comparison like x < y must not eat commas.
  const before = code.slice(0, index);
  if (!/[\w$.)\]>]$|(?:=|\bconst)\s*$/.test(before)) return false;
  let depth = 1;
  for (let i = index + 1; i < code.length; i++) {
    if (code[i] === '<') depth++;
    else if (code[i] === '>' && --depth === 0) return /^\s*(?:[([{.]|\?\.)/.test(code.slice(i + 1));
    else if (code[i] !== '>' && !/[\w$\s.,?{}[\]():|&]/.test(code[i])) return false;
  }
  return false;
}

function scanLine(code, state) {
  const continued = state.stack.length > 0 || state.more;
  let count = 0;
  let boundary = !continued;
  let nextBinding = state.more;
  state.more = false;
  for (let i = 0; i < code.length; i++) {
    const ch = code[i];
    if (/\s/.test(ch)) continue;
    if (state.stack.length) {
      const top = state.stack.at(-1);
      if (ch === top) state.stack.pop();
      else if ('([{'.includes(ch)) state.stack.push(closing[ch]);
      else if (ch === '<' && (top === '>' || opensTypeArguments(code, i, state.inType))) state.stack.push('>');
      continue;
    }
    if (boundary) {
      boundary = false;
      const start = declarationStart(code.slice(i));
      if (start !== null) {
        state.declaration = true;
        state.inType = false;
        nextBinding = true;
        i += start - 1;
        continue;
      }
    }
    if (nextBinding) {
      if (plainBinding.test(code.slice(i)) || '[{('.includes(ch)) count++;
      nextBinding = false;
    }
    if (ch === ';' || ch === '}' || (ch === '{' && !state.declaration)) {
      boundary = true;
      state.declaration = false;
    } else if ('(['.includes(ch) || ch === '{') {
      state.stack.push(closing[ch]);
    } else if (state.declaration) {
      if (ch === ':') state.inType = true;
      else if (ch === '=') state.inType = false;
      else if (ch === '<' && opensTypeArguments(code, i, state.inType)) state.stack.push('>');
      else if (ch === ',') {
        nextBinding = true;
        state.inType = false;
      }
    }
  }
  state.more = nextBinding && state.declaration;
  if (!state.more && !state.stack.length) state.declaration = state.inType = false;
  return { count, continued };
}

function analyzeDeclarations(lines, report) {
  const regions = [];
  const state = { stack: [], declaration: false, inType: false, more: false };
  function finish({ indent, runs, first, last }) {
    if (indent > 0 && runs) report('scattered-declarations', runs, first, last,
      'Local declarations are scattered across this indentation region',
      'Keep related declarations together when that preserves scope, control flow, and initialization order.');
  }
  for (const [index, { text, code }] of lines.entries()) {
    if (!/[^\s;]/.test(code)) continue;
    const { count, continued } = scanLine(code, state);
    if (count > 1) report('mixed-declarations', count, index, index,
      'Several declarations share one physical line',
      'Put one declaration on each line while preserving scope, control flow, and initialization order.');
    if (continued) continue;
    const indent = displayWidth(/^[ \t]*/.exec(text)[0]);
    while (regions.length && regions.at(-1).indent > indent) finish(regions.pop());
    if (!regions.length || regions.at(-1).indent < indent) regions.push({ indent, runs: 0 });
    const region = regions.at(-1);
    if (count) {
      if (!region.inRun) region.runs++;
      region.first ??= index;
      region.last = index;
    }
    region.inRun = count > 0;
  }
  while (regions.length) finish(regions.pop());
}

module.exports = { analyzeDeclarations };
