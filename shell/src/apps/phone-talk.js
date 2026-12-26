/** Phone: the notifications of the apps on a phone. Its text messages are in texts.js. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { isAppLocked } from '../data/app-locks.js';
import { ask } from '../data/phone-ask.js';
import { isApple, shortTime } from '../data/phone.js';
import { app, button, current, draw, emptyPage, fail } from './phone-state.js';

/** `drafts` is what is typed under each notification, until it is sent. */
const state = { drafts: {}, notices: null };

export async function loadNotices() {
  const device = current()?.wifi?.id;
  state.notices = device ? await ask('notices', { device }).catch(() => []) : [];
  draw();
}

export function heardNotices({ device }) {
  if (app.tab === 'notices' && current()?.wifi?.id === device) loadNotices();
}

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
  // What the app for messages on the phone reports is about texts, and those can be locked.
  const list = state.notices?.filter(({ texts }) => !texts || !isAppLocked('messages'));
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

/* ---------- Start ---------- */

export function initPhoneTalk() {
  registerActions({
    'phone:dismiss': (id) => noticeCall('It is still there', 'dismiss', { notice: id }),
    'phone:press'(value) {
      const [id, i] = JSON.parse(value);
      const action = state.notices.find((one) => one.id === id)?.actions[i];
      noticeCall('This did not work', 'press', { notice: id, action });
    },
  });
  document.addEventListener('input', ({ target }) => {
    if (target.dataset.draft) state.drafts[target.dataset.draft] = target.value;
  });
  // Return sends, and with Shift it starts a new line.
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    if (!event.target.matches?.('.window.phone textarea')) return;
    event.preventDefault();
    event.target.form.requestSubmit();
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form !== 'phone-reply') return;
    const text = $('textarea', target).value.trim();
    const { notice } = target.dataset;
    if (!text) return;
    delete state.drafts[`notice ${notice}`];
    $('textarea', target).value = '';
    noticeCall('The answer was not sent', 'reply', { notice, text });
  });
}
