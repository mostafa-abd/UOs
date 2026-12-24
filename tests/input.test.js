import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { beforeEach, test } from 'node:test';
import { pageFrom } from '../shell/src/apps/shortcuts-pane.js';
import { meaningOf } from '../shell/src/apps/keys-pane.js';
import { prefs } from '../shell/src/core/prefs.js';
import { actionGroups, mouseButtons } from '../shell/src/data/input-actions.js';
import { findShortcut } from '../shell/src/data/shortcuts.js';
import { requestFor } from '../shell/src/shell/input.js';

const bridge = readFileSync(new URL('../system/src/keyboard.rs', import.meta.url), 'utf8');

beforeEach(() => {
  Object.assign(prefs, {
    shortcuts: {},
    ownShortcuts: [],
    mouseButtons: {},
    keyRemap: {},
    keyStyle: 'windows',
  });
});

test('an own shortcut opens web pages and nothing else', () => {
  assert.equal(pageFrom('example.com/a?b=1'), 'https://example.com/a?b=1');
  assert.equal(pageFrom('http://example.com'), 'http://example.com/');
  for (const text of ['', 'nonsense', 'javascript:alert(1)', 'file:///etc/passwd'])
    assert.equal(pageFrom(text), null, text);
});

test('the bridge gets names for buttons and keys, and never which app they open', () => {
  prefs.mouseButtons = { side: 'copy', extra: 'press:⌃⌥T', 'tilt-left': 'app:notes' };
  prefs.keyRemap = { CapsLock: 'Escape', F9: 'do:app:notes', F10: 'do:lock', Insert: 'off' };
  const { buttons, remap } = requestFor();
  assert.deepEqual(buttons, {
    side: 'copy',
    extra: 'press:⌃⌥T',
    'tilt-left': 'mouse-tilt-left',
  });
  assert.deepEqual(remap, {
    CapsLock: 'Escape',
    F9: 'do:key-F9',
    F10: 'do:lock',
    Insert: 'off',
  });
});

test('keys that are tried out are sent instead of the kept ones', () => {
  prefs.keyRemap = { CapsLock: 'Escape' };
  const { style, remap } = requestFor({ keyStyle: 'mac', keyRemap: {} });
  assert.equal(style, 'mac');
  assert.deepEqual(remap, {});
});

test('the bridge knows every button in Settings', () => {
  for (const button of Object.keys(mouseButtons)) assert.ok(bridge.includes(`"${button}"`), button);
});

test('every action is a shortcut of the shell or done by the bridge', () => {
  for (const [id] of actionGroups.flatMap(({ list }) => list))
    assert.ok(findShortcut(id)?.above || bridge.includes(`"${id}"`), id);
});

test('says in words what a key does', () => {
  assert.equal(meaningOf('off'), 'Nothing');
  assert.equal(meaningOf('Escape'), 'Esc');
  assert.equal(meaningOf('do:lock'), 'Lock the screen');
  assert.equal(meaningOf('do:press:⌃⌥T'), 'Presses ⌃⌥T');
});
