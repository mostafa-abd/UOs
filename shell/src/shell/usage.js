/**
 * Counts which app is in front, for "My time" in System Settings. It is off until the user wants
 * it, has no clock that runs, and what it knows never leaves this computer.
 */
import { limited } from '../core/limited.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { onSystem, screenIsLocked } from '../core/system.js';
import { addTime, lastDays } from '../data/family.js';
import { frontApp, onRealWindows } from './real-windows.js';
import { getActive, onWindowsChange } from './windows.js';

const KEY = 'uos-usage';
let days = read();
let app = null;
let since = 0;

function read() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch {
    return {};
  }
}

function write() {
  try {
    localStorage.setItem(KEY, JSON.stringify(days));
  } catch {
    // The disk is full. The desktop says so elsewhere.
  }
}
const save = limited(write, 60_000);

/** Closes the span of the last app and begins the next one. */
function look() {
  // This clock stands still while the computer sleeps.
  const now = performance.now();
  if (app) days = addTime(days, lastDays(undefined, 1)[0], app, (now - since) / 1000);
  if (app) save();
  since = now;
  app = prefs.screenTime && !screenIsLocked() ? (frontApp() ?? getActive() ?? null) : null;
}

/** { day: { app: seconds } }, up to this moment. */
export function usedDays() {
  look();
  return days;
}

export function forgetUsage() {
  days = {};
  since = performance.now();
  write();
}

export function initUsage() {
  onRealWindows(look);
  onWindowsChange(look);
  onSystem('locked', look);
  onPrefChange((key) => key === 'screenTime' && look());
  window.addEventListener('pagehide', () => {
    look();
    write();
  });
  look();
}
