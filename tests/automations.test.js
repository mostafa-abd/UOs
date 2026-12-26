import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  change,
  dueAt,
  firstOnes,
  kinds,
  make,
  movedStep,
  needsFiles,
  newStep,
  nextMoment,
  pageOf,
  problemOf,
  renamed,
  startedBy,
  startsAlone,
  withValue,
} from '../shell/src/data/automations.js';

const has = { app: (id) => id === 'notes', list: (id) => id === 1, focus: (id) => id === 'work' };

test('automations are made, renamed and changed', () => {
  const first = make([], { name: '  Good   night ', steps: [newStep('wait')] });
  assert.deepEqual([first.id, first.name, first.when.on], [1, 'Good night', 'hand']);
  const second = make([first]);
  assert.deepEqual([second.id, second.name, second.steps], [2, 'New Automation', []]);
  assert.equal(renamed([first], '1', ' ')[0].name, 'Good night');
  assert.equal(change([first, second], 2, () => ({ look: 'sun' }))[1].look, 'sun');
});

test('steps keep to what they can be', () => {
  assert.equal(withValue(newStep('volume'), 'value', '250').value, 100);
  assert.equal(withValue(newStep('volume'), 'value', '0').value, 0);
  assert.equal(withValue(newStep('wait'), 'seconds', 'x').seconds, 1);
  assert.equal(withValue(newStep('wifi'), 'on', 'true').on, true);
  assert.equal(withValue(newStep('wifi'), 'on', 'false').on, false);
  const step = newStep('say');
  assert.equal(withValue(step, 'do', 'app'), step, 'its kind is no value');
  assert.equal(withValue(step, 'constructor', 'x'), step);
  assert.ok(Object.keys(kinds).every((kind) => kinds[kind].name && kinds[kind].icon));
  assert.ok(!Object.keys(kinds).some((kind) => /command|run|shell/i.test(kind)));
  assert.deepEqual(movedStep(['a', 'b', 'c'], 0, 2), ['b', 'a', 'c']);
  assert.deepEqual(movedStep(['a', 'b', 'c'], 2, 0), ['c', 'a', 'b']);
  assert.deepEqual(movedStep(['a', 'b', 'c'], 0, 3), ['b', 'c', 'a']);
});

test('a step says what it misses', () => {
  const problem = (kind, values) => problemOf({ ...newStep(kind), ...values }, has);
  assert.equal(problem('app', { target: 'notes' }), '');
  assert.match(problem('app', { target: 'gone' }), /not installed/);
  assert.ok(problem('file') && problem('web') && problem('playlist') && problem('say'));
  assert.equal(problem('file', { target: '' }), '', 'the home folder');
  assert.equal(problem('focus', { mode: 'off' }), '');
  assert.match(problem('focus', { mode: 'mine' }), /no longer exists/);
  assert.match(problemOf({ do: 'later' }, has), /newer version/);
  assert.equal(pageOf('example.com'), 'https://example.com/');
  assert.equal(pageOf('javascript:alert(1)'), null);
  assert.equal(pageOf('file:///etc/passwd'), null);
});

test('times come on their days, once', () => {
  const at = (day, hours, minutes) => new Date(2027, 2, day, hours, minutes).getTime();
  // 1 March 2027 is a Monday.
  const when = { on: 'time', time: '08:30', days: [1, 3] };
  assert.equal(nextMoment(when, at(1, 8, 0)), at(1, 8, 30));
  assert.equal(nextMoment(when, at(1, 8, 30)), at(3, 8, 30));
  assert.equal(nextMoment(when, at(4, 0, 0)), at(8, 8, 30));
  assert.equal(nextMoment({ ...when, days: [] }, at(1, 8, 0)), null);
  assert.equal(nextMoment({ on: 'login' }, 0), null);
  const list = [make([], { when })];
  assert.equal(dueAt(list, at(1, 8, 29), at(1, 8, 30)).length, 1);
  assert.equal(dueAt(list, at(1, 8, 30), at(1, 8, 31)).length, 0, 'not a second time');
  assert.equal(dueAt(list, at(1, 6, 0), at(1, 8, 35)).length, 1, 'a little late after sleep');
  assert.equal(dueAt(list, at(1, 6, 0), at(1, 12, 0)).length, 0, 'but not hours later');
});

test('things that happen start what waits for them', () => {
  const on = (when, steps = []) => make([], { when, steps });
  const none = { displays: null, network: null, charge: null, isEmptying: false };
  const now = { displays: 1, network: '', charge: 50, isEmptying: true };
  const started = (one, before, after) =>
    startedBy([one], { ...now, ...before }, { ...now, ...after }).length;
  const display = on({ on: 'display' });
  assert.equal(started(display, {}, { displays: 2 }), 1);
  assert.equal(started(display, { displays: 2 }, {}), 0, 'one that goes is none that comes');
  assert.equal(startedBy([display], none, { ...now, displays: 2 }).length, 0, 'at the start');
  assert.equal(started(on({ on: 'network', name: '' }), {}, { network: 'Cafe' }), 1);
  assert.equal(started(on({ on: 'network', name: 'Home' }), {}, { network: 'Cafe' }), 0);
  assert.equal(started(on({ on: 'network' }), { network: 'Cafe' }, { network: 'Cafe' }), 0);
  const battery = on({ on: 'battery', charge: 20 });
  assert.equal(started(battery, { charge: 21 }, { charge: 20 }), 1);
  assert.equal(started(battery, { charge: 20 }, { charge: 19 }), 0, 'once until it is charged');
  assert.equal(started(battery, { charge: 15, isEmptying: false }, { charge: 15 }), 1);
  assert.equal(started(battery, { charge: 21 }, { charge: 20, isEmptying: false }), 0);
  const files = on({ on: 'display' }, [newStep('pack')]);
  assert.ok(needsFiles(files) && startsAlone(files) === 'hand');
  assert.equal(started(files, {}, { displays: 2 }), 0, 'nobody is there to choose files');
});

test('the first ones only have steps that exist, with all of their values', () => {
  assert.deepEqual(
    firstOnes().map(({ id }) => id),
    [1, 2, 3, 4],
  );
  for (const one of firstOnes())
    for (const step of one.steps)
      assert.deepEqual(Object.keys(step), Object.keys(newStep(step.do)), one.name);
});
