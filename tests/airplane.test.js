import assert from 'node:assert/strict';
import { test } from 'node:test';
import { byHand, hasRadios, land, radiosOn, strays, takeOff } from '../shell/src/data/airplane.js';

const status = (wifi, bluetooth, mobile = null) => ({
  network: { adapter: true, wifi, mobile },
  bluetooth: { adapter: true, on: bluetooth },
});

test('a flight turns off what is on, and brings exactly that back', () => {
  const { flight, change } = takeOff(radiosOn(status(true, false, true)));
  assert.deepEqual(change, { wifi: false, mobile: false });
  assert.deepEqual(land(flight, []), { wifi: true, mobile: true });
  assert.deepEqual(land(takeOff([]).flight, []), {}, 'nothing was on, so nothing comes on');
});

test('what the user turns on during the flight stays on, also after a restart', () => {
  const { flight } = takeOff(['wifi', 'bluetooth']);
  assert.deepEqual(strays(flight, ['bluetooth']), { bluetooth: false });
  const kept = byHand(byHand(flight, 'wifi', true), 'wifi', true);
  assert.deepEqual(kept.kept, ['wifi']);
  assert.deepEqual(strays(kept, ['wifi', 'bluetooth']), { bluetooth: false });
  assert.deepEqual(land(kept, ['wifi']), { bluetooth: true });
  assert.deepEqual(byHand(kept, 'wifi', false).kept, []);
});

test('a computer with only a cable has nothing to turn off', () => {
  assert.equal(hasRadios(status(false, false)), true);
  const plain = { network: { adapter: false, wifi: true }, bluetooth: { adapter: false } };
  assert.equal(hasRadios(plain), false);
  assert.equal(hasRadios(), false);
  assert.deepEqual(radiosOn(), []);
});
