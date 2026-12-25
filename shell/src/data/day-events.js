/** What is on a day: the events of the user and the birthdays from Contacts. */
import { eventsOn } from '../core/events.js';
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { birthdaysOn } from './birthdays.js';
import { contacts } from './contacts.js';
import { calendarEvents } from './demo.js';

export const calendars = { Home: '#0a84ff', Work: '#bf3fd6', Family: '#ff9500' };
export const colorOf = (event) => event.color ?? calendars[event.calendar] ?? calendars.Home;

const allEvents = () => (system ? prefs.events : [...calendarEvents, ...prefs.events]);
export const eventsOf = (date) => [
  ...birthdaysOn(contacts(), date),
  ...eventsOn(allEvents(), date),
];
