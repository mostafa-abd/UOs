/**
 * Activity: what runs on this computer and what it uses. The computer is only asked while the
 * window can be seen.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import {
  appOf,
  arrange,
  compare,
  groupName,
  groupsOf,
  isFixed,
  sampleLook,
} from '../data/activity.js';
import { iconFor } from '../data/apps.js';
import { formatBytes } from '../data/home-files.js';
import { endApp, endsMore } from '../data/real-apps.js';
import { symbol } from '../art/icons.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, layerIsOpen, openLayer } from '../shell/overlays.js';
import { openApps } from '../shell/real-windows.js';
import {
  closeWindow,
  getActive,
  isOut,
  onWindowsChange,
  renderWindow,
  windows,
} from '../shell/windows.js';
import { segmented } from './ui.js';

const APP = 'activity';
/** Between two looks. The second one comes early, because the first knows no use yet. */
const EACH = 3000;
const SOON = 700;
/** How many looks the small graphs remember. */
const MEMORY = 40;

const state = { shows: 'apps', by: 'cpu', up: false, wanted: '', chosen: null };
let last = null;
let seen = null;
let problem = '';
let history = { cpu: [], memory: [] };
let timer = null;
let looking = false;

/* ---------- Looking ---------- */

function canBeSeen() {
  const win = windows.get(APP);
  return (
    win &&
    !isOut(win) &&
    !win.element.hidden &&
    !document.hidden &&
    !document.body.classList.contains('locked') &&
    $('#power').hidden
  );
}

async function look() {
  looking = true;
  try {
    const now = system ? await call('processes.list') : sampleLook();
    // After a pause the difference would be an old one, so counting begins again.
    if (last && now.at - last.at > EACH * 3) last = null;
    seen = compare(last, now);
    last = now;
    problem = '';
    if (seen.cpu != null)
      for (const [key, value] of [
        ['cpu', seen.cpu],
        ['memory', (seen.memory / seen.memoryTotal) * 100],
      ])
        history[key] = [...history[key], value].slice(-MEMORY);
  } catch ({ message }) {
    problem = message;
  }
  looking = false;
  if (canBeSeen()) renderWindow(APP);
}

/** The clock runs as long as the window is there, and looks only while it can be seen. */
async function tick() {
  clearTimeout(timer);
  timer = null;
  if (looking || !windows.has(APP)) return;
  if (canBeSeen()) await look();
  if (windows.has(APP)) timer = setTimeout(tick, last && seen?.cpu == null ? SOON : EACH);
}

function onWindows() {
  if (windows.has(APP)) {
    if (!timer && !looking) tick();
    return;
  }
  clearTimeout(timer);
  timer = last = seen = null;
  history = { cpu: [], memory: [] };
  icons.clear();
  Object.assign(state, { wanted: '', chosen: null });
}

/* ---------- Rows ---------- */

function rows() {
  if (!seen) return [];
  const all =
    state.shows === 'apps'
      ? groupsOf(seen.processes)
      : seen.processes.map((one) => ({ ...one, about: groupName(one.group) }));
  return arrange(all, state);
}

const isGroup = (row) => row.count !== undefined;
const find = (key) => {
  if (!seen) return null;
  const all = [...groupsOf(seen.processes), ...seen.processes];
  return all.find((row) => row.key === key) ?? null;
};
/** Processes can end one by one, and apps as a whole. The desktop and the system cannot. */
const canEnd = (row) =>
  Boolean(row) && !isFixed(row.group) && (!isGroup(row) || !['other', 'wine'].includes(row.group));

const percent = (value) => (value == null ? '–' : `${value.toFixed(1)}%`);

/** The drawing of an icon is new each time, so a row keeps the one that it has. */
const icons = new Map();

function iconOf({ key, group }) {
  if (!icons.has(key)) icons.set(key, drawIcon(group));
  return icons.get(key);
}

function drawIcon(group) {
  const app = appOf(group);
  if (app) return iconFor(app);
  return `<i class="activity-kind">${symbol({ desktop: 'desktop', system: 'cog' }[group] ?? 'applications')}</i>`;
}

function rowOf(row) {
  const about = isGroup(row) ? (row.count > 1 ? `${row.count} processes` : '') : row.about;
  return `<button role="option" class="activity-row" data-key="${esc(row.key)}" ${on('activity:choose', row.key)} aria-selected="${row.key === state.chosen}" tabindex="-1">${iconOf(row)}<span><b dir="auto">${esc(row.name)}</b><small>${esc(about)}</small></span><span>${percent(row.cpu)}</span><span>${formatBytes(row.memory)}</span></button>`;
}

function head(by, name) {
  const isNow = state.by === by;
  return `<button ${on('activity:sort', by)} ${isNow ? `class="${state.up ? 'up' : 'down'}"` : ''} aria-label="Sort by ${name.toLowerCase()}">${name}${isNow ? symbol('chevron', 2.6) : ''}</button>`;
}

/**
 * Only the rows near the visible ones are drawn, because hundreds of them would cost more than
 * everything that they tell about. Two empty blocks stand for the others.
 */
const ROW = 28;
const STEP = 10;
const list = () => $('.activity .activity-list');
const firstRow = () => {
  const node = list();
  if (!node) return 0;
  const seen = Math.floor(node.scrollTop / ROW);
  return Math.max(0, Math.floor(seen / STEP) * STEP - STEP);
};
/** The part of the list that was drawn last. */
let drawn = 0;

function table() {
  if (problem) return `<p class="empty">${esc(problem)}</p>`;
  if (!seen) return '<p class="empty">Looking…</p>';
  const all = rows();
  const most = Math.ceil((list()?.clientHeight ?? 400) / ROW) + 3 * STEP;
  drawn = Math.min(firstRow(), Math.max(0, all.length - most));
  // The stripes stay where they are when the first drawn row has an even number.
  drawn -= drawn % 2;
  const shown = all.slice(drawn, drawn + most);
  const space = (key, count) => `<i data-key="${key}" style="height:${count * ROW}px"></i>`;
  const content = shown.length
    ? space('above', drawn) +
      shown.map(rowOf).join('') +
      space('below', all.length - drawn - shown.length)
    : '<p class="empty" data-key="empty">Nothing found</p>';
  return `<div class="activity-head" data-key="head">${head('name', 'Name')}${head('cpu', 'Processor')}${head('memory', 'Memory')}</div><div class="activity-list" data-key="list" role="listbox" aria-label="What runs" tabindex="0">${content}</div>`;
}

/** Scrolls just as far as it takes to see a row. */
function reveal(index) {
  const node = list();
  const top = index * ROW;
  if (top < node.scrollTop) node.scrollTop = top;
  else if (top + 2 * ROW > node.scrollTop + node.clientHeight)
    node.scrollTop = top + 2 * ROW - node.clientHeight;
}

/* ---------- Totals ---------- */

/** The last two minutes, from the left to the right. Zero is at the bottom. */
function graph(values) {
  const step = 100 / (MEMORY - 1);
  const first = 100 - (values.length - 1) * step;
  const points = values.map(
    (v, i) => `${(first + i * step).toFixed(1)} ${(29 - v * 0.28).toFixed(1)}`,
  );
  const area = points.length > 1 ? `M${points.join('L')}L100 30L${first.toFixed(1)} 30Z` : '';
  return `<svg viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true"><path d="${area}"/>${points.length > 1 ? `<path class="top" d="M${points.join('L')}"/>` : ''}</svg>`;
}

const speed = (bytes) => (bytes == null ? '–' : `${formatBytes(Math.round(bytes))}/s`);
const pair = (a, b, x, y) => `<dl><dt>${a}</dt><dd>${x}</dd><dt>${b}</dt><dd>${y}</dd></dl>`;

function totals() {
  if (!seen) return '';
  const { cpu, memory, memoryTotal, swap, swapTotal, squeezed, read, written, come, gone } = seen;
  const swapText = swapTotal
    ? `<small title="Memory that was not used for a while. It is kept compressed.">Swap ${formatBytes(swap)}${swap > 1e6 && squeezed ? `, compressed to ${formatBytes(squeezed)}` : ''}</small>`
    : '<small>No swap</small>';
  return `<section><h3>Processor</h3><b>${percent(cpu)}</b><small>All cores together</small>${graph(history.cpu)}</section><section><h3>Memory</h3><b>${formatBytes(memory)}</b><small>of ${formatBytes(memoryTotal)}</small>${swapText}${graph(history.memory)}</section><section><h3>Disk</h3>${pair('Read', 'Written', speed(read), speed(written))}</section><section><h3>Network</h3>${pair('Received', 'Sent', speed(come), speed(gone))}</section>`;
}

/* ---------- Ending ---------- */

const hasWindow = (row) => isGroup(row) && openApps().includes(appOf(row.group));

function askEnd(key = state.chosen) {
  const row = find(key);
  if (!canEnd(row)) return;
  const name = esc(row.name);
  const more = isGroup(row) ? endsMore(appOf(row.group)) : '';
  // An app without a window cannot ask what to do with unsaved changes.
  const asks = !isGroup(row) || hasWindow(row) || !system;
  const button = (how, label, look = '') =>
    `<button ${look} ${on('activity:end', `${how}=${key}`)}>${label}</button>`;
  openLayer(
    `<div class="dialog activity-dialog glass thick" role="alertdialog" aria-label="Quit ${name}?">${appOf(row.group) ? iconFor(appOf(row.group)) : iconFor(APP)}<h2 dir="auto">Quit “${name}”?</h2><p>${asks ? 'Force Quit ends it at once.' : 'It has no window, so it can only be ended at once.'} Changes that were not saved are lost then. ${more}</p><div><button ${on('layer:close')}>Cancel</button>${asks ? button('force', 'Force Quit') + button('quit', 'Quit', 'class="primary"') : button('force', 'Force Quit', 'class="primary"')}</div></div>`,
    { dim: true },
  );
  $('#layer .primary').focus();
}

async function end(value) {
  const [how, key] = [value.slice(0, value.indexOf('=')), value.slice(value.indexOf('=') + 1)];
  const row = find(key);
  closeLayer();
  if (!row) return notify(APP, 'Nothing was ended', 'It is not running any more.');
  if (!system)
    return notify(APP, `“${row.name}” is a sample`, 'On Universal OS it would quit now.');
  try {
    if (!isGroup(row)) await call('processes.end', row.id, row.start, how === 'force');
    else if (how === 'force') await endApp(appOf(row.group));
    else closeWindow(appOf(row.group));
  } catch ({ message }) {
    notify(APP, `“${row.name}” did not quit`, message);
  }
  if (!looking) setTimeout(tick, SOON);
}

/* ---------- The window ---------- */

function choose(key) {
  state.chosen = key;
  renderWindow(APP);
}

function render() {
  const row = find(state.chosen);
  return {
    className: 'activity',
    heading: `<div class="title wide-only"><b>Activity</b>${system ? '' : '<small>Sample data</small>'}</div>`,
    page: 'activity',
    tools: `<button class="text-button" ${on('activity:ask')} ${canEnd(row) ? '' : 'disabled'}>Quit…</button>${segmented(
      'activity:show',
      [
        ['apps', 'Apps'],
        ['all', 'All Processes'],
      ],
      state.shows,
    )}<label class="search-field">${symbol('search', 2)}<input id="activity-search" value="${esc(state.wanted)}" placeholder="Search" aria-label="Search" autocomplete="off" spellcheck="false"></label>`,
    body: table(),
    footer: `<div class="activity-totals">${totals()}</div>`,
  };
}

const menus = () => {
  const row = find(state.chosen);
  const sort = (by, name) => item(name, 'activity:sort', by, { checked: state.by === by });
  const show = (what, name, keys) =>
    item(name, 'activity:show', what, { checked: state.shows === what, keys });
  return {
    File: item('Quit Process…', 'activity:ask', '', { keys: '⌥⌘Q', disabled: !canEnd(row) }),
    Edit: item('Find…', 'activity:find', '', { keys: '⌘F' }),
    View:
      show('apps', 'Apps', '⌘1') +
      show('all', 'All Processes', '⌘2') +
      line +
      sort('name', 'Sort by Name') +
      sort('cpu', 'Sort by Processor') +
      sort('memory', 'Sort by Memory'),
  };
};

function onKey(event) {
  if (getActive() !== APP || layerIsOpen() || document.body.matches('.locked, .overview')) return;
  if (event.ctrlKey && event.code === 'KeyF' && !event.altKey && !event.metaKey) {
    event.preventDefault();
    return $('#activity-search')?.focus();
  }
  if (event.ctrlKey || event.altKey || event.metaKey || !$('#menu').hidden) return;
  const inSearch = event.target.id === 'activity-search';
  if (inSearch && event.key === 'Escape' && state.wanted) {
    event.preventDefault();
    state.wanted = '';
    return renderWindow(APP);
  }
  const way = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (way) {
    const keys = rows().map((row) => row.key);
    if (!keys.length) return;
    event.preventDefault();
    const at = keys.indexOf(state.chosen);
    const next = at < 0 ? (way > 0 ? 0 : keys.length - 1) : at + way;
    if (!keys[next]) return;
    choose(keys[next]);
    reveal(next);
  } else if (event.key === 'Delete' && !inSearch) askEnd();
}

export const activity = {
  render,
  menus,
  init() {
    registerActions({
      'activity:show': (shows) => {
        Object.assign(state, { shows, chosen: null });
        renderWindow(APP);
        list()?.scrollTo(0, 0);
      },
      'activity:sort': (by) => {
        // The first click shows the largest first, and names from A.
        Object.assign(state, { by, up: state.by === by ? !state.up : by === 'name' });
        renderWindow(APP);
      },
      'activity:choose': choose,
      'activity:ask': () => askEnd(),
      'activity:end': end,
      'activity:find': () => $('#activity-search')?.focus(),
    });
    addContextMenu('.activity-row', ({ dataset }) => {
      choose(dataset.key);
      return item('Quit…', 'activity:ask', '', { disabled: !canEnd(find(dataset.key)) });
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'activity-search') return;
      state.wanted = target.value;
      renderWindow(APP);
    });
    document.addEventListener('keydown', onKey);
    document.addEventListener(
      'scroll',
      ({ target }) => {
        if (target === list() && Math.abs(firstRow() - drawn) >= STEP) renderWindow(APP);
      },
      true,
    );
    onWindowsChange(onWindows);
  },
};
