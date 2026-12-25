import assert from 'node:assert/strict';
import { test } from 'node:test';
import { landscapes, numbers } from '../shell/src/art/landscapes.js';

/** A canvas that only checks what it is given. A browser throws at such mistakes too. */
function canvas() {
  const check = (name) => (values) =>
    values.forEach((value) => {
      if (typeof value === 'number') assert.ok(Number.isFinite(value), name);
      if (typeof value === 'string') assert.ok(!/NaN|undefined/.test(value), `${name} ${value}`);
    });
  const gradient = {
    addColorStop(at, color) {
      assert.ok(at >= 0 && at <= 1);
      assert.match(color, /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/);
    },
  };
  const calls = [];
  const context = new Proxy(
    {},
    {
      get(target, name) {
        if (name === 'canvas') return element;
        return (...values) => {
          check(name)(values);
          calls.push(name);
          return gradient;
        };
      },
      set(target, name, value) {
        check(name)([value]);
        return true;
      },
    },
  );
  const element = { width: 0, height: 0, calls, getContext: () => context };
  return element;
}

test('every wallpaper can be drawn in every shape, by day and by night', () => {
  globalThis.document = { createElement: canvas };
  for (const [id, { name, draw }] of Object.entries(landscapes))
    for (const [width, height] of [
      [320, 200],
      [1920, 1080],
      [800, 1280],
    ])
      for (const dark of [false, true]) {
        const one = canvas();
        draw(one, width, height, dark);
        assert.ok(name && one.calls.length, id);
        assert.deepEqual([one.width, one.height], [width, height]);
      }
  delete globalThis.document;
});

test('a wallpaper looks the same every time', () => {
  const [one, two] = [numbers(7), numbers(7)];
  const row = Array.from({ length: 50 }, one);
  assert.deepEqual(row, Array.from({ length: 50 }, two));
  assert.ok(row.every((value) => value > 0 && value < 1) && new Set(row).size === 50);
});
