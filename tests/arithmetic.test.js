import assert from 'node:assert/strict';
import { test } from 'node:test';
import { evaluate, formatNumber, newCalculator, pressKey } from '../shell/src/core/arithmetic.js';

const press = (keys) => [...keys].reduce(pressKey, newCalculator()).shown;

test('the calculator adds, chains and repeats operators', () => {
  assert.equal(press('12+7='), '19');
  assert.equal(press('2+3×4='), '20');
  assert.equal(press('8−×2='), '16');
});

test('the calculator handles decimals, signs, percent and delete', () => {
  assert.equal(press('.1+.2='), '0.3');
  assert.equal(press('5±'), '-5');
  assert.equal(press('50%'), '0.5');
  assert.equal(press('123⌫'), '12');
  assert.equal(press('5±⌫'), '0');
});

test('dividing by zero shows an error', () => {
  assert.equal(press('5÷0='), 'Error');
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
