import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describeUpdates, nameOfVersion } from '../shell/src/data/updates.js';

test('the state of the updates is said in words', () => {
  assert.equal(describeUpdates(null).text, 'Looking…');
  assert.match(describeUpdates({ running: true, step: 'download' }).detail, /Downloading/);
  assert.equal(describeUpdates({ checked: 1 }).text, 'Up to date');
  assert.equal(describeUpdates({}).text, 'Not looked yet');
});

test('a restart and a problem are never hidden', () => {
  assert.equal(describeUpdates({ checked: 1, restart: true }).text, 'Restart to finish');
  const failed = describeUpdates({ checked: 1, error: 'Debian could not be reached' });
  assert.equal(failed.text, 'Not finished');
  assert.match(failed.detail, /Debian could not be reached\./);
});

test('versions are named by their time', () => {
  assert.match(nameOfVersion('2026-12-23_09-10-05'), /update of Dec 23, 2026.*9:10/);
  assert.equal(nameOfVersion('something'), 'something');
});
