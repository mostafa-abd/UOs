import { $ } from '../core/dom.js';
import { about } from './about.js';
import { browser } from './browser.js';
import { calculator } from './calculator.js';
import { calendar } from './calendar.js';
import { files } from './files.js';
import { info } from './info.js';
import { renderInstalledApp } from './installed-app.js';
import { initInstaller } from './installer.js';
import { mail } from './mail.js';
import { messages } from './messages.js';
import { music } from './music.js';
import { notes } from './notes.js';
import { photos } from './photos.js';
import { initQuickLook } from './quick-look.js';
import { reminders } from './reminders.js';
import { settings } from './settings.js';
import { store } from './store.js';
import { terminal } from './terminal.js';
import { weather } from './weather.js';

/** Built-in apps. Each has `render()`, and may have `init()` and `submit(form)`. */
const apps = {
  about,
  browser,
  calculator,
  calendar,
  files,
  info,
  mail,
  messages,
  music,
  notes,
  photos,
  reminders,
  settings,
  store,
  terminal,
  weather,
};

export const renderApp = (id) => (apps[id] ? apps[id].render() : renderInstalledApp(id));

const forms = { message: messages, reminder: reminders, terminal };

export function initApps() {
  initInstaller();
  initQuickLook();
  Object.values(apps).forEach((app) => app.init?.());
  document.addEventListener('submit', (event) => {
    event.preventDefault();
    forms[event.target.dataset.form]?.submit(event.target);
  });
  document.addEventListener('click', (event) => {
    if (event.target.closest('.terminal .body')) $('#terminal-input')?.focus();
  });
}
