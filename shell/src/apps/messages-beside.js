/**
 * The services of Messages on Universal OS itself. The page of a service is a window of the
 * browser, which the compositor draws above the shell, so it cannot be put into the window of
 * Messages. Instead both stand side by side and go together: Messages is the list, and the rest of
 * the screen is the service. See pairWith in shell/real-windows.js.
 */
import { isSmallScreen } from '../core/dom.js';
import { isTurned } from '../core/language.js';
import { prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { awakeServices, isService } from '../data/chats.js';
import { openApp } from '../data/real-apps.js';
import {
  allRealWindows,
  closeRealWindow,
  onRealArrival,
  onRealWindows,
  pairWith,
  sendRealWindow,
} from '../shell/real-windows.js';
import { onBegin } from '../shell/startup.js';
import {
  guardClose,
  isOut,
  onWindowsChange,
  openWindow,
  renderWindow,
  tileWindow,
  windows,
} from '../shell/windows.js';

const APP = 'messages';
/** The browser needs some room beside the list. */
const LEAST_WIDTH = 1000;
/** A page that has no window after this time did not open. */
const PATIENCE = 40_000;
/** Services that stay awake wait until the desktop is ready after signing in. */
const AFTER_START = 20_000;

/**
 * The service beside the list: { app, win, tile, was, space, isHidden, returns }. `win` is the number
 * of its window, null until it is there, and `was` the zone that Messages had before. `isHidden`
 * while both are put away, and `returns` from the moment that Messages is back.
 */
let mate = null;
/** Services that were opened from here. They end with Messages, unless they stay awake. */
const opened = new Set();
/** Services that open in the background, so their window is put away at once. */
const quiet = new Set();

/** Services whose window was not there yet when Messages was closed. */
const late = new Set();

export const serviceWindow = (id) => allRealWindows().find((win) => win.key === id);
export const isBeside = () => Boolean(mate);

const canPair = () => prefs.messagesBeside && !isSmallScreen() && innerWidth >= LEAST_WIDTH;
/** The list is where the text begins, and the service has the rest. */
const zonesNow = () =>
  isTurned() ? ['rightThird', 'leftTwoThirds'] : ['leftThird', 'rightTwoThirds'];

const act = (id, what) => call('windows.act', id, what).catch(() => {});
/** The windows come forward again at the same time, and that would bring back one that is away. */
const putAway = (id, isMeant = () => true) =>
  setTimeout(() => isMeant() && act(id, 'minimize'), 150);
const stays = (id) => prefs.messagesAwake.includes(id);

/** Messages is a window like any other again. */
function part({ resize = true } = {}) {
  if (!mate) return;
  const { tile, was } = mate;
  mate = null;
  const own = windows.get(APP);
  if (resize && own?.tile === tile) tileWindow(APP, was);
  pairWith(null);
  renderWindow(APP);
}

/** The service on the page is left, for a conversation or for another service. */
export function leaveService() {
  if (!mate) return;
  const { win } = mate;
  part();
  if (win != null) act(win, 'minimize');
}

/** Opens a service that is installed, beside the list if there is room. */
export function openService(id) {
  opened.add(id);
  quiet.delete(id);
  late.delete(id);
  if (!canPair()) {
    part();
    return openWindow(id);
  }
  const win = serviceWindow(id);
  if (mate?.app === id && win) return join(win);
  leaveService();
  openWindow(APP);
  const [tile] = zonesNow();
  const own = windows.get(APP);
  const now = (mate = { app: id, win: null, tile, was: own.tile, space: own.space });
  tileWindow(APP, tile);
  setTimeout(() => mate === now && now.win == null && part(), PATIENCE);
  if (win && !win.minimized) {
    sendRealWindow(win.id, own.space);
    return join(win);
  }
  // One that was put away comes back, and a locked one asks for its password first.
  openWindow(id);
}

async function join(win) {
  const now = mate;
  now.win = win.id;
  now.isHidden = now.returns = false;
  const isPlaced = await call('windows.place', win.id, zonesNow()[1]).then(
    () => true,
    () => false,
  );
  if (mate !== now) return;
  // Then it stays a window of its own.
  if (!isPlaced) return part();
  pairWith(APP, win.id);
  renderWindow(APP);
}

function arrive(win) {
  if (!isService(win.key)) return;
  if (quiet.delete(win.key)) return void act(win.id, 'minimize');
  if (late.delete(win.key)) return end(win);
  if (mate?.app === win.key && (mate.win == null || mate.win === win.id)) join(win);
}

/** Closes a service that only was there for Messages. */
function end({ id, key }) {
  if (stays(key)) putAway(id);
  else closeRealWindow(id);
}

function endAll() {
  for (const id of opened) {
    const win = serviceWindow(id);
    if (win) end(win);
    else {
      late.add(id);
      setTimeout(() => late.delete(id), PATIENCE);
    }
  }
  opened.clear();
}

/** Follows what is done with the window of Messages. */
function followOwn() {
  const own = windows.get(APP);
  if (!own) {
    if (mate) part({ resize: false });
    if (opened.size) endAll();
    return;
  }
  if (!mate || mate.win == null) return;
  if (isOut(own)) {
    if (mate.isHidden && !mate.returns) return;
    Object.assign(mate, { isHidden: true, returns: false });
    // Other apps come forward first, or this one would come back with them.
    pairWith(null);
    putAway(mate.win, () => mate?.isHidden && !mate.returns);
  } else if (mate.isHidden) {
    if (mate.returns) return;
    mate.returns = true;
    act(mate.win, 'show');
  } else if (own.tile !== mate.tile) part({ resize: false });
  else if (own.space !== mate.space) {
    mate.space = own.space;
    sendRealWindow(mate.win, own.space);
  }
}

/** Follows what is done with the window of the service. */
function followService() {
  if (mate?.win == null) return;
  const win = allRealWindows().find(({ id }) => id === mate.win);
  if (!win || (win.minimized && !mate.isHidden)) part();
}

/** Opens a service in the background, where it brings its messages. */
export async function wakeService(id) {
  if (!system || serviceWindow(id) || quiet.has(id)) return;
  quiet.add(id);
  // A locked one waits until somebody opens it with the password.
  await openApp(id).catch(() => quiet.delete(id));
  setTimeout(() => quiet.delete(id), PATIENCE);
}

export function initBeside() {
  if (!system) return;
  onRealArrival(arrive);
  onRealWindows(followService);
  onWindowsChange(followOwn);
  // The place beside a service is not where Messages opens the next time.
  guardClose(APP, () => {
    if (mate && windows.get(APP).tile === mate.tile) windows.get(APP).tile = mate.was;
    return false;
  });
  onBegin(() => setTimeout(() => awakeServices().forEach(wakeService), AFTER_START));
}
