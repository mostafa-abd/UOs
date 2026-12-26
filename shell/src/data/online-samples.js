/** Accounts that exist only in the browser and in the test app. Nothing is sent anywhere. */
import { keyOfDay, numberOfDay } from '../core/repeats.js';

const listeners = [];
export const onSampleNews = (listener) => listeners.push(listener);
const tell = (news) => listeners.forEach((listener) => listener(news));

let accounts = [
  {
    id: 'demo@example.org',
    kind: 'nextcloud',
    name: 'Demo User',
    address: 'demo@example.org',
    user: 'demo',
    uses: ['mail', 'calendar', 'contacts'],
    can: ['mail', 'calendar', 'contacts'],
    ways: ['mail', 'cloud'],
    notes: null,
    website: false,
    server: 'cloud.example.org',
    places: { calendar: 'https://cloud.example.org/', contacts: 'https://cloud.example.org/' },
    problem: null,
    waiting: 0,
    last: Math.floor(Date.now() / 1000) - 240,
  },
];

const today = new Date();
const day = (more) =>
  keyOfDay(
    numberOfDay(
      `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, '0')}-${String(today.getDate()).padStart(2, '0')}`,
    ) + more,
  ).replaceAll('-', '');
const event = (uid, title, date, from, to, more = '') =>
  `BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:${uid}\r\nDTSTART:${date}T${from}00\r\nDTEND:${date}T${to}00\r\nSUMMARY:${title}\r\n${more}END:VEVENT\r\nEND:VCALENDAR\r\n`;

let last = 0;
let books = [
  {
    what: 'calendar',
    ...{ account: 'demo@example.org', address: 'demo@example.org', book: 'a1' },
    ...{ name: 'Community', color: '#00a6c4', readOnly: false, invites: false },
    items: [
      { place: '/1.ics', text: event('s1', 'Garden Meeting', day(1), '1500', '1600') },
      {
        place: '/2.ics',
        text: event('s2', 'Choir', day(-6), '1900', '2030', 'RRULE:FREQ=WEEKLY\r\n'),
      },
    ],
  },
  {
    what: 'calendar',
    ...{ account: 'demo@example.org', address: 'demo@example.org', book: 'a2' },
    ...{ name: 'School', color: '#a2845e', readOnly: true, invites: false },
    items: [{ place: '/1.ics', text: event('s3', 'Open Day', day(3), '1000', '1700') }],
  },
  {
    what: 'contacts',
    ...{ account: 'demo@example.org', address: 'demo@example.org', book: 'b1' },
    ...{ name: 'Neighbors', color: '', readOnly: false, invites: false },
    items: [
      {
        place: '/1.vcf',
        text: 'BEGIN:VCARD\r\nVERSION:3.0\r\nUID:n1\r\nN:Hill;Lea;;;\r\nFN:Lea Hill\r\nTEL;TYPE=CELL:+49 30 1234511\r\nEND:VCARD\r\n',
      },
    ],
  },
];

/** What an account has in its notes, once that was switched on. */
let notes = null;

const find = (id) => accounts.find((one) => one.id === id);
const bookOf = ({ account, book }) =>
  books.find((one) => one.account === account && one.book === book);

const answers = {
  accounts: () => accounts,
  known: () => ({ google: false, microsoft: false }),
  find({ address }) {
    const domain = address.split('@')[1] ?? '';
    const kind =
      { 'gmail.com': 'google', 'icloud.com': 'apple', 'outlook.com': 'microsoft' }[domain] ??
      'guess';
    if (kind === 'microsoft') return { kind };
    const server = (host, port) => ({ host, port, starttls: false, user: address });
    const dav = kind === 'google' ? null : `dav.${domain}`;
    return {
      ...{ kind, calendar: dav, contacts: dav },
      ...{ imap: server(`imap.${domain}`, 993), smtp: server(`smtp.${domain}`, 465) },
    };
  },
  add(about) {
    const can = Object.keys({ mail: 0, calendar: 0, contacts: 0 }).filter((what) =>
      what === 'mail' ? about.imap : about[what],
    );
    const id = about.id ?? (about.address || about.user);
    accounts = [
      ...accounts.filter((one) => one.id !== id),
      {
        ...{ id, kind: about.kind, name: about.name, address: about.address, user: about.user },
        ...{ can, uses: [...can], website: false, problem: null, waiting: 0 },
        ...{ imap: about.imap, smtp: about.smtp, last: Math.floor(Date.now() / 1000) },
        places: { calendar: about.calendar, contacts: about.contacts },
      },
    ];
    return { id, works: can, problems: {} };
  },
  use({ account, what, on }) {
    const one = find(account);
    one.uses = [...one.uses.filter((own) => own !== what), ...(on ? [what] : [])];
    setTimeout(() => tell({ changed: what, account }));
  },
  remove({ account }) {
    accounts = accounts.filter(({ id }) => id !== account);
    books = books.filter((one) => one.account !== account);
    setTimeout(() => ['calendar', 'contacts'].forEach((what) => tell({ changed: what, account })));
  },
  books: ({ what }) =>
    books.filter((one) => one.what === what && find(one.account)?.uses.includes(what)),
  put(about) {
    const book = bookOf(about);
    const place = about.place ?? `/new-${++last}`;
    book.items = [...book.items.filter((one) => one.place !== place), { place, text: about.text }];
    return { place };
  },
  delete(about) {
    const book = bookOf(about);
    book.items = book.items.filter((one) => one.place !== about.place);
  },
  sync({ account }) {
    find(account).last = Math.floor(Date.now() / 1000);
    setTimeout(() => tell({ busy: false, account, problem: null }), 400);
  },
  notes: () => notes,
  'use-notes'({ account, way }) {
    for (const one of accounts) {
      one.notes = one.id === account ? way : null;
      one.uses = [...one.uses.filter((use) => use !== 'notes'), ...(one.notes ? ['notes'] : [])];
    }
    const changed = Math.floor(Date.now() / 1000) - 3600;
    const text = 'Bread<div>☐ Milk</div><div>☑ Apples</div>';
    const items = [{ uid: 'demo', mark: '1', text, changed, made: changed }];
    notes = account && {
      ...{ account, way, address: account, book: `${Date.now()}`, whole: true },
      items:
        way === 'mail' ? items : [{ ...items[0], text: 'Bread\n\n- [ ] Milk\n- [x] Apples\n' }],
    };
    setTimeout(() => tell({ changed: 'notes', account }));
  },
  'put-note'({ uid, title, text, changed, made }) {
    const item = { uid, title, text, changed, made, mark: `${++last}` };
    notes.items = [...notes.items.filter((one) => one.uid !== uid), item];
  },
  'delete-note'({ uid }) {
    notes.items = notes.items.filter((one) => one.uid !== uid);
  },
  leave: () => null,
};

export async function askSamples(name, about) {
  await new Promise((resolve) => setTimeout(resolve, 80));
  return structuredClone(answers[name](about)) ?? null;
}
