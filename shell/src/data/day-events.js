/** What is on each day: the events of the calendars that are shown, and the birthdays from Contacts. */
import { dayKey, eventsBetween } from '../core/events.js';
import { birthdaysOn } from './birthdays.js';
import { birthdays, isHidden, shownEvents } from './calendars.js';
import { contacts } from './contacts.js';

/** Everything between two days, as a function that knows the events of each day. */
export function eventsFor(first, last) {
  const days = eventsBetween(shownEvents(), dayKey(first), dayKey(last));
  const people = isHidden(birthdays.id) ? [] : contacts();
  return (date) => [...birthdaysOn(people, date), ...(days.get(dayKey(date)) ?? [])];
}
