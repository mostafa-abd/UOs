import { registerActions } from '../core/actions.js';
import { isSameDay, monthGrid } from '../core/calendar.js';
import { on } from '../core/dom.js';
import { calendarEvents } from '../data/demo.js';
import { item, line } from '../shell/menu.js';
import { renderWindow } from '../shell/windows.js';
import { miniMonth } from '../shell/widgets.js';
import { segmented, toolGroup } from './ui.js';

const FIRST_HOUR = 8;
const LAST_HOUR = 20;
const HOUR_HEIGHT = 48;
const state = { view: 'week', date: new Date() };

const startOfWeek = (date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() - date.getDay());
const addDays = (date, days) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
const hourName = (hour) => `${hour % 12 || 12} ${hour < 12 ? 'AM' : 'PM'}`;

/** Sample events repeat every week, so each week has something to show. */
const eventsOn = (date) => calendarEvents.filter((event) => event.day === date.getDay());

const block = (event) =>
  `<div class="event" style="--color:${event.color};top:${(event.start - FIRST_HOUR) * HOUR_HEIGHT}px;height:${event.length * HOUR_HEIGHT - 3}px"><b>${event.title}</b><small>${hourName(event.start)}</small></div>`;

function dayColumns(days) {
  const now = new Date();
  const hours = Array.from({ length: LAST_HOUR - FIRST_HOUR }, (_, i) => FIRST_HOUR + i);
  const hourNow = now.getHours() + now.getMinutes() / 60;
  const line =
    hourNow >= FIRST_HOUR && hourNow < LAST_HOUR
      ? `<hr class="now" style="top:${(hourNow - FIRST_HOUR) * HOUR_HEIGHT}px">`
      : '';
  return `<div class="week" style="--days:${days.length};--hour:${HOUR_HEIGHT}px"><div class="week-head"><span></span>${days
    .map(
      (d) =>
        `<span class="${isSameDay(d, now) ? 'today' : ''}">${d.toLocaleString('en', { weekday: 'short' })} <b>${d.getDate()}</b></span>`,
    )
    .join(
      '',
    )}</div><div class="week-body"><div class="hour-names">${hours.map((h) => `<span>${hourName(h)}</span>`).join('')}</div>${days
    .map(
      (d) =>
        `<div class="day">${eventsOn(d).map(block).join('')}${isSameDay(d, now) ? line : ''}</div>`,
    )
    .join('')}</div></div>`;
}

function monthView() {
  const now = new Date();
  return `<div class="month">${['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'].map((d) => `<b>${d}</b>`).join('')}${monthGrid(
    state.date.getFullYear(),
    state.date.getMonth(),
  )
    .flat()
    .map(
      ({ day, date, inMonth }) =>
        `<div class="${inMonth ? '' : 'outside'} ${isSameDay(date, now) ? 'today' : ''}"><span>${day}</span>${eventsOn(
          date,
        )
          .map((e) => `<small style="--color:${e.color}">${e.title}</small>`)
          .join('')}</div>`,
    )
    .join('')}</div>`;
}

const yearView = () =>
  `<div class="year">${Array.from({ length: 12 }, (_, month) => {
    const date = new Date(state.date.getFullYear(), month, 1);
    return `<button ${on('calendar:month', month)}><h3>${date.toLocaleString('en', { month: 'long' })}</h3>${miniMonth(new Date(), date)}</button>`;
  }).join('')}</div>`;

function render() {
  const { view, date } = state;
  const week = Array.from({ length: 7 }, (_, i) => addDays(startOfWeek(date), i));
  const views = {
    day: () => dayColumns([date]),
    week: () => dayColumns(week),
    month: monthView,
    year: yearView,
  };
  const month = date.toLocaleString('en', { month: 'long' });
  return {
    className: 'calendar',
    page: `${view} ${date.toDateString()}`,
    // Days, weeks and months lie in a row, so they slide.
    row: view,
    place: date.getTime(),
    sidebar: `<nav data-scroll="sidebar"><h3>Calendars</h3><p class="calendar-key" style="--color:#0a84ff">Work</p><p class="calendar-key" style="--color:#bf3fd6">Design</p><p class="calendar-key" style="--color:#ff9500">Testing</p></nav><div class="sidebar-foot">${miniMonth(new Date(), date)}</div>`,
    heading: `<div class="big-title">${view === 'year' ? `<b>${date.getFullYear()}</b>` : `<b>${month}</b> ${date.getFullYear()}`}</div>`,
    tools:
      segmented(
        'calendar:view',
        [
          ['day', 'Day'],
          ['week', 'Week'],
          ['month', 'Month'],
          ['year', 'Year'],
        ],
        view,
      ) +
      toolGroup([{ action: 'calendar:step', value: -1, label: 'Previous', icon: 'back' }]) +
      `<button class="text-button" ${on('calendar:step', 0)}>Today</button>` +
      toolGroup([{ action: 'calendar:step', value: 1, label: 'Next', icon: 'forward' }]),
    body: views[view](),
  };
}

function step(direction) {
  const amount = Number(direction);
  const { date, view } = state;
  if (!amount) state.date = new Date();
  else if (view === 'day') state.date = addDays(date, amount);
  else if (view === 'week') state.date = addDays(date, amount * 7);
  else
    state.date = new Date(
      date.getFullYear() + (view === 'year' ? amount : 0),
      date.getMonth() + (view === 'month' ? amount : 0),
      1,
    );
  renderWindow('calendar');
}

const menus = () => ({
  View:
    ['day', 'week', 'month', 'year']
      .map((view, i) =>
        item(`by ${view[0].toUpperCase()}${view.slice(1)}`, 'calendar:view', view, {
          keys: `⌘${i + 1}`,
          checked: state.view === view,
        }),
      )
      .join('') +
    line +
    item('Next', 'calendar:step', '1', { keys: '⌘→' }) +
    item('Previous', 'calendar:step', '-1', { keys: '⌘←' }) +
    item('Go to Today', 'calendar:step', '0', { keys: '⌘T' }),
});

export const calendar = {
  render,
  menus,
  init: () =>
    registerActions({
      'calendar:step': step,
      'calendar:view': (view) => {
        state.view = view;
        renderWindow('calendar');
      },
      'calendar:month': (month) => {
        state.date = new Date(state.date.getFullYear(), Number(month), 1);
        state.view = 'month';
        renderWindow('calendar');
      },
    }),
};
