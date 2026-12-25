import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addCopy } from '../shell/src/data/clipboard.js';
import { findSigns, groupsOf, withTone } from '../shell/src/shell/insert-panel.js';

const signs = (kind, query) => findSigns(kind, query).map(({ sign }) => sign);

test('emoji are found by name, by other words and in Arabic', () => {
  assert.equal(signs('emoji', 'pizza')[0], '🍕');
  assert.ok(signs('emoji', 'lol').includes('😂'));
  assert.ok(signs('emoji', 'ضحك').includes('😂'));
  assert.ok(signs('emoji', 'egypt').includes('🇪🇬'));
  assert.deepEqual(signs('emoji', '  '), []);
  assert.deepEqual(signs('emoji', 'nothing like that'), []);
});

test('the newest emoji are there, each of them once', () => {
  assert.ok(signs('emoji', 'orca').includes('\u{1FACD}'));
  const all = groupsOf('emoji').flatMap(({ signs: some }) => some.map(({ sign }) => sign));
  assert.equal(new Set(all).size, all.length);
});

test('symbols and faces are read whole', () => {
  assert.equal(signs('symbols', 'copyright')[0], '©');
  assert.ok(signs('symbols', 'pound').includes('ج.م'));
  assert.equal(signs('faces', 'shrug')[0], '¯\\_(ツ)_/¯');
  assert.ok(signs('faces', 'flip')[0].endsWith('┻━┻'));
  for (const kind of ['emoji', 'symbols', 'faces'])
    for (const { signs: all } of groupsOf(kind))
      for (const { sign, words } of all) assert.ok(sign && words, `${kind}: ${sign} ${words}`);
});

test('the colour of the skin goes where it belongs', () => {
  const [hand] = findSigns('emoji', 'waving hand');
  assert.equal(withTone(hand, 3), '👋🏽');
  assert.equal(withTone(hand, 0), '👋');
  const [health] = findSigns('emoji', 'woman health worker');
  assert.equal(withTone(health, 1), '👩🏻‍⚕️');
  const [pizza] = findSigns('emoji', 'pizza');
  assert.equal(withTone(pizza, 3), '🍕');
});

test('what was copied is there once, the newest first, and pinned things stay', () => {
  let list = [];
  for (let id = 1; id <= 3; id++) list = addCopy(list, ['a', 'b', 'a'][id - 1], id);
  assert.deepEqual(
    list.map(({ text }) => text),
    ['a', 'b'],
  );
  list[1].pinned = true;
  for (let id = 10; id < 50; id++) list = addCopy(list, String(id), id);
  assert.equal(list.length, 26);
  assert.ok(list.some(({ text }) => text === 'b'));
  assert.equal(addCopy(list, '  \n', 99), list);
});
