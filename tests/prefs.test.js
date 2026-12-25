import assert from 'node:assert/strict';
import { test } from 'node:test';

/** Loads the preferences as if the page had this address on a computer with this many cores. */
async function reduceGlassWith(search, cores) {
  Object.defineProperty(globalThis, 'location', { value: { search }, configurable: true });
  Object.defineProperty(globalThis, 'navigator', {
    value: { hardwareConcurrency: cores },
    configurable: true,
  });
  const { defaults } = await import(`../shell/src/core/prefs.js?${cores}${search.slice(1)}`);
  return defaults.reduceGlass;
}

test('the glass is reduced only when two cores have to draw everything', async () => {
  assert.equal(await reduceGlassWith('?graphics=software', 2), true);
  assert.equal(await reduceGlassWith('?graphics=software', 4), false);
  assert.equal(await reduceGlassWith('?graphics=hardware', 2), false);
  assert.equal(await reduceGlassWith('', 2), false);
});

test('a reset puts back the settings and keeps what the user wrote', async () => {
  const store = new Map();
  let reloads = 0;
  Object.defineProperty(globalThis, 'localStorage', {
    value: {
      getItem: (key) => store.get(key) ?? null,
      setItem: (key, text) => store.set(key, text),
    },
    configurable: true,
  });
  Object.defineProperty(globalThis, 'location', {
    value: { search: '', reload: () => (reloads += 1) },
    configurable: true,
  });
  const first = await import('../shell/src/core/prefs.js?reset-1');
  first.setPref('notes', [{ id: 7, text: 'Keep me' }]);
  first.setPref('events', [{ title: 'Exam' }]);
  first.setPref('installed', ['wa']);
  first.setPref('theme', 'dark');
  first.setPref('dockSize', 80);
  first.resetPrefs();
  assert.equal(reloads, 1);
  const { prefs, defaults } = await import('../shell/src/core/prefs.js?reset-2');
  assert.deepEqual(prefs.notes, [{ id: 7, text: 'Keep me' }]);
  assert.deepEqual(prefs.events, [{ title: 'Exam' }]);
  assert.deepEqual(prefs.installed, ['wa']);
  assert.equal(prefs.theme, defaults.theme);
  assert.equal(prefs.dockSize, defaults.dockSize);
});

test('a change that cannot be saved is told once', async () => {
  let full = true;
  Object.defineProperty(globalThis, 'localStorage', {
    value: {
      getItem: () => null,
      setItem() {
        if (full) throw new Error('QuotaExceededError');
      },
    },
    configurable: true,
  });
  const { setPref, onSaveFailure } = await import('../shell/src/core/prefs.js?full');
  let told = 0;
  onSaveFailure(() => (told += 1));
  const pause = () => new Promise((resolve) => setTimeout(resolve, 5));
  setPref('dockSize', 60);
  setPref('dockSize', 61);
  await pause();
  assert.equal(told, 1);
  full = false;
  setPref('dockSize', 62);
  full = true;
  setPref('dockSize', 63);
  await pause();
  assert.equal(told, 2);
});

test('on the system the files are the second home', async (t) => {
  const store = new Map();
  const asked = [];
  const file = (data, number) => ({ format: 1, number, data });
  globalThis.host = {
    system: true,
    takeSaved: () => ({
      notes: file({ notes: [{ id: 2, text: 'From the file' }] }, 7),
      settings: file({ theme: 'dark', dockSize: 70 }, 3),
    }),
    call: async (...request) => void asked.push(request),
    on() {},
  };
  t.after(() => delete globalThis.host);
  Object.defineProperty(globalThis, 'localStorage', {
    value: {
      getItem: (key) => store.get(key) ?? null,
      setItem: (key, text) => store.set(key, text),
    },
    configurable: true,
  });
  // The profile of the browser is a new one.
  const { prefs, setPref, saveNow } = await import('../shell/src/core/prefs.js?files');
  assert.equal(prefs.theme, 'dark');
  assert.equal(prefs.notes[0].text, 'From the file');
  assert.equal(JSON.parse(store.get('universal-os')).dockSize, 70);
  setPref('notes', []);
  await saveNow();
  const [, part, text] = asked.find(([name]) => name === 'saved.write');
  assert.equal(part, 'notes');
  assert.deepEqual(JSON.parse(text), { format: 1, number: 8, data: { notes: [] } });
  assert.equal(JSON.parse(store.get('universal-os')).saved.numbers.notes, 8);
});
