import { registerActions } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { reducedMotion } from '../core/prefs.js';
import { system } from '../core/system.js';
import { avatar } from '../art/icons.js';
import { closeLayer, closePopovers } from './overlays.js';

let timer;

/** Without a password this is only a cover, and it says so. */
const user = system
  ? `${avatar('U', 140)}<b>This computer has no password</b><small>Anyone can open it. Click or press Enter.</small>`
  : `${avatar('DU', 140)}<b>Demo User</b><small>Click or press Enter to unlock</small>`;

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

export function lock() {
  closePopovers();
  closeLayer();
  const screen = $('#lock');
  screen.innerHTML = `<p class="date"></p><time></time><button data-action="unlock" data-value="">${user}</button>`;
  screen.hidden = false;
  document.body.classList.add('locked');
  drawTime();
  timer = setInterval(drawTime, 5000);
  $('button', screen).focus();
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
    .finished.finally(() => (screen.hidden = true));
}

export const initLockScreen = () => registerActions({ lock, unlock });
