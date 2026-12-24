import assert from 'node:assert/strict';
import { test } from 'node:test';

globalThis.localStorage = { getItem: () => null, setItem() {} };
const { prefs } = await import('../shell/src/core/prefs.js');
const { allApps, kindOf, kindsOf, search, step, storesFor } =
  await import('../shell/src/data/launcher.js');
const { appName } = await import('../shell/src/data/apps.js');

test('every app is there once, by name', () => {
  prefs.installed = ['vlc', 'wa', 'vlc', 'files', 'gone'];
  const apps = allApps();
  assert.equal(new Set(apps).size, apps.length);
  assert.ok(apps.includes('vlc') && apps.includes('settings'));
  assert.ok(!apps.includes('gone') && !apps.includes('apps'));
  const names = apps.map(appName);
  assert.deepEqual(
    names,
    names.toSorted((a, b) => a.localeCompare(b)),
  );
});

test('only kinds that have apps are offered', () => {
  prefs.installed = [];
  assert.deepEqual(kindsOf(allApps()), []);
  prefs.installed = ['wa', 'vlc'];
  assert.deepEqual(
    kindsOf(allApps()).map(([, name]) => name),
    ['All', 'Built-in', 'Linux', 'Web'],
  );
  assert.deepEqual(search(allApps(), 'web', ''), ['wa']);
  assert.ok(search(allApps(), 'system', '').every((id) => kindOf(id) === 'system'));
  assert.deepEqual(search(allApps(), 'all', 'vlc'), ['vlc', 'player']);
});

test('a store is offered until its own app is installed', () => {
  prefs.installed = [];
  const all = storesFor('all', '');
  assert.equal(new Set(all.map(({ glyph }) => glyph)).size, all.length);
  assert.ok(all.some(({ id }) => id === 'android'));
  assert.deepEqual(
    storesFor('linux', '').map(({ id }) => id),
    ['linux'],
  );
  prefs.installed = ['play'];
  assert.ok(!storesFor('all', '').some(({ id }) => id === 'android'));
  assert.deepEqual(storesFor('all', 'zzz'), []);
});

test('arrow keys go through the rows, over the gap between two parts and back to the field', () => {
  // Three rows of 4, 2 and, in another part, 3 tiles that stand a little differently.
  const row = (y, xs) => xs.map((x) => ({ x, y }));
  const places = [
    ...row(0, [50, 150, 250, 350]),
    ...row(101, [50, 150]),
    ...row(240, [60, 160, 260]),
  ];
  assert.equal(step(places, -1, 'ArrowDown'), 0);
  assert.equal(step(places, -1, 'ArrowRight'), -1);
  assert.equal(step(places, 1, 'ArrowDown'), 5);
  assert.equal(step(places, 3, 'ArrowDown'), 5);
  assert.equal(step(places, 5, 'ArrowDown'), 7);
  assert.equal(step(places, 8, 'ArrowDown'), 8);
  assert.equal(step(places, 6, 'ArrowUp'), 4);
  assert.equal(step(places, 2, 'ArrowUp'), -1);
  assert.equal(step(places, 3, 'ArrowRight'), 4);
  assert.equal(step(places, 0, 'ArrowLeft'), 0);
  assert.equal(step(places, 4, 'End'), 8);
  assert.equal(step(places, 8, 'Home'), 0);
  assert.equal(step([], -1, 'ArrowDown'), -1);
});
