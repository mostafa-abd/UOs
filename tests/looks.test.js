import assert from 'node:assert/strict';
import { test } from 'node:test';
import { offered } from '../shell/src/art/look-symbols.js';
import { appLook, fileLook, folderLook } from '../shell/src/art/look-icons.js';
import { smallPicture } from '../shell/src/apps/previews.js';
import { firstEmoji, readLook, symbolPath, writeLook } from '../shell/src/data/looks.js';

test('a look is read as it was written', () => {
  for (const look of [
    { color: '#ff9a0a' },
    { color: '#ff9a0a', symbol: 'heart' },
    { symbol: 'star' },
    { emoji: '👨‍👩‍👧' },
    { picture: `${'0a'.repeat(16)}.webp` },
  ])
    assert.deepEqual(readLook(writeLook(look)), look);
  assert.equal(writeLook({}), '');
  assert.equal(writeLook({ color: '', symbol: '', emoji: '', picture: '' }), '');
});

test('what is not right in a look is left out', () => {
  for (const bad of [
    null,
    '',
    'color=red',
    'symbol=nothing-like-this',
    'symbol=constructor',
    'emoji=<b>',
    'emoji="',
    'picture=../../secret.png',
    'picture=0a.svg',
    '__proto__=1',
    'x',
  ])
    assert.equal(readLook(bad), null, String(bad));
  assert.deepEqual(readLook('color=#112233;emoji=<b>'), { color: '#112233' });
});

test('every symbol that is offered can be drawn, and none is there twice', () => {
  for (const name of offered) assert.ok(symbolPath(name), name);
  assert.equal(new Set(offered).size, offered.length);
});

test('an emoji is found in what somebody types', () => {
  assert.equal(firstEmoji('see 🎉 this'), '🎉');
  assert.equal(firstEmoji('👩‍🚀'), '👩‍🚀');
  assert.equal(firstEmoji('only text 12'), '');
});

test('each kind of item is drawn with its look', () => {
  const first = () => 'first';
  assert.match(folderLook({ color: '#ff0000' }, first), /^<img class="icon"/);
  assert.notEqual(folderLook({ color: '#ff0000' }, first), folderLook({ color: '#00ff00' }, first));
  assert.match(fileLook({ emoji: '🎉' }, first), /🎉/);
  assert.equal(
    appLook({}, (color) => `first ${color}`),
    'first undefined',
  );
  assert.equal(folderLook({ picture: 'x', url: '' }, first), 'first');
  const item = { name: 'Plan.txt', kind: 'text', label: 'TXT' };
  assert.notEqual(smallPicture({ ...item, look: 'color=#ff0000' }), smallPicture(item));
  assert.equal(smallPicture({ ...item, look: 'nonsense' }), smallPicture(item));
});
