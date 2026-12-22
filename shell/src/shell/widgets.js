import { monthGrid, isSameDay, weekdayInitials } from '../core/calendar.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { weatherIcon } from '../art/weather.js';
import { forecast } from '../data/demo.js';

export function miniMonth(now, date = now) {
  const rows = monthGrid(date.getFullYear(), date.getMonth())
    .map(
      (week) =>
        `<tr>${week.map((c) => `<td class="${isSameDay(c.date, now) ? 'today' : ''} ${c.inMonth ? '' : 'outside'}"><span>${c.day}</span></td>`).join('')}</tr>`,
    )
    .join('');
  return `<table class="mini-month"><tr>${weekdayInitials.map((d) => `<th>${d}</th>`).join('')}</tr>${rows}</table>`;
}

export function calendarWidget() {
  const now = new Date();
  return `<button class="widget calendar-widget" ${on('window:open', 'calendar')} aria-label="Calendar"><b>${now.toLocaleString('en', { month: 'long' }).toUpperCase()}</b>${miniMonth(now)}</button>`;
}

export function weatherWidget(wide = false) {
  const { city, now, condition, hours } = forecast;
  const strip = wide
    ? `<div class="hours">${hours.map(([time, icon, degrees]) => `<span>${time}${weatherIcon(icon)}${degrees}°</span>`).join('')}</div>`
    : `${weatherIcon('cloudSun')}<span>${condition}</span>`;
  return `<button class="widget weather-widget ${wide ? 'wide' : ''}" ${on('window:open', 'weather')} aria-label="Weather, sample data"><b>${city}</b><strong>${now}°</strong>${strip}</button>`;
}

export function remindersWidget() {
  const open = prefs.reminders.filter((item) => !item.done);
  return `<button class="widget reminders-widget wide" ${on('window:open', 'reminders')} aria-label="Reminders"><span class="count"><strong>${open.length}</strong><b>Reminders</b></span><span class="items">${
    open
      .slice(0, 4)
      .map((item) => `<span>${esc(item.text)}</span>`)
      .join('') || '<span class="none">All done</span>'
  }</span></button>`;
}

export const renderDesktopWidgets = () =>
  ($('#widgets').innerHTML = calendarWidget() + weatherWidget() + remindersWidget());
