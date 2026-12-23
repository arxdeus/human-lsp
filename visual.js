'use strict';

const { createHash } = require('node:crypto');
const { resolveLimits } = require('./rules');
const { scanLines, displayWidth } = require('./visual-lines');
const { analyzeDeclarations } = require('./visual-declarations');
const { analyzeCalls } = require('./visual-calls');
const { analyzeSwitches } = require('./visual-switch');
const { analyzeGuards } = require('./visual-guards');
const { analyzeRepetition } = require('./visual-repetition');
const { analyzeContext } = require('./visual-context');
const { analyzeChains } = require('./visual-chains');
const { analyzeStages } = require('./visual-stages');
const { analyzeNames } = require('./visual-names');
const { analyzeAwait } = require('./visual-await');
const { analyzeContinuations } = require('./visual-continuations');
const { analyzeAsyncGroups } = require('./visual-async-groups');
const { analyzeFlags } = require('./visual-flags');
const { analyzeNegativeBranches } = require('./visual-negative');
const { analyzeNullNoise } = require('./visual-null');
const { analyzeNegatedGroups } = require('./visual-negated');
const { analyzeSiblings } = require('./visual-siblings');

const callLike = /\b(?!(?:if|for|while|switch|catch|with|return)\b)[A-Za-z_$][\w$]*(?:\s*<[^>]+>)?\s*\(/;
const callbackEnd = /(?:\(|,)\s*(?:\([^()]*\)|[\w$]+)\s*(?:async\s*)?(?:=>\s*)?\{\s*$/;
const closingOnly = /^[\s)}\],;]+$/;

function analyze(source, options = {}) {
  const lines = scanLines(source, options);
  const limits = resolveLimits(options.rules);
  const diagnostics = [];
  const occurrences = new Map();
  const active = name => limits[name] !== false;

  function report(rule, measure, start, end, message, suggestion, customAnchor) {
    if (!active(rule) || measure <= limits[rule]) return false;
    const from = lines[start];
    const to = lines[end];
    if (!from || !to) return false;
    const anchor = customAnchor ?? (from.code.trim() || from.text.trim()).replace(/\s+/gu, ' ');
    const key = JSON.stringify([rule, anchor]);
    const occurrence = occurrences.get(key) ?? 0;
    occurrences.set(key, occurrence + 1);
    diagnostics.push({
      rule, measure, limit: limits[rule], message: `${message} (${measure}, limit ${limits[rule]}).`, suggestion,
      line: start + 1, column: from.text.trim() ? from.text.match(/^[\t ]*/)[0].length + 1 : 1,
      endLine: end + 1, endColumn: to.text.length + 1,
      fingerprint: createHash('sha256').update(JSON.stringify([key, occurrence])).digest('hex'),
    });
    return true;
  }

  const tiers = [];
  const frames = [];
  const bands = [];
  const episodes = new Map();
  let previousContent = -1;

  function episode(rule, measure, index, message, suggestion) {
    if (!active(rule) || measure <= limits[rule]) {
      finishEpisode(rule);
      return;
    }
    const existing = episodes.get(rule);
    if (!existing || measure > existing.measure) episodes.set(rule, { measure, index, message, suggestion });
  }

  function finishEpisode(rule) {
    const pending = episodes.get(rule);
    if (!pending) return;
    const { measure, index, message, suggestion } = pending;
    report(rule, measure, index, index, message, suggestion);
    episodes.delete(rule);
  }

  function reportBand(band) {
    if (!band?.count) return;
    report('statement-load', band.count, band.first, band.last,
      'Many rows compete for attention at this indentation level',
      'Extract a coherent phase, or give related operations a visual grouping. Preserve order and scope.');
  }

  // Only suppress a pure ?? row if the more specific diagnostic was emitted.
  const nullRows = new Set();
  if (active('null-safety-noise') && /[?!]/.test(source)) {
    analyzeNullNoise(lines, (rule, measure, start, end, ...details) => {
      if (report(rule, measure, start, end, ...details)) {
        for (let row = start; row <= end; row++) nullRows.add(row);
      }
    });
  }

  for (let i = 0; i < lines.length; i++) {
    const { text, code, comment } = lines[i];
    if (text.trim() === '') continue;
    const gap = previousContent >= 0 && i - previousContent > 1;
    if (gap) {
      report('visual-gap', i - previousContent - 1, previousContent + 1, i - 1,
        'A tall blank gap interrupts the visual flow', 'Keep only the spacing that explains the section break.',
        `${lines[previousContent].code.trim()}\n${code.trim()}`);
    }
    previousContent = i;
    const visibleCode = code.trim();
    if (!visibleCode || closingOnly.test(visibleCode)) continue;
    const indent = displayWidth(text.match(/^[\t ]*/)[0]);
    while (tiers.length && tiers.at(-1) > indent) tiers.pop();
    if (!tiers.length || tiers.at(-1) < indent) tiers.push(indent);
    while (frames.length && frames.at(-1).indent >= indent) frames.pop();
    while (bands.length && bands.at(-1).indent > indent) reportBand(bands.pop());
    if (gap && bands.at(-1)?.indent === indent) reportBand(bands.pop());
    if (!bands.length || bands.at(-1).indent < indent) bands.push({ indent, count: 0, first: i });
    const band = bands.at(-1);
    band.count++;
    band.last = i;

    episode('nesting', tiers.length - 1, i, 'Code is arranged in deeply indented visual tiers',
      'Flatten the visual path with guard clauses, named helpers or extracted components.');
    episode('visual-indent', indent, i, 'Code begins far from the left margin',
      'Reduce nesting or replace a deep hanging alignment with a named intermediate value.');
    const call = callLike.test(visibleCode);
    const callback = callbackEnd.test(visibleCode);
    const callCount = frames.reduce((total, frame) => total + Number(frame.call), Number(call));
    const callbackCount = frames.reduce((total, frame) => total + Number(frame.callback), Number(callback));
    episode('nested-calls', callCount, i, 'Visually nested call arguments form a deep reading path',
      'Extract a named intermediate value or widget subtree.');
    episode('callback-nesting', callbackCount, i, 'Inline callback bodies are visually nested',
      'Extract named handlers or use sequential async/await where behavior permits.');

    const logic = (visibleCode.match(/&&|\|\||\?\?(?!=)/g) ?? []).length;
    if (!nullRows.has(i) || /&&|\|\|/.test(visibleCode)) {
      report('dense-condition', logic, i, i, 'Several decisions are packed into the same row',
        'Name the predicates or arrange the terms on separate readable rows.');
    }
    const ternaries = (visibleCode.match(/\s\?\s/g) ?? []).length;
    report('nested-ternary', ternaries, i, i, 'Several ternary branches share one row',
      'Use named values, an if/else or a clearer multi-line layout.');
    report('line-width', displayWidth(text.trimEnd()), i, i, 'A long row is hard to scan',
      comment ? 'Separate the trailing explanation or split the expression where appropriate.' : 'Wrap at a meaningful boundary or extract a named part.');

    const opens = (visibleCode.match(/\(/g) ?? []).length - (visibleCode.match(/\)/g) ?? []).length;
    if (callback || (call && opens > 0)) frames.push({ indent, call: call && opens > 0, callback });
  }

  for (const rule of episodes.keys()) finishEpisode(rule);
  while (bands.length) reportBand(bands.pop());
  analyzeDeclarations(lines, report);
  analyzeCalls(lines, report);
  analyzeSwitches(lines, report);
  analyzeGuards(lines, report);
  analyzeRepetition(lines, report);
  analyzeContext(lines, report);
  analyzeChains(lines, report);
  analyzeStages(lines, report);
  analyzeNames(lines, report);
  if (active('flag-driven-flow') && source.includes('if')) analyzeFlags(lines, report);
  if (active('negative-first-branch') && source.includes('else')) analyzeNegativeBranches(lines, report);
  if (active('negated-group') && /!\s*\(|\bnot\s*\(/.test(source)) analyzeNegatedGroups(lines, report);
  if (active('broken-pattern')) analyzeSiblings(lines, report);
  if (source.includes('await') && ['nested-await', 'mixed-async-style', 'async-argument-soup'].some(active)) {
    analyzeAwait(lines, report);
  }
  if (active('async-chain') && /\b(?:then|catchError|whenComplete|catch|finally)\b/.test(source)) {
    analyzeContinuations(lines, report);
  }
  if ((active('async-for-each') && source.includes('forEach')) ||
      (active('await-in-batch') && /\b(?:Future|Promise)\b/.test(source))) {
    analyzeAsyncGroups(lines, report);
  }
  return diagnostics.sort((a, b) => a.line - b.line || a.column - b.column || a.rule.localeCompare(b.rule));
}

module.exports = { analyze };
