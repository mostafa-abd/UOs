/**
 * The people of Contacts, for the app itself, for Mail and for Phone. The bridge keeps them in one
 * file (system/src/contacts.rs). They are read when somebody needs them first.
 */
import { prefs, setPref } from '../core/prefs.js';
import { without } from '../core/series.js';
import { call, system } from '../core/system.js';
import { ask, inTurn, onOnline } from './online.js';
import {
  emptyPerson,
  isGroupCard,
  isSameNumber,
  nameOfPerson,
  readCards,
  updateCard,
  writeCard,
  writeCards,
} from './vcard.js';

/**
 * Everybody. Who is in an address book on a server has `book`, its name, and `place`, the file there.
 */
let people = [];
/** The address books of the accounts: [{ book, name, account, address, readOnly }] */
let books = [];
/** The cards of the servers as they are: "book place" → { text, person } */
let cards = new Map();
let loading = null;
/** True when the file was there and could not be read. Then nothing is written over it. */
let isBroken = false;
const listeners = [];

export const contacts = () => people;
export const contactBooks = () => books;
export const isFixedPerson = ({ book }) =>
  Boolean(book && books.find((one) => one.book === book)?.readOnly);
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

const tell = () => listeners.forEach((listener) => listener());

/* ---------- On servers ---------- */

/** The ids of people that were new here, by their places. So a card stays open while it is sent. */
const names = new Map();
const homeOf = ({ book, place }) => `${book} ${place}`;

async function readBooks() {
  const list = await ask('books', { what: 'contacts' });
  const next = new Map();
  books = list.map(({ items: _, ...book }) => book);
  for (const { book, items } of list)
    for (const { place, text } of items) {
      const home = homeOf({ book, place });
      const known = cards.get(home);
      if (known?.text === text) next.set(home, known);
      else if (!isGroupCard(text)) {
        const [person] = readCards(text);
        // The same card can be in two books, so its own name is not enough.
        const id = names.get(home) ?? home;
        if (person) next.set(home, { text, person: { ...person, id, book, place } });
      }
    }
  cards = next;
  return [...cards.values()].map(({ person }) => person);
}

/** Changes from here that are not written yet. A list that was read before them is an old one. */
let pending = 0;

/** Asks for the address books again, as after an account was added or removed. */
export async function readAgain() {
  // Nobody needed the contacts yet, or they are read after the change.
  if (!loading || pending) return;
  await inTurn(async () => {
    const online = pending ? null : await readBooks();
    if (pending) return;
    people = sorted([...people.filter(({ book }) => !book), ...online]);
    tell();
  }).catch(() => {});
}
onOnline(({ changed }) => changed === 'contacts' && readAgain());

/** The same person for another book, or for this computer when `book` is empty. */
export function movedPerson(person, book) {
  return {
    ...without(person, ['book', 'place']),
    ...{ id: newContactId(), ...(book && { book }) },
  };
}

/**
 * Takes merged cards apart again. `before` and `merged` are the lists of that moment. Everybody who was
 * added or changed since then stays. A card that was deleted on a server comes back as a new one.
 */
export function apart(list, before, merged) {
  const kept = new Map(merged.map((one) => [one.id, one]));
  const touched = before.filter((one) => kept.get(one.id) !== one);
  const ids = new Set(touched.map(({ id }) => id));
  return [
    ...list.filter(({ id }) => !ids.has(id)),
    ...touched.map((one) => (one.book && !kept.has(one.id) ? movedPerson(one, one.book) : one)),
  ];
}

const accountOf = (book) => books.find((one) => one.book === book)?.account;

/** Somebody who was new has a place as soon as that was written. */
const placeOf = (person) =>
  person.place ?? [...names].find(([, id]) => id === person.id)?.[0].slice(person.book.length + 1);

const writePerson = (person) =>
  inTurn(async () => {
    const { book } = person;
    const place = placeOf(person);
    const known = place && cards.get(homeOf({ book, place }));
    const text = known ? updateCard(known.text, person) : writeCard(person);
    const answer = await ask('put', {
      ...{ account: accountOf(book), book, place, uid: person.id, text },
    });
    names.set(homeOf({ book, place: answer.place }), person.id);
  });
const erasePerson = (person) =>
  inTurn(() =>
    ask('delete', { account: accountOf(person.book), book: person.book, place: placeOf(person) }),
  );

/* ---------- On this computer ---------- */

export function loadContacts() {
  loading ??= (async () => {
    if (!system) people = prefs.contacts ? readCards(prefs.contacts) : samples();
    else {
      const text = await call('contacts.load');
      people = withIds(readCards(text));
      isBroken = !people.length && Boolean(text.trim());
    }
    people = sorted([...people, ...(await readBooks().catch(() => []))]);
    tell();
  })().catch((error) => {
    // The next one who needs them asks again.
    loading = null;
    throw error;
  });
  return loading;
}

let saving = Promise.resolve();
/** The own contacts as they were written last. */
let written = null;

/** Takes back one change. What was changed again since then stays. */
function takeBack(before, after) {
  const [old, own] = [before, after].map((list) => new Map(list.map((one) => [one.id, one])));
  const now = new Map(people.map((one) => [one.id, one]));
  for (const id of new Set([...old.keys(), ...own.keys()])) {
    if (old.get(id) === own.get(id) || now.get(id) !== own.get(id)) continue;
    if (old.has(id)) now.set(id, old.get(id));
    else now.delete(id);
  }
  people = sorted([...now.values()]);
}

/** Keeps a new list. Fails when it was not written, and then the change is taken back. */
export async function keepContacts(next) {
  if (isBroken) throw new Error('The file with your contacts cannot be read. It was not changed.');
  const before = people;
  people = sorted(withIds(next));
  const after = people;
  tell();
  const old = new Map(before.map((person) => [person.id, person]));
  const now = new Set(people.map(({ id }) => id));
  const isNew = (person) => JSON.stringify(old.get(person.id)) !== JSON.stringify(person);
  const changed = people.filter((person) => person.book && isNew(person));
  const gone = before.filter(({ id, book }) => book && !now.has(id));
  pending++;
  try {
    // Who moves is at the new place before the old one is empty.
    for (const person of changed) await writePerson(person);
    await keepFile(before, after);
    for (const person of gone) await erasePerson(person);
  } catch (error) {
    takeBack(before, after);
    tell();
    throw error;
  } finally {
    pending--;
    if (changed.length || gone.length) readAgain();
  }
}

async function keepFile(before, after) {
  const [old, own] = [before, after].map((list) => list.filter(({ book }) => !book));
  if (old.length === own.length && old.every((person, at) => person === own[at])) return;
  saving = saving
    .catch(() => {})
    .then(async () => {
      // The list of this moment: a change before this one can have failed, and is not in it.
      const text = writeCards(people.filter(({ book }) => !book));
      if (text === written) return;
      await (system ? call('contacts.save', text) : setPref('contacts', text));
      written = text;
    });
  await saving;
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
