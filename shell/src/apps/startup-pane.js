/** Startup: what opens by itself, what waits in the background, and turning on and off by a plan. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, installed, system } from '../core/system.js';
import { appName, iconFor } from '../data/apps.js';
import { allApps } from '../data/launcher.js';
import { dayNames, delays, endings, everyDay, startsAlone, toggleStart } from '../data/startup.js';
import { shellId } from '../data/store-ids.js';
import { attempt } from '../shell/device.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import {
  button,
  group,
  heading,
  intro,
  menuRow,
  row,
  switchRow,
  toggle,
  value,
} from './settings-rows.js';
import { askComputer, computer, loadComputer, part, partRow } from './warden.js';

/** What apps from Flathub asked for by themselves. */
let asked = [];

const draw = () => renderWindow('settings');

/* ---------- Apps ---------- */

const choiceOf = (attribute, now, name) =>
  `<label class="select"><select ${attribute} aria-label="When ${esc(name)} opens">${delays.map(([seconds, label]) => `<option value="${seconds}" ${seconds === now ? 'selected' : ''}>${label}</option>`).join('')}</select>${symbol('select', 2.2)}</label>`;

const line = (icon, name, detail, controls) =>
  `<div class="setting start-app">${icon}<span dir="auto">${esc(name)}<small>${detail}</small></span><span class="setting-buttons">${controls}</span></div>`;

const switchOf = (isOn, action, id, name) =>
  `<button class="switch" role="switch" aria-checked="${isOn}" aria-label="${esc(name)}" ${on(action, id)}><i></i></button>`;

function ownRow({ id, delay, on: isOn }) {
  const name = appName(id);
  return line(
    iconFor(id),
    name,
    'You added it',
    `${choiceOf(`data-start-delay="${esc(id)}"`, delay, name)}${button('startup:remove', id, 'Remove')}${switchOf(isOn, 'startup:toggle', id, name)}`,
  );
}

function askedRow({ file, name, app, delay, on: isOn }) {
  const id = app && shellId(`linux-${app}`);
  return line(
    id ? iconFor(id) : '',
    name,
    'The app requested this',
    `${choiceOf(`data-start-file="${esc(file)}"`, delay, name)}${switchOf(isOn, 'startup:file', file, name)}`,
  );
}

function chooseApp() {
  const rows = allApps()
    .filter((id) => !startsAlone(prefs.startApps, id))
    .map(
      (id) =>
        `<div class="pick-row"><button ${on('startup:add', id)}>${iconFor(id)}<span dir="auto" data-ours>${esc(appName(id))}</span></button></div>`,
    );
  openLayer(
    `<div class="dialog file-picker phone-picker glass thick" role="dialog" aria-label="Choose an app"><header><h2>Open at start</h2></header><section>${rows.join('')}</section><div><button ${on('layer:close')}>Cancel</button></div></div>`,
    { dim: true },
  );
}

/* ---------- The plan ---------- */

const plan = () => prefs.offPlan ?? { what: 'off', time: '23:30', days: everyDay, on: false };

const dayButtons = (action, days) =>
  `<span class="days">${dayNames.map((name, day) => `<button ${on(action, day)} aria-pressed="${days.includes(day)}" aria-label="${name}">${name[0]}</button>`).join('')}</span>`;

const timeField = (id, time) =>
  `<input type="time" class="time" id="${id}" value="${esc(time)}" aria-label="Time" required>`;

function planPart() {
  const ends = plan();
  const { wake } = computer() ?? {};
  const wakes = Boolean(wake?.time);
  const turnOn = !wake?.can
    ? [
        row(
          'Turn on automatically',
          '<span class="value">Not possible</span>',
          'The clock of this computer cannot turn it on',
        ),
      ]
    : [
        switchRow(
          'Turn on automatically',
          wakes,
          on('startup:wake'),
          'Also wakes it from sleep. A laptop with a closed lid stays asleep',
        ),
        ...(wakes
          ? [
              row(
                'At',
                `<span class="setting-buttons">${dayButtons('startup:wake-day', wake.days?.length ? wake.days : everyDay)}${timeField('wake-time', wake.time)}</span>`,
                wake.set === false
                  ? 'The clock of this computer can only plan one day ahead, so turn the computer off on the day before, not earlier'
                  : '',
              ),
            ]
          : []),
      ];
  const turnOff = [
    switchRow(
      'End the day automatically',
      ends.on,
      on('startup:plan'),
      'You are notified one minute before, and can cancel it',
    ),
    ...(ends.on
      ? [
          menuRow('data-plan-what', 'What happens', endings, ends.what),
          row(
            'At',
            `<span class="setting-buttons">${dayButtons('startup:plan-day', ends.days)}${timeField('plan-time', ends.time)}</span>`,
          ),
        ]
      : []),
  ];
  return heading('Schedule for turning on and off') + group(...turnOn) + group(...turnOff);
}

function setWake(change) {
  const { time, days } = { time: '07:30', days: everyDay, ...computer().wake, ...change };
  return askComputer('The plan was not changed', 'wake', {
    time: time ?? '',
    days: days?.length ? days : everyDay,
  }).then(draw);
}

const flip = (days, day) =>
  days.includes(day) ? days.filter((other) => other !== day) : [...days, day].sort();

/* ---------- The pane ---------- */

const services = [
  ['printing', 'Printing', 'Looks after your printers and finds new ones in the network'],
  ['folders', 'Shared folders', 'Lets Windows and Mac computers open your shared folders'],
  ['ssh', 'Remote terminal (SSH)', 'Lets you work on this computer from another terminal'],
  ['mobile', 'Mobile internet', 'Communicates with a modem that has a SIM card'],
];

export function startupPane() {
  const head = intro('startup', 'What opens and runs automatically when the computer starts.');
  const rows = [...prefs.startApps.map(ownRow), ...asked.map(askedRow)];
  const there = services.filter(([id]) => part(id).there);
  const list = `${heading('Open after signing in')}${group(...(rows.length ? rows : [value('No app opens automatically', '')]))}<div class="setting-end">${button('startup:choose', '', 'Add an App…')}</div>${group(
    toggle(
      'reopenApps',
      'Open the apps that were open last time',
      'The apps open again. Each app decides whether it shows the same file again',
    ),
  )}`;
  if (!system) return head + list;
  if (!installed)
    return `${head}<p class="setting-note">This requires an installed system. The live system deletes everything when it is shut down.</p>`;
  const background = there.length
    ? `${heading('Work in the background')}${group(...there.map(([id, name, about]) => partRow(id, name, about)))}<p class="setting-note">Everything else rests until it is needed: Android, Windows programs, Bluetooth files and scanners.</p>`
    : '';
  return head + list + planPart() + background;
}

async function loadAsked() {
  asked = await call('startup.list').catch(() => asked);
  draw();
}

export function openStartupPane() {
  if (!installed) return;
  loadComputer();
  loadAsked();
}

const changeOwn = (id, change) =>
  setPref(
    'startApps',
    prefs.startApps.map((one) => (one.id === id ? { ...one, ...change } : one)),
  );

export function initStartupPane() {
  registerActions({
    'startup:choose': chooseApp,
    'startup:add': (id) => {
      closeLayer();
      setPref('startApps', toggleStart(prefs.startApps, id, true));
      draw();
    },
    'startup:remove': (id) => {
      setPref(
        'startApps',
        prefs.startApps.filter((one) => one.id !== id),
      );
      draw();
    },
    'startup:file': async (file) => {
      const one = asked.find((other) => other.file === file);
      await attempt('The setting was not changed', 'startup.change', file, { on: !one.on });
      loadAsked();
    },
    'startup:plan': () => setPref('offPlan', { ...plan(), on: !plan().on }),
    'startup:plan-day': (day) =>
      setPref('offPlan', { ...plan(), days: flip(plan().days, Number(day)) }),
    'startup:wake': () => setWake({ time: computer().wake.time ? '' : '07:30' }),
    'startup:wake-day': (day) => {
      const { days } = computer().wake;
      setWake({ days: flip(days?.length ? days : everyDay, Number(day)) });
    },
  });
  document.addEventListener('change', async ({ target }) => {
    const { startDelay, startFile } = target.dataset;
    if (startDelay) changeOwn(startDelay, { delay: Number(target.value) });
    if (startFile) {
      await attempt('The setting was not changed', 'startup.change', startFile, {
        delay: Number(target.value),
      });
      loadAsked();
    }
    if ('planWhat' in target.dataset) setPref('offPlan', { ...plan(), what: target.value });
    if (target.id === 'plan-time' && target.value)
      setPref('offPlan', { ...plan(), time: target.value });
    if (target.id === 'wake-time' && target.value) setWake({ time: target.value });
  });
}
