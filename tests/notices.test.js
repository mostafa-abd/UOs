import assert from 'node:assert/strict';
import { test } from 'node:test';
import { defaults } from '../shell/src/core/prefs.js';
import { ago, byApp, lookOf, secondsOf, wayOf } from '../shell/src/shell/notice-rules.js';

const prefs = (changes) => ({ ...defaults, ...changes });
const way = (notice, changes, isLocked = false) =>
  wayOf({ key: 'mail', ...notice }, { prefs: prefs(changes), isLocked });

test('the settings decide what happens with a message', () => {
  assert.equal(way({}), 'banner');
  assert.equal(way({}, { focus: true }), 'keep');
  assert.equal(way({}, { notices: false }), 'keep');
  assert.equal(way({}, {}, true), 'keep');
  assert.equal(way({}, { noticeApps: { mail: 'quiet' } }), 'keep');
  assert.equal(way({}, { noticeApps: { mail: 'off' } }), 'drop');
  assert.equal(way({}, { noticeApps: { other: 'off' } }), 'banner');
  // Only for the moment, so nothing is left of it.
  assert.equal(way({ passing: true }, { focus: true }), 'drop');
});

test('messages stay with their app, and the newest app is first', () => {
  const list = ['mail', 'chat', 'mail', 'clock'].map((key, id) => ({ id, key }));
  assert.deepEqual(
    byApp(list).map(([key, all]) => [key, all.map(({ id }) => id)]),
    [
      ['mail', [0, 2]],
      ['chat', [1]],
      ['clock', [3]],
    ],
  );
  assert.deepEqual(byApp([]), []);
});

test('urgent messages wait for the user', () => {
  assert.equal(secondsOf({ time: -1 }, prefs({ noticeSeconds: '8' })), 8);
  assert.equal(secondsOf({ time: -1 }, prefs({ noticeSeconds: '0' })), null);
  assert.equal(secondsOf({ urgent: true }, prefs()), null);
  assert.equal(secondsOf({ time: 0 }, prefs()), null);
});

test('the words of a banner can be read on every ground', () => {
  assert.equal(lookOf(prefs({ noticeLook: 'glass' }), true).dark, true);
  assert.equal(lookOf(prefs({ noticeLook: 'light' }), true).dark, false);
  assert.equal(lookOf(prefs({ noticeLook: 'own', noticeColor: '#ffd60a' }), true).dark, false);
  assert.equal(lookOf(prefs({ noticeLook: 'own', noticeColor: '#0a4fb4' }), false).dark, true);
  assert.deepEqual(
    lookOf(prefs({ noticeLook: 'own', noticeColor: 'url(x)' }), false).tint.length,
    3,
  );
  assert.equal(lookOf(prefs({ reduceGlass: true, noticeClear: 100 }), false).cover, 1);
  assert.ok(lookOf(prefs({ noticeClear: 100 }), false).cover < 0.3);
});

test('the age of a message is short', () => {
  const now = Date.now();
  assert.equal(ago(now - 5000, now), 'now');
  assert.equal(ago(now - 5 * 60_000, now), '5 min');
  assert.equal(ago(now - 3 * 3_600_000, now), '3 h');
  assert.equal(ago(now - 50 * 3_600_000, now), '2 d');
});
