import assert from 'node:assert/strict';
import { test } from 'node:test';
import { qrModules, wifiText } from '../shell/src/art/qr.js';
import { prefs } from '../shell/src/core/prefs.js';
import {
  arrived,
  findPeople,
  hueOf,
  initialsOf,
  linkFor,
  numberIn,
  phonesOf,
  progress,
  readLink,
  samePeople,
  shortTime,
  stateLine,
  talkTime,
  unreadTexts,
} from '../shell/src/data/phone.js';

// The country decides how dates and numbers are written.
prefs.region = 'GB';

const wifi = {
  id: 'w',
  name: 'Ada’s Phone',
  kind: 'phone',
  linked: true,
  near: true,
  bluetooth: false,
  off: [],
  can: ['files', 'messages'],
  talk: { battery: { charge: 60, charging: false }, unread: 1 },
};
const blue = { ...wifi, id: 'bt-1', name: 'ada’s phone ', bluetooth: true, battery: 70, talk: {} };
blue.can = ['files', 'messages', 'calls'];

test('a phone with two links is one phone', () => {
  const [phone, ...others] = phonesOf([blue, wifi, { ...wifi, id: 'x', linked: false }]);
  assert.equal(others.length, 0);
  assert.deepEqual([phone.id, phone.wifi.id, phone.blue.id], ['w', 'w', 'bt-1']);
  assert.equal(phone.battery.charge, 60);
  assert.equal(stateLine(phone), 'Connected over Wi-Fi and Bluetooth');
});

test('two phones with the same name on the same way stay two', () => {
  assert.equal(phonesOf([wifi, { ...wifi, id: 'other' }]).length, 2);
});

test('what is asked for goes over the link that can do it now', () => {
  const [phone] = phonesOf([wifi, blue]);
  assert.equal(linkFor(phone, 'files').id, 'w');
  assert.equal(linkFor(phone, 'calls').id, 'bt-1');
  assert.equal(linkFor({ ...phone, wifi: { ...wifi, near: false } }, 'files').id, 'bt-1');
  assert.equal(linkFor({ wifi: { ...wifi, off: ['files'] }, blue: null }, 'files'), null);
});

test('conversations are the same however a number is written', () => {
  assert.ok(samePeople(['0171 5550102'], ['+49 171 5550102']));
  assert.ok(samePeople(['1', '22000'], ['22000', '1']));
  assert.ok(!samePeople(['0171 5550102'], ['0171 5550102', '22000']));
  assert.ok(!samePeople(['22000'], ['22001']));
});

test('a message is sent when the phone has it among its own', () => {
  const sent = { text: 'Yes', date: 1_000_000, known: ['1'] };
  const own = { id: '2', out: true, text: 'Yes ', date: 990_000 };
  assert.ok(arrived(sent, [own]));
  // The same word from before, from somebody else, and from last week.
  assert.ok(!arrived(sent, [{ ...own, id: '1' }]));
  assert.ok(!arrived(sent, [{ ...own, out: false }]));
  assert.ok(!arrived(sent, [{ ...own, date: 10 }]));
});

test('the dock counts conversations with something new', () => {
  assert.equal(unreadTexts({ devices: [wifi, { ...wifi, talk: null }] }), 1);
});

test('times are short', () => {
  const now = new Date(2026, 11, 24, 15, 0);
  assert.equal(shortTime(new Date(2026, 11, 24, 9, 5).getTime(), now), '09:05');
  assert.equal(shortTime(new Date(2026, 11, 22, 9, 5).getTime(), now), 'Tue');
  assert.equal(shortTime(new Date(2026, 2, 3).getTime(), now), '3 Mar');
  assert.equal(shortTime(new Date(2025, 2, 3).getTime(), now), '3 Mar 2025');
  assert.equal(shortTime(null, now), '');
  assert.deepEqual([talkTime(5), talkTime(65), talkTime(3725)], ['0:05', '1:05', '1:02:05']);
});

test('people are found by name and by number', () => {
  const people = [
    { name: 'Ada Brook', numbers: ['+49 30 1234501'] },
    { name: 'Ben', numbers: ['0171 555'] },
  ];
  assert.deepEqual(
    findPeople(people, 'broo').map(({ name }) => name),
    ['Ada Brook'],
  );
  assert.deepEqual(
    findPeople(people, '0171').map(({ name }) => name),
    ['Ben'],
  );
  assert.equal(findPeople(people, '').length, 2);
  assert.deepEqual([initialsOf('Ada Brook'), initialsOf('+49 30'), initialsOf('')], ['AB', '', '']);
  assert.equal(hueOf('Ada'), hueOf('Ada'));
});

test('only a number is taken as a number', () => {
  assert.equal(numberIn('+49 (30) 123-45'), '+493012345');
  assert.equal(numberIn('Ada 12'), '');
  assert.equal(numberIn('12'), '');
});

test('a transfer never shows more than all of it', () => {
  assert.equal(progress({ done: 50, size: 200, state: 'moving' }), 25);
  assert.equal(progress({ done: 500, size: 200, state: 'moving' }), 100);
  assert.equal(progress({ done: 0, size: null, state: 'moving' }), 0);
  assert.equal(progress({ done: 0, size: 0, state: 'done' }), 100);
});

test('a code has the size and the corners that cameras look for', () => {
  const code = qrModules('http://192.168.1.20:53318/0123456789abcdef/');
  assert.equal((code.length - 17) % 4, 0);
  const corner = (x, y) => [0, 1, 2, 3, 4, 5, 6].map((i) => (code[y][x + i] ? '#' : '.')).join('');
  const end = code.length - 7;
  for (const [x, y] of [
    [0, 0],
    [end, 0],
    [0, end],
  ])
    assert.deepEqual([corner(x, y), corner(x, y + 1)], ['#######', '#.....#']);
  assert.equal(qrModules('a').length, 21);
  assert.equal(qrModules('a'.repeat(213)).length, 57);
  assert.throws(() => qrModules('a'.repeat(214)), /too long/);
});

test('the password of a Wi-Fi keeps its signs in a code', () => {
  assert.equal(wifiText('My; Net', 'a:b\\c'), 'WIFI:T:WPA;S:My\\; Net;P:a\\:b\\\\c;;');
});

test('links to numbers', () => {
  assert.deepEqual(readLink('tel:+20-10-1234'), { number: '+20101234', write: false, text: '' });
  assert.deepEqual(readLink('sms:+2010?body=Hello%20you'), {
    number: '+2010',
    write: true,
    text: 'Hello you',
  });
  assert.equal(readLink('TEL:%2B49%2030').number, '+4930');
  // Codes change settings of the phone.
  for (const link of ['tel:*21*123%23', 'tel:', 'tel:abc', 'tel:%', 'https://example.org'])
    assert.equal(readLink(link), null, link);
});
