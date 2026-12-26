/**
 * Phone: calls. This computer is the hands-free set of a phone, over Bluetooth, so the voice goes
 * through its own microphone and speakers.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { avatar, symbol } from '../art/icons.js';
import { ask } from '../data/phone-ask.js';
import {
  digits,
  findPeople,
  hueOf,
  initialsOf,
  linkFor,
  shortTime,
  talkTime,
} from '../data/phone.js';
import { nameForNumber } from '../data/contacts.js';
import { app, button, current, draw, emptyPage, phoneOf, tellPhone } from './phone-state.js';
import { loadPeople } from './texts.js';
import { segmented } from './ui.js';

const state = {
  device: '',
  list: 'recent',
  recent: null,
  people: null,
  search: '',
  number: '',
  /** When each call that goes on was answered, so that its time runs without news. */
  since: {},
  /** Whether the keypad is open during a call. */
  keys: false,
};
const KEYS = [
  ['1', ''],
  ['2', 'ABC'],
  ['3', 'DEF'],
  ['4', 'GHI'],
  ['5', 'JKL'],
  ['6', 'MNO'],
  ['7', 'PQRS'],
  ['8', 'TUV'],
  ['9', 'WXYZ'],
  ['*', ''],
  ['0', '+'],
  ['#', ''],
];

const calls = () => app.data?.hands?.calls ?? [];
/** The link that calls go through now, or nothing. */
const handsOf = (phone) =>
  [phone?.blue, phone?.wifi].find((link) => link && app.data?.hands?.phones.includes(link.id));

/* ---------- Loading ---------- */

export async function loadCalls() {
  const phone = current();
  if (!phone) return;
  if (state.device !== phone.id)
    Object.assign(state, { device: phone.id, recent: null, people: null, number: '', search: '' });
  const link = phone.blue ?? phone.wifi;
  const [recent, people] = await Promise.all([
    ask('calls', { device: link.id }).catch(() => []),
    loadPeople(phone),
  ]);
  if (state.device === phone.id) Object.assign(state, { recent, people });
  draw();
}

let clockTimer = null;

export function heardCalls() {
  const now = Date.now();
  const before = state.since;
  state.since = Object.fromEntries(
    calls()
      .filter(({ seconds }) => seconds != null)
      .map(({ id, seconds }) => [id, before[id] ?? now - seconds * 1000]),
  );
  if (!calls().length) state.keys = false;
  const runs = Object.keys(state.since).length > 0;
  if (runs) clockTimer ??= setInterval(draw, 1000);
  else clockTimer = clearInterval(clockTimer);
}

/* ---------- A call that goes on ---------- */

const words = {
  incoming: 'is calling',
  waiting: 'is also calling',
  dialing: 'Calling…',
  alerting: 'Ringing…',
  held: 'On hold',
};
const isRinging = ({ state: now }) => now === 'incoming' || now === 'waiting';

const round = (what, call, icon, label, kind = '') =>
  `<button class="round ${kind}" ${on('phone:call', `${what} ${call.id}`)} aria-label="${label}" title="${label}">${symbol(icon, 1.9)}</button>`;

/** On every page of the app, because nobody looks for a button while the phone rings. */
export function phonePanel() {
  const all = calls();
  if (!all.length) return '';
  return all
    .map((call) => {
      const name = call.name || nameForNumber(call.number) || call.number || 'Unknown number';
      const time = state.since[call.id];
      const about = time ? talkTime(Math.floor((Date.now() - time) / 1000)) : words[call.state];
      const phone = phoneOf(call.device);
      const where = [call.name && call.number, phone && `on ${phone.name}`].filter(Boolean);
      const buttons = isRinging(call)
        ? round('end', call, 'hangUp', 'Decline', 'end') +
          round('answer', call, 'call', 'Answer', 'answer')
        : `${all.length > 1 ? round('swap', call, 'swap', 'Swap the calls') : ''}<button class="round" ${on('phone:keys')} aria-pressed="${state.keys}" aria-label="Keypad" title="Keypad">${symbol('keypad', 2.6)}</button>${round('end', call, 'hangUp', 'End call', 'end')}`;
      return `<div class="phone-call" data-key="${esc(call.id)}" role="status">${avatar(esc(initialsOf(name) || '#'), hueOf(name))}<div><b dir="auto">${esc(name)}</b><small>${[about, ...where.map((part) => esc(part))].filter(Boolean).join(' · ')}</small></div>${buttons}</div>`;
    })
    .concat(
      state.keys ? `<div class="call-keys" data-key="keys">${keypad('phone:tone')}</div>` : '',
    )
    .join('');
}

/* ---------- Lists ---------- */

const ways = { in: 'passOn', out: 'outgoing', missed: 'close' };
const wayNames = { in: 'Incoming', out: 'Outgoing', missed: 'Missed' };

const recentRow = ({ name, number, date, way }) => {
  const shown = name || number || 'Unknown';
  return `<button class="person-row ${way === 'missed' ? 'missed' : ''}" ${on('phone:fill', number ?? '')} ${number ? '' : 'disabled'}>${avatar(esc(initialsOf(shown) || '#'), hueOf(shown))}<span><b dir="auto">${esc(shown)}</b><time>${shortTime(date)}</time><small>${symbol(ways[way] ?? 'call', 2.2)}${wayNames[way] ?? 'Call'}</small></span></button>`;
};

const personRows = ({ name, numbers }) =>
  numbers
    .map(
      (number) =>
        `<button class="person-row" ${on('phone:fill', number)}>${avatar(esc(initialsOf(name)), hueOf(name))}<span><b dir="auto">${esc(name)}</b><small>${esc(number)}</small></span></button>`,
    )
    .join('');

export function callsMiddle(phone) {
  const isMine = state.device === phone?.id;
  const people = (isMine && state.people) || [];
  const recent = (isMine && state.recent) || [];
  const isPeople = state.list === 'people';
  const found = isPeople ? findPeople(people, state.search) : recent;
  const none = isPeople
    ? state.search
      ? 'No one with this name was found'
      : 'No contacts yet'
    : 'No calls yet';
  const search = isPeople
    ? `<div class="search-field">${symbol('search', 2)}<input type="search" data-people-search value="${esc(state.search)}" placeholder="Search" aria-label="Search contacts" autocomplete="off" spellcheck="false"></div>`
    : '';
  return `<header class="bar">${segmented(
    'phone:list',
    [
      ['recent', 'Recent'],
      ['people', 'Contacts'],
    ],
    state.list,
  )}</header>${search}<div class="column-list" data-scroll="calls-${state.list}">${found.map(isPeople ? personRows : recentRow).join('')}${found.length ? '' : `<p class="empty">${none}</p>`}</div>`;
}

/* ---------- The keypad ---------- */

const keypad = (action) =>
  `<div class="keypad">${KEYS.map(([key, letters]) => `<button ${on(action, key)} aria-label="${key}">${key}<small>${letters}</small></button>`).join('')}</div>`;

export function callsBody(phone) {
  const link = handsOf(phone);
  if (phone.blue?.off?.includes('calls'))
    return emptyPage(
      'call',
      'Calls are turned off',
      'You turned them off for this device.',
      button('phone:rules', '', 'Permissions…'),
    );
  if (!link)
    return emptyPage(
      'call',
      phone.blue ? 'Not connected over Bluetooth' : 'Calls come over Bluetooth',
      phone.blue
        ? 'Turn on Bluetooth on the phone and bring it near this computer. Calls will then also ring here.'
        : 'Link the phone over Bluetooth once. Its calls then ring here, and you talk with the microphone and speakers of this computer.',
      phone.blue
        ? button('phone:connect', phone.blue.id, 'Connect', { primary: true })
        : button('phone:guide', 'bluetooth', 'Set Up…', { primary: true }),
    );
  const person = state.people?.find(({ numbers }) =>
    numbers.some((number) => digits(number) === digits(state.number)),
  );
  const canWrite = person && linkFor(phone, 'messages');
  return `<div class="dialer"><input id="phone-number" data-number value="${esc(state.number)}" placeholder="Number" aria-label="Number" inputmode="tel" autocomplete="off" spellcheck="false" maxlength="40"><p>${person ? esc(person.name) : ''}</p>${keypad('phone:key')}<div class="dialer-end"><button class="round" ${canWrite ? on('phone:write-to', JSON.stringify({ name: person.name, number: state.number })) : 'disabled'} aria-label="Write a message" title="Write a message">${symbol('bubble', 1.9)}</button><button class="round answer" ${on('phone:dial')} aria-label="Call" title="Call" ${digits(state.number) ? '' : 'disabled'}>${symbol('call', 1.9)}</button><button class="round" ${on('phone:back')} aria-label="Delete" title="Delete" ${state.number ? '' : 'disabled'}>${symbol('erase', 1.9)}</button></div></div>`;
}

export const setNumber = (number) => {
  state.number = number.slice(0, 40);
  draw();
};

function dial() {
  const link = handsOf(current());
  const number = digits(state.number);
  if (link && number) tellPhone('The call did not start', 'dial', { device: link.id, number });
}

export function initPhoneCalls() {
  registerActions({
    'phone:list'(list) {
      state.list = list;
      draw();
    },
    'phone:fill': setNumber,
    'phone:key': (key) => setNumber(state.number + key),
    'phone:back': () => setNumber(state.number.slice(0, -1)),
    'phone:dial': dial,
    'phone:keys'() {
      state.keys = !state.keys;
      draw();
    },
    'phone:tone'(key) {
      const call = calls().find(({ state: now }) => now === 'active') ?? calls()[0];
      if (call) tellPhone('This did not work', 'tone', { device: call.device, key });
    },
    'phone:call'(value) {
      const [what, ...id] = value.split(' ');
      tellPhone('This did not work', 'call', { call: id.join(' '), what });
    },
  });
  document.addEventListener('input', ({ target }) => {
    if ('number' in target.dataset) setNumber(target.value);
    if ('peopleSearch' in target.dataset) {
      state.search = target.value;
      draw();
    }
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && event.target === $('#phone-number')) dial();
  });
}
