import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import { describeBase, describeWayBack, isBaseShown, warningsOf } from '../shell/src/data/base.js';
import { describeEvent } from '../shell/src/data/updates.js';

prefs.region = 'US';

const state = (more) => ({ now: 13, next: 14, offered: true, ...more });
const ready = { base: 'forky', count: 1812, bytes: 1.4e9, size: 6.2e9, foreign: [], gone: [] };
const noon = Date.UTC(2027, 7, 10, 12) / 1000;

test('a new base is only shown when there is one', () => {
  assert.equal(isBaseShown(null), false);
  assert.equal(isBaseShown({ now: 13, next: 14, offered: false }), false);
  // The way back is told beside the older versions.
  assert.equal(isBaseShown({ now: 14, next: 15, offered: false, back: {} }), false);
  assert.ok(isBaseShown(state()));
  assert.ok(isBaseShown(state({ offered: false, waiting: true })));
});

test('each step says what happens and what can be done', () => {
  const first = describeBase(state());
  assert.match(first.text, /Debian 14/);
  assert.deepEqual(first.actions, ['load']);
  const loading = describeBase(state({ running: true, step: 'load' }));
  assert.match(loading.detail, /continue working/);
  assert.deepEqual(loading.actions, ['cancel']);
  assert.match(describeBase(state({ ready })).detail, /1812 parts/);
  assert.deepEqual(describeBase(state({ ready })).actions, ['cancel', 'start']);
  assert.deepEqual(describeBase(state({ ready, waiting: true })).actions, ['cancel', 'restart']);
});

test('a problem says that nothing was changed, and can be tried again', () => {
  const error = 'Connect the computer to power first';
  const failed = describeBase(state({ error }));
  assert.equal(failed.detail, `${error}. Nothing was changed.`);
  assert.deepEqual(failed.actions, ['load']);
  // What is downloaded is still good.
  assert.ok(describeBase(state({ error, ready })).actions.includes('start'));
  const back = describeBase(state({ failed: { base: 'forky', time: noon } }));
  assert.match(back.detail, /None of your data is lost/);
  assert.match(back.detail, /August 10/);
});

test('programs that go or come from elsewhere are named before the yes', () => {
  assert.deepEqual(warningsOf(state()), []);
  const all = warningsOf(
    state({ ready: { ...ready, gone: ['gimp'], foreign: ['code.example.com'] } }),
  );
  assert.equal(all.length, 3);
  assert.match(all[0], /6\.2 GB/);
  assert.match(all[1], /removed: gimp\./);
  assert.match(all[2], /code\.example\.com/);
});

test('the way back has a date', () => {
  assert.equal(describeWayBack(state()), '');
  assert.match(
    describeWayBack(state({ back: { from: 13, until: noon } })),
    /Debian 13 until August 10/,
  );
  assert.match(describeEvent({ time: noon, what: 'base', base: 14 }).text, /upgraded to Debian 14/);
});
