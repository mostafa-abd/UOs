import assert from 'node:assert/strict';
import test from 'node:test';
import { fitsBeside } from '../shell/src/shell/beside.js';

test('a window of the shell shares the screen with apps that it does not touch', () => {
  assert.ok(fitsBeside('left', ['right']));
  assert.ok(fitsBeside('left', ['topRight', 'bottomRight']));
  assert.ok(fitsBeside('leftThird', ['rightTwoThirds']));
  assert.ok(fitsBeside('middleThird', ['leftThird', 'rightThird']));
  assert.ok(fitsBeside('top', ['bottom']));
});

test('it covers those that are in its way, or that may be anywhere', () => {
  for (const [tile, others] of [
    ['left', ['left']],
    ['left', ['right', 'none']],
    ['leftTwoThirds', ['right']],
    ['left', ['middleThird']],
    ['left', ['fill']],
    ['fill', ['right']],
    ['left', []],
    [null, ['right']],
    [undefined, ['right']],
    ['left', ['constructor']],
    ['constructor', ['right']],
  ])
    assert.equal(fitsBeside(tile, others), false, `${tile} ${others}`);
});
