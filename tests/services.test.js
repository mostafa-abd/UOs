import assert from 'node:assert/strict';
import test from 'node:test';
import { countOf, searchFor, wordIn } from '../shell/src/data/services.js';

test('words are counted in every script', () => {
  assert.deepEqual(countOf("It's 3.5 km – well-known!"), { words: 4, letters: 25, lines: 1 });
  assert.equal(countOf('مرحبًا بِكُم في القاهرة').words, 4);
  assert.deepEqual(countOf('one\ntwo\n'), { words: 2, letters: 6, lines: 2 });
  assert.equal(countOf('👍🏽').letters, 1);
  assert.deepEqual(countOf(' '), { words: 0, letters: 1, lines: 0 });
});

test('a word is found between signs, and a sentence is none', () => {
  assert.equal(wordIn(' “House”, '), 'House');
  assert.equal(wordIn('ice cream'), 'ice cream');
  assert.equal(wordIn('كتابٌ.'), 'كتابٌ');
  assert.equal(wordIn('This is a whole sentence'), null);
  assert.equal(wordIn('…'), null);
});

test('a search is one line and not endless', () => {
  assert.equal(searchFor('  two\n lines '), 'two lines');
  assert.equal([...searchFor('😀'.repeat(900))].length, 400);
});
