import assert from 'node:assert/strict';
import test from 'node:test';
import {
  chosenFrom,
  inkFont,
  isPlain,
  lookStyle,
  readLook,
  spaceOf,
} from '../shell/src/data/font-look.js';

test('only what can be right is taken from what was saved', () => {
  assert.deepEqual(readLook(null), {});
  const wrong = {
    family: 3,
    weight: 5000,
    size: '20',
    color: 'red;x:y',
    features: 'tnum',
    italic: 1,
  };
  assert.deepEqual(readLook(wrong), {});
  const look = {
    family: 'Amiri',
    weight: 700,
    size: 20,
    color: '#ff9500',
    features: ['tnum', 'tnum', 'kern', 4],
  };
  assert.deepEqual(readLook(look), { ...look, features: ['tnum'] });
  assert.equal(isPlain({ spacing: 0, ligatures: true, underline: false }), true);
});

test('a look becomes a style that cannot leave its place', () => {
  assert.equal(lookStyle({}), '');
  assert.equal(
    lookStyle({ family: 'A";x:y', underline: true, strike: true, spacing: 5, ligatures: false }),
    'font-family:"A\\22 ;x:y",var(--font);text-decoration:underline line-through;letter-spacing:0.05em;font-variant-ligatures:none',
  );
  assert.equal(lookStyle({ features: ['tnum', 'ss01'] }), 'font-feature-settings:"tnum","ss01"');
});

test('the panel offers what somebody can choose and not what every font needs', () => {
  assert.deepEqual(chosenFrom(['ss02', 'kern', 'liga', 'zero', 'cv01', 'ss00', 'tnum']), [
    ...['tnum', 'zero', 'cv01', 'ss02'],
  ]);
});

test('text on a picture gets the same letters', () => {
  assert.equal(inkFont({}, 20, 'Inter', 600), '600 20px Inter');
  assert.equal(
    inkFont({ family: 'Noto Serif', weight: 700, italic: true, size: 99 }, 20, 'Inter'),
    'italic 700 20px "Noto Serif", Inter',
  );
  assert.equal(spaceOf({ spacing: 10 }, 20), '2px');
  assert.equal(spaceOf(undefined, 20), '0px');
});
