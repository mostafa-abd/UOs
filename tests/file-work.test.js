import assert from 'node:assert/strict';
import { test } from 'node:test';
import { answers, at, calls, names, trash } from './pretend-home.js';

const files = await import('../shell/src/data/folders.js');
const { goBack, remember } = await import('../shell/src/data/file-undo.js');
const { gather } = await import('../shell/src/apps/file-new.js');
const { smallPicture } = await import('../shell/src/apps/previews.js');
const { folders, findItem, refOf } = files;

await files.refreshFolders('home', 'documents', 'desktop', 'downloads');
const refTo = (place, name) =>
  refOf(
    place,
    folders[place].items.find((item) => item.name === name),
  );
/** Does something as files.js does it, and can be taken back afterwards. */
async function doing(name, work) {
  const batch = files.newBatch();
  const result = await work(batch);
  await files.finishBatch(batch);
  remember(name, batch.steps);
  return result;
}
async function undo(again = false) {
  const batch = files.newBatch();
  const done = await goBack(again, (step) => files.reverse(step, batch));
  await files.finishBatch(batch);
  assert.equal(done.problem, '');
}

test('chosen items go into a new folder, and come back out of it', async () => {
  const before = names('Documents');
  const refs = ['IMG_1.jpg', 'IMG_2.jpg'].map((name) => refTo('documents', name));
  const folder = await doing('Gather', (batch) => gather(refs, batch));
  assert.equal(findItem(folder).name, 'New Folder with Items');
  assert.deepEqual(names('Documents/New Folder with Items'), ['IMG_1.jpg', 'IMG_2.jpg']);
  assert.deepEqual(names('Documents'), ['New Folder with Items', 'Plan.odt', 'Work']);

  await undo();
  assert.deepEqual(names('Documents'), before);
  await undo(true);
  assert.deepEqual(names('Documents/New Folder with Items'), ['IMG_1.jpg', 'IMG_2.jpg']);
  await undo();
  trash.clear();
});

test('an icon stays with its item, is drawn, and can be taken back', async () => {
  const ref = refTo('documents', 'Work');
  const first = smallPicture(findItem(ref));
  await doing('Icon', (batch) => files.setLook(ref, 'color=#ff0000', batch));
  assert.equal(at('Documents/Work').look, 'color=#ff0000');
  assert.notEqual(smallPicture(findItem(ref)), first);
  await doing('Rename', (batch) => files.renameItem(ref, 'Job', batch));
  assert.equal(findItem(refTo('documents', 'Job')).look, 'color=#ff0000');
  await undo();
  await undo();
  assert.equal(at('Documents/Work').look, null);
  assert.equal(smallPicture(findItem(refTo('documents', 'Work'))), first);
});

test('a new file is made where it was wanted', async () => {
  await doing('New File', (batch) => files.createFile('desktop', 'text', batch));
  assert.deepEqual(names('Desktop'), ['untitled.txt']);
  await undo();
  assert.deepEqual(names('Desktop'), []);
});

test('a picture is turned back by undo, and what was made of it goes away', async () => {
  const { fileUrl } = await import('../shell/src/data/home-files.js');
  const picture = refTo('documents', 'IMG_1.jpg');
  const first = fileUrl('Documents/IMG_1.jpg');
  await doing('Rotate', (batch) => files.giveMark(picture, 'turn', 'left', batch, 'right'));
  assert.equal(at('Documents/IMG_1.jpg').turns, 'left');
  // With the old address the page would go on showing the old picture.
  assert.notEqual(fileUrl('Documents/IMG_1.jpg'), first);
  await undo();
  assert.equal(at('Documents/IMG_1.jpg').turns, 'left right');

  const make = async (path) => (
    assert.equal(path, 'Documents'),
    answers['files.new'](path, 'text')
  );
  await doing('Convert', (batch) => files.createFile('documents', make, batch));
  assert.ok(names('Documents').includes('untitled.txt'));
  await undo();
  assert.ok(!names('Documents').includes('untitled.txt'));
  trash.clear();
});

test('what is deleted forever goes through the Trash, and only it leaves the Trash', async () => {
  await doing('Trash', (batch) => files.trashItem(refTo('documents', 'IMG_2.jpg'), batch));
  await doing('Delete', (batch) => files.eraseItem(refTo('documents', 'IMG_1.jpg'), batch));
  assert.deepEqual(names('Documents'), ['Plan.odt', 'Work']);
  assert.deepEqual(
    folders.trash.items.map(({ name }) => name),
    ['IMG_2.jpg~0'],
  );
  const [item] = folders.trash.items;
  await doing('Delete', (batch) => files.eraseItem(refOf('trash', item), batch));
  assert.equal(trash.size, 0);
  assert.equal(calls.filter(([name]) => name === 'files.erase').length, 0);
});

test('files go along with a letter, folders do not', async () => {
  const { mailRow } = await import('../shell/src/apps/file-more.js');
  const ref = refTo('documents', 'Plan.odt');
  const row = mailRow([ref]);
  assert.match(row, /data-action="mail:with-files"/);
  const [file, ...others] = JSON.parse(
    row.match(/data-value="([^"]*)"/)[1].replaceAll('&#34;', '"'),
  );
  assert.deepEqual([file.name, others.length], ['Plan.odt', 0]);
  assert.ok(file.path.endsWith('Documents/Plan.odt') && file.size > 0);
  assert.equal(mailRow([ref, refTo('documents', 'Work')]), '');
});
