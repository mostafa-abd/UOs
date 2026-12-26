/**
 * On which days an event happens, with no DOM. Days are whole numbers here, counted from 1970, so no
 * time zone can move them.
 *
 * What an event says about it: `repeat` is never, daily, weekly, monthly or yearly, and with `every: 2`
 * it is every second week. `days` are the chosen weekdays, 0 is Sunday. It ends with `until`, the last
 * possible day, or after `count` times. `except` are days on which it does not happen, and `also` are
 * more days. `rule` is what the files of calendars know beyond that, such as
 * "FREQ=MONTHLY;BYDAY=2TU", and `repeat` is then the nearest of ours.
 */
const DAY = 86_400_000;
const NAMES = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];
export const kinds = { daily: 'DAILY', weekly: 'WEEKLY', monthly: 'MONTHLY', yearly: 'YEARLY' };
/** A rule that never fits, such as February 30, has an end too. */
const MOST = 50_000;
/** So far the times of a rule are counted one by one. One that goes on for longer has no end here. */
const MOST_COUNTED = 10_000;
/** A longer rule is not one that somebody chose. */
const LONGEST_RULE = 1000;
/** Nothing repeats more seldom. A file can have any number there. */
const MOST_APART = 100_000;
/** The days that have a name with four digits for the year: 1000-01-01 to 9999-12-31. */
const FIRST_DAY = -354_285;
export const LAST_DAY = 2_932_896;

export function numberOfDay(key) {
  const [year, month, day] = key.split('-').map(Number);
  return Math.round(Date.UTC(year, month - 1, day) / DAY);
}
export const keyOfDay = (number) =>
  new Date((Math.min(LAST_DAY, Math.max(FIRST_DAY, number)) || 0) * DAY).toISOString().slice(0, 10);
export const addDays = (key, days) => keyOfDay(numberOfDay(key) + days);
export const weekdayOf = (number) => (((number + 4) % 7) + 7) % 7;
export const weekdayOfKey = (key) => weekdayOf(numberOfDay(key));

/** A day as [year, month, date]. Counted without a Date, because a rule can ask for very many. */
export function partsOf(number) {
  // The year begins with March here, so the odd day is its last one. An era has 400 years.
  const days = number + 719_468;
  const era = Math.floor(days / 146_097);
  const inEra = days - era * 146_097;
  const years = Math.floor(
    (inEra - Math.floor(inEra / 1460) + Math.floor(inEra / 36_524) - Math.floor(inEra / 146_096)) /
      365,
  );
  const inYear = inEra - (365 * years + Math.floor(years / 4) - Math.floor(years / 100));
  const month = Math.floor((5 * inYear + 2) / 153);
  const date = inYear - Math.floor((153 * month + 2) / 5) + 1;
  return [years + era * 400 + (month > 9 ? 1 : 0), (month + 2) % 12, date];
}
const dayOf = (year, month, day) => Math.round(Date.UTC(year, month, day) / DAY);

/* ---------- Rules as text ---------- */

/** "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE" as { freq, interval, byDay, … }, or null. */
export function readRule(text) {
  const parts = Object.fromEntries(
    text
      .toUpperCase()
      .split(';')
      .map((part) => part.split('=', 2)),
  );
  const freq = parts.FREQ;
  if (!Object.values(kinds).includes(freq)) return null;
  // Nobody makes these for a calendar, and a wrong day is worse than the nearest rule of ours.
  if (parts.BYYEARDAY || parts.BYWEEKNO) return null;
  // Each one counts once, however often a file has it.
  const numbers = (name) =>
    [...new Set(parts[name]?.split(',').map(Number))].filter(
      (number) => Number.isInteger(number) && number && Math.abs(number) <= 366,
    );
  const names = [...(parts.BYDAY ?? '').matchAll(/([+-]?\d+)?(SU|MO|TU|WE|TH|FR|SA)/g)];
  const byDay = [...new Map(names.map(([one, at, name]) => [one, [at, name]])).values()]
    .map(([at, name]) => ({ at: Number(at ?? 0), day: NAMES.indexOf(name) }))
    .filter(({ at }) => Math.abs(at) <= 53);
  return {
    freq,
    interval: Math.min(MOST_APART, Math.max(1, Number.parseInt(parts.INTERVAL, 10) || 1)),
    count: Number.parseInt(parts.COUNT, 10) || null,
    until: parts.UNTIL ?? null,
    byDay,
    byMonthDay: numbers('BYMONTHDAY'),
    byMonth: numbers('BYMONTH').map((month) => month - 1),
    bySetPos: numbers('BYSETPOS'),
    weekStart: Math.max(0, NAMES.indexOf(parts.WKST ?? 'MO')),
  };
}

/** The rule of an event for a file, without its end. */
export function ruleText({ repeat, every = 1, days, rule }) {
  if (rule) return rule;
  const parts = [`FREQ=${kinds[repeat]}`];
  if (every > 1) parts.push(`INTERVAL=${every}`);
  if (repeat === 'weekly' && days?.length)
    parts.push(`BYDAY=${days.map((day) => NAMES[day]).join(',')}`);
  return parts.join(';');
}

/** The rule of a file as { repeat, every, days, count } or with a `rule`. `date` is the first day. */
export function repeatFrom(text, date) {
  const rule = text.length > LONGEST_RULE ? null : readRule(text);
  if (!rule) {
    const near = Object.entries(kinds).find(([, freq]) => text.toUpperCase().includes(freq));
    return near ? { repeat: near[0] } : { repeat: 'never' };
  }
  const { interval, count, byDay, byMonthDay, byMonth, bySetPos, weekStart } = rule;
  const [, month, day] = partsOf(numberOfDay(date));
  const repeat = Object.keys(kinds).find((name) => kinds[name] === rule.freq);
  const base = { repeat, ...(interval > 1 && { every: interval }), ...(count && { count }) };
  const own = () => ({
    ...base,
    rule: text
      .toUpperCase()
      .split(';')
      .filter((part) => part && !/^(COUNT|UNTIL)=/.test(part))
      .join(';'),
  });
  if (bySetPos.length || byDay.some(({ at }) => at)) return own();
  const isSame = (list, value) => !list.length || (list.length === 1 && list[0] === value);
  const days = [...new Set(byDay.map((one) => one.day))].sort();
  if (repeat === 'weekly') {
    if (byMonth.length || byMonthDay.length) return own();
    // The start of the week only matters when some weeks are left out.
    if (interval > 1 && days.length > 1 && weekStart !== 1) return own();
    return isSame(days, weekdayOfKey(date)) ? base : { ...base, days };
  }
  if (repeat === 'daily' && days.length && interval === 1 && !byMonth.length && !byMonthDay.length)
    return { ...base, repeat: 'weekly', days };
  if (days.length || (repeat === 'daily' && (byMonth.length || byMonthDay.length))) return own();
  if (repeat !== 'daily' && !isSame(byMonthDay, day)) return own();
  if (repeat === 'yearly' ? !isSame(byMonth, month) : byMonth.length) return own();
  return base;
}

/* ---------- Days ---------- */

/** The days of a month that a rule names, from its first day on. */
function inMonth(rule, year, month, usual) {
  const count = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
  const first = dayOf(year, month, 1);
  const byNumber = rule.byMonthDay
    .map((day) => (day < 0 ? count + day + 1 : day))
    .filter((day) => day > 0 && day <= count);
  const fits = (day) => {
    const weekday = weekdayOf(first + day - 1);
    return rule.byDay.some(
      ({ at, day: wanted }) =>
        wanted === weekday &&
        (!at || (at > 0 ? Math.ceil(day / 7) === at : Math.ceil((count - day + 1) / 7) === -at)),
    );
  };
  let days;
  if (rule.byDay.length)
    days = Array.from({ length: count }, (_, at) => at + 1).filter(
      (day) => fits(day) && (!rule.byMonthDay.length || byNumber.includes(day)),
    );
  else days = rule.byMonthDay.length ? byNumber : usual <= count ? [usual] : [];
  return [...new Set(days)].sort((a, b) => a - b).map((day) => first + day - 1);
}

/** One set of days after the other, in order. Some can be before the start. */
function* sets(rule, start, from) {
  const [year, month, day] = partsOf(start);
  const { freq, interval, byDay } = rule;
  // Nobody has to look at the years before.
  const skip = (length) => Math.max(0, Math.floor((from - start) / (length * interval)) - 1);
  const skipParts = (apart) => Math.max(0, Math.floor(apart / interval) - 1);
  const [fromYear, fromMonth] = partsOf(from);
  if (freq === 'DAILY') {
    for (let at = skip(1); ; at++) {
      const now = start + at * interval;
      const [, itsMonth, itsDay] = partsOf(now);
      const isIn =
        (!byDay.length || byDay.some((one) => one.day === weekdayOf(now))) &&
        (!rule.byMonth.length || rule.byMonth.includes(itsMonth)) &&
        (!rule.byMonthDay.length || rule.byMonthDay.includes(itsDay));
      yield [now, isIn ? [now] : []];
    }
  }
  if (freq === 'WEEKLY') {
    const back = (weekdayOf(start) - rule.weekStart + 7) % 7;
    const days = byDay.length ? byDay.map((one) => one.day) : [weekdayOf(start)];
    const places = [...new Set(days.map((one) => (one - rule.weekStart + 7) % 7))].sort();
    for (let at = skip(7); ; at++) {
      const week = start - back + at * 7 * interval;
      const all = places
        .map((place) => week + place)
        .filter((one) => !rule.byMonth.length || rule.byMonth.includes(partsOf(one)[1]));
      yield [week, all];
    }
  }
  if (freq === 'MONTHLY') {
    for (let at = skipParts((fromYear - year) * 12 + fromMonth - month); ; at++) {
      const now = new Date(Date.UTC(year, month + at * interval, 1));
      const [itsYear, itsMonth] = [now.getUTCFullYear(), now.getUTCMonth()];
      const isIn = !rule.byMonth.length || rule.byMonth.includes(itsMonth);
      yield [dayOf(itsYear, itsMonth, 1), isIn ? inMonth(rule, itsYear, itsMonth, day) : []];
    }
  }
  for (let at = skipParts(fromYear - year); ; at++) {
    const now = year + at * interval;
    let months = rule.byMonth;
    // "The last Friday" without a month is one of the year, and nobody's calendar writes that.
    if (!months.length)
      months = byDay.length || rule.byMonthDay.length ? [...Array(12).keys()] : [month];
    const all = [...months].sort((a, b) => a - b).flatMap((one) => inMonth(rule, now, one, day));
    yield [dayOf(now, 0, 1), all];
  }
}

/** Every day of a rule as [day, true], and [day, false] where a month or a week has none. */
function* fitting(rule, start, from) {
  yield [start, true];
  for (const [first, days] of sets(rule, start, from)) {
    const isChosen = (_, at) =>
      rule.bySetPos.some((place) => (place > 0 ? place - 1 : days.length + place) === at);
    const chosen = rule.bySetPos.length ? days.filter(isChosen) : days;
    if (!chosen.length) yield [first, false];
    for (const day of chosen) if (day > start) yield [day, true];
  }
}

/** The days of a rule from its start to a last one. The days long before `from` are left out. */
function* upTo(rule, start, from, last, most = MOST) {
  let turns = 0;
  for (const [day, isReal] of fitting(rule, start, from)) {
    if (!(day <= last) || ++turns > most) return;
    if (isReal) yield day;
  }
}

/** The last day of a rule with a number of times. */
function lastOf(rule, start, count) {
  const { freq, interval, byDay } = rule;
  const isPlain = !rule.byMonth.length && !rule.byMonthDay.length && !rule.bySetPos.length;
  if (freq === 'DAILY' && isPlain && !byDay.length) return start + (count - 1) * interval;
  if (freq === 'WEEKLY' && isPlain) {
    const back = (weekdayOf(start) - rule.weekStart + 7) % 7;
    const chosen = byDay.length ? byDay.map(({ day }) => (day - rule.weekStart + 7) % 7) : [back];
    const places = [...new Set(chosen)].sort((a, b) => a - b);
    const early = places.filter((place) => place > back);
    // The first day always counts, also when the rule does not name it.
    if (count <= 1 + early.length) return count === 1 ? start : start - back + early[count - 2];
    const left = count - 2 - early.length;
    const weeks = 1 + Math.floor(left / places.length);
    return start - back + weeks * 7 * interval + places[left % places.length];
  }
  let times = 0;
  for (const day of upTo(rule, start, start, LAST_DAY, MOST_COUNTED))
    if (++times >= count) return day;
  return LAST_DAY;
}

/** Counting takes long for some rules, so it is done once for each event. */
const counted = new WeakMap();
function endOf(event, rule, start) {
  if (!(event.count > 0)) return LAST_DAY;
  const key = [event.date, event.count, ruleText(event)].join(' ');
  if (counted.get(event)?.key !== key)
    counted.set(event, { key, last: lastOf(rule, start, Math.floor(event.count)) });
  return counted.get(event).last;
}

/** The days of an event between two numbers of days, in order. Not more than `most`. */
export function daysBetween(event, from, to, most = Infinity) {
  const start = numberOfDay(event.date);
  const inRange = (day) => day >= from && day <= to;
  const gone = new Set(event.except ?? []);
  const more = (event.also ?? []).map(numberOfDay).filter(inRange);
  const found = [];
  if (!event.repeat || event.repeat === 'never' || !kinds[event.repeat]) {
    if (inRange(start)) found.push(start);
  } else {
    const rule = readRule(ruleText(event));
    const until = event.until ? numberOfDay(event.until) : to;
    const last = Math.min(to, until, endOf(event, rule, start));
    for (const day of upTo(rule, start, from, last)) {
      if (day >= from) found.push(day);
      // Those that are left out are taken away below.
      if (found.length >= most + gone.size) break;
    }
  }
  const all = more.length ? [...new Set([...found, ...more])].sort((a, b) => a - b) : found;
  return gone.size ? all.filter((day) => !gone.has(keyOfDay(day))) : all;
}

/** How often an event happened before a day, with the times that were left out. */
export const timesBefore = (event, key) =>
  daysBetween({ ...event, except: [], also: [] }, numberOfDay(event.date), numberOfDay(key) - 1)
    .length;

export const doesRepeat = ({ repeat, also }) =>
  Boolean((repeat && repeat !== 'never') || also?.length);
