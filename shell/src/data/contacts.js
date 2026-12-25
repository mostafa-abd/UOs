/**
 * The people of Contacts, for the app itself, for Mail and for Phone. The bridge keeps them in one
 * file (system/src/contacts.rs). They are read when somebody needs them first.
 */
import { prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { emptyPerson, isSameNumber, nameOfPerson, readCards, writeCards } from './vcard.js';

let people = [];
let loading = null;
/** True when the file was there and could not be read. Then nothing is written over it. */
let isBroken = false;
const listeners = [];

export const contacts = () => people;
export const onContacts = (listener) => listeners.push(listener);
export const newContactId = () => crypto.randomUUID?.() ?? `${Date.now()}-${Math.random()}`;

const byName = new Intl.Collator(undefined, { sensitivity: 'base', numeric: true });
/** Letters come before signs and numbers, as in every address book. */
export const sortKey = (person) => nameOfPerson(person).replace(/^[^\p{L}\p{N}]+/u, '');
export const sorted = (list) => {
  const keys = new Map(list.map((person) => [person, sortKey(person)]));
  return [...list].sort((a, b) => byName.compare(keys.get(a), keys.get(b)));
};
/** The letter that a person stands under. */
export const letterOf = (person) => {
  const [first = ''] = sortKey(person).normalize('NFD').replace(/\p{M}/gu, '').toUpperCase();
  return /\p{L}/u.test(first) ? first : '#';
};

/** People that exist only in the browser and in the test app. */
const samples = () =>
  [
    ['Ada', 'Brook', 'Test Lab', '+49 30 1234501', 'ada@example.org'],
    ['Ben', 'Castle', '', '+49 171 5550102', 'ben@example.org'],
    ['Mia', 'Fields', 'Community', '+49 30 1234503', 'community@example.org'],
    ['Noah', 'Lake', '', '+49 30 1234504', 'noah@example.org'],
    ['', '', 'Repair Shop', '+49 30 1234505', 'repair@example.org'],
  ].map(([first, last, company, phone, mail], at) =>
    emptyPerson({
      ...{ id: `sample-${at}`, first, last, company },
      phones: [{ kind: 'mobile', value: phone }],
      mails: [{ kind: first ? 'home' : 'work', value: mail }],
    }),
  );

const withIds = (list) =>
  list.map((person) => (person.id ? person : { ...person, id: newContactId() }));

export function loadContacts() {
  loading ??= (async () => {
    if (!system) people = prefs.contacts ? readCards(prefs.contacts) : samples();
    else {
      const text = await call('contacts.load');
      people = withIds(readCards(text));
      isBroken = !people.length && Boolean(text.trim());
    }
    people = sorted(people);
    listeners.forEach((listener) => listener());
  })().catch((error) => {
    // The next one who needs them asks again.
    loading = null;
    throw error;
  });
  return loading;
}

let saving = Promise.resolve();
/** Keeps a new list. Fails when it was not written, and then the list is as it was before. */
export async function keepContacts(next) {
  if (isBroken) throw new Error('The file with your contacts cannot be read. It was not changed.');
  const before = people;
  people = sorted(withIds(next));
  listeners.forEach((listener) => listener());
  const text = writeCards(people);
  saving = saving
    .catch(() => {})
    .then(() => (system ? call('contacts.save', text) : setPref('contacts', text)));
  try {
    await saving;
  } catch (error) {
    people = before;
    listeners.forEach((listener) => listener());
    throw error;
  }
}

/* ---------- Looking for somebody ---------- */

const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const digits = (text) => text.replace(/\D/g, '');

/** All words have to be somewhere in the card. A number is found with or without its spaces. */
export function findContacts(list, wanted) {
  const words = plain(wanted).split(/\s+/).filter(Boolean);
  if (!words.length) return list;
  const number = digits(wanted);
  return list.filter((person) => {
    const values = [...person.phones, ...person.mails, ...person.links].map(({ value }) => value);
    const places = person.places.flatMap(({ street, city, country }) => [street, city, country]);
    const all = [nameOfPerson(person), person.nick, person.company, person.job, person.note];
    const text = plain([...all, ...values, ...places, ...person.groups].join(' '));
    if (words.every((word) => text.includes(word))) return true;
    return (
      number.length > 2 &&
      number.length >= wanted.replace(/[\s()+/-]/g, '').length &&
      person.phones.some(({ value }) => digits(value).includes(number))
    );
  });
}

export const personWithNumber = (number) =>
  people.find(({ phones }) => phones.some(({ value }) => isSameNumber(value, number)));
export const personWithMail = (address) =>
  people.find(({ mails }) =>
    mails.some(({ value }) => value.toLowerCase() === address.toLowerCase()),
  );

/** The name for a number, when Contacts was needed already. */
export const nameForNumber = (number) => {
  const person = number && personWithNumber(number);
  return person ? nameOfPerson(person) : '';
};

/** The people of a phone, as { name, numbers }, and those of this computer with them. */
export async function withContacts(fromPhone) {
  await loadContacts().catch(() => {});
  const isThere = (number) =>
    fromPhone.some(({ numbers }) => numbers.some((one) => isSameNumber(one, number)));
  const own = people
    .map((person) => ({
      name: nameOfPerson(person),
      numbers: person.phones.map(({ value }) => value).filter((number) => !isThere(number)),
    }))
    .filter(({ numbers }) => numbers.length);
  return own.length
    ? [...fromPhone, ...own].sort((a, b) => byName.compare(a.name, b.name))
    : fromPhone;
}

/** Addresses for a letter: [{ name, address }]. Names that begin with the words come first. */
export function addressesFor(list, wanted, most = 6) {
  const words = plain(wanted.trim());
  if (!words) return [];
  const all = list.flatMap((person) => {
    const name = nameOfPerson(person);
    return person.mails.map(({ value }) => ({ name: name === value ? '' : name, address: value }));
  });
  const isStart = ({ name, address }) =>
    plain(address).startsWith(words) ||
    plain(name)
      .split(/\s+/)
      .some((_, at, parts) => parts.slice(at).join(' ').startsWith(words));
  return all.filter(isStart).slice(0, most);
}
