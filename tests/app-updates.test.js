import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describeAppUpdates } from '../shell/src/apps/app-updates.js';
import { prefs } from '../shell/src/core/prefs.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

const now = new Date(2026, 11, 23, 9, 0).getTime();
const at = (...time) => new Date(...time).getTime() / 1000;

test('says when the apps were updated', () => {
  assert.match(describeAppUpdates({}, now), /^Once a day/);
  assert.equal(
    describeAppUpdates({ last: at(2026, 11, 23, 8, 5) }, now).replace(/\s/g, ' '),
    'Last updated today at 8:05 AM',
  );
  assert.match(describeAppUpdates({ last: at(2026, 11, 22, 23, 50) }, now), /yesterday at 11:50/);
  assert.match(describeAppUpdates({ last: at(2026, 11, 1, 12, 0) }, now), /on December 1 at/);
});

test('a problem is said instead of the last time', () => {
  const text = describeAppUpdates({ last: at(2026, 11, 22), problem: 'No space' }, now);
  assert.equal(text, 'The last try did not work: No space');
});
