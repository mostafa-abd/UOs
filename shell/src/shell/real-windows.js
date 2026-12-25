/**
 * Windows of real apps. The compositor draws them above the page, so the page cannot put
 * anything over them. When a menu, a search or a window of the shell opens, the shell comes to
 * the front for that time. Behind a menu it shows a picture of the screen, so the apps seem to
 * stay where they are.
 */
import { runAction } from '../core/actions.js';
import { $, $$ } from '../core/dom.js';
import { call, onSystem, screenIsLocked, status, system } from '../core/system.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { isReal, openApp } from '../data/real-apps.js';
import { idOfWindow } from '../data/window-owner.js';
import { behindCards } from './cards.js';
import { notify } from './notifications.js';
import { stepBrightness } from './picture.js';
import { desktopArea, onWindowsChange, setRealApps, windows } from './windows.js';

/** From the back to the front: { id, app, title, active, minimized }, and `key`, the app's id. */
let list = [];
/** True while the apps are in front of the shell. */
let above = false;
/** True while the shell is in front only for a menu or a search. */
let covered = false;
/** True as soon as the picture is there and the apps may no longer be seen themselves. */
let settled = false;
/** Apps that were asked to start and have no window yet. */
const starting = new Set();
const listeners = [];

export const onRealWindows = (listener) => listeners.push(listener);
const announce = () => {
  document.body.classList.toggle('real-front', Boolean(frontApp()));
  listeners.forEach((listener) => listener());
};

/** The desktop of the compositor that is shown, see desks.js. */
let desk = 1;
const isHere = (win) => win.top || (win.desk ?? desk) === desk;
const visible = () => list.filter((win) => !win.minimized && isHere(win));
/** Every window, also those of other desktops and in the dock. */
export const allRealWindows = () => list;
const lastOf = (key) => list.findLast((win) => win.key === key);

/** Ids of apps with a window, the last used first. */
export const openApps = () => [...new Set(list.toReversed().map((win) => win.key))];
/** The real app in front of everything, or null while a window of the shell is in front. */
export const frontApp = () => ((above || covered) && visible().at(-1)?.key) || null;
/** The windows that can be seen, from the back to the front. */
export const realWindows = () => visible().map(({ id, key, title }) => ({ id, key, title }));
export const isMinimized = (key) =>
  list.some((win) => win.key === key) && list.every((win) => win.key !== key || win.minimized);

const fail = (key) => (error) =>
  error.running ? runAction('app:running', key) : notify(key, 'This did not work', error.message);
const act = (win, what) => call('windows.act', win.id, what).catch(() => {});

function show(key) {
  const own = list.filter((win) => win.key === key);
  if (!own.length) {
    if (starting.has(key)) return;
    starting.add(key);
    openApp(key)
      .catch(fail(key))
      .finally(() => starting.delete(key));
    return;
  }
  // All windows of an app come forward together, its last used one in front.
  const open = own.filter((win) => !win.minimized);
  (open.length ? open : own.slice(-1)).forEach((win) => act(win, 'show'));
  leaveShell();
}

/** Brings one window forward, with the others behind it as they were. */
export function showRealWindow(id) {
  const others = visible().filter((win) => win.id !== id);
  call('windows.back', [...others.map((win) => win.id), id]).catch(() => {});
  leaveShell();
}

/* ---------- In front or behind ---------- */

const picture = () => $('#apps-picture');
let prepared = null;

/** Taken when a press begins, before the menu it opens is on the screen itself. */
function prepare() {
  // On a locked screen there is only the lock to take a picture of.
  if (!above || !visible().length || screenIsLocked()) return;
  prepared = { time: performance.now(), ...takePicture() };
}

/** With what is behind the cards that are above everything, or they would stay on the picture. */
const takePicture = () => ({
  path: call('screen.picture').catch(() => null),
  behind: behindCards(),
});

/** Puts those parts over the picture, as long as it is shown. */
function patchPicture(list = []) {
  const holder = $('#apps-behind');
  holder.replaceChildren(
    ...list.map(({ path, area: [x, y, width, height] }) => {
      const image = new Image(width, height);
      image.src = `file://${path}?${performance.now()}`;
      image.style.translate = `${x}px ${y}px`;
      return image;
    }),
  );
}

function hidePicture() {
  picture().hidden = true;
  picture().removeAttribute('src');
  patchPicture();
}

function leaveShell() {
  above = true;
  covered = false;
  // The apps need a moment to be drawn above the page.
  setTimeout(() => covered || hidePicture(), 120);
  announce();
}

function toFront() {
  above = covered = false;
  $('#layer').removeAttribute('data-behind');
  hidePicture();
  call('windows.front').catch(() => {});
  announce();
}

function toBack() {
  if (!visible().length) return;
  call(
    'windows.back',
    visible().map((win) => win.id),
  ).catch(() => {});
  leaveShell();
}

/** Until the page is drawn with what changed, or a moment if an app hides all of it. */
const drawn = () =>
  Promise.race([
    new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
    new Promise((done) => setTimeout(done, 150)),
  ]);

const raiseShell = () => call('windows.front').catch(() => {});

async function cover() {
  covered = true;
  above = settled = false;
  const isFresh = prepared && performance.now() - prepared.time < 1200;
  if (!isFresh) prepared = takePicture();
  const { behind } = prepared;
  const path = await prepared.path;
  prepared = null;
  if (!covered) return;
  if (path) {
    const image = picture();
    image.src = `file://${path}`;
    await image.decode().catch(() => {});
    if (!covered) return;
    const { y, height } = desktopArea();
    const clipPath = `inset(${y}px 0 ${innerHeight - y - height}px)`;
    image.style.clipPath = $('#apps-behind').style.clipPath = clipPath;
    patchPicture(behind);
    image.hidden = document.body.matches('.overview, .desktop-shown');
    await drawn();
    if (!covered) return;
  }
  await raiseShell();
  settled = true;
}

const PANELS =
  '#menu, #tile-menu, #dock-menu, #context-menu, #submenu, #stack, #control-center, #notification-center, #layer, #switcher, #power, #widget-gallery, #dock-ghost, #file-ghost';
const MODES = ['overview', 'locked', 'desktop-shown', 'desks-slide'];
const needsShell = () =>
  $$(PANELS).some((panel) => !panel.matches('[hidden], [data-leaving], [data-behind]')) ||
  MODES.some((mode) => document.body.classList.contains(mode));

function follow() {
  const needed = needsShell();
  if (needed && above && visible().length) cover();
  else if (!needed && covered) toBack();
}

/** Another desktop is shown: from now on its windows are the ones that count. */
export function showDesk(next) {
  desk = next;
  hidePicture();
  if (visible().length) covered ||= !above;
  else above = covered = false;
  announce();
}

/** Brings the shell to the front with a picture of the apps on it. Returns the picture. */
export async function coverApps() {
  if (!above || !visible().length) return null;
  await cover();
  return picture().hidden ? null : picture();
}

/* ---------- News from the compositor ---------- */

function onList(next) {
  const had = list.length;
  const known = new Set(list.map((win) => win.id));
  list = next.map((win) => ({ ...win, key: idOfWindow(win) }));
  const active = visible().find((win) => win.active);
  if (active) {
    const isNew = !known.has(active.id);
    // An app that is ready while the screen is locked, or while a question or a menu is open,
    // waits behind it.
    if (document.body.classList.contains('locked') || (needsShell() && (covered || isNew))) {
      if (!covered || settled || isNew) raiseShell();
      above = false;
      covered = true;
    } else if (needsShell()) {
      above = true;
    } else {
      // A window that opens or is chosen comes to the front by itself.
      above = true;
      covered = false;
      setTimeout(() => covered || hidePicture(), 120);
    }
  }
  if (!visible().length) {
    above = covered = false;
    hidePicture();
  }
  if (had !== list.length) starting.clear();
  announce();
}

/** Keys that the compositor passes on, whatever app has the focus. */
const keys = {
  search: () => runAction('search'),
  close: () =>
    runAction(
      'window:close',
      frontApp() ?? $('#windows > .window:not(.inactive, [hidden])')?.dataset.window ?? '',
    ),
  minimize: () =>
    runAction(
      'window:minimize',
      frontApp() ?? $('#windows > .window:not(.inactive, [hidden])')?.dataset.window ?? '',
    ),
  lock: () => runAction('lock'),
  louder: () => changeVolume(6),
  quieter: () => changeVolume(-6),
  mute: () => changeVolume(-100),
  brighter: () => stepBrightness(10),
  darker: () => stepBrightness(-10),
};

const change = (key, now, step) => setPref(key, Math.max(0, Math.min(100, now + step)));
const changeVolume = (step) => change('volume', status()?.sound?.volume ?? prefs.volume, step);

const sendMargins = () => {
  const { y, height } = desktopArea();
  call('session.margins', y, Math.max(0, Math.round(innerHeight - y - height))).catch(() => {});
};

/** The app switcher adds its own keys, because it also needs to know when they are let go. */
export const onKeyFromSystem = (name, handler) => (keys[name] = handler);

export function initRealWindows() {
  if (!system) return;
  setRealApps({
    isReal,
    open: show,
    close: (key) => list.filter((win) => win.key === key).forEach((win) => act(win, 'close')),
    minimize: (key) => {
      const win = lastOf(key);
      if (win) act(win, 'minimize');
    },
  });
  onSystem('windows', onList);
  onSystem('key', (name) => {
    if (document.body.classList.contains('locked') || !Object.hasOwn(keys, name)) return;
    prepare();
    keys[name]();
  });

  onWindowsChange((id) => {
    if (id) {
      if (above || covered) toFront();
    } else if (!needsShell()) toBack();
  });
  document.addEventListener(
    'pointerdown',
    ({ target }) => {
      if (!above) return;
      // The visible part of a window or a dialog that lies under the apps.
      if (target.closest('#windows > .window, #layer')) toFront();
      else prepare();
    },
    true,
  );
  const watcher = new MutationObserver(follow);
  for (const panel of $$(PANELS))
    watcher.observe(panel, {
      attributes: true,
      attributeFilter: ['hidden', 'data-leaving', 'data-behind'],
    });
  watcher.observe(document.body, { attributes: true, attributeFilter: ['class'] });

  onPrefChange((key) => {
    if (key === 'dockHide' || key === 'dockSize') setTimeout(sendMargins, 400);
    // A window can be there before the list of apps that says whose it is.
    if (key === 'installed') list = list.map((win) => ({ ...win, key: idOfWindow(win) }));
  });
  sendMargins();
  call('windows.list').then(onList, () => {});
  // Only one of them is on top, so the shell starts in front.
  if (windows.size) call('windows.front').catch(() => {});
}
