import assert from 'node:assert/strict';
import test from 'node:test';
import { endOfNames, fitsNames } from '../shell/src/data/name-patterns.js';

const fits = (patterns, name, plain) => fitsNames(patterns, plain)?.({ name }) ?? true;

test('names fit their patterns in large and small letters', () => {
  assert.ok(fits(['*.png', '*.jpg'], 'Holiday.JPG'));
  assert.ok(!fits(['*.png'], 'png'));
  assert.ok(fits(['*.tar.gz'], 'a.b.tar.gz'));
  assert.ok(!fits(['*.tar.gz'], 'a.gz'));
  assert.ok(fits(['*.[pP][nN][gG]'], 'a.PNG'));
  assert.ok(fits(['data-?.[a-c]sv'], 'data-1.csv'));
  assert.ok(!fits(['data-?.[!a-c]sv'], 'data-1.csv'));
  assert.ok(fits(['Makefile*'], 'makefile.old'));
  assert.ok(fits(['a[b'], 'a[b'));
  assert.ok(fits(['a\\*'], 'a*') && !fits(['a\\*'], 'ab'));
});

test('no patterns and a star let everything through', () => {
  for (const patterns of [[], ['*'], ['*.png', '*.*']]) assert.equal(fitsNames(patterns), null);
  assert.ok(fits(['*.txt'], 'LICENSE', true) && !fits(['*.txt'], 'a.bin', true));
});

test('an odd pattern takes no time', () => {
  const start = performance.now();
  assert.ok(!fits(['*a'.repeat(100) + 'b'], 'a'.repeat(255)));
  assert.ok(performance.now() - start < 500);
});

test('a new file gets an end only when there is one', () => {
  assert.equal(endOfNames(['*.PNG']), '.png');
  assert.equal(endOfNames(['*.[pP][nN][gG]']), '.png');
  for (const patterns of [[], ['*'], ['*.*'], ['*.jpg', '*.jpeg'], ['*.tar.gz'], ['*.[ab]c']])
    assert.equal(endOfNames(patterns), '');
});
