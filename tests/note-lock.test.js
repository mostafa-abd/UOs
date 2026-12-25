import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  changePassword,
  DAMAGED,
  makeKey,
  makeRing,
  openRing,
  seal,
  titleIn,
  unseal,
  withLater,
  WRONG_KEY,
  WRONG_PASSWORD,
} from '../shell/src/data/note-lock.js';
import { freePictures, isEmpty, summaryOf } from '../shell/src/data/notes.js';

/** The real number of rounds would take a second for each test. */
const FEW = 1000;
const words = 'Accounts\n\nThe code of the door is 4711.\nسر صغير 🗝️';

test('a locked note tells its first line and nothing else', async () => {
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  const note = await seal(cipher, ring, 7, words);
  assert.equal(note.id, 7);
  assert.equal(note.text, 'Accounts');
  const saved = JSON.stringify(note);
  assert.doesNotMatch(saved, /4711|door|صغير|sea and sand/);
  assert.equal(await unseal(cipher, JSON.parse(saved)), words);
});

test('the password and the recovery key open it, and nothing else does', async () => {
  const key = makeKey();
  const { ring, cipher } = await makeRing('sea and sand', key, FEW);
  const note = await seal(cipher, ring, 7, words);
  const kept = JSON.parse(JSON.stringify(note));
  for (const way of [
    { password: 'sea and sand' },
    { key },
    { key: ` ${key.toLowerCase().replaceAll('-', ' ')} ` },
  ])
    assert.equal(await unseal(await openRing(kept.locked.ring, way), kept), words);
  await assert.rejects(openRing(ring, { password: 'Sea and sand' }), { message: WRONG_PASSWORD });
  await assert.rejects(openRing(ring, { password: '' }), { message: WRONG_PASSWORD });
  await assert.rejects(openRing(ring, { password: key }), { message: WRONG_PASSWORD });
  await assert.rejects(openRing(ring, { key: makeKey() }), { message: WRONG_KEY });
  await assert.rejects(openRing(ring, { key: '' }), { message: WRONG_KEY });
});

test('a password in another way of writing the same letters is the same', async () => {
  const { ring } = await makeRing('caf\u00e9 au lait', makeKey(), FEW);
  await openRing(ring, { password: 'cafe\u0301 au lait' });
});

test('another password keeps every note and the recovery key', async () => {
  const key = makeKey();
  const { ring, cipher } = await makeRing('the old one', key, FEW);
  const note = await seal(cipher, ring, 7, words);
  const next = await changePassword(ring, { password: 'the old one' }, 'the new one');
  await assert.rejects(openRing(next, { password: 'the old one' }), { message: WRONG_PASSWORD });
  assert.equal(await unseal(await openRing(next, { password: 'the new one' }), note), words);
  // Somebody who forgot the password sets a new one with the key.
  const again = await changePassword(next, { key }, 'the third one');
  assert.equal(await unseal(await openRing(again, { password: 'the third one' }), note), words);
  assert.equal(await unseal(await openRing(again, { key }), note), words);
  await assert.rejects(changePassword(ring, { password: 'wrong' }, 'x'), {
    message: WRONG_PASSWORD,
  });
});

test('a changed or exchanged note is found and never shown as text', async () => {
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  const [one, two] = [
    await seal(cipher, ring, 1, 'One\nfirst'),
    await seal(cipher, ring, 2, 'Two'),
  ];
  await assert.rejects(unseal(cipher, { ...one, locked: two.locked }), { message: DAMAGED });
  const box = one.locked.box.replace(/^./, (letter) => (letter === 'A' ? 'B' : 'A'));
  await assert.rejects(unseal(cipher, { id: 1, locked: { ...one.locked, box } }), {
    message: DAMAGED,
  });
});

test('the same text never looks the same twice', async () => {
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  const [one, two] = [await seal(cipher, ring, 1, words), await seal(cipher, ring, 1, words)];
  assert.notEqual(one.locked.box, two.locked.box);
  assert.notEqual(one.locked.iv, two.locked.iv);
});

test('a key can be written on paper', () => {
  const keys = Array.from({ length: 50 }, makeKey);
  assert.equal(new Set(keys).size, 50);
  // The same letters as the key of an encrypted disk, none of them looks like another one.
  for (const key of keys) assert.match(key, /^([BCDEFHJKLNPRSTUX]{5}-){7}[BCDEFHJKLNPRSTUX]{5}$/);
});

test('the title is the first line that says something', () => {
  assert.equal(titleIn('\n  \n Hello \nthere'), 'Hello');
  assert.equal(titleIn(''), '');
});

test('a very long note comes back whole', async () => {
  const words = 'A long story. حكاية طويلة. '.repeat(40_000);
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  const note = await seal(cipher, ring, 7, words);
  assert.equal(await unseal(cipher, note), words);
});

test('words from an older version of the system are kept', async () => {
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  for (const words of ['Door codes\n4711', '\n  Door codes \n', '', 'x'.repeat(500)]) {
    const note = await seal(cipher, ring, 3, words);
    assert.equal(withLater(await unseal(cipher, note), note.text), words);
  }
  const words = 'Door codes\n4711';
  assert.equal(withLater(words, 'Door codes\nshed 99'), `${words}\n\nDoor codes\nshed 99`);
});

test('a note with headings and pictures says in the list what a person reads', async () => {
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  const words = '## **Trip**\n- [ ] secret plan\n![](1f.webp)';
  const note = await seal(cipher, ring, 7, words, 1);
  assert.equal(note.text, 'Trip');
  assert.deepEqual([note.locked.format, note.locked.pictures], [1, ['1f.webp']]);
  assert.doesNotMatch(JSON.stringify(note), /secret/);
  assert.equal(withLater(await unseal(cipher, note), note.text, 1), words);
  // A sign that somebody typed on an older system is only a sign.
  assert.equal(withLater(words, 'Trip\n- [ ] x', 1), `${words}\n\nTrip\n\\- [ ] x`);
});

test('a locked note without a title is not empty, and keeps its pictures', async () => {
  const { ring, cipher } = await makeRing('sea and sand', makeKey(), FEW);
  const note = await seal(cipher, ring, 7, '![](1f.webp)', 1);
  assert.equal(note.text, '');
  assert.equal(isEmpty(note), false);
  assert.equal(summaryOf(note), 'Locked');
  const copy = { id: 8, format: 1, text: '![](1f.webp)' };
  assert.deepEqual(freePictures([copy], [note]), []);
  assert.deepEqual(freePictures([note], []), ['1f.webp']);
});
