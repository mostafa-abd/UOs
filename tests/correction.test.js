import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { correctionAt, readWords } from '../shell/src/data/correction.js';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const lists = {
  ar: readWords(read('shell/words/ar.txt'), 'ar'),
  en: readWords(read('shell/words/en.txt'), 'en'),
};

/** Writes a text letter by letter, as a person does. */
function write(text, learned) {
  let page = '';
  for (const letter of text) {
    page += letter;
    const found = correctionAt(page, lists, learned);
    if (!found) continue;
    assert.ok(page.endsWith(found.gone));
    page = page.slice(0, page.length - found.gone.length) + found.text;
  }
  return page;
}

const mistakes = (language) =>
  read(`tests/words/${language}-mistakes.txt`)
    .trim()
    .split(/\r?\n/)
    .map((line) => line.split('='));

for (const language of ['ar', 'en'])
  test(`mistakes are put right (${language})`, () => {
    const all = mistakes(language);
    const missed = all.filter(([wrong, right]) => write(`${wrong} `) !== `${right} `);
    const told = missed.map(([wrong]) => `${wrong} → ${write(`${wrong} `)}`);
    assert.ok(missed.length <= all.length * 0.1, `${missed.length} missed: ${told}`);
  });

test('no right word is changed', () => {
  for (const language of ['ar', 'en'])
    for (const line of read(`tests/words/${language}-right.txt`).trim().split(/\r?\n/))
      assert.equal(write(`${line}\n`), `${line}\n`);
});

test('signs, sentences and addresses', () => {
  assert.equal(write('«انا، '), '«أنا، ');
  assert.equal(write('Well. Dont go'), "Well. Don't go");
  assert.equal(write('see www.teh.com and teh.com now'), 'see www.teh.com and teh.com now');
  assert.equal(write('The Teh river, TEH and iTeh '), 'The Teh river, TEH and iTeh ');
  assert.equal(write('انشاء الله '), 'إن شاء الله ');
});

test('a word that was taught stays', () => {
  const learned = new Set(['انا', 'teh', 'ان شاء']);
  assert.equal(write('انا teh الى ان شاء ', learned), 'انا teh إلى ان شاء ');
});

test('nothing is corrected without a list', () => {
  assert.equal(correctionAt('انا ', {}), null);
  assert.equal(correctionAt('', lists), null);
});
