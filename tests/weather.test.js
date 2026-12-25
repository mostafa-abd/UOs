import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findCities } from '../shell/src/data/cities.js';
import { sunTimes } from '../shell/src/data/sun.js';
import { readDays, readForecast, readSky } from '../shell/src/data/weather.js';
import { feelsLike, heat, rainfall, speed } from '../shell/src/data/weather-units.js';
import { prefs } from '../shell/src/core/prefs.js';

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
        air_pressure_at_sea_level: 1017.6,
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

test('the days have their hours, and rain is counted once', () => {
  const rain = (time, hours, amount) => {
    const one = step(time, 10, 'rain');
    if (hours === 6) delete one.data.next_1_hours;
    else one.data.next_1_hours.details = { precipitation_amount: amount };
    one.data.next_6_hours = {
      summary: { symbol_code: 'rain' },
      details: { precipitation_amount: hours === 6 ? amount : 99 },
    };
    return one;
  };
  const series = [rain(at(1, 21), 1, 1), rain(at(1, 22), 1, 0.5), rain(at(1, 23), 1, 0)];
  series.push(rain(at(2, 0), 6, 4), rain(at(2, 6), 6, 0));
  const days = readDays(series, at(1, 21));
  assert.deepEqual(
    days.map(({ wet, steps }) => [wet, steps.length]),
    [
      [1.5, 3],
      [4, 2],
    ],
  );
  assert.deepEqual(days[0].steps[0], {
    ...{ time: 'Now', text: 'Rain', icon: 'rain', heat: 10, wet: 1, wind: 10 },
  });
});

test('Fahrenheit comes with miles and inches', () => {
  assert.deepEqual(
    [heat(20.4), speed(10), rainfall(2.34), rainfall(12.6)],
    [20, '36 km/h', '2.3 mm', '13 mm'],
  );
  prefs.region = 'US';
  assert.deepEqual(
    [heat(20), speed(10), rainfall(25.4), rainfall(0.1), rainfall(0)],
    [68, '22 mph', '1 in', '<0.01 in', '0 in'],
  );
  prefs.region = 'EG';
  assert.ok(Object.is(heat(-0.2), 0));
});

test('air feels colder in the wind and warmer when it is damp', () => {
  const air = { air_temperature: 30, relative_humidity: 40, wind_speed: 2 };
  assert.ok(feelsLike({ ...air, relative_humidity: 80 }) > feelsLike(air) + 4);
  assert.ok(feelsLike({ ...air, wind_speed: 10 }) < feelsLike(air) - 5);
});

test('the sun rises and sets when the almanac says so', () => {
  const near = (date, text) =>
    assert.ok(Math.abs(date - new Date(text)) < 3 * 60_000, `${date?.toISOString()} ${text}`);
  const cairo = sunTimes({ lat: 30.04, lon: 31.24 }, new Date('2026-12-25T10:00:00Z'));
  near(cairo.rise, '2026-12-25T04:47:00Z');
  near(cairo.set, '2026-12-25T15:00:00Z');
  const london = sunTimes({ lat: 51.51, lon: -0.13 }, new Date('2026-06-21T12:00:00Z'));
  near(london.rise, '2026-06-21T03:43:00Z');
  near(london.set, '2026-06-21T20:21:00Z');
  const tromso = { lat: 69.65, lon: 18.96 };
  assert.equal(sunTimes(tromso, new Date('2026-12-25T10:00:00Z')).always, 'night');
  assert.equal(sunTimes(tromso, new Date('2026-06-21T10:00:00Z')).always, 'day');
});
