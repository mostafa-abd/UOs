import assert from 'node:assert/strict';
import { test } from 'node:test';
import { genieFrames } from '../shell/src/shell/genie.js';
import { zoneAt, zoneRect } from '../shell/src/shell/tiling.js';

const area = { x: 0, y: 28, width: 1400, height: 760 };

test('two halves fill the screen with equal gaps', () => {
  const left = zoneRect('left', area);
  const right = zoneRect('right', area);
  assert.equal(left.x, 8);
  assert.equal(right.x - (left.x + left.width), 8);
  assert.equal(right.x + right.width, area.width - 8);
  assert.equal(left.width, right.width);
});

test('screen edges choose the expected zone', () => {
  assert.equal(zoneAt(2, 400, area), 'left');
  assert.equal(zoneAt(1398, 400, area), 'right');
  assert.equal(zoneAt(2, 60, area), 'topLeft');
  assert.equal(zoneAt(1398, 770, area), 'bottomRight');
  assert.equal(zoneAt(700, 28, area), 'fill');
  assert.equal(zoneAt(700, 400, area), null);
});

test('the genie effect starts in place and ends hidden at the dock', () => {
  const box = { left: 100, top: 60, width: 600, height: 400 };
  const frames = genieFrames(box, { x: 900, width: 40, bottom: 800 });
  assert.equal(frames[0].offset, 0);
  assert.equal(frames.at(-1).offset, 1);
  assert.match(frames[0].transform, /^matrix\(1, 0, 0, 1, 0, 0\)$/);
  assert.equal(frames.at(-1).opacity, 0);
  assert.ok(frames.every((frame) => !/NaN|Infinity/.test(frame.transform + frame.clipPath)));
});
