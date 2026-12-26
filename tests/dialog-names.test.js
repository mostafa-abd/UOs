import assert from 'node:assert/strict';
import test from 'node:test';
import {
  changeKind,
  endIn,
  fitsEnds,
  problemOfName,
  withKind,
} from '../shell/src/data/dialog-names.js';

const kinds = [
  ['.txt', null, 'Text'],
  ['.md', null, 'Markdown'],
];

test('a name gets the end of its kind, and keeps the one that was typed', () => {
  assert.equal(withKind('List', '.txt'), 'List.txt');
  assert.equal(withKind('notes.md', '.txt'), 'notes.md');
  assert.equal(withKind('Letter', undefined), 'Letter');
  assert.equal(withKind('Version 1.2', '.pdf', true), 'Version 1.2.pdf');
  assert.equal(withKind('Report.PDF', '.pdf', true), 'Report.PDF');
});

test('another kind changes the end', () => {
  assert.equal(changeKind('List.txt', '.md', kinds), 'List.md');
  assert.equal(changeKind('List', '.md', kinds), 'List.md');
  assert.equal(changeKind('Version 1.2', '.md', kinds), 'Version 1.2.md');
  assert.equal(changeKind('List.md', '.md', kinds), 'List.md');
  assert.equal(endIn('.hidden'), '');
});

test('files are offered by their name or by a question', () => {
  assert.ok(fitsEnds({ name: 'a.ISO' }, /\.iso$/i));
  assert.ok(!fitsEnds({ name: 'a.txt' }, /\.iso$/i));
  assert.ok(fitsEnds({ name: 'a', kind: 'text' }, ({ kind }) => kind === 'text'));
  assert.ok(fitsEnds({ name: 'a' }, null));
});

test('names that cannot be used say why', () => {
  const items = [
    { name: 'Work', kind: 'folder' },
    { name: 'a.txt', kind: 'text' },
  ];
  assert.match(problemOfName('', items), /name/);
  assert.match(problemOfName('a/b', items), /slash/);
  assert.match(problemOfName('.a', items), /dot/);
  assert.match(problemOfName('Work', items), /folder/);
  assert.equal(problemOfName('a.txt', items), '');
  // Editors save hidden files.
  assert.equal(problemOfName('.a', items, true), '');
  assert.match(problemOfName('..', items, true), /dot/);
  assert.match(problemOfName('.a/b', items, true), /slash/);
});
