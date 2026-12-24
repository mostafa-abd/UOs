/** The page beside the player. The player itself is in player/, and its tests in player/tests. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const listeners = {};
const calls = [];
const answers = { about: { memoryKb: 7_900_000 }, 'apps.list': [] };
globalThis.host = {
  system: true,
  on: (event, listener) => (listeners[event] = listener),
  call: async (...asked) => (calls.push(asked), answers[asked[0]] ?? null),
};
const data = await import('../shell/src/data/player.js');
const { playerMenus } = await import('../shell/src/shell/player-menus.js');
const { endApp, endsMore, isReal, openApp } = await import('../shell/src/data/real-apps.js');
const { appOf } = await import('../shell/src/data/activity.js');
const { idOfWindow } = await import('../shell/src/data/window-owner.js');

const song = {
  open: true,
  kind: 'music',
  name: 'Music/A/One.mp3',
  title: '',
  paused: false,
  position: 10,
  duration: 60,
  speed: 1,
};

test('our player comes before the other apps', () => {
  assert.equal(data.whatPlays(), null);
  listeners.playing({ app: 'chromium', title: 'A talk', paused: false });
  assert.deepEqual(data.whatPlays(), { title: 'A talk', playing: true, kind: 'other' });
  listeners.player(song);
  assert.deepEqual(data.whatPlays(), { title: 'One', playing: true, kind: 'music' });
  listeners.player({ ...song, title: 'The One', paused: true });
  assert.deepEqual(data.whatPlays(), { title: 'The One', playing: false, kind: 'music' });
  listeners.player({ open: false, window: true });
  assert.equal(data.whatPlays().kind, 'other');
  listeners.playing(null);
  assert.equal(data.whatPlays(), null);
});

test('the time goes on between two messages of the player', () => {
  listeners.player(song);
  const now = performance.now();
  assert.ok(Math.abs(data.position(now + 5000) - 15) < 0.1);
  assert.equal(data.position(now + 500_000), 60, 'not beyond the end');
  listeners.player({ ...song, speed: 2 });
  assert.ok(Math.abs(data.position(performance.now() + 5000) - 20) < 0.1);
  listeners.player({ ...song, paused: true });
  assert.equal(data.position(performance.now() + 5000), 10);
  listeners.player(null);
  assert.equal(data.position(), 0);
});

test('the player is an app of its own', async () => {
  assert.ok(isReal('player'));
  await openApp('player');
  assert.deepEqual(calls.at(-1), ['apps.launch', 'player']);
  await endApp('player');
  assert.deepEqual(calls.at(-1), ['apps.end', 'player']);
  assert.match(endsMore('player'), /Music/);
  assert.equal(idOfWindow({ app: 'universal-os-player' }), 'player');
  assert.equal(appOf('player'), 'player');
});

test('each row of its menus is an action that it knows', () => {
  const file = (name) => readFileSync(new URL(`../player/${name}`, import.meta.url), 'utf8');
  const lua = file('actions.lua') + file('main.lua');
  const known = new Set([...lua.matchAll(/^add\('([a-z0-9-]+)'/gm)].map(([, id]) => id));
  const rows = Object.values(playerMenus()).join('');
  const used = [...rows.matchAll(/data-value="([^"]+)"/g)].map(([, id]) => id);
  assert.ok(used.length > 30);
  for (const id of used) assert.ok(known.has(id), id);
});
