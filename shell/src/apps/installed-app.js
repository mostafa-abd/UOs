import { on } from '../core/dom.js';
import { iconFor } from '../data/apps.js';
import { findApp, sources, wayOf, ways } from '../data/catalog.js';
import { needsSetup } from './installer.js';

/** A stand-in window for apps that came from the Store. */
export const renderInstalledApp = (id) => {
  const app = findApp(id);
  const way = wayOf(app);
  const { about, setup } = ways[way];
  const status = needsSetup(app)
    ? `<p>${setup.name}: not connected.</p><button class="text-button" ${on('setup:ask', way)}>${setup.button}…</button>`
    : `<p>${sources[app.source]} app. ${about} In the finished system you see it in this window.</p>`;
  return {
    className: 'installed-app',
    body: `<div class="placeholder">${iconFor(id)}<h2>${app.name}</h2><p>${app.about}</p>${status}<button class="text-button" ${on('uninstall:ask', id)}>Remove App…</button></div>`,
  };
};
