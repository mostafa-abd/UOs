import assert from 'node:assert/strict';
import test from 'node:test';
import { readPlace } from '../shell/src/shell/snap.js';
import { nextZone, restBeside, zones } from '../shell/src/shell/tiling.js';

const walk = (zone, ...ways) => ways.reduce(nextZone, zone);

test('the arrow keys move a window as people know it', () => {
  assert.equal(walk(null, 'left'), 'left');
  assert.equal(walk(null, 'left', 'up'), 'topLeft');
  assert.equal(walk(null, 'left', 'up', 'right'), 'topRight');
  assert.equal(walk(null, 'right', 'down', 'up'), 'right');
  assert.equal(walk(null, 'up'), 'fill');
  assert.equal(walk('fill', 'down'), 'restore');
  assert.equal(walk('none', 'down'), 'minimize');
  assert.equal(walk('fill', 'up'), null);
});

test('the same side again changes the width', () => {
  assert.equal(walk(null, 'left', 'left'), 'leftThird');
  assert.equal(walk(null, 'left', 'left', 'left'), 'leftTwoThirds');
  assert.equal(walk(null, 'right', 'right', 'left'), 'middleThird');
  assert.equal(walk('left', 'right'), 'restore');
});

test('every step leads to a zone that there is, or to a word', () => {
  for (const zone of [...Object.keys(zones), 'none', 'constructor'])
    for (const way of ['left', 'right', 'up', 'down']) {
      const next = nextZone(zone, way);
      assert.ok(next === null || next in zones || ['restore', 'minimize'].includes(next), next);
    }
});

test('the window beside it takes the rest of the screen', () => {
  assert.equal(restBeside('leftThird', 'right'), 'rightTwoThirds');
  assert.equal(restBeside('rightTwoThirds', 'left'), 'leftThird');
  assert.equal(restBeside('left', 'rightThird'), 'right');
  for (const [zone, other] of [
    ['left', 'right'],
    ['leftThird', 'middleThird'],
    ['leftThird', 'left'],
    ['leftThird', 'none'],
    ['leftThird', null],
    ['topLeft', 'right'],
    ['fill', 'right'],
  ])
    assert.equal(restBeside(zone, other), null, `${zone} ${other}`);
  for (const zone of ['left', 'leftThird', 'leftTwoThirds']) {
    const rest = restBeside(zone, 'right') ?? 'right';
    assert.equal(zones[zone][2] + zones[rest][2], 1);
  }
});

test('a place that was kept is only used when it makes sense', () => {
  const area = { x: 0, y: 28, width: 1280, height: 690 };
  const box = { x: 100, y: 90, width: 600, height: 400 };
  assert.deepEqual(readPlace(box, area), box);
  assert.deepEqual(readPlace({ ...box, tile: 'left' }, area), { ...box, tile: 'left' });
  // Of a larger screen: it becomes smaller, or its own place is used.
  assert.equal(readPlace({ ...box, width: 3000 }, area).width, 1268);
  assert.equal(readPlace({ ...box, x: 1900 }, area), null);
  assert.equal(readPlace({ ...box, y: -500 }, area).y, 28);
  for (const wrong of [null, undefined, {}, { ...box, x: 'left' }, { ...box, width: 3 }])
    assert.equal(readPlace(wrong, area), null);
});
