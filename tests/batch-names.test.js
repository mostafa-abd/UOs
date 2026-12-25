import assert from 'node:assert/strict';
import { test } from 'node:test';
import { newNames, problemWith, splitName, stepsOf } from '../shell/src/data/batch-names.js';

const files = (...names) => names.map((name) => ({ name, isFolder: false }));
const run = (oldNames, names) => {
  const now = [...oldNames];
  for (const { index, name } of stepsOf(oldNames, names)) {
    const other = now.findIndex(
      (one, i) => i !== index && one.toLowerCase() === name.toLowerCase(),
    );
    assert.equal(other, -1, `${name} is still taken`);
    now[index] = name;
  }
  return now;
};

test('the end of a name stays, and a folder has none', () => {
  assert.deepEqual(splitName('Plan.v2.odt'), ['Plan.v2', '.odt']);
  assert.deepEqual(splitName('Plan.v2', true), ['Plan.v2', '']);
  assert.deepEqual(splitName('.profile'), ['.profile', '']);
  const items = [...files('IMG_1.jpg', 'img_2.jpg'), { name: 'IMG.old', isFolder: true }];
  const wish = { way: 'replace', find: 'img', put: 'Trip' };
  assert.deepEqual(newNames(items, wish), ['Trip_1.jpg', 'Trip_2.jpg', 'Trip.old']);
});

test('signs in the search have no second meaning', () => {
  const wish = { way: 'replace', find: '(1)', put: '$&' };
  assert.deepEqual(newNames(files('a (1).txt', 'b1.txt'), wish), ['a $&.txt', 'b1.txt']);
});

test('text, numbers and letters', () => {
  const items = files('one.txt', 'two.md');
  const names = (wish) => newNames(items, wish);
  assert.deepEqual(names({ way: 'add', text: ' (old)' }), ['one (old).txt', 'two (old).md']);
  assert.deepEqual(names({ way: 'add', text: '1 ', where: 'before' }), ['1 one.txt', '1 two.md']);
  const count = { way: 'number', base: ' Day ', start: '9', places: '3' };
  assert.deepEqual(names(count), ['Day 009.txt', 'Day 010.md']);
  assert.deepEqual(names({ way: 'number' }), ['1.txt', '2.md']);
  const [name] = newNames(files('MY summer-trip.txt'), { way: 'case', letters: 'first' });
  assert.equal(name, 'My summer-trip.txt');
  assert.deepEqual(names({ way: 'case', letters: 'words' }), ['One.txt', 'Two.md']);
});

test('names that cannot be used are said before anything happens', () => {
  const items = files('a.txt', 'b.txt');
  assert.match(problemWith(items, ['x.txt', 'X.txt']), /Two items/);
  assert.match(problemWith(items, ['x.txt', 'c.txt'], ['C.txt']), /Two items/);
  assert.match(problemWith(items, ['.txt', 'c.txt']), /dot/);
  assert.match(problemWith(items, ['a/b.txt', 'c.txt']), /slash/);
  assert.match(problemWith(files('a'), ['']), /empty/);
  assert.match(problemWith(items, ['ص'.repeat(130), 'c.txt']), /too long/);
  assert.equal(problemWith(items, ['b.txt', 'a.txt'], ['c.txt']), '');
});

test('names go from one to the other without ever meeting', () => {
  assert.deepEqual(run(['1.txt', '2.txt', '3.txt'], ['2.txt', '3.txt', '4.txt']), [
    '2.txt',
    '3.txt',
    '4.txt',
  ]);
  assert.deepEqual(run(['a', 'b'], ['b', 'a']), ['b', 'a']);
  assert.deepEqual(run(['a', 'b', 'c'], ['b', 'c', 'a']), ['b', 'c', 'a']);
  assert.deepEqual(run(['a', 'b'], ['A', 'b']), ['A', 'b']);
  assert.deepEqual(stepsOf(['a'], ['a']), []);
});
