import assert from 'node:assert/strict';
import { test } from 'node:test';
import { eventsBetween } from '../shell/src/core/events.js';
import { changeOne, deleteAll, deleteOne } from '../shell/src/core/series.js';
import { readCalendar } from '../shell/src/data/event-files.js';
import {
  accepted,
  afterAnswer,
  afterCancel,
  answerLetter,
  fromLetter,
  letterFor,
  messagesAfter,
  stateOf,
} from '../shell/src/data/invitations.js';
import { addressList } from '../shell/src/data/mail.js';

const own = ['Sam@example.com'];
const sam = { name: 'Sam', address: 'sam@example.com' };
const noor = { name: 'Noor', address: 'noor@example.org', answer: '' };
const omar = { name: '', address: 'omar@example.org', answer: '' };
const event = {
  ...{ id: 1, uid: 'one', title: 'Lesson', date: '2026-01-05', start: 600, end: 660 },
  ...{ repeat: 'weekly', calendar: 'Home', zone: 'Africa/Cairo', people: [noor, omar] },
};
const sent = { ...event, organizer: sam, sequence: 0 };
const kinds = (before, after) =>
  messagesAfter(before, after, own).map(({ method, people, isNew }) => [
    method,
    people.map(({ address }) => address.split('@')[0]).join('+'),
    isNew,
  ]);

test('the guests hear about what concerns them', () => {
  assert.deepEqual(kinds([], [event]), [['REQUEST', 'noor+omar', true]]);
  assert.deepEqual(kinds([sent], [{ ...sent, alerts: [5], calendar: 'Work' }]), []);
  assert.deepEqual(kinds([sent], [{ ...sent, start: 630 }]), [['REQUEST', 'noor+omar', false]]);
  assert.deepEqual(kinds([sent], [{ ...sent, people: [noor] }]), [
    ['CANCEL', 'omar', undefined],
    ['REQUEST', 'noor', false],
  ]);
  assert.deepEqual(kinds([sent], deleteOne([sent], 1, '2026-01-12')), [
    ['REQUEST', 'noor+omar', false],
  ]);
  assert.deepEqual(kinds([sent], deleteAll([sent], 1)), [['CANCEL', 'noor+omar', undefined]]);
  // Nobody was told about it, and an event of somebody else is not ours to change.
  assert.deepEqual(kinds([event], []), []);
  const foreign = { ...sent, organizer: noor };
  assert.deepEqual(kinds([foreign], [{ ...foreign, start: 630 }]), []);
});

test('an invitation, its answer and what becomes of both', () => {
  const { invite, subject } = letterFor({ method: 'REQUEST', events: [sent], isNew: true });
  assert.equal(subject, 'Invitation: Lesson');
  assert.doesNotMatch(invite.text, /VALARM/);
  const arrived = readCalendar(invite.text);
  assert.equal(arrived.method, 'REQUEST');
  assert.equal(stateOf(arrived.events, []), 'new');

  // Noor accepts.
  let id = 50;
  const about = { me: noor, answer: 'yes', calendar: 'Home', nextId: () => id++ };
  const kept = accepted(arrived.events, [], about);
  assert.equal(kept[0].people[0].answer, 'yes');
  assert.equal(stateOf(arrived.events, kept), 'same');
  const reply = readCalendar(answerLetter(arrived.events, noor, 'yes').invite.text);
  assert.deepEqual([reply.method, reply.events[0].people.length], ['REPLY', 1]);

  const [after] = afterAnswer([sent], reply.events, 'NOOR@example.org');
  assert.deepEqual(
    after.people.map(({ answer }) => answer),
    ['yes', ''],
  );
  assert.equal(afterAnswer([sent], reply.events, 'omar@example.org'), null);
});

test('an invitation to one day changes that day only', () => {
  const kept = [{ ...sent, organizer: noor, alerts: [30], calendar: 'Work' }];
  const [, child] = changeOne([sent], 1, '2026-01-12', { ...sent, date: '2026-01-13' });
  const { events } = readCalendar(
    letterFor({ method: 'REQUEST', events: [{ ...child, uid: 'one', organizer: noor }] }).invite
      .text,
  );
  let id = 50;
  const about = { me: sam, answer: 'yes', calendar: 'Home', nextId: () => id++ };
  const next = accepted(events, kept, about);
  assert.deepEqual(
    [...eventsBetween(next, '2026-01-01', '2026-01-22').values()]
      .flat()
      .filter(({ isFirst }) => isFirst)
      .map(({ on, of, alerts, calendar }) => [on, of, alerts, calendar])
      .sort(),
    [
      ['2026-01-05', undefined, [30], 'Work'],
      ['2026-01-13', 1, [30], 'Work'],
      ['2026-01-19', undefined, [30], 'Work'],
    ],
  );
  assert.deepEqual(afterCancel(events, next).length, 1);
  assert.deepEqual(afterCancel(events, next)[0].except, ['2026-01-12']);
  assert.deepEqual(
    afterCancel(
      readCalendar(letterFor({ method: 'CANCEL', events: kept }).invite.text).events,
      next,
    ),
    [],
  );
});

test('nobody else can change an event with its number', () => {
  const kept = [{ ...sent, organizer: noor, sequence: 2 }];
  const news = { ...sent, organizer: noor, sequence: 3, start: 0 };
  assert.equal(stateOf([news], kept), 'changed');
  assert.equal(stateOf([{ ...news, sequence: 1 }], kept), 'old');
  assert.equal(stateOf([{ ...news, organizer: omar }], kept), 'stranger');
  assert.equal(stateOf([news], [{ ...event }]), 'stranger');
});

test('people are read as they are typed', () => {
  assert.deepEqual(addressList('"Ali, Mona" <m@example.org>; omar@example.org, '), [
    { name: 'Ali, Mona', address: 'm@example.org' },
    { name: '', address: 'omar@example.org' },
  ]);
  assert.deepEqual(addressList(''), []);
  assert.equal(addressList('Mona'), null);
});

test('a letter changes no event but those of its sender', () => {
  const mine = { ...event, organizer: undefined, people: [] };
  const other = { id: 2, uid: 'two', title: 'Lunch', date: '2026-01-06', organizer: noor };
  const ours = [mine, other];
  const news = { uid: 'three', title: 'Party', date: '2026-02-01' };
  const taken = { ...news, uid: 'one', title: 'Not a lesson' };
  const take = (events, sender = noor.address) => {
    const { welcome, left } = fromLetter(events, ours, sender);
    return [welcome.map(({ title }) => title), left];
  };
  assert.deepEqual(take([news]), [['Party'], 0]);
  // The first one is new, and the second one has the number of an event of our own.
  assert.deepEqual(take([news, taken]), [['Party'], 1]);
  assert.deepEqual(take([{ ...taken, organizer: noor }]), [[], 1]);
  const later = { ...other, title: 'Late lunch', sequence: 1 };
  assert.deepEqual(take([later]), [['Late lunch'], 0]);
  assert.deepEqual(
    take([later], omar.address),
    [[], 1],
    'somebody else writes in the name of Noor',
  );
  assert.deepEqual(take([{ ...later, organizer: omar }], omar.address), [[], 1]);
  assert.deepEqual(take([other]), [[], 1], 'it is there already');
  assert.deepEqual(
    take([
      { ...news, uid: undefined },
      { ...news, uid: '' },
    ]),
    [['Party', 'Party'], 0],
  );
});
