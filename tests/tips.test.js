import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { settingsPanes } from '../shell/src/data/settings-panes.js';
import { findShortcut } from '../shell/src/data/shortcuts.js';
import { systemApps } from '../shell/src/data/system-apps.js';
import { allTips, findTips, isThere, partsOfTip, tipGroups } from '../shell/src/data/tips.js';

const read = (folder) =>
  readdirSync(new URL(`../shell/src/${folder}/`, import.meta.url))
    .filter((name) => name.endsWith('.js'))
    .map((name) => readFileSync(new URL(`../shell/src/${folder}/${name}`, import.meta.url), 'utf8'))
    .join('\n');
const code = read('apps') + read('shell');
const hasAction = (name) =>
  [`'${name}'`, `${name}`].some((sign) =>
    new RegExp(`^\\s*${sign.replaceAll('-', '\\-')}(?::|\\(|,)`, 'm').test(code),
  );
const shown = allTips.filter((tip) => isThere(tip, hasAction));

test('every tip leads to something that is there', () => {
  assert.equal(new Set(allTips.map(({ id }) => id)).size, allTips.length);
  for (const { id, group, go, how } of shown) {
    assert.ok(tipGroups[group], id);
    const [label, action, value] = go;
    assert.ok(label && hasAction(action), `${id}: ${action}`);
    if (action === 'settings:open')
      assert.ok(
        settingsPanes.some((pane) => pane.id === value),
        `${id}: ${value}`,
      );
    if (action === 'window:open') assert.ok(systemApps[value], `${id}: ${value}`);
    for (const [i, sign] of partsOfTip(how).entries())
      if (i % 2 && sign.startsWith('key:'))
        assert.ok(findShortcut(sign.slice(4))?.keys.length, `${id}: ${sign}`);
  }
});

test('what is not in this version is not promised', () => {
  assert.equal(isThere({ needs: 'key:never-made' }), false);
  assert.equal(isThere({ needs: 'pane:never-made' }), false);
  assert.equal(isThere({ needs: 'app:never-made' }), false);
  assert.equal(isThere({ needs: 'action:files:never' }, hasAction), false);
  assert.equal(isThere({ needs: 'app:maps' }), true);
  assert.equal(isThere({ needs: '' }), true);
});

test('words of Windows and of a Mac find the way here', () => {
  const first = (query) => findTips(shown, query)[0]?.id;
  assert.equal(first('snipping'), 'shot');
  assert.equal(first('recycle bin'), 'back');
  assert.equal(first('Spotlight'), 'find');
  assert.equal(first('task manager'), 'stuck');
  assert.equal(first('notepad'), 'text');
  assert.equal(first('new folder'), 'new-folder');
  assert.equal(first('xyzzy'), undefined);
});
