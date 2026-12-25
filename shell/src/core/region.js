/**
 * How dates, times, numbers and measures are written, after the settings of Language & Region.
 * "auto" in a setting means: as it is usual in the country.
 */
import {
  FAHRENHEIT,
  LETTER,
  MILES,
  MONTH_FIRST,
  countryOfZone,
  currencyOf,
  firstDayOf,
  hasTwelveHours,
  weekendOf,
} from '../data/regions.js';
import { onPrefChange, prefs } from './prefs.js';

/** One language of the world for each way to write 1234567.8 */
export const numberStyles = {
  'en-US': '1,234,567.8',
  'de-DE': '1.234.567,8',
  'fr-FR': '1 234 567,8',
  'de-CH': '1’234’567.8',
  'en-IN': '12,34,567.8',
};

const ownZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** Making a format is slow and using one is fast, so they are kept until a setting changes. */
const kept = new Map();
function keep(key, make) {
  if (!kept.has(key)) kept.set(key, make());
  return kept.get(key);
}
onPrefChange(() => kept.clear());

/** The chosen country, or the one that the time zone belongs to. */
export const country = () =>
  prefs.region ?? keep('country', () => countryOfZone(ownZone()) ?? 'US');

const chosen = (key, usual) => (prefs[key] === 'auto' ? usual() : prefs[key]);

/** 0 is Sunday. */
export const firstDay = () => Number(chosen('firstDay', () => firstDayOf(country())));
export const isWeekend = (date) =>
  keep('weekend', () => weekendOf(country())).includes(date.getDay());
export const twelveHours = () =>
  chosen('clockHours', () => (hasTwelveHours(country()) ? '12' : '24')) === '12';
export const dateOrder = () =>
  chosen('dateOrder', () => (MONTH_FIRST.includes(country()) ? 'mdy' : 'dmy'));
export const currency = () => chosen('currency', () => currencyOf(country()));
export const temperature = () =>
  chosen('temperature', () => (FAHRENHEIT.includes(country()) ? 'f' : 'c'));
export const measurement = () =>
  chosen('measurement', () =>
    MILES.includes(country()) ? 'us' : country() === 'GB' ? 'uk' : 'metric',
  );
export const paper = () => chosen('paper', () => (LETTER.includes(country()) ? 'Letter' : 'A4'));

/* ---------- Dates and times ---------- */

/** The language of names of days and months, with the order that belongs to it. */
function dateLocale() {
  if (prefs.language === 'en') return dateOrder() === 'dmy' ? 'en-GB' : 'en-US';
  const [local] = Intl.DateTimeFormat.supportedLocalesOf([`${prefs.language}-${country()}`]);
  return `${local ?? prefs.language}-u-nu-latn-ca-gregory`;
}

const dateFormat = (locale, options) =>
  keep(`${locale}${JSON.stringify(options)}`, () => new Intl.DateTimeFormat(locale, options));

/** With names, such as Fri 25 Dec. `options` are the ones of Intl.DateTimeFormat. */
export const dateText = (date, options) => dateFormat(dateLocale(), options).format(date);

/**
 * The same for a program that puts in the day by itself: "{w} {d} {m}", and the names of all days
 * and months in the forms that belong there. The first day is Sunday.
 */
export function dateShape(options) {
  const holes = { weekday: '{w}', day: '{d}', month: '{m}' };
  // Signs that nobody sees only say in which direction the text goes.
  const partsOf = (date) =>
    dateFormat(dateLocale(), options)
      .formatToParts(date)
      .map(({ type, value }) => ({ type, value: value.replace(/[\u200e\u200f\u061c]/g, '') }));
  const nameOf = (type, date) => partsOf(date).find((part) => part.type === type).value;
  return {
    shape: partsOf(new Date(2026, 1, 1, 12))
      .map(({ type, value }) => holes[type] ?? value)
      .join('')
      .replace(',', ''),
    weekdays: Array.from({ length: 7 }, (_, at) =>
      nameOf('weekday', new Date(2026, 1, 1 + at, 12)),
    ),
    months: Array.from({ length: 12 }, (_, at) => nameOf('month', new Date(2026, at, 1, 12))),
  };
}

/** A day with the time, such as 25 Dec 2026, 09:41. `style` is one of Intl.DateTimeFormat. */
export const momentText = (date, style = 'medium') =>
  `${dateText(date, { dateStyle: style })}, ${timeText(date)}`;

/** In digits, such as 25/12/2026. */
export function shortDate(date) {
  const day = String(date.getDate()).padStart(2, '0');
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const year = date.getFullYear();
  if (dateOrder() === 'ymd') return `${year}-${month}-${day}`;
  return dateOrder() === 'mdy' ? `${month}/${day}/${year}` : `${day}/${month}/${year}`;
}

/** Such as 9:41 AM or 09:41. `zone` is another place of the world. */
export function timeText(date, { seconds = false, zone } = {}) {
  const twelve = twelveHours();
  // In British English the halves of the day are "am" and "pm", which is not the style here.
  const locale = prefs.language === 'en' ? 'en-US' : dateLocale();
  return dateFormat(locale, {
    hour: twelve ? 'numeric' : '2-digit',
    minute: '2-digit',
    ...(seconds && { second: '2-digit' }),
    ...(zone && { timeZone: zone }),
    hourCycle: twelve ? 'h12' : 'h23',
  }).format(date);
}

/** A full hour, such as 9 AM or 09:00. */
export const hourText = (date) =>
  twelveHours()
    ? dateFormat(prefs.language === 'en' ? 'en-US' : dateLocale(), {
        hour: 'numeric',
        hourCycle: 'h12',
      }).format(date)
    : timeText(date);

/** The date in a second calendar, such as 16 Rajab 1448 AH, or nothing. */
export function secondDate(date, options = { day: 'numeric', month: 'long', year: 'numeric' }) {
  if (prefs.secondCalendar === 'none') return '';
  const language = prefs.language === 'en' ? 'en-GB' : prefs.language;
  return dateFormat(`${language}-u-nu-latn-ca-${prefs.secondCalendar}`, options).format(date);
}

/** Hours between two places at one moment, such as 5.5 */
export function hoursBetween(zone, date = new Date(), from = undefined) {
  const at = (timeZone) => {
    const parts = dateFormat('en-US', {
      ...(timeZone && { timeZone }),
      hourCycle: 'h23',
      year: 'numeric',
      month: 'numeric',
      day: 'numeric',
      hour: 'numeric',
      minute: 'numeric',
    }).formatToParts(date);
    const [year, month, day, hour, minute] = ['year', 'month', 'day', 'hour', 'minute'].map(
      (type) => Number(parts.find((part) => part.type === type).value),
    );
    return Date.UTC(year, month - 1, day, hour, minute);
  };
  return (at(zone) - at(from)) / 3_600_000;
}

/** The week of the year after ISO 8601, which begins on Monday. */
export function weekNumber(date) {
  const day = new Date(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()));
  day.setUTCDate(day.getUTCDate() + 4 - (day.getUTCDay() || 7));
  return Math.ceil(((day - Date.UTC(day.getUTCFullYear(), 0, 1)) / 86_400_000 + 1) / 7);
}

/* ---------- Real apps ---------- */

/** Names of the C library, without "_" and a country they do not exist. */
const usualLocale = (code) => {
  const { language, region } = new Intl.Locale(`und-${code}`).maximize();
  return `${language}_${region}`;
};

/**
 * The formats for apps that are not a part of the shell, as lists of names of the C library: the
 * first one that exists counts. In English the order and the clock are taken from a country that
 * has the same ones, because an Egypt in English does not exist there.
 */
export function appLocales() {
  const { language } = prefs;
  const isEnglish = language === 'en';
  const own = `${language}_${country()}`;
  const twelve = twelveHours();
  const byOrder = {
    mdy: ['en_US'],
    dmy: twelve ? ['en_AU', 'en_GB'] : ['en_GB'],
    ymd: twelve ? ['en_CA'] : ['en_DK', 'en_CA'],
  };
  const usual = usualLocale(country());
  const numbers = prefs.numbers === 'auto' ? [own, usual] : [prefs.numbers.replace('-', '_')];
  return {
    LANG: isEnglish ? ['en_US'] : [own, usualLocale(new Intl.Locale(language).maximize().region)],
    LC_TIME: isEnglish ? byOrder[dateOrder()] : [own, usual, 'en_GB'],
    LC_NUMERIC: [...numbers, 'en_US'],
    LC_MONETARY: [usualLocale(moneyCountry()), 'en_US'],
    LC_PAPER: [paper() === 'A4' ? 'en_GB' : 'en_US'],
    LC_MEASUREMENT: [measurement() === 'us' ? 'en_US' : 'en_GB'],
    clock: twelve ? '12h' : '24h',
  };
}

/** Where the currency is at home. */
function moneyCountry() {
  const code = currency();
  if (currencyOf(country()) === code) return country();
  return { EUR: 'DE', USD: 'US', GBP: 'GB', CHF: 'CH' }[code] ?? code.slice(0, 2);
}

/* ---------- Numbers and measures ---------- */

function numberLocale() {
  if (prefs.numbers !== 'auto') return prefs.numbers;
  return keep('numbers', () => `${new Intl.Locale(`und-${country()}`).maximize()}-u-nu-latn`);
}

/** `options` are the ones of Intl.NumberFormat. */
export const numberText = (value, options = {}) =>
  keep(
    `${numberLocale()} ${JSON.stringify(options)}`,
    () => new Intl.NumberFormat(numberLocale(), options),
  ).format(value);

/** With exactly this many digits after the point. */
export const decimal = (value, digits) =>
  numberText(value, { minimumFractionDigits: digits, maximumFractionDigits: digits });

export const moneyText = (value, code = currency()) => {
  const language = prefs.language === 'en' ? 'en-US' : `${prefs.language}-u-nu-latn`;
  const symbol = new Intl.NumberFormat(language, { style: 'currency', currency: code })
    .formatToParts(0)
    .find((part) => part.type === 'currency').value;
  const { maximumFractionDigits: digits } = new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: code,
  }).resolvedOptions();
  return `${symbol}${/^\p{Sc}$/u.test(symbol) ? '' : ' '}${decimal(value, digits)}`;
};

/** From Celsius to a whole number in the chosen scale. */
export const degrees = (celsius) =>
  Math.round(temperature() === 'f' ? celsius * 1.8 + 32 : celsius);

const inMiles = () => measurement() !== 'metric';
export const speedText = (kilometers) =>
  inMiles() ? `${Math.round(kilometers / 1.609344)} mph` : `${Math.round(kilometers)} km/h`;
export const distanceText = (kilometers) =>
  inMiles() ? `${Math.round(kilometers / 1.609344)} miles` : `${Math.round(kilometers)} km`;
