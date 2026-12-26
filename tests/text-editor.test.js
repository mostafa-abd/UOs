import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  count,
  difference,
  findAll,
  History,
  nextMatch,
  readText,
  replaceAll,
  withEnd,
  writeText,
} from '../shell/src/core/text.js';

const { comingBack } = await import('../shell/src/data/text-files.js');

test('a file that is opened and saved is the same, byte for byte', () => {
  for (const raw of [
    '',
    'a',
    'a\nb\n',
    'a\r\nb\r\n',
    'a\rb',
    '\ufeffمرحبا\r\n',
    '\ufeff',
    '👋\n\n',
  ]) {
    const file = readText(raw);
    assert.equal(file.mixed, false);
    assert.ok(!file.text.includes('\r') && !file.text.startsWith('\ufeff'));
    assert.equal(writeText(file.text, file), raw);
  }
  assert.deepEqual(readText('a\r\nb\r\nc\n'), {
    text: 'a\nb\nc\n',
    end: 'CRLF',
    hasMark: false,
    mixed: true,
  });
});

test('lines and words are counted in every script', () => {
  assert.deepEqual(count(''), { lines: 1, words: 0 });
  assert.deepEqual(count('one two\n\n  three '), { lines: 3, words: 3 });
  assert.deepEqual(count('مرحبا بكم\n'), { lines: 2, words: 2 });
});

test('search takes the words as they are written', () => {
  assert.deepEqual(findAll('a.b axb A.B', 'a.b'), [0, 3, 8, 11]);
  assert.deepEqual(findAll('a.b axb A.B', 'a.b', true), [0, 3]);
  assert.deepEqual(findAll('text', ''), []);
  for (const odd of ['(', '[a', '\\', '$&', '*', 'a|b', '{1}', '^', '/', '-', '👋'])
    assert.deepEqual(findAll(`x${odd}y`, odd), [1, 1 + odd.length], odd);
  assert.deepEqual(findAll('aaaa', 'aa'), [0, 2, 2, 4]);
});

test('the next match goes around', () => {
  const places = [2, 4, 10, 12, 20, 22];
  assert.equal(nextMatch(places, 0), 0);
  assert.equal(nextMatch(places, 10), 1);
  assert.equal(nextMatch(places, 11), 2);
  assert.equal(nextMatch(places, 21), 0);
  assert.equal(nextMatch(places, 10, -1), 0);
  assert.equal(nextMatch(places, 2, -1), 2);
  assert.equal(nextMatch([], 2), -1);
});

test('replacing puts in the words as they are written', () => {
  const text = 'cat, Cat and cats';
  assert.equal(replaceAll(text, findAll(text, 'cat'), '$& dog'), '$& dog, $& dog and $& dogs');
  assert.equal(replaceAll('none', [], 'x'), 'none');
});

test('the difference of two texts is as small as it can be', () => {
  const long = 'abc\n'.repeat(5000);
  assert.equal(difference(long, long), null);
  assert.deepEqual(difference(long, `${long}x`), { at: long.length, cut: '', put: 'x' });
  const middle = `${long.slice(0, 9001)}XY${long.slice(9004)}`;
  const change = difference(long, middle);
  assert.equal(change.at, 9001);
  assert.equal(change.put, 'XY');
  assert.deepEqual(difference('aaa', 'aa'), { at: 2, cut: 'a', put: '' });
  assert.deepEqual(difference('x👋y', 'x👍y'), { at: 1, cut: '👋', put: '👍' });
});

/** Types into a text and tells its history, as the window does. */
function typing() {
  const history = new History();
  let text = '';
  return {
    history,
    get text() {
      return text;
    },
    set(next, options) {
      history.add(difference(text, next), options);
      text = next;
    },
    undo: () => (text = history.undo(text)?.text ?? text),
    redo: () => (text = history.redo(text)?.text ?? text),
  };
}

test('typing is undone in steps that make sense', () => {
  const field = typing();
  [...'hello'].forEach((_, i) => field.set('hello'.slice(0, i + 1), { time: i * 100 }));
  field.set('hello\n', { time: 600 });
  field.set('hello\nw', { time: 700 });
  field.set('hello\nwo', { time: 5000 });
  const seen = [];
  while (field.history.canUndo) seen.push(field.undo());
  assert.deepEqual(seen, ['hello\nw', 'hello\n', 'hello', '']);
  while (field.history.canRedo) field.redo();
  assert.equal(field.text, 'hello\nwo');
});

test('deleting is one step, in both directions', () => {
  const field = typing();
  field.set('abcdef', { time: 0, alone: true });
  field.set('abcde', { time: 10 });
  field.set('abcd', { time: 20 });
  field.set('bcd', { time: 5000 });
  field.set('cd', { time: 5010 });
  assert.equal(field.undo(), 'abcd');
  assert.equal(field.undo(), 'abcdef');
  assert.equal(field.undo(), '');
});

test('a new change ends what could be redone, and every way back is exact', () => {
  const field = typing();
  const letters = ['a', 'ب', '\n', '👋', ' '];
  let seed = 7;
  const random = (most) => (seed = (seed * 48271) % 2147483647) % most;
  const states = [''];
  for (let i = 0; i < 300; i++) {
    const at = random(field.text.length + 1);
    const piece = letters[random(5)].repeat(random(3));
    field.set(field.text.slice(0, at) + piece + field.text.slice(at + random(3)), { alone: true });
    if (states.at(-1) !== field.text) states.push(field.text);
  }
  for (const state of states.toReversed().slice(1)) assert.equal(field.undo(), state);
  for (const state of states.slice(1)) assert.equal(field.redo(), state);
  field.undo();
  field.set('new', { alone: true });
  assert.equal(field.history.canRedo, false);
});

test('a name without an end becomes a text file', () => {
  assert.equal(withEnd('Plan'), 'Plan.txt');
  assert.equal(withEnd('notes.md'), 'notes.md');
  assert.equal(withEnd('v1. first'), 'v1. first.txt');
});

test('unsaved text comes back once, also when its folder is opened later', () => {
  const kept = [{ id: 1, text: 'a' }, { id: 2, text: '' }, { id: 3, text: 'c' }, { id: 4 }, null];
  const ids = (...about) => comingBack(kept, ...about).map(({ id }) => id);
  assert.deepEqual(ids([], new Set()), [1, 2, 3]);
  assert.deepEqual(
    ids([1], new Set()),
    [2, 3],
    'one that is in a window does not get a second one',
  );
  assert.deepEqual(ids([1], new Set([3])), [2], 'one that was closed or saved stays away');
});
