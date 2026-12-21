'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { scanLines } = require('../visual-lines');
const { analyzeContinuations } = require('../visual-continuations');

function findings(source, languageId = 'javascript', limit = 2) {
  const found = [];
  analyzeContinuations(scanLines(source, { languageId }), (rule, measure, start, end, message, suggestion) => {
    assert.equal(rule, 'async-chain');
    assert.ok(message && suggestion);
    if (measure > limit) found.push([measure, start, end]);
  });
  return found;
}

test('reports a maximal JS chain through the last callback close', () => {
  assert.deepEqual(findings(`load()
  .then(value => {
    log(')');
    return parse(value);
  })
  .then(save) // .catch(fake)
  .catch(recover)
  .finally(() => {
    cleanup();
  })`), [[4, 1, 9]]);
});

test('counts generic Dart continuations and ignores masked calls', () => {
  assert.deepEqual(findings(`load().then<Map<String, List<int?>>>(decode)
    /* .then(fake) */ .catchError(handle)
    .whenComplete(cleanup);`, 'dart'), [[3, 0, 2]]);
  assert.deepEqual(findings(`final text = r'.then(a).then(b).then(c)';
    load().then<T>(parse).catchError(handle);
    other().whenComplete(done);`, 'dart'), []);
});

test('nested chains neither extend nor duplicate the enclosing chain', () => {
  assert.deepEqual(findings(`outer.then(() => {
    return inner.then(a).then(b).catch(c);
  }).catch(handle).finally(done);`), [[3, 1, 1], [3, 0, 2]]);
  assert.deepEqual(findings('outer.then(() => inner.then(a).then(b)).catch(c)'), []);
});

test('separate receivers and unrelated methods break chains, limits stay external', () => {
  const source = `a.then(x).catch(y)
b.then(z); c.then(f).map(g).then(h).finally(i);`;
  assert.deepEqual(findings(source), []);
  assert.deepEqual(findings(source, 'javascript', 1), [[2, 0, 0], [2, 1, 1]]);
});
