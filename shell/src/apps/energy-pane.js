/** Battery & Energy: how much is left and how healthy it is, how fast the computer may be. */
import { esc } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, status, system } from '../core/system.js';
import { compare, groupsOf } from '../data/activity.js';
import { chartOf, healthText, timeText } from '../data/energy.js';
import { chargeLog } from '../shell/battery-watch.js';
import { renderWindow } from '../shell/windows.js';
import {
  LOOKING,
  button,
  group,
  heading,
  intro,
  menuRow,
  row,
  select,
  toggle,
  value,
} from './settings-rows.js';
import { askComputer, computer, loadComputer } from './warden.js';

let batteries = null;
/** The apps that use the processor most right now. */
let busy = null;

const listeners = [];
/** Tells when something here was found out. The panel under the sign of the battery shows it too. */
export const onEnergy = (listener) => listeners.push(listener);
const draw = () => {
  renderWindow('settings');
  listeners.forEach((listener) => listener());
};
export const busyApps = () => busy;

const states = {
  Charging: 'Charging',
  Discharging: 'On battery',
  Full: 'Charged',
  'Not charging': 'Connected to power, not charging',
};

function chart() {
  const bars = chartOf(chargeLog(), Date.now());
  if (bars.filter(Boolean).length < 2) return '';
  const drawn = bars.map((bar) =>
    bar
      ? `<i class="${bar.plugged ? 'plugged' : ''}" style="height:${Math.max(3, bar.charge)}%"></i>`
      : '<i class="none"></i>',
  );
  return `${heading('Last 24 hours')}<div class="group charge-chart" role="img" aria-label="The charge in the last 24 hours"><div>${drawn.join('')}</div><p><span>24 hours ago</span><span><b class="plugged"></b>Connected to power</span><span>Now</span></p></div>`;
}

export function gauge({ charge, state }) {
  const [one] = batteries ?? [];
  const word = states[state] ?? 'Not known';
  const left = one?.minutes ? timeText(one.minutes) : '';
  const about =
    left && state === 'Discharging'
      ? `About ${left} left at the current rate`
      : left && state === 'Charging'
        ? `Full in about ${left}`
        : word;
  const low = state === 'Discharging' && charge <= 20;
  return `<div class="group charge ${low ? 'low' : ''}"><b>${charge ?? '–'}<small>%</small></b><span><i><u style="width:${charge ?? 0}%"></u></i><small>${about}${one?.watts ? ` · ${one.watts} W` : ''}</small></span></div>`;
}

function facts(one, i, all) {
  const name = [one.maker, one.name].filter(Boolean).join(' ');
  return `${heading(all.length > 1 ? `Battery ${i + 1}` : 'Condition')}${group(
    ...(one.health == null ? [] : [row('Health', '', healthText(one.health))]),
    ...(one.cycles == null ? [] : [value('Charged so far', `${one.cycles} times`)]),
    ...(one.hours == null ? [] : [value('Holds', `${one.hours} Wh`)]),
    ...(name ? [value('Model', esc(name))] : []),
  )}`;
}

function modes(energy) {
  if (!energy) return group(LOOKING);
  if (!energy.can)
    return group(
      row(
        'Mode',
        '<span class="value">Automatic</span>',
        'This computer controls its speed itself',
      ),
    );
  const about = {
    saver: 'Slower and cooler, for the longest battery life',
    balanced: 'Fast when needed, and otherwise quiet',
    fast: 'Always at full speed. The computer is warmer and louder, and the battery drains sooner',
  };
  return group(
    menuRow(
      'data-energy',
      'Mode',
      [
        ['saver', 'Save energy'],
        ['balanced', 'Balanced'],
        ['fast', 'Highest speed'],
      ],
      energy.mode,
      about[energy.mode],
    ),
    ...(status()?.battery
      ? [
          toggle(
            'saverAlone',
            'Save energy below 20%',
            'The mode above returns when it is connected to power',
          ),
        ]
      : []),
  );
}

const limits = [
  [100, 'No limit'],
  [90, '90%'],
  [80, '80%'],
  [60, '60%'],
];

function care(energy) {
  const last = select(
    'batteryLast',
    'When the battery is empty',
    [
      ['sleep', 'Sleep'],
      ['off', 'Shut down'],
      ['nothing', 'Do nothing'],
    ],
    'At 3%. Warnings appear at 20%, 10% and 5%',
  );
  if (!energy?.canLimit)
    return group(
      last,
      row(
        'Charge limit',
        '<span class="value">Not possible</span>',
        'The battery of this computer cannot stop charging earlier',
      ),
    );
  const now = limits.some(([most]) => most === energy.most)
    ? limits
    : [...limits, [energy.most, `${energy.most}%`]];
  return group(
    last,
    menuRow(
      'data-charge-limit',
      'Stop charging at',
      now,
      energy.most,
      'A battery that is not always fully charged lasts longer. Recommended if the computer is usually connected to power',
    ),
  );
}

export const muchOf = (cpu) => (cpu >= 25 ? 'Very much' : cpu >= 8 ? 'Much' : 'Some');

function busyPart() {
  if (!busy) return group(LOOKING);
  if (!busy.length) return group(value('No app uses much energy at the moment', ''));
  return group(...busy.map(({ name, cpu }) => value(esc(name), muchOf(cpu))));
}

export function energyPane() {
  const head = intro('battery', 'How long the battery lasts, and how fast the computer is.');
  if (!system)
    return head + group(value('Charge', '86%'), toggle('menuBattery', 'Show in menu bar'));
  if (!status()) return head + group(LOOKING);
  const { battery } = status();
  const energy = computer()?.energy;
  const work = `${heading('Currently uses the most energy')}${busyPart()}<div class="setting-end">${button('dock:open', 'activity', 'Open Activity')}</div>`;
  if (!battery) return `${head}${heading('Energy')}${modes(energy)}${work}`;
  return `${head}${gauge(battery)}${chart()}${heading('Energy')}${modes(energy)}${care(energy)}${work}${(batteries ?? []).map(facts).join('')}${group(
    toggle('menuBattery', 'Show in menu bar'),
    row(
      'Sleep and display',
      button('settings:open', 'power', 'Power & Lock…'),
      'Times on power and on battery',
    ),
  )}`;
}

const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

/** Two looks, some seconds apart, and none after that. */
async function lookWhoWorks() {
  busy = null;
  const before = await call('processes.list').catch(() => null);
  await wait(3000);
  const now = await call('processes.list').catch(() => null);
  if (!now) return;
  busy = groupsOf(compare(before, now).processes)
    .filter(({ cpu }) => cpu >= 1.5)
    .sort((a, b) => b.cpu - a.cpu)
    .slice(0, 5);
  draw();
}

export async function openEnergyPane() {
  if (!system) return;
  loadComputer().then(draw);
  lookWhoWorks();
  batteries = await call('battery.list').catch(() => []);
  draw();
}

export async function chooseMode(mode) {
  // Whoever chooses now does not want to go back to an older choice later.
  if (prefs.saverBefore) setPref('saverBefore', null);
  await askComputer('The mode was not changed', 'energy', { mode });
  draw();
}

export function initEnergyPane() {
  document.addEventListener('change', async ({ target }) => {
    if ('energy' in target.dataset) await chooseMode(target.value);
    if ('chargeLimit' in target.dataset) {
      await askComputer('The limit was not changed', 'charge', { most: Number(target.value) });
      draw();
    }
  });
}
