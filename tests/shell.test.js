import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cornerAt } from '../shell/src/shell/hot-corners.js';
import * as row from '../shell/src/shell/spaces.js';

test('only the four corners of the screen are hot', () => {
  assert.equal(cornerAt(0, 0, 1400, 800), 'cornerTopLeft');
  assert.equal(cornerAt(1399, 0, 1400, 800), 'cornerTopRight');
  assert.equal(cornerAt(0, 799, 1400, 800), 'cornerBottomLeft');
  assert.equal(cornerAt(1399, 799, 1400, 800), 'cornerBottomRight');
  assert.equal(cornerAt(0, 400, 1400, 800), null);
  assert.equal(cornerAt(700, 0, 1400, 800), null);
});

test('a full screen window gets a space next to the current one', () => {
  const second = row.addSpace();
  const full = row.addSpace('notes');
  assert.deepEqual(
    row.spaces.map((space) => space.id),
    [1, full, second],
  );
  assert.equal(row.isDesktop(full), false);
  assert.equal(row.spaceName(row.spaces[2], String), 'Desktop 2');
  row.nameSpace(second, '  Work ');
  assert.equal(row.spaceName(row.spaces[2], String), 'Work');
  row.nameSpace(second, ' ');
  assert.equal(row.spaceName(row.spaces[2], String), 'Desktop 2');

  row.enterSpace(second);
  assert.equal(row.removeSpace(second), 1, 'the desktop before it takes over');
  assert.equal(row.currentSpace(), 1);
  row.removeSpace(full);
  assert.equal(row.removeSpace(1), null, 'the last desktop stays');
});
