import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { defaults, prefs, setPref } from '../core/prefs.js';
import { installed, system } from '../core/system.js';
import { avatar, folderColors, symbol } from '../art/icons.js';
import { getWallpaper, hasOwnWallpaper, thumbnail, wallpapers } from '../art/wallpapers.js';
import { deviceNames, memoryOptions, modes, rate, findApp } from '../data/catalog.js';
import { iconFor } from '../data/apps.js';
import { settingsPanes } from '../data/settings-panes.js';
import { accents } from '../shell/appearance.js';
import { cornerActions, corners } from '../shell/hot-corners.js';
import { openWindow, renderWindow, windows } from '../shell/windows.js';
import { initDevice } from '../shell/device.js';
import { initialsOf, knownAccount, loadAccount } from '../shell/account.js';
import { usersPane } from './account-pane.js';
import { defaultsPane } from './defaults-pane.js';
import { capturePane } from './capture-pane.js';
import { devicePanes, initDevicePanes, layoutRows, openDevicePane } from './device-panes.js';
import { menuBarPane } from './menu-bar-pane.js';
import { driversPane } from './drivers-pane.js';
import { drawSample, initNotificationsPane, notificationsPane } from './notifications-pane.js';
import { initPhonePane, phonePane } from './phone-pane.js';
import { pointerPane } from './pointer-pane.js';
import { powerPane } from './power-pane.js';
import {
  group,
  heading,
  intro,
  paneIcon,
  row,
  select,
  slider,
  toggle,
  value,
} from './settings-rows.js';
import { toolGroup } from './ui.js';

/** What "Original look" puts back. */
const LOOK = [
  'accent',
  'accentHue',
  'accentShade',
  'glass',
  'sidebarGlass',
  'windowTint',
  'reduceGlass',
  'highlight',
  'iconStyle',
  'folderColor',
];
const state = { pane: 'appearance', back: [], forward: [], query: '' };

/* ---------- Pictures and colors ---------- */

/** Cards with a picture, used for themes and icon styles. */
const pictureChoice = (key, options) =>
  `<div class="picture-choice">${options.map(([id, name, art]) => `<button ${on('pref:set', `${key}=${id}`)} aria-pressed="${prefs[key] === id}">${art}<span>${name}</span></button>`).join('')}</div>`;
const themeArt = (id) => {
  const half = (dark) =>
    `<i class="${dark ? 'dark' : ''}" style="background-image:url(${thumbnail(prefs.wallpaper, dark)})"><u></u></i>`;
  return `<span class="theme-art">${id === 'auto' ? half(false) + half(true) : half(id === 'dark')}</span>`;
};
const iconStyleArt = (id) => {
  const saved = prefs.iconStyle;
  prefs.iconStyle = id;
  const art = `<span class="icon-art">${iconFor('calendar')}${iconFor('files')}</span>`;
  prefs.iconStyle = saved;
  return art;
};
const RAINBOW = 'conic-gradient(#f55,#fb3,#5c5,#39f,#b5f,#f55)';
const swatches = (key, options) =>
  `<div class="swatches">${options.map(([id, name, color]) => `<button ${on('pref:set', `${key}=${id}`)} aria-pressed="${prefs[key] === id}" aria-label="${name}" title="${name}" style="--color:${color}"></button>`).join('')}</div>`;
const folderSwatches = (key) => {
  const names = {
    auto: 'Automatic',
    purple: 'Purple',
    pink: 'Pink',
    orange: 'Orange',
    green: 'Green',
    graphite: 'Graphite',
  };
  return swatches(
    key,
    Object.entries(folderColors).map(([id, color]) => [
      id,
      names[id],
      id === 'auto' ? RAINBOW : color,
    ]),
  );
};

/** Draws ⇧⌘N as three keys. */
const keycaps = (keys) => {
  const parts = keys.match(/[⌃⌥⇧⌘]|[^⌃⌥⇧⌘]+/g);
  return `<span class="keycaps">${parts.map((key) => `<kbd>${esc(key)}</kbd>`).join('')}</span>`;
};

const shortcutGroups = [
  [
    'Apps and windows',
    [
      ['Switch between open apps', '⌘⇥', '⇧⌘⇥'],
      ['Hide the app', '⌘H'],
      ['Minimize the window', '⌘M'],
      ['Close the tab or window', '⌘W'],
      ['Quit the app', '⌘Q'],
      ['Full screen', '⌃⌘F'],
      ['Force quit', '⌥⌘⎋'],
    ],
  ],
  [
    'Tabs',
    [
      ['New tab', '⌘T'],
      ['Next and previous tab', '⌃⇥', '⌃⇧⇥'],
      ['Go to a tab in Browser and Terminal', '⌘1', '⌘9'],
      ['Show all tabs', '⇧⌘\\'],
      ['Show or hide the tab bar', '⇧⌘T'],
    ],
  ],
  [
    'Screenshots',
    [
      ['Picture of the whole screen', '⇧⌘3'],
      ['Picture of an area or a window', '⇧⌘4'],
      ['Tools and recording', '⇧⌘5'],
    ],
  ],
  [
    'Desktops',
    [
      ['Move between desktops', '⌃←', '⌃→'],
      ['Mission Control', '⌃↑', 'F3'],
      ['Windows of the app in front', '⌃↓'],
      ['Show the desktop', 'F11'],
    ],
  ],
  [
    'System',
    [
      ['Search', '⌘Space', '⌃Space'],
      ['Apps', 'F4'],
      ['Settings', '⌘,'],
      ['Hide or show the Dock', '⌥⌘D'],
      ['Lock the screen', '⌃⌘Q'],
    ],
  ],
  [
    'Text Editor',
    [
      ['Save, and save as', '⌘S', '⇧⌘S'],
      ['Find, and replace', '⌘F', '⌥⌘F'],
      ['Next and previous match', '⌘G', '⇧⌘G'],
      ['Bigger and smaller text', '⌘+', '⌘-'],
    ],
  ],
  [
    'Activity',
    [
      ['Apps, and all processes', '⌘1', '⌘2'],
      ['Quit what is chosen', '⌥⌘Q'],
    ],
  ],
];

/* ---------- Panes ---------- */

/** What a browser and the test app show. On the system, `devicePanes` take over their names. */
const panes = {
  wifi: () =>
    intro('wifi', 'Choose a network and control how this computer joins it. Sample networks.') +
    group(toggle('wifi', 'Wi-Fi')) +
    (prefs.wifi
      ? group(
          row(
            'Home',
            `<span class="value">${symbol('check', 2.4)}${symbol('lock', 2)}${symbol('wifi', 2)}</span>`,
            'Connected',
          ),
        )
      : ''),
  bluetooth: () =>
    intro('bluetooth', 'Connect headphones, keyboards and other accessories.') +
    group(toggle('bluetooth', 'Bluetooth')) +
    group(value('Nearby devices', 'None')),
  network: () =>
    intro('network', 'Everything that connects this computer to others.') +
    group(value('Wi-Fi', prefs.wifi ? 'Connected' : 'Off'), value('Firewall', 'On by default')),
  battery: () =>
    intro('battery', 'Battery level is a sample.') +
    group(value('Charge', '86%'), toggle('menuBattery', 'Show in menu bar')),
  general: () =>
    intro('general', 'About this computer and software updates.') +
    group(
      value('Version', 'Prototype 0.1'),
      select(
        'memory',
        'Preview as',
        memoryOptions.map((gb) => [gb, `${gb} GB`]),
        deviceNames[prefs.memory],
      ),
      toggle('autoUpdates', 'Automatic updates', 'With rollback if an update fails'),
    ) +
    group(
      row(
        'Reset the prototype',
        `<button class="text-button" ${on('settings:ask-reset')}>Reset…</button>`,
        'Notes, reminders, events and apps stay',
      ),
    ),
  accessibility: () =>
    intro('accessibility', 'Make the interface easier to see and use.') +
    group(
      toggle('reduceGlass', 'Reduce glass', 'Solid surfaces. Fastest on old computers.'),
      toggle('reduceMotion', 'Reduce motion'),
    ),
  appearance: () =>
    pictureChoice('theme', [
      ['auto', 'Auto', themeArt('auto')],
      ['light', 'Light', themeArt('light')],
      ['dark', 'Dark', themeArt('dark')],
    ]) +
    (system ? '<p class="setting-note">Auto is dark from 7 PM to 6 AM.</p>' : '') +
    group(
      slider('glass', 'Liquid glass', 'Clear', 'Tinted'),
      slider('sidebarGlass', 'Sidebar transparency', 'Solid', 'Clear'),
      toggle('reduceGlass', 'Reduce glass', 'Best for computers without a graphics card'),
    ) +
    heading('Theme') +
    group(
      row(
        'Color',
        swatches('accent', [
          ...Object.entries(accents).map(([id, [name, color]]) => [id, name, color]),
          ['custom', 'Your own color', RAINBOW],
        ]),
      ),
      ...(prefs.accent === 'custom'
        ? [
            slider('accentHue', 'Hue', '', '', 0, 360, 'hue'),
            slider('accentShade', 'Shade', 'Deep', 'Bright', 0, 100, 'shade'),
          ]
        : []),
      slider('windowTint', 'Color in windows', 'None', 'Strong'),
      row('Text highlight', folderSwatches('highlight')),
    ) +
    heading('Icon &amp; folder style') +
    pictureChoice('iconStyle', [
      ['default', 'Default', iconStyleArt('default')],
      ['dark', 'Dark', iconStyleArt('dark')],
      ['clear', 'Clear', iconStyleArt('clear')],
      ['tinted', 'Tinted', iconStyleArt('tinted')],
    ]) +
    group(row('Folder color', folderSwatches('folderColor'))) +
    group(
      row(
        'Original look',
        `<button class="text-button" ${on('look:reset')}>Reset</button>`,
        'Colors, glass and icons. Your wallpaper and dock stay.',
      ),
    ),
  dock: () =>
    heading('Dock') +
    group(
      slider('dockSize', 'Size', 'Small', 'Large', 36, 80),
      toggle('dockMagnify', 'Magnification'),
      select('minimizeEffect', 'Minimize windows using', [
        ['genie', 'Genie effect'],
        ['scale', 'Scale effect'],
      ]),
      toggle('minimizeToIcon', 'Minimize windows into the app icon'),
      toggle('dockHide', 'Hide and show the dock automatically'),
    ) +
    heading('Desktop &amp; Stage Manager') +
    group(
      toggle('stageManager', 'Stage Manager', 'One window in the middle, the others on the left'),
      row('Widgets', `<button class="text-button" ${on('widgets:edit')}>Edit…</button>`),
    ) +
    heading('Mission Control') +
    group(
      value('Show all windows', keycaps('⌃↑') + keycaps('F3')),
      value('Show windows of one app', keycaps('⌃↓')),
      value('Show desktop', keycaps('F11')),
      row(
        'All shortcuts',
        `<button class="text-button" ${on('settings:open', 'keyboard')}>Keyboard…</button>`,
      ),
    ) +
    heading('Hot corners') +
    group(
      ...Object.entries(corners).map(([key, name]) =>
        select(
          key,
          name,
          Object.entries(cornerActions).map(([id, action]) => [id, action.name]),
        ),
      ),
    ),
  displays: () =>
    intro('displays', 'Brightness and size of this display.') +
    group(
      slider('brightness', 'Brightness', 'Dim', 'Bright', 20, 100),
      value('Resolution', `${innerWidth} × ${innerHeight}`),
    ),
  'menu-bar': menuBarPane,
  search: () =>
    intro('search', 'Find apps and settings, and do quick sums.') +
    group(value('Open Search', 'Ctrl K or Ctrl Space')),
  wallpaper: () =>
    `<div class="wallpaper-now"><img src="${thumbnail(prefs.wallpaper)}" alt=""><div><h2>${getWallpaper(prefs.wallpaper).name}</h2><p>${prefs.wallpaper === 'own' ? 'The same by day and by night.' : 'Changes with light and dark appearance.'}</p></div></div>` +
    (system
      ? `<div class="setting-end"><button class="text-button" ${on('window:open', 'photos')}>Choose Your Own Picture…</button></div>`
      : '') +
    heading('Universal OS') +
    `<div class="wallpaper-choice">${Object.entries({
      ...(hasOwnWallpaper() ? { own: getWallpaper('own') } : {}),
      ...wallpapers,
    })
      .map(
        ([id, w]) =>
          `<button ${on('pref:set', `wallpaper=${id}`)} aria-pressed="${prefs.wallpaper === id}"><img src="${thumbnail(id)}" alt=""><span>${w.name}</span></button>`,
      )
      .join('')}</div>`,
  notifications: notificationsPane,
  capture: capturePane,
  sound: () =>
    intro('sound', 'Output volume. The prototype plays no sound.') +
    group(slider('volume', 'Output volume', 'Quiet', 'Loud')),
  focus: () =>
    intro('focus', 'Keep banners away while you work.') + group(toggle('focus', 'Focus')),
  keyboard: () =>
    intro('keyboard', 'Shortcuts work like on a Mac. The keys next to the space bar are ⌘.') +
    group(
      value('⌘ Command', 'Alt or the Windows key'),
      value('⌥ Option', 'Alt and the Windows key together, with ⌘'),
      value('⌃ Control', 'Ctrl'),
      ...(globalThis.host && !system
        ? [
            toggle(
              'captureKeys',
              'Use Alt Tab and the Windows key here',
              'While Universal OS is in front, these keys do not reach Windows. Alt F4 still closes it. Windows never passes on Alt Space, so search with the Windows key and Space.',
            ),
          ]
        : []),
    ) +
    (system ? layoutRows() : '') +
    shortcutGroups
      .map(
        ([name, rows]) =>
          heading(name) +
          group(...rows.map(([label, ...keys]) => value(label, keys.map(keycaps).join('')))),
      )
      .join(''),
  mode: () =>
    intro('mode', 'One light system. Each mode only adds the tools you need.') +
    `<div class="group">${Object.entries(modes)
      .map(([id, mode]) => {
        const small = prefs.memory < mode.memory;
        return `<button class="setting mode" ${on('mode:set', id)} aria-pressed="${prefs.mode === id}"><span>${mode.name}<small>${mode.about}${small ? ` Best with ${mode.memory} GB.` : ''}</small></span>${prefs.mode === id ? symbol('check', 2.6) : ''}</button>`;
      })
      .join('')}</div>` +
    (modes[prefs.mode].apps.length
      ? heading('Suggested apps') +
        `<div class="group">${modes[prefs.mode].apps.map((id) => row(findApp(id).name, `<button class="text-button" ${on('store:find', id)}>View in Store</button>`, rate(findApp(id)).label)).join('')}</div>`
      : ''),
  defaults: defaultsPane,
  users: usersPane,
  drivers: driversPane,
  phone: phonePane,
  pointer: pointerPane,
  power: powerPane,
  privacy: () =>
    intro('privacy', 'Control what apps can reach. These are planned defaults.') +
    group(
      toggle('isolateWindowsApps', 'Isolate Windows apps', 'Each app gets its own private space'),
      toggle('askBeforeAccess', 'Ask before access', 'Camera, microphone, location and files'),
    ) +
    group(
      value('Disk encryption', 'Offered while installing'),
      value('App confinement', 'AppArmor'),
    ),
};

if (system) Object.assign(panes, devicePanes);

/* ---------- Window ---------- */

function sidebarItems() {
  const query = state.query.toLowerCase();
  const list = settingsPanes.filter((pane) =>
    `${pane.name} ${pane.words ?? ''}`.toLowerCase().includes(query),
  );
  if (!list.length) return '<p class="empty">No results</p>';
  let last = list[0].group;
  return list
    .map((pane) => {
      const gap = pane.group !== last ? '<hr>' : '';
      last = pane.group;
      return `${gap}<button ${on('settings:open', pane.id)} ${pane.id === state.pane ? 'aria-current="page"' : ''}>${paneIcon(pane)}<span>${pane.name}</span></button>`;
    })
    .join('');
}

function accountButton() {
  const show = (picture, name, detail) =>
    `${avatar(esc(picture), 140)}<span><b>${esc(name)}</b><small>${detail}</small></span>`;
  if (!system) return show('DU', 'Demo User', 'Local account');
  if (!installed) return show('U', 'This computer', 'Live system, no password');
  const name = knownAccount()?.name ?? 'This computer';
  return show(initialsOf(name), name, 'Local account');
}

const render = () => ({
  className: 'settings',
  title: settingsPanes.find((pane) => pane.id === state.pane).name,
  leading: toolGroup([
    { action: 'settings:back', label: 'Back', icon: 'back', disabled: !state.back.length },
    {
      action: 'settings:forward',
      label: 'Forward',
      icon: 'forward',
      disabled: !state.forward.length,
    },
  ]),
  sidebar: `<label class="search-field">${symbol('search', 2)}<input id="settings-search" placeholder="Search" aria-label="Search settings" value="${esc(state.query)}"></label><nav data-scroll="sidebar" id="settings-nav"><button class="account" ${on('settings:open', 'users')}>${accountButton()}</button><div>${sidebarItems()}</div></nav>`,
  body: panes[state.pane](),
  ready: drawSample,
});

function show(id) {
  if (id !== state.pane) {
    state.back.push(state.pane);
    state.forward = [];
    state.pane = id;
  }
  openWindow('settings');
  renderWindow('settings');
  $('[data-window="settings"] .body').scrollTop = 0;
  if (system) openDevicePane(id);
}

function step(from, to) {
  if (!from.length) return;
  to.push(state.pane);
  state.pane = from.pop();
  renderWindow('settings');
  if (system) openDevicePane(state.pane);
}

export const settings = {
  render,
  init() {
    // The window can be drawn before the computer has said who uses it.
    if (installed) loadAccount().then(() => windows.has('settings') && renderWindow('settings'));
    initDevice();
    initNotificationsPane();
    initPhonePane();
    if (system) initDevicePanes(() => (windows.has('settings') ? state.pane : null));
    registerActions({
      'settings:open': (id) => {
        $('#layer').hidden = true;
        show(id);
      },
      'settings:back': () => step(state.back, state.forward),
      'settings:forward': () => step(state.forward, state.back),
      'pref:set': (pair) => {
        const [key, choice] = pair.split('=');
        setPref(key, choice);
      },
      'mode:set': (id) => setPref('mode', id),
      'look:reset': () => {
        for (const key of LOOK) prefs[key] = defaults[key];
        // One change is enough to save and draw them all.
        setPref('theme', defaults.theme);
      },
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'settings-search') return;
      state.query = target.value.trim();
      $('#settings-nav > div').innerHTML = sidebarItems();
    });
  },
};
