import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import {
  describePart,
  newsOf,
  question,
  remediesOf,
  remedyName,
  stepName,
  summary,
} from '../shell/src/data/drivers.js';

const part = (more) => ({
  id: 'pci-1',
  kind: 'wifi',
  name: 'Some Wi-Fi',
  why: '',
  state: 'works',
  driver: 'iwlwifi',
  version: null,
  remedy: null,
  asks: false,
  megabytes: null,
  ...more,
});
const wants = (remedy, asks, megabytes) =>
  part({ state: 'needs', why: 'firmware', remedy, asks, megabytes });

test('a part says what it is, how it is and which driver it has', () => {
  const row = describePart(part(), { kernel: '6.12.57+deb13-amd64' });
  assert.equal(row.kind, 'Wi-Fi');
  assert.equal(row.state, 'Works');
  assert.equal(row.driver, 'iwlwifi · Linux 6.12.57');
  assert.equal(row.go, null);
  assert.equal(describePart(part({ version: '1.2' })).driver, 'iwlwifi · 1.2');
  assert.equal(describePart(part({ driver: null })).driver, '');
});

test('there is a button exactly when something can be done', () => {
  assert.equal(describePart(wants('firmware:firmware-realtek', false, 3)).go, 'Fix');
  assert.equal(describePart(part({ state: 'none', why: 'unknown' })).go, null);
});

test('what the bridge can say has words here', () => {
  const source = ['drivers', 'driver_calls'].map(
    (name) =>
      readFileSync(new URL(`../system/src/${name}.rs`, import.meta.url), 'utf8').split(
        '#[cfg(test)]',
      )[0],
  );
  const words = readFileSync(new URL('../shell/src/data/drivers.js', import.meta.url), 'utf8');
  for (const why of [
    'firmware',
    'broadcom',
    'b43',
    'nvidia',
    'nvidia-old',
    'nvidia-new',
    'kernel',
    'refused',
    'restart',
    'camera',
    'libcamera',
    'printing',
    'fingerprint',
    'fingerprint-unknown',
    'switch',
    'off',
    'no-firmware',
    'stuck',
    'unknown',
    'no-output',
    'muted',
  ]) {
    assert.ok(
      source.some((text) => text.includes(`"${why}"`)),
      `${why} is used`,
    );
    assert.ok(new RegExp(`^  '?${why}'?: \\[`, 'm').test(words), `${why} has words`);
  }
});

test('the top of the pane names the worst first', () => {
  const none = part({ state: 'none' });
  const better = part({ state: 'better' });
  assert.equal(summary([part()]), 'Everything works');
  assert.equal(summary([part(), none]), '1 part has no driver');
  assert.equal(summary([none, better, better]), '2 parts can be improved');
  assert.equal(summary([none, better, wants('kernel')]), '1 part requires something');
});

test('a remedy for two parts is done once', () => {
  const both = [
    wants('firmware:firmware-realtek', false, 3),
    wants('firmware:firmware-realtek', false, 3),
  ];
  assert.equal(remediesOf(both).length, 1);
  assert.deepEqual(remediesOf([part()]), []);
});

test('one question names everything, its size and who made it', () => {
  const { title, text } = question(
    remediesOf([wants('nvidia', true, 270), wants('broadcom', true, 60)]),
  );
  assert.equal(title, 'Install the driver of NVIDIA and the driver of Broadcom?');
  assert.match(text, /not open source/);
  assert.match(text, /330 MB/);
  assert.doesNotMatch(question([{ remedy: 'printing', megabytes: 12 }]).text, /open source/);
});

test('names and steps are never empty', () => {
  assert.equal(remedyName('firmware:firmware-realtek'), 'firmware (firmware-realtek)');
  assert.equal(stepName('something new'), 'Working…');
});

test('news are said once', () => {
  const work = { running: false, failed: [], done: [], restart: false, needsKey: false };
  const parts = [
    part({
      kind: 'graphics',
      name: 'GeForce',
      state: 'better',
      why: 'nvidia',
      remedy: 'nvidia',
      asks: true,
    }),
  ];
  const [first, ...more] = newsOf({ parts, work }, []);
  assert.match(first.text, /GeForce/);
  assert.equal(more.length, 0);
  assert.deepEqual(newsOf({ parts, work }, [first.key]), []);
  assert.deepEqual(newsOf({ parts, work: { ...work, running: true } }, []), []);
  assert.deepEqual(newsOf({ parts, work: null }, []), [], 'nothing in a live system');
  // What did not work is not offered again.
  const [failed, ...rest] = newsOf({ parts, work: { ...work, failed: ['nvidia'] } }, []);
  assert.match(failed.text, /the driver of NVIDIA/);
  assert.equal(rest.length, 0);
  assert.match(newsOf({ parts: [], work: { ...work, restart: true } }, [])[0].text, /restart/);
});
