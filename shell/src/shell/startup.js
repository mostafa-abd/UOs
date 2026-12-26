/** Opens the apps that the user wants after signing in, and ends the day at a set time. */
import { registerActions, runAction } from '../core/actions.js';
import { $ } from '../core/dom.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, installed } from '../core/system.js';
import { endingText, isTime, isTooLate, openingOf, toggleStart } from '../data/startup.js';
import { withLastTabs } from '../data/real-apps.js';
import { appOf, systemApps } from '../data/system-apps.js';
import { notify } from './notifications.js';
import { onRealWindows, openApps } from './real-windows.js';
import { bringTabs, keptTabs, onTabs } from './tabs.js';
import { onWindowsChange, openWindow, windows, windowsOf } from './windows.js';

/** One after the other, so the first one is ready sooner. */
const EACH = 600;
/** Apps that are open for this long count as open, and a shutdown closes them faster. */
const SETTLE = 6000;

const exists = (id) => Boolean(systemApps[id]) || prefs.installed.includes(id);

const beginners = [];
/** Hears that somebody has just signed in. */
export const onBegin = (listener) => beginners.push(listener);

/** Waits for the first unlocking. The computer says whether somebody just signed in. */
async function begin() {
  if (!(await call('startup.begin').catch(() => false))) return;
  beginners.forEach((listener) => listener());
  // What is open now is remembered in the place of what was open before.
  const { lastTabs, reopenApps } = prefs;
  openingOf(prefs, exists).forEach(({ id, delay }, i) =>
    setTimeout(
      () => {
        if (windowsOf(id).length) return;
        if (reopenApps) withLastTabs(id);
        openWindow(id);
        if (reopenApps) bringTabs(id, lastTabs[id]);
      },
      delay * 1000 + i * EACH,
    ),
  );
}

/* ---------- What is open ---------- */

let timer = 0;

function remember() {
  clearTimeout(timer);
  if (!prefs.reopenApps) {
    if (Object.keys(prefs.lastTabs).length) setPref('lastTabs', {});
    return;
  }
  timer = setTimeout(() => {
    if (!$('#power').hidden) return;
    const open = [...new Set([...[...windows.keys()].map(appOf), ...openApps()])].filter(exists);
    if (open.join() !== prefs.lastApps.join()) setPref('lastApps', open);
    const tabs = keptTabs();
    if (JSON.stringify(tabs) !== JSON.stringify(prefs.lastTabs)) setPref('lastTabs', tabs);
  }, SETTLE);
}

/* ---------- The end of the day ---------- */

let clock = 0;
/** The minute that was already told. */
let told = 0;
let ending = 0;

function end(what, due) {
  // The computer slept after the question. Whoever wakes it wants to use it.
  if (!isTooLate(due, Date.now())) runAction(`power:${what}`);
}

function look() {
  const now = new Date();
  const minute = Math.floor(now.getTime() / 60_000);
  if (told === minute || !isTime(prefs.offPlan, now)) return;
  told = minute;
  const { what } = prefs.offPlan;
  const [title, text] = endingText[what];
  clearTimeout(ending);
  ending = setTimeout(end, 60_000, what, now.getTime() + 60_000);
  notify('settings', title, text, {
    actions: [['later', 'Not Today']],
    act: (name) => name === 'later' && clearTimeout(ending),
  });
}

function plan() {
  clearInterval(clock);
  // Another plan is told anew, and no plan ends nothing.
  clearTimeout(ending);
  told = 0;
  if (prefs.offPlan?.on) clock = setInterval(look, 20_000);
}

export function initStartup() {
  registerActions({
    'startup:toggle': (id) => setPref('startApps', toggleStart(prefs.startApps, id)),
  });
  if (!installed) return;
  begin();
  plan();
  onWindowsChange(remember);
  onRealWindows(remember);
  onTabs(remember);
  onPrefChange((key) => {
    if (key === 'offPlan') plan();
    if (key === 'reopenApps') remember();
  });
}
