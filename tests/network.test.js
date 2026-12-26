import assert from 'node:assert/strict';
import test from 'node:test';
import {
  bandOf,
  dnsServers,
  doorName,
  lastUsed,
  safetyOf,
  speedText,
  speedWords,
} from '../shell/src/data/network.js';

test('a speed is said as people say it, with what it is good for', () => {
  assert.equal(speedText(94.23), '94.2 Mbit/s');
  assert.equal(speedText(312.7), '313 Mbit/s');
  assert.equal(
    speedWords({ down: 94, up: 24, delay: 23 }),
    'Enough for films in 4K, video calls and games with others.',
  );
  assert.equal(speedWords({ down: 2, up: 0.3, delay: 300 }), 'Enough for films in low resolution.');
  assert.equal(
    speedWords({ down: 0.2, up: 0.1, delay: 900 }),
    'Enough for messages and simple pages.',
  );
});

test('radio channels and protection have plain words', () => {
  assert.equal(bandOf('2437'), '2.4 GHz');
  assert.equal(bandOf('5180'), '5 GHz');
  assert.equal(bandOf('6115'), '6 GHz');
  assert.equal(bandOf(undefined), '');
  assert.match(safetyOf('--'), /^None/);
  assert.match(safetyOf('WEP'), /easy to break/);
  assert.equal(safetyOf('WPA2 WPA3'), 'WPA2 WPA3');
});

test('programs that wait are named by their app', () => {
  assert.equal(
    doorName({ app: 'org.prismlauncher.PrismLauncher', program: 'java', port: 1 }),
    'PrismLauncher',
  );
  assert.equal(doorName({ app: null, program: 'smbd', port: 445 }), 'smbd');
  assert.equal(doorName({ app: null, program: null, port: 445 }), 'Port 445');
});

test('a network says when it was used', () => {
  const now = 1_798_000_000;
  assert.equal(lastUsed(0, now), 'Never used');
  assert.equal(lastUsed(now - 100, now), 'Used today');
  assert.equal(lastUsed(now - 90_000, now), 'Used yesterday');
  assert.equal(lastUsed(now - 5 * 86_400, now), 'Used 5 days ago');
  assert.equal(lastUsed(now - 90 * 86_400, now), 'Used 3 months ago');
});

test('every DNS server of the menu is known to the helper', async () => {
  const { readFile } = await import('node:fs/promises');
  const names = await readFile('system/src/bin/universal-os-warden/names.rs', 'utf8');
  for (const [id] of dnsServers.filter(([id]) => id && id !== 'own'))
    assert.ok(names.includes(`"${id}" =>`), id);
});
