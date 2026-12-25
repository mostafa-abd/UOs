/** The birthdays from Contacts, as Calendar shows them. Nothing of them is kept twice. */
import { nameOfPerson } from './vcard.js';

export const COLOR = '#00a19a';

const ending = (number) => {
  const last = number % 100;
  return (last > 10 && last < 14 ? '' : ['', 'st', 'nd', 'rd'][number % 10]) || 'th';
};

/** The day and the month as "05-17". Who was born on February 29 has it on the 28th in most years. */
function dayIn(birthday, year) {
  const day = birthday.slice(-5);
  const isLeap = new Date(year, 1, 29).getMonth() === 1;
  return day === '02-29' && !isLeap ? '02-28' : day;
}

/** Events for the whole day. A year that is not known gives a birthday without a number. */
export function birthdaysOn(people, date) {
  const year = date.getFullYear();
  const day = [date.getMonth() + 1, date.getDate()].map((n) => `${n}`.padStart(2, '0')).join('-');
  return people
    .filter(({ birthday }) => birthday && dayIn(birthday, year) === day)
    .map((person) => {
      const age = year - Number(/^\d{4}/.exec(person.birthday)?.[0] ?? NaN);
      if (age < 0) return null;
      const count = age ? `${age}${ending(age)} ` : '';
      return {
        id: `person ${person.id}`,
        title: `${nameOfPerson(person)}’s ${count}birthday`,
        ...{ color: COLOR, allDay: true, start: 0, end: 0 },
      };
    })
    .filter(Boolean);
}
