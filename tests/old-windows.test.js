import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  comparedText,
  percentOf,
  requestOf,
  sampleOld,
  whyNot,
} from '../shell/src/data/old-windows.js';

const good = { files: 1200, compared: 1200, changed: 0, problems: [], stopped: false, at: 1 };

test('Windows can only be removed when nothing is open and every file was compared', () => {
  assert.equal(whyNot({ ...sampleOld, ready: true, compare: good }), '');
  assert.match(whyNot(sampleOld), /compared first/);
  assert.match(whyNot({ ...sampleOld, moved: false, compare: good }), /not in place yet/);
  assert.match(whyNot({ ...sampleOld, compare: { running: true } }), /still being compared/);
  assert.match(whyNot({ ...sampleOld, compare: { ...good, problems: ['x'] } }), /different there/);
  // The removal had begun, so there is nothing left to wait for.
  assert.equal(whyNot({ state: 'erasing' }), '');
});

test('a comparison says how far it came', () => {
  assert.equal(comparedText(good), '1,200 of 1,200 files were compared and are correct');
  assert.match(comparedText({ ...good, compared: 7, stopped: true }), /stopped after 7 of 1,200/);
  assert.equal(comparedText({ error: 'The drive is gone', stopped: false }), 'The drive is gone');
  for (const nothing of [null, undefined, {}, { running: true, done: 1, all: 2 }])
    assert.equal(comparedText(nothing), '');
  assert.deepEqual(
    [{ done: 1, all: 3 }, {}, undefined, { done: 5, all: 5 }].map(percentOf),
    [33, 0, 0, 100],
  );
});

test('the request names the partition that the page has shown', () => {
  assert.deepEqual(requestOf(sampleOld, 'secret'), {
    part: 'sample',
    serial: '01D7AAAAAABBCCDD',
    size: 86e9,
    password: 'secret',
  });
});
