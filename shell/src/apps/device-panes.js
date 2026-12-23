/** The panes of System Settings that show and change the real computer. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, installed, onStatus, status } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { allZones, currentZone } from '../data/zones.js';
import {
  attempt,
  chosenLayouts,
  knownFacts,
  layouts,
  loadFacts,
  memoryOf,
  switchBluetooth,
  switchWifi,
  toggleLayout,
} from '../shell/device.js';
import { knownAccount } from '../shell/account.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import { initAccountPane, openAccountPane, updatesPart } from './account-pane.js';
import {
  button,
  group,
  heading,
  intro,
  row,
  slider,
  switchRow,
  toggle,
  value,
} from './settings-rows.js';

const draw = () => renderWindow('settings');
const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));
const buttons = (...list) => `<span class="setting-buttons">${list.join('')}</span>`;
const problem = (text) => (text ? `<p class="setting-problem" role="alert">${esc(text)}</p>` : '');
const LOOKING = value('Looking…', '');

/* ---------- Wi-Fi ---------- */

const wifi = { list: null, error: '', searching: false, busy: '' };

async function loadNetworks(search = false) {
  if (wifi.searching) return;
  wifi.searching = true;
  draw();
  try {
    wifi.list = await call('wifi.list', search);
    if (!wifi.busy) wifi.error = '';
  } catch (error) {
    wifi.error = error.message;
  }
  wifi.searching = false;
  draw();
}

const strengthOf = (signal) => (signal >= 65 ? 'Strong' : signal >= 40 ? 'Good' : 'Weak');

function networkRow({ name, signal, used, secured, known, company }) {
  const id = esc(name);
  const marks = `<span class="value" title="${strengthOf(signal)} signal">${secured ? symbol('lock', 2) : ''}<span style="opacity:${0.35 + signal / 154}">${symbol('wifi', 2)}</span></span>`;
  const about = [
    used ? 'Connected' : wifi.busy === name ? 'Connecting…' : '',
    `${strengthOf(signal)} signal`,
    secured ? '' : 'no password, so others can listen',
    company ? 'networks with a user name are not supported yet' : '',
  ];
  const actions = [
    known || used ? button('wifi:forget', name, 'Forget', Boolean(wifi.busy)) : '',
    used
      ? button('wifi:leave', name, 'Disconnect', Boolean(wifi.busy))
      : company
        ? ''
        : button('wifi:join', name, 'Connect', Boolean(wifi.busy)),
  ];
  return row(id, buttons(marks, ...actions), about.filter(Boolean).join(' · '));
}

function wifiPane() {
  const head = intro('wifi', 'Choose a network and control how this computer joins it.');
  const { network } = status() ?? {};
  if (!network) return head + group(LOOKING);
  if (!network.adapter)
    return (
      head +
      group(value('Wi-Fi', 'No adapter')) +
      problem(
        'This computer has no Wi-Fi adapter, or the system has no driver for it. A network cable works without one.',
      )
    );
  const power = group(switchRow('Wi-Fi', network.wifi, on('device:wifi')));
  if (!network.wifi) return head + power;
  const list = wifi.list ?? [];
  const rows = list.length
    ? list.map(networkRow)
    : [wifi.searching ? LOOKING : value('No networks found', '')];
  const again = wifi.searching ? 'Searching…' : 'Search Again';
  return `${head}${power}${problem(wifi.error)}${heading('Networks')}${group(...rows)}<div class="setting-end">${button('wifi:search', '', again, wifi.searching)}</div>`;
}

function askPassword(name, reason = '') {
  openLayer(
    `<form class="dialog password-dialog glass thick" data-form="wifi-password" data-network="${esc(name)}" role="dialog" aria-label="Password for the network"><span class="way-icon">${symbol('wifi')}</span><h2>Join “${esc(name)}”</h2><p>${reason ? esc(reason) : 'This network needs a password.'}</p><input id="wifi-password" type="password" aria-label="Password" autocomplete="off" spellcheck="false" required maxlength="64"><label><input type="checkbox" id="wifi-show"> Show password</label><div><button type="button" ${on('layer:close')}>Cancel</button><button class="primary">Join</button></div></form>`,
    { dim: true },
  );
  $('#wifi-password').focus();
}

async function joinNetwork(name, password = '') {
  Object.assign(wifi, { busy: name, error: '' });
  draw();
  const reason = await call('wifi.join', name, password).then(
    () => '',
    (error) => error.message,
  );
  wifi.busy = '';
  await loadNetworks();
  wifi.error = reason && `${name}: ${reason}`;
  draw();
  return reason;
}

async function submitPassword(form) {
  const { network } = form.dataset;
  const field = $('#wifi-password', form);
  const go = $('.primary', form);
  go.disabled = true;
  go.textContent = 'Joining…';
  const reason = await joinNetwork(network, field.value);
  if (!form.isConnected) return reason && notify('settings', network, reason);
  if (!reason) return closeLayer();
  go.disabled = false;
  go.textContent = 'Join';
  $('p', form).textContent = reason;
  field.select();
}

const wifiActions = {
  'device:wifi': async () => {
    const turnsOn = !status()?.network?.wifi;
    if (!(await switchWifi()) || !turnsOn) return;
    wifi.list = null;
    // The adapter needs a moment before it hears anything.
    await wait(2500);
    loadNetworks(true);
  },
  'wifi:search': () => loadNetworks(true),
  'wifi:join': async (name) => {
    const network = wifi.list?.find((other) => other.name === name);
    if (!network) return;
    if (network.secured && !network.known) return askPassword(name);
    const reason = await joinNetwork(name);
    if (reason && network.secured) askPassword(name, reason);
  },
  'wifi:leave': async (name) => {
    await attempt(name, 'wifi.leave', name);
    loadNetworks();
  },
  'wifi:forget': async (name) => {
    await attempt(name, 'wifi.forget', name);
    loadNetworks();
  },
};

/* ---------- Bluetooth ---------- */

const bluetooth = { list: null, error: '', searching: false, busy: '' };

async function loadDevices(search = false) {
  if (bluetooth.searching) return;
  bluetooth.searching = search;
  draw();
  try {
    bluetooth.list = await call('bluetooth.list', search);
  } catch (error) {
    bluetooth.error = error.message;
  }
  bluetooth.searching = false;
  draw();
}

function deviceRow({ address, name, paired, connected }) {
  const busy = Boolean(bluetooth.busy);
  const state =
    bluetooth.busy === address
      ? 'One moment…'
      : connected
        ? 'Connected'
        : paired
          ? 'Not connected'
          : 'Nearby';
  const change = connected ? 'disconnect' : 'connect';
  return row(
    esc(name),
    buttons(
      paired ? button('bluetooth:use', `${address} remove`, 'Forget', busy) : '',
      button('bluetooth:use', `${address} ${change}`, connected ? 'Disconnect' : 'Connect', busy),
    ),
    state,
  );
}

function bluetoothPane() {
  const head = intro('bluetooth', 'Connect headphones, mice and other accessories.');
  const { bluetooth: radio } = status() ?? {};
  if (!radio) return head + group(LOOKING);
  if (!radio.adapter)
    return (
      head +
      group(value('Bluetooth', 'No adapter')) +
      problem('This computer has no Bluetooth, or the system has no driver for it.')
    );
  const power = group(switchRow('Bluetooth', radio.on, on('device:bluetooth')));
  if (!radio.on) return head + power;
  const list = bluetooth.list ?? [];
  const mine = list.filter(({ paired }) => paired);
  const others = list.filter(({ paired }) => !paired);
  const nearby = others.length
    ? others.map(deviceRow)
    : [bluetooth.searching ? LOOKING : value('Nothing found', '')];
  const again = bluetooth.searching ? 'Searching…' : 'Search Again';
  return `${head}${power}${problem(bluetooth.error)}${mine.length ? heading('My devices') + group(...mine.map(deviceRow)) : ''}${heading('Nearby devices')}${group(...nearby)}<div class="setting-end">${button('bluetooth:search', '', again, bluetooth.searching)}</div><p class="setting-note">Put the device in pairing mode first. Devices that ask for a code, such as some keyboards, cannot connect yet.</p>`;
}

const bluetoothActions = {
  'device:bluetooth': async () => {
    const turnsOn = !status()?.bluetooth?.on;
    if ((await switchBluetooth()) && turnsOn) loadDevices(true);
  },
  'bluetooth:search': () => {
    bluetooth.error = '';
    loadDevices(true);
  },
  'bluetooth:use': async (value) => {
    const [address, what] = value.split(' ');
    Object.assign(bluetooth, { busy: address, error: '' });
    draw();
    await call('bluetooth.use', address, what).catch(({ message }) => (bluetooth.error = message));
    bluetooth.busy = '';
    loadDevices();
  },
};

/* ---------- Network, battery, sound, display ---------- */

function networkPane() {
  const head = intro('network', 'Everything that connects this computer to others.');
  const { network } = status() ?? {};
  if (!network) return head + group(LOOKING);
  const wireless = !network.adapter
    ? 'No adapter'
    : !network.wifi
      ? 'Off'
      : network.name
        ? `Connected to ${esc(network.name)}`
        : 'Not connected';
  return (
    head +
    group(
      value('Network cable', network.wired ? 'Connected' : 'Not connected'),
      value('Wi-Fi', wireless),
    ) +
    group(row('Firewall', '<span class="value">On</span>', 'Nothing can connect from outside'))
  );
}

const batteryStates = {
  Charging: 'Charging',
  Discharging: 'On battery',
  Full: 'Charged',
  'Not charging': 'Plugged in, not charging',
};

function batteryPane() {
  const head = intro('battery', 'How much is left, and where it shows.');
  if (!status()) return head + group(LOOKING);
  const { battery } = status();
  if (!battery) return head + group(value('Battery', 'This computer has none'));
  return (
    head +
    group(
      value('Charge', battery.charge == null ? 'Not known' : `${battery.charge}%`),
      value('State', batteryStates[battery.state] ?? 'Not known'),
      toggle('menuBattery', 'Show in menu bar'),
    )
  );
}

function soundPane() {
  const head = intro('sound', 'How loud this computer is.');
  if (!status()) return head + group(LOOKING);
  if (!status().sound) return head + group(value('Output', 'No sound output was found'));
  return (
    head +
    group(
      slider('volume', 'Output volume', 'Quiet', 'Loud'),
      row('Test', button('sound:test', '', 'Play a Sound')),
    )
  );
}

/** Two short, soft notes. */
function playTest() {
  const audio = new AudioContext();
  [523, 659].forEach((pitch, i) => {
    const start = audio.currentTime + 0.05 + i * 0.22;
    const note = new OscillatorNode(audio, { frequency: pitch });
    const loud = new GainNode(audio, { gain: 0 });
    loud.gain.setValueAtTime(0.0001, start);
    loud.gain.exponentialRampToValueAtTime(0.3, start + 0.02);
    loud.gain.exponentialRampToValueAtTime(0.0001, start + 0.5);
    note.connect(loud).connect(audio.destination);
    note.start(start);
    note.stop(start + 0.55);
    if (i) note.onended = () => audio.close();
  });
}

function displaysPane() {
  const real = status()?.brightness != null;
  const size = (pixels) => Math.round(pixels * devicePixelRatio);
  return (
    intro('displays', 'Brightness and size of this display.') +
    group(
      slider('brightness', 'Brightness', 'Dim', 'Bright', real ? 5 : 20, 100),
      value('Resolution', `${size(innerWidth)} × ${size(innerHeight)}`),
    ) +
    (real
      ? ''
      : '<p class="setting-note">The system cannot reach the light of this display. The slider only darkens the desktop, not the windows of other apps.</p>')
  );
}

/* ---------- General ---------- */

const gigabytes = (bytes) => `${(bytes / 1e9).toFixed(bytes < 1e10 ? 1 : 0)} GB`;
const nameOf = (facts) => [facts.maker, facts.model].filter(Boolean).join(' ') || 'Not known';

/** The facts about this computer, as pairs of a name and safe text. */
export const factRows = (facts) =>
  [
    ['Computer', nameOf(facts)],
    ['Processor', facts.processor && `${facts.processor}, ${facts.cores} threads`],
    ['Memory', `${memoryOf(facts)} GB`],
    [
      'Graphics',
      facts.graphics === 'hardware' ? 'Drawn by the graphics card' : 'Drawn by the processor',
    ],
    [
      facts.live ? 'Space in memory' : 'Storage',
      `${gigabytes(facts.free)} free of ${gigabytes(facts.disk)}`,
    ],
    ['Base', facts.base],
    ['Kernel', facts.kernel],
  ]
    .filter(([, text]) => text)
    .map(([name, text]) => [name, esc(text)]);

export const LIVE_NOTE = 'Live system: everything is forgotten at shutdown.';

/** The browser hears about a new time zone a moment later, so the choice is kept here. */
let zone = null;

function zoneRow() {
  const now = zone ?? currentZone();
  const options = allZones().map(
    (id) =>
      `<option value="${esc(id)}" ${id === now ? 'selected' : ''}>${esc(id.replaceAll('_', ' '))}</option>`,
  );
  return row(
    'Time zone',
    `<label class="select"><select id="time-zone" aria-label="Time zone">${options.join('')}</select>${symbol('select', 2.2)}</label>`,
  );
}

async function setZone(id) {
  zone = id;
  if (!(await attempt('The time zone was not changed', 'time.zone', id))) zone = null;
  draw();
}

function generalPane() {
  const facts = knownFacts();
  const rows = facts ? factRows(facts).map(([name, text]) => value(name, text)) : [LOOKING];
  return (
    intro('general', 'About this computer and its system.') +
    group(value('Universal OS', 'Version 0.1, an early test version'), ...rows) +
    (facts?.live ? `<p class="setting-note">${LIVE_NOTE}</p>` : '') +
    group(zoneRow()) +
    updatesPart() +
    group(
      row(
        'Reset the settings',
        button('restart', '', 'Reset…'),
        'Clears every choice made in the desktop. Your files stay.',
      ),
    )
  );
}

/* ---------- Keyboard, privacy ---------- */

export const layoutRows = () => {
  const chosen = chosenLayouts();
  const notes = chosen.length > 1 ? 'Press Alt and Shift together to change the language.' : '';
  return (
    heading('Languages') +
    group(
      ...Object.entries(layouts).map(([id, name]) =>
        switchRow(name, chosen.includes(id), on('keyboard:layout', id)),
      ),
    ) +
    (notes ? `<p class="setting-note">${notes}</p>` : '')
  );
};

const state = (name, text, detail) => row(name, `<span class="value">${text}</span>`, detail);

/** What an installed system has more than the live system. */
const installedStates = () => [
  state('Password and screen lock', 'On', 'The screen is also locked before the computer sleeps'),
  knownAccount()?.encrypted === false
    ? state('Disk encryption', 'Off', 'Whoever takes out the disk can read your files')
    : state('Disk encryption', knownAccount() ? 'On' : 'Not known', 'The password opens the disk'),
  state('Automatic updates', 'On', 'The version from before each update is kept'),
];

const privacyPane = () =>
  intro('privacy', 'What protects this computer today, and what is still missing.') +
  heading('Active') +
  group(
    ...(installed ? installedStates() : []),
    state('Firewall', 'On', 'Nothing can connect from outside'),
    state('Apps from Flathub', 'Separated', 'With the access that the maker of each app chose'),
    state(
      'Location',
      'Not used',
      'The desktop never looks for it. The weather uses the city you choose',
    ),
  ) +
  heading('Not ready yet') +
  group(
    ...(installed
      ? []
      : [
          state('Password and screen lock', 'Missing', 'They come with the installation on a disk'),
          state('Disk encryption', 'Missing', 'It comes with the installation on a disk'),
          state('Automatic updates', 'Missing', 'They come with the installation on a disk'),
        ]),
    state('Ask before access', 'Missing', 'For the camera, microphone and files of each app'),
    state('Private space for Windows apps', 'Missing', 'Install only Windows apps you trust'),
  );

/* ---------- All panes ---------- */

export const devicePanes = {
  wifi: wifiPane,
  bluetooth: bluetoothPane,
  network: networkPane,
  battery: batteryPane,
  sound: soundPane,
  displays: displaysPane,
  general: generalPane,
  privacy: privacyPane,
};

/** Gets what a pane needs when it opens. */
export function openDevicePane(id) {
  if (id === 'wifi' && status()?.network?.wifi) loadNetworks();
  if (id === 'bluetooth' && status()?.bluetooth?.on) loadDevices().then(() => loadDevices(true));
  if (id === 'general') loadFacts().then(draw);
  openAccountPane(id);
}

/** `openPane` tells which pane is on the screen, or null. */
export function initDevicePanes(openPane) {
  initAccountPane();
  registerActions({
    ...wifiActions,
    ...bluetoothActions,
    'sound:test': playTest,
    'keyboard:layout': toggleLayout,
  });
  let before = '';
  onStatus(({ network }) => {
    const now = JSON.stringify(network);
    if (now !== before && openPane() === 'wifi' && network?.wifi && !wifi.busy) loadNetworks();
    before = now;
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'wifi-password') submitPassword(target);
  });
  document.addEventListener('change', ({ target }) => {
    if (target.id === 'time-zone') setZone(target.value);
    if (target.id === 'wifi-show') $('#wifi-password').type = target.checked ? 'text' : 'password';
  });
}
