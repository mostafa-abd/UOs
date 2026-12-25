import assert from 'node:assert/strict';
import test from 'node:test';
import { qrModules } from '../shell/src/art/qr.js';
import { readQr, repair } from '../shell/src/data/qr-read.js';

/** A picture of the modules, somewhere on a screen, turned and in any two colors. */
function pictureOf(modules, { zoom = 4, turn = 0, colors = [20, 240], change } = {}) {
  const size = modules.length;
  const side = Math.ceil(size * zoom * 1.6) + 40;
  const data = new Uint8ClampedArray(side * side * 4);
  const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
  for (let y = 0; y < side; y++)
    for (let x = 0; x < side; x++) {
      const [dx, dy] = [x - side / 2, y - side / 2];
      const i = Math.floor((dx * cos + dy * sin) / zoom + size / 2);
      const j = Math.floor((dy * cos - dx * sin) / zoom + size / 2);
      const isDark = Boolean(modules[j]?.[i]) !== Boolean(change?.(i, j));
      data.fill(colors[isDark ? 0 : 1], (y * side + x) * 4, (y * side + x) * 4 + 3);
    }
  return { data, width: side, height: side };
}

const link = 'https://universal-os.example/a/page?with=words';

test('codes on the screen are read', () => {
  assert.equal(readQr(pictureOf(qrModules(link))), link);
  assert.equal(readQr(pictureOf(qrModules('مرحبا'), { zoom: 3 })), 'مرحبا');
  assert.equal(
    readQr(pictureOf(qrModules('WIFI:T:WPA;S:Home;P:x;;'), { zoom: 7.3 })),
    'WIFI:T:WPA;S:Home;P:x;;',
  );
  const long = `${link}&${'more '.repeat(30)}`;
  assert.equal(readQr(pictureOf(qrModules(long), { zoom: 4 })), long);
});

test('also when they are turned, light on dark, or damaged', () => {
  const modules = qrModules(link);
  assert.equal(readQr(pictureOf(modules, { zoom: 6, turn: 0.2 })), link);
  assert.equal(readQr(pictureOf(modules, { turn: Math.PI / 2 })), link);
  assert.equal(readQr(pictureOf(modules, { colors: [250, 30] })), link);
  const change = (i, j) => i > 14 && i < 18 && j > 14 && j < 18;
  assert.equal(readQr(pictureOf(modules, { change })), link);
});

test('nothing is found where nothing is', () => {
  assert.equal(readQr(pictureOf([[true, false, true]])), null);
  const modules = qrModules(link);
  assert.equal(
    readQr(pictureOf(modules, { change: (i, j) => i > 10 && j > 10 && (i * j) % 3 })),
    null,
  );
  const block = [...Array(20).keys()];
  assert.equal(repair(block, 10), false);
});
