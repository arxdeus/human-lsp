'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { analyze } = require('../visual');

const check = (source, filename = 'a.dart') => analyze(source, { filename })
  .filter(d => d.rule === 'broken-pattern')
  .map(d => [d.line, d.message.split(' while')[0]]);

test('one entry using a sibling field is reported at its own row', () => {
  assert.deepEqual(check('Box(left: r.left, right: r.right, top: r.top, bottom: r.top);'),
    [[1, 'bottom uses top']]);
  assert.deepEqual(check(`return User(
  name: name ?? this.name,
  email: email ?? this.email,
  phone: phone ?? this.email,
);`), [[4, 'phone uses email']]);
  assert.deepEqual(check('a.left = b.left;\na.top = b.top;\na.right = b.left;'), [[3, 'right uses left']]);
  assert.deepEqual(check('a.left = b.left\na.top = b.top\na.right = b.left', 'a.js'), [[3, 'right uses left']]);
});

test('serialized keys are compared despite casts and naming styles', () => {
  assert.deepEqual(check(`return User(
  firstName: json['first_name'] as String,
  email: json['email'] as String?,
  tags: json['email'] as List<String>,
);`), [[4, 'tags uses email']]);
  assert.deepEqual(check("return {\n  'name': name,\n  'email': email,\n  'phone': email,\n};"),
    [[4, 'phone uses email']]);
});

test('consistent, unrelated and short groups stay quiet', () => {
  for (const source of [
    'Box(left: r.left, right: r.right, top: r.top, bottom: r.bottom);',
    'Box(left: r.left, right: r.right, bottom: other.height);',
    'Box(width: size, height: size, color: color, child: child);',
    'Box(left: r.left, right: r.left);',
    'show(a.left, a.left, a.top);',
    "log('left: r.left, right: r.right, top: r.top, bottom: r.top');",
  ]) assert.deepEqual(check(source), [], source);
});

test('explained exceptions, aliases and evenly split groups are deliberate', () => {
  for (const source of [
    'Box(\n  left: r.left,\n  right: r.right,\n  // Keep it square.\n  bottom: r.left,\n);',
    'Box(\n  left: r.left,\n  right: r.right,\n  bottom: r.left, // square\n);',
    "final tools = {'field': Kind.field, 'property': Kind.property, 'getter': Kind.property};",
    'n.readA = r.readA();\nn.readB = r.readB();\nn.writeA = r.readA();\nn.writeB = r.readB();',
  ]) assert.deepEqual(check(source), [], source);
});
