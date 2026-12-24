import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { clean, combine } from '../scripts/test-apps/merge.mjs';

const read = async (name) =>
  JSON.parse(await readFile(new URL(`../stores/${name}`, import.meta.url), 'utf8'));

test('the list of tested apps has only what the Store understands', async () => {
  const { version, apps } = await read('tested.json');
  assert.equal(version, 1);
  for (const [id, found] of Object.entries(apps)) {
    const { problem, ...rest } = found;
    assert.deepEqual(clean(id, rest), rest, id);
    assert.ok(problem === undefined || (typeof problem === 'string' && problem.length < 160), id);
  }
  for (const id of Object.keys(await read('test-notes.json'))) assert.match(id, /^[a-z]+-/);
});

test('results of strange programs are cleaned, and what a person saw wins', () => {
  const good = { date: '2026-12-24', result: 'works', version: '1.2', memory: 210.4, seconds: 3 };
  assert.deepEqual(clean('linux-org.a.B', { ...good, extra: 1, why: '<b>' }), {
    ...good,
    memory: 210,
  });
  assert.equal(clean('linux-org.a.B', { ...good, result: 'great' }), null);
  assert.equal(clean('../x', good), null);
  assert.equal(clean('linux-org.a.B', { ...good, version: '<i>1</i>' }).version, 'i1i');

  const old = { 'linux-org.c.D': { date: '2026-12-01', result: 'works', version: '3' } };
  const notes = {
    'linux-org.a.B': { version: '1.2', result: 'fails', problem: 'It only shows an error.' },
    'linux-org.c.D': { version: '2', result: 'fails', problem: 'Old news.' },
  };
  const all = combine(old, [['linux-org.a.B', good]], notes);
  assert.equal(all['linux-org.a.B'].result, 'fails');
  assert.equal(all['linux-org.a.B'].problem, 'It only shows an error.');
  assert.deepEqual(all['linux-org.c.D'], old['linux-org.c.D']);
});
