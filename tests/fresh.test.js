import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { isFresh } from '../shell/src/core/fresh.js';

test('only what is young and not from the future is fresh', () => {
  assert.equal(isFresh(1000, 500, 1000), true);
  assert.equal(isFresh(1000, 500, 1499), true);
  assert.equal(isFresh(1000, 500, 1500), false);
  // The clock went back by an hour.
  assert.equal(isFresh(3_601_000, 500, 1000), false);
  assert.equal(isFresh(undefined, 500, 1000), false);
  assert.equal(isFresh(0, 10_000), false);
});

test('no part of the page compares an age by itself', async () => {
  const root = 'shell/src/';
  const files = (await readdir(root, { recursive: true })).filter((name) => name.endsWith('.js'));
  const own = /Date\.now\(\) - [\w.?()]+ [<>]=? /;
  const found = [];
  for (const name of files) {
    for (const line of (await readFile(root + name, 'utf8')).split('\n'))
      if (own.test(line)) found.push(`${name}: ${line.trim()}`);
  }
  // The hour is read aloud when its moment comes, also when the timer is a little early.
  assert.deepEqual(
    found.filter((line) => !line.includes('Date.now() - due < LATE')),
    [],
  );
});
