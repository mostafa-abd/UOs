/**
 * The month at the top of Notification Center, which the clock opens: with a point at each day that
 * has something, and what is on today below it. A day opens Calendar there.
 */
import { registerActions } from '../core/actions.js';
import { isSameDay, monthGrid } from '../core/calendar.js';
import { $, $$, esc, on } from '../core/dom.js';
import { dayKey, shortDay, timeName } from '../core/events.js';
import { prefs } from '../core/prefs.js';
import { dateText, firstDay, isWeekend, secondDate, weekNumber } from '../core/region.js';
import { symbol } from '../art/icons.js';
import { isAppLocked, locksAreKnown } from '../data/app-locks.js';
import { colorOf } from '../data/calendars.js';
import { eventsFor } from '../data/day-events.js';

const MOST = 4;
/** How many months away from this one. */
let away = 0;
export const showThisMonth = () => (away = 0);

/** What a locked Calendar knows is not told here either. */
const known = (first, last) =>
  isAppLocked('calendar') || !locksAreKnown() ? () => [] : eventsFor(first, last);

function dayButton({ day, date, inMonth }, now, onDay) {
  const colors = [...new Set(onDay(date).map(colorOf))].slice(0, 3);
  const classes = [
    inMonth ? '' : 'outside',
    isWeekend(date) ? 'weekend' : '',
    isSameDay(date, now) ? 'today' : '',
  ].join(' ');
  const name = dateText(date, { weekday: 'long', day: 'numeric', month: 'long' });
  return `<button class="${classes.trim()}" ${on('calendar:go', dayKey(date))} aria-label="${esc(name)}" ${isSameDay(date, now) ? 'aria-current="date"' : ''}><span>${day}</span><i>${colors.map((color) => `<em style="background:${color}"></em>`).join('')}</i></button>`;
}

function todayList(now) {
  if (isAppLocked('calendar'))
    return `<p class="none">${symbol('lock')}<span>Calendar is locked</span></p>`;
  const minute = now.getHours() * 60 + now.getMinutes();
  const { shown, left } = shortDay(known(now, now)(now), minute, MOST);
  const row = (event) =>
    `<button ${on('calendar:go', dayKey(now))} class="${!event.allDay && event.end <= minute ? 'over' : ''}" style="--color:${colorOf(event)}"><b dir="auto">${esc(event.title)}</b><small>${event.allDay ? 'All day' : timeName(event.start)}</small></button>`;
  if (!shown.length) return '<p class="none"><span>No more events today</span></p>';
  return (
    shown.map(row).join('') +
    (left
      ? `<p class="none"><span>${left === 1 ? '1 more event' : `${left} more events`}</span></p>`
      : '')
  );
}

export function monthCard(now = new Date()) {
  const first = new Date(now.getFullYear(), now.getMonth() + away, 1);
  const weeks = monthGrid(first.getFullYear(), first.getMonth(), firstDay());
  const onDay = known(weeks[0][0].date, weeks.at(-1)[6].date);
  const names = weeks[0].map(({ date }) => `<b>${dateText(date, { weekday: 'narrow' })}</b>`);
  const number = (week) => (prefs.weekNumbers ? `<small>${weekNumber(week[3].date)}</small>` : '');
  const other = secondDate(
    away ? first : now,
    away ? { month: 'long', year: 'numeric' } : undefined,
  );
  const step = (by, name, icon) =>
    `<button ${on('month:step', by)} aria-label="${name}">${symbol(icon, 2.2)}</button>`;
  return `<section class="month-card glass thick ${prefs.weekNumbers ? 'numbered' : ''}" aria-label="Calendar" data-key="month"><header><button class="month-name" ${on('month:step', 0)} title="Back to today"><b>${dateText(first, { month: 'long', year: 'numeric' })}</b>${other ? `<small>${esc(other)}</small>` : ''}</button>${step(-1, 'Previous month', 'back')}${step(1, 'Next month', 'forward')}</header><div class="month-days">${prefs.weekNumbers ? '<b></b>' : ''}${names.join('')}${weeks.map((week) => number(week) + week.map((day) => dayButton(day, now, onDay)).join('')).join('')}</div><div class="month-today">${todayList(now)}</div></section>`;
}

/** The arrow keys go from day to day, and into the next month at its end. */
function onKey(event) {
  const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[event.key];
  const day = event.target.closest?.('.month-days button');
  if (!step || !day) return;
  event.preventDefault();
  event.stopPropagation();
  const turned = document.documentElement.dir === 'rtl' && Math.abs(step) === 1 ? -step : step;
  const [year, month, date] = day.dataset.value.split('-').map(Number);
  const goal = dayKey(new Date(year, month - 1, date + turned));
  const find = () => $$('.month-days button').find(({ dataset }) => dataset.value === goal);
  if (!find()) turn(Math.sign(turned));
  find()?.focus();
}

let redraw = () => {};
function turn(by) {
  away = by ? away + Number(by) : 0;
  redraw();
}

export function initMonthCard(draw) {
  redraw = draw;
  registerActions({ 'month:step': (by) => turn(Number(by)) });
  $('#notification-center').addEventListener('keydown', onKey);
}
