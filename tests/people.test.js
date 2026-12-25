import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { hueOfPerson } from '../shell/src/shell/account.js';
import { pointsOf, signs } from '../shell/src/shell/face.js';

const lock = new URL('../system/src/bin/universal-os-lock/crowd.rs', import.meta.url);

test('everybody has the same color on the desktop and on the locked screen', async () => {
  assert.equal(hueOfPerson(), 140);
  assert.equal(hueOfPerson(1001), 207);
  assert.equal(hueOfPerson(1004), (140 + 4 * 67) % 360);
  assert.match(await readFile(lock, 'utf8'), /140 \+ uid\.saturating_sub\(FIRST\) \* 67\) % 360/);
});

test('the locked screen gets the size and then red, green and blue of every point', () => {
  const data = [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255];
  const bytes = [...atob(pointsOf(data, 2))].map((letter) => letter.charCodeAt(0));
  assert.deepEqual(bytes, [2, 0, 2, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
});

test('every sign is there once', () => {
  assert.equal(new Set(signs).size, signs.length);
});
