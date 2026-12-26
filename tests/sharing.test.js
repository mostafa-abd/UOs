import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  fitsMail,
  fitsMessage,
  fitsNote,
  isMessage,
  shareAddress,
  usedMessengers,
} from '../shell/src/data/sharing.js';

const file = (name, bytes = 10, kind = 'file') => ({
  path: `Documents/${name}`,
  name,
  bytes,
  kind,
});
const folder = { path: 'Documents/Work', name: 'Work', kind: 'folder' };

test('only files go into a letter', () => {
  assert.ok(fitsMail([file('a.pdf'), file('b.zip')]));
  assert.ok(!fitsMail([file('a.pdf'), folder]) && !fitsMail([]));
});

test('a note takes pictures or one short text', () => {
  assert.ok(fitsNote([file('a.PNG'), file('b.jpg')]) && fitsNote([file('a.txt')]));
  for (const files of [
    [file('a.txt'), file('b.txt')],
    [file('a.jpg'), file('b.txt')],
    [file('a.txt', 1e6)],
    [file('a.pdf')],
    [{ ...folder, name: 'Work.png' }],
    Array.from({ length: 30 }, () => file('a.jpg')),
  ])
    assert.ok(!fitsNote(files), JSON.stringify(files[0]));
});

test('one short text can be a text message, and pictures cannot', () => {
  assert.ok(fitsMessage([file('a.txt')]));
  for (const files of [[file('a.png')], [file('a.txt', 6000)], [file('a.txt'), file('b.txt')], []])
    assert.ok(!fitsMessage(files));
  assert.ok(isMessage('Hello') && !isMessage(' \n') && !isMessage('a'.repeat(5001)));
});

test('a text reaches a messenger whole', () => {
  const text = 'Tom & Mia: 50% + “قهوة”?\nhttps://example.org/a?b=1&c=2#d';
  const chat = new URL(shareAddress('wa', text));
  assert.equal(chat.host, 'web.whatsapp.com');
  assert.equal(chat.searchParams.get('text'), text);

  const inside = (words) => {
    const { host, hash } = new URL(shareAddress('web-telegram', words));
    assert.equal(host, 'web.telegram.org');
    return new URL(new URLSearchParams(hash.slice(2)).get('tgaddr'));
  };
  assert.equal(inside(text).searchParams.get('text'), text);
  assert.equal(
    inside(' https://example.org/a?b=1&c=2 ').searchParams.get('url'),
    'https://example.org/a?b=1&c=2',
  );
  assert.match(inside(text).href, /^tg:\/\/msg_url\?/);
});

test('what a service cannot take by its address is pasted there', () => {
  assert.equal(shareAddress('web-discord', 'Hello'), '');
  assert.equal(shareAddress('wa', 'a'.repeat(7000)), '');
});

test('nothing is offered where no service is used', () => {
  assert.deepEqual(usedMessengers(), []);
});
