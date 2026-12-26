import { isFresh } from '../core/fresh.js';
import { call, onStatus, status, system } from '../core/system.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { degrees, hourText } from '../core/region.js';
import { forecast as sample } from './demo.js';
import { sunTimes } from './sun.js';
import { feelsLike, heat, rainfall, speed } from './weather-units.js';

/**
 * The real forecast of MET Norway for the place the user chose. Their data is free for everyone
 * (CC BY 4.0) when they are named next to it. They get the place, rounded to about a kilometer.
 */
const ADDRESS = 'https://api.met.no/weatherapi/locationforecast/2.0/complete';
const HOUR = 3_600_000;

/** What is known by place: { series, time, error, loading }. */
const known = new Map();
const keyOf = ({ lat, lon }) => `${lat},${lon}`;
export const isSamePlace = (a, b) => Boolean(a && b) && keyOf(a) === keyOf(b);
const listeners = [];
export const onWeather = (listener) => listeners.push(listener);
const tell = () => listeners.forEach((listener) => listener());

/* ---------- Reading ---------- */

const SKY = {
  clearsky: ['Clear', 'sun', 'moon'],
  fair: ['Mostly clear', 'sun', 'moon'],
  partlycloudy: ['Partly cloudy', 'cloudSun', 'cloud'],
  cloudy: ['Cloudy', 'cloud', 'cloud'],
  fog: ['Fog', 'cloud', 'cloud'],
};

/** "lightrainshowers_night" becomes the words and the picture for it. */
export function readSky(code = 'cloudy') {
  const [name, time] = code.split('_');
  const sky = SKY[name];
  if (sky) return { text: sky[0], icon: time === 'night' ? sky[2] : sky[1] };
  const amount = name.startsWith('light') ? 'Light ' : name.startsWith('heavy') ? 'Heavy ' : '';
  const kind = ['sleet', 'snow'].find((word) => name.includes(word)) ?? 'rain';
  const words = `${amount}${kind}${name.includes('showers') ? ' showers' : ''}`;
  const text = name.includes('thunder') ? `${words} and thunder` : words;
  return {
    text: text[0].toUpperCase() + text.slice(1),
    icon: kind === 'snow' ? 'cloud' : 'rain',
  };
}

const WINDS = ['north', 'north east', 'east', 'south east', 'south', 'south west', 'west'];
const windFrom = (degrees) => [...WINDS, 'north west'][Math.round(degrees / 45) % 8];
const pressureWords = (value) =>
  value < 1000
    ? 'Low, often with rain.'
    : value > 1025
      ? 'High, often with dry weather.'
      : 'As usual.';
const strength = (uv) =>
  uv < 3 ? 'Low' : uv < 6 ? 'Moderate' : uv < 8 ? 'High' : uv < 11 ? 'Very high' : 'Extreme';

/** The steps from now on, one for each hour of the next days and then for each 6 hours. */
function comingSteps(series, now) {
  const steps = series.map(({ time, data }) => ({ date: new Date(time), data }));
  const from = steps.findLastIndex(({ date }) => date <= now);
  return steps.slice(Math.max(0, from));
}

const partOf = ({ data }) => data.next_1_hours ?? data.next_6_hours ?? data.next_12_hours;
const skyOf = (step) => readSky(partOf(step)?.summary.symbol_code);
const heatOf = ({ data }) => heat(data.instant.details.air_temperature);
/** Millimeters until the next step. */
const wetOf = ({ data }) =>
  (data.next_1_hours ?? data.next_6_hours)?.details?.precipitation_amount ?? 0;

/**
 * The days from today on: { date, wet, steps: [{ time, icon, text, heat, wet, wind }] }. The first
 * step of today is now.
 */
export function readDays(series, now = new Date()) {
  const coming = comingSteps(series, now);
  const days = Map.groupBy(coming, ({ date }) => date.toDateString());
  return [...days.values()].map((list) => ({
    date: list[0].date,
    wet: list.reduce((sum, step) => sum + wetOf(step), 0),
    steps: list
      .filter((step) => partOf(step))
      .map((step) => ({
        time: step === coming[0] ? 'Now' : hourText(step.date),
        ...skyOf(step),
        heat: heatOf(step),
        wet: wetOf(step),
        wind: step.data.instant.details.wind_speed,
      })),
  }));
}

/** Turns the series of MET Norway into what the window and the widget show. */
export function readForecast(series, now = new Date()) {
  const coming = comingSteps(series, now);

  const byDay = Map.groupBy(coming, ({ date }) => date.toDateString());
  const days = [...byDay.values()].slice(0, 10).map((list) => {
    const values = list.flatMap(({ data }) => {
      const { air_temperature_min: low, air_temperature_max: high } =
        data.next_6_hours?.details ?? {};
      return [data.instant.details.air_temperature, low, high].filter(Number.isFinite);
    });
    const known = list.filter(({ data }) => data.next_1_hours ?? data.next_6_hours);
    const noon = (step) => Math.abs(step.date.getHours() - 12);
    const middle = known.sort((a, b) => noon(a) - noon(b))[0];
    const icon = middle ? skyOf(middle).icon : 'cloud';
    return [icon, heat(Math.min(...values)), heat(Math.max(...values))];
  });

  const { details } = coming[0].data.instant;
  const uv = Math.round(details.ultraviolet_index_clear_sky ?? 0);
  return {
    now: heatOf(coming[0]),
    feels: heat(feelsLike(details)),
    condition: skyOf(coming[0]).text,
    icon: skyOf(coming[0]).icon,
    high: days[0][2],
    low: days[0][1],
    hours: coming.slice(0, 6).map((step, i) => {
      return [i ? hourText(step.date) : 'Now', skyOf(step).icon, heatOf(step)];
    }),
    days,
    cards: [
      ['sun', 'UV index', uv, `${strength(uv)}, without clouds.`],
      [
        'wind',
        'Wind',
        speed(details.wind_speed),
        `From the ${windFrom(details.wind_from_direction)}.`,
      ],
      [
        'drop',
        'Humidity',
        `${Math.round(details.relative_humidity)}%`,
        `The dew point is ${heat(details.dew_point_temperature)}°.`,
      ],
      [
        'eye',
        'Clouds',
        `${Math.round(details.cloud_area_fraction)}%`,
        'Part of the sky they cover.',
      ],
      [
        'rain',
        'Rain and snow',
        rainfall(
          coming
            .filter(({ date }) => date - now < 24 * HOUR)
            .reduce((sum, step) => sum + wetOf(step), 0),
        ),
        'In the next 24 hours, as water.',
      ],
      [
        'gauge',
        'Pressure',
        `${Math.round(details.air_pressure_at_sea_level)} hPa`,
        pressureWords(details.air_pressure_at_sea_level),
      ],
    ],
  };
}

/* ---------- Asking ---------- */

async function load(place = prefs.weatherPlace) {
  if (!place) return;
  const state = known.get(keyOf(place)) ?? { series: null, time: 0, error: '' };
  if (state.loading) return;
  state.tried = Date.now();
  known.set(keyOf(place), state);
  state.loading = true;
  try {
    const url = `${ADDRESS}?lat=${place.lat}&lon=${place.lon}`;
    const answer = await call('web.fetch', url);
    if (answer.status !== 200) throw new Error(`The weather service answered ${answer.status}`);
    const { timeseries } = JSON.parse(answer.text).properties;
    readForecast(timeseries);
    Object.assign(state, { series: timeseries, time: Date.now(), error: '' });
  } catch (error) {
    state.error =
      error instanceof SyntaxError || error instanceof TypeError
        ? 'The answer of the weather service could not be read'
        : error.message;
  }
  state.loading = false;
  tell();
}

export const reloadWeather = () => load();

const isOld = (place) => {
  const { error, time } = known.get(keyOf(place)) ?? { time: 0 };
  return Boolean(error) || !isFresh(time, HOUR);
};

/** Asks for the places in the list of the window, at most every 10 minutes when nothing answers. */
export const refreshPlaces = (places) =>
  places
    .filter(
      (place) => isOld(place) && Date.now() - (known.get(keyOf(place))?.tried ?? 0) > HOUR / 6,
    )
    .forEach((place) => load(place));

/** The sample is written in Celsius, for the hours after noon. */
const sampleWeather = () => ({
  ...sample,
  icon: 'cloudSun',
  now: degrees(sample.now),
  high: degrees(sample.high),
  low: degrees(sample.low),
  hours: sample.hours.map(([, icon, heat], i) => [
    i ? hourText(new Date(2026, 0, 1, 12 + i)) : 'Now',
    icon,
    degrees(heat),
  ]),
  days: sample.days.map(([icon, low, high]) => [icon, degrees(low), degrees(high)]),
});

/** The forecast, or why there is none: { city, now, … } or { city, missing }. */
export function currentWeather(place = prefs.weatherPlace) {
  if (!system) return sampleWeather();
  if (!place) return { city: 'Weather', missing: 'Choose a city' };
  const { series, error, time } = known.get(keyOf(place)) ?? {};
  if (!series) return { city: place.name, missing: error || 'Loading…', failed: Boolean(error) };
  return {
    ...readForecast(series),
    ...{ city: place.name, time, error, sun: sunTimes(place), full: readDays(series) },
  };
}

export function initWeather() {
  if (!system) return;
  onPrefChange((key) => {
    if (key === 'weatherPlace' && prefs.weatherPlace && isOld(prefs.weatherPlace)) load();
    if (/^(weatherPlace|region|temperature|measurement|clockHours)$/.test(key)) tell();
  });
  setInterval(() => {
    const { weatherPlace: place } = prefs;
    if (place && isOld(place)) load();
    else tell();
  }, HOUR / 6);
  // The network often comes a moment after the desktop.
  onStatus(() => {
    const { wired, name } = status()?.network ?? {};
    const { weatherPlace: place } = prefs;
    if ((wired || name) && place && known.get(keyOf(place))?.error) load();
  });
  load();
}
