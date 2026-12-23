import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  appOf,
  arrange,
  compare,
  groupName,
  groupsOf,
  isFixed,
  sampleLook,
} from '../shell/src/data/activity.js';

const look = (more) => ({
  at: 1000,
  busy: 100,
  time: 1000,
  memory: 4000,
  free: 1000,
  swap: 2000,
  swapFree: 1500,
  squeezed: 100,
  read: 0,
  written: 0,
  come: 500,
  gone: 0,
  processes: [],
  ...more,
});
const process = (id, start, time, group = 'other') => ({
  id,
  start,
  time,
  group,
  name: `p${id}`,
  memory: 10,
});

test('use of the processor is what happened between two looks', () => {
  const before = look({ processes: [process(1, 5, 50), process(2, 6, 10)] });
  const now = look({
    at: 3000,
    busy: 300,
    time: 1800,
    come: 2500,
    processes: [process(1, 5, 250), process(2, 9, 40)],
  });
  const seen = compare(before, now);
  assert.equal(seen.cpu, 25);
  assert.equal(seen.come, 1000);
  assert.equal(seen.memory, 3000);
  assert.equal(seen.swap, 500);
  // The number 2 is another process now, so its older time does not count.
  assert.deepEqual(
    seen.processes.map((one) => one.cpu),
    [25, 5],
  );
});

test('the first look has no use of the processor and says so', () => {
  const seen = compare(null, look({ processes: [process(1, 5, 50)] }));
  assert.deepEqual([seen.cpu, seen.read, seen.processes[0].cpu], [null, null, null]);
  assert.equal(groupsOf(seen.processes)[0].cpu, null);
  // The same moment twice, or a counter that began again, gives no nonsense.
  const again = compare(look(), look({ at: 2000, come: 0 }));
  assert.deepEqual([again.cpu, again.come], [0, 0]);
});

test('processes of one app are one row', () => {
  const rows = groupsOf([
    { group: 'browser', cpu: 1, memory: 5 },
    { group: 'browser', cpu: 2, memory: 6 },
    { group: 'system', cpu: 0, memory: 7 },
  ]);
  assert.deepEqual(
    rows.map(({ name, count, cpu, memory }) => [name, count, cpu, memory]),
    [
      ['Browser', 2, 3, 11],
      ['System', 1, 0, 7],
    ],
  );
});

test('groups know their app', () => {
  assert.equal(appOf('flatpak:org.gimp.GIMP'), 'gimp');
  assert.equal(appOf('flatpak:org.x.Unknown'), 'linux-org.x.Unknown');
  assert.equal(appOf('wine:npp'), 'win-npp');
  assert.equal(appOf('other'), null);
  assert.equal(groupName('flatpak:org.x.Unknown'), 'Unknown');
  assert.equal(groupName('wine:npp'), 'npp');
  assert.ok(isFixed('desktop') && isFixed('system') && !isFixed('other'));
});

test('rows are searched and sorted, and equal ones do not jump', () => {
  const rows = [
    { key: 'b', name: 'Beta', cpu: 1.01, memory: 5 },
    { key: 'a', name: 'alpha', cpu: 1.04, memory: 9 },
    { key: 'c', name: 'Gamma', cpu: 7, memory: 1, about: 'Browser' },
  ];
  const names = (how) =>
    arrange(rows, { wanted: '', up: false, ...how })
      .map((row) => row.key)
      .join('');
  assert.equal(names({ by: 'cpu' }), 'cab');
  assert.equal(names({ by: 'memory' }), 'abc');
  assert.equal(names({ by: 'name', up: true }), 'abc');
  assert.equal(names({ by: 'name', up: true, wanted: ' BROWS' }), 'c');
  assert.equal(names({ by: 'cpu', wanted: 'none' }), '');
});

test('the sample computer only counts up', () => {
  let last = sampleLook(1_800_000_000_000);
  for (let i = 1; i < 60; i++) {
    const now = sampleLook(1_800_000_000_000 + i * 2500);
    for (const key of ['busy', 'time', 'read', 'written', 'come', 'gone'])
      assert.ok(now[key] >= last[key], key);
    const seen = compare(last, now);
    assert.ok(seen.cpu > 0 && seen.cpu < 60);
    assert.ok(seen.processes.every(({ cpu }) => cpu >= 0));
    last = now;
  }
});
