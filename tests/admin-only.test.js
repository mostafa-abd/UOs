import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { adminFields, adminLine, isForAdmins } from '../shell/src/data/admin-only.js';

const folder = new URL('../shell/src/', import.meta.url);
const read = (path) => readFileSync(new URL(path, folder), 'utf8');
const pages = readdirSync(new URL('apps/', folder))
  .map((name) => read(`apps/${name}`))
  .join('\n');

test('what changes the computer for everybody is closed, and what is only own stays open', () => {
  assert.ok(isForAdmins('door:open') && isForAdmins('part:turn', 'ssh'));
  assert.ok(isForAdmins('drivers:fix', 'nvidia') && !isForAdmins('drivers:fix', 'wifi-on'));
  assert.ok(!isForAdmins('net:proxy') && !isForAdmins('updates:start') && !isForAdmins(undefined));
  assert.notEqual(adminLine(true), adminLine(false));
});

test('every action and field in the list is still on a page', () => {
  const list = read('data/admin-only.js').match(/'[a-z]+:[a-z-]+'/g);
  assert.ok(list.length > 25);
  for (const action of list) assert.ok(pages.includes(action), action);
  for (const field of adminFields.match(/data-[a-z-]+|(?<=#)[a-z-]+/g))
    assert.ok(pages.includes(field), field);
});
