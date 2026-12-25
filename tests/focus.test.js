import assert from 'node:assert/strict';
import test from 'node:test';
import { defaults } from '../shell/src/core/prefs.js';
import { endOfTime, focusNow, isAllowed, lengths, modesOf } from '../shell/src/data/focus-modes.js';
import { wayOf } from '../shell/src/shell/notice-rules.js';

const prefs = (changes) => ({ ...defaults, ...changes });
// 25 December 2026 is a Friday.
const at = (day, hour, minute = 0) => new Date(2026, 11, day, hour, minute);
const modeOf = (id, changes = {}) => modesOf(changes).find((mode) => mode.id === id);

test('nothing is quiet before the user wants it', () => {
  assert.equal(focusNow(prefs({}), {}, at(25, 10)), null);
  assert.equal(focusNow(prefs({}), { full: true }, at(25, 10)), null);
});

test('a mode that was chosen ends at its time', () => {
  const until = at(25, 11).getTime();
  const chosen = prefs({ focus: true, focusMode: 'work', focusUntil: until });
  assert.equal(focusNow(chosen, {}, at(25, 10)).mode.name, 'Work');
  assert.equal(focusNow(chosen, {}, at(25, 11)), null);
  // The switch of an older version knew nothing of modes.
  const old = focusNow(prefs({ focus: true }), {}, at(25, 10));
  assert.deepEqual([old.mode.id, old.until], ['dnd', null]);
  // A mode that is gone since then.
  assert.equal(focusNow(prefs({ focus: true, focusMode: 'x' }), {}, at(25, 10)).mode.id, 'dnd');
});

test('times go over midnight and know their days', () => {
  const sleep = modeOf('sleep', { sleep: { timed: true, days: [5] } });
  const end = at(26, 7).getTime();
  assert.equal(endOfTime(sleep, at(25, 22, 29)), null);
  assert.equal(endOfTime(sleep, at(25, 23)), end);
  assert.equal(endOfTime(sleep, at(26, 6, 59)), end);
  assert.equal(endOfTime(sleep, at(26, 7)), null);
  assert.equal(endOfTime(sleep, at(26, 23)), null, 'Saturday is not one of its days');
  assert.equal(endOfTime(sleep, at(25, 3)), null, 'nor was Thursday');
});

test('turned off by hand it waits for its next time', () => {
  const changes = { work: { timed: true } };
  const now = focusNow(prefs({ focusModes: changes }), {}, at(25, 10));
  assert.deepEqual([now.mode.id, now.why, now.until], ['work', 'time', at(25, 17).getTime()]);
  const skipped = prefs({ focusModes: changes, focusSkipped: now.until });
  assert.equal(focusNow(skipped, {}, at(25, 10)), null);
  assert.equal(focusNow(skipped, {}, at(28, 10)).mode.id, 'work');
});

test('shared screens are quiet by themselves', () => {
  assert.equal(focusNow(prefs({}), { sharing: true }, at(25, 10)).why, 'sharing');
  const off = prefs({ focusAuto: { sharing: false, full: true } });
  assert.equal(focusNow(off, { sharing: true }, at(25, 10)), null);
  assert.equal(focusNow(off, { sharing: true, full: true }, at(25, 10)).why, 'full');
});

test('some apps and people get through', () => {
  const mode = modeOf('work', { work: { apps: ['mail'], people: ['Mona'] } });
  assert.ok(isAllowed({ key: 'mail', title: 'Offer' }, mode));
  assert.ok(isAllowed({ key: 'chat', title: 'mona: hello' }, mode));
  assert.ok(!isAllowed({ key: 'chat', title: 'Ali', urgent: true }, mode));
  assert.ok(isAllowed({ key: 'chat', urgent: true }, { ...mode, urgent: true }));
  const way = (notice) => wayOf(notice, { prefs: prefs({}), isLocked: false, focus: mode });
  assert.equal(way({ key: 'mail' }), 'banner');
  assert.equal(way({ key: 'chat' }), 'keep');
});

test('own modes come after the first ones', () => {
  const modes = modesOf({ own1: { name: 'Reading' } });
  assert.deepEqual(
    modes.map(({ name }) => name),
    ['Do Not Disturb', 'Work', 'Sleep', 'Reading'],
  );
  assert.ok(modes[3].isOwn);
});

test('the lengths fit the time of the day', () => {
  const names = (now) => lengths(now).map(([name]) => name);
  assert.deepEqual(names(at(25, 10)), [
    'For 1 Hour',
    'Until This Evening',
    'Until Tomorrow Morning',
  ]);
  assert.deepEqual(names(at(25, 20)), ['For 1 Hour', 'Until Tomorrow Morning']);
  assert.equal(lengths(at(25, 20)).at(-1)[1], at(26, 8).getTime());
  assert.equal(lengths(at(25, 2)).at(-1)[1], at(25, 8).getTime());
});
