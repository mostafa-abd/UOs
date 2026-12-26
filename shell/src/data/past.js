/** Words and order for earlier versions of files. The bridge finds them, see system/src/past.rs. */

import { isTurned, t } from '../core/language.js';
import { dateText, timeText } from '../core/region.js';

const startOfDay = (time) => new Date(new Date(time).setHours(0, 0, 0, 0));

const hour = (time) => timeText(new Date(time));

/** "Today", "Yesterday", "Monday, December 21". */
export function dayOf(seconds, now = Date.now()) {
  const days = Math.round((startOfDay(now) - startOfDay(seconds * 1000)) / 86400000);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  return dateText(new Date(seconds * 1000), {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
  });
}

/** [{ day, times: [{ time, text }] }], the newest first. `times` are seconds, the newest first. */
export function byDay(times, now = Date.now()) {
  const days = [];
  for (const time of times) {
    const day = dayOf(time, now);
    if (days.at(-1)?.day !== day) days.push({ day, times: [] });
    days.at(-1).times.push({ time, text: hour(time * 1000) });
  }
  return days;
}

/** "Today, 2:00 PM" */
export const momentOf = (seconds, now = Date.now()) =>
  `${t(dayOf(seconds, now))}${isTurned() ? '،' : ','} ${hour(seconds * 1000)}`;

/** A part for the name of a file, so without what other systems do not allow there: "Dec 24, 14.05" */
export function noteOf(seconds) {
  const time = new Date(seconds * 1000);
  const day = time.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
  const two = (number) => String(number).padStart(2, '0');
  return `${day}, ${two(time.getHours())}.${two(time.getMinutes())}`;
}

export const stateNames = { gone: 'Deleted since then', changed: 'Changed since then', same: '' };

/** Hidden files, disks and the Trash have no earlier versions here. */
export const hasPast = (path) =>
  typeof path === 'string' &&
  !path.startsWith('/') &&
  !path.split('/').some((name) => /^\./.test(name));

export const folderOf = (path) => path.split('/').slice(0, -1).join('/');
export const nameOf = (path) => path.split('/').at(-1);
