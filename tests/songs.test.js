/** The library of Music with a bridge that this test pretends to be. */
import assert from 'node:assert/strict';
import { test } from 'node:test';

const stored = {};
globalThis.localStorage = {
  getItem: (key) => stored[key] ?? null,
  setItem: (key, value) => (stored[key] = value),
};
const listeners = {};
const files = ['a', 'b', 'c'].map((name) => ({
  path: `Music/${name}.mp3`,
  bytes: 9,
  created: 1,
  tags: null,
}));
const asked = [];
globalThis.host = {
  system: true,
  on: (event, listener) => (listeners[event] = listener),
  call: async (name, ...args) => {
    asked.push([name, ...args]);
    if (name === 'songs.all') return files;
    // Two at a time, and the last one is gone by now.
    if (name === 'songs.read')
      return Object.fromEntries(
        args[0].slice(0, 2).map((path) => {
          const file = files.find((one) => one.path === path);
          return [
            path,
            path.endsWith('c.mp3') ? null : { ...file, tags: { title: path, seconds: 100 } },
          ];
        }),
      );
    return null;
  },
};

test('the library is read in steps, and plays are counted', async () => {
  const { library, needSongs, readSongs, songAt } = await import('../shell/src/data/songs.js');
  const { prefs } = await import('../shell/src/core/prefs.js');
  await needSongs();
  assert.equal(library.left, 3);
  await readSongs(() => false);
  assert.equal(library.left, 3, 'nothing is read while nobody looks');
  await readSongs(() => true);
  assert.equal(library.left, 0);
  assert.equal(songAt('Music/a.mp3').name, 'Music/a.mp3');
  const reads = asked.filter(([name]) => name === 'songs.read');
  assert.deepEqual(
    reads.map(([, paths, isEnd]) => [paths.length, isEnd]),
    [
      [3, true],
      [1, true],
    ],
  );
  const playing = {
    open: true,
    kind: 'music',
    name: 'Music/a.mp3',
    paused: false,
    duration: 100,
    speed: 1,
  };
  listeners.player({ ...playing, position: 99 });
  listeners.player({ ...playing, name: 'Music/b.mp3', position: 0 });
  listeners.player({ open: false });
  assert.deepEqual(Object.keys(prefs.songMarks), ['Music/a.mp3'], 'b was left at once');
});
