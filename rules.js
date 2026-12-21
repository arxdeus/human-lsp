'use strict';

const DEFAULT_LIMITS = Object.freeze({
  nesting: 3,
  'callback-nesting': 2,
  complexity: 10,
  'dense-condition': 3,
  'nested-ternary': 1,
  'nested-calls': 4,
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
