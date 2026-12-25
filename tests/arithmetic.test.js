import assert from 'node:assert/strict';
import { test } from 'node:test';
import { evaluate, formatNumber } from '../shell/src/core/arithmetic.js';

test('what is no number shows an error', () => {
  assert.equal(formatNumber(Infinity), 'Error');
});

test('search evaluates sums with precedence and brackets', () => {
  assert.equal(evaluate('12 * (3 + 4)'), 84);
  assert.equal(evaluate('2+3×4'), 14);
  assert.equal(evaluate('10-2-3'), 5);
  assert.equal(evaluate('-4/2'), -2);
});

test('search ignores text that is not a sum', () => {
  for (const text of ['settings', '7', '2+', '(2+3', '1/0', 'alert(1)', '']) {
    assert.equal(evaluate(text), null, text);
  }
});
