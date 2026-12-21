'use strict'

const { createHash } = require('node:crypto')
const { parse } = require('@babel/parser')
const { resolveLimits } = require('./rules')

const FUNCTIONS = new Set([
  'FunctionDeclaration', 'FunctionExpression', 'ArrowFunctionExpression',
  'ObjectMethod', 'ClassMethod', 'ClassPrivateMethod',
])
const CONTROL_FLOW = new Set([
  'IfStatement', 'ForStatement', 'ForInStatement', 'ForOfStatement',
  'WhileStatement', 'DoWhileStatement', 'SwitchStatement', 'TryStatement', 'WithStatement',
])
const DECISIONS = new Set([
  'IfStatement', 'ForStatement', 'ForInStatement', 'ForOfStatement',
  'WhileStatement', 'DoWhileStatement', 'CatchClause', 'ConditionalExpression', 'LogicalExpression',
])
const CALLS = new Set(['CallExpression', 'OptionalCallExpression', 'NewExpression'])
const EXPRESSION_WRAPPERS = new Set([
  'TSAsExpression', 'TSSatisfiesExpression', 'TSNonNullExpression', 'TSTypeAssertion',
])

function parseSource(source, filename, throwOnParseError) {
  const typescript = /\.[cm]?tsx?$/i.test(filename)
  const jsx = !typescript || /\.tsx$/i.test(filename)
  const typescriptPlugin = ['typescript', { dts: /\.d\.[cm]?ts$/i.test(filename) }]
  const pluginsForFile = typescript ? [typescriptPlugin] : []
  if (jsx) pluginsForFile.push('jsx')

  // Without a filename, also accept TSX and non-JSX TypeScript as fallbacks.
  const variants = filename
    ? [{ plugins: pluginsForFile }]
    : [{ plugins: ['jsx'] }, { plugins: ['typescript', 'jsx'] }, { plugins: ['typescript'] }]
  if (/\.c[jt]s$/i.test(filename)) {
    variants.push({ plugins: pluginsForFile, sourceType: 'commonjs' })
  }
  let syntaxError
  for (const variant of variants) {
    try {
      return parse(source, {
        sourceType: 'unambiguous',
        attachComment: false,
        ...variant,
      }).program
    } catch (error) {
      if (!(error instanceof SyntaxError)) throw error
      syntaxError ??= error
    }
  }
  if (throwOnParseError) throw syntaxError
  return null
}

function isNode(value) {
  return value && typeof value.type === 'string' && value.loc && Number.isInteger(value.start)
}

function nodeAnchor(node) {
  if (node.id?.type === 'Identifier') return [node.type, node.id.name]
  if (node.type === 'VariableDeclaration') {
    const names = node.declarations.map(declaration => declaration.id.name ?? null)
    return [node.type, ...names]
  }
  if (!node.computed && node.key?.type === 'Identifier') return [node.type, node.key.name]
  if (node.key?.type === 'StringLiteral') return [node.type, node.key.value]
  return [node.type]
}

function isTrivia(node) {
  return node.type === 'EmptyStatement' || node.type === 'JSXText' ||
    (node.type === 'JSXExpressionContainer' && node.expression.type === 'JSXEmptyExpression')
}

function isControlBody(parent, edge) {
  return parent?.type === 'IfStatement'
    ? edge === 'consequent' || edge === 'alternate'
    : CONTROL_FLOW.has(parent?.type) && edge === 'body'
}

function isLoopInitializer(parent, edge) {
  return (parent?.type === 'ForStatement' && edge === 'init') ||
    ((parent?.type === 'ForInStatement' || parent?.type === 'ForOfStatement') && edge === 'left')
}

function statementClutter(statements) {
  let count = 0
  let runs = 0
  let inRun = false
  for (const statement of statements) {
    if (statement.type === 'EmptyStatement') continue
    count++
    if (statement.declare || statement.type === 'TSInterfaceDeclaration' ||
        statement.type === 'TSTypeAliasDeclaration' || statement.type === 'TSDeclareFunction') continue
    const declaration = statement.type === 'VariableDeclaration' || statement.type === 'FunctionDeclaration' ||
      statement.type === 'ClassDeclaration' || statement.type === 'TSEnumDeclaration'
    if (declaration && !inRun) runs++
    inRun = declaration
  }
  return { count, runs }
}

function logicalOperators(root) {
  const pending = [root]
  let count = 0
  while (pending.length) {
    const node = pending.pop()
    if (node.type === 'LogicalExpression') {
      count++
      pending.push(node.left, node.right)
    } else if (EXPRESSION_WRAPPERS.has(node.type)) {
      pending.push(node.expression)
    }
  }
  return count
}

function analyze(source, options = {}) {
  const program = parseSource(source, options.filename ?? '', options.throwOnParseError)
  if (!program) return []

  const limits = resolveLimits(options.rules)

  const diagnostics = []
  function report(rule, measure, node, path, message, suggestion) {
    if (limits[rule] === false || limits[rule] === undefined || measure <= limits[rule]) return
    const { start, end } = node.loc
    diagnostics.push({
      rule,
      measure,
      limit: limits[rule],
      message: `${message} (${measure}, limit ${limits[rule]}).`,
      suggestion,
      line: start.line,
      column: start.column + 1,
      endLine: end.line,
      endColumn: end.column + 1,
      fingerprint: createHash('sha256').update(`${rule}:${path}`).digest('hex'),
    })
  }

  // Paths use AST edges rather than offsets or source text. Count siblings with
  // the same structural anchor so unrelated names and trivia do not shift them.
  const stack = [{ node: program, path: 'Program', nesting: 0, callbacks: 0, ternaries: 0, callDepth: 0 }]
  while (stack.length) {
    let { node, path, parent, edge, nesting, callbacks, ternaries, callDepth, frame, callbackArg, logicalParent } = stack.pop()
    if (node === null) {
      report('complexity', frame.score, frame.node, path, 'Function has high cyclomatic complexity',
        'Extract independent decisions into smaller, purpose-named functions.')
      continue
    }
    const { type } = node

    const statementList = type === 'BlockStatement' ? node.body
      : type === 'SwitchCase' ? node.consequent : null
    const statements = statementList ?? (isControlBody(parent, edge) ? [node] : null)
    if (statements) {
      const { count, runs } = statementClutter(statements)
      report('statement-load', count + (node.directives?.length ?? 0), node, path, 'Body contains too many direct statements',
        'Consider extracting a cohesive step into a named helper only if execution order, side effects, and scope are preserved.')
      if (statementList) {
        report('scattered-declarations', runs, node, path, 'Local declarations are scattered across this block',
          'Keep each declaration near its use. Consider clarifying or extracting a cohesive step without moving initializers across intervening work or changing scope.')
      }
    }
    if (type === 'VariableDeclaration' && !isLoopInitializer(parent, edge)) {
      report('mixed-declarations', node.declarations.length, node, path, 'Variable statement combines multiple declarators',
        'Use one declaration per statement, preserving declaration kind, scope, control flow, and initialization order.')
    }

    if (FUNCTIONS.has(type)) {
      callbacks = callbackArg ? callbacks + 1 : 0
      nesting = 0
      ternaries = 0
      callDepth = 0
      frame = { node, score: 1 }
      stack.push({ node: null, path, frame })
      report('callback-nesting', callbacks, node, path, 'Callbacks are deeply nested',
        'Extract a named callback or use async/await for sequential asynchronous work.')
    }

    const elseIf = type === 'IfStatement' && parent?.type === 'IfStatement' && edge === 'alternate'
    if (CONTROL_FLOW.has(type) && !elseIf) {
      nesting++
      report('nesting', nesting, node, path, 'Control flow is deeply nested',
        'Use guard clauses or extract a named function to flatten this control flow.')
    }
    if (frame && (DECISIONS.has(type) || (type === 'SwitchCase' && node.test))) frame.score++

    if (type === 'LogicalExpression' && !logicalParent && limits['dense-condition'] !== false) {
      report('dense-condition', logicalOperators(node), node, path, 'Boolean expression combines too many tests',
        'Extract named predicates or intermediate boolean values to explain the conditions.')
    }
    if (type === 'ConditionalExpression') {
      ternaries++
      report('nested-ternary', ternaries, node, path, 'Conditional expressions are deeply nested',
        'Replace the nested ternary with an if/else or extract a named helper.')
    }
    if (CALLS.has(type)) {
      report('nested-calls', callDepth + 1, node, path, 'Call arguments form a deeply nested expression',
        'Extract an intermediate value or a named component to make the expression easier to scan.')
    }

    const children = []
    for (const [key, value] of Object.entries(node)) {
      if (Array.isArray(value)) {
        const counts = new Map()
        for (const child of value) {
          if (!isNode(child) || isTrivia(child)) continue
          const anchor = JSON.stringify(nodeAnchor(child))
          const index = counts.get(anchor) ?? 0
          counts.set(anchor, index + 1)
          children.push({ child, key, segment: JSON.stringify([key, anchor, index]) })
        }
      } else if (isNode(value)) {
        children.push({ child: value, key, segment: JSON.stringify([key, nodeAnchor(value)]) })
      }
    }
    for (let i = children.length - 1; i >= 0; i--) {
      const { child, key, segment } = children[i]
      const wrapped = EXPRESSION_WRAPPERS.has(type) && key === 'expression'
      stack.push({
        node: child,
        parent: node,
        edge: key,
        path: `${path}/${segment}`,
        nesting,
        callbacks,
        ternaries,
        callDepth: callDepth + (CALLS.has(type) && key === 'arguments' ? 1 : 0),
        frame,
        callbackArg: (CALLS.has(type) && key === 'arguments') || (wrapped && callbackArg),
        logicalParent: type === 'LogicalExpression' || (wrapped && logicalParent),
      })
    }
  }

  return diagnostics.sort((a, b) => a.line - b.line || a.column - b.column || (a.rule < b.rule ? -1 : a.rule > b.rule ? 1 : 0))
}

module.exports = { analyze }
