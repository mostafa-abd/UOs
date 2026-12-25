/**
 * The mail that the browser and the test app show. It answers the same questions as the program
 * behind the shell, so Mail itself does not know the difference. Nothing leaves the page.
 */
import { dayKey } from '../core/events.js';
import { writeCalendar } from './event-files.js';

const DAY = 86_400_000;
const at = (hours, minutes, day = 0) => new Date().setHours(hours, minutes, 0, 0) - day * DAY;

const you = { name: 'You', address: 'you@example.com' };
const from = (name, address) => ({ name, address });

const letter = (uid, sender, time, subject, text, more) => ({
  uid,
  from: sender,
  to: [you],
  cc: [],
  bcc: [],
  time,
  subject,
  text,
  files: [],
  references: [],
  id: `${uid}@example.com`,
  read: false,
  flagged: false,
  ...more,
});

/** An invitation for the day after tomorrow, at three o'clock. */
function sampleInvitation() {
  const organizer = { name: 'Community', address: 'community@example.org' };
  const people = [{ ...you, answer: '' }];
  const event = {
    ...{ uid: 'sample@example.org', title: 'Community meeting', place: 'Video call' },
    ...{ date: dayKey(new Date(at(12, 0, -2))), start: 900, end: 960, repeat: 'never', organizer },
  };
  return writeCalendar([{ ...event, people, noAlerts: true }], { method: 'REQUEST' });
}

const boxes = {
  inbox: [
    letter(
      4,
      from('Community', 'community@example.org'),
      at(9, 45),
      'Invitation: Community meeting',
      'You are invited to this event.\n\nCommunity meeting',
      { calendar: sampleInvitation() },
    ),
    letter(
      3,
      from('Universal OS', 'hello@example.org'),
      at(9, 30),
      'Welcome to the prototype',
      'Thank you for trying the shell.\n\nEverything you see here is a demo. Mail accounts are not connected, and nothing you type leaves this page.',
      { read: true },
    ),
    letter(
      2,
      from('Test Lab', 'lab@example.org'),
      at(8, 12),
      'Memory plan for old computers',
      'The first bootable image will be measured on a computer with 2 GB of memory.\n\nUntil then, every number in the project is a target and not a result.',
    ),
    letter(
      1,
      from('Community', 'community@example.org'),
      at(16, 5, 1),
      'How to help',
      'Read CONTRIBUTING.md in the repository to get started.\n\nBug reports from old hardware are especially useful.',
    ),
  ],
  drafts: [],
  sent: [],
  archive: [],
  junk: [],
  trash: [],
};
let last = 4;

const find = ({ box, uid }) => boxes[box].find((one) => one.uid === uid);
const take = ({ box, uid }) => {
  const found = find({ box, uid });
  boxes[box] = boxes[box].filter((one) => one !== found);
  return found;
};

/** The addresses of a field, well enough for samples. */
const people = (text) =>
  text
    .split(/[,;]/)
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const [, name, address] = part.match(/^"?(.*?)"?\s*<(.+)>$/) ?? [null, '', part];
      return { name, address };
    });

function add(box, draft) {
  if (draft.draft) take(draft.draft);
  const { subject, text } = draft;
  const [to, cc, bcc] = [draft.to, draft.cc, draft.bcc].map(people);
  boxes[box].unshift(letter(++last, you, Date.now(), subject, text, { to, cc, bcc, read: true }));
  return { box, uid: last };
}

const answers = {
  accounts: () => [{ id: you.address, ...you }],
  boxes: () =>
    Object.entries(boxes).map(([role, letters]) => ({
      name: role,
      title: role,
      role,
      unread: role === 'inbox' ? letters.filter(({ read }) => !read).length : 0,
    })),
  list({ box, find: text = '', flagged }) {
    const has = (one) =>
      `${one.from.name} ${one.subject} ${one.text}`.toLowerCase().includes(text.toLowerCase());
    const items = boxes[box].filter((one) => has(one) && (!flagged || one.flagged));
    return {
      items: items.map((one) => ({ ...one, preview: one.text, files: false })),
      count: boxes[box].length,
      more: false,
    };
  },
  read: (about) => ({ ...find(about), html: '' }),
  mark(about) {
    find(about)[about.mark] = about.on;
  },
  move(about) {
    boxes[about.to].unshift({ ...take(about), uid: ++last });
  },
  erase: (about) => void take(about),
  draft: (draft) => add('drafts', draft),
  send: (draft) => (add('sent', draft), { saved: true }),
};

export async function askSamples(name, about = {}) {
  if (!answers[name])
    throw new Error('This works on Universal OS itself, and not in the prototype.');
  return structuredClone(answers[name](about));
}
