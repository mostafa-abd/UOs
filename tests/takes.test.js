import assert from 'node:assert/strict';
import { test } from 'node:test';

const { asText, clockOf, whyNot } = await import('../shell/src/data/takes.js');

test('times are read like a clock', () => {
  assert.equal(clockOf(0), '0:00');
  assert.equal(clockOf(7.9), '0:07');
  assert.equal(clockOf(750), '12:30');
  assert.equal(clockOf(3723), '1:02:03');
  assert.equal(clockOf(NaN), '0:00');
});

test('a missing camera is told from one that is busy', () => {
  assert.equal(whyNot('NotFoundError', true).title, 'No camera found');
  assert.ok(whyNot('NotFoundError', true).missing);
  assert.equal(whyNot('NotReadableError', false).title, 'The microphone does not respond');
  assert.match(whyNot('NotAllowedError', true).title, /cannot be used/);
});

test('a film goes to the computer without the words in front of it', async () => {
  // The type has a comma of its own.
  globalThis.FileReader = class {
    readAsDataURL(blob) {
      this.result = blob.address;
      queueMicrotask(() => this.onload());
    }
  };
  const address = 'data:video/webm;codecs=h264,opus;base64,GkXfow==';
  assert.equal(await asText({ address }), 'GkXfow==');
  assert.equal(await asText({ address: 'data:' }), '');
});

test('the picture of a sound keeps its loud moments', async () => {
  globalThis.document ??= { addEventListener() {}, documentElement: { style: {} } };
  const { barsOf, fewer } = await import('../shell/src/apps/voice.js');
  assert.deepEqual(barsOf([0, 0.25, 0, -1], 2), [50, 100]);
  assert.deepEqual(fewer([1, 9, 2, 3], 2), [9, 3]);
  assert.deepEqual(fewer([1, 2], 5), [1, 2]);
});

test('a recording without a name of its own is only a recording', async () => {
  const { shownName } = await import('../shell/src/apps/voice.js');
  assert.equal(shownName('Recording 2026-12-25 at 04.22.42.m4a'), 'Recording');
  assert.equal(shownName('Recording 2026-12-25 at 04.22.42 2.m4a'), 'Recording');
  assert.equal(shownName('Recording of the sea.m4a'), 'Recording of the sea');
});
