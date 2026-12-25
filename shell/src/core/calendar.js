/** Calendar maths with no DOM, so it can be tested on its own. */

/** Days since the week began. `firstDay` is the day that weeks begin with, and 0 is Sunday. */
export const dayOfWeek = (date, firstDay = 0) => (date.getDay() - firstDay + 7) % 7;

/** Weeks of a month as rows of { day, inMonth, date }. */
export function monthGrid(year, month, firstDay = 0) {
  const first = new Date(year, month, 1);
  const before = dayOfWeek(first, firstDay);
  const days = new Date(year, month + 1, 0).getDate();
  const cells = Math.ceil((before + days) / 7) * 7;
  const weeks = [];
  for (let i = 0; i < cells; i++) {
    const date = new Date(year, month, i - before + 1);
    if (i % 7 === 0) weeks.push([]);
    weeks.at(-1).push({ day: date.getDate(), inMonth: date.getMonth() === first.getMonth(), date });
  }
  return weeks;
}

export const isSameDay = (a, b) => a.toDateString() === b.toDateString();
