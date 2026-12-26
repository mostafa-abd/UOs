import assert from 'node:assert/strict';
import test from 'node:test';
import { onTop, placeOf, SMALLEST, withBack, withNew } from '../shell/src/data/stickies.js';

const area = { width: 1280, height: 800, top: 30 };

test('a sticky note can always be taken, also on a smaller screen', () => {
  assert.deepEqual(placeOf({ x: 100, y: 100, w: 230, h: 200 }, area), {
    ...{ x: 100, y: 100, w: 230, h: 200 },
  });
  const far = placeOf({ x: 3000, y: 2000, w: 230, h: 200 }, area);
  assert.ok(far.x < area.width - 40 && far.y < area.height - 40);
  const out = placeOf({ x: -900, y: -50, w: 230, h: 200 }, area);
  assert.ok(out.x + out.w > 40 && out.y === area.top);
  assert.deepEqual(
    [placeOf({ x: 0, y: 30, w: 5, h: 5 }, area)].map(({ w, h }) => [w, h]),
    [SMALLEST],
  );
  assert.ok(placeOf({ x: 0, y: 0, w: 900, h: 900 }, { width: 400, height: 500, top: 30 }).w <= 400);
});

test('new ones do not hide each other and take the last color', () => {
  let notes = [];
  for (let i = 0; i < 4; i++) ({ notes } = withNew(notes, area));
  assert.equal(new Set(notes.map(({ x, y }) => `${x},${y}`)).size, 4);
  assert.deepEqual(
    notes.map(({ id }) => id),
    [1, 2, 3, 4],
  );
  const { note } = withNew([{ id: 7, x: 0, y: 0, color: 'pink', text: '' }], area, [300, 200]);
  assert.deepEqual([note.id, note.x, note.y, note.color], [8, 300, 200, 'pink']);
});

test('the one that is touched comes to the top', () => {
  const notes = [{ id: 1 }, { id: 2 }, { id: 3 }];
  assert.deepEqual(
    onTop(notes, 1).map(({ id }) => id),
    [2, 3, 1],
  );
  assert.equal(onTop(notes, 3), notes);
  assert.equal(onTop(notes, 9), notes);
});

test('a deleted note comes back, also when a newer one has its number', () => {
  const [one, two] = [{ id: 1 }, { id: 2, text: 'milk' }];
  assert.deepEqual(withBack([one], two), [one, two]);
  assert.deepEqual(withBack([one, { id: 2, text: '' }], two).at(-1), { id: 3, text: 'milk' });
});
