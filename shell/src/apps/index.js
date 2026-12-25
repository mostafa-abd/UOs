import { $ } from '../core/dom.js';
import { isAppLocked } from '../data/app-locks.js';
import { lockedView } from '../shell/app-lock.js';
import { setAppMenus } from '../shell/menus.js';
import { hasTabs, withTabs } from '../shell/tabs.js';
import { about } from './about.js';
import { activity } from './activity.js';
import { initAndroidApps } from './android-apps.js';
import { archiveForms } from './archive-dialogs.js';
import { archives } from './archives.js';
import { browser } from './browser.js';
import { calculator } from './calculator.js';
import { calendar } from './calendar.js';
import { cleaner } from './cleaner.js';
import { editor } from './editor.js';
import { files } from './files.js';
import { info } from './info.js';
import { renderInstalledApp } from './installed-app.js';
import { initInstaller } from './installer.js';
import { mail } from './mail.js';
import { messages } from './messages.js';
import { music } from './music.js';
import { notes } from './notes.js';
import { past } from './past.js';
import { phone } from './phone.js';
import { officeHome, officeProgram } from './office.js';
import { photos } from './photos.js';
import { player } from './player.js';
import { initQuickLook } from './quick-look.js';
import { reminders } from './reminders.js';
import { initRemoval } from './removal.js';
import { screenshot } from './screenshot.js';
import { settings } from './settings.js';
import { setup } from './setup.js';
import { store } from './store.js';
import { terminal } from './terminal.js';
import { weather } from './weather.js';
import { initWindowsPrograms } from './windows-programs.js';

/** Built-in apps. Each has `render()`, and may have `init()`, `submit(form)` and `menus()`. */
const apps = {
  about,
  activity,
  archives,
  browser,
  calculator,
  calendar,
  cleaner,
  editor,
  files,
  info,
  mail,
  messages,
  music,
  notes,
  phone,
  office: officeHome,
  past,
  pdf: officeProgram('pdf'),
  photos,
  player,
  reminders,
  screenshot,
  settings,
  setup,
  slides: officeProgram('slides'),
  store,
  tables: officeProgram('tables'),
  terminal,
  weather,
  writer: officeProgram('writer'),
};

export function renderApp(id) {
  if (isAppLocked(id)) return lockedView(id);
  if (!apps[id]) return renderInstalledApp(id);
  return hasTabs(id) ? withTabs(id, apps[id].render) : apps[id].render();
}

const forms = {
  address: browser,
  ...archiveForms,
  'editor-panel': editor,
  event: calendar,
  reminder: reminders,
  terminal,
};

export function initApps() {
  setAppMenus((id) => (isAppLocked(id) ? {} : (apps[id]?.menus?.() ?? {})));
  initInstaller();
  initRemoval();
  initWindowsPrograms();
  initAndroidApps();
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
