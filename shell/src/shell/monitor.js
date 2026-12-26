/**
 * The monitor in the menu bar, and the panel below it. The computer sends its readings by itself
 * (system/src/monitor.rs), and only while the monitor is on.
 */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { patch } from '../core/patch.js';
import { onPrefChange, prefs, setPref } from '../core/prefs.js';
import { call, onSystem, system } from '../core/system.js';
import { appOf, arrange, compare, groupsOf, sampleLook } from '../data/activity.js';
import { iconFor } from '../data/apps.js';
import { formatBytes } from '../data/home-files.js';
import {
  kinds,
  moveKind,
  orderOf,
  pathOf,
  reading,
  remember,
  sampleNews,
  shownKinds,
  SPAN,
  topOf,
} from '../data/monitor.js';
import { symbol } from '../art/icons.js';
import { closePopovers, togglePopover } from './overlays.js';
import { openWindow, renderWindow, windows } from './windows.js';

/** What this computer can tell, as soon as it was asked. */
let sources = null;
let asking = false;
let past = [];
let sampling = null;

export const monitorSources = () => sources;
const shown = () => shownKinds(prefs.monitorOrder, prefs.monitorShows, sources);
const newest = () => past.at(-1)?.news;

/** The share of one processor core that the readings took in the last minutes, or null. */
export function monitorCost() {
  const costs = past.map(({ news }) => news.own).filter((own) => own != null);
  return costs.length ? costs.reduce((sum, own) => sum + own, 0) / costs.length : null;
}

/* ---------- The menu bar ---------- */

/** The small graph has a point every other pixel. */
const POINTS = 16;

const readingsOf = (kind, news) => news.map((one) => reading(kind, one.news)).filter(Boolean);

function small(kind) {
  const now = reading(kind, newest());
  const style = prefs.monitorStyle;
  const picture = symbol(kinds[kind].symbol, 2.2);
  if (!now) return `<span data-key="${kind}">${picture}</span>`;
  let html = kind === 'network' && style.includes('number') ? '' : picture;
  if (style.includes('number'))
    html += `<b class="${now.lines.length > 1 ? 'two' : ''}">${now.lines.map((line) => `<span>${line}</span>`).join('')}</b>`;
  if (style.includes('bar')) {
    const share = Math.min(1, Math.max(...now.values) / topOf(kind, readingsOf(kind, past)));
    const isHigh = topOf(kind, []) === 100 && share > 0.9;
    html += `<i class="monitor-bar ${isHigh ? 'high' : ''}"><i style="height:${Math.round(share * 100)}%"></i></i>`;
  }
  if (style.includes('graph')) {
    const every = Number(prefs.monitorEvery) * 1000;
    const last = past.slice(-POINTS);
    const box = {
      now: last.at(-1).at,
      span: (POINTS - 1) * every,
      top: topOf(kind, readingsOf(kind, last)),
      width: 30,
      height: 13,
      isArea: true,
    };
    const points = last.map(({ at, news }) => [
      at,
      Math.max(...(reading(kind, news)?.values ?? [])),
    ]);
    html += `<svg class="monitor-graph" viewBox="0 0 30 13" aria-hidden="true"><path d="${pathOf(points, box)}"/></svg>`;
  }
  return `<span data-key="${kind}" class="of-${kind}">${html}</span>`;
}

function drawBar() {
  const button = $('#menu-monitor');
  const all = shown();
  button.hidden = !prefs.monitor || !all.length;
  if (button.hidden) return;
  patch(button, all.map(small).join(''));
  const say = (kind) => {
    const now = reading(kind, newest());
    return now && `${kinds[kind].name} ${now.text}`;
  };
  button.setAttribute('aria-label', `Monitor. ${all.map(say).filter(Boolean).join(', ')}`);
}

/* ---------- The panel ---------- */

/** Programs are only asked for while the panel is open. */
const EACH = 3000;
const SOON = 700;
const MOST = 5;
let last = null;
let programs = null;
let timer = null;

const isOpen = () => !$('#monitor').hidden && !$('#monitor').dataset.leaving;

const icons = new Map();
/** The drawing of an icon is new each time, so a row keeps the one that it has. */
export function iconOf(group) {
  if (!icons.has(group)) {
    const app = appOf(group);
    const kind = { desktop: 'desktop', system: 'cog' }[group] ?? 'applications';
    icons.set(group, app ? iconFor(app) : `<i class="activity-kind">${symbol(kind)}</i>`);
  }
  return icons.get(group);
}

async function look() {
  clearTimeout(timer);
  if (!isOpen()) return;
  try {
    const now = system ? await call('processes.list') : sampleLook();
    const seen = compare(last, now);
    last = now;
    if (seen.cpu != null)
      programs = arrange(groupsOf(seen.processes), { by: 'cpu', up: false, wanted: '' }).slice(
        0,
        MOST,
      );
  } catch {
    // The list stays as it was. Activity says what is wrong.
  }
  if (!isOpen()) return;
  drawPanel();
  timer = setTimeout(look, programs ? EACH : SOON);
}

function part(kind) {
  const now = reading(kind, newest());
  const { name, symbol: sign } = kinds[kind];
  const top = topOf(kind, readingsOf(kind, past));
  const box = { now: past.at(-1)?.at ?? 0, span: SPAN, top, width: 276, height: 34 };
  const lines = (now?.values ?? []).map((_, i) => {
    const points = past
      .map(({ at, news }) => [at, reading(kind, news)?.values[i]])
      .filter(([, value]) => value != null);
    const area = i ? '' : `<path class="area" d="${pathOf(points, { ...box, isArea: true })}"/>`;
    return `${area}<path class="line ${i ? 'second' : ''}" d="${pathOf(points, box)}"/>`;
  });
  return `<section data-key="${kind}"><h3>${symbol(sign, 2)}${name}<b>${now?.text ?? '–'}</b></h3><p>${now?.about ?? ''}</p><svg viewBox="0 0 276 34" preserveAspectRatio="none" aria-hidden="true">${lines.join('')}</svg></section>`;
}

function drawPanel() {
  const rows = (programs ?? []).map(
    ({ group, name, cpu, memory }) =>
      `<li data-key="${esc(group)}">${iconOf(group)}<span dir="auto">${esc(name)}</span><small>${cpu.toFixed(1)}%</small><small>${formatBytes(memory)}</small></li>`,
  );
  patch(
    $('#monitor'),
    `${shown().map(part).join('')}<section data-key="programs"><h3>${symbol('applications', 2)}Using the most</h3><ul>${rows.join('') || '<li data-key="wait">Searching…</li>'}</ul></section><footer data-key="end"><button class="text-button" ${on('monitor:settings')}>Settings…</button><button class="text-button" ${on('monitor:activity')}>Open Activity</button></footer>`,
  );
}

function openPanel(_, button) {
  if (!togglePopover('#monitor', button)) return;
  last = programs = null;
  drawPanel();
  const panel = $('#monitor');
  const middle = button.offsetLeft + button.offsetWidth / 2 - panel.offsetWidth / 2;
  panel.style.left = `${Math.max(8, Math.min(middle, innerWidth - panel.offsetWidth - 8))}px`;
  look();
}

/* ---------- News and settings ---------- */

function hear(news) {
  if (!prefs.monitor) return;
  past = remember(past, news, Date.now());
  drawBar();
  if (isOpen()) drawPanel();
}

/** Tells the computer what is wanted. It sends nothing while this is an empty list. */
function apply() {
  const wanted = prefs.monitor ? shown() : [];
  const every = Number(prefs.monitorEvery);
  if (!prefs.monitor) past = [];
  if (system) call('monitor.set', { every, kinds: wanted }).catch(() => {});
  else {
    clearInterval(sampling);
    if (wanted.length) {
      sampling = setInterval(() => hear(sampleNews(Date.now())), every * 1000);
      hear(sampleNews(Date.now()));
    }
  }
  drawBar();
}

/** Asks once what this computer can tell. The settings and the monitor need it. */
export async function askSources() {
  if (sources || asking || !system) return;
  asking = true;
  sources = await call('monitor.sources').catch(() => null);
  asking = false;
  if (!sources) return;
  if (prefs.monitor) apply();
  if (windows.has('settings')) renderWindow('settings');
}

export function initMonitor() {
  registerActions({
    monitor: openPanel,
    'monitor:activity': () => (closePopovers(), openWindow('activity')),
    'monitor:settings': () => (closePopovers(), runAction('settings:open', 'menu-bar')),
    'monitor:show': (kind) => {
      const shows = prefs.monitorShows;
      setPref(
        'monitorShows',
        shows.includes(kind) ? shows.filter((other) => other !== kind) : [...shows, kind],
      );
    },
    'monitor:move': (value) => {
      const [kind, step] = value.split('=');
      setPref('monitorOrder', moveKind(orderOf(prefs.monitorOrder), kind, Number(step)));
    },
  });
  onPrefChange((key) => key.startsWith('monitor') && apply());
  if (system) onSystem('monitor', hear);
  if (prefs.monitor) askSources();
  // Also when it is off: the computer does not know yet that this page was loaded again.
  apply();
}
