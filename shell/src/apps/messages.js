/**
 * Messages is the one place for conversations. The text messages of a linked phone are real
 * conversations here, see texts.js. WhatsApp, Telegram and the others stay the official pages of
 * these services: Messages opens them beside its list, says who wrote when the page tells that to
 * the system, and never looks into a page.
 */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { system } from '../core/system.js';
import { appIcon, symbol } from '../art/icons.js';
import { isAppLocked, onAppLocksChange } from '../data/app-locks.js';
import { iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { forgetService, isService, lastOf, newIn, onServiceNews } from '../data/chats.js';
import { messengers } from '../data/messengers.js';
import { accept, realStores } from '../data/live-apps.js';
import { shortTime, unreadTexts } from '../data/phone.js';
import { installApp } from '../data/real-apps.js';
import { setBadge } from '../shell/dock.js';
import { item, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { onRealWindows } from '../shell/real-windows.js';
import { onWindowsChange, openWindow, renderWindow, windows } from '../shell/windows.js';
import {
  initBeside,
  isBeside,
  leaveService,
  openService,
  serviceWindow,
  wakeService,
} from './messages-beside.js';
import { app as phoneApp, button, emptyPage, reveal } from './phone-state.js';
import { wakePhones } from './phone.js';
import { group, switchRow, toggle } from './settings-rows.js';
import {
  initTexts,
  isTextOpen,
  leaveTexts,
  loadTexts,
  newText,
  textBody,
  textNumber,
  textPhone,
  textPhones,
  textRows,
  textTitle,
  whyNoTexts,
} from './texts.js';
import { sidebarNav, toolGroup } from './ui.js';

const APP = 'messages';
/** The service on the page, while no conversation of the phone is there. */
let selected = '';
let wanted = '';
let showsMore = false;
/** Whether the phone was asked since the window opened. */
let isAwake = false;

const draw = () => renderWindow(APP);
const serviceOf = (id) => messengers.find((service) => service.id === id);
const isUsed = ({ id }) => Boolean(system) && prefs.installed.includes(id);
/** The test app keeps every page out, so only a browser and the system itself can open one. */
const canOpen = Boolean(system) || !globalThis.host;

/** The Store knows all of them too, so each has its own icon there, in the dock and here. */
realStores?.then(({ webCatalog }) => webCatalog.forEach(accept));
const icon = ({ id, color }) => (system && findApp(id) ? iconFor(id) : appIcon('messages', color));

/* ---------- The list ---------- */

/** New messages of a service: a number, true for some, and 0 for none. */
const newOf = (id) => newIn(serviceWindow(id)?.title);

/** The last words that a service told the system, or how it is. */
function wordsOf(service) {
  if (!isUsed(service)) return { text: service.about };
  if (isAppLocked(service.id)) return { text: 'Locked' };
  const last = lastOf(service.id);
  if (last)
    return {
      text: [last.title, last.text].filter(Boolean).join(': '),
      time: last.time,
      isOwn: true,
    };
  return { text: serviceWindow(service.id) ? 'Open' : 'Closed, receives no messages' };
}

function serviceRow(service) {
  const { text, time, isOwn } = wordsOf(service);
  const count = isUsed(service) && !isAppLocked(service.id) ? newOf(service.id) : 0;
  const badge = count ? `<em>${count === true ? '' : count > 999 ? '999+' : count}</em>` : '';
  return `<button class="thread-row messenger" data-key="${service.id}" ${on(isUsed(service) ? 'messages:start' : 'messages:choose', service.id)} ${service.id === selected ? 'aria-current="page"' : ''}>${icon(service)}<span><b>${service.name}</b><time>${time ? shortTime(time) : ''}</time><small ${isOwn ? 'dir="auto"' : ''}>${esc(text)}</small></span>${badge}</button>`;
}

const heading = (key, words) => `<h3 data-key="${key}">${words}</h3>`;

function phoneHeading() {
  const all = textPhones();
  if (all.length < 2) return heading('texts', 'Text Messages');
  const now = textPhone();
  return `<label class="select texts-phone" data-key="phones"><select data-texts-phone aria-label="Phone">${all.map(({ id, name }) => `<option value="${esc(id)}" ${id === now.id ? 'selected' : ''}>${esc(name)}</option>`).join('')}</select>${symbol('select', 2.2)}</label>`;
}

function list() {
  const words = wanted.trim().toLowerCase();
  const fits = ({ name }) => !words || name.toLowerCase().includes(words);
  const used = messengers.filter((service) => isUsed(service) && fits(service));
  const others = messengers.filter((service) => !isUsed(service) && fits(service));
  const texts = textRows(wanted);
  const none = whyNoTexts();
  const all = showsMore || words || !(used.length || texts.length);
  const parts = [
    used.length ? heading('used', 'Services') + used.map(serviceRow).join('') : '',
    texts.length || (textPhone() && !words) ? phoneHeading() + texts.join('') : '',
    !texts.length && textPhone() && !words && none
      ? `<p class="empty" data-key="none">${none[0]}</p>`
      : '',
    all || !others.length
      ? ''
      : `<button class="messages-more" data-key="more" ${on('messages:more')}>${symbol('plus')}<span>More Services</span></button>`,
    all && others.length
      ? heading('others', 'More Services') + others.map(serviceRow).join('')
      : '',
  ];
  if (words && !parts.some(Boolean))
    parts.push('<p class="empty" data-key="none">Nothing found</p>');
  if (words && textPhone())
    parts.push(
      '<p class="messages-hint" data-key="hint">Older messages are found after you have opened their conversation once.</p>',
    );
  return parts.join('');
}

const sidebar = () =>
  `<label class="search-field">${symbol('search', 2)}<input type="search" id="messages-find" value="${esc(wanted)}" placeholder="Search" aria-label="Search messages" autocomplete="off" spellcheck="false" maxlength="200"></label>${sidebarNav(list())}`;

/** The service covers its page, so the most needed choice is below the list meanwhile. */
const besideFoot = ({ id, name }) =>
  `<div class="beside-foot">${group(
    switchRow(
      `Keep ${name} awake`,
      prefs.messagesAwake.includes(id),
      on('messages:awake', id),
      prefs.messagesAwake.includes(id)
        ? 'It also receives messages when Messages is closed, and uses memory for this.'
        : 'It closes with Messages, and receives no messages then.',
    ),
  )}</div>`;

/* ---------- The page ---------- */

function servicePage(service) {
  const used = isUsed(service);
  const isLocked = used && isAppLocked(service.id);
  const host = new URL(service.page).hostname;
  const note = canOpen
    ? `This is the page of ${service.name} itself, from ${host}. Messages does not read it.`
    : 'External pages only open on Universal OS.';
  const rows = used
    ? `<div class="messenger-choices">${group(
        switchRow(
          'Keep awake',
          prefs.messagesAwake.includes(service.id),
          on('messages:awake', service.id),
          'It stays open in the background, also after signing in, and notifies you about new messages. It uses memory all the time, and the browser does not sleep either. Otherwise it closes with Messages, uses no memory, and receives no new messages.',
        ),
        toggle(
          'messagesBeside',
          'Open beside the list',
          'For all services. Otherwise each one opens in a window of its own.',
        ),
      )}</div>`
    : '';
  return `<div class="messenger-page">${icon(service)}<h2>${service.name}</h2><p>${isLocked ? 'This app is locked.' : service.start}</p><button class="text-button primary" ${canOpen ? on('messages:start', service.id) : 'disabled'}>Open ${service.name}</button>${rows}${used ? `<button class="link" ${on('uninstall:ask', service.id)}>Remove from this computer…</button>` : ''}<small>${note}</small></div>`;
}

function welcome() {
  const none = whyNoTexts();
  if (none) return emptyPage('bubble', ...none);
  return emptyPage(
    'bubble',
    'Choose a conversation',
    'Or write to a new person.',
    button('texts:new', '', 'New Message'),
  );
}

function render() {
  if (!isAwake) {
    isAwake = true;
    wakePhones().then(loadTexts);
  }
  const service = serviceOf(selected);
  const number = isTextOpen() && textNumber();
  const title = isTextOpen() ? textTitle() : (service?.name ?? 'Messages');
  return {
    className: isBeside() ? 'messages beside' : 'messages',
    page: selected || (isTextOpen() ? 'texts' : 'welcome'),
    sidebarTools: toolGroup([
      { action: 'texts:new', label: 'New message', icon: 'compose', disabled: !textPhone() },
    ]),
    sidebar: sidebar() + (isBeside() && service ? besideFoot(service) : ''),
    heading: `<div class="title"><b dir="auto" data-ours>${esc(title)}</b></div>`,
    tools: number
      ? toolGroup([{ action: 'messages:call', value: number, label: 'Call', icon: 'call' }])
      : '',
    body: isTextOpen() ? textBody() : service ? servicePage(service) : welcome(),
  };
}

/* ---------- What is done ---------- */

/** A conversation of the phone takes the page. */
function leaveServices() {
  selected = '';
  leaveService();
}

function choose(id) {
  if (!isService(id)) return;
  leaveService();
  leaveTexts();
  selected = id;
  openWindow(APP);
  draw();
}

async function start(id = selected || messengers[0].id) {
  const service = serviceOf(id);
  if (!service) return;
  if (!system) return void open(service.page, '_blank', 'noopener');
  leaveTexts();
  selected = id;
  try {
    if (!isUsed(service)) {
      await realStores;
      await installApp(id);
    }
    await openService(id);
    // It is read there now.
    forgetService(id);
  } catch ({ message }) {
    notify(APP, `${service.name} did not open`, message);
  }
  draw();
}

function toggleAwake(id) {
  const isOn = !prefs.messagesAwake.includes(id);
  const others = prefs.messagesAwake.filter((other) => other !== id);
  setPref('messagesAwake', isOn ? [...others, id] : others);
  if (isOn) wakeService(id);
  draw();
}

const menus = () => ({
  File:
    item('New Message', 'texts:new', '', { keys: '⌘N', icon: 'compose', disabled: !textPhone() }) +
    item(
      selected ? `Open ${serviceOf(selected).name}` : 'Open the Service',
      'messages:start',
      selected,
      { keys: '⌘O', disabled: !canOpen || !selected },
    ),
  Edit: item('Find…', 'messages:find', '', { keys: '⌘F', icon: 'search' }),
  View: item('Open Services Beside the List', 'pref:toggle', 'messagesBeside', {
    checked: prefs.messagesBeside,
  }),
  afterView: {
    Service:
      messengers
        .map(({ id, name }, i) =>
          item(name, 'messages:choose', id, { keys: `⌘${i + 1}`, checked: id === selected }),
        )
        .join('') +
      line +
      item('Phone & Devices…', 'window:open', 'phone', { icon: 'phone' }),
  },
});

/* ---------- News ---------- */

/** The number in the dock: conversations of the phone and messages of the services. */
let shownTitles = '';
function count() {
  const titles = messengers
    .filter(({ id }) => prefs.installed.includes(id) && !isAppLocked(id))
    .map(({ id }) => Number(newOf(id)));
  const texts = phoneApp.data ? unreadTexts(phoneApp.data) : 0;
  setBadge(
    APP,
    titles.reduce((sum, one) => sum + one, texts),
  );
  const now = `${titles} ${messengers.map(({ id }) => (serviceWindow(id) ? 1 : 0))}`;
  if (now === shownTitles) return;
  shownTitles = now;
  if (windows.has(APP)) draw();
}

export const messages = {
  render,
  menus,
  init() {
    initTexts({ onShow: leaveServices, onPhone: count });
    initBeside();
    registerActions({
      'messages:choose': choose,
      'messages:start': start,
      'messages:awake': toggleAwake,
      'messages:more'() {
        showsMore = true;
        draw();
      },
      'messages:find': () => $('#messages-find')?.focus(),
      'messages:phone': () => reveal('add'),
      'messages:call': (number) =>
        runAction('phone:number', `tel:${number}`).catch(({ message }) =>
          notify(APP, 'No phone can make calls now', message),
        ),
      /**
       * For the Share menu and other apps: a new text message with these words. The person chooses
       * who gets it, and nothing is sent before that. `value` is the text.
       */
      'messages:new-sms': (text = '') => newText({ text }),
      /**
       * For the Share menu and other apps: opens a service, and installs its page first when it is
       * new here. `value` is its id in data/messengers.js, such as "wa".
       */
      'messages:open-service'(id) {
        openWindow(APP);
        return start(id);
      },
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'messages-find') return;
      wanted = target.value;
      draw();
    });
    document.addEventListener('change', ({ target }) => {
      if ('textsPhone' in target.dataset) runAction('texts:phone', target.value);
    });
    onWindowsChange(() => {
      if (windows.has(APP)) return;
      isAwake = showsMore = false;
      wanted = '';
    });
    onServiceNews(() => windows.has(APP) && draw());
    onRealWindows(count);
    onAppLocksChange(count);
    onPrefChange((key) => {
      if (!['installed', 'messagesAwake', 'messagesBeside'].includes(key)) return;
      count();
      if (windows.has(APP)) draw();
    });
  },
};
