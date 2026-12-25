import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import { describeUpdates, nameOfSystem, nameOfVersion } from '../shell/src/data/updates.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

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

test('updates that wait after going back say until when', () => {
  const { text, detail } = describeUpdates({ checked: 1, waits: 1798640000 });
  assert.equal(text, 'Paused');
  assert.match(detail, /wait until Dec 30/);
});

test('the part that was not updated is named, also before a restart', () => {
  const missed = 'Universal OS itself could not be updated';
  const partly = describeUpdates({ checked: 1, missed });
  assert.equal(partly.text, 'Partly up to date');
  assert.match(partly.detail, /^Universal OS itself could not be updated\. Last looked/);
  const restart = describeUpdates({ checked: 1, missed, restart: true });
  assert.equal(restart.text, 'Restart to finish');
  assert.match(restart.detail, /itself could not be updated\.$/);
});

test('the version of the system comes from its package', () => {
  assert.equal(nameOfSystem('0.2.0'), 'Version 0.2.0, an early test version');
  assert.match(nameOfSystem('0.2.0+git202612231010.5c0d2f5'), /^Version 0\.2\.0 \(git.*5c0d2f5\)/);
  assert.equal(nameOfSystem('1.0.0'), 'Version 1.0.0');
  assert.equal(nameOfSystem(undefined), 'Version not known');
});

test('versions are named by their time', () => {
  assert.match(nameOfVersion('2026-12-23_09-10-05'), /update of Dec 23, 2026.*9:10/);
  assert.equal(nameOfVersion('something'), 'something');
});
