/**
 * Cleaner: makes room on the disk and shows what makes the computer slow. It deletes nothing
 * that the user did not choose, and it promises nothing that it cannot measure.
 */
import { symbol } from '../art/icons.js';
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { appOf, compare, sampleLook } from '../data/activity.js';
import { iconFor } from '../data/apps.js';
import { heaviest, orderOf, partsOf, sampleParts, sizeOf } from '../data/cleaner.js';
import { formatBytes } from '../data/home-files.js';
import { lengthText, namesOf } from '../data/rest.js';
import { openApps } from '../shell/real-windows.js';
import { restState } from '../shell/rest.js';
import { isSeen, onWindowsChange, renderWindow, windows } from '../shell/windows.js';
import { askQuit } from './activity.js';
import { button, group, heading, LOOKING, problem, row, switchRow } from './settings-rows.js';

const APP = 'cleaner';
const EACH = 4000;
/** With less room than this, updates and new files begin to fail. */
const LITTLE = 0.1;

const start = () => ({ look: null, chosen: null, busy: false, done: '', problem: '' });
let state = start();
let last = null;
let now = null;
let timer = null;
/** What the resource saver has saved. */
let rest = null;

/* ---------- Looking ---------- */

async function look() {
  const mine = state;
  try {
    mine.look = system ? await call('clean.look') : (mine.look ?? sampleParts);
    const parts = partsOf(mine.look);
    // A second look keeps what was chosen, as far as it is still there.
    mine.chosen = new Set(
      parts.filter(({ key, safe }) => mine.chosen?.has(key) ?? safe).map(({ key }) => key),
    );
  } catch ({ message }) {
    mine.problem = message;
  }
  if (mine === state) renderWindow(APP);
}

/** The apps are only watched while the window can be seen. */
async function tick() {
  clearTimeout(timer);
  timer = null;
  if (!windows.has(APP)) return;
  if (isSeen(APP)) {
    try {
      const next = system ? await call('processes.list') : sampleLook();
      now = compare(last && next.at - last.at < EACH * 3 ? last : null, next);
      last = next;
      rest = await restState().catch(() => null);
    } catch {
      now = null;
    }
    renderWindow(APP);
  }
  if (windows.has(APP)) timer = setTimeout(tick, last && now?.cpu == null ? 900 : EACH);
}

function onWindows() {
  if (windows.has(APP)) {
    if (state.look || state.waiting) return;
    state.waiting = true;
    look();
    tick();
    return;
  }
  if (!state.waiting) return;
  clearTimeout(timer);
  timer = last = now = rest = null;
  state = start();
}

/* ---------- Cleaning ---------- */

async function clean() {
  const mine = state;
  if (mine.busy || !mine.look || !sizeOf(partsOf(mine.look), mine.chosen)) return;
  Object.assign(mine, { busy: true, done: '', problem: '' });
  renderWindow(APP);
  try {
    const answer = system ? await call('clean.start', orderOf(mine.chosen)) : cleanSample(mine);
    mine.done = answer.freed
      ? `${formatBytes(answer.freed)} has been freed`
      : 'There was nothing left to delete';
    mine.problem = answer.problem ?? '';
  } catch ({ message }) {
    mine.problem = message;
  }
  mine.busy = false;
  await look();
}

function cleanSample(mine) {
  const freed = sizeOf(partsOf(mine.look), mine.chosen);
  const { cache, parts, trash, left } = orderOf(mine.chosen);
  mine.look = {
    ...mine.look,
    cache: cache ? 0 : mine.look.cache,
    parts: parts ? 0 : mine.look.parts,
    trash: trash ? 0 : mine.look.trash,
    left: mine.look.left.filter(({ id }) => !left.includes(id)),
    room: mine.look.room + freed,
  };
  return { freed };
}

function choose(key) {
  if (!state.chosen || state.busy) return;
  if (!state.chosen.delete(key)) state.chosen.add(key);
  state.done = '';
  renderWindow(APP);
}

/* ---------- The window ---------- */

function top() {
  const { look, chosen, busy, done } = state;
  if (!look)
    return `<div class="cleaner-top"><h2>Searching…</h2><p>Nothing has been deleted yet</p></div>`;
  const size = sizeOf(partsOf(look), chosen);
  const used = look.disk ? ((look.disk - look.room) / look.disk) * 100 : 0;
  const isLow = look.disk > 0 && look.room / look.disk < LITTLE;
  const title = busy ? 'Cleaning…' : done || (size ? `${formatBytes(size)} to clean` : 'All clean');
  return `<div class="cleaner-top" data-key="top"><h2 role="status">${done && !busy ? symbol('check', 2.4) : ''}${title}</h2><div class="cleaner-disk ${isLow ? 'low' : ''}" role="img" aria-label="${Math.round(used)} percent of the disk is in use"><i style="width:${used.toFixed(1)}%"></i></div><p>${formatBytes(look.room)} free of ${formatBytes(look.disk)}${isLow ? '. The disk is almost full, and that slows down everything' : ''}</p><button class="cleaner-go" ${on('cleaner:clean')} ${busy || !size ? 'disabled' : ''}>Clean Up</button></div>`;
}

function files() {
  const { look, chosen } = state;
  if (!look) return group(LOOKING);
  const parts = partsOf(look);
  if (!parts.length)
    return group(row('Nothing to delete', '', 'Your own files are never listed here'));
  return group(
    ...parts.map(({ key, name, about, size }) =>
      row(
        esc(name),
        `<span class="setting-buttons"><span class="value">${formatBytes(size)}</span><button class="check" role="checkbox" aria-checked="${chosen.has(key)}" aria-label="${esc(name)}" ${on('cleaner:choose', key)}>${symbol('check', 3)}</button></span>`,
        about,
      ),
    ),
  );
}

function apps() {
  if (!now) return group(LOOKING);
  const rows = heaviest(now.processes).map((one) => {
    const app = appOf(one.group);
    const cpu = one.cpu == null ? '' : `${one.cpu.toFixed(0)}% of the processor`;
    const hidden = system && app && !openApps().includes(app) ? 'works without a window' : '';
    return `<div class="setting cleaner-app" data-key="${esc(one.key)}">${app ? iconFor(app) : ''}<span><b dir="auto">${esc(one.name)}</b><small>${[cpu, hidden].filter(Boolean).join(' · ')}</small></span><span class="setting-buttons"><span class="value">${formatBytes(one.memory)}</span><button class="text-button" ${on('cleaner:quit', one.key)} aria-label="Quit ${esc(one.name)}">Quit…</button></span></div>`;
  });
  const memory = `${formatBytes(now.memory)} of ${formatBytes(now.memoryTotal)}`;
  return `${group(row('Memory in use', `<span class="value">${memory}</span>`), ...rows)}<p class="setting-note">${rows.length ? 'Only quitting an app gives its memory back.' : 'No open app uses much memory.'}</p>`;
}

/** What sleeping apps have given back. The switch for it is in System Settings. */
function saved() {
  if (!rest) return '';
  const { level, sleeping, memory, seconds } = rest;
  const text =
    level === 'off'
      ? 'It is off, so hidden apps continue to run'
      : sleeping.length
        ? `Currently asleep: ${esc(namesOf(sleeping.map(({ app }) => app)))}`
        : 'No app sleeps at the moment';
  return `${heading('Resource Saver')}${group(
    row(
      'Memory currently saved',
      `<span class="setting-buttons"><span class="value">${formatBytes(memory)}</span>${button('settings:open', 'rest', 'Settings…')}</span>`,
      text,
    ),
    ...(seconds >= 1
      ? [
          row(
            'Processor time saved',
            `<span class="value">${lengthText(seconds)}</span>`,
            'About, since the desktop started',
          ),
        ]
      : []),
  )}`;
}

const isLight = () => prefs.reduceGlass && prefs.reduceMotion;

function render() {
  return {
    className: 'settings cleaner',
    heading: `<div class="title"><b>Cleaner</b>${system ? '' : '<small>Sample data</small>'}</div>`,
    page: 'cleaner',
    body: `${top()}${problem(state.problem)}${files()}${saved()}${heading('Faster')}${apps()}${group(switchRow('Simpler look', isLight(), on('cleaner:light'), 'Solid surfaces and fewer movements. It helps most without a graphics card.'))}`,
  };
}

export const cleaner = {
  render,
  init() {
    registerActions({
      'cleaner:clean': clean,
      'cleaner:choose': choose,
      'cleaner:quit': (key) => {
        const one = now && heaviest(now.processes).find((other) => other.key === key);
        if (one) askQuit(one);
      },
      'cleaner:light': () => {
        const light = !isLight();
        setPref('reduceMotion', light);
        setPref('reduceGlass', light);
        renderWindow(APP);
      },
    });
    onWindowsChange(onWindows);
  },
};
