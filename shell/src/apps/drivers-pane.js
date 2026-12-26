/** Drivers: every part of the computer, whether it works, and one button that helps. */
import { listed } from '../core/language.js';
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, installed, system } from '../core/system.js';
import {
  describePart,
  keySteps,
  newsOf,
  question,
  remediesOf,
  remedyName,
  stepName,
  summary,
} from '../data/drivers.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import {
  button,
  group,
  heading,
  intro,
  paneIcon,
  problem,
  row,
  switchRow,
} from './settings-rows.js';

/** { parts, kernel, secureBoot, work: { running, step, error, … } or null in a live system } */
let view = null;
let error = '';
let looking = false;
let isOpen = () => false;
let timer;

const draw = () => isOpen() && renderWindow('settings');

/** Looks at the computer. While something is installed, only the progress is asked for. */
async function load(name = 'drivers.list') {
  clearTimeout(timer);
  looking = name === 'drivers.find';
  if (looking) draw();
  try {
    view = await call(name);
    error = '';
  } catch ({ message }) {
    error = message;
  }
  looking = false;
  draw();
  if (view?.work?.running) timer = setTimeout(follow, 2000);
}

async function follow() {
  if (!isOpen()) return;
  const work = await call('drivers.work').catch(() => view.work);
  if (!work?.running) return load();
  view.work = work;
  draw();
  timer = setTimeout(follow, 2000);
}

async function send(name, ...args) {
  try {
    await call(name, ...args);
  } catch ({ message }) {
    notify('settings', 'The drivers were not changed', message);
  }
  return load();
}

/* ---------- The pane ---------- */

const facts = () => ({ kernel: view.kernel, restart: view.work?.restart });
const isBusy = () => looking || Boolean(view?.work?.running);

function partRow(part) {
  const about = describePart(part, facts());
  const detail = [
    about.name === about.kind ? '' : esc(about.name),
    esc(about.reason),
    about.driver ? `<span class="driver">${esc(about.driver)}</span>` : '',
  ].filter(Boolean);
  const go = about.go
    ? button(
        'drivers:fix',
        esc(part.remedy),
        about.go,
        isBusy() || (!installed && isForKeeper(part)),
      )
    : '';
  return `<div class="setting part">${paneIcon(about)}<span>${about.kind}<small>${detail.join('<br>')}</small></span><span class="setting-buttons"><b class="state ${about.tone}">${about.state}</b>${go}</span></div>`;
}

/** What only an installed system can do. Switches also work when it runs from a stick. */
const SWITCHES = ['wifi-on', 'bluetooth-on', 'sound-on', 'sound-again'];
const isForKeeper = ({ remedy }) => !SWITCHES.includes(remedy);

const able = () =>
  remediesOf(view.parts.filter((part) => part.remedy && (installed || !isForKeeper(part))));

function topRow() {
  const { work, parts } = view;
  if (work?.running)
    return row(
      esc(stepName(work.step)),
      '<progress class="working" aria-label="Working"></progress>',
      'You can continue working.',
    );
  const many = able().length > 1;
  return row(
    looking ? 'Searching…' : summary(parts),
    `<span class="setting-buttons">${button('drivers:find', '', 'Find Problems', isBusy())}${many ? button('drivers:fix-all', '', 'Fix All', isBusy()) : ''}</span>`,
    work?.restart ? 'Restart to use the new drivers.' : '',
  );
}

/** Secure Boot lets nobody but a person at the keyboard add a key. */
const keyPart = ({ code }) =>
  heading('One step requires your action') +
  `<div class="group key-steps"><p>Secure Boot only starts drivers whose key it recognizes. The driver was built on this computer, so its key is new. This is required once.</p>${
    code
      ? `<ol>${keySteps.map((step) => `<li>${step}</li>`).join('')}</ol><output aria-label="Code">${esc(code)}</output><p>Write it down. It is not shown on the blue screen.</p>`
      : ''
  }<div>${button('drivers:code', '', code ? 'New Code' : 'Get a Code')}${code ? `<button class="text-button" ${on('power:ask-restart')}>Restart…</button>` : ''}</div></div>`;

function workPart(work) {
  const { needsKey, restart, failed = [], running } = work;
  if (running) return '';
  return (
    problem(work.error) +
    (failed.length
      ? problem(
          `The desktop did not start with ${listed(failed.map(remedyName))}, so the previous system is in use again.`,
        )
      : '') +
    (needsKey ? keyPart(work) : '') +
    (restart && !needsKey
      ? group(
          row(
            'Restart',
            `<button class="text-button" ${on('power:ask-restart')}>Restart…</button>`,
            'The new drivers will be used from the next start',
          ),
        )
      : '')
  );
}

function firmwareRows({ firmware = {}, running }) {
  const { looked, devices } = firmware;
  const list = devices ?? [];
  const look = row(
    'Search for new firmware',
    button('drivers:look', '', 'Look', running),
    looked && !list.length
      ? 'Nothing new was found'
      : 'For the computer itself, disks and docks. The first time, a program of about 5 MB is installed.',
  );
  return (
    heading('Firmware of the computer') +
    group(
      look,
      ...list.map(({ id, name, version, new: next }) =>
        row(
          esc(name ?? 'Device'),
          button('drivers:firmware', id, 'Update…', running),
          `${esc(version ?? '')} → ${esc(next)}`,
        ),
      ),
    )
  );
}

/** Printers in the network are seen only after the program for them is there. */
const printerRow = ({ done = [], running }) =>
  done.includes('printing') || view.parts.some(({ kind }) => kind === 'printer')
    ? ''
    : row(
        'Printers',
        button('drivers:fix', 'printing', 'Install…', running),
        'In the network, or connected by cable. Most printers since 2010 need no driver of their own.',
      );

export function driversPane() {
  const head = intro('drivers', 'Every part of this computer, and whether it works.');
  if (!system)
    return head + group(row('Drivers', '<span class="value">In the installed system</span>'));
  if (!view) return head + (error ? problem(error) : group(row('Searching…', '')));
  const { parts, work } = view;
  return (
    head +
    group(topRow()) +
    problem(error) +
    (view.drawnBySoftware
      ? '<p class="setting-note">The processor currently draws the desktop, because no driver supports the graphics card.</p>'
      : '') +
    (work ? workPart(work) : '') +
    (installed
      ? ''
      : '<p class="setting-note">When started from a USB stick, the system does not keep what it installs. Once it is installed on a disk, it installs missing drivers automatically.</p>') +
    `<div class="group parts">${parts.map(partRow).join('')}</div>` +
    (work
      ? group(
          switchRow(
            'Install free drivers automatically',
            work.automatic,
            on('drivers:automatic'),
            'After installing, and together with the updates. Drivers that are not open source are only installed with your approval.',
          ),
          printerRow(work),
        ) + firmwareRows(work)
      : '')
  );
}

/* ---------- Questions ---------- */

let waiting = [];

function ask({ title, text }, label, action, value = '') {
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="${esc(title)}"><h2>${esc(title)}</h2><p>${esc(text)}</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on(action, value)}>${label}</button></div></div>`,
    { dim: true },
  );
}

/** Free firmware needs no question. For all else there is one, not one for each. */
function fix(remedies) {
  waiting = remedies.map(({ remedy }) => remedy);
  const asked = remedies.filter(({ asks }) => asks);
  if (asked.length) return ask(question(asked), 'Install', 'drivers:go');
  return send('drivers.fix', waiting);
}

export const openDriversPane = () => load();

/** Says once what the user would not find out alone. */
async function tellNews() {
  const news = newsOf(await call('drivers.list'), prefs.driversTold);
  if (!news.length) return;
  setPref('driversTold', [...prefs.driversTold, ...news.map(({ key }) => key)].slice(-30));
  for (const { title, text } of news) notify('settings', title, text);
}
/** Soon after the start, and again when what the system does by itself after it is done. */
const NEWS_AFTER = [30_000, 12 * 60_000];

export function initDriversPane(isPaneOpen) {
  isOpen = isPaneOpen;
  if (installed) for (const time of NEWS_AFTER) setTimeout(() => tellNews().catch(() => {}), time);
  registerActions({
    'drivers:find': () => load('drivers.find'),
    'drivers:fix': (remedy) => {
      const known = able().find((one) => one.remedy === remedy);
      return fix([known ?? { remedy, asks: true, megabytes: 12 }]);
    },
    'drivers:fix-all': () => fix(able()),
    'drivers:go': () => {
      closeLayer();
      return send('drivers.fix', waiting);
    },
    'drivers:automatic': () => send('drivers.automatic', !view.work.automatic),
    'drivers:code': () => send('drivers.code'),
    'drivers:look': () => send('drivers.firmware', ''),
    'drivers:firmware': (id) => {
      const { name, new: next } = view.work.firmware.devices.find((device) => device.id === id);
      ask(
        {
          title: `Update the firmware of ${name ?? 'this device'}?`,
          text: `Version ${next} is written to the device itself, usually while the computer restarts. Keep the computer connected to its charger and do not turn it off. This cannot be reversed by returning to an older version of the system.`,
        },
        'Update',
        'drivers:firmware-go',
        id,
      );
    },
    'drivers:firmware-go': (id) => {
      closeLayer();
      return send('drivers.firmware', id);
    },
  });
}
