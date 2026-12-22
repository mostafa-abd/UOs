import { registerActions } from '../core/actions.js';
import { $, $$, on } from '../core/dom.js';
import { appName, iconFor } from '../data/apps.js';
import { closeLayer, openLayer } from './overlays.js';
import { closeWindow, getActive, windows } from './windows.js';

/** The window that ends an app which stopped answering. */
function show() {
  const open = [...windows.keys()];
  const row = (id, i) =>
    `<button ${on('force-quit:pick', id)} aria-pressed="${open.includes(getActive()) ? id === getActive() : !i}">${iconFor(id)}<span>${appName(id)}</span></button>`;
  openLayer(
    `<div class="dialog force-quit glass thick" role="dialog" aria-label="Force Quit Applications"><h2>Force Quit Applications</h2><p>If an app does not respond for a while, select its name and choose Force Quit.</p><section>${open.map(row).join('') || '<p class="empty">No open apps</p>'}</section><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('force-quit:do')} ${open.length ? '' : 'disabled'}>Force Quit</button></div></div>`,
  );
}

export const initForceQuit = () =>
  registerActions({
    'force-quit': show,
    'force-quit:pick': (id) =>
      $$('.force-quit section button').forEach((button) =>
        button.setAttribute('aria-pressed', button.dataset.value === id),
      ),
    'force-quit:do': () => {
      closeWindow($('.force-quit [aria-pressed="true"]')?.dataset.value);
      closeLayer();
    },
  });
