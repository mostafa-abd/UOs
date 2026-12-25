import assert from 'node:assert/strict';
import test from 'node:test';
import { goodRules, replacementAt } from '../shell/src/data/replacements.js';

const rules = [
  { from: 'omw', to: 'on my way' },
  { from: '(c)', to: '©' },
  { from: 'عل', to: 'على' },
];

test('a short word is replaced when it is finished', () => {
  const change = (before) => {
    const found = replacementAt(before, rules);
    return found && before.slice(0, before.length - found.gone.length) + found.text;
  };
  assert.equal(change('I am omw '), 'I am on my way ');
  assert.equal(change('Omw,'), 'On my way,');
  assert.equal(change('a(c) '), 'a© ');
  assert.equal(change('عل '), 'على ');
  assert.equal(change('I am omw'), null);
  assert.equal(change('tomomw '), null);
  assert.equal(change(''), null);
});

test('odd rules are left out', () => {
  assert.deepEqual(
    goodRules([
      { from: ' b rb ', to: ' be  right\nback ' },
      { from: '', to: 'x' },
      { from: 'same', to: 'same' },
    ]),
    [{ from: 'brb', to: 'be right back' }],
  );
});
