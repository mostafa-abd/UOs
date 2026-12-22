import { on } from '../core/dom.js';
import { iconFor } from '../data/apps.js';
import { findApp, sources } from '../data/catalog.js';

/** A stand-in window for apps that came from the Store. */
export const renderInstalledApp = (id) => {
  const app = findApp(id);
  return {
    className: 'installed-app',
    body: `<div class="placeholder">${iconFor(id)}<h2>${app.name}</h2><p>${app.about}</p><p>${sources[app.source]} app. In the finished system it opens here, in a normal window like any other.</p><button class="text-button" ${on('uninstall:ask', id)}>Remove App…</button></div>`,
  };
};
