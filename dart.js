'use strict'

const { createHash } = require('node:crypto')
const { Parser, Language } = require('web-tree-sitter')
const DEFAULT_LIMITS = {
  nesting: 3,
  'callback-nesting': 2,
  complexity: 10,
  'dense-condition': 3,
  'nested-ternary': 1,
}

const FUNCTIONS = new Set(['function_definition', 'function_expression', 'lambda_expression'])
const SIGNATURES = new Set(['function_signature', 'method_signature', 'getter_signature', 'setter_signature'])
const BRANCHES = new Set(['if_statement', 'if_element'])
const LOOPS = new Set(['for_statement', 'for_element', 'while_statement', 'do_statement'])
const CONTROL_FLOW = new Set([...BRANCHES, ...LOOPS, 'switch_statement', 'switch_expression', 'try_statement'])
const LOGICAL = new Set(['logical_and_expression', 'logical_or_expression', 'if_null_expression'])
const DECISIONS = new Set([...BRANCHES, ...LOOPS, ...LOGICAL, 'catch_clause', 'conditional_expression'])
const ARGUMENTS = new Set(['argument', 'named_argument'])

let parserPromise
function getParser() {
  return parserPromise ??= (async () => {
    await Parser.init()
    const language = await Language.load(require.resolve('@lumis-sh/wasm-dart/tree-sitter-dart.wasm'))
    const parser = new Parser()
    parser.setLanguage(language)
    return parser
  })()
}

function syntaxError(root) {
  const pending = [root]
  while (pending.length) {
    const node = pending.pop()
    if (node.isError || node.isMissing) {
      const { row, column } = node.startPosition
      const loc = { line: row + 1, column, index: node.startIndex }
      const detail = node.isMissing ? `Missing Dart token ${JSON.stringify(node.type)}` : 'Invalid Dart syntax'
      return Object.assign(new SyntaxError(`${detail} (${loc.line}:${loc.column})`), { loc, pos: loc.index })
    }
    const children = node.children
    for (let i = children.length - 1; i >= 0; i--) {
      if (children[i].hasError || children[i].isMissing) pending.push(children[i])
    }
  }
  return new SyntaxError('Invalid Dart syntax')
}

function signatureAnchor(signature) {
  const declaration = signature.type === 'method_signature' ? signature.namedChild(0) : signature
  const names = declaration.childrenForFieldName('name')
  if (names.length) return [declaration.type, ...names.map(name => name.text)]
  return [declaration.type, ...declaration.namedChildren
    .filter(child => child.type === 'identifier' || child.type.endsWith('_operator'))
    .map(child => child.text)]
}

function nodeAnchor(node) {
  if (node.type === 'function_definition') return [node.type, ...node.signatureAnchor]
  if (node.type === 'local_function_declaration') {
    const signature = node.namedChild(0)?.childForFieldName('parameters')
    if (signature) return [node.type, ...signatureAnchor(signature)]
  }
  const declaration = node.type === 'local_variable_declaration' ? node.namedChild(0) : node
  const name = declaration?.childForFieldName('name')
  return name?.type === 'identifier' || name?.type === 'type_identifier' ? [node.type, name.text] : [node.type]
}

function structuralChildren(node) {
  if (node.type === 'function_definition') return node.parts
  const children = node.namedChildren.filter(child => !child.isExtra && child.type !== 'empty_statement')
  const result = []
  for (let i = 0; i < children.length; i++) {
    const signature = children[i]
    if (SIGNATURES.has(signature.type)) {
      // The grammar puts signatures, constructor initializers, and their bodies
      // beside each other. Treat them as one function scope.
      const bodyIndex = i + (children[i + 1]?.type === 'initializers' ? 2 : 1)
      const body = children[bodyIndex]
      if (body?.type === 'function_body') {
        result.push({
          type: 'function_definition',
          signatureAnchor: signatureAnchor(signature),
          startPosition: signature.startPosition,
          endPosition: body.endPosition,
          parts: children.slice(i, bodyIndex + 1),
        })
        i = bodyIndex
        continue
      }
    }
    result.push(signature)
  }
  return result
}

function logicalOperators(root) {
  let count = 0
  const pending = [root]
  while (pending.length) {
    const node = pending.pop()
    if (LOGICAL.has(node.type)) count++
    else if (node.type !== 'parenthesized_expression') continue
    for (const child of node.namedChildren) pending.push(child)
  }
  return count
}

function isSwitchDecision(node) {
  if (node.type !== 'switch_statement_case' && node.type !== 'switch_expression_case') return false
  const pattern = node.namedChildren.find(child => child.type.endsWith('_pattern'))
  // An unguarded wildcard is Dart's pattern equivalent of a default arm.
  return !(pattern?.type === 'constant_pattern' && pattern.namedChild(0)?.text === '_' && !node.children.some(child => child.type === 'when'))
}

function collect(program, options) {
  const limits = { ...DEFAULT_LIMITS }
  for (const rule of Object.keys(limits)) {
    const value = options.rules?.[rule]
    if (value === false || (Number.isFinite(value) && value >= 0)) limits[rule] = value
  }

  const diagnostics = []
  function report(rule, measure, node, path, message, suggestion) {
    if (limits[rule] === false || measure <= limits[rule]) return
    const { startPosition: start, endPosition: end } = node
    diagnostics.push({
      rule,
      measure,
      limit: limits[rule],
      message: `${message} (${measure}, limit ${limits[rule]}).`,
      suggestion,
      line: start.row + 1,
      column: start.column + 1,
      endLine: end.row + 1,
      endColumn: end.column + 1,
      fingerprint: createHash('sha256').update(`${rule}:${path}`).digest('hex'),
    })
  }

  const stack = [{ node: program, path: 'program', nesting: 0, callbacks: 0, ternaries: 0 }]
  while (stack.length) {
    let { node, path, nesting, callbacks, ternaries, frame, callbackArg, logicalParent, elseIf } = stack.pop()
    if (node === null) {
      report('complexity', frame.score, frame.node, path, 'Function has high cyclomatic complexity',
        'Extract independent decisions into smaller, purpose-named functions.')
      continue
    }
    const { type } = node
    if (FUNCTIONS.has(type)) {
      callbacks = type === 'function_expression' && callbackArg ? callbacks + 1 : 0
      nesting = 0
      ternaries = 0
      frame = { node, score: 1 }
      stack.push({ node: null, path, frame })
      report('callback-nesting', callbacks, node, path, 'Callbacks are deeply nested',
        'Extract a named callback or use async/await for sequential asynchronous work.')
    }
    if (CONTROL_FLOW.has(type) && !elseIf) {
      nesting++
      report('nesting', nesting, node, path, 'Control flow is deeply nested',
        'Use guard clauses or extract a named function to flatten this control flow.')
    }
    if (frame && (DECISIONS.has(type) || isSwitchDecision(node))) frame.score++
    if (LOGICAL.has(type) && !logicalParent && limits['dense-condition'] !== false) {
      report('dense-condition', logicalOperators(node), node, path, 'Boolean expression combines too many tests',
        'Extract named predicates or intermediate boolean values to explain the conditions.')
    }
    if (type === 'conditional_expression') {
      ternaries++
      report('nested-ternary', ternaries, node, path, 'Conditional expressions are deeply nested',
        'Replace the nested ternary with an if/else or extract a named helper.')
    }

    const counts = new Map()
    const alternate = BRANCHES.has(type) ? node.childForFieldName('alternative') : null
    const wrapped = type === 'parenthesized_expression'
    const children = structuralChildren(node).map(child => {
      const anchor = JSON.stringify(nodeAnchor(child))
      const index = counts.get(anchor) ?? 0
      counts.set(anchor, index + 1)
      return {
        node: child,
        path: `${path}/${anchor}:${index}`,
        nesting,
        callbacks,
        ternaries,
        frame,
        callbackArg: ARGUMENTS.has(type) || (wrapped && callbackArg),
        logicalParent: LOGICAL.has(type) || (wrapped && logicalParent),
        elseIf: child.type === type && alternate?.id === child.id,
      }
    })
    for (let i = children.length - 1; i >= 0; i--) stack.push(children[i])
  }
  return diagnostics.sort((a, b) => a.line - b.line || a.column - b.column || (a.rule < b.rule ? -1 : a.rule > b.rule ? 1 : 0))
}

async function analyze(source, options = {}) {
  const parser = await getParser()
  const tree = parser.parse(source)
  try {
    const program = tree.rootNode
    if (program.hasError) {
      if (options.throwOnParseError) throw syntaxError(program)
      return []
    }
    return collect(program, options)
  } finally {
    tree.delete()
  }
}

module.exports = { analyze }
