import { call, onStatus, status, system } from '../core/system.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { degrees, hourText, speedText } from '../core/region.js';
import { forecast as sample } from './demo.js';

/**
 * The real forecast of MET Norway for the place the user chose. Their data is free for everyone
 * (CC BY 4.0) when they are named next to it. They get the place, rounded to about a kilometer.
 */
const ADDRESS = 'https://api.met.no/weatherapi/locationforecast/2.0/complete';
const HOUR = 3_600_000;

const state = { place: null, series: null, time: 0, error: '', loading: false };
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
const strength = (uv) =>
  uv < 3 ? 'Low' : uv < 6 ? 'Moderate' : uv < 8 ? 'High' : uv < 11 ? 'Very high' : 'Extreme';

/** Turns the series of MET Norway into what the window and the widget show. */
export function readForecast(series, now = new Date()) {
  const steps = series.map(({ time, data }) => ({ date: new Date(time), data }));
  const from = Math.max(
    0,
    steps.findLastIndex(({ date }) => date <= now),
  );
  const coming = steps.slice(from);
  const skyOf = ({ data }) =>
    readSky((data.next_1_hours ?? data.next_6_hours ?? data.next_12_hours)?.summary.symbol_code);
  const heat = ({ data }) => degrees(data.instant.details.air_temperature);

  const byDay = Map.groupBy(coming, ({ date }) => date.toDateString());
  const days = [...byDay.values()].slice(0, 7).map((list) => {
    const values = list.flatMap(({ data }) => {
      const { air_temperature_min: low, air_temperature_max: high } =
        data.next_6_hours?.details ?? {};
      return [data.instant.details.air_temperature, low, high].filter(Number.isFinite);
    });
    const known = list.filter(({ data }) => data.next_1_hours ?? data.next_6_hours);
    const noon = (step) => Math.abs(step.date.getHours() - 12);
    const middle = known.sort((a, b) => noon(a) - noon(b))[0];
    const icon = middle ? skyOf(middle).icon : 'cloud';
    return [icon, degrees(Math.min(...values)), degrees(Math.max(...values))];
  });

  const { details } = coming[0].data.instant;
  const uv = Math.round(details.ultraviolet_index_clear_sky ?? 0);
  return {
    now: heat(coming[0]),
    condition: skyOf(coming[0]).text,
    icon: skyOf(coming[0]).icon,
    high: days[0][2],
    low: days[0][1],
    hours: coming.slice(0, 6).map((step, i) => {
      const hour = hourText(step.date);
      return [i ? hour : 'Now', skyOf(step).icon, heat(step)];
    }),
    days,
    cards: [
      ['sun', 'UV index', uv, `${strength(uv)}, when no cloud is in the way.`],
      [
        'wind',
        'Wind',
        speedText(details.wind_speed * 3.6),
        `From the ${windFrom(details.wind_from_direction)}.`,
      ],
      [
        'drop',
        'Humidity',
        `${Math.round(details.relative_humidity)}%`,
        `The dew point is ${degrees(details.dew_point_temperature)}°.`,
      ],
      [
        'eye',
        'Clouds',
        `${Math.round(details.cloud_area_fraction)}%`,
        'Part of the sky they cover.',
      ],
    ],
  };
}

/* ---------- Asking ---------- */

async function load() {
  const place = prefs.weatherPlace;
  if (!place || state.loading) return;
  if (state.place !== place) Object.assign(state, { series: null, time: 0 });
  Object.assign(state, { place, loading: true });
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
  // Another place was chosen in the meantime.
  if (prefs.weatherPlace !== place) return load();
  tell();
}

export const reloadWeather = load;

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
export function currentWeather() {
  if (!system) return sampleWeather();
  const { weatherPlace: place } = prefs;
  if (!place) return { city: 'Weather', missing: 'Choose a city' };
  const { series, error, time } = state;
  if (state.place !== place || !series)
    return { city: place.name, missing: error || 'Loading…', failed: Boolean(error) };
  return { ...readForecast(series), city: place.name, time, error };
}

export function initWeather() {
  if (!system) return;
  onPrefChange((key) => key === 'weatherPlace' && load());
  const isOld = () => state.error || Date.now() - state.time > HOUR;
  setInterval(() => (isOld() ? load() : tell()), HOUR / 6);
  // The network often comes a moment after the desktop.
  onStatus(() => {
    const { wired, name } = status()?.network ?? {};
    if ((wired || name) && state.error) load();
  });
  load();
}
