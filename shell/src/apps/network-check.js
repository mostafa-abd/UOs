/** Finds out why there is no internet, repairs it, and measures how fast it is. */
import { registerActions, runAction } from '../core/actions.js';
import { esc } from '../core/dom.js';
import { call, onSystem, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { speedText, speedWords } from '../data/network.js';
import { formatBytes } from '../data/home-files.js';
import { renderWindow } from '../shell/windows.js';
import { button, group, heading, intro, problem, value } from './settings-rows.js';
import { lookForSignIn } from './wifi-dialogs.js';

const check = { steps: [], busy: false, done: false, error: '' };
const speed = { now: null, result: null, busy: false, error: '' };
const draw = () => renderWindow('settings');

/** What repairs itself, and what the user has to do. */
const fixes = {
  networking: 'Turn On',
  wifi: 'Turn On Wi-Fi',
  again: 'Connect Again',
  vpn: 'Turn Off VPN',
  proxy: 'Turn Off Proxy',
  dns: 'Use the Default One',
  'own-dns': 'Use the Default One',
  'public-dns': 'Use Another One',
};
const places = { join: ['wifi', 'Choose a Network…'], drivers: ['drivers', 'Drivers…'] };

function fixButton(fix) {
  if (!fix) return '';
  if (fix === 'sign-in') return button('check:sign-in', '', 'Sign In…', check.busy);
  if (fix === 'clock') return button('settings:open', 'general', 'Time Zone…');
  if (places[fix]) return button('settings:open', places[fix][0], places[fix][1]);
  return button('check:fix', fix, fixes[fix], check.busy);
}

const stepRow = ({ state, text, fix }) =>
  `<div class="setting check-step" data-state="${state}"><i>${symbol(state === 'good' ? 'check' : 'warn', 2.6)}</i><span>${esc(text)}</span>${fixButton(fix)}</div>`;

function checkPart() {
  const { steps, busy, done, error } = check;
  const good = done && !error && steps.every(({ state }) => state === 'good');
  return (
    (steps.length ? group(...steps.map(stepRow)) : '') +
    problem(error) +
    (good
      ? '<p class="setting-note">Everything works. If only one page does not open, its server has a problem.</p>'
      : '') +
    `<div class="setting-end">${button('check:start', '', busy ? 'Checking…' : done ? 'Check Again' : 'Check Now', busy)}</div>`
  );
}

function speedPart() {
  const { now, result, busy, error } = speed;
  const show = (way) => {
    const count = result?.[way] ?? now?.[way];
    return `<div><small>${way === 'down' ? 'Down' : 'Up'}</small><b>${count == null ? '–' : speedText(count)}</b><i style="--part:${result ? 100 : Math.round((now?.[`${way}Part`] ?? 0) * 100)}%"></i></div>`;
  };
  const delay = result?.delay ?? now?.delay;
  return `<div class="group speed">${show('down')}${show('up')}<div><small>Answers after</small><b>${delay == null ? '–' : `${Math.round(delay)} ms`}</b></div></div>${problem(error)}${result ? `<p class="setting-note">${speedWords(result)} The test used ${formatBytes(result.bytes)}.</p>` : '<p class="setting-note">The test takes up to 20 seconds. It loads up to 200 MB, and more only on a very fast line, from the closest server of Cloudflare (speed.cloudflare.com).</p>'}<div class="setting-end">${busy ? button('speed:stop', '', 'Stop') : button('speed:start', '', result ? 'Measure Again' : 'Measure')}</div>`;
}

export function checkPane() {
  const head = intro('network-check', 'Checks each step on the way to the internet.');
  if (!system) return head + group(value('Check', 'Only available on Universal OS'));
  return `${head}${checkPart()}${heading('Speed')}${speedPart()}`;
}

export async function startCheck() {
  if (check.busy) return;
  Object.assign(check, { steps: [], busy: true, done: false, error: '' });
  draw();
  await call('net.check').catch(({ message }) => (check.error = message));
  Object.assign(check, { busy: false, done: true });
  draw();
}

async function fix(what) {
  check.busy = true;
  draw();
  const reason = await call('net.fix', what).then(
    () => '',
    ({ message }) => message,
  );
  // The adapter needs a moment before it has an address again.
  await new Promise((resolve) => setTimeout(resolve, 2500));
  check.busy = false;
  if (reason) Object.assign(check, { error: reason });
  else await startCheck();
  draw();
}

async function measure() {
  Object.assign(speed, { now: {}, result: null, busy: true, error: '' });
  draw();
  try {
    speed.result = await call('net.speed');
  } catch ({ message }) {
    speed.error = message === 'Stopped' ? '' : message;
    speed.now = null;
  }
  speed.busy = false;
  draw();
}

function onNews(news) {
  if (news.way === 'delay') speed.now = { ...speed.now, delay: news.delay };
  else if (news.way)
    speed.now = { ...speed.now, [news.way]: news.speed, [`${news.way}Part`]: news.part };
  else check.steps.push(news);
  draw();
}

/** Opens with the check already running: from the menu bar, or when a page does not open. */
export const openCheckPane = () => {
  if (system && !check.steps.length) startCheck();
};

export function initNetworkCheck() {
  onSystem('network', onNews);
  registerActions({
    'check:start': startCheck,
    'check:fix': fix,
    'check:sign-in': async () => {
      if (!(await lookForSignIn())) startCheck();
    },
    'speed:start': measure,
    'speed:stop': () => call('net.stop'),
    'check:open': () => runAction('settings:open', 'network-check'),
  });
}
