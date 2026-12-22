import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { iconFor } from '../data/apps.js';
import { findApp, rate, sources } from '../data/catalog.js';
import { showActivity } from '../shell/menu-bar.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { closeWindow, renderWindow } from '../shell/windows.js';

/** Installs are simulated: nothing is downloaded and nothing is run. */
export const progress = new Map();

function install(id) {
  closeLayer();
  const app = findApp(id);
  if (progress.has(id) || prefs.installed.includes(id) || rate(app).level === 'no') return;
  progress.set(id, 0);
  renderWindow('store');
  const timer = setInterval(() => {
    const value = progress.get(id) + 4;
    progress.set(id, value);
    showActivity(id, value);
    const ring = document.querySelector(`[data-progress="${id}"]`);
    if (ring) ring.style.setProperty('--done', `${value}%`);
    if (value < 100) return;
    clearInterval(timer);
    progress.delete(id);
    if (!progress.size) showActivity(null);
    setPref('installed', [...prefs.installed, id]);
    notify(id, app.name, 'Installed. Find it in the dock and in Apps.');
  }, 70);
}

function remove(id) {
  closeLayer();
  closeWindow(id);
  setPref(
    'installed',
    prefs.installed.filter((other) => other !== id),
  );
}

const dialog = (id, title, text, buttons) =>
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${title}">${iconFor(id)}<h2>${title}</h2><p>${text}</p><div>${buttons}</div></div>`,
    { dim: true },
  );

function openInstaller(id) {
  const app = findApp(id);
  const { level, reason } = rate(app);
  if (prefs.installed.includes(id)) {
    return dialog(
      id,
      `${app.name} is already installed`,
      'You can open it from the dock.',
      `<button class="primary" ${on('layer:close')}>OK</button>`,
    );
  }
  if (level === 'no') {
    return dialog(
      id,
      `${app.name} cannot run here`,
      `This app ${reason}.`,
      `<button class="primary" ${on('layer:close')}>OK</button>`,
    );
  }
  const place = prefs.isolateWindowsApps
    ? 'It will run in its own private space and cannot read your files until you allow it.'
    : 'Isolation is off, so it will be able to read your files.';
  dialog(
    id,
    `Install ${app.name}?`,
    `This is a ${sources[app.source]} app. ${place}`,
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('install', id)}>Install</button>`,
  );
}

const confirmRemove = (id) =>
  dialog(
    id,
    `Remove ${findApp(id).name}?`,
    'The app and its private space will be deleted.',
    `<button ${on('layer:close')}>Cancel</button><button class="primary" ${on('uninstall', id)}>Remove</button>`,
  );

export const initInstaller = () =>
  registerActions({
    install,
    uninstall: remove,
    'uninstall:ask': confirmRemove,
    'installer:open': openInstaller,
  });
