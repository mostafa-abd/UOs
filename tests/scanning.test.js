import assert from 'node:assert/strict';
import test from 'node:test';
import { pdfOf } from '../shell/src/core/picture-pdf.js';
import { papersFor, qualities, settle, sheetFor, wishFor } from '../shell/src/data/scanning.js';

const glass = {
  ...{ id: 'escl http://1.2.3.4/eSCL', name: 'Canon', width: 216, height: 297 },
  sources: [
    { id: 'Platen', name: 'Glass', pages: false },
    { id: 'Adf', name: 'Paper feeder', pages: true },
  ],
  modes: [
    { id: 'gray', name: 'Gray' },
    { id: 'color', name: 'Color' },
  ],
  resolutions: [75, 100, 200, 300, 600, 1200],
};
const choice = { format: 'pdf', mode: 'color', resolution: 300, paper: 'a4', source: '' };

test('only the steps that people understand are offered', () => {
  assert.deepEqual(qualities(glass.resolutions), [
    [100, 'Draft, 100 dpi'],
    [200, 'Good for reading, 200 dpi'],
    [300, 'Good for printing, 300 dpi'],
    [600, 'For photos, 600 dpi'],
  ]);
  assert.deepEqual(qualities([1200]), [[1200, '1200 dpi']]);
  assert.deepEqual(qualities([]), []);
});

test('the last choice counts as far as the scanner can do it', () => {
  assert.deepEqual(settle(glass, choice), { ...choice, source: 'Platen' });
  const small = {
    ...glass,
    modes: [{ id: 'gray', name: 'Gray' }],
    resolutions: [150],
    width: 105,
    height: 160,
  };
  assert.deepEqual(
    papersFor(small).map(([id]) => id),
    ['whole', 'photo', 'card'],
  );
  const now = settle(small, { ...choice, resolution: 600, format: 'exe', source: 'gone' });
  assert.deepEqual(now, {
    ...{ source: 'Platen', mode: 'gray', resolution: 150, paper: 'whole', format: 'pdf' },
  });
});

test('the bridge gets only what the scanner names', () => {
  assert.deepEqual(wishFor(glass, choice, '  Contract '), {
    ...{ format: 'pdf', folder: 'Documents/Scans', source: 'Platen', mode: 'color' },
    ...{ resolution: 300, width: 210, height: 297, name: 'Contract' },
  });
  const bare = { id: 'x', name: 'x', sources: [], modes: [], resolutions: [], width: 0, height: 0 };
  assert.deepEqual(wishFor(bare, { ...choice, paper: 'whole' }), {
    format: 'pdf',
    folder: 'Documents/Scans',
  });
});

test('a scanned page is as large as the paper', () => {
  const sheet = sheetFor(2480, 3508, 300);
  assert.deepEqual(sheet.page.map(Math.round), [595, 842]);
  const picture = { bytes: Uint8Array.of(255, 216, 255, 217), width: 2480, height: 3508, sheet };
  const text = new TextDecoder('latin1').decode(pdfOf([picture, picture]));
  assert.match(text, /\/Count 2 /);
  assert.match(text, /q 595\.20 0 0 841\.92 0\.00 0\.00 cm/);
});
