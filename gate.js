'use strict';

function group(diagnostics) {
  const groups = new Map();
  for (const diagnostic of diagnostics) {
    if (!diagnostic || !['path', 'rule', 'fingerprint'].every(key => typeof diagnostic[key] === 'string' && diagnostic[key])) {
      throw new Error('Report contains a diagnostic without a path, rule or fingerprint');
    }
    const key = JSON.stringify([diagnostic.path, diagnostic.rule, diagnostic.fingerprint]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(diagnostic);
  }
  for (const entries of groups.values()) entries.sort((a, b) => (a.measure ?? 0) - (b.measure ?? 0));
  return groups;
}

function compareReports(before, after) {
  const oldGroups = group(before.diagnostics);
  const newGroups = group(after.diagnostics);
  const added = [];
  const resolved = [];
  const worsened = [];
  const reduced = [];
  for (const key of new Set([...oldGroups.keys(), ...newGroups.keys()])) {
    const old = oldGroups.get(key) ?? [];
    const current = newGroups.get(key) ?? [];
    const paired = Math.min(old.length, current.length);
    for (let i = 0; i < paired; i++) {
      const a = old[i];
      const b = current[i];
      if (!Number.isFinite(a.measure) || !Number.isFinite(b.measure)) continue;
      if (b.measure > a.measure) worsened.push({ before: a, after: b });
      if (b.measure < a.measure) reduced.push({ before: a, after: b });
    }
    added.push(...current.slice(paired));
    resolved.push(...old.slice(paired));
  }
  const status = added.length || worsened.length ? 'regressed'
    : resolved.length || reduced.length ? 'improved' : 'unchanged';
  return { status, added, resolved, worsened, reduced };
}

module.exports = { compareReports };
