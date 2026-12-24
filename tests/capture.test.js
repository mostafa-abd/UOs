import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isRightToLeft, shorten, toLines } from '../shell/src/core/lines.js';
import { arrowShape, between, Steps } from '../shell/src/core/marks.js';

/** Every letter is one wide. */
const measure = (text) => [...text].length;

test('text is broken into lines, and what is too long ends in dots', () => {
  assert.deepEqual(toLines('one two three', 7, 3, measure), ['one two', 'three']);
  assert.deepEqual(toLines('one two three four', 7, 2, measure), ['one two', 'three…']);
  assert.deepEqual(toLines('abcdefghij', 4, 3, measure), ['abcd', 'efgh', 'ij']);
  assert.deepEqual(toLines('a\n\nb', 9, 3, measure), ['a', 'b']);
  assert.deepEqual(toLines('', 9, 3, measure), []);
  assert.equal(shorten('abcdef', 4, measure), 'abc…');
  assert.equal(shorten('abcd', 4, measure), 'abcd');
});

test('no emoji is cut apart', () => {
  const family = '👨‍👩‍👧';
  assert.ok(!shorten(`${family}${family}`, 6, measure).includes('\u200d…'));
});

test('the first letter decides where a line begins', () => {
  assert.ok(isRightToLeft('مرحبا world'));
  assert.ok(isRightToLeft('👋 مرحبا'));
  assert.ok(isRightToLeft('שלום'));
  assert.ok(!isRightToLeft('Hello مرحبا'));
  assert.ok(!isRightToLeft('123'));
});

test('marks can be taken back, and a cut is a step too', () => {
  const steps = new Steps();
  assert.equal(steps.isChanged, false);
  steps.add({ tool: 'pen' });
  steps.add({ tool: 'crop', area: [5, 5, 20, 10] });
  assert.deepEqual(steps.cut(100, 80), [5, 5, 20, 10]);
  steps.undo();
  assert.deepEqual(steps.cut(100, 80), [0, 0, 100, 80]);
  steps.redo();
  steps.keep();
  assert.equal(steps.isChanged, false);
  steps.undo();
  assert.equal(steps.isChanged, true);
  steps.add({ tool: 'box' });
  assert.equal(steps.undone.length, 0);
});

test('an area never leaves the picture', () => {
  assert.deepEqual(between([90, 70], [-5, 200], [0, 0, 80, 100]), [0, 70, 80, 30]);
  const arrow = arrowShape([0, 0], [100, 0], 1);
  assert.deepEqual(arrow[3], [100, 0]);
  assert.ok(arrow.every(([x, y]) => x >= 0 && x <= 100 && Math.abs(y) < 20));
});
