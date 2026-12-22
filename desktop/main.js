/** Shows the shell as an app: full screen, without a browser around it. */
import { app, BrowserWindow, ipcMain, Menu, session } from 'electron';
import { fileURLToPath } from 'node:url';
import { otherVersions, search } from './stores.js';

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
/** Both only bring keys such as Alt Tab to the shell. Everything else is refused. */
const allowed = new Set(['fullscreen', 'keyboardLock']);
let window;

function createWindow() {
  window = new BrowserWindow({
    fullscreen: true,
    frame: false,
    show: false,
    backgroundColor: '#000000',
    title: 'Universal OS',
    icon: path('icon.ico'),
    webPreferences: { preload: path('preload.cjs'), sandbox: true, spellcheck: false },
  });
  const { webContents } = window;
  // The shell is one local page. Nothing may lead away from it.
  webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  webContents.on('will-navigate', (event) => {
    if (event.url !== webContents.getURL()) event.preventDefault();
  });
  webContents.on('did-finish-load', () => webContents.setVisualZoomLevelLimits(1, 1));
  // Alt and the space bar would open the menu of the window, which the shell does not have.
  window.on('system-context-menu', (event) => event.preventDefault());
  window.once('ready-to-show', () => window.show());
  window.loadFile(path('shell.html'));
}

if (app.requestSingleInstanceLock()) {
  // Without a menu, every shortcut goes to the shell, which answers Alt F4 itself.
  Menu.setApplicationMenu(null);
  app.on('second-instance', () => window?.focus());
  app.on('window-all-closed', () => app.quit());
  ipcMain.on('power-off', () => app.quit());
  ipcMain.on('paste', () => window?.webContents.paste());
  // The page sends only words. Which addresses are asked is decided in stores.js.
  ipcMain.handle('store:search', (_event, store, words) =>
    search(String(store), String(words), { country: app.getLocaleCountryCode() }),
  );
  ipcMain.handle('store:versions', (_event, { store, name, maker, way }) =>
    otherVersions({
      store: String(store),
      name: String(name),
      maker: String(maker),
      way: String(way),
    }),
  );
  app.whenReady().then(() => {
    session.defaultSession.setPermissionRequestHandler((_contents, permission, answer) =>
      answer(allowed.has(permission)),
    );
    createWindow();
  });
} else app.quit();
