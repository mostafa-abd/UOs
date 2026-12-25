import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import { findCities } from '../shell/src/data/cities.js';
import { readForecast, readSky } from '../shell/src/data/weather.js';

// The country decides how dates and numbers are written.
prefs.region = 'EG';

const at = (day, hour) => new Date(2026, 11, day, hour);
const step = (date, degrees, code, later = {}) => ({
  time: date.toISOString(),
  data: {
    instant: {
      details: {
        air_temperature: degrees,
        relative_humidity: 37.2,
        dew_point_temperature: 0.1,
        wind_speed: 10,
        wind_from_direction: 350,
        cloud_area_fraction: 100,
        ultraviolet_index_clear_sky: 6.4,
      },
    },
    ...later,
    next_1_hours: { summary: { symbol_code: code }, details: {} },
  },
});

test('the forecast of the service becomes hours and days', () => {
  const series = Array.from({ length: 48 }, (_, i) =>
    step(at(1, 8 + i), 10 + (i % 24), i === 4 ? 'rain' : 'clearsky_day'),
  );
  const view = readForecast(series, at(1, 9));
  assert.equal(view.now, 11);
  assert.equal(view.condition, 'Clear');
  assert.equal(view.hours.length, 6);
  assert.equal(view.hours[0][0], 'Now');
  assert.match(view.hours[1][0], /^10\sAM$/);
  assert.deepEqual(view.days[0], ['rain', 11, 25]);
  assert.equal(view.days.length, 3);
  assert.deepEqual(view.cards[1], ['wind', 'Wind', '36 km/h', 'From the north.']);
  assert.match(view.cards[0][3], /^High/);
});

test('every kind of sky has words and a picture', () => {
  assert.deepEqual(readSky('clearsky_night'), { text: 'Clear', icon: 'moon' });
  assert.deepEqual(readSky('partlycloudy_day'), { text: 'Partly cloudy', icon: 'cloudSun' });
  assert.deepEqual(readSky('heavysnow'), { text: 'Heavy snow', icon: 'cloud' });
  assert.equal(readSky('lightrainshowersandthunder_day').text, 'Light rain showers and thunder');
  assert.equal(readSky().text, 'Cloudy');
});

test('cities are found by the start of their name, without accents too', () => {
  assert.deepEqual(findCities('cairo')[0], {
    name: 'Cairo',
    country: 'Egypt',
    lat: 30.04,
    lon: 31.24,
  });
  assert.equal(findCities('malmo')[0].name, 'Malmö');
  assert.ok(findCities('egypt').every(({ country }) => country === 'Egypt'));
  assert.deepEqual(findCities('c'), []);
  for (const { lat, lon } of findCities('an', 500)) {
    assert.ok(Math.abs(lat) <= 90 && Math.abs(lon) <= 180);
  }
});
