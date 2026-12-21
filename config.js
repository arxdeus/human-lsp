'use strict';

const fs = require('node:fs');
const path = require('node:path');

function loadConfig(directory) {
  const filename = path.join(directory, '.human-lsp.json');
  let raw;
  try {
    raw = fs.readFileSync(filename, 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return { rules: {}, ignore: [] };
    throw error;
  }
  const config = JSON.parse(raw);
  if (!config || typeof config !== 'object' || Array.isArray(config)) {
    throw new Error(`${filename}: expected a configuration object`);
  }
  const { rules = {}, ignore = [] } = config;
  if (!rules || typeof rules !== 'object' || Array.isArray(rules) ||
      Object.values(rules).some(value => value !== false && (!Number.isSafeInteger(value) || value < 0))) {
    throw new Error(`${filename}: rules must map names to nonnegative integers or false`);
  }
  if (!Array.isArray(ignore) || ignore.some(item => typeof item !== 'string' || !item)) {
    throw new Error(`${filename}: ignore must be an array of nonempty paths`);
  }
  return { rules, ignore };
}

const supported = /\.(?:[cm]?[jt]s|jsx|tsx)$/i;
const ignoredNames = new Set(['.git', 'node_modules', 'dist', 'build', 'coverage']);

function isIgnored(directory, filename, ignore) {
  const relative = path.relative(directory, filename);
  if (relative.split(path.sep).some(segment => ignoredNames.has(segment))) return true;
  return ignore.some(item => {
    const prefix = path.relative(path.resolve(directory, item), filename);
    return prefix === '' || (!path.isAbsolute(prefix) && prefix !== '..' && !prefix.startsWith(`..${path.sep}`));
  });
}

module.exports = { loadConfig, supported, isIgnored };
