import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { iconFor } from '../data/apps.js';
import { symbol } from '../art/icons.js';
import { catalog, deviceNames, findApp, rate, sources, wayOf, ways } from '../data/catalog.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { needsSetup, progress } from './installer.js';
import { navGroup, sidebarNav } from './ui.js';

const state = { section: 'discover', query: '' };
const sourceIcon = {
  linux: 'linux',
  windows: 'windowsApp',
  android: 'android',
  web: 'web',
  apple: 'apple',
};

function button(app) {
  if (progress.has(app.id)) {
    return `<span class="progress-ring" data-progress="${app.id}" style="--done:${progress.get(app.id)}%" role="progressbar" aria-label="Installing"></span>`;
  }
  if (prefs.installed.includes(app.id))
    return `<button class="get" ${on('launch', app.id)}>Open</button>`;
  if (rate(app).level !== 'no') {
    const label = needsSetup(app) ? ways[wayOf(app)].setup.button : 'Get';
    return `<button class="get" ${on('install', app.id)} aria-label="${label} ${app.name}">${label}</button>`;
  }
  if (!app.alternative) return '<button class="get" disabled>Unavailable</button>';
  return `<button class="get" ${on('store:find', app.alternative)}>See ${findApp(app.alternative).name}</button>`;
}

function row(app) {
  const { level, label, reason } = rate(app);
  return `<article class="store-row">${iconFor(app.id)}<div><b>${app.name}</b><span>${app.about}</span><small class="rating ${level}">${label}${reason ? ` · ${reason}` : ''}</small></div>${button(app)}</article>`;
}

/** Ways that need something of the user's, and whether it is there. */
const devices = () =>
  Object.entries(ways)
    .filter(([, way]) => way.setup)
    .map(([id, { setup }]) => {
      const { name, icon, text, button: label, memory = 0 } = setup;
      const ready = prefs.connected.includes(id);
      const fits = prefs.memory >= memory;
      const status = ready
        ? 'Ready'
        : fits
          ? 'Not set up'
          : `Not for this computer · needs ${memory} GB`;
      const action = ready
        ? `<button class="get" ${on('setup:remove', id)}>${id === 'windowsSpace' ? 'Remove' : 'Disconnect'}</button>`
        : `<button class="get" ${fits ? on('setup:ask', id) : 'disabled'}>${fits ? label : 'Unavailable'}</button>`;
      return `<article class="store-row store-way"><span class="way-icon">${symbol(icon)}</span><div><b>${name}</b><span>${text}</span><small class="rating ${ready ? 'ok' : fits ? '' : 'no'}">${status}</small></div>${action}</article>`;
    })
    .join('');

function results() {
  const query = state.query.toLowerCase();
  if (!query && state.section === 'devices') return devices();
  const list = catalog.filter((app) =>
    query
      ? `${app.name} ${app.about}`.toLowerCase().includes(query)
      : state.section === 'discover' ||
        (state.section === 'installed'
          ? prefs.installed.includes(app.id)
          : app.source === state.section),
  );
  return list.length ? list.map(row).join('') : '<p class="empty">Nothing here yet</p>';
}

function hero() {
  if (state.section !== 'discover' || state.query) return '';
  return `<div class="hero"><div><small>One Store</small><h2>Apps from every system, in one place</h2><p>The Store picks the best way to run each app and rates it for your computer.</p></div><div class="hero-icons">${['vlc', 'npp', 'gimp', 'wa', 'code', 'krita'].map(iconFor).join('')}</div></div>`;
}

function render() {
  const section = (id, name, icon) => ({
    action: 'store:section',
    value: id,
    name,
    icon: symbol(icon),
    selected: id === state.section && !state.query,
  });
  return {
    title: state.query
      ? 'Results'
      : state.section === 'discover'
        ? 'Discover'
        : state.section === 'devices'
          ? 'Your devices'
          : (sources[state.section] ?? 'Installed'),
    className: 'store',
    sidebar: `<label class="search-field">${symbol('search', 2)}<input id="store-search" placeholder="Search" aria-label="Search the Store" value="${esc(state.query)}"></label>${sidebarNav(
      navGroup('', [
        section('discover', 'Discover', 'star'),
        section('installed', 'Installed', 'archive'),
        section('devices', 'Your devices', 'laptop'),
      ]) +
        navGroup(
          'Sources',
          Object.entries(sources).map(([id, name]) => section(id, name, sourceIcon[id])),
        ),
    )}`,
    body: `${hero()}<p class="store-device">Rated for: ${deviceNames[prefs.memory]}, ${prefs.memory} GB. Sample ratings.</p><div class="store-grid" id="store-results">${results()}</div>`,
  };
}

export const store = {
  render,
  init() {
    registerActions({
      'store:section': (id) => {
        Object.assign(state, { section: id, query: '' });
        renderWindow('store');
      },
      'store:find': (id) => {
        runAction('layer:close', '');
        Object.assign(state, { section: 'discover', query: findApp(id).name });
        openWindow('store');
        renderWindow('store');
      },
    });
    document.addEventListener('input', (event) => {
      if (event.target.id !== 'store-search') return;
      const caret = event.target.selectionStart;
      state.query = event.target.value;
      renderWindow('store');
      const input = $('#store-search');
      input.focus();
      input.setSelectionRange(caret, caret);
    });
  },
};
