'use strict'

function displayWidth(text) {
  let column = 0
  for (const ch of text) column += ch === '\t' ? 4 - column % 4 : 1
  return column
}

// Keep physical columns, including UTF-16 offsets, without building a syntax tree.
function scanLines(source, { filename = '', languageId } = {}) {
  const dart = /\.dart$/i.test(filename) || languageId === 'dart'
  const python = /\.py$/i.test(filename) || languageId === 'python'
  const hashComments = python || /\.(?:rb|sh|bash|zsh|php)$/i.test(filename) ||
    ['ruby', 'shellscript', 'php'].includes(languageId)
  const dashComments = /\.(?:sql|lua)$/i.test(filename) || ['sql', 'lua'].includes(languageId)
  const slashComments = (!hashComments && !dashComments) || /\.php$/i.test(filename) || languageId === 'php'
  const blockComments = slashComments || /\.sql$/i.test(filename) || languageId === 'sql'
  let blockDepth = 0
  let delimiter = ''
  let raw = false

  return source.split(/\r\n|[\n\r]/).map(text => {
    const code = text.split('')
    let comment = blockDepth > 0
    let continued = false
    const mask = (start, width) => code.fill(' ', start, start + width)

    for (let i = 0; i < text.length;) {
      const ch = text[i]
      const pair = text.slice(i, i + 2)

      if (blockDepth) {
        const closing = pair === '*/'
        const opening = dart && pair === '/*'
        if (closing) blockDepth--
        if (opening) blockDepth++
        const width = closing || opening ? 2 : 1
        mask(i, width)
        i += width
      } else if (delimiter) {
        if (text.startsWith(delimiter, i)) {
          mask(i, delimiter.length)
          i += delimiter.length
          delimiter = ''
          raw = false
        } else if (!raw && ch === '\\') {
          continued = i + 1 === text.length
          const width = continued ? 1 : 2
          mask(i, width)
          i += width
        } else {
          mask(i++, 1)
        }
      } else if ((slashComments && pair === '//') || (hashComments && ch === '#') || (dashComments && pair === '--')) {
        comment = true
        mask(i, text.length - i)
        break
      } else if (blockComments && pair === '/*') {
        comment = true
        blockDepth = 1
        mask(i, 2)
        i += 2
      } else {
        const rawStart = dart && ch === 'r' && /['"]/.test(text[i + 1] ?? '') &&
          (i === 0 || !/[\p{ID_Continue}$]/u.test(text[i - 1]))
        const quoteIndex = i + Number(rawStart)
        const quote = text[quoteIndex]
        if (quote === '"' || quote === "'" || (!dart && quote === '`')) {
          delimiter = (dart || python) && text.startsWith(quote.repeat(3), quoteIndex) ? quote.repeat(3) : quote
          raw = rawStart
          const width = Number(rawStart) + delimiter.length
          mask(i, width)
          code[i] = '@'
          i += width
        } else {
          i++
        }
      }
    }

    // Ordinary quotes cannot span an unescaped newline. Recover locally while editing.
    if (delimiter.length === 1 && delimiter !== '`' && (dart || !continued)) {
      delimiter = ''
      raw = false
    }
    return { text, code: code.join(''), comment }
  })
}

module.exports = { scanLines, displayWidth }
