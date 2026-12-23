import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { iconFor } from '../data/apps.js';
import { symbol } from '../art/icons.js';
import { togglePopover } from './overlays.js';
import { frontApp } from './real-windows.js';
import { calendarWidget, remindersWidget, weatherWidget } from './widgets.js';

const history = [
  {
    id: 1,
    app: 'settings',
    title: 'Welcome',
    text: system
      ? 'This is an early test version. What does not work yet says so.'
      : 'This is an early prototype of the Universal OS shell.',
  },
];
let nextId = 2;

const card = (item, banner) =>
  `<article class="notification glass thick ${banner ? 'banner' : ''}" data-notification="${item.id}">${iconFor(item.app)}<div><b>${esc(item.title)}</b><p>${esc(item.text)}</p></div><button class="dismiss" ${on('notification:dismiss', item.id)} aria-label="Dismiss">${symbol('close', 2.4)}</button></article>`;

/** Shows a banner and keeps the message in Notification Center. */
export function notify(app, title, text) {
  const item = { id: nextId++, app, title, text };
  history.unshift(item);
  history.length = Math.min(history.length, 6);
  if (!$('#notification-center').hidden) return render();
  if (prefs.focus) return;
  // Windows of real apps are above the page, so the system shows the banner then.
  if (frontApp()) return void call('session.tell', title, text).catch(() => {});
  const banners = $('#banners');
  banners.innerHTML = card(item, true);
  setTimeout(() => $(`#banners [data-notification="${item.id}"]`)?.classList.add('leaving'), 4200);
  setTimeout(() => $(`#banners [data-notification="${item.id}"]`)?.remove(), 4600);
}

function render() {
  $('#notification-center').innerHTML = `${
    history.length
      ? `<header><h2>Notification Center</h2><button ${on('notification:clear')} aria-label="Clear all">${symbol('close', 2.4)}</button></header>${history.map((item) => card(item)).join('')}`
      : '<header><h2>No Notifications</h2></header>'
  }<div class="widgets">${weatherWidget(true)}${calendarWidget()}${remindersWidget(false)}</div>`;
}

export const initNotifications = () =>
  registerActions({
    'notification-center': (_, element) => {
      $('#banners').innerHTML = '';
      if (togglePopover('#notification-center', element)) render();
    },
    'notification:dismiss': (id) => {
      const index = history.findIndex((item) => item.id === Number(id));
      if (index >= 0) history.splice(index, 1);
      $(`#banners [data-notification="${id}"]`)?.remove();
      if (!$('#notification-center').hidden) render();
    },
    'notification:clear': () => {
      history.length = 0;
      render();
    },
  });
