import { registerActions, runAction } from '../core/actions.js';
import { dayOfWeek, isSameDay, monthGrid } from '../core/calendar.js';
import { $, esc, on } from '../core/dom.js';
import {
  dayKey,
  dueAt,
  eventsOn,
  fromClock,
  layOut,
  repeats,
  timeName,
  toClock,
} from '../core/events.js';
import { prefs, setPref } from '../core/prefs.js';
import { dateText, firstDay, isWeekend, secondDate, weekNumber } from '../core/region.js';
import { system } from '../core/system.js';
import { birthdaysOn, COLOR as BIRTHDAYS } from '../data/birthdays.js';
import { contacts, loadContacts, onContacts } from '../data/contacts.js';
import { calendarEvents } from '../data/demo.js';
import { item, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { onWindowsChange, openWindow, renderWindow, windows } from '../shell/windows.js';
import { miniMonth } from '../shell/widgets.js';
import { segmented, toolGroup } from './ui.js';

const OPENS_AT = 7.5;
/** Minutes between the message about an event and its start. */
const AHEAD = 10;
const calendars = { Home: '#0a84ff', Work: '#bf3fd6', Family: '#ff9500' };
const HOUR_HEIGHT = 48;
const state = { view: 'week', date: new Date() };

const startOfWeek = (date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() - dayOfWeek(date, firstDay()));
const addDays = (date, days) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);

const colorOf = (event) => event.color ?? calendars[event.calendar] ?? calendars.Home;
const allEvents = () => (system ? prefs.events : [...calendarEvents, ...prefs.events]);
const eventsOf = (date) => [...birthdaysOn(contacts(), date), ...eventsOn(allEvents(), date)];
const px = (minutes) => (minutes / 60) * HOUR_HEIGHT;

const block = ({ event, column, columns }) =>
  `<button class="event" ${on('calendar:edit', event.id)} style="--color:${colorOf(event)};top:${px(event.start)}px;height:${Math.max(18, px(event.end - event.start) - 3)}px;left:calc(${(100 * column) / columns}% + 1px);width:calc(${100 / columns}% - 4px)"><b>${esc(event.title)}</b><small>${timeName(event.start)}</small></button>`;

/** What lasts the whole day stands below the names of the days. */
function wholeDays(days) {
  const lists = days.map((day) => eventsOf(day).filter(({ allDay }) => allDay));
  if (!lists.some((list) => list.length)) return '';
  const button = (event) =>
    `<button ${on('calendar:edit', event.id)} title="${esc(event.title)}" style="--color:${colorOf(event)}">${esc(event.title)}</button>`;
  return `<i></i>${lists.map((list) => `<div class="whole-day">${list.map(button).join('')}</div>`).join('')}`;
}

function dayColumns(days) {
  const now = new Date();
  const hours = Array.from({ length: 24 }, (_, i) => i);
  const line = `<hr class="now" style="top:${px(now.getHours() * 60 + now.getMinutes())}px">`;
  return `<div class="week" style="--days:${days.length};--hour:${HOUR_HEIGHT}px"><div class="week-head"><span></span>${days
    .map(
      (d) =>
        `<span class="${isSameDay(d, now) ? 'today' : ''}">${dateText(d, { weekday: 'short' })} <b>${d.getDate()}</b></span>`,
    )
    .join(
      '',
    )}${wholeDays(days)}</div><div class="week-body"><div class="hour-names">${hours.map((h) => `<span>${timeName(h * 60)}</span>`).join('')}</div>${days
    .map(
      (d) =>
        `<div class="day" data-day="${dayKey(d)}">${layOut(
          eventsOf(d).filter(({ allDay }) => !allDay),
        )
          .map(block)
          .join('')}${isSameDay(d, now) ? line : ''}</div>`,
    )
    .join('')}</div></div>`;
}

function monthView() {
  const now = new Date();
  const weeks = monthGrid(state.date.getFullYear(), state.date.getMonth(), firstDay());
  const names = weeks[0].map(({ date }) => `<b>${dateText(date, { weekday: 'short' })}</b>`);
  // The number stands at the first day of its row, and is the one of the week's Thursday or so.
  const week = (at) =>
    prefs.weekNumbers && at % 7 === 0
      ? `<em title="Week of the year">${weekNumber(weeks[at / 7][3].date)}</em>`
      : '';
  const other = (date) => {
    const text = secondDate(date, { day: 'numeric', month: 'short' });
    return text ? `<small>${esc(text)}</small>` : '';
  };
  return `<div class="month">${names.join('')}${weeks
    .flat()
    .map(
      ({ day, date, inMonth }, at) =>
        `<div data-day="${dayKey(date)}" class="${inMonth ? '' : 'outside'} ${isWeekend(date) ? 'weekend' : ''} ${isSameDay(date, now) ? 'today' : ''}">${week(at)}<span>${day}</span>${other(date)}${eventsOf(
          date,
        )
          .map(
            (e) =>
              `<button ${on('calendar:edit', e.id)} style="--color:${colorOf(e)}">${esc(e.title)}</button>`,
          )
          .join('')}</div>`,
    )
    .join('')}</div>`;
}

const yearView = () =>
  `<div class="year">${Array.from({ length: 12 }, (_, month) => {
    const date = new Date(state.date.getFullYear(), month, 1);
    return `<button ${on('calendar:month', month)}><h3>${dateText(date, { month: 'long' })}</h3>${miniMonth(new Date(), date)}</button>`;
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
  const month = dateText(date, { month: 'long' });
  return {
    className: 'calendar',
    page: `${view} ${date.toDateString()}`,
    // Days, weeks and months lie in a row, so they slide.
    row: view,
    place: date.getTime(),
    sidebar: `<nav data-scroll="sidebar"><h3>Calendars</h3>${Object.entries(calendars)
      .map(([name, color]) => `<p class="calendar-key" style="--color:${color}">${name}</p>`)
      .join(
        '',
      )}<p class="calendar-key" style="--color:${BIRTHDAYS}">Birthdays</p></nav><div class="sidebar-foot">${miniMonth(new Date(), date)}</div>`,
    heading: `<div class="big-title">${view === 'year' ? `<b>${date.getFullYear()}</b>` : `<b>${month}</b> ${date.getFullYear()}`}</div>`,
    tools:
      toolGroup([{ action: 'calendar:new', label: 'New event', icon: 'plus' }]) +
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

/* ---------- One event ---------- */

const options = (list, chosen) =>
  Object.entries(list)
    .map(
      ([id, name]) => `<option value="${id}" ${id === chosen ? 'selected' : ''}>${name}</option>`,
    )
    .join('');

function ask(event) {
  const isNew = event.id == null;
  const names = Object.fromEntries(Object.keys(calendars).map((name) => [name, name]));
  openLayer(
    `<form class="dialog event-dialog glass thick" data-form="event" data-event="${event.id ?? ''}" role="dialog" aria-label="Event"><input name="title" value="${esc(event.title)}" placeholder="New Event" aria-label="Title" maxlength="200" autocomplete="off"><label>Date<input type="date" name="date" value="${event.date}" required></label><label>Starts<input type="time" name="start" value="${toClock(event.start)}" required></label><label>Ends<input type="time" name="end" value="${toClock(event.end % 1440)}" required></label><label>Repeat<select name="repeat">${options(repeats, event.repeat)}</select></label><label>Calendar<select name="calendar">${options(names, event.calendar)}</select></label><div>${isNew ? `<button type="button" ${on('layer:close')}>Cancel</button>` : `<button type="button" ${on('calendar:delete', event.id)}>Delete</button>`}<button class="primary">${isNew ? 'Add' : 'Save'}</button></div></form>`,
    { dim: true },
  );
  $('.event-dialog [name="title"]').focus();
}

function newEvent(date = dayKey(state.date), start = null) {
  const next = Math.min(22, new Date().getHours() + 1) * 60;
  const from = start ?? next;
  ask({ title: '', date, start: from, end: from + 60, repeat: 'never', calendar: 'Home' });
}

/** An event cannot go over midnight. It ends with the day then. */
function submit(form) {
  const { title, date, start, end, repeat, calendar } = Object.fromEntries(new FormData(form));
  if (!date || !start || !end) return;
  const from = fromClock(start);
  const to = fromClock(end);
  const id = Number(form.dataset.event) || Date.now();
  const event = { id, title: title.trim() || 'New Event', date, start: from, repeat, calendar };
  event.end = to > from ? to : 1440;
  setPref('events', [...prefs.events.filter((other) => other.id !== id), event]);
  closeLayer();
  state.date = new Date(`${date}T12:00`);
  renderWindow('calendar');
}

/** Tells about an event before it begins, and once more when it begins. */
let lastMinute = '';
export function announceEvents(now = new Date()) {
  const minute = `${dayKey(now)} ${now.getHours()}:${now.getMinutes()}`;
  if (minute === lastMinute) return;
  lastMinute = minute;
  const list = system ? prefs.events : [];
  for (const event of dueAt(list, now, AHEAD))
    notify('calendar', event.title, `Starts in ${AHEAD} minutes, at ${timeName(event.start)}.`);
  for (const event of dueAt(list, now)) notify('calendar', event.title, 'Starts now.');
}

function onDoubleClick(event) {
  const day = event.target.closest('.calendar [data-day]');
  if (!day || event.target.closest('button')) return;
  if (day.closest('.month')) return newEvent(day.dataset.day);
  const minutes = ((event.clientY - day.getBoundingClientRect().top) / HOUR_HEIGHT) * 60;
  newEvent(day.dataset.day, Math.max(0, Math.min(1380, Math.floor(minutes / 30) * 30)));
}

let shown = null;
/** The day opens in the morning, not at midnight. */
function scrollToMorning() {
  const element = windows.get('calendar')?.element ?? null;
  if (element === shown) return;
  shown = element;
  if (element) loadContacts().catch(() => {});
  // The window is on the page before its size is known.
  requestAnimationFrame(() => {
    const body = element && $('[data-part="body"]', element);
    if (body && $('.week', body)) body.scrollTop = OPENS_AT * HOUR_HEIGHT;
  });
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
  File: item('New Event…', 'calendar:new', '', { keys: '⌘N', icon: 'plus' }),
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
  submit,
  init() {
    document.addEventListener('dblclick', onDoubleClick);
    onWindowsChange(scrollToMorning);
    onContacts(() => windows.has('calendar') && renderWindow('calendar'));
    registerActions({
      'calendar:new': () => {
        openWindow('calendar');
        newEvent();
      },
      'calendar:edit': (id) => {
        if (id.startsWith?.('person ')) return runAction('contacts:show', id.slice(7));
        const event = prefs.events.find((other) => other.id === Number(id));
        if (event) ask(event);
        else notify('calendar', 'This is a sample', 'Your own events can be changed.');
      },
      'calendar:delete': (id) => {
        setPref(
          'events',
          prefs.events.filter((event) => event.id !== Number(id)),
        );
        closeLayer();
        renderWindow('calendar');
      },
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
    });
  },
};
