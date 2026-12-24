import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  kinds,
  moveKind,
  orderOf,
  pathOf,
  problemOf,
  reading,
  remember,
  sampleNews,
  shownKinds,
  SPAN,
  topOf,
} from '../shell/src/data/monitor.js';

const all = Object.keys(kinds);

test('every kind is in the order once, whatever was saved', () => {
  assert.deepEqual(orderOf([]), all);
  const order = orderOf(['disk', 'gone', 'disk', 'memory']);
  assert.deepEqual(order.slice(0, 2), ['disk', 'memory']);
  assert.deepEqual([...order].sort(), [...all].sort());
});

test('a kind moves by one place and stays inside the list', () => {
  assert.deepEqual(moveKind(['a', 'b', 'c'], 'c', -1), ['a', 'c', 'b']);
  assert.deepEqual(moveKind(['a', 'b', 'c'], 'a', 1), ['b', 'a', 'c']);
  assert.deepEqual(moveKind(['a', 'b', 'c'], 'a', -1), ['a', 'b', 'c']);
});

test('what the computer cannot tell is not shown and has a reason', () => {
  const sources = { graphics: false, graphicsProblem: 'Why', temperature: false, battery: true };
  const shows = ['graphics', 'battery', 'temperature', 'memory'];
  assert.deepEqual(shownKinds([], shows, sources), ['memory', 'battery']);
  assert.equal(problemOf('graphics', sources), 'Why');
  assert.ok(problemOf('temperature', sources));
  assert.equal(problemOf('battery', sources), '');
  assert.equal(problemOf('processor', sources), '');
  // Before the computer has answered, nothing is missing.
  assert.equal(problemOf('graphics', null), '');
});

test('readings are short', () => {
  const news = {
    processor: 12.4,
    memory: { used: 2.1e9, all: 4.2e9 },
    network: { down: 1_240_000, up: 300 },
    disk: { read: 0, written: 52_000 },
    temperature: 54,
    battery: { watts: 8.44, charging: true },
  };
  assert.deepEqual(reading('processor', news).lines, ['12%']);
  assert.equal(reading('memory', news).text, '50%');
  assert.equal(reading('memory', news).about, '2.1 GB of 4.2 GB');
  assert.deepEqual(reading('network', news).lines, ['↑ 0 KB/s', '↓ 1.2 MB/s']);
  assert.deepEqual(reading('disk', news).lines, ['R 0 KB/s', 'W 52 KB/s']);
  assert.equal(reading('temperature', news).text, '54°');
  assert.equal(reading('battery', news).text, '8.4 W');
  assert.equal(reading('graphics', news), null);
  assert.equal(reading('processor', undefined), null);
});

test('a graph without an end grows with the most that was seen', () => {
  assert.equal(topOf('processor', []), 100);
  assert.equal(topOf('network', [{ values: [10, 20] }]), 100_000);
  assert.equal(topOf('network', [{ values: [10, 5e6] }, { values: [1, 2] }]), 5e6);
});

test('only the last minutes are remembered', () => {
  let past = [];
  for (let at = 0; at <= SPAN * 2; at += 5000) past = remember(past, {}, at);
  assert.equal(past.length, SPAN / 5000);
  assert.equal(past.at(-1).at, SPAN * 2);
});

test('a graph ends now, and a pause leaves a hole', () => {
  const box = { now: 60_000, span: 60_000, top: 100, width: 60, height: 10 };
  const points = [
    [0, 0],
    [10_000, 100],
    [50_000, 50],
    [60_000, 200],
  ];
  assert.equal(pathOf(points, box), 'M0.0 10.0L10.0 0.0M50.0 5.0L60.0 0.0');
  assert.match(
    pathOf(points, { ...box, isArea: true }),
    /^M0\.0 10\.0L10\.0 0\.0L10\.0 10L0\.0 10Z/,
  );
  assert.equal(pathOf([[60_000, 1]], box), '');
});

test('the sample has every kind', () => {
  const news = sampleNews(1e12);
  for (const kind of all) assert.ok(reading(kind, news), kind);
});
