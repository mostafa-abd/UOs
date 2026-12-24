import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { makeIndex } from '../scripts/uos-store.mjs';
import { problemsIn, problemsInApp } from '../stores/uos/check.js';

const read = async (name) =>
  JSON.parse(await readFile(new URL(`../stores/uos/${name}`, import.meta.url), 'utf8'));
const schema = await read('schema.json');

const bundle = {
  id: 'editor',
  name: 'Editor',
  summary: 'Writes programs with little memory',
  description: ['One paragraph.'],
  developer: 'Somebody',
  license: 'Apache-2.0',
  website: 'https://example.com/editor',
  category: 'development',
  from: {
    type: 'bundle',
    app: 'com.example.Editor',
    version: '1.2.0',
    url: 'https://github.com/somebody/editor/releases/download/v1.2.0/editor.x86_64.flatpak',
    sha256: 'a'.repeat(64),
    size: 120_000_000,
    installed: 300_000_000,
    runtime: 'org.freedesktop.Platform/x86_64/25.08',
  },
  insteadOf: { apps: ['VS Code'], why: 'Uses less memory than VS Code' },
};

test('the catalogue of the uos Store is right, and made from its files', async () => {
  const { text, problems } = await makeIndex();
  assert.deepEqual(problems, []);
  const index = await read('index.json');
  assert.deepEqual(problemsIn(index, schema), []);
  assert.deepEqual(index, JSON.parse(text), 'stores/uos/index.json is old. Run: npm run store');
});

test('an app that is not described as it has to be is refused', () => {
  assert.deepEqual(problemsInApp(bundle, schema), []);
  const wrong = [
    [{ id: 'Editor' }, /id/],
    [{ name: '<b>Editor</b>' }, /not allowed/],
    [{ name: 'Editor\u202E' }, /not allowed/],
    [{ website: 'http://example.com/' }, /website/],
    [{ website: 'https://localhost/' }, /website/],
    [{ category: 'other' }, /one of/],
    [{ run: 'rm' }, /run is unknown/],
    [{ from: { type: 'script', url: 'https://example.com/x.sh' } }, /known kinds/],
    [{ from: { ...bundle.from, sha256: undefined } }, /sha256/],
    [{ from: { ...bundle.from, url: 'https://example.com/editor.flatpak' } }, /url/],
    [{ from: { ...bundle.from, app: '--help' } }, /app/],
    [{ from: { type: 'flathub', app: 'org.a.B', extra: 1 } }, /extra/],
    [{ icon: 'https://example.com/a.png' }, /icon/],
  ];
  for (const [change, reason] of wrong)
    assert.match(problemsInApp({ ...bundle, ...change }, schema).join(), reason);
  const without = { ...bundle };
  delete without.summary;
  assert.match(problemsInApp(without, schema).join(), /summary is missing/);
});
