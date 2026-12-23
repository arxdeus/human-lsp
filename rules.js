'use strict';

const DEFAULT_LIMITS = Object.freeze({
  nesting: 3,
  'visual-indent': 16,
  'line-width': 100,
  'visual-gap': 2,
  'callback-nesting': 2,
  'dense-condition': 3,
  'nested-ternary': 1,
  'nested-calls': 4,
  'statement-load': 12,
  'scattered-declarations': 3,
  'mixed-declarations': 1,
  'repeated-wrapper': 2,
  'positional-flags': 1,
  'busy-switch': 2,
  'guard-wall': 2,
  'guard-run': 4,
  'mixed-contexts': 2,
  'missing-group-gap': 1,
  'sparse-declarations': 2,
  'horizontal-nesting': 3,
  'long-chain': 6,
  'fragmented-helpers': 2,
  'mixed-abstraction': 1,
  'distant-use': 5,
  'double-negative': 0,
  'lookalike-names': 1,
  'echo-comment': 0,
  'magic-literal': 2,
  'redundant-type': 2,
  'nested-await': 1,
  'mixed-async-style': 0,
  'async-chain': 2,
  'async-for-each': 0,
  'await-in-batch': 0,
  'async-argument-soup': 1,
  'null-safety-noise': 3,
  'flag-driven-flow': 1,
  'negative-first-branch': 3,
  'negated-group': 0,
  'broken-pattern': 0,
});

function resolveLimits(overrides) {
  const limits = { ...DEFAULT_LIMITS };
  for (const rule of Object.keys(limits)) {
    const value = overrides?.[rule];
    if (value === false || (Number.isFinite(value) && value >= 0)) limits[rule] = value;
  }
  return limits;
}

module.exports = { DEFAULT_LIMITS, resolveLimits };
