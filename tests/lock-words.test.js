import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { makeDictionary } from '../shell/src/core/language.js';
import { lockTexts, lockWords } from '../shell/src/data/lock-words.js';

const root = new URL('../', import.meta.url);
const folders = ['universal-os-lock', 'universal-os-keeper'];
const shared = readFileSync(new URL('system/src/pin_rule.rs', root), 'utf8');
const code = [shared]
  .concat(
    folders.flatMap((name) => {
      const folder = new URL(`system/src/bin/${name}/`, root);
      const files = readdirSync(folder).filter((file) => file.endsWith('.rs'));
      return files.map((file) => readFileSync(new URL(file, folder), 'utf8'));
    }),
  )
  .join('\n')
  // The names of what is put in are not a part of the text.
  .replace(/\{\w+\}/g, '{}');

test('every text of the locked screen is still in its programs', () => {
  const parts = { 'The password is not correct': 'is not correct' };
  for (const text of lockTexts) assert.ok(code.includes(parts[text] ?? text), text);
});

test('Arabic has a word for every text of the locked screen', () => {
  const { words } = JSON.parse(readFileSync(new URL('shell/languages/ar.json', root), 'utf8'));
  const look = makeDictionary('ar', words);
  const own = lockWords((text) => look(text) ?? text, ['Arabic', 'Unknown Layout']);
  for (const text of lockTexts) assert.match(own[text] ?? '', /[\u0621-\u064a]/, text);
  assert.equal(own['Unknown Layout'], undefined);
  for (const [text, word] of Object.entries(own))
    assert.equal(word.includes('{}'), text.includes('{}'), text);
  assert.equal(own['{} new messages'], 'رسائل جديدة: {}');
});

test('English needs no list', () => {
  assert.deepEqual(
    lockWords((text) => text, ['English (US)']),
    {},
  );
});
