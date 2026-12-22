import { registerActions } from '../core/actions.js';
import { $, on } from '../core/dom.js';
import { reducedMotion } from '../core/prefs.js';
import { closeOverview } from './mission-control.js';
import { closeLayer, closePopovers, openLayer } from './overlays.js';

/** The app around the shell, when there is one. See desktop/preload.cjs. */
const { host } = globalThis;
const START = 'starting';
const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

let runLock = () => {};

/** A window in the background plays no animations, so the wait has a limit of its own. */
const fade = (screen, from, to, time) =>
  Promise.race([
    screen.animate([{ opacity: from }, { opacity: to }], time).finished.catch(() => {}),
    wait(time + 200),
  ]);

/** The black screen with the logo and a bar, then the lock screen. */
async function startUp() {
  const screen = $('#power');
  sessionStorage.removeItem(START);
  screen.innerHTML = `${$('#menu-bar .logo').outerHTML}<i></i>`;
  screen.hidden = false;
  await wait(reducedMotion() ? 300 : 1900);
  runLock();
  await fade(screen, 1, 0, 450);
  screen.hidden = true;
}

async function goDark() {
  closePopovers();
  closeLayer();
  closeOverview();
  const screen = $('#power');
  screen.innerHTML = '';
  screen.hidden = false;
  await fade(screen, 0, 1, 500);
}

function restart() {
  sessionStorage.setItem(START, 'yes');
  location.reload();
}

async function shutDown() {
  await goDark();
  if (host) return host.powerOff();
  // A web page cannot close itself, so it waits for a press like a computer that is off.
  await wait(400);
  $('#power').innerHTML = `<button ${on('power:start')}>Press to start</button>`;
  $('#power button').focus();
}

/** The screen goes black until a key or the pointer wakes it at the lock screen. */
async function sleep() {
  await goDark();
  runLock();
  const wake = async () => {
    for (const type of ['keydown', 'pointerdown', 'pointermove'])
      removeEventListener(type, wake, true);
    const screen = $('#power');
    await fade(screen, 1, 0, 300);
    screen.hidden = true;
  };
  // The hand is still on the mouse for a moment.
  await wait(600);
  for (const type of ['keydown', 'pointerdown', 'pointermove']) addEventListener(type, wake, true);
}

const ask = (title, text, label, action) =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${title}"><h2>${title}</h2><p>${text}</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on(action)}>${label}</button></div></div>`,
    { dim: true },
  );

export function initPower(lock) {
  runLock = lock;
  registerActions({
    'power:ask-restart': () =>
      ask('Restart Universal OS?', 'All windows will close.', 'Restart', 'power:restart'),
    'power:ask-off': () =>
      ask(
        'Shut down Universal OS?',
        'Only this prototype closes. Your computer stays on.',
        'Shut Down',
        'power:off',
      ),
    'power:sleep': sleep,
    'power:restart': async () => (await goDark(), restart()),
    'power:off': shutDown,
    'power:start': restart,
  });
  if (host || sessionStorage.getItem(START)) startUp();
}
