import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  better,
  dragCut,
  filterOf,
  fitCut,
  isChanged,
  looks,
  mirror,
  noChange,
  Past,
  scaleMark,
  sidesOf,
  turn,
  zoomFor,
} from '../shell/src/core/picture-edit.js';
import { pageFor, pdfOf } from '../shell/src/core/picture-pdf.js';

const image = { width: 400, height: 300 };
const marked = {
  ...noChange,
  cut: [10, 20, 100, 50],
  marks: [
    {
      tool: 'arrow',
      unit: 1,
      points: [
        [10, 20],
        [110, 70],
      ],
    },
  ],
};

test('a picture that is turned four times is the same again', () => {
  let edit = marked;
  for (let time = 1; time <= 4; time++) {
    edit = turn(image, edit);
    assert.equal(edit.turns, time % 4);
  }
  assert.deepEqual(edit, marked);
  const once = turn(image, marked);
  assert.deepEqual(sidesOf(image, once), [300, 400]);
  assert.deepEqual(once.cut, [230, 10, 50, 100]);
  assert.deepEqual(once.marks[0].points, [
    [280, 10],
    [230, 110],
  ]);
  assert.deepEqual(turn(image, once, false), marked);
});

test('a mirror twice changes nothing', () => {
  for (const edit of [marked, turn(image, { ...marked, angle: 5 })])
    for (const isUpright of [true, false])
      assert.deepEqual(mirror(image, mirror(image, edit, isUpright), isUpright), edit);
  assert.deepEqual(mirror(image, marked).cut, [290, 20, 100, 50]);
  assert.equal(mirror(image, { ...marked, angle: 5 }).angle, -5);
  // Both mirrors together are half a turn.
  const both = mirror(image, mirror(image, noChange), true);
  assert.deepEqual([both.turns, both.flip], [2, false]);
});

test('no corner is empty when a picture is turned a little', () => {
  assert.equal(zoomFor(400, 300, 0), 1);
  assert.equal(zoomFor(400, 300, 10), zoomFor(400, 300, -10));
  assert.ok(Math.abs(zoomFor(100, 100, 45) - Math.SQRT2) < 1e-9);
});

test('the part that is cut out stays in the picture', () => {
  const all = [400, 300];
  const cut = [100, 100, 100, 100];
  assert.deepEqual(dragCut(cut, 'move', [900, -900], all), [300, 0, 100, 100]);
  assert.deepEqual(dragCut(cut, 'se', [900, 900], all), [100, 100, 300, 200]);
  assert.deepEqual(dragCut(cut, 'nw', [900, 900], all), [184, 184, 16, 16]);
  assert.deepEqual(dragCut(cut, 'e', [20, 50], all), [100, 100, 120, 100]);
  assert.deepEqual(dragCut(cut, 'se', [40, 10], all, 1), [100, 100, 140, 140]);
  assert.deepEqual(dragCut(cut, 'se', [900, 900], all, 1), [100, 100, 200, 200]);
  assert.deepEqual(dragCut(cut, 'nw', [-50, 0], all, 2), [0, 100, 200, 100]);
  assert.deepEqual(fitCut([0, 0, 400, 300], 1), [50, 0, 300, 300]);
  assert.deepEqual(fitCut([0, 0, 400, 300], 16 / 9), [0, 38, 400, 225]);
});

test('light and filters become one filter of the canvas', () => {
  assert.equal(filterOf(noChange), 'none');
  assert.equal(filterOf({ ...noChange, light: 0.5 }), 'brightness(1.300)');
  assert.equal(filterOf({ ...noChange, color: -1, look: 'mono' }), 'saturate(0.000) grayscale(1)');
  assert.equal(looks.none[1], '');
});

test('a dark, flat picture gets lighter and stronger', () => {
  const dots = (...levels) =>
    new Uint8ClampedArray(levels.flatMap((level) => [level, level, level, 255]));
  const dark = better(dots(...Array.from({ length: 100 }, (_, at) => 20 + at * 0.6)));
  assert.ok(dark.light > 0.1 && dark.contrast > 0.1);
  assert.equal(dark.color, 0);
  const good = better(dots(...Array.from({ length: 256 }, (_, at) => at)));
  assert.ok(Math.abs(good.light) < 0.05 && good.contrast <= 0);
});

test('steps go back and forth', () => {
  const past = new Past();
  assert.ok(!past.canUndo && !isChanged(past.now));
  past.add({ ...noChange, light: 0.2 });
  past.add({ ...noChange, light: 0.2 });
  past.add({ ...noChange, light: 0.4 });
  past.go(-1);
  assert.equal(past.now.light, 0.2);
  assert.ok(past.canRedo && past.canUndo);
  past.add({ ...noChange, light: 0.6 });
  assert.ok(!past.canRedo);
  past.go(-9);
  assert.equal(past.now, noChange);
  assert.deepEqual(scaleMark(marked.marks[0], [10, 20], 0.5).points, [
    [0, 0],
    [50, 25],
  ]);
});

test('a PDF has one page for each picture, and its table is right', () => {
  const bytes = new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 1, 2, 3]);
  const file = Buffer.from(
    pdfOf([
      { bytes, width: 40, height: 30 },
      { bytes, width: 30, height: 40 },
    ]),
  );
  const text = file.toString('latin1');
  assert.ok(text.startsWith('%PDF-1.4\n') && text.endsWith('%%EOF\n'));
  assert.match(text, /\/Count 2 \/Kids \[3 0 R 6 0 R\]/);
  const table = Number(/startxref\n(\d+)/.exec(text)[1]);
  assert.ok(text.slice(table).startsWith('xref\n0 9\n'));
  const places = [...text.slice(table).matchAll(/^(\d{10}) 00000 n /gm)].map(([, at]) =>
    Number(at),
  );
  places.forEach((at, index) => assert.ok(text.slice(at).startsWith(`${index + 1} 0 obj\n`)));
  assert.deepEqual(pageFor(400, 300).page, [842, 595]);
  assert.equal(pageFor(10, 10).size[0], 15);
});
