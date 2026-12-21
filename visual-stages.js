'use strict';

// A single expression must start with the previous helper, not just mention it.
const tiny = /^(?:static\s+)?(?:[\w$.<>?,]+\s+)?([a-zA-Z_$][\w$]*)\s*\([^()]*\)\s*(?:async\s*)?(?:=>\s*([^;{}]+);|\{\s*return\s+([^;{}]+);\s*\})$/;
const directCall = /^(?:await\s+)?([\w$]+)\s*\(/;
const plumbing = /\b(?:jsonEncode|jsonDecode|json\.(?:encode|decode)|utf8\.(?:encode|decode)|(?:http|client|httpClient|dio)\.(?:post|get|put|patch|delete|send)|Uri\.(?:parse|http|https))\s*\(/i;
const operation = /^(?:[\w$.,<>? ]+=\s*)?(?:return\s+)?(?:await\s+)?(?:[\w$]+\.)*([a-z_$][\w$]*)\s*\(/;

function analyzeStages(lines, report) {
  let chain;
  let phase;

  function finishChain() {
    if (chain?.count > 1) {
      report('fragmented-helpers', chain.count, chain.start, chain.end,
        'A sequence of tiny helpers splits one transformation across several names',
        'Keep the transformation together unless an intermediate step has independent callers.');
    }
    chain = undefined;
  }

  for (const [index, { code }] of lines.entries()) {
    const row = code.trim();
    if (!row) continue;
    const indent = code.length - code.trimStart().length;
    const helper = tiny.exec(row);
    if (helper) {
      const name = helper[1];
      const caller = directCall.exec(helper[2] || helper[3])?.[1];
      if (chain && chain.indent === indent && chain.name === caller && name !== caller) {
        chain.count++;
        chain.end = index;
        chain.name = name;
      } else {
        finishChain();
        chain = { name, indent, count: 1, start: index, end: index };
      }
    } else {
      finishChain();
    }

    // Count physical steps only when bracketed by application calls in one block.
    if (phase?.indent !== indent) phase = undefined;
    if (helper || !row.endsWith(';') || /[{}]/.test(row)) {
      phase = undefined;
    } else if (plumbing.test(row)) {
      if (phase) phase.steps++;
    } else {
      const call = operation.exec(row)?.[1];
      if (!call || !(/\bawait\b/.test(row) || /^(?:validate|notify|confirm|save|update|create|check|process|publish|record|reserve|complete)[A-Z_]/.test(call))) continue;
      if (phase?.steps) {
        report('mixed-abstraction', phase.steps, phase.start, index,
          'Transport and serialization details interrupt higher-level operations',
          'Move the request and its encoding into a named API helper.');
      }
      phase = { start: index, indent, steps: 0 };
    }
  }
  finishChain();
}

module.exports = { analyzeStages };
