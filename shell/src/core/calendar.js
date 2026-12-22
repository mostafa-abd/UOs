/** Calendar maths with no DOM, so it can be tested on its own. */
export const weekdayInitials = ['S', 'M', 'T', 'W', 'T', 'F', 'S'];

/** Weeks of a month as rows of { day, inMonth, date }. Weeks start on Sunday. */
export function monthGrid(year, month) {
  const first = new Date(year, month, 1);
  const days = new Date(year, month + 1, 0).getDate();
  const cells = Math.ceil((first.getDay() + days) / 7) * 7;
  const weeks = [];
  for (let i = 0; i < cells; i++) {
    const date = new Date(year, month, i - first.getDay() + 1);
    if (i % 7 === 0) weeks.push([]);
    weeks.at(-1).push({ day: date.getDate(), inMonth: date.getMonth() === first.getMonth(), date });
  }
  return weeks;
}

export const isSameDay = (a, b) => a.toDateString() === b.toDateString();
