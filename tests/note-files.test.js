import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  fileNames,
  filesOf,
  fromMarkdown,
  picturePath,
  toMarkdown,
  toPrint,
  toWebPage,
  withPictures,
} from '../shell/src/data/note-files.js';

const note = {
  format: 1,
  text: [
    '## Shopping',
    '**Bold** and *thin* __line__ ~~gone~~',
    'a \\* b \\_c\\_ <tag> [x](y)',
    '',
    '- One',
    '  - Two',
    '    1. Three',
    '- [x] Done',
    '- [ ] Open',
    '![](0123456789abcdef.png)',
    '\\- no list',
    '12\\. no number',
    'https://example.org/a\\_b\\_c',
  ].join('\n'),
};

test('a note goes to Markdown and comes back the same', () => {
  const markdown = toMarkdown(note);
  assert.match(markdown, /^# Shopping\n\n\*\*Bold\*\* and \*thin\* <u>line<\/u> ~~gone~~ {2}\n/);
  assert.match(markdown, /!\[\]\(pictures\/0123456789abcdef\.png\)/);
  const read = fromMarkdown(markdown);
  assert.deepEqual(read.pictures, [{ address: 'pictures/0123456789abcdef.png', alt: '' }]);
  const back = withPictures(read, ['0123456789abcdef.png']);
  const lines = (text) => text.split('\n').filter(Boolean);
  assert.deepEqual(lines(back.text), lines(note.text));
});

test('Markdown of other programs', () => {
  const text = (source) => fromMarkdown(source).text;
  assert.equal(text('Title\n=====\n\n### Part ###\ntext'), '## Title\n\n### Part\ntext');
  assert.equal(text('* a\n  * b\n* [X] c\n1) d'), '- a\n  - b\n- [x] c\n1. d');
  assert.equal(text('- a\n    - b\n        - c'), '- a\n  - b\n    - c');
  assert.equal(text('2 * 3 * 4 and snake_case_name'), '2 \\* 3 \\* 4 and snake\\_case\\_name');
  assert.equal(text('__a__ _b_ `x*y`'), '**a** *b* x\\*y');
  assert.equal(
    text('[site](https://e.org/a_(b)) <https://e.org>'),
    'site (https://e.org/a\\_(b)) https://e.org',
  );
  assert.equal(
    text('> said\n\n---\n\n```js\n# a *b*\n```\n'),
    'said\n\n\n\\# a \\*b\\*'.replace('\\#', '#'),
  );
  assert.equal(text('a ** b'), 'a \\*\\* b');
});

test('missing pictures leave their description', () => {
  const read = fromMarkdown('See ![a cat](cat.png) and ![](b.png)');
  assert.equal(withPictures(read, [null, 'x.png']).text, 'See  and \n[a cat]\n![](x.png)');
});

test('pictures come only from beside the file', () => {
  assert.equal(picturePath('pictures/a%20b.png', 'Documents'), 'Documents/pictures/a b.png');
  assert.equal(picturePath('./a.png?x', ''), 'a.png');
  for (const address of [
    '../a.png',
    '/etc/a.png',
    'https://e.org/a.png',
    '//e.org/a',
    'a/%2e%2e/b',
    '',
  ])
    assert.equal(picturePath(address, 'Documents'), null, address);
});

test('files have names of their own', () => {
  const list = ['Plan: a/b', 'plan a b', '', '...'].map((text) => ({ text }));
  assert.deepEqual(fileNames(list, 'md'), [
    'Plan a b.md',
    'plan a b 2.md',
    'New Note.md',
    'Note.md',
  ]);
  const { files, pictures } = filesOf([note, note], 'markdown');
  assert.deepEqual(
    files.map(({ name }) => name),
    ['Shopping.md', 'Shopping 2.md'],
  );
  assert.deepEqual(pictures, ['0123456789abcdef.png']);
});

test('nothing of a note is markup in a page', () => {
  const evil = { text: '<script>x</script>\n"a"' };
  assert.doesNotMatch(toWebPage(evil), /<script/);
  assert.match(toWebPage(note), /<img src="pictures\/0123456789abcdef\.png" alt="">/);
  assert.match(toPrint([note, evil]), /src="note-picture:0123456789abcdef\.png"/);
});
