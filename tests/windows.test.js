import assert from 'node:assert/strict';
import { test } from 'node:test';
import { appOf } from '../shell/src/data/system-apps.js';
import { genieShape } from '../shell/src/shell/genie.js';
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

test('the genie effect starts as the window and ends inside the dock icon', () => {
  const box = { left: 100, top: 60, width: 600, height: 400 };
  const target = { x: 900, width: 40, bottom: 800 };
  const start = genieShape(box, target, 0);
  assert.equal(start.top, box.top);
  assert.equal(start.bottom, box.top + box.height);
  assert.deepEqual(start.rowAt(300), { left: box.left, width: box.width });

  const end = genieShape(box, target, 1);
  assert.ok(end.top >= target.bottom);
  const last = end.rowAt(target.bottom);
  assert.ok(Math.abs(last.width - target.width) < 1);
  assert.ok(Math.abs(last.left + last.width / 2 - target.x) < 1);
});

test('the genie never leaves the space between the window and the icon', () => {
  const box = { left: 100, top: 60, width: 600, height: 400 };
  const target = { x: 900, width: 40, bottom: 800 };
  for (let time = 0; time <= 1; time += 0.05) {
    const shape = genieShape(box, target, time);
    for (let y = shape.top; y < shape.bottom; y += 20) {
      const { left, width } = shape.rowAt(y);
      assert.ok(left >= box.left - 0.01 && left + width <= target.x + target.width / 2 + 0.01);
    }
  }
});

test('every window of an app belongs to that app', () => {
  assert.equal(appOf('files'), 'files');
  assert.equal(appOf('files:2'), 'files');
  assert.equal(appOf('files:12'), 'files');
  assert.equal(appOf('linux-org.gimp.GIMP'), 'linux-org.gimp.GIMP');
  assert.equal(appOf(null), null);
});
