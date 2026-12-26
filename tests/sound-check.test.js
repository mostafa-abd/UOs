import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  keptFrom,
  levelOf,
  nextDevice,
  problemsOf,
  sameDevice,
  samples,
  voiceWords,
} from '../shell/src/data/sound-check.js';

const well = () => ({
  ...samples(),
  output: { volume: 60, muted: false },
  input: { volume: 70, muted: false },
});
const ids = (kind, facts, apps) => problemsOf(kind, facts, apps).map(({ id }) => id);

test('nothing is found when all is well', () => {
  for (const kind of ['silent', 'poor', 'voice']) assert.deepEqual(ids(kind, well()), []);
});

test('sound that does not answer comes before everything else', () => {
  for (const kind of ['silent', 'voice'])
    assert.deepEqual(ids(kind, { answers: false }), ['again']);
});

test('sound that is off or quiet is found', () => {
  assert.deepEqual(ids('silent', { ...well(), output: { volume: 40, muted: true } }), ['muted']);
  assert.deepEqual(ids('silent', { ...well(), output: { volume: 0, muted: false } }), ['muted']);
  assert.deepEqual(ids('poor', { ...well(), output: { volume: 20, muted: false } }), ['low']);
  assert.deepEqual(ids('voice', { ...well(), input: { volume: 5, muted: false } }), ['low']);
  // A stand-in for a missing device has no volume.
  assert.deepEqual(ids('silent', { ...well(), output: null }), []);
});

test('missing devices and empty plugs are found', () => {
  assert.deepEqual(ids('silent', { ...well(), outputs: [] }), ['no-output']);
  assert.deepEqual(ids('voice', { ...well(), inputs: [] }), ['no-input']);
  const outputs = well().outputs.map((one) => ({ ...one, empty: one.used }));
  assert.deepEqual(ids('silent', { ...well(), outputs }), ['empty']);
  assert.deepEqual(ids('silent', { ...well(), outputs: outputs.slice(0, 1) }), []);
});

test('an app that is turned off, or plays somewhere else, is named', () => {
  const elsewhere = [{ id: 61, serial: 151, app: 'VLC', device: 'Television' }];
  const apps = [
    { name: 'Firefox', streams: [60], volume: 0 },
    { name: 'Music', streams: [62], volume: 20 },
  ];
  assert.deepEqual(ids('silent', { ...well(), elsewhere }, apps), ['elsewhere 61', 'app Firefox']);
  assert.deepEqual(ids('poor', well(), apps), ['app Firefox', 'app Music']);
  assert.match(problemsOf('silent', { ...well(), elsewhere })[0].text, /VLC.*Television/);
});

test('Bluetooth headphones are in the wrong mode for music or for calls', () => {
  const headset = { card: 80, name: 'Buds', now: 131, music: 133, talk: 131, talks: true };
  const poor = problemsOf('poor', { ...well(), headsets: [headset] });
  assert.deepEqual([poor[0].id, poor[0].now, poor[0].next], ['headset 80', 131, 133]);
  const plays = { ...headset, now: 133, talks: false };
  assert.equal(problemsOf('voice', { ...well(), inputs: [], headsets: [plays] })[0].next, 131);
  // Another microphone is there, so nobody has to give up the good sound.
  assert.deepEqual(ids('voice', { ...well(), headsets: [plays] }), []);
});

test('every device is tried once, those with something in the plug first', () => {
  const [one, two] = well().outputs;
  const three = { key: 'card 40 3', name: 'HDMI', used: false };
  const devices = [one, { ...two, empty: true }, three];
  assert.equal(nextDevice(devices, []).name, 'HDMI');
  assert.equal(nextDevice(devices, [three]).name, 'Television');
  assert.equal(nextDevice(devices, [three, two]), null);
  assert.ok(sameDevice(two, { ...two, key: 'node 99' }) && !sameDevice(one, two));
});

test('the level and the words about it fit together', () => {
  assert.deepEqual([0, 0.001, 0.03, 0.4].map(voiceWords), ['silent', 'silent', 'quiet', 'good']);
  assert.deepEqual([levelOf(0), levelOf(1)], [0, 100]);
  assert.ok(levelOf(0.03) > 20 && levelOf(0.03) < levelOf(0.2));
});

test('an app without the right for the microphone is found', () => {
  assert.deepEqual(keptFrom('web', { microphone: 'no' }), ['microphone', 'yes', 'no']);
  assert.equal(keptFrom('web', { microphone: 'ask' }), null);
  assert.deepEqual(keptFrom('linux', { sound: false }), ['sound', true, false]);
  assert.equal(keptFrom('windows', { sound: true }), null);
});
