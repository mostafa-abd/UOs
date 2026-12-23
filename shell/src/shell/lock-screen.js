import { registerActions } from '../core/actions.js';
import { $, esc } from '../core/dom.js';
import { reducedMotion } from '../core/prefs.js';
import { call, installed, system } from '../core/system.js';
import { avatar } from '../art/icons.js';
import { initialsOf, knownAccount, loadAccount } from './account.js';
import { closeLayer, closePopovers } from './overlays.js';

let timer;
const isLocked = () => document.body.classList.contains('locked');

/** Without a password this is only a cover, and it says so. */
const cover = (picture, name, text) =>
  `<button data-action="unlock" data-value="">${avatar(picture, 140)}<b>${name}</b><small>${text}</small></button>`;
const openCover = () =>
  system
    ? cover('U', 'This computer has no password', 'Anyone can open it. Click or press Enter.')
    : cover('DU', 'Demo User', 'Click or press Enter to unlock');

/** Only in an installed system. The keeper checks the password, the page never knows it. */
function passwordForm() {
  const name = knownAccount()?.name ?? 'Universal OS';
  return `<form data-form="unlock">${avatar(esc(initialsOf(name)), 140)}<b>${esc(name)}</b><input id="unlock-password" type="password" placeholder="Enter Password" aria-label="Password" autocomplete="off" spellcheck="false" maxlength="128"><small role="alert"></small></form>`;
}

function drawTime() {
  const now = new Date();
  $('#lock time').textContent = now
    .toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' })
    .replace(/ [AP]M/, '');
  const time = $('#lock time');
  time.dataset.text = time.textContent;
  $('#lock .date').textContent = now
    .toLocaleDateString('en-US', {
      weekday: 'short',
      month: 'short',
      day: 'numeric',
    })
    .replace(',', '');
}

function draw(way) {
  $('#lock').innerHTML = `<p class="date"></p><time></time>${way}`;
  drawTime();
  $('#lock :is(button, input)').focus();
}

export function lock() {
  if (isLocked()) return;
  closePopovers();
  closeLayer();
  document.body.classList.add('locked');
  $('#lock').hidden = false;
  draw(installed ? passwordForm() : openCover());
  clearInterval(timer);
  timer = setInterval(drawTime, 5000);
  if (!installed) return;
  call('session.lock').catch(({ message }) =>
    // Better an honest cover than a lock that nobody can open.
    draw(cover('U', 'The screen could not be locked', `${esc(message)}. Click to go back.`)),
  );
  // The name is not known yet when the system starts with this screen.
  if (!knownAccount())
    loadAccount().then((account) => {
      if (account && isLocked() && $('#unlock-password')) draw(passwordForm());
    });
}

function unlock() {
  const screen = $('#lock');
  clearInterval(timer);
  document.body.classList.remove('locked');
  if (reducedMotion()) return (screen.hidden = true);
  screen
    .animate([{ opacity: 1 }, { opacity: 0, transform: 'scale(1.04)' }], {
      duration: 320,
      easing: 'ease-out',
    })
    .finished.finally(() => (screen.hidden = !isLocked()));
}

async function tryPassword(form) {
  const field = $('input', form);
  const answer = $('small', form);
  if (!field.value || field.disabled) return;
  field.disabled = true;
  answer.textContent = '';
  try {
    await call('account.unlock', field.value);
    unlock();
  } catch ({ message }) {
    answer.textContent = message;
    if (!reducedMotion())
      field.animate(
        [0, -9, 8, -6, 4, 0].map((x) => ({ transform: `translateX(${x}px)` })),
        { duration: 380 },
      );
  }
  field.value = '';
  field.disabled = false;
  field.focus();
}

const stop = (event) => {
  event.preventDefault();
  event.stopImmediatePropagation();
};

/** On a locked screen only plain typing does something, no shortcut of the browser or the shell. */
function guard(event) {
  if (!installed || !isLocked()) return;
  const { key, ctrlKey, altKey, metaKey } = event;
  const isShortcut = (ctrlKey || altKey || metaKey) && !event.getModifierState('AltGraph');
  if (isShortcut || /^(F\d+|Browser|Launch|ContextMenu)/.test(key)) return stop(event);
  const field = $('#unlock-password');
  if (field && document.activeElement !== field) field.focus();
}

export function initLockScreen() {
  registerActions({ lock, unlock });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'unlock') tryPassword(target);
  });
  addEventListener('keydown', guard, true);
  addEventListener('contextmenu', (event) => installed && isLocked() && stop(event), true);
  loadAccount();
}
