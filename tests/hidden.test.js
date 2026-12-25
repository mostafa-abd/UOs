import assert from 'node:assert/strict';
import { test } from 'node:test';

/** The answers of the bridge, which every test changes. */
const does = { status: () => null, 'vault.hidden': () => [] };
globalThis.host = {
  system: true,
  call: async (name, ...args) => does[name](...args),
  on: () => {},
};
const store = new Map();
globalThis.localStorage ??= {
  getItem: (key) => store.get(key) ?? null,
  setItem: (key, value) => store.set(key, value),
};
const { prefs } = await import('../shell/src/core/prefs.js');
const { canHideApp, findHidden, hiddenFolders, hideApp, isAppHidden, showApp } =
  await import('../shell/src/data/hidden.js');
const { allApps } = await import('../shell/src/data/launcher.js');

test('nothing is hidden after an update from a version without this', () => {
  assert.deepEqual(prefs.hiddenApps, []);
});

test('a hidden app is not in the list of apps, and comes back', () => {
  assert.ok(allApps().includes('notes'));
  hideApp('notes');
  hideApp('notes');
  assert.deepEqual(prefs.hiddenApps, ['notes']);
  assert.equal(isAppHidden('notes'), true);
  assert.equal(allApps().includes('notes'), false);
  showApp('notes');
  assert.ok(allApps().includes('notes'));
});

test('what shows an app again cannot be hidden', () => {
  for (const id of ['settings', 'files', 'apps', '']) {
    hideApp(id);
    assert.equal(canHideApp(id), false, id);
  }
  assert.deepEqual(prefs.hiddenApps, []);
});

test('hidden folders are looked for once, and again when something changed', async () => {
  let times = 0;
  does['vault.hidden'] = () => {
    times++;
    return [{ path: 'Documents/Old', name: 'Old' }];
  };
  assert.equal(await findHidden(), true);
  assert.equal(await findHidden(), false);
  assert.equal(times, 1);
  assert.equal(await findHidden(true), false);
  assert.equal(times, 2);
  // A search that fails does not say that nothing is hidden.
  does['vault.hidden'] = () => {
    throw new Error('Not now');
  };
  await findHidden(true);
  assert.deepEqual(hiddenFolders(), [{ path: 'Documents/Old', name: 'Old' }]);
});
