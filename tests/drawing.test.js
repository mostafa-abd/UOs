import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  areaOf,
  around,
  dotsBetween,
  dragPart,
  even,
  flood,
  fromHue,
  grow,
  inside,
  isWithin,
  layersFor,
  onRuler,
  pack,
  Past,
  readColor,
  roomFor,
  roundDots,
  sizeOf,
  steadyAngle,
  straight,
  Stroke,
  TILE,
  tilesIn,
  together,
  toHue,
  unpack,
  whyNoSize,
} from '../shell/src/core/drawing.js';

const near = (one, other, most = 1e-6) =>
  one.forEach((value, at) =>
    assert.ok(Math.abs(value - other[at]) <= most, `${one} is not ${other}`),
  );

test('parts of a picture are put together and cut off at its edge', () => {
  assert.deepEqual(
    around(
      [
        [3.2, 4],
        [1, 9.5],
      ],
      1,
    ),
    [0, 3, 5, 8],
  );
  assert.equal(around([]), null);
  assert.deepEqual(together([0, 0, 2, 2], [5, 1, 1, 9]), [0, 0, 6, 10]);
  assert.deepEqual(together(null, [1, 2, 3, 4]), [1, 2, 3, 4]);
  assert.deepEqual(inside([-5, 90, 20, 20], 100, 100), [0, 90, 15, 10]);
  assert.equal(inside([100, 0, 5, 5], 100, 100), null);
});

test('only the squares that a part touches are kept, also the smaller ones at the edge', () => {
  const tiles = tilesIn([TILE - 1, 0, 2, 1], 300, 200);
  assert.deepEqual(
    tiles.map(({ at }) => at),
    [0, 1],
  );
  assert.deepEqual(areaOf(5, 300, 200), [256, 128, 44, 72]);
  assert.equal(tilesIn([0, 0, 300, 200], 300, 200).length, 6);
  assert.deepEqual(tilesIn([400, 0, 5, 5], 300, 200), []);
});

test('dots are smaller when they are packed, and the same afterwards', () => {
  const plain = new Uint32Array(TILE * TILE).fill(0xffffffff);
  assert.equal(sizeOf(pack(plain)), 8);
  const line = plain.slice();
  line.fill(0xff0000ff, 500, 520);
  for (const dots of [plain, line]) assert.deepEqual(unpack(pack(dots), dots.length), dots);
  const photo = Uint32Array.from({ length: 1000 }, (_, at) => at * 7919);
  assert.equal(sizeOf(pack(photo)), photo.byteLength, 'never larger than before');
  assert.deepEqual(unpack(pack(photo), 1000), photo);
});

test('the oldest steps go when there is no room, and never the last one', () => {
  const past = new Past(100);
  for (const name of ['a', 'b', 'c']) past.add({ name, bytes: 40 });
  assert.deepEqual(
    past.done.map(({ name }) => name),
    ['b', 'c'],
  );
  past.add({ name: 'large', bytes: 5000 });
  assert.equal(past.done.length, 1);
  const swap = (step) => ({ ...step, name: `${step.name}!` });
  past.go(true, swap);
  assert.deepEqual([past.canUndo, past.canRedo], [false, true]);
  assert.equal(past.go(true, swap), null);
  assert.equal(past.go(false, swap).name, 'large!!');
  past.go(true, swap);
  past.add({ name: 'new', bytes: 1 });
  assert.equal(past.canRedo, false);
});

test('it is known whether a picture is as it was saved', () => {
  const past = new Past(100);
  const swap = (step) => ({ bytes: step.bytes });
  const saved = past.mark;
  past.add({ bytes: 60 });
  assert.notEqual(past.mark, saved);
  past.go(true, swap);
  assert.equal(past.mark, saved);
  past.go(false, swap);
  const second = past.mark;
  past.add({ bytes: 60 });
  past.go(true, swap);
  assert.equal(past.mark, second, 'also when the oldest steps are gone');
  past.add({ bytes: 1 });
  assert.notEqual(past.mark, second);
});

test('a small computer gets fewer layers and steps', () => {
  assert.ok(roomFor(2).past < roomFor(8).past);
  assert.equal(layersFor(1600, 1000, roomFor(2)), 8);
  assert.equal(layersFor(6000, 4000, roomFor(2)), 2);
  assert.equal(whyNoSize(1600, 1000), '');
  for (const size of [
    [0, 5],
    [1.5, 5],
    [NaN, 5],
    [20_000, 5],
    [10_000, 10_000],
  ])
    assert.notEqual(whyNoSize(...size), '');
});

test('the steps of a stroke have the same distance and end where the pen left', () => {
  const stroke = new Stroke(5);
  const steps = [
    ...stroke.add([0, 0, 1]),
    ...stroke.add([30, 0, 1]),
    ...stroke.add([60, 0, 1]),
    ...stroke.add([60, 0, 1]),
    ...stroke.add([100, 0, 0]),
    ...stroke.end(),
  ];
  assert.equal(steps.length, 21);
  steps.forEach(([x, y], at) => near([x, y], [at * 5, 0], 0.01));
  assert.ok(steps.at(-1)[2] < 0.2 && steps[2][2] === 1, 'the pressure goes along');
  const dot = new Stroke(5);
  assert.equal([...dot.add([4, 4, 0.5]), ...dot.end()].length, 1);
});

test('a corner becomes round, and stays near the pen', () => {
  const stroke = new Stroke(1);
  const steps = [
    [0, 0, 1],
    [50, 0, 1],
    [50, 50, 1],
  ].flatMap((place) => stroke.add(place));
  steps.push(...stroke.end());
  assert.ok(steps.every(([x, y]) => x <= 50.01 && y >= -0.01));
  assert.ok(
    steps.some(([x, y]) => x > 40 && x < 48 && y > 1),
    'it bends before the corner',
  );
  near(steps.at(-1).slice(0, 2), [50, 50], 1.1);
});

test('a pencil has whole dots, as many as its size', () => {
  assert.deepEqual(roundDots(1), [[0, 0, 1]]);
  assert.deepEqual(roundDots(2), [
    [-1, -1, 2],
    [-1, 0, 2],
  ]);
  for (const size of [4, 7, 12, 25]) {
    const rows = roundDots(size);
    assert.equal(rows.length, size);
    assert.equal(Math.max(...rows.map(([, , wide]) => wide)), size);
    const all = rows.reduce((sum, [, , wide]) => sum + wide, 0);
    assert.ok(Math.abs(all - (Math.PI * size * size) / 4) < size, `${size}: ${all}`);
  }
  assert.deepEqual(dotsBetween([0, 0], [3, 1]), [
    [1, 0],
    [2, 1],
    [3, 1],
  ]);
  assert.deepEqual(dotsBetween([2, 2], [2, 2]), []);
});

test('lines are held straight, and shapes even', () => {
  near(straight([0, 0], [100, 8]), [100, 0]);
  near(straight([0, 0], [10, 12]), [11, 11], 0.01);
  assert.deepEqual(even([0, 0], [-5, 20]), [-20, 20]);
  const slope = { x: 10, y: 10, angle: Math.PI / 2 };
  const { away, place } = onRuler(slope, [14, 50]);
  near([away, ...place], [-4, 10, 50]);
  near([steadyAngle(0.02)], [0]);
  near([steadyAngle((30 * Math.PI) / 180)], [Math.PI / 6]);
});

test('a part gets larger at its corners and never turns inside out', () => {
  const part = [10, 10, 100, 50];
  assert.deepEqual(dragPart(part, 'se', [20, 10]), [10, 10, 120, 60]);
  assert.deepEqual(dragPart(part, 'nw', [200, 200]), [109, 59, 1, 1]);
  assert.deepEqual(dragPart(part, 'se', [100, 0], true), [10, 10, 200, 100]);
  assert.deepEqual(dragPart(part, 'nw', [-100, 0], true), [-90, -40, 200, 100]);
  assert.deepEqual(dragPart(part, 'e', [5, 99], true), [10, 10, 105, 50]);
  const round = [
    [0, 0],
    [10, 0],
    [10, 10],
    [0, 10],
  ];
  assert.ok(isWithin(round, [5, 5]) && !isWithin(round, [15, 5]));
});

test('a fill stops at other colors, and tolerance lets it go further', () => {
  const [white, gray, black] = [0xffffffff, 0xfff0f0f0, 0xff000000];
  const row = [white, white, gray, black, white];
  const colors = Uint32Array.from([...row, ...row, black, black, black, black, black]);
  const first = flood(colors, 5, 3, [0, 0], 0);
  assert.deepEqual([...first.mask], [1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
  assert.deepEqual(first.part, [0, 0, 2, 2]);
  assert.deepEqual(flood(colors, 5, 3, [0, 0], 10).part, [0, 0, 3, 2]);
  assert.deepEqual(flood(colors, 5, 3, [0, 0], 100).part, [0, 0, 5, 3]);
  assert.equal(flood(colors, 5, 3, [9, 0], 10), null);
  const wider = grow(first.mask, 5, 3, first.part);
  assert.deepEqual([...wider.mask], [1, 1, 1, 0, 0, 1, 1, 1, 0, 0, 1, 1, 0, 0, 0]);
  assert.deepEqual(wider.part, [0, 0, 3, 3]);
});

test('a fill goes around corners', () => {
  const plan = ['.....', '.###.', '.#.#.', '.#...', '.####'].join('');
  const colors = Uint32Array.from(plan, (sign) => (sign === '#' ? 0xff000000 : 0xffffffff));
  const { mask } = flood(colors, 5, 5, [2, 2], 0);
  assert.equal([...mask].map((one, at) => (one ? '.' : plan[at])).join(''), plan);
  assert.equal(
    mask.reduce((sum, one) => sum + one, 0),
    [...plan].filter((sign) => sign === '.').length,
  );
});

test('colors are read in every way that people write them', () => {
  assert.equal(readColor('#ABC'), '#aabbcc');
  assert.equal(readColor(' 0a7aff '), '#0a7aff');
  for (const text of ['', 'red', '#12345', '#1234567']) assert.equal(readColor(text), null);
  for (const color of ['#000000', '#ffffff', '#ff3b30', '#30d158', '#0a7aff', '#808080', '#c58bff'])
    assert.equal(fromHue(...toHue(color)), color);
});
