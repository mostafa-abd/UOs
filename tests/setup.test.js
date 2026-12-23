import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  describeDisk,
  problemWith,
  requestFor,
  sampleDisks,
  sizeOf,
  steps,
  suggestUser,
  warningFor,
} from '../shell/src/data/setup.js';

const answers = {
  mode: 'whole',
  confirmed: true,
  name: ' Mona Adel ',
  user: 'mona',
  password: 'correct horse',
  again: 'correct horse',
  encrypt: true,
  zone: 'Africa/Cairo',
  host: 'universal-os',
};
const [windows, empty] = sampleDisks;

test('an account name is suggested from the name', () => {
  assert.equal(suggestUser('Mona Adel'), 'mona');
  assert.equal(suggestUser('Zoë'), 'zoe');
  assert.equal(suggestUser('2Pac Shakur'), 'pac');
  assert.equal(suggestUser('منى'), '');
  assert.equal(suggestUser(''), '');
});

test('good answers have no problem', () => {
  assert.equal(problemWith(answers), '');
  assert.equal(problemWith({ ...answers, name: 'منى عادل' }), '');
});

test('answers that the installer would refuse are found before', () => {
  const wrong = {
    name: ['', '  ', 'a:b', 'x'.repeat(65)],
    user: ['', 'Mona', '2mona', 'mona-', 'mona adel', 'root', 'live', 'a'.repeat(32)],
    host: ['', '-a', 'My PC'],
    password: ['short', 'كلمة سر طويلة'],
  };
  for (const [key, values] of Object.entries(wrong))
    for (const value of values) {
      const next = { ...answers, [key]: value };
      if (key === 'password') next.again = value;
      assert.notEqual(problemWith(next), '', `${key}: ${value}`);
    }
  assert.match(problemWith({ ...answers, again: 'other' }), /not the same/);
});

test('the last page names everything that is lost', () => {
  const { title, text, button } = warningFor(windows, 'whole');
  assert.match(title, /erased/);
  for (const part of [windows.model, '512 GB', 'Windows', 'Files']) assert.ok(text.includes(part));
  assert.match(button, /Erase/);
});

test('installing next to Windows does not speak of erasing', () => {
  const { title, text, button } = warningFor(windows, 'beside');
  assert.doesNotMatch(title + text + button, /erase/i);
  assert.match(text, /120 GB/);
});

test('disks are described in a few words', () => {
  assert.equal(describeDisk(windows), 'Has Windows and Files');
  assert.equal(describeDisk(empty), 'Empty');
  assert.equal(
    describeDisk({ contents: ['An encrypted Linux system'] }),
    'Has an encrypted Linux system',
  );
  assert.equal(sizeOf(1e12), '1 TB');
  assert.equal(sizeOf(1.5e12), '1.5 TB');
  assert.equal(sizeOf(500_107_862_016), '500 GB');
});

test('the installer gets the disk as it was shown', () => {
  const request = requestFor(answers, windows, ['us', 'ara']);
  assert.deepEqual(
    [request.disk, request.size, request.state, request.removable],
    [windows.id, windows.size, windows.state, false],
  );
  assert.equal(request.name, 'Mona Adel');
  assert.equal(request.confirmed, true);
  assert.deepEqual(request.layouts, ['us', 'ara']);
  assert.ok(!('again' in request));
});

test('the summary is the last question', () => assert.equal(steps.at(-1), 'summary'));
