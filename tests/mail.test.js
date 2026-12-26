import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import {
  answerTo,
  boxName,
  draftFromLink,
  filesAfterSave,
  forwardOf,
  goodLink,
  initialsOf,
  isChanged,
  newDraft,
  openedDraft,
  shortTime,
  sortBoxes,
  splitLinks,
  written,
} from '../shell/src/data/mail.js';
import { askSamples } from '../shell/src/data/mail-samples.js';

// The country decides how dates and numbers are written.
prefs.region = 'US';

const noor = { name: 'Noor Adel', address: 'noor@example.org' };
const me = { name: 'Sam', address: 'Sam@example.com' };
const kim = { name: 'Kim, Ltd "x"', address: 'kim@example.net' };
const letter = {
  from: noor,
  to: [me, kim],
  cc: [
    { name: '', address: 'NOOR@example.org' },
    { name: '', address: 'li@example.net' },
  ],
  replyTo: [],
  subject: 'Plan',
  time: new Date(2026, 11, 22, 9, 5).getTime(),
  text: 'One\n> two',
  id: 'b@x',
  references: ['a@x'],
  files: [{ part: '2', name: 'plan.pdf', size: 5, id: '' }],
};

test('an answer goes to the sender, or to everybody but the user', () => {
  const one = answerTo(letter, 'sam@example.com');
  assert.equal(one.to, 'Noor Adel <noor@example.org>');
  assert.equal(one.cc, '');
  assert.equal(one.subject, 'Re: Plan');
  assert.deepEqual([one.answers, one.references], ['b@x', ['a@x', 'b@x']]);
  assert.match(one.text, /^\n\nOn December 22, 2026.*Noor Adel wrote:\n> One\n>> two$/);
  const all = answerTo({ ...letter, subject: 're: Plan' }, 'sam@example.com', true);
  assert.equal(all.cc, '"Kim, Ltd x" <kim@example.net>, li@example.net');
  assert.equal(all.subject, 're: Plan');
});

test('an answer follows the wish of the sender, and an own letter goes to the same people', () => {
  const list = { name: '', address: 'list@example.org' };
  assert.equal(answerTo({ ...letter, replyTo: [list] }, 'sam@example.com').to, list.address);
  assert.equal(answerTo(letter, 'noor@example.org').to, written(me) + ', ' + written(kim));
});

test('files go along with a forwarded letter and stay in a draft', () => {
  const place = { box: 'INBOX', uid: 7 };
  const file = { ...place, part: '2', name: 'plan.pdf', size: 5 };
  assert.deepEqual(forwardOf(letter, place).files, [file]);
  assert.equal(forwardOf(letter, place).subject, 'Fwd: Plan');
  const draft = openedDraft(letter, place);
  assert.deepEqual([draft.files, draft.draft, draft.answers], [[file], place, 'a@x']);
  assert.equal(isChanged(draft, structuredClone(draft)), false);
  assert.equal(isChanged({ ...draft, bcc: 'x@y.z' }, draft), true);
  assert.equal(isChanged({ ...draft, look: { size: 20 } }, draft), true);
  const look = { family: 'Lora', size: 18 };
  assert.deepEqual(openedDraft({ ...letter, look: { ...look, color: 'x' } }, place).look, look);
});

test('only links of the web and of mail are links', () => {
  assert.equal(goodLink('javascript:alert(1)'), null);
  assert.equal(goodLink('file:///etc/passwd'), null);
  assert.equal(goodLink('data:text/html,x'), null);
  // Letters that only look Latin show what they are.
  assert.equal(goodLink('https://ex\u0430mple.com'), 'https://xn--exmple-4nf.com/');
  assert.deepEqual(splitLinks('See (https://a.example/x?y=1), or mailto:a@b.example. Bye'), [
    { text: 'See (' },
    { text: 'https://a.example/x?y=1', link: 'https://a.example/x?y=1' },
    { text: '), or ' },
    { text: 'mailto:a@b.example', link: 'mailto:a@b.example' },
    { text: '. Bye' },
  ]);
  assert.deepEqual(splitLinks('no link'), [{ text: 'no link' }]);
});

test('a mail link starts a letter and cannot add files', () => {
  const draft = draftFromLink('mailto:a%40b.example?subject=Hi&body=One&attach=/etc/passwd');
  assert.deepEqual(draft, newDraft({ to: 'a@b.example', subject: 'Hi', text: 'One' }));
});

test('times are short', () => {
  const now = new Date(2026, 11, 23, 12);
  const at = (...date) => shortTime(new Date(...date).getTime(), now);
  assert.equal(at(2026, 11, 23, 9, 30).replace(/\s/g, ' '), '9:30 AM');
  assert.equal(at(2026, 11, 22, 23), 'Yesterday');
  assert.equal(at(2026, 2, 3), 'Mar 3');
  assert.equal(at(2025, 2, 3), '03/03/2025');
  assert.equal(shortTime(null, now), '');
});

test('names and mailboxes', () => {
  assert.equal(initialsOf('Noor Adel'), 'NA');
  assert.equal(initialsOf('سام'), 'س');
  assert.equal(initialsOf('<<>>'), '?');
  const boxes = [
    { title: 'Work', role: null },
    { title: 'Gesendet', role: 'sent' },
    { title: 'INBOX', role: 'inbox' },
  ];
  assert.deepEqual(sortBoxes(boxes).map(boxName), ['Inbox', 'Sent', 'Work']);
});

test('the samples answer like the computer does', async () => {
  const { items } = await askSamples('list', { box: 'inbox', find: 'memory' });
  assert.equal(items.length, 1);
  const place = await askSamples('draft', newDraft({ to: 'a@b.example', text: 'x' }));
  await askSamples('send', newDraft({ to: 'a@b.example', text: 'x', draft: place }));
  assert.equal((await askSamples('list', { box: 'drafts' })).count, 0);
  assert.equal((await askSamples('list', { box: 'sent' })).items[0].to[0].address, 'a@b.example');
  await assert.rejects(askSamples('add'));
});

test('a file that was taken out while the draft was saved does not come back', () => {
  const [a, b, c] = ['a', 'b', 'c'].map((name) => ({ name }));
  const now = [
    { name: 'a', uid: 7 },
    { name: 'b', uid: 7 },
  ];
  assert.deepEqual(filesAfterSave([a, b], [a, b], now), now);
  assert.deepEqual(filesAfterSave([b, c], [a, b], now), [now[1], c]);
  assert.deepEqual(filesAfterSave([b], [a, b], [now[1]]), [now[1]]);
});
