import assert from 'node:assert/strict';
import test from 'node:test';
import { readLink, readNumbers, readPlace, readWay, stepText } from '../shell/src/data/map-ask.js';
import {
  distance,
  duration,
  moved,
  scaleFor,
  tilesFor,
  toPixels,
  toPlace,
  viewOf,
  zoomed,
} from '../shell/src/data/map-math.js';

const cairo = { lat: 30.0444, lon: 31.2357 };
const near = (a, b, far = 1e-4) => assert.ok(Math.abs(a - b) < far, `${a} is not ${b}`);

test('places become pixels and come back', () => {
  assert.deepEqual(toPixels({ lat: 0, lon: 0 }, 0), [128, 128]);
  const [x, y] = toPixels(cairo, 12).map((value) => Math.floor(value / 256));
  assert.deepEqual([x, y], [2403, 1689]);
  const back = toPlace(toPixels(cairo, 14.3), 14.3);
  near(back.lat, cairo.lat);
  near(back.lon, cairo.lon);
});

test('the point under the pointer stays when the map is zoomed', () => {
  const view = { ...cairo, zoom: 12 };
  const under = moved(view, 200, -120);
  const next = zoomed(view, 13.5, [200, -120]);
  const again = moved(next, 200, -120);
  near(again.lat, under.lat);
  near(again.lon, under.lon);
  assert.equal(zoomed(view, 40).zoom, 19);
});

test('the pictures cover the view, and the world goes on at its edge', () => {
  const list = tilesFor({ ...cairo, zoom: 12.4 }, 800, 600);
  assert.ok(Math.min(...list.map(({ x }) => x)) <= 0);
  assert.ok(Math.max(...list.map(({ x, size }) => x + size)) >= 800);
  assert.ok(list.every(({ tile: [zoom] }) => zoom === 12));
  const edge = tilesFor({ lat: 0, lon: 179.9, zoom: 3 }, 900, 500);
  assert.ok(
    edge.every(({ tile: [, column, row] }) => column >= 0 && column < 8 && row >= 0 && row < 8),
  );
  assert.equal(new Set(edge.map(({ key }) => key)).size, edge.length);
});

test('a view shows all places', () => {
  const giza = { lat: 29.9792, lon: 31.1342 };
  const view = viewOf([cairo, giza], 600, 400);
  for (const place of [cairo, giza]) {
    const [cx, cy] = toPixels(view, view.zoom);
    const [x, y] = toPixels(place, view.zoom);
    assert.ok(Math.abs(x - cx) <= 300 && Math.abs(y - cy) <= 200);
  }
  assert.equal(viewOf([cairo], 600, 400).zoom, 16);
});

test('lengths and times are easy to read', () => {
  assert.deepEqual([42, 854, 1240, 25400].map(distance), ['42 m', '850 m', '1.2 km', '25 km']);
  assert.deepEqual([10, 1500, 3600, 5400].map(duration), ['1 min', '25 min', '1 h', '1 h 30 min']);
  const { meters, width } = scaleFor({ ...cairo, zoom: 12 });
  assert.equal(meters, 2000);
  assert.ok(width > 40 && width <= 110);
});

test('numbers and links name places', () => {
  assert.deepEqual(readNumbers('30.05, 31.23'), {
    name: '30.05, 31.23',
    more: '',
    lat: 30.05,
    lon: 31.23,
  });
  assert.equal(readNumbers('99, 31'), null);
  assert.equal(readNumbers('10 Downing Street'), null);
  assert.deepEqual(readLink('geo:30.05,31.23?z=12'), {
    place: { name: '30.05,31.23'.replace(',', ', '), more: '', lat: 30.05, lon: 31.23 },
    zoom: 12,
  });
  assert.deepEqual(readLink('geo:0,0?q=Cairo%20Tower'), { words: 'Cairo Tower' });
  assert.equal(readLink('geo:0,0?q=30.05,31.23(Home)').place.name, 'Home');
  assert.equal(readLink('geo:'), null);
});

test('the answers of the services are read', () => {
  const tower = readPlace({
    ...{ name: 'Cairo Tower', display_name: 'Cairo Tower, Tower Street, Cairo, Egypt' },
    ...{
      lat: '30.0460',
      lon: '31.2243',
      boundingbox: ['30.0459', '30.0461', '31.2241', '31.2244'],
    },
  });
  assert.deepEqual([tower.name, tower.more], ['Cairo Tower', 'Tower Street, Cairo, Egypt']);
  assert.deepEqual(tower.box[1], { lat: 30.0461, lon: 31.2244 });
  const step = (type, modifier, name = '', exit) =>
    stepText({ maneuver: { type, modifier, exit }, name });
  assert.equal(step('turn', 'left', 'Tahrir Street'), 'Turn left onto \u2068Tahrir Street\u2069');
  assert.equal(step('roundabout', 'right', '', 2), 'Take exit 2 of the roundabout');
  assert.equal(step('something new', undefined), 'Proceed');
  const way = readWay({
    code: 'Ok',
    routes: [
      {
        ...{ distance: 1200, duration: 300, geometry: { coordinates: [[31, 30]] } },
        legs: [
          { steps: [{ distance: 5, name: '', maneuver: { type: 'arrive', location: [31, 30] } }] },
        ],
      },
    ],
  });
  assert.deepEqual(way.steps, [{ text: 'You have arrived', meters: 5, lon: 31, lat: 30 }]);
  assert.throws(() => readWay({ code: 'NoRoute' }), /No route/);
});
