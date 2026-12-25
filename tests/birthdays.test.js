import assert from 'node:assert/strict';
import { test } from 'node:test';
import { birthdaysOn } from '../shell/src/data/birthdays.js';
import { emptyPerson } from '../shell/src/data/vcard.js';

const person = (first, birthday) => emptyPerson({ id: first, first, birthday });
const titles = (people, ...day) => birthdaysOn(people, new Date(...day)).map(({ title }) => title);

test('a birthday comes back each year with the right number', () => {
  const people = [person('Mia', '1990-05-07'), person('Ben', '2015-05-07'), person('Ada', '')];
  assert.deepEqual(titles(people, 2026, 4, 7), ['Mia’s 36th birthday', 'Ben’s 11th birthday']);
  assert.deepEqual(titles(people, 2011, 4, 7), ['Mia’s 21st birthday']);
  assert.deepEqual(titles(people, 1990, 4, 7), ['Mia’s birthday']);
  assert.deepEqual(titles(people, 2026, 4, 8), []);
});

test('a birthday without a year, and one on February 29', () => {
  const people = [person('Noah', '--12-01'), person('Zoë', '2004-02-29')];
  assert.deepEqual(titles(people, 2026, 11, 1), ['Noah’s birthday']);
  assert.deepEqual(titles(people, 2026, 1, 28), ['Zoë’s 22nd birthday']);
  assert.deepEqual(titles(people, 2028, 1, 28), []);
  assert.deepEqual(titles(people, 2028, 1, 29), ['Zoë’s 24th birthday']);
});
