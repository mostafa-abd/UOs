import assert from 'node:assert/strict';
import test from 'node:test';
import {
  inkLook,
  offerText,
  paperKind,
  paperName,
  paperShape,
  pdfName,
  sortedPapers,
} from '../shell/src/data/printing.js';

test('paper has the name that people know, and the usual one comes first', () => {
  assert.equal(paperName('Letter'), 'US Letter');
  assert.equal(paperName('A4.Borderless'), 'A4, to the edge');
  assert.equal(paperName('om_small-photo_100x150mm'), 'small-photo 100x150mm');
  assert.deepEqual(sortedPapers(['Legal', 'odd', 'A5', 'A4']), ['A4', 'A5', 'Legal', 'odd']);
  assert.ok(paperShape('A4') > 1.41 && paperShape('odd') === paperShape('A4'));
});

test('only what can be drawn is printed from Files', () => {
  assert.equal(paperKind({ name: 'Bill.PDF', kind: 'document' }), 'pdf');
  assert.equal(paperKind({ name: 'cat.jpg', kind: 'picture' }), 'picture');
  assert.equal(paperKind({ name: 'cat.nef', kind: 'picture' }), '');
  assert.equal(paperKind({ name: 'main.rs' }), 'text');
  assert.equal(paperKind({ name: 'Report.docx', kind: 'document' }), '');
  assert.equal(paperKind(undefined), '');
});

test('a PDF is named after what it shows', () => {
  assert.equal(pdfName('Letter.txt'), 'Letter.pdf');
  assert.equal(pdfName('Shopping list'), 'Shopping list.pdf');
});

test('a printer that was found says where it is', () => {
  assert.equal(
    offerText({
      name: 'Jet',
      model: 'Acme Jet 5',
      place: 'Hall',
      way: 'network',
      driverless: true,
    }),
    'Acme Jet 5 · Hall · In your network',
  );
  assert.equal(
    offerText({ name: 'Jet', model: 'Jet', way: 'cable', driverless: false }),
    'Connected by cable · Needs a driver of its own',
  );
});

test('a cartridge shows its colors and says when it is low', () => {
  assert.deepEqual(inkLook({ percent: 72, colors: ['#000000'] }), {
    paint: '#000000',
    low: false,
    text: '72%',
  });
  const three = inkLook({ percent: 8, colors: ['#00FFFF', '#FF00FF', '#FFFF00'] });
  assert.ok(three.low && three.paint.startsWith('linear-gradient') && three.text === '8%, low');
  assert.equal(inkLook({ percent: null, colors: [] }).text, 'Partly full');
});
