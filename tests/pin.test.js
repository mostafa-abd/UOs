import assert from 'node:assert/strict';
import { test } from 'node:test';
import { problemWithPin } from '../shell/src/data/pin.js';

test('a good PIN has no problem', () => {
  for (const pin of ['2580', '1235', '904417', '123456789013'])
    assert.equal(problemWithPin(pin, pin), '', pin);
});

test('a PIN that everybody tries first is refused', () => {
  for (const pin of ['1234', '0000', '987654', '1212', '123123'])
    assert.match(problemWithPin(pin, pin), /easy to guess/, pin);
});

test('a PIN has only digits, four to twelve, typed twice', () => {
  assert.match(problemWithPin('25a0', '25a0'), /only contain digits/);
  assert.match(problemWithPin('٢٥٨٠', '٢٥٨٠'), /only contain digits/);
  for (const pin of ['', '258', '1234567890123']) assert.match(problemWithPin(pin, pin), /4 to 12/);
  assert.match(problemWithPin('2580', '2581'), /do not match/);
});
