import assert from 'node:assert/strict';
import { test } from 'node:test';
import { click, invert, keepOnly, nothing, only } from '../shell/src/data/selection.js';

const order = [1, 2, 3, 4, 5].map((id) => `documents/${id}`);
const at = (...ids) => ids.map((id) => `documents/${id}`);
const add = { add: true };
const range = { range: true };

test('one click chooses one item, and a key adds more', () => {
  let now = click(nothing, order[1], {}, order);
  assert.deepEqual(now, only(order[1]));
  now = click(now, order[3], add, order);
  assert.deepEqual([now.refs, now.lead], [at(2, 4), order[3]]);
  now = click(now, order[3], add, order);
  assert.deepEqual([now.refs, now.lead], [at(2), order[1]]);
  assert.equal(click(now, order[1], add, order), nothing);
  assert.deepEqual(click(now, order[0], {}, order), only(order[0]));
});

test('a row of items is counted from the same one until there is a new click', () => {
  let now = click(only(order[2]), order[4], range, order);
  assert.deepEqual(now.refs, at(3, 4, 5));
  now = click(now, order[0], range, order);
  assert.deepEqual([now.refs, now.lead, now.anchor], [at(1, 2, 3), order[0], order[2]]);
});

test('items of two folders are never chosen together', () => {
  for (const keys of [add, range])
    assert.deepEqual(click(only('home/9'), order[1], keys, order), only(order[1]));
});

test('what is gone is not chosen any more', () => {
  const now = click(only(order[0]), order[2], range, order);
  assert.equal(
    keepOnly(now, () => true),
    now,
  );
  assert.deepEqual(
    keepOnly(now, (ref) => ref !== order[2]),
    {
      refs: at(1, 2),
      lead: order[1],
      anchor: order[0],
    },
  );
  assert.deepEqual(
    keepOnly(now, () => false),
    nothing,
  );
});

test('inverting chooses everything else, and nothing after all', () => {
  const now = { refs: at(2, 4), lead: order[3], anchor: order[1] };
  assert.deepEqual(invert(now, order), { refs: at(1, 3, 5), lead: order[4], anchor: order[0] });
  assert.equal(invert({ refs: order, lead: order[0], anchor: order[0] }, order), nothing);
  assert.deepEqual(invert(nothing, order).refs, order);
});
