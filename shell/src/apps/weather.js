import { symbol } from '../art/icons.js';
import { weatherIcon } from '../art/weather.js';
import { forecast } from '../data/demo.js';
import { demoNote } from './ui.js';

function render() {
  const { city, now, condition, high, low, hours, days } = forecast;
  const today = new Date();
  const coldest = Math.min(...days.map(([, from]) => from));
  const range = Math.max(...days.map(([, , to]) => to)) - coldest;
  const dayRow = ([icon, from, to], i) => {
    const name = i
      ? new Date(today.getFullYear(), today.getMonth(), today.getDate() + i).toLocaleString('en', {
          weekday: 'short',
        })
      : 'Today';
    return `<div class="day-row"><b>${name}</b>${weatherIcon(icon)}<span>${from}°</span><i><u style="left:${((from - coldest) / range) * 100}%;right:${100 - ((to - coldest) / range) * 100}%"></u></i><span>${to}°</span></div>`;
  };
  const card = (icon, title, value, text) =>
    `<section class="weather-card"><h3>${symbol(icon, 2)}${title}</h3><strong>${value}</strong><p>${text}</p></section>`;
  return {
    className: 'weather',
    heading: '',
    sidebar: `<nav><button class="city" aria-current="page" data-action="window:open" data-value="weather"><span><b>${city}</b><small>${condition}</small></span><strong>${now}°</strong></button></nav>`,
    body: `<div class="weather-now"><h2>${city}</h2><strong>${now}°</strong><p>${condition}</p><p>H:${high}°  L:${low}°</p></div><div class="weather-grid">
      <section class="weather-card full-width"><h3>${symbol('clock', 2)}Hourly forecast</h3><div class="hours">${hours.map(([time, icon, degrees]) => `<span>${time}${weatherIcon(icon)}<b>${degrees}°</b></span>`).join('')}</div></section>
      <section class="weather-card tall"><h3>${symbol('grid', 2)}7-day forecast</h3>${days.map(dayRow).join('')}</section>
      ${card('sun', 'UV index', '4', 'Moderate until evening.')}${card('wind', 'Wind', '12 km/h', 'From the north west.')}
      ${card('drop', 'Humidity', '48%', 'The dew point is 11°.')}${card('eye', 'Visibility', '18 km', 'Clear view.')}
    </div>${demoNote('Sample forecast. No weather service is connected.')}`,
  };
}

export const weather = { render };
