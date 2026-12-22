import assert from 'node:assert/strict';
import { test } from 'node:test';
import { colorFrom, sidebarCover, tintAmount } from '../shell/src/core/color.js';

test('a custom color stays in the range where white text can be read', () => {
  assert.equal(colorFrom(255, 0), 'oklch(0.380 0.17 255)');
  assert.equal(colorFrom(255, 100), 'oklch(0.620 0.17 255)');
  assert.equal(colorFrom(20, 500), 'oklch(0.620 0.17 20)');
  assert.equal(colorFrom(20, -5), 'oklch(0.380 0.17 20)');
});

test('the sidebar never lets so much through that its text is lost', () => {
  assert.equal(sidebarCover(0), 100);
  assert.equal(sidebarCover(100), 55);
});

test('window color is off by default and always gentle', () => {
  assert.equal(tintAmount(0), 0);
  assert.equal(tintAmount(100), 16);
});
