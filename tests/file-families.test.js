import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { isArchive } from '../shell/src/data/archives.js';
import { families, familyOf } from '../shell/src/data/file-families.js';

test('files belong to a family', () => {
  const file = (name, kind = 'file') => familyOf({ name, kind });
  assert.equal(file('a.pdf'), 'pdf');
  assert.equal(file('a.txt', 'text'), 'document');
  assert.equal(file('a.js', 'text'), 'text');
  assert.equal(file('a.zip'), 'archive');
  assert.equal(file('setup.exe', 'installer'), 'app');
  assert.equal(file('a.pdf', 'folder'), 'folder', 'a folder can have any name');
  assert.equal(file('README'), 'other');
});

test('the computer sorts files into the same families', () => {
  const source = readFileSync(new URL('../system/src/search/query.rs', import.meta.url), 'utf8');
  const table = /const FAMILIES[^=]*= \[([\s\S]*?)\n\];/.exec(source)[1];
  const rows = [...table.matchAll(/\("(\w+)", &\[([^\]]*)\]\)/g)];
  assert.equal(rows.length, 7);
  for (const [, family, ends] of rows) {
    assert.ok(family in families);
    for (const [, end] of ends.matchAll(/"(\w+)"/g))
      assert.equal(familyOf({ name: `a.${end}`, kind: 'file' }), family, end);
  }
  const archives = /const ARCHIVES[^=]*= \[([\s\S]*?)\];/.exec(source)[1];
  for (const [, end] of archives.matchAll(/"(\w+)"/g)) assert.ok(isArchive(`a.${end}`), end);
});
