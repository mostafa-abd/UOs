/**
 * Messages has no service of its own. It opens the ones that people already use, each in a window
 * of its own, and says where the messages go. Nothing here pretends to send anything.
 */
import { registerActions, runAction } from '../core/actions.js';
import { on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { system } from '../core/system.js';
import { appIcon } from '../art/icons.js';
import { iconFor } from '../data/apps.js';
import { findApp } from '../data/catalog.js';
import { messengers } from '../data/messengers.js';
import { accept, realStores } from '../data/live-apps.js';
import { linkFor } from '../data/phone.js';
import { installApp } from '../data/real-apps.js';
import { item } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { phones, reveal } from './phone-state.js';
import { writeTo } from './phone-talk.js';
import { sidebarNav } from './ui.js';

let selected = messengers[0].id;
const current = () => messengers.find(({ id }) => id === selected);
const isUsed = ({ id }) => Boolean(system) && prefs.installed.includes(id);
/** The test app keeps every page out, so only a browser and the system itself can open one. */
const canOpen = Boolean(system) || !globalThis.host;

/** The Store knows all of them too, so each has its own icon there, in the dock and here. */
realStores?.then(({ webCatalog }) => webCatalog.forEach(accept));
const icon = ({ id, color }) => (system && findApp(id) ? iconFor(id) : appIcon('messages', color));

const row = (service) =>
  `<button class="messenger" ${on('messages:choose', service.id)} ${service.id === selected ? 'aria-current="page"' : ''}>${icon(service)}<span><b>${service.name}</b><small>${service.about}</small></span></button>`;

function list() {
  const used = messengers.filter(isUsed);
  const others = messengers.filter((service) => !isUsed(service));
  return (
    (used.length ? `<h3>Yours</h3>${used.map(row).join('')}` : '') +
    (others.length
      ? `<h3>${used.length ? 'More' : 'Services'}</h3>${others.map(row).join('')}`
      : '')
  );
}

function render() {
  const service = current();
  const used = isUsed(service);
  return {
    className: 'messages',
    sidebar: sidebarNav(list()),
    heading: `<h1>${service.name}</h1>`,
    body: `<div class="messenger-page">${icon(service)}<h2>${service.name}</h2><p>${service.start}</p><button class="text-button primary" ${canOpen ? on('messages:start', service.id) : 'disabled'}>Open ${service.name}</button>${used ? `<button class="link" ${on('uninstall:ask', service.id)}>Remove from this computer…</button>` : ''}<small>${canOpen ? `It opens in a window of its own, from ${new URL(service.page).hostname}. New messages only arrive while that window is open.` : 'Pages of others only open on Universal OS itself.'}</small></div>`,
  };
}

async function start(id) {
  const service = messengers.find((other) => other.id === id);
  if (!system) return void open(service.page, '_blank', 'noopener');
  try {
    if (!isUsed(service)) {
      await realStores;
      await installApp(id);
    }
    runAction('app:open', id);
  } catch ({ message }) {
    notify('messages', `${service.name} did not open`, message);
  }
  renderWindow('messages');
}

const menus = () => ({
  File: item(`Open ${current().name}`, 'messages:start', selected, {
    keys: '⌘O',
    disabled: !canOpen,
  }),
  afterView: {
    Service: messengers
      .map(({ id, name }, i) =>
        item(name, 'messages:choose', id, { keys: `⌘${i + 1}`, checked: id === selected }),
      )
      .join(''),
  },
});

export const messages = {
  render,
  menus,
  init: () =>
    registerActions({
      'messages:choose': (id) => {
        selected = id;
        renderWindow('messages');
      },
      'messages:start': start,
      /** A new text message with these words. The person chooses who gets it, and sends it. */
      'messages:new-sms'(text) {
        const phone = phones().find((one) => linkFor(one, 'messages'));
        if (!phone) return notify('messages', 'No phone can send it now', 'Link a phone in Phone.');
        reveal('device', phone.id, 'messages');
        writeTo(null, text);
      },
    }),
};
