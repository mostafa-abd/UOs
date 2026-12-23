import { registerActions } from '../core/actions.js';
import { $, $$, on } from '../core/dom.js';
import { system } from '../core/system.js';
import { appName, iconFor } from '../data/apps.js';
import { endApp, endsMore } from '../data/real-apps.js';
import { notify } from './notifications.js';
import { closeLayer, openLayer } from './overlays.js';
import { frontApp, onKeyFromSystem, onRealWindows, openApps } from './real-windows.js';
import { closeWindow, getActive, windows } from './windows.js';

let chosen = null;
const isReal = (id) => openApps().includes(id);
/** Programs that can hang come first. */
const running = () => [...new Set([...openApps(), ...windows.keys()])];

function rows() {
  const open = running();
  if (!open.includes(chosen)) chosen = open[0] ?? null;
  const row = (id) =>
    `<button ${on('force-quit:pick', id)} aria-pressed="${id === chosen}">${iconFor(id)}<span>${appName(id)}</span></button>`;
  return open.map(row).join('') || '<p class="empty">No open apps</p>';
}

function draw() {
  const list = $('.force-quit section');
  if (!list) return;
  list.innerHTML = rows();
  $('.force-quit .primary').disabled = !chosen;
}

/** The window that ends an app which stopped answering. */
function show() {
  chosen = frontApp() ?? getActive();
  openLayer(
    `<div class="dialog force-quit glass thick" role="dialog" aria-label="Force Quit Applications"><h2>Force Quit Applications</h2><p>If an app does not respond for a while, select its name and choose Force Quit.</p><section>${rows()}</section><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('force-quit:ask')} ${chosen ? '' : 'disabled'}>Force Quit</button></div></div>`,
  );
  $('.force-quit .primary').focus();
}

/** Windows of the shell save by themselves, or ask. Other programs lose what they did not save. */
function ask() {
  if (!isReal(chosen)) {
    closeLayer();
    return closeWindow(chosen);
  }
  const name = appName(chosen);
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Force ${name} to quit?">${iconFor(chosen)}<h2>Force ${name} to quit?</h2><p>You will lose any changes that were not saved. ${endsMore(chosen)}</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('force-quit:do', chosen)}>Force Quit</button></div></div>`,
    { dim: true },
  );
  $('#layer .primary').focus();
}

export function initForceQuit() {
  registerActions({
    'force-quit': show,
    'force-quit:pick': (id) => {
      chosen = id;
      $$('.force-quit section button').forEach((button) =>
        button.setAttribute('aria-pressed', button.dataset.value === id),
      );
    },
    'force-quit:ask': ask,
    'force-quit:do': (id) => {
      closeLayer();
      endApp(id).catch(({ message }) => notify(id, `${appName(id)} did not quit`, message));
    },
  });
  if (!system) return;
  onRealWindows(draw);
  onKeyFromSystem('force-quit', show);
}
