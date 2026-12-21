'use strict'

// Keep physical row numbers even when several statements share a line.
function tokensOf(lines) {
  const tokens = []
  for (const [row, line] of lines.entries()) {
    for (const [text] of line.code.matchAll(/[\w$]+|===?|!==?|=>|\S/g)) {
      tokens.push({ text, row })
    }
  }
  return tokens
}

function conditionEnd(tokens, start) {
  let depth = 1
  for (let i = start + 2; i < tokens.length; i++) {
    const { text } = tokens[i]
    if (text === '(') depth++
    if (text === ')' && --depth === 0) return i
    if (text === ';' || text === '}') break
  }
  return -1
}

function analyzeFlags(lines, report) {
  if (!lines.some(line => /\b(?:var|let|bool|boolean)\b/.test(line.code))) return
  const tokens = tokensOf(lines)
  const at = i => tokens[i]?.text
  const literal = i => /^(true|false)$/.test(at(i)) &&
    (!tokens[i + 1] || [';', '}'].includes(at(i + 1)) || tokens[i + 1].row > tokens[i].row)

  // Only connect sibling checks. A nested function or unrelated block gets
  // its own candidates, never the enclosing function's conditional writes.
  const scopes = [{ flags: new Map() }]
  let body = -1
  for (let i = 0; i < tokens.length; i++) {
    const { text, row } = tokens[i]
    const scope = scopes.at(-1)
    if (text === '{') {
      scopes.push({ flags: new Map(), conditional: i === body, start: i })
    } else if (text === '}') {
      if (scopes.length > 1) scopes.pop()
    } else if (/^(var|let|bool|boolean|const|final)$/.test(text)) {
      const name = at(i + 1)
      scope.flags.set(name, null)
      const typed = at(i + 2) === ':' && /^(boolean|bool)$/.test(at(i + 3))
      const eq = i + (typed ? 4 : 2)
      if (!['const', 'final'].includes(text) && at(eq) === '=' && literal(eq + 1)) {
        scope.flags.set(name, { row, initial: at(eq + 1), checks: new Set() })
      }
      i++
    } else if (text === 'if' && at(i + 1) === '(' && at(i - 1) !== '.') {
      const end = conditionEnd(tokens, i)
      if (end < 0) continue
      const index = i + (at(i + 2) === '!' ? 3 : 2)
      const name = at(index)
      const flag = scope.flags.get(name)
      if (flag?.checks.size && index + 1 === end) {
        report('flag-driven-flow', flag.checks.size, flag.row, tokens[end].row,
          `Separate checks change ${name} before it controls a branch`,
          'Extract a named decision, preserving check order and side effects. Only short-circuit independent, pure checks.')
        scope.flags.set(name, null)
      }
      body = end + 1
      i = end
    } else if (at(i + 1) === '=' && at(i - 1) !== '.') {
      const owner = scope.conditional && !scope.flags.has(text) ? scopes.at(-2) : scope
      const flag = owner.flags.get(text)
      if (!flag) continue
      const check = owner !== scope ? scope.start : i === body ? i : null
      if (check !== null && literal(i + 2) && at(i + 2) !== flag.initial) flag.checks.add(check)
      else owner.flags.set(text, null)
    }
  }
}

module.exports = { analyzeFlags }
