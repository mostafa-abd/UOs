/** Displays: which are on, how large and sharp they are, brightness and warmer colours. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { limited } from '../core/limited.js';
import { onPrefChange, prefs } from '../core/prefs.js';
import { call, onSystem, status } from '../core/system.js';
import { rateName, ratesFor, scalesFor, sizesFor, withSize } from '../data/displays.js';
import { attempt, isNight } from '../shell/device.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import { renderWindow } from '../shell/windows.js';
import { group, heading, intro, menuRow, problem, select, slider, value } from './settings-rows.js';

/** { displays: [{ name, title, sizes }], choice: { arrangement, main, looks }, left, cannotWarm } */
let view = null;
let error = '';
let busy = false;

const draw = () => renderWindow('settings');

async function load() {
  try {
    view = await call('displays.list');
    error = '';
  } catch ({ message }) {
    error = message;
  }
  draw();
}

/* ---------- The pane ---------- */

const nameOf = ({ name, title }) =>
  view.displays.filter((other) => other.title === title).length > 1 && title !== name
    ? `${title} (${name})`
    : title;

function lookRows({ name, sizes }) {
  const look = view.choice.looks[name];
  if (!look) return [];
  const menu = (field, label, options, now, detail) =>
    menuRow(`data-display="${esc(name)}" data-field="${field}"`, label, options, now, detail);
  const rates = ratesFor(sizes, look);
  return [
    menu(
      'size',
      'Resolution',
      sizesFor(sizes, look).map(([w, h]) => [`${w}x${h}`, `${w} × ${h}`]),
      `${look.width}x${look.height}`,
    ),
    rates.length > 1
      ? menu(
          'refresh',
          'Refresh rate',
          rates.map((rate) => [rate, rateName(rate)]),
          look.refresh,
        )
      : value('Refresh rate', rateName(look.refresh)),
    menu(
      'scale',
      'Size of text and windows',
      scalesFor(look).map((scale) => [scale, `${scale}%`]),
      look.scale,
    ),
  ];
}

function arrangementRows() {
  const { displays, choice } = view;
  if (displays.length < 2) return '';
  return group(
    menuRow(
      'data-field="main"',
      'Main display',
      displays.map((display) => [esc(display.name), esc(nameOf(display))]),
      esc(choice.main),
      'Has the menu bar and the dock',
    ),
    menuRow(
      'data-field="arrangement"',
      displays.length > 2 ? 'Other displays' : 'Other display',
      [
        ['right', 'To the right of the main one'],
        ['left', 'To the left of the main one'],
        ['mirror', 'The same picture'],
        ['one', 'Off'],
      ],
      choice.arrangement,
      'It is also off while the screen is locked',
    ),
  );
}

function looks() {
  const { displays, choice } = view;
  const alone = ['mirror', 'one'].includes(choice.arrangement);
  return displays
    .filter(({ name }) => !alone || name === choice.main)
    .map(
      (display) =>
        (displays.length > 1 ? heading(esc(nameOf(display))) : '') + group(...lookRows(display)),
    )
    .join('');
}

const nightRows = () =>
  group(
    select(
      'nightLight',
      'Night Light',
      [
        ['off', 'Off'],
        ['evening', 'From 7 PM to 6 AM'],
        ['on', 'Always'],
      ],
      'Warmer colors, with less blue',
    ),
    ...(prefs.nightLight === 'off' ? [] : [slider('nightWarmth', 'Warmth', 'Little', 'Much', 10)]),
  ) +
  problem(
    view?.cannotWarm && warmth() ? 'The graphics of this computer cannot change the colors.' : '',
  );

export function displaysPane() {
  const real = status()?.brightness != null;
  return (
    intro('displays', 'Size, brightness and colors of what you look at.') +
    group(slider('brightness', 'Brightness', 'Dim', 'Bright', real ? 5 : 20, 100)) +
    (real
      ? ''
      : '<p class="setting-note">The system cannot reach the light of this display. The slider only darkens the desktop, not the windows of other apps.</p>') +
    problem(error) +
    (view ? arrangementRows() + looks() : '') +
    nightRows()
  );
}

/* ---------- Trying a new picture ---------- */

let clock;

/** The bridge counts too, and goes back also when nobody can see this question. */
function askToKeep(seconds) {
  const end = performance.now() + seconds * 1000;
  openLayer(
    `<div class="dialog glass thick" id="keep-display" role="alertdialog" aria-label="Keep this picture?"><h2>Keep this picture?</h2><p></p><div><button ${on('displays:back')}>Go Back</button><button class="primary" ${on('displays:keep')}>Keep</button></div></div>`,
    { dim: true },
  );
  const count = () => {
    const text = $('#keep-display p');
    const left = Math.max(0, Math.round((end - performance.now()) / 1000));
    if (!text) return clearInterval(clock);
    text.textContent = `It goes back to the one before in ${left} seconds.`;
  };
  clearInterval(clock);
  clock = setInterval(count, 1000);
  count();
}

function onView(next) {
  view = next;
  if (view?.left != null) askToKeep(view.left);
  else if ($('#keep-display')) closeLayer();
  draw();
}

async function change({ dataset, value: chosen }) {
  if (busy || !view) return;
  const { field, display } = dataset;
  const choice = structuredClone(view.choice);
  if (display) {
    const look = choice.looks[display];
    const { sizes } = view.displays.find(({ name }) => name === display);
    choice.looks[display] =
      field === 'size' ? withSize(look, sizes, chosen) : { ...look, [field]: Number(chosen) };
  } else choice[field] = chosen;
  busy = true;
  await attempt('The display was not changed', 'displays.try', choice);
  busy = false;
  load();
}

/* ---------- Night Light ---------- */

let sentWarmth = 0;
const warmth = () => {
  const isOn =
    prefs.nightLight === 'on' || (prefs.nightLight === 'evening' && isNight(new Date().getHours()));
  return isOn ? prefs.nightWarmth : 0;
};
const sendWarmth = limited((percent) => call('display.warm', percent));

function followNight() {
  if (warmth() === sentWarmth) return;
  sentWarmth = warmth();
  sendWarmth(sentWarmth);
}

export const openDisplaysPane = load;

export function initDisplaysPane() {
  registerActions({
    'displays:keep': () =>
      call('displays.keep').catch(({ message }) => {
        closeLayer();
        notify('settings', 'The display was not changed', message);
      }),
    'displays:back': () => call('displays.back').catch(() => {}),
  });
  onSystem('displays', onView);
  document.addEventListener('change', ({ target }) => {
    if (target.matches('select[data-field]')) change(target);
  });
  onPrefChange((key) => {
    if (key !== 'nightLight' && key !== 'nightWarmth') return;
    followNight();
    // The graphics say a moment later whether they can do it.
    if (key === 'nightLight') setTimeout(load, 500);
  });
  followNight();
  setInterval(followNight, 60_000);
}
