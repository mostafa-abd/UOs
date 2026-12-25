import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { onSystem, screenIsLocked, system } from '../core/system.js';
import { avatar, symbol } from '../art/icons.js';
import { appName } from '../data/apps.js';
import { formatBytes } from '../data/home-files.js';
import {
  answerTo,
  boxName,
  draftFromLink,
  forwardOf,
  goodLink,
  printed,
  hueOf,
  initialsOf,
  longTime,
  nameOf,
  newDraft,
  openedDraft,
  roles,
  shortTime,
  sortBoxes,
  splitLinks,
} from '../data/mail.js';
import { ask } from '../data/mail-ask.js';
import { onAccounts } from '../data/online.js';
import { placeName, placeOfKind } from '../data/places.js';
import { pageOf } from '../data/mail-page.js';
import { addContextMenu } from '../shell/context-menu.js';
import { setBadge } from '../shell/dock.js';
import { item, line, submenu } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, closePopovers, openLayer } from '../shell/overlays.js';
import { openWindow, focusWindow, renderWindow, windows } from '../shell/windows.js';
import {
  initInviteCard,
  inviteCard,
  inviteIn,
  loadAccounts as knowAccounts,
} from './invitations.js';
import { initOnlineAccounts } from './online-accounts.js';
import { initMailPeople } from './mail-people.js';
import {
  compose,
  composePage,
  composeTitle,
  composeTools,
  initMailCompose,
  isComposing,
  leaveCompose,
  MOST_BYTES,
  renderCompose,
} from './mail-compose.js';
import { printText } from './print-dialog.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

/** Pictures inside of a letter, which are asked for one by one. */
const MOST_PICTURES = 20;

const state = {
  /** null until the bridge answered. */
  accounts: null,
  /** The mailboxes of each account, and why an account does not work. */
  boxes: {},
  problems: {},
  /** What the list shows: { account, box, flagged } */
  place: null,
  items: [],
  count: 0,
  more: false,
  loading: false,
  /** What the user types into the search field, and what the list was searched for. */
  search: '',
  find: '',
  problem: '',
  /** The open letter. `letter` is null until it arrived. */
  uid: null,
  letter: null,
  letterProblem: '',
  /** The event that came with it, see invitations.js. */
  invite: null,
  /** How it is shown: { formatted, pictures, inside, made } */
  view: {},
};

const draw = () => renderWindow('mail');
const accounts = () => state.accounts ?? [];
const boxesOf = (account) => state.boxes[account] ?? [];
const boxOf = ({ account, box }) => boxesOf(account).find(({ name }) => name === box);
const boxFor = (account, role) => boxesOf(account).find((box) => box.role === role);
const roleHere = () => (state.place ? boxOf(state.place)?.role : null);
const rowOf = (uid) => state.items.find((one) => one.uid === uid);
/** Where the open letter is, as the bridge wants to know it. */
const here = (uid = state.uid) => ({ account: state.place.account, box: state.place.box, uid });

const fail =
  (title) =>
  ({ message }) =>
    notify('mail', title, message);

/* ---------- Loading ---------- */

let starting = null;

async function loadAccounts() {
  state.accounts = await ask('accounts').catch(({ message }) => ((state.problem = message), null));
  const ids = accounts().map(({ id }) => id);
  if (state.place && !ids.includes(state.place.account)) state.place = null;
  countUnread();
  draw();
  await Promise.all(ids.map(loadBoxes));
}

async function loadBoxes(account) {
  try {
    state.boxes[account] = sortBoxes(await ask('boxes', { account }));
    delete state.problems[account];
  } catch ({ message }) {
    state.problems[account] = message;
  }
  const inbox = boxFor(account, 'inbox');
  if (!state.place && inbox) show({ account, box: inbox.name });
  countUnread();
  draw();
}

/** The number of the last question. Answers to older ones are not shown any more. */
let listAsked = 0;

async function show(place) {
  leaveCompose();
  Object.assign(state, { place, search: '', find: '', items: [], count: 0, more: false });
  closeLetter();
  await reload();
}

function closeLetter() {
  Object.assign(state, { uid: null, letter: null, letterProblem: '', invite: null, view: {} });
}

/** Asks for the newest part of the list. Older letters that are shown already stay there. */
async function reload({ keepOlder = false } = {}) {
  const { place, find } = state;
  if (!place) return;
  const asked = ++listAsked;
  Object.assign(state, { loading: true, problem: '' });
  draw();
  try {
    const { items, count, more } = await ask('list', { ...place, find });
    if (asked !== listAsked) return;
    const oldest = items.at(-1)?.uid ?? 0;
    const older = keepOlder && more ? state.items.filter(({ uid }) => uid < oldest) : [];
    // The answer to `more` is about the first part. With older letters the old one still counts.
    Object.assign(state, { items: [...items, ...older], count });
    if (!older.length) state.more = more;
  } catch ({ message }) {
    if (asked !== listAsked) return;
    state.problem = message;
  }
  state.loading = false;
  draw();
}

/** Searches on the server. An empty text shows the whole mailbox again. */
function findText() {
  const text = state.search.trim();
  if (text === state.find) return;
  Object.assign(state, { find: text, items: [] });
  closeLetter();
  reload();
}

async function loadMore() {
  const { place, find, items } = state;
  if (state.loading || !state.more || !items.length) return;
  const asked = ++listAsked;
  state.loading = true;
  draw();
  try {
    const next = await ask('list', { ...place, find, before: items.at(-1).uid });
    if (asked !== listAsked) return;
    Object.assign(state, { items: [...items, ...next.items], more: next.more });
  } catch ({ message }) {
    if (asked !== listAsked) return;
    // Without this, scrolling would ask again and again.
    Object.assign(state, { more: false, problem: message });
  }
  state.loading = false;
  draw();
}

async function open(uid) {
  await leaveCompose();
  if (isComposing()) return;
  const row = rowOf(uid);
  closeLetter();
  state.uid = uid;
  draw();
  const top = $('[data-window="mail"] .body');
  if (top) top.scrollTop = 0;
  const place = here();
  let letter;
  try {
    letter = await ask('read', place);
  } catch ({ message }) {
    if (state.uid !== uid) return;
    state.letterProblem = message;
    return draw();
  }
  if (state.uid !== uid || state.place.box !== place.box || state.place.account !== place.account)
    return;
  if (roleHere() === 'drafts') {
    closeLetter();
    return compose(place.account, openedDraft(letter, { box: place.box, uid }));
  }
  state.letter = letter;
  inviteIn(letter, place.account).then((invite) => {
    if (!invite || state.letter !== letter) return;
    state.invite = invite;
    draw();
  });
  if (prefs.mailFormatted && letter.html) format(true);
  draw();
  if (row && !row.read) mark('read', true, uid);
}

/* ---------- Changing ---------- */

function countUnread() {
  const unread = accounts().map(({ id }) => boxFor(id, 'inbox')?.unread ?? 0);
  setBadge(
    'mail',
    unread.reduce((sum, count) => sum + count, 0),
  );
}

async function mark(name, value, uid = state.uid) {
  const row = rowOf(uid);
  if (!row || row[name] === value) return;
  const set = (now) => {
    row[name] = now;
    const box = boxOf(state.place);
    if (name === 'read' && box?.role === 'inbox')
      box.unread = Math.max(0, box.unread + (now ? -1 : 1));
    countUnread();
    draw();
  };
  set(value);
  try {
    await ask('mark', { ...here(uid), mark: name, on: value });
  } catch (error) {
    set(!value);
    fail('The change was not saved')(error);
  }
}

/** Takes a letter out of the list at once, and opens the next one. */
async function takeAway(uid, work) {
  const index = state.items.findIndex((one) => one.uid === uid);
  if (index < 0) return;
  const wasOpen = state.uid === uid;
  const place = here(uid);
  if (!state.items[index].read) {
    const box = boxOf(state.place);
    if (box?.role === 'inbox') box.unread = Math.max(0, box.unread - 1);
    countUnread();
  }
  state.items = state.items.filter((one) => one.uid !== uid);
  state.count = Math.max(0, state.count - 1);
  const next = state.items[index] ?? state.items[index - 1];
  if (wasOpen) closeLetter();
  draw();
  if (wasOpen && next && roleHere() !== 'drafts') open(next.uid);
  try {
    await work(place);
  } catch (error) {
    fail('The message was not moved')(error);
    reload();
  }
}

function moveTo(role, uid = state.uid) {
  if (uid == null) return;
  if (role === 'trash' && roleHere() === 'trash') return askErase(uid);
  takeAway(uid, (place) => ask('move', { ...place, to: role }));
}

const askErase = (uid) =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Delete the message"><h2>Delete this message forever?</h2><p>It is deleted on the server too. You cannot undo this.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('mail:erase', uid)}>Delete</button></div></div>`,
    { dim: true },
  );

/** Writes to the people of the open letter. */
function answer(all) {
  const { letter, place } = state;
  if (!letter) return;
  const { box, uid } = here();
  compose(place.account, answerTo(letter, place.account, all), { box, uid });
}

/** A link of another program. Without an account, the window asks for one first. */
export async function composeTo(link) {
  openWindow('mail');
  if (!state.accounts) await (starting ??= loadAccounts());
  write(draftFromLink(link));
}

/** A new letter with files of the computer: [{ path, name, size }]. */
async function composeWith(files) {
  if (files.reduce((sum, { size }) => sum + size, 0) > MOST_BYTES)
    return notify('mail', 'The files are too large', 'All files together can have 25 MB.');
  openWindow('mail');
  if (!state.accounts) await (starting ??= loadAccounts());
  write(newDraft({ files }));
}

function write(draft = newDraft()) {
  const account = state.place?.account ?? accounts()[0]?.id;
  if (account) compose(account, draft);
}

async function saveFile(part) {
  const file = state.letter?.files.find((one) => one.part === part);
  if (!file || file.busy) return;
  file.busy = true;
  draw();
  try {
    const { name, place } = await ask('save', { ...here(), part });
    notify('mail', `Saved in ${placeName(place)}`, name, {
      actions: [['show', 'Show in Files']],
      act: () => runAction('files:show-path', `${place}/${name}`),
    });
  } catch (error) {
    fail('The file was not saved')(error);
  }
  file.busy = false;
  draw();
}

/* ---------- The look of the sender ---------- */

function format(on, pictures = false) {
  const { letter, view } = state;
  state.view = { formatted: on, pictures, inside: view.inside ?? {} };
  if (!on) return draw();
  state.view.made = pageOf(letter.html, state.view);
  draw();
  if (!view.inside) loadInside(letter);
}

/** Pictures that came with the letter. They are fetched from the server of the user. */
async function loadInside(letter) {
  const wanted = state.view.made.wanted.slice(0, MOST_PICTURES);
  const files = letter.files.filter(({ id }) => id && wanted.includes(id));
  if (!files.length) return;
  const place = here();
  const inside = {};
  for (const { id, part } of files) {
    const data = await ask('picture', { ...place, part }).catch(() => null);
    if (state.letter !== letter) return;
    if (data) inside[id] = data;
  }
  const { formatted, pictures } = state.view;
  state.view.inside = inside;
  if (formatted) format(true, pictures);
}

/**
 * Puts the frame into its place. The frame is made here and not in the markup, so it stays when
 * the window is drawn again.
 */
function placeFrame() {
  const holder = $('.letter-frame');
  const { made } = state.view;
  if (!holder || !made || holder.firstElementChild?.made === made) return;
  const frame = document.createElement('iframe');
  // Without any permission: no scripts, no forms, no windows, no way to the page around it.
  frame.setAttribute('sandbox', '');
  frame.dataset.extra = 'letter';
  frame.title = 'Message';
  frame.made = made;
  frame.srcdoc = made.page;
  holder.replaceChildren(frame);
}

/** A click in the frame takes the keys away from the shell, so they are brought back. */
function onBlur() {
  const frame = document.activeElement;
  if (!frame?.closest?.('.letter-frame')) return;
  setTimeout(() => {
    frame.blur();
    window.focus();
    closePopovers();
    focusWindow('mail');
  });
}

/** What a link in a letter shows can lie, so the real address is shown first. */
function askLink(address) {
  const link = goodLink(address);
  if (!link) return;
  if (link.startsWith('mailto:')) return write(draftFromLink(link));
  openLayer(
    `<div class="dialog mail-link glass thick" role="alertdialog" aria-label="Open the link"><h2>Open this page in ${appName('browser')}?</h2><p><b>${esc(new URL(link).host)}</b><span>${esc(link.slice(0, 2000))}</span></p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('mail:go', link)}>Open</button></div></div>`,
    { dim: true },
  );
}

/* ---------- News ---------- */

function onNews({ account, unread, news, problem }) {
  if (problem !== undefined) {
    if (problem) state.problems[account] = problem;
    else delete state.problems[account];
  }
  if (news?.length) tell(news);
  // The mailboxes are missing when the internet was not there at the start.
  if (problem === null && state.accounts && !state.boxes[account]) return loadBoxes(account);
  const inbox = boxFor(account, 'inbox');
  if (unread != null && inbox) inbox.unread = unread;
  countUnread();
  const { place } = state;
  const shown = place?.account === account && place.box === inbox?.name && !state.find;
  if (unread != null && shown && windows.has('mail')) reload({ keepOlder: true });
  else draw();
}

function tell(news) {
  // Nobody has to read on a locked screen who wrote.
  const locked = screenIsLocked() || document.body.classList.contains('locked');
  if (locked || news.length > 3)
    return notify('mail', 'Mail', `${news.length} new message${news.length > 1 ? 's' : ''}`);
  for (const { from, subject } of [...news].reverse())
    notify('mail', nameOf(from), subject || 'No subject');
}

/* ---------- Drawing ---------- */

const placeValue = (place) => JSON.stringify(place);
const isShown = (account, box, flagged = false) =>
  state.place?.account === account &&
  state.place.box === box &&
  Boolean(state.place.flagged) === flagged;

function accountGroup({ id, address }) {
  const entries = boxesOf(id).flatMap((box) => {
    const entry = (name, icon, count, flagged) => ({
      action: 'mail:box',
      value: placeValue({ account: id, box: box.name, flagged }),
      name,
      icon: symbol(icon),
      count: count || undefined,
      selected: isShown(id, box.name, flagged),
    });
    const own = entry(boxName(box), roles[box.role] ?? 'documents', box.unread, false);
    return box.role === 'inbox' ? [own, entry('Flagged', 'flag', 0, true)] : [own];
  });
  const problem = state.problems[id]
    ? `<button class="mail-warning" ${on('accounts:sign-in', id)} title="${esc(state.problems[id])}">${symbol('info')}<span>Does not connect</span></button>`
    : '';
  const title = accounts().length > 1 ? esc(address) : 'Mailboxes';
  return navGroup(title, entries) + problem;
}

/** In Sent and Drafts it matters who gets a letter. */
const personOf = (one) =>
  ['sent', 'drafts'].includes(roleHere()) && one.to?.length
    ? `To: ${one.to.map(nameOf).join(', ')}`
    : nameOf(one.from);

const row = (one) =>
  `<button class="mail-row" data-key="${one.uid}" ${on('mail:open', one.uid)} ${one.uid === state.uid ? 'aria-current="page"' : ''}><i class="${one.read ? '' : 'unread'}"></i><span><b dir="auto">${esc(personOf(one))}</b><time>${shortTime(one.time)}</time><em dir="auto">${esc(one.subject || 'No subject')}</em>${one.flagged || one.files ? `<u>${one.files ? symbol('attach', 2) : ''}${one.flagged ? symbol('flag', 2) : ''}</u>` : ''}<small dir="auto">${esc(one.preview ?? '')}</small></span></button>`;

function middle() {
  const { place, items, count, search, find, loading, more } = state;
  const problem = state.problem || (!place && Object.values(state.problems)[0]);
  const box = place && boxOf(place);
  const name = place?.flagged ? 'Flagged' : box ? boxName(box) : 'Mail';
  const number = find || place?.flagged ? items.length : count;
  const about =
    loading && !items.length
      ? 'Loading…'
      : `${number}${more && (find || place?.flagged) ? '+' : ''} message${number === 1 ? '' : 's'}`;
  const end = problem
    ? `<div class="mail-note problem" data-key="end"><p>${esc(problem)}</p><button class="text-button" ${on('mail:reload')}>Try Again</button></div>`
    : more
      ? `<button class="mail-more" data-key="end" ${on('mail:more')}>${loading ? 'Loading…' : 'Load More'}</button>`
      : !items.length && !loading
        ? `<p class="empty" data-key="end">${find ? 'Nothing found' : 'No messages'}</p>`
        : '';
  return `<header class="bar"><div class="title"><b>${esc(name)}</b><small>${about}</small></div><span class="grow"></span>${toolGroup([{ action: 'mail:compose', label: 'New message', icon: 'compose' }])}</header><form class="search-field" data-form="mail-find">${symbol('search', 2)}<input type="search" id="mail-find" value="${esc(search)}" placeholder="Search" aria-label="Search in this mailbox" autocomplete="off" maxlength="200"></form><div class="column-list" data-scroll="middle">${items.map(row).join('')}${end}</div>`;
}

const textWithLinks = (text) =>
  splitLinks(text)
    .map((piece) =>
      piece.link
        ? `<button class="link" ${on('mail:link', piece.link)}>${esc(piece.text)}</button>`
        : esc(piece.text),
    )
    .join('');

function notes({ html }, { formatted, pictures, made }) {
  if (!html) return '';
  const show = formatted ? 'Show as Text' : 'Show Formatted';
  const load =
    formatted && made.remote && !pictures
      ? `<button class="text-button" ${on('mail:pictures')} title="The sender can see then that you read this message, and from where.">Load Pictures</button>`
      : '';
  const text =
    load !== ''
      ? 'Pictures from the internet are not loaded, because they tell the sender that you read this.'
      : formatted
        ? 'This is how the sender made the message.'
        : 'Only the text of this message is shown.';
  return `<div class="mail-note"><p>${text}</p>${load}<button class="text-button" ${on('mail:format')}>${show}</button></div>`;
}

const fileButton = ({ part, name, size, busy }) =>
  `<button class="mail-file" ${on('mail:save', part)} ${busy ? 'disabled' : ''} title="Save in ${esc(placeName(placeOfKind('mail')))}">${symbol('attach')}<span>${esc(name)}</span><small>${busy ? 'Saving…' : formatBytes(size)}</small>${symbol('downloads', 2)}</button>`;

function letterBody() {
  const { letter, view, letterProblem, uid } = state;
  if (letterProblem)
    return `<div class="mail-note problem"><p>${esc(letterProblem)}</p><button class="text-button" ${on('mail:open', uid)}>Try Again</button></div>`;
  if (!letter) return `<p class="empty">${uid == null ? 'No message selected' : 'Loading…'}</p>`;
  const { from, to, cc, subject, time, text } = letter;
  const people = (label, list) =>
    list.length
      ? `<small dir="auto" title="${esc(list.map(({ address }) => address).join(', '))}">${label}: ${esc(list.map(nameOf).join(', '))}</small>`
      : '';
  // Pictures that the formatted letter shows are no files for the reader.
  const files = letter.files.filter(({ id }) => !(id && view.made?.wanted.includes(id)));
  const name = nameOf(from);
  const address = from.name && from.address ? `<small>${esc(from.address)}</small>` : '';
  return `<article class="letter ${view.formatted ? 'formatted' : ''}"><header data-from="${esc(JSON.stringify(from))}">${avatar(esc(initialsOf(name)), hueOf(from.address || name))}<div><b dir="auto">${esc(name)} ${address}</b><span dir="auto">${esc(subject || 'No subject')}</span>${people('To', to)}${people('Cc', cc)}</div><time title="${esc(longTime(time))}">${shortTime(time)}</time></header>${state.invite ? inviteCard(state.invite) : ''}${notes(letter, view)}${files.length ? `<div class="mail-files">${files.map(fileButton).join('')}</div>` : ''}${view.formatted ? '<div class="letter-frame"></div>' : `<p dir="auto">${textWithLinks(text)}</p>`}</article>`;
}

function letterTools() {
  const { letter, uid } = state;
  const one = rowOf(uid);
  if (!letter || !one) return '';
  const role = roleHere();
  const back = ['archive', 'junk', 'trash'].includes(role);
  return (
    toolGroup([
      back
        ? { action: 'mail:move', value: 'inbox', label: 'Move to Inbox', icon: 'inbox' }
        : { action: 'mail:move', value: 'archive', label: 'Archive', icon: 'archive' },
      {
        action: 'mail:move',
        value: 'trash',
        label: role === 'trash' ? 'Delete forever' : 'Move to Trash',
        icon: 'trash',
      },
      {
        action: 'mail:flag',
        label: 'Flag',
        icon: 'flag',
        pressed: Boolean(one.flagged),
      },
    ]) +
    toolGroup([
      { action: 'mail:reply', label: 'Reply', icon: 'reply' },
      { action: 'mail:reply-all', label: 'Reply all', icon: 'replyAll' },
      { action: 'mail:forward', label: 'Forward', icon: 'passOn' },
    ])
  );
}

const welcome = () =>
  `<div class="mail-welcome">${symbol('inbox', 1.4)}<h2>${state.problem ? 'Mail did not start' : 'Add your mail account'}</h2><p>${state.problem ? esc(state.problem) : 'Mail works with every provider that offers IMAP. Calendar and Contacts can use the same account. Your password stays on this computer.'}</p><button class="text-button" ${state.problem ? on('mail:start') : on('accounts:add')}>${state.problem ? 'Try Again' : 'Add Account…'}</button></div>`;

function render() {
  starting ??= loadAccounts();
  queueMicrotask(placeFrame);
  const className = 'mail three-columns';
  if (!state.accounts || !accounts().length) {
    const waits = !state.accounts && !state.problem;
    return {
      className,
      sidebar: sidebarNav(''),
      middle: '',
      heading: '',
      body: waits ? '<p class="empty">Loading…</p>' : welcome(),
    };
  }
  const writes = isComposing();
  return {
    className,
    page: writes ? composePage() : 'letters',
    sidebar: sidebarNav(accounts().map(accountGroup).join('')),
    middle: middle(),
    heading: writes ? `<div class="title"><b>${composeTitle()}</b></div>` : '',
    tools: writes ? composeTools() : letterTools(),
    body: writes ? renderCompose() : letterBody(),
  };
}

/* ---------- Menus ---------- */

function messageItems(one, keys = true) {
  const role = roleHere();
  const options = (more) => ({ ...more, disabled: !one, ...(keys ? {} : { keys: '' }) });
  const uid = one?.uid ?? '';
  const move = (label, to, icon, shortcut) =>
    role === to
      ? ''
      : item(label, 'mail:move-one', `${to} ${uid}`, options({ icon, keys: shortcut }));
  return (
    item(
      one?.flagged ? 'Unflag' : 'Flag',
      'mail:flag',
      uid,
      options({ keys: '⇧⌘L', icon: 'flag' }),
    ) +
    item(
      one?.read ? 'Mark as Unread' : 'Mark as Read',
      'mail:unread',
      uid,
      options({ keys: '⇧⌘U', icon: 'inbox' }),
    ) +
    line +
    move('Archive', 'archive', 'archive', '⌃⌘A') +
    move('Move to Junk', 'junk', 'close', '⇧⌘J') +
    (role === 'inbox' ? '' : move('Move to Inbox', 'inbox', 'inbox', '')) +
    item(
      role === 'trash' ? 'Delete Forever…' : 'Move to Trash',
      'mail:move-one',
      `trash ${uid}`,
      options({ icon: 'trash', keys: '⌘⌫' }),
    )
  );
}

function menus() {
  const writes = isComposing();
  const none = !accounts().length;
  const disabled = !state.letter;
  const account = state.place?.account ?? accounts()[0]?.id;
  const boxes = boxesOf(account).slice(0, 9);
  return {
    app:
      item('Add Account…', 'accounts:add', '', { icon: 'plus' }) +
      submenu(
        'Remove Account',
        accounts()
          .map(({ id }) => item(`${esc(id)}…`, 'accounts:remove-ask', id))
          .join(''),
        { disabled: none },
      ),
    File:
      item('New Message', 'mail:compose', '', { keys: '⌘N', icon: 'compose', disabled: none }) +
      item('Save as Draft', 'mail:save-draft', '', { keys: '⌘S', disabled: !writes }) +
      item('Attach File…', 'mail:attach', '', { keys: '⇧⌘A', icon: 'attach', disabled: !writes }) +
      line +
      item('Print…', 'mail:print', '', { keys: '⌘P', icon: 'printer', disabled }),
    Edit: item('Find…', 'mail:find', '', { keys: '⌥⌘F', icon: 'search', disabled: none }),
    View: item('Show Messages Formatted', 'mail:always', '', { checked: prefs.mailFormatted }),
    afterView: {
      Mailbox:
        boxes
          .map((box, i) =>
            item(
              esc(boxName(box)),
              'mail:box',
              placeValue({ account, box: box.name, flagged: false }),
              {
                keys: `⌘${i + 1}`,
                checked: isShown(account, box.name),
              },
            ),
          )
          .join('') +
        line +
        item('Get New Mail', 'mail:refresh', '', { keys: '⇧⌘N', icon: 'reload', disabled: none }),
      Message:
        item('Send', 'mail:send', '', { keys: '⇧⌘D', icon: 'send', disabled: !writes }) +
        line +
        item('Reply', 'mail:reply', '', { keys: '⌘R', icon: 'reply', disabled }) +
        item('Reply All', 'mail:reply-all', '', { keys: '⇧⌘R', icon: 'replyAll', disabled }) +
        item('Forward', 'mail:forward', '', { keys: '⇧⌘F', icon: 'passOn', disabled }) +
        line +
        messageItems(writes ? undefined : rowOf(state.uid)),
    },
  };
}

/* ---------- Start ---------- */

const uidOf = (value) => (value ? Number(value) : state.uid);

export const mail = {
  render,
  menus,
  init() {
    initMailPeople();
    initInviteCard(() => state.invite, draw);
    initOnlineAccounts();
    onAccounts(async (added) => {
      knowAccounts({ again: true });
      // Mail was not needed yet, and asks when it is.
      if (!state.accounts && !starting) return;
      if (added) delete state.boxes[added];
      if (added && state.place?.account === added) state.place = null;
      closeLetter();
      Object.assign(state, { items: [], count: 0, more: false, problem: '' });
      await loadAccounts();
      const inbox = added && boxFor(added, 'inbox');
      if (inbox && state.place?.account !== added) show({ account: added, box: inbox.name });
    });
    initMailCompose(accounts, (account, role) => {
      const box = boxFor(account, role);
      // The first draft or the first sent letter makes its mailbox.
      if (!box) return loadBoxes(account);
      if (isShown(account, box.name)) reload({ keepOlder: true });
    });
    registerActions({
      'mail:print': () =>
        state.letter && printText('mail', state.letter.subject || 'Letter', printed(state.letter)),
      'mail:start': () => {
        state.problem = '';
        starting = loadAccounts();
      },
      'mail:open': (uid) => open(Number(uid)),
      'mail:box': (value) => show(JSON.parse(value)),
      'mail:reload': () => (state.place ? reload() : loadAccounts()),
      'mail:refresh': () => {
        accounts().forEach(({ id }) => loadBoxes(id));
        reload({ keepOlder: true });
      },
      'mail:more': loadMore,
      'mail:find': () => $('#mail-find')?.focus(),
      'mail:compose': () => write(),
      'mail:with-files': (list) => composeWith(JSON.parse(list)),
      'mail:write-to': (address) => composeTo(`mailto:${encodeURIComponent(address)}`),
      'mail:write-text': (text) => composeTo(`mailto:?body=${encodeURIComponent(text)}`),
      'mail:reply': () => answer(false),
      'mail:reply-all': () => answer(true),
      'mail:forward': () => {
        const { box, uid } = here();
        if (state.letter) compose(state.place.account, forwardOf(state.letter, { box, uid }));
      },
      'mail:move': (role) => moveTo(role),
      'mail:move-one': (value) => {
        const [role, uid] = value.split(' ');
        moveTo(role, uidOf(uid));
      },
      'mail:erase': (uid) => {
        closeLayer();
        takeAway(Number(uid), (place) => ask('erase', place));
      },
      'mail:flag': (value) => mark('flagged', !rowOf(uidOf(value))?.flagged, uidOf(value)),
      'mail:unread': (value) => mark('read', !rowOf(uidOf(value))?.read, uidOf(value)),
      'mail:save': saveFile,
      'mail:format': () => format(!state.view.formatted),
      'mail:pictures': () => format(true, true),
      'mail:always': () => setPref('mailFormatted', !prefs.mailFormatted),
      // Here the address itself is there to read, unless some of its letters only look alike.
      'mail:link': (link, { textContent }) =>
        /^http/.test(link) && [textContent, `${textContent}/`].includes(link)
          ? runAction('mail:go', link)
          : askLink(link),
    });
    addContextMenu('.mail-row', ({ dataset }) => {
      const one = rowOf(Number(dataset.value));
      return one && messageItems(one, false);
    });
    // The number in the dock is there before Mail was opened.
    if (system) starting = loadAccounts();
    onSystem('mail', onNews);
    onSystem('link', (number) => {
      if ($('.letter-frame')) askLink(state.view.made?.links[number]);
    });
    window.addEventListener('blur', onBlur);
    document.addEventListener(
      'scroll',
      ({ target }) => {
        if (!target.matches?.('.mail .column-list')) return;
        if (target.scrollHeight - target.scrollTop - target.clientHeight < 300) loadMore();
      },
      true,
    );
    document.addEventListener('submit', ({ target }) => {
      if (target.dataset.form === 'mail-find') findText();
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'mail-find') return;
      state.search = target.value;
      if (!target.value) findText();
    });
  },
};
