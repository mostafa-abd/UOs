import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lookFor, looksFor } from '../shell/src/data/displays.js';
import {
  brightnessAfter,
  brightnessFrom,
  mostBrightness,
  nightState,
  pictureDefaults,
  settingsFor,
  toneOf,
  turnNight,
  warmthAt,
} from '../shell/src/data/picture.js';

const prefs = { ...pictureDefaults, brightness: 100, nightLight: 'off', nightWarmth: 40 };
const tone = (more, about = {}) =>
  toneOf({ ...prefs, ...more }, { warmth: 0, hasLamp: true, ...about });

test('beyond the lamp only the picture gets brighter', () => {
  assert.equal(tone({ extraBrightness: true, brightness: 170 }).extra, 70);
  assert.equal(tone({ extraBrightness: true, brightness: 80 }).extra, 0);
  assert.equal(tone({ brightness: 170 }).extra, 0, 'not when it is turned off');
});

test('without a lamp the picture gets darker, and never black', () => {
  assert.equal(tone({ brightness: 50 }).dim, 0);
  assert.equal(tone({ brightness: 50 }, { hasLamp: false }).dim, 35);
  assert.equal(tone({ brightness: 0 }, { hasLamp: false }).dim, 70);
  assert.equal(tone({ extraBrightness: true, brightness: 150 }, { hasLamp: false }).dim, 0);
});

test('a plain picture asks for nothing', () => {
  assert.deepEqual(tone(), {
    extra: 0,
    warmth: 0,
    tint: 0,
    contrast: 100,
    middle: 100,
    dim: 0,
    invert: false,
  });
});

test('the slider only gets longer when the graphics can do it', () => {
  assert.equal(mostBrightness({ extraBrightness: true }, true), 200);
  assert.equal(mostBrightness({ extraBrightness: true }, false), 100);
  assert.equal(mostBrightness({ extraBrightness: false }, true), 100);
});

test('the keys stop at 100% on their way', () => {
  assert.equal(brightnessAfter(95, 10, 200), 100);
  assert.equal(brightnessAfter(100, 10, 200), 110);
  assert.equal(brightnessAfter(105, -10, 200), 100);
  assert.equal(brightnessAfter(100, 10, 100), 100);
  assert.equal(brightnessAfter(195, 10, 200), 200);
  assert.equal(brightnessAfter(5, -10, 200), 0);
});

test('the lamp has the last word, except when it is at its end', () => {
  assert.equal(brightnessFrom(100, 160), 160);
  assert.equal(brightnessFrom(60, 160), 60);
  assert.equal(brightnessFrom(60, 80), 60);
});

const at = (hour, minute = 0) => new Date(2026, 11, 24, hour, minute);

test('Night Light follows the clock', () => {
  const evening = { nightLight: 'evening', nightWarmth: 40 };
  assert.deepEqual(
    [5, 6, 18, 19].map((hour) => warmthAt(evening, at(hour))),
    [40, 0, 0, 40],
  );
  assert.equal(warmthAt({ ...evening, nightLight: 'on' }, at(12)), 40);
  assert.equal(warmthAt({ ...evening, nightLight: 'off' }, at(23)), 0);
});

test('Night Light has times of its own, and a click only counts until the next one', () => {
  const own = {
    nightLight: 'own',
    nightFrom: '21:30',
    nightTo: '07:00',
    nightWarmth: 40,
    nightTurned: 0,
  };
  const warm = (hour, minute, more) => warmthAt({ ...own, ...more }, at(hour, minute)) > 0;
  assert.deepEqual(
    [warm(21, 29), warm(21, 30), warm(6, 59), warm(7, 0)],
    [false, true, true, false],
  );
  assert.deepEqual(nightState(own, at(12)), { isOn: false, at: 21 * 60 + 30 });
  assert.deepEqual(nightState(own, at(23)), { isOn: true, at: 7 * 60 });
  // Turned off at eleven in the evening: off until the morning, and on again in the next one.
  const off = turnNight(own, at(23));
  assert.equal(off.nightTurned, new Date(2026, 11, 25, 7).getTime());
  assert.equal(warm(23, 30, off), false);
  assert.ok(warmthAt({ ...own, ...off }, new Date(2026, 11, 25, 22)) > 0);
  assert.deepEqual(turnNight({ ...own, ...off }, at(23, 30)), { nightTurned: 0 });
  assert.deepEqual(turnNight({ nightLight: 'off' }, at(12)), { nightLight: 'on' });
  assert.deepEqual(turnNight({ nightLight: 'on' }, at(12)), { nightLight: 'off' });
});

const display = {
  name: 'DP-1',
  sizes: [
    [2560, 1440, [60000, 144000, 48000, 30000]],
    [1920, 1080, [60000]],
  ],
  best: [2560, 1440],
  vrr: false,
};
const look = { width: 1920, height: 1080, refresh: 60000, scale: 125, vrr: false };

test('a quality uses the real resolution and the rate that fits', () => {
  assert.deepEqual(lookFor('best', display, look), {
    ...look,
    width: 2560,
    height: 1440,
    refresh: 144000,
    vrr: false,
  });
  assert.equal(lookFor('balanced', display, look).refresh, 60000);
  assert.equal(lookFor('save', display, look).refresh, 48000);
  assert.equal(lookFor('best', display, { ...look, vrr: true }).vrr, true);
});

test('a display is only touched when something changes', () => {
  const view = { displays: [display], choice: { looks: { 'DP-1': look } } };
  assert.equal(looksFor('best', view)['DP-1'].refresh, 144000);
  const now = { ...look, width: 2560, height: 1440 };
  assert.equal(looksFor('balanced', { ...view, choice: { looks: { 'DP-1': now } } }), null);
});

test('a weak computer does not get glass by choosing "Balanced"', () => {
  assert.equal(settingsFor('balanced', { isWeak: true }).reduceGlass, true);
  assert.equal(settingsFor('balanced', { isWeak: false }).reduceGlass, false);
  assert.equal(settingsFor('save', { isWeak: false }).reduceGlass, true);
});
