import assert from 'node:assert/strict';
import { test } from 'node:test';
import { limited } from '../shell/src/core/limited.js';
import { allZones, currentZone } from '../shell/src/data/zones.js';

const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

test('a slider sends few values, and always the last one', async () => {
  const sent = [];
  const send = limited(async (value) => sent.push(value), 40);
  for (let value = 1; value <= 50; value++) {
    send(value);
    if (value === 25) await wait(60);
  }
  await wait(150);
  assert.equal(sent[0], 1);
  assert.equal(sent.at(-1), 50);
  assert.ok(sent.length <= 4, `${sent.length} were sent`);

  send(7);
  await wait(10);
  assert.equal(sent.at(-1), 7, 'a value after a pause goes out at once');
});

test('a value that fails does not stop the next one', async () => {
  const sent = [];
  const send = limited((value) => {
    sent.push(value);
    return Promise.reject(new Error('No sound'));
  }, 5);
  send(1);
  send(2);
  await wait(60);
  assert.deepEqual(sent, [1, 2]);
});

test('time zones have the names that the system knows', () => {
  const zones = allZones();
  assert.ok(zones.includes('Africa/Cairo') && zones.includes('UTC'));
  assert.ok(zones.includes('Asia/Kolkata') && !zones.includes('Asia/Calcutta'));
  assert.ok(zones.includes(currentZone()));
  assert.equal(new Set(zones).size, zones.length);
});
