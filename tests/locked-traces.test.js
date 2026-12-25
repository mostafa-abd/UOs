/** What the page keeps of files in a folder with a password, and that it is gone when it closes. */
import { answers, calls } from './pretend-home.js';
import test from 'node:test';
import assert from 'node:assert/strict';
import { countItems } from '../shell/src/apps/previews.js';
import { prefs } from '../shell/src/core/prefs.js';
import {
  forgetOpened,
  loadHistory,
  noteOpened,
  recentPaths,
} from '../shell/src/data/file-history.js';
import { endGlances, glance } from '../shell/src/data/glances.js';
import { fileUrl } from '../shell/src/data/home-files.js';
import { findOwn } from '../shell/src/data/own-things.js';
import { askThumb, forgetThumbs, thumbOf } from '../shell/src/data/thumbs.js';

const PICTURE = 'data:image/png;base64,iVBORw0KGgo=';
const pdf = (path) => ({
  path,
  name: path.split('/').at(-1),
  kind: 'file',
  bytes: 10,
  modified: 1,
});
const asked = (name) => calls.filter(([one]) => one === name).length;

test('a small picture that is kept nowhere comes itself, and goes with its folder', async () => {
  answers['files.thumb'] = (path) =>
    path.startsWith('Secret/') ? PICTURE : '.cache/thumbnails/large/x.png';
  const [inside, beside] = [pdf('Secret/a.pdf'), pdf('Secret 2/a.pdf')];
  assert.equal(await askThumb(inside), PICTURE);
  assert.equal(await askThumb(beside), `${fileUrl('.cache/thumbnails/large/x.png')}?1`);
  assert.ok(thumbOf(inside).includes(PICTURE));

  const before = asked('files.thumb');
  forgetThumbs('Secret');
  assert.equal(thumbOf(inside), null);
  assert.ok(thumbOf(beside));
  await askThumb(beside);
  assert.equal(asked('files.thumb'), before);
  await askThumb(inside);
  assert.equal(asked('files.thumb'), before + 1);
});

test('a page of a PDF file that is kept nowhere comes itself', async () => {
  answers['files.page'] = () => ({ pages: 3, shape: 1.4, picture: PICTURE });
  const item = pdf('Secret/a.pdf');
  await new Promise((resolve) => glance(item, resolve));
  assert.equal(glance(item, () => {}).pictures.get(1), PICTURE);
  endGlances();
});

test('Recents forgets the files of a folder that closes, and only those', async () => {
  answers['files.history'] = () => [['Documents/b.txt', 5]];
  answers['files.opened'] = () => null;
  await loadHistory(true);
  for (const path of ['Secret/a.txt', 'Secret/in/c.txt', 'Secret 2/d.txt']) noteOpened(path);
  assert.equal(recentPaths().length, 4);
  forgetOpened('Secret');
  assert.deepEqual(recentPaths().sort(), ['Documents/b.txt', 'Secret 2/d.txt']);
});

test('the search only knows the first line of a locked note', () => {
  prefs.notes = [
    { id: 1, text: 'Bank\nOpen until 5' },
    { id: 2, text: 'Bank', locked: { data: 'x' } },
    // Somebody wrote below it in an older version of the system.
    { id: 3, text: 'Bank\nThe number is 4711', locked: { data: 'x' } },
  ];
  const found = findOwn(['bank']).map(({ value, detail }) => [value, detail]);
  assert.deepEqual(found, [
    ['1', 'Note · Open until 5'],
    ['2', 'Locked note'],
    ['3', 'Locked note'],
  ]);
  assert.deepEqual(findOwn(['4711']), []);
});

test('nobody is told that a locked folder is empty', () => {
  assert.equal(countItems({ kind: 'folder', target: 'documents', lock: 'locked' }), 'Locked');
  assert.match(
    countItems({ kind: 'folder', target: 'documents', lock: 'open' }),
    /^(--|\\d+ items?)$/,
  );
});
