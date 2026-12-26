/** Contacts that are written one after another, while the disk sometimes says no. */
import { answers, calls } from './pretend-home.js';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { contacts, keepContacts, loadContacts } from '../shell/src/data/contacts.js';
import { nameOfPerson, readCards } from '../shell/src/data/vcard.js';

const card = (name) => `BEGIN:VCARD\r\nVERSION:3.0\r\nN:${name};;;;\r\nFN:${name}\r\nEND:VCARD\r\n`;
const person = (name) => readCards(card(name))[0];
const names = (list) => list.map(nameOfPerson).sort();
const last = () => names(readCards(calls.findLast(([name]) => name === 'contacts.save')[1]));

test('a change that was not written takes no other one with it', async () => {
  answers['contacts.load'] = () => card('Ada') + card('Ben');
  answers['online.list'] = () => [];
  await loadContacts();
  const [ada] = contacts().filter((one) => nameOfPerson(one) === 'Ada');

  let isFull = true;
  answers['contacts.save'] = () => {
    if (!isFull) return null;
    isFull = false;
    throw new Error('The disk is full');
  };
  const first = keepContacts([...contacts(), person('Cleo')]);
  const second = keepContacts(contacts().filter((one) => one !== ada));
  await assert.rejects(first, /The disk is full/);
  await second;
  assert.deepEqual(names(contacts()), ['Ben']);
  assert.deepEqual(last(), ['Ben']);

  // One that nobody can write is gone alone.
  isFull = true;
  await assert.rejects(keepContacts([]));
  assert.deepEqual(names(contacts()), ['Ben']);
});
