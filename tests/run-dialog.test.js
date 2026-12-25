import assert from 'node:assert/strict';
import { test } from 'node:test';
import { meaningOf } from '../shell/src/shell/run-dialog.js';

const apps = ['files', 'editor', 'calculator', 'terminal', 'settings', 'activity'];
const meaning = (text) => meaningOf(text, { apps });

test('names from Windows open what does the same here', () => {
  assert.deepEqual(meaning('notepad.exe'), { run: ['launch', 'editor'] });
  assert.deepEqual(meaning('  CALC '), { run: ['launch', 'calculator'] });
  assert.deepEqual(meaning('devmgmt.msc'), { run: ['settings:open', 'drivers'] });
  assert.deepEqual(meaning('constructor'), null);
});

test('apps and settings open by their own names too', () => {
  assert.deepEqual(meaning('Text Editor'), { run: ['launch', 'editor'] });
  assert.deepEqual(meaning('termin'), { run: ['launch', 'terminal'] });
  assert.deepEqual(meaning('wallpaper'), { run: ['settings:open', 'wallpaper'] });
  assert.equal(meaning('no such thing'), null);
  assert.equal(meaning('   '), null);
});

test('addresses open as pages, and only over the web', () => {
  assert.deepEqual(meaning('https://debian.org/x?y=1'), { page: 'https://debian.org/x?y=1' });
  assert.deepEqual(meaning('www.debian.org'), { page: 'https://www.debian.org' });
  assert.equal(meaning('javascript:alert(1)'), null);
  assert.equal(meaning('file:///etc/passwd'), null);
});

test('folders open with the paths of both worlds', () => {
  assert.deepEqual(meaning('~/Music'), { path: 'Music' });
  assert.deepEqual(meaning('%userprofile%\\Downloads'), { path: 'Downloads' });
  assert.deepEqual(meaning('shell:Pictures'), { path: 'Pictures' });
  assert.deepEqual(meaning('downloads'), { path: 'Downloads' });
  assert.deepEqual(meaning('/etc'), { path: '/etc' });
});
