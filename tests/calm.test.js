import assert from 'node:assert/strict';
import { test } from 'node:test';
import { calmLoop, calmSounds, untilFull } from '../shell/src/data/calm.js';

/** The same numbers each time. */
function dice(seed = 7) {
  let state = seed;
  return () => (state = (state * 16807) % 2147483647) / 2147483647;
}
const loudness = (part) =>
  Math.sqrt(part.reduce((sum, value) => sum + value ** 2, 0) / part.length);

test('every background sound can be heard and is never too loud', () => {
  for (const [kind] of calmSounds) {
    const loop = calmLoop(kind, 8000, 4, dice());
    assert.equal(loop.length, 32000);
    assert.ok(loop.every((value) => Math.abs(value) <= 1));
    const loud = loudness(loop);
    assert.ok(loud > 0.02 && loud < 0.4, `${kind}: ${loud}`);
    // Where the loop begins again, it is as loud as just before.
    const change = loudness(loop.subarray(0, 400)) / loudness(loop.subarray(-400));
    assert.ok(change > 0.3 && change < 3.5, `${kind}: ${change}`);
  }
});

test('the voice waits until the next full part of the hour', () => {
  const at = (minute, second = 0) => new Date(2026, 0, 1, 10, minute, second);
  assert.equal(untilFull(60, at(0)), 3_600_000);
  assert.equal(untilFull(60, at(59, 30)), 30_000);
  assert.equal(untilFull(15, at(44)), 60_000);
});
