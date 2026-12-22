import assert from 'node:assert/strict';
import { test } from 'node:test';

/** Loads the preferences as if the page had this address on a computer with this many cores. */
async function reduceGlassWith(search, cores) {
  Object.defineProperty(globalThis, 'location', { value: { search }, configurable: true });
  Object.defineProperty(globalThis, 'navigator', {
    value: { hardwareConcurrency: cores },
    configurable: true,
  });
  const { defaults } = await import(`../shell/src/core/prefs.js?${cores}${search.slice(1)}`);
  return defaults.reduceGlass;
}

test('the glass is reduced only when two cores have to draw everything', async () => {
  assert.equal(await reduceGlassWith('?graphics=software', 2), true);
  assert.equal(await reduceGlassWith('?graphics=software', 4), false);
  assert.equal(await reduceGlassWith('?graphics=hardware', 2), false);
  assert.equal(await reduceGlassWith('', 2), false);
});
