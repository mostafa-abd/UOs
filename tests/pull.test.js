import assert from 'node:assert/strict';
import test from 'node:test';
import { makePull, scrollsAside } from '../shell/src/core/pull.js';

test('two fingers sideways pull the page before in', () => {
  const pull = makePull(() => true);
  assert.equal(pull.move(-10, 1), null, 'not clear yet');
  const start = pull.move(-40, 2);
  assert.deepEqual([start.way, start.part, start.isDone], [-1, 0.25, false]);
  assert.equal(pull.move(30, 0).part, 0.1, 'the arrow goes back with the fingers');
  assert.equal(pull.move(-500, 0).isDone, true);
  assert.equal(pull.move(-500, 0), null, 'once only, whatever still comes');
  pull.end();
  assert.equal(pull.move(60, 0).way, 1);
});

test('scrolling down stays scrolling, also when the fingers slip to the side', () => {
  const pull = makePull(() => true);
  assert.equal(pull.move(-12, 30), null);
  assert.equal(pull.move(-300, 0), null);
});

test('it asks once whether the window can go there', () => {
  let asked = 0;
  const pull = makePull((way, target) => (asked++, way > 0 && target === 'list'));
  assert.equal(pull.move(-50, 0, 'list'), null);
  assert.equal(pull.move(-50, 0, 'list'), null);
  pull.end();
  assert.ok(pull.move(50, 0, 'list'));
  assert.equal(asked, 2);
});

test('a list that can scroll to that side comes first', () => {
  const window = { parentElement: null, scrollWidth: 500, clientWidth: 500 };
  const list = { parentElement: window, scrollWidth: 900, clientWidth: 400, scrollLeft: 0 };
  const row = { parentElement: list, scrollWidth: 50, clientWidth: 50 };
  const styles = (direction) => () => ({ overflowX: 'auto', direction });
  assert.equal(scrollsAside(row, window, -1, styles('ltr')), false, 'it is at its start');
  assert.equal(scrollsAside(row, window, 1, styles('ltr')), true);
  list.scrollLeft = 500;
  assert.equal(scrollsAside(row, window, -1, styles('ltr')), true);
  assert.equal(scrollsAside(row, window, 1, styles('ltr')), false);
  // From right to left it starts at the right end.
  list.scrollLeft = 0;
  assert.equal(scrollsAside(row, window, 1, styles('rtl')), false);
  assert.equal(scrollsAside(row, window, -1, styles('rtl')), true);
  assert.equal(
    scrollsAside(row, window, 1, () => ({ overflowX: 'hidden' })),
    false,
  );
});
