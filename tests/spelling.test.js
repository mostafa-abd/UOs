import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  likeWord,
  plainWord,
  spellLanguages,
  withoutSpelling,
  wordAt,
  wordsIn,
} from '../shell/src/data/spelling.js';

const words = (text) => wordsIn(text).map(({ word }) => word);

test('the languages come from the keyboards', () => {
  assert.deepEqual(spellLanguages(['us', 'ara', 'eg', 'us(dvorak)']), ['en', 'ar']);
  assert.deepEqual(spellLanguages(['gb', 'ch(fr)', 'br']), ['en', 'en-gb', 'fr', 'pt-br']);
  assert.deepEqual(withoutSpelling(['us', 'th', 'tr']), ['th', 'tr']);
});

test('words are found where they stand', () => {
  const text = 'Hello, wrold!\nالكتاب جميل';
  for (const { at, end, word } of wordsIn(text)) assert.equal(text.slice(at, end), word);
  assert.deepEqual(words(text), ['Hello', 'wrold', 'الكتاب', 'جميل']);
  assert.deepEqual(words("don’t rock-n-roll and/or 'yes'"), [
    "don't",
    'rock-n-roll',
    'and',
    'or',
    'yes',
  ]);
});

test('addresses, files, code and names are no words', () => {
  for (const text of [
    'https://exmaple.com/a',
    'www.exmaple.org',
    'me@exmaple.org',
    'exmaple.com',
    'notse.txt',
    '/home/mostfa/fiel',
    '~/fiel',
    './fiel',
    'src/dta/fiel',
    '@mostfa',
    '#hashtga',
    'abc123',
    'NASA',
    'iPhone',
    'readFiel()',
    'my_fiel',
    'a',
    'soooo',
    'جميييل',
    'std::vetcor',
  ])
    assert.deepEqual(words(text), [], text);
});

test('signs for vowels do not make another word', () => {
  assert.equal(plainWord('كِتَـــابٌ'), 'كتاب');
  const [one] = wordsIn('هذا كِتَابٌ جديد').slice(1);
  assert.deepEqual([one.word, one.end - one.at], ['كتاب', 'كِتَابٌ'.length]);
});

test('the word under the pointer is found', () => {
  const text = 'One two\nthree NASA';
  assert.equal(wordAt(text, 5).word, 'two');
  assert.equal(wordAt(text, 7).word, 'two');
  assert.equal(wordAt(text, 8).word, 'three');
  assert.equal(wordAt(text, 16).word, 'NASA');
  assert.equal(wordAt('  ', 1), null);
});

test('a suggestion keeps the capital letter', () => {
  assert.equal(likeWord('the', 'Teh'), 'The');
  assert.equal(likeWord('the', 'teh'), 'the');
  assert.equal(likeWord('مدرسة', 'مدرسسة'), 'مدرسة');
});
