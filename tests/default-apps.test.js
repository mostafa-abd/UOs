import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { endsOf, kinds, namesOf, parts } from '../shell/src/data/default-apps.js';

test('Settings shows every kind that the bridge knows, once', async () => {
  const rust = await readFile(new URL('../system/src/defaults.rs', import.meta.url), 'utf8');
  const list = rust.slice(rust.indexOf('static KINDS'), rust.indexOf('const TERMINAL'));
  const known = [...list.matchAll(/^ {4}\("([a-z]+)", &\[/gm)].map(([, id]) => id);
  const here = kinds.map(([id]) => id);
  assert.deepEqual([...known, 'terminal'].sort(), [...here].sort());
  assert.deepEqual(parts.flatMap(([, ids]) => ids).sort(), [...here].sort());
});

test('two apps with one name can be told apart', () => {
  const apps = [
    { id: 'vlc.desktop', name: 'VLC' },
    { id: 'org.videolan.VLC.desktop', name: 'VLC' },
    { id: 'universal-os-player.desktop', name: 'Player' },
  ];
  assert.deepEqual(namesOf(apps), ['VLC (vlc)', 'VLC (org.videolan.VLC)', 'Player']);
});

test('not every end of a name is shown', () => {
  assert.equal(endsOf(['jpg', 'jpeg']), '.jpg, .jpeg');
  assert.equal(endsOf(['a', 'b', 'c'], 2), '.a, .b…');
  assert.equal(endsOf([]), '');
});
