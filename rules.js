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
