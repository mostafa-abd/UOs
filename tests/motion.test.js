import assert from 'node:assert/strict';
import { test } from 'node:test';
import { settleTime, springAt, springs, toTiming } from '../shell/src/core/motion.js';

test('every spring starts at 0 and comes to rest at 1', () => {
  for (const [name, spring] of Object.entries(springs)) {
    assert.ok(Math.abs(springAt(spring, 0)) < 1e-6, name);
    assert.ok(Math.abs(springAt(spring, settleTime(spring)) - 1) < 0.01, name);
  }
});

test('only a spring with bounce goes past its goal', () => {
  const highest = (spring) =>
    Math.max(...Array.from({ length: 200 }, (_, i) => springAt(spring, i / 100)));
  assert.ok(highest({ duration: 0.4, bounce: 0 }) <= 1.0001);
  assert.ok(highest({ duration: 0.4, bounce: 0.3 }) > 1.01);
});

test('springs become CSS timing functions', () => {
  const { duration, easing } = toTiming(springs.window);
  assert.ok(duration > 200 && duration < 1500);
  assert.match(easing, /^linear\(0,.*,1\)$/);
});
