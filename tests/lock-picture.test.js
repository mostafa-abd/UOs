import assert from 'node:assert/strict';
import { test } from 'node:test';
import { MOST_POINTS, packPicture, sizeOnLock } from '../shell/src/data/lock-picture.js';

test('the picture of the lock has the shape of the screen and a limit', () => {
  assert.deepEqual(sizeOnLock(1024, 768), [1024, 768]);
  for (const [width, height, density] of [
    [1920, 1080, 1],
    [3840, 2160, 2],
    [1080, 1920, 1],
    [5120, 1440, 1],
  ]) {
    const [w, h] = sizeOnLock(width, height, density);
    assert.ok(w * h <= MOST_POINTS && w * h > MOST_POINTS * 0.98);
    assert.ok(Math.abs(w / h - width / height) < 0.01);
  }
});

test('the picture is sent as its size and three bytes for each point', () => {
  const [width, height] = [300, 200];
  const data = new Uint8ClampedArray(width * height * 4).fill(255);
  data.set([1, 2, 3, 255, 4, 5, 6, 255]);
  const bytes = Buffer.from(packPicture(width, height, data), 'base64');
  assert.equal(bytes.length, 4 + width * height * 3);
  assert.deepEqual([...bytes.subarray(0, 11)], [44, 1, 200, 0, 1, 2, 3, 4, 5, 6, 255]);
});
