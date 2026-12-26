import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  folders,
  reachText,
  seesPictures,
  withPictures,
  withPlace,
} from '../shell/src/data/app-files.js';

const some = (...places) => ({ reach: 'some', places });

test('the reach of an app is said in few words', () => {
  assert.equal(reachText({ reach: 'all' }), 'All files');
  assert.equal(reachText({ reach: 'none', places: [] }), 'Only the files that you open with it');
  assert.equal(reachText(some('pictures', '~/Work/Plans')), 'Pictures, Work/Plans');
  assert.equal(
    reachText(some('pictures', 'music', 'videos', 'desktop')),
    'Pictures, Music and more',
  );
});

test('Pictures can be taken away, and the other folders stay', () => {
  const rest = withPictures({ reach: 'all', places: [] }, false);
  assert.equal(rest.reach, 'some');
  assert.equal(rest.places.length, folders.length - 1);
  assert.equal(seesPictures(rest), false);
  assert.deepEqual(withPictures(some('pictures', '~/Pictures/Camera'), false), {
    reach: 'none',
    places: [],
  });
  assert.deepEqual(withPictures(some('music'), true), some('pictures', 'music'));
  assert.deepEqual(withPictures({ reach: 'none', places: [] }, true), some('pictures'));
  assert.equal(seesPictures(some('~/Pictures/Camera')), true);
});

test('the last folder that goes leaves only what is opened by hand', () => {
  assert.deepEqual(withPlace(some('music'), 'music', false), { reach: 'none', places: [] });
  assert.deepEqual(withPlace(some('music'), '~/Work', true), some('music', '~/Work'));
  assert.deepEqual(withPlace(some('music'), 'music', true), some('music'));
});
