import assert from 'node:assert/strict';
import { test } from 'node:test';
import { rateName, ratesFor, scalesFor, sizesFor, withSize } from '../shell/src/data/displays.js';

const sizes = [
  [1366, 768, [60000]],
  [1920, 1080, [59940, 60000, 144000]],
  [640, 480, [60000]],
];
const look = { width: 1920, height: 1080, refresh: 144000, scale: 200 };

test('resolutions are sorted, and too small ones are left out', () => {
  assert.deepEqual(
    sizesFor(sizes, look).map(([width]) => width),
    [1920, 1366],
  );
  assert.equal(sizesFor(sizes, { width: 640, height: 480 }).length, 3, 'the one in use stays');
});

test('rates have short names', () => {
  assert.deepEqual(ratesFor(sizes, look).map(rateName), ['144 Hz', '60 Hz', '59.94 Hz']);
  assert.equal(rateName(0), 'Automatic');
});

test('text is only so large that the desktop still fits', () => {
  assert.deepEqual(scalesFor({ width: 1366, height: 768, scale: 100 }), [100, 125, 150]);
  assert.deepEqual(scalesFor({ width: 1024, height: 600, scale: 100 }), [100, 125]);
  assert.deepEqual(scalesFor(look), [100, 125, 150, 175, 200]);
});

test('a smaller resolution gets a rate and a scale that work', () => {
  const next = withSize(look, sizes, '1366x768');
  assert.deepEqual(next, { width: 1366, height: 768, refresh: 60000, scale: 150 });
  assert.equal(withSize(next, sizes, '1920x1080').refresh, 60000);
});
