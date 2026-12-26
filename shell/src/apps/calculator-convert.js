/** The converter of Calculator: units, money with the rates of the day, and dates. */
import { inRow } from '../core/language.js';
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { FormulaError, grouped, solve, written } from '../core/formula.js';
import { isFresh } from '../core/fresh.js';
import { prefs, setPref } from '../core/prefs.js';
import { dateText } from '../core/region.js';
import { call, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import {
  addToDate,
  between,
  changeMoney,
  convert,
  converted,
  currencies,
  currencyName,
  measures,
  readRates,
} from '../data/units.js';

/** The same free list of rates at two places. It needs no account and is told nothing. */
const RATES = [
  'https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/usd.min.json',
  'https://latest.currency-api.pages.dev/v1/currencies/usd.min.json',
];
const RATES_LAST = 6 * 3_600_000;

let draw = () => {};
const today = () => new Date().toLocaleDateString('sv');
const state = {
  ...{ value: '1', loading: false, problem: '', asked: 0 },
  ...{ first: today(), last: today(), start: today(), years: 0, months: 0, days: 0 },
};

const kinds = {
  money: 'Money',
  ...Object.fromEntries(Object.entries(measures).map(([id, { name }]) => [id, name])),
  date: 'Dates',
};
const kind = () =>
  Object.hasOwn(kinds, prefs.calcConvert?.measure) ? prefs.calcConvert.measure : 'length';

const unitsOf = (measure) =>
  measure === 'money'
    ? currencies.map((code) => [code, `${currencyName(code)} (${code})`])
    : measures[measure].units;
/** The two units that are shown, as they were left. */
function pair(measure) {
  const usual = measure === 'money' ? ['USD', 'EGP'] : measures[measure].from;
  const known = unitsOf(measure).map(([id]) => id);
  const kept = prefs.calcConvert?.units?.[measure] ?? [];
  return usual.map((unit, at) => (known.includes(kept[at]) ? kept[at] : unit));
}
const setPair = (measure, units) =>
  setPref('calcConvert', { measure, units: { ...prefs.calcConvert?.units, [measure]: units } });

/* ---------- Money ---------- */

async function askRates() {
  if (!system || state.loading || isFresh(state.asked, 60_000)) return;
  if (prefs.calcRates && isFresh(prefs.calcRates.time, RATES_LAST)) return;
  Object.assign(state, { loading: true, asked: Date.now(), problem: '' });
  for (const address of RATES) {
    try {
      const { status, text } = await call('web.fetch', address);
      if (status !== 200) throw new Error(`The exchange rate service answered ${status}`);
      setPref('calcRates', { ...readRates(text), time: Date.now() });
      state.problem = '';
      break;
    } catch (error) {
      state.problem = error instanceof SyntaxError ? 'The rates could not be read' : error.message;
    }
  }
  state.loading = false;
  draw();
}

const dayText = (date) =>
  dateText(new Date(`${date}T12:00`), { day: 'numeric', month: 'long', year: 'numeric' });

function moneyNote() {
  if (!system) return 'In the installed system, the rates come from the internet.';
  if (!prefs.calcRates) return state.loading ? 'Loading the exchange rates…' : state.problem;
  return `Rates of ${dayText(prefs.calcRates.date)} from a free public list. Banks use their own rates.${state.problem ? ` ${state.problem}.` : ''}`;
}

/* ---------- Markup ---------- */

const chooser = (name, options, chosen, label) =>
  `<label class="select"><select data-convert="${name}" aria-label="${label}">${options.map(([id, text]) => `<option value="${id}" ${id === chosen ? 'selected' : ''}>${esc(text)}</option>`).join('')}</select>${symbol('select', 2.2)}</label>`;

export const convertTitle = () =>
  chooser('measure', Object.entries(kinds), kind(), 'What to convert');

/** The number in the field, which can be a sum such as 3 × 4.5. */
function wanted() {
  try {
    return solve(state.value);
  } catch (error) {
    if (error instanceof FormulaError) return NaN;
    throw error;
  }
}
/** Money has two digits after the point, unless it would be nothing then. */
function textOf(measure, value) {
  if (!Number.isFinite(value)) return '–';
  if (measure !== 'money') return grouped(written(converted(value)));
  return grouped(
    Math.abs(value) >= 0.1 || !value ? value.toFixed(2) : String(Number(value.toPrecision(3))),
  );
}

function unitsBody(measure) {
  const [from, to] = pair(measure);
  const value = wanted();
  const rates = prefs.calcRates;
  const become = (unit) => {
    if (measure !== 'money') return convert(measure, value, from, unit);
    return rates?.rates[from] && rates.rates[unit] ? changeMoney(value, from, unit, rates) : NaN;
  };
  const units = unitsOf(measure);
  const others = units
    .filter(([id]) => id !== from && id !== to)
    .slice(0, measure === 'money' ? 14 : 30)
    .map(
      ([id, name]) =>
        `<button ${on('calculator:unit', id)} title="Convert to this currency"><span>${esc(name)}</span><b>${textOf(measure, become(id))}</b></button>`,
    );
  const note = measure === 'money' ? `<p class="calc-note">${esc(moneyNote())}</p>` : '';
  return `<div class="calc-pair"><div><input data-convert="value" value="${esc(state.value)}" inputmode="decimal" autocomplete="off" spellcheck="false" maxlength="60" aria-label="Number to convert">${chooser('from', units, from, 'From')}</div><button class="calc-swap" ${on('calculator:swap')} aria-label="Swap" title="Swap">${symbol('swap', 2)}</button><div><output>${textOf(measure, become(to))}</output>${chooser('to', units, to, 'To')}</div></div>${note}<div class="calc-others">${others.join('')}</div>`;
}

const many = (count, word) => `${count} ${word}${count === 1 ? '' : 's'}`;
function dateBody() {
  const dates = state.first && state.last ? between(state.first, state.last) : null;
  const parts =
    dates &&
    [
      dates.years && many(dates.years, 'year'),
      dates.months && many(dates.months, 'month'),
      dates.rest && many(dates.rest, 'day'),
    ].filter(Boolean);
  const weeks = dates && Math.floor(dates.days / 7);
  const field = (name, label) =>
    `<label>${label}<input type="date" data-convert="${name}" value="${state[name]}" min="0100-01-01" max="9999-12-31"></label>`;
  const count = (name, label) =>
    `<label>${label}<input type="number" data-convert="${name}" value="${state[name]}" min="-9999" max="9999" step="1"></label>`;
  const end = state.start && addToDate(state.start, state);
  return `<section class="calc-dates"><h3>Between two dates</h3>${field('first', 'From')}${field('last', 'To')}<output>${dates ? `<b>${many(dates.days, 'day')}</b>${parts.length > 1 || dates.days > 30 ? `<small>${inRow(parts)}</small>` : ''}${weeks ? `<small>${many(weeks, 'week')}${dates.days % 7 ? ` and ${many(dates.days % 7, 'day')}` : ''}</small>` : ''}` : '<small>Choose two dates.</small>'}</output></section>
    <section class="calc-dates"><h3>Before or after a date</h3>${field('start', 'Date')}<div>${count('years', 'Years')}${count('months', 'Months')}${count('days', 'Days')}</div><output>${end ? `<b>${dayText(end)}</b><small>${dateText(new Date(`${end}T12:00`), { weekday: 'long' })}</small>` : '<small>This date does not exist here.</small>'}</output></section>`;
}

export function convertBody() {
  const measure = kind();
  if (measure === 'money') askRates();
  return `<div class="calc-convert" data-key="${measure}">${measure === 'date' ? dateBody() : unitsBody(measure)}</div>`;
}

export function initConvert(redraw) {
  draw = redraw;
  registerActions({
    'calculator:swap'() {
      const measure = kind();
      setPair(measure, pair(measure).toReversed());
      draw();
    },
    'calculator:unit'(id) {
      const measure = kind();
      setPair(measure, [pair(measure)[0], id]);
      draw();
    },
  });
  const change = ({ target }) => {
    const name = target.dataset?.convert;
    if (!name || !target.closest('.calculator')) return;
    const measure = kind();
    const [from, to] = measure === 'date' ? [] : pair(measure);
    if (name === 'measure') setPref('calcConvert', { ...prefs.calcConvert, measure: target.value });
    // The other unit makes room when it is chosen on both sides.
    else if (name === 'from') setPair(measure, [target.value, target.value === to ? from : to]);
    else if (name === 'to') setPair(measure, [target.value === from ? to : from, target.value]);
    else if (['years', 'months', 'days'].includes(name))
      state[name] = Math.trunc(Math.max(-9999, Math.min(9999, Number(target.value) || 0)));
    else state[name] = target.value;
    draw();
  };
  document.addEventListener('input', change);
}
