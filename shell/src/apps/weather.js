import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { dateText, degrees, distanceText, speedText, timeText } from '../core/region.js';
import { system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { skyIcon } from '../art/sky.js';
import { findCities } from '../data/cities.js';
import { currentWeather, initWeather, onWeather, reloadWeather } from '../data/weather.js';
import { renderDesktopWidgets } from '../shell/widgets.js';
import { renderWindow } from '../shell/windows.js';
import { demoNote } from './ui.js';

let query = '';
let found = [];

const cityList = () =>
  found
    .map(
      ({ name, country }, i) =>
        `<button ${on('weather:choose', i)}><span>${esc(name)}, ${esc(country)}</span></button>`,
    )
    .join('') || (query.length > 1 ? '<p class="empty">No city with this name</p>' : '');

function sidebar({ city, condition, now, missing }) {
  const search = system
    ? `<label class="search-field">${symbol('search', 2)}<input id="weather-search" placeholder="Search for a city" aria-label="Search for a city" autocomplete="off" value="${esc(query)}"></label>`
    : '';
  const card =
    system && !prefs.weatherPlace
      ? ''
      : `<button class="city" aria-current="page" ${on('window:open', 'weather')}><span><b>${esc(city)}</b><small>${missing ? 'No forecast' : esc(condition)}</small></span><strong>${missing ? '' : `${now}°`}</strong></button>`;
  return `${search}<nav><div id="weather-cities">${cityList()}</div>${card}</nav>`;
}

function missingBody({ city, missing, failed }) {
  const text = prefs.weatherPlace
    ? esc(missing)
    : 'Search for a city on the left. The system never looks for your location by itself.';
  const again = failed
    ? `<p><button class="text-button" ${on('weather:reload')}>Try Again</button></p>`
    : '';
  return `<div class="weather-now"><h2>${esc(city)}</h2></div><p class="empty">${text}</p>${again}`;
}

function credit({ time, error }) {
  if (!system) return demoNote('Sample forecast. No weather service is connected.');
  const at = timeText(new Date(time));
  const old = error ? ` ${esc(error)}, so this may be out of date.` : '';
  return demoNote(
    `Weather data from MET Norway (CC BY 4.0), rounded. Updated ${at}, in the time of this computer.${old}`,
  );
}

function render() {
  const view = currentWeather();
  const frame = { className: 'weather', heading: '', sidebar: sidebar(view) };
  if (view.missing) return { ...frame, body: missingBody(view) };

  const { city, now, condition, high, low, hours, days } = view;
  const today = new Date();
  const coldest = Math.min(...days.map(([, from]) => from));
  const range = Math.max(1, Math.max(...days.map(([, , to]) => to)) - coldest);
  const dayRow = ([icon, from, to], i) => {
    const name = i
      ? dateText(new Date(today.getFullYear(), today.getMonth(), today.getDate() + i), {
          weekday: 'short',
        })
      : 'Today';
    return `<div class="day-row"><b>${name}</b>${skyIcon(icon)}<span>${from}°</span><i><u style="left:${((from - coldest) / range) * 100}%;right:${100 - ((to - coldest) / range) * 100}%"></u></i><span>${to}°</span></div>`;
  };
  const card = ([icon, title, value, text]) =>
    `<section class="weather-card"><h3>${symbol(icon, 2)}${title}</h3><strong>${value}</strong><p>${text}</p></section>`;
  const cards = view.cards ?? [
    ['sun', 'UV index', '4', 'Moderate until evening.'],
    ['wind', 'Wind', speedText(12), 'From the north west.'],
    ['drop', 'Humidity', '48%', `The dew point is ${degrees(11)}°.`],
    ['eye', 'Visibility', distanceText(18), 'Clear view.'],
  ];
  return {
    ...frame,
    body: `<div class="weather-now"><h2>${esc(city)}</h2><strong>${now}°</strong><p>${condition}</p><p>H:${high}°  L:${low}°</p></div><div class="weather-grid">
      <section class="weather-card full-width"><h3>${symbol('clock', 2)}Hourly forecast</h3><div class="hours">${hours.map(([time, icon, degrees]) => `<span>${time}${skyIcon(icon)}<b>${degrees}°</b></span>`).join('')}</div></section>
      <section class="weather-card tall"><h3>${symbol('grid', 2)}${days.length}-day forecast</h3>${days.map(dayRow).join('')}</section>
      ${cards.map(card).join('')}
    </div>${credit(view)}`,
  };
}

export const weather = {
  render,
  init() {
    registerActions({
      'weather:choose': (index) => {
        const place = found[index];
        query = '';
        found = [];
        setPref('weatherPlace', place);
      },
      'weather:reload': reloadWeather,
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'weather-search') return;
      query = target.value;
      found = findCities(query);
      $('#weather-cities').innerHTML = cityList();
    });
    document.addEventListener('keydown', ({ target, key }) => {
      if (target.id === 'weather-search' && key === 'Enter' && found.length)
        runAction('weather:choose', 0);
    });
    onWeather(() => {
      renderWindow('weather');
      renderDesktopWidgets();
    });
    initWeather();
  },
};
