/** The actions of all files together: what a click asks for must exist, and only once. */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { test } from 'node:test';

const shell = new URL('../shell/', import.meta.url);
const sources = readdirSync(new URL('src/', shell), { recursive: true })
  .filter((name) => name.endsWith('.js'))
  .map((name) => [basename(name), readFileSync(new URL(`src/${name}`, shell), 'utf8')]);
const page = readFileSync(new URL('index.html', shell), 'utf8');

const owners = new Map();
for (const [file, text] of sources)
  for (const [, name] of text.matchAll(/(?<!case )'([a-z-]+:[a-z-]+)'(?=\(|:)/g))
    owners.set(name, [...(owners.get(name) ?? []), file]);

test('no two parts of the shell answer to the same action', () => {
  const twice = [];
  for (const [name, files] of owners) {
    // On a real computer Music and Photos show the files of the user, in the browser they show samples.
    const parts = new Set(files.map((file) => file.replace(/^home-/, '')));
    if (files.length > 1 && (parts.size > 1 || files.length > 2)) twice.push(`${name}: ${files}`);
  }
  assert.deepEqual(twice, []);
});

test('whatever is asked for exists', () => {
  const asked =
    /(?:\bon|\brunAction|\bbutton)\(\s*'([a-z-]+:[a-z-]+)'|data-action="([a-z-]+:[a-z-]+)"/g;
  const missing = [];
  for (const [file, text] of [...sources, ['index.html', page]])
    for (const [, one, other] of text.matchAll(asked))
      if (!owners.has(one ?? other)) missing.push(`${one ?? other} in ${file}`);
  assert.deepEqual(missing, []);
});
