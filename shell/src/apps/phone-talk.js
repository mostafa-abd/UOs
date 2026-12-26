/** Phone: the text messages of a phone, and the notifications of its apps. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { avatar, symbol } from '../art/icons.js';
import { withContacts } from '../data/contacts.js';
import { ask } from '../data/phone-ask.js';
import {
  clock,
  dayLine,
  findPeople,
  hueOf,
  initialsOf,
  isApple,
  linkFor,
  namesOf,
  numberIn,
  shortTime,
} from '../data/phone.js';
import { app, button, current, draw, emptyPage, fail } from './phone-state.js';
import { toolGroup } from './ui.js';

const state = {
  /** The device whose messages these are. Another one starts with nothing. */
  device: '',
  threads: null,
  thread: null,
  messages: [],
  near: true,
  /** A new conversation: what is typed as its receiver, and who was chosen. */
  fresh: null,
  /** What is typed in each conversation and each notification, until it is sent. */
  drafts: {},
  sending: false,
  people: [],
  notices: null,
};

/** Messages go over Wi-Fi with Android, because older ones are there too, and else over Bluetooth. */
const messagesLink = (phone) => linkFor(phone, 'messages');
const linkId = () => {
  const phone = current();
  return phone && (messagesLink(phone) ?? phone.wifi ?? phone.blue)?.id;
};

/* ---------- Loading ---------- */

export async function loadThreads() {
  const device = linkId();
  if (!device) return;
  if (state.device !== device)
    Object.assign(state, { device, threads: null, thread: null, messages: [], fresh: null });
  const [threads, people] = await Promise.all([
    ask('threads', { device }).catch(() => []),
    loadPeople(),
  ]);
  if (state.device !== device) return;
  Object.assign(state, { threads, people });
  if (!state.thread && !state.fresh && threads.length) return openThread(threads[0].id);
  draw();
}

/** Contacts can come from either link, and the people of this computer are there too. */
export async function loadPeople() {
  const { wifi, blue } = current() ?? {};
  const lists = await Promise.all(
    [wifi, blue].filter(Boolean).map(({ id }) => ask('people', { device: id }).catch(() => [])),
  );
  return withContacts(lists.sort((a, b) => b.length - a.length)[0] ?? []);
}

async function openThread(id, { before } = {}) {
  const { device } = state;
  if (state.thread !== id) Object.assign(state, { thread: id, messages: [], fresh: null });
  const answer = await ask('thread', { device, thread: id, ...(before && { before }) }).catch(
    () => null,
  );
  if (!answer || state.device !== device || state.thread !== id) return draw();
  Object.assign(state, answer);
  draw();
  if (!before) toEnd();
}

/** The newest message is at the bottom. */
function toEnd() {
  const body = $('.window.phone [data-part="body"]');
  if (body && $('.bubbles', body)) body.scrollTop = body.scrollHeight;
}

export async function heardMessages({ device, threads }) {
  if (device !== state.device || !state.threads) return;
  state.threads = await ask('threads', { device }).catch(() => state.threads);
  if (threads.map(String).includes(String(state.thread))) return openThread(state.thread);
  draw();
}

export async function loadNotices() {
  const device = current()?.wifi?.id;
  state.notices = device ? await ask('notices', { device }).catch(() => []) : [];
  draw();
}

export function heardNotices({ device }) {
  if (app.tab === 'notices' && current()?.wifi?.id === device) loadNotices();
}

/* ---------- The list ---------- */

const face = (people) => {
  const name = namesOf(people);
  const letters = people.length > 1 ? '' : initialsOf(name);
  return letters
    ? avatar(esc(letters), hueOf(name))
    : `<span class="avatar" style="--hue:220">${symbol(people.length > 1 ? 'people' : 'person', 1.8)}</span>`;
};

const lastWords = ({ text, files, out }) =>
  `${out ? 'You: ' : ''}${text || (files ? 'Picture or file' : '')}`;

const threadRow = (one) => {
  const isNew = !one.read && !one.out;
  return `<button class="thread-row" data-key="${one.id}" ${on('phone:thread', one.id)} ${one.id === state.thread ? 'aria-current="true"' : ''}><i class="${isNew ? 'unread' : ''}"></i>${face(one.people)}<span><b dir="auto">${esc(namesOf(one.people))}</b><time>${shortTime(one.date)}</time><small dir="auto">${esc(lastWords(one))}</small></span></button>`;
};

export function messagesMiddle(phone) {
  const can = Boolean(messagesLink(phone));
  const list = state.device === linkId() ? state.threads : null;
  return `<header class="bar"><div class="title"><b>Messages</b></div><span class="grow"></span>${toolGroup([{ action: 'phone:new-text', label: 'New message', icon: 'compose', disabled: !can }])}</header><div class="column-list" data-scroll="threads">${(list ?? []).map(threadRow).join('')}${list?.length ? '' : `<p class="empty">${list ? 'No messages yet' : 'Loading…'}</p>`}</div>`;
}

/* ---------- A conversation ---------- */

function bubble(message, i, all) {
  const before = all[i - 1];
  const isNewDay = !before || dayLine(before.date) !== dayLine(message.date);
  const next = all[i + 1];
  const isLast = !next || next.out !== message.out || next.date - message.date > 300_000;
  const isGroup = (threadHere()?.people.length ?? 1) > 1;
  const files = message.files
    .map((file) =>
      file.picture
        ? `<button class="bubble-picture" ${on('phone:attached', `${file.part} ${file.name}`)} title="Save"><img src="${esc(file.picture)}" alt="Picture"></button>`
        : `<button class="bubble-file" ${on('phone:attached', `${file.part} ${file.name}`)} title="Save">${symbol('attach')}${esc(file.kind || 'File')}</button>`,
    )
    .join('');
  const who =
    isGroup && !message.out && (isNewDay || before.from !== message.from || before.out)
      ? `<small class="who">${esc(message.from ?? '')}</small>`
      : '';
  const text = message.text ? `<p dir="auto">${esc(message.text)}</p>` : '';
  return `${isNewDay ? `<h4 data-key="day-${message.id}">${dayLine(message.date)}</h4>` : ''}<div class="bubble ${message.out ? 'out' : ''} ${isLast ? 'last' : ''}" data-key="${esc(message.id)}">${who}${files}${text}${message.failed ? '<small class="failed">Not sent</small>' : isLast ? `<time>${clock(message.date)}</time>` : ''}</div>`;
}

const threadHere = () => state.threads?.find(({ id }) => id === state.thread);

const writeLine = (key, disabled, placeholder) =>
  `<form class="write-line" data-form="phone-text" data-key="write ${esc(key)}"><textarea rows="1" name="text" data-draft="${esc(key)}" placeholder="${placeholder}" aria-label="${placeholder}" maxlength="5000" dir="auto" ${disabled ? 'disabled' : ''}>${esc(state.drafts[key] ?? '')}</textarea><button aria-label="Send" title="Send" ${disabled || state.sending ? 'disabled' : ''}>${symbol('up', 2.4)}</button></form>`;

function receivers() {
  const { typed, person } = state.fresh;
  if (person)
    return `<div class="receiver" data-key="receiver"><span>To:</span><button class="chip" ${on('phone:no-receiver')} title="Choose somebody else">${esc(person.name || person.number)}${symbol('close', 2.4)}</button></div>`;
  const found = typed.trim() ? findPeople(state.people, typed, 8) : [];
  const number = numberIn(typed);
  const rows = found.flatMap(({ name, numbers }) =>
    numbers.map(
      (one) =>
        `<button ${on('phone:receiver', JSON.stringify({ name, number: one }))}>${avatar(esc(initialsOf(name)), hueOf(name))}<span><b dir="auto">${esc(name)}</b><small>${esc(one)}</small></span></button>`,
    ),
  );
  if (number && !rows.length)
    rows.push(
      `<button ${on('phone:receiver', JSON.stringify({ name: '', number }))}><span><b>${esc(number)}</b><small>Write to this number</small></span></button>`,
    );
  return `<div class="receiver" data-key="receiver"><span>To:</span><input id="phone-receiver" data-receiver value="${esc(typed)}" placeholder="Name or number" aria-label="Name or number" autocomplete="off" spellcheck="false" maxlength="80"></div><div class="receiver-list" data-key="found">${rows.join('')}</div>`;
}

const appleWords =
  'Turn on “Show Notifications” for this computer in the Bluetooth settings of the iPhone, under the “i” next to its name. Messages show here from then on. Older ones, groups and pictures stay on the iPhone, because it does not hand them to other systems.';

export function messagesBody(phone) {
  const link = messagesLink(phone);
  const known = phone.wifi ?? phone.blue;
  if (known.off?.includes('messages'))
    return emptyPage(
      'bubble',
      'Messages are turned off',
      'You turned them off for this device.',
      button('phone:rules', '', 'What It May Do…'),
    );
  if (state.fresh)
    return `<div class="talk">${receivers()}<div class="bubbles" data-key="bubbles"></div>${writeLine('new', !state.fresh.person || !link, 'Message')}</div>`;
  const here = threadHere();
  if (!here) {
    if (!state.threads) return '<p class="empty">Loading…</p>';
    const text = isApple(phone)
      ? appleWords
      : link
        ? 'Allow KDE Connect on the phone to read and send messages: open it there, choose this computer, and tap what it asks for.'
        : 'This phone is not connected now.';
    return emptyPage('bubble', 'No messages here yet', text);
  }
  const { messages } = state;
  const isGroup = here.people.length > 1;
  const blocked = !link || (isGroup && link.bluetooth);
  const hint = blocked ? (link ? 'Groups can only be read here' : 'Not connected') : 'Message';
  const older =
    !link?.bluetooth && messages.length > 9
      ? `<button class="link older" data-key="older" ${on('phone:older')}>Show older messages</button>`
      : '';
  return `<div class="talk"><div class="bubbles" data-key="bubbles">${older}${messages.map(bubble).join('')}</div>${writeLine(here.id, blocked, hint)}</div>`;
}

async function sendText(form) {
  const field = $('textarea', form);
  const text = field.value.trim();
  const people = state.fresh ? [state.fresh.person] : threadHere()?.people;
  if (!text || !people?.[0] || state.sending) return;
  const key = field.dataset.draft;
  const to = people.map(({ number }) => number);
  state.sending = true;
  draw();
  try {
    await ask('text', { device: state.device, to, text });
    delete state.drafts[key];
    field.value = '';
  } catch (error) {
    fail('The message was not sent')(error);
  }
  state.sending = false;
  if (state.drafts[key]) return draw();
  // The phone tells about its own messages a moment later.
  const isFresh = Boolean(state.fresh);
  state.threads = await ask('threads', { device: state.device }).catch(() => state.threads);
  const found = state.threads.find(
    (one) =>
      one.people.length === to.length && one.people.every(({ number }) => to.includes(number)),
  );
  if (isFresh) state.fresh = null;
  if (found) return openThread(found.id);
  draw();
}

/* ---------- Notifications ---------- */

function notice(one) {
  const key = `notice ${one.id}`;
  const actions = one.actions.map((action, i) =>
    button('phone:press', JSON.stringify([one.id, i]), action),
  );
  const answer = one.reply
    ? `<form class="write-line" data-form="phone-reply" data-notice="${esc(one.id)}"><textarea rows="1" name="text" data-draft="${esc(key)}" placeholder="Answer" aria-label="Answer to ${esc(one.title)}" maxlength="5000" dir="auto">${esc(state.drafts[key] ?? '')}</textarea><button aria-label="Send" title="Send">${symbol('up', 2.4)}</button></form>`
    : '';
  const close = one.clear
    ? `<button class="notice-close" ${on('phone:dismiss', one.id)} aria-label="Remove, also on the phone" title="Remove, also on the phone">${symbol('close', 2.2)}</button>`
    : '';
  return `<article class="group phone-notice" data-key="${esc(one.id)}"><header>${esc(one.app)}<time>${shortTime(one.time)}</time>${close}</header><b dir="auto">${esc(one.title)}</b><p dir="auto">${esc(one.text)}</p>${actions.length ? `<div class="setting-buttons">${actions.join('')}</div>` : ''}${answer}</article>`;
}

export function noticesPage(phone) {
  if (!phone.wifi)
    return isApple(phone)
      ? emptyPage(
          'ring',
          'Not from an iPhone',
          'An iPhone hands notifications of its apps only to devices of a special kind, and that does not work here yet. New messages and calls do show here.',
        )
      : emptyPage(
          'ring',
          'Notifications need the app',
          'Install KDE Connect on the phone, and what its apps report shows here too.',
          button('phone:guide', 'android', 'Set Up…', { primary: true }),
        );
  if (isApple(phone))
    return emptyPage(
      'ring',
      'Not from an iPhone',
      'The app KDE Connect gets no notifications of other apps on an iPhone, so there is nothing that it could send here. New messages and calls do show, over Bluetooth.',
    );
  if (phone.wifi.off?.includes('notifications'))
    return emptyPage(
      'ring',
      'Notifications are turned off',
      'You turned them off for this device.',
      button('phone:rules', '', 'What It May Do…'),
    );
  const list = state.notices;
  if (!list) return '<p class="empty">Loading…</p>';
  if (!list.length)
    return emptyPage(
      'ring',
      'No notifications',
      phone.near
        ? 'If the phone has some, allow KDE Connect there to read them: open it, choose this computer, and tap “Notification sync”.'
        : 'This phone is not connected now.',
    );
  return `<div class="phone-page notices">${list.map(notice).join('')}</div>`;
}

const noticeCall = (title, name, about) =>
  ask(name, { device: current()?.wifi?.id, ...about }).then(loadNotices, fail(title));

/**
 * A new message to one person, with words that are there already, for example from a link. Without
 * a person, the user chooses one.
 */
export function writeTo(person, text = '') {
  const device = linkId();
  // Loading the messages of another device would put this one away again.
  if (state.device !== device) Object.assign(state, { device, threads: null });
  Object.assign(state, { fresh: { typed: '', person }, thread: null, messages: [] });
  if (text) state.drafts.new = text;
  app.tab = 'messages';
  draw();
  loadThreads();
  $(person ? '.window.phone .talk textarea' : '#phone-receiver')?.focus();
}

/* ---------- Start ---------- */

export function initPhoneTalk() {
  registerActions({
    'phone:thread': (id) => openThread(id),
    'phone:older': () => openThread(state.thread, { before: state.messages[0]?.date }),
    'phone:new-text'() {
      Object.assign(state, { fresh: { typed: '', person: null }, thread: null, messages: [] });
      draw();
      $('#phone-receiver')?.focus();
    },
    'phone:write-to': (value) => writeTo(JSON.parse(value)),
    'phone:receiver'(value) {
      state.fresh.person = JSON.parse(value);
      draw();
      $('.window.phone .talk textarea')?.focus();
    },
    'phone:no-receiver'() {
      state.fresh.person = null;
      draw();
      $('#phone-receiver')?.focus();
    },
    'phone:attached'(value) {
      const [part, ...name] = value.split(' ');
      const about = { device: state.device, part: Number(part), name: name.join(' ') };
      ask('attached', about).catch(fail('The file did not arrive'));
    },
    'phone:dismiss': (id) => noticeCall('It is still there', 'dismiss', { notice: id }),
    'phone:press'(value) {
      const [id, i] = JSON.parse(value);
      const action = state.notices.find((one) => one.id === id)?.actions[i];
      noticeCall('This did not work', 'press', { notice: id, action });
    },
  });
  document.addEventListener('input', ({ target }) => {
    if (target.dataset.draft) state.drafts[target.dataset.draft] = target.value;
    if ('receiver' in target.dataset && state.fresh) {
      state.fresh.typed = target.value;
      draw();
    }
  });
  // Return sends, and with Shift it starts a new line.
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    if (!event.target.matches?.('.window.phone textarea')) return;
    event.preventDefault();
    event.target.form.requestSubmit();
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'phone-text') sendText(target);
    if (target.dataset.form !== 'phone-reply') return;
    const text = $('textarea', target).value.trim();
    const { notice } = target.dataset;
    if (!text) return;
    delete state.drafts[`notice ${notice}`];
    $('textarea', target).value = '';
    noticeCall('The answer was not sent', 'reply', { notice, text });
  });
}
