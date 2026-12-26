import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  allTags,
  firstTag,
  isGivenName,
  onTagsChange,
  removeTag,
  saveTag,
  tagOf,
  tagPlace,
  tagsOf,
} from '../shell/src/data/tags.js';
import { tagFrom } from '../shell/src/data/searches.js';

const names = (item) => tagsOf(item).map(({ name }) => name);

test('people make, rename and delete tags', async () => {
  let changes = 0;
  onTagsChange(() => changes++);
  const { id } = await saveTag('', ' Work ', 'gray');
  assert.deepEqual(names({ tags: [id, 'red'] }), ['Work', 'Red']);
  assert.ok(isGivenName(tagOf('red')) && !isGivenName(tagOf(id)));
  await saveTag('red', 'Urgent', 'orange');
  assert.deepEqual(names({ tags: ['red'] }), ['Urgent']);
  assert.ok(!isGivenName(tagOf('red')));
  await assert.rejects(saveTag('', 'work', 'red'), /already a tag/);
  await saveTag(id, 'WORK', 'gray');
  await removeTag('red');
  assert.deepEqual(names({ tags: ['red', id] }), ['WORK']);
  assert.equal(allTags().length, 6);
  assert.equal(changes, 4);
});

test('a tag that only another desktop knows has its name and comes last', () => {
  const item = { tags: ['=Someone else', 'blue'] };
  assert.deepEqual(names(item), ['Someone else', 'Blue']);
  assert.equal(firstTag(item).id, 'blue');
  assert.equal(firstTag({ tags: ['=x'] }).name, 'x');
  assert.equal(tagPlace({ tags: ['=x'] }), allTags().length);
  assert.equal(tagPlace({}), null);
});

test('a typed name finds its tag', async () => {
  const { id } = await saveTag('', 'فواتير', 'green');
  assert.equal(tagFrom('BLUE'), 'blue');
  assert.equal(tagFrom('pur'), 'purple');
  assert.equal(tagFrom('فواتير'), id);
  // Two tags could be meant, or none.
  await saveTag('', 'Blueprints', 'none');
  assert.equal(tagFrom('blu'), '=blu');
  assert.equal(tagFrom('Blue'), 'blue');
});
