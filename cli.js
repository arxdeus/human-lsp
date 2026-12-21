#!/usr/bin/env node
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { parseArgs } = require('node:util');
const { loadConfig, isIgnored } = require('./config');
const { supports, analyze } = require('./languages');
const { compareReports } = require('./gate');

const usage = `Usage:
  human-lsp check [--format text|json] [files or directories...]
  human-lsp gate --baseline report.json [files or directories...]
  human-lsp lsp

By default, scan the current directory. Gate emits JSON and only passes
when diagnostics improve without regressions, or both reports are clean.`;

async function scan(targets, root) {
  const config = loadConfig(root);
  const files = new Set();
  const diagnostics = [];
  const errors = [];
  const relative = filename => path.relative(root, filename).split(path.sep).join('/');
  function collect(filename, explicit = false) {
    if (isIgnored(root, filename, config.ignore)) return;
    try {
      const stat = fs.lstatSync(filename);
      if (stat.isDirectory()) {
        for (const child of fs.readdirSync(filename).sort()) collect(path.join(filename, child));
      } else if (stat.isFile() && supports(filename)) {
        files.add(filename);
      } else if (explicit) {
        throw new Error('expected a supported source file or a directory (symlinks are not followed)');
      }
    } catch (error) {
      errors.push({ path: relative(filename), message: error.message });
    }
  }
  for (const target of targets) collect(path.resolve(root, target), true);
  for (const filename of [...files].sort()) {
    try {
      const findings = await analyze(fs.readFileSync(filename, 'utf8'), { filename, rules: config.rules, throwOnParseError: true });
      for (const diagnostic of findings) {
        diagnostics.push({ ...diagnostic, path: relative(filename) });
      }
    } catch (error) {
      errors.push({ path: relative(filename), message: error.message });
    }
  }
  return { schemaVersion: 1, toolVersion: require('./package.json').version, config,
    files: [...files].sort().map(relative), diagnostics, errors };
}

function json(value) {
  process.stdout.write(`${JSON.stringify(value, null, 2)}\n`);
}

async function main(args) {
  if (args.length === 0 || ['--help', '-h', 'help'].includes(args[0])) {
    console.log(usage);
    return 0;
  }
  const [command, ...rest] = args;
  if (command === 'lsp') {
    if (rest.length) throw new Error('lsp takes no arguments');
    require('./lsp');
    return 0;
  }
  if (command !== 'check' && command !== 'gate') throw new Error(`Unknown command: ${command}`);
  const { values, positionals } = parseArgs({ args: rest, allowPositionals: true, options: {
    help: { type: 'boolean', short: 'h' }, format: { type: 'string' }, baseline: { type: 'string' },
  } });
  if (values.help) {
    console.log(usage);
    return 0;
  }
  if (command === 'check' && values.baseline !== undefined) throw new Error('--baseline requires gate');
  if (command === 'gate' && (!values.baseline || values.format !== undefined)) {
    throw new Error('gate requires --baseline and always emits JSON');
  }
  const format = values.format ?? 'text';
  if (!['text', 'json'].includes(format)) throw new Error('--format must be text or json');
  const report = await scan(positionals.length ? positionals : ['.'], process.cwd());
  if (command === 'check') {
    if (format === 'json') json(report);
    else {
      for (const d of report.diagnostics) console.log(`${d.path}:${d.line}:${d.column} ${d.rule}: ${d.message}\n  ${d.suggestion}`);
      for (const error of report.errors) console.error(`${error.path}: ${error.message}`);
    }
    return report.errors.length ? 2 : report.diagnostics.length ? 1 : 0;
  }
  const before = JSON.parse(fs.readFileSync(values.baseline, 'utf8'));
  const errors = [...report.errors];
  if (before?.schemaVersion !== report.schemaVersion || before.toolVersion !== report.toolVersion ||
      !Array.isArray(before.errors) || before.errors.length || !Array.isArray(before.diagnostics)) {
    errors.push({ message: 'Baseline must be a successful analysis report from this version' });
  } else if (JSON.stringify(before.files) !== JSON.stringify(report.files) ||
             JSON.stringify(before.config) !== JSON.stringify(report.config)) {
    errors.push({ message: 'Baseline and current report must cover the same files with the same configuration' });
  }
  if (errors.length) {
    json({ status: 'invalid', errors });
    return 2;
  }
  const result = compareReports(before, report);
  json(result);
  return result.status === 'improved' || (result.status === 'unchanged' && report.diagnostics.length === 0) ? 0 : 1;
}

main(process.argv.slice(2)).then(code => {
  process.exitCode = code;
}).catch(error => {
  console.error(`human-lsp: ${error.message}`);
  process.exitCode = 2;
});
