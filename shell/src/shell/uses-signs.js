/** Signs in the menu bar: who uses the camera or the microphone, and that this screen is shared. */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, installed, onSystem, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { usesText } from '../data/permissions.js';
import { groupName } from '../data/activity.js';

const picture = (path) =>
  `<svg class="symbol" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`;
const film = picture('M3.5 7h11v10h-11zM14.5 11l6-3.5v9l-6-3.5');
const mic = picture(
  'M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3ZM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21',
);

let uses = { camera: [], microphone: [] };

const textOf = (what) => usesText(uses[what].map(groupName), what);
/** One line about both, or an empty string. */
export const nowUsed = () => [textOf('camera'), textOf('microphone')].filter(Boolean).join('. ');

function draw() {
  for (const what of ['camera', 'microphone']) {
    const sign = $(`#menu-${what}`);
    const text = textOf(what);
    sign.hidden = !text;
    sign.title = text;
    sign.setAttribute('aria-label', text);
  }
}

function drawScreen({ on: isOn, viewers }) {
  const sign = $('#menu-remote');
  sign.hidden = !isOn;
  sign.innerHTML = `${symbol('desktop', 2)}<span>${viewers ? 'Others can see your screen' : 'Screen shared'}</span>`;
  sign.classList.toggle('seen', viewers > 0);
}

export function initUsesSigns() {
  if (!system) return;
  $('#menu-sharing').insertAdjacentHTML(
    'beforebegin',
    `<button id="menu-remote" ${on('settings:open', 'sharing')} title="${esc('Sharing')}" hidden></button><button id="menu-camera" ${on('uses:show')} hidden>${film}</button><button id="menu-microphone" ${on('uses:show')} hidden>${mic}</button>`,
  );
  registerActions({ 'uses:show': () => runAction('settings:open', 'privacy') });
  onSystem('uses', (now) => {
    uses = now;
    draw();
  });
  onSystem('remote', drawScreen);
  call('uses.now').then(
    (now) => {
      if (!now?.camera) return;
      uses = now;
      draw();
    },
    () => {},
  );
  // It goes on after signing in when it was on.
  if (installed) call('remote.begin').then(drawScreen, () => {});
}
