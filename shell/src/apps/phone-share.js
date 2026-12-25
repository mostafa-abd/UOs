/**
 * Phone: sending files. To linked devices, to apps nearby that speak the LocalSend protocol, to
 * any browser with a link that works once, and the hotspot for places without a Wi-Fi.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import { folderIcon, symbol } from '../art/icons.js';
import { qrCode, wifiText } from '../art/qr.js';
import { formatBytes } from '../data/home-files.js';
import { ask } from '../data/phone-ask.js';
import { linkFor, progress } from '../data/phone.js';
import { placeName, placeOfKind } from '../data/places.js';
import { item, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';
import {
  app,
  button,
  draw,
  emptyPage,
  fail,
  phoneOf,
  phones,
  reveal,
  tellPhone,
} from './phone-state.js';
import { group, heading, row, switchRow } from './settings-rows.js';

const state = {
  /** Files that were chosen for somebody nearby who is not chosen yet. */
  files: [],
  hotspot: null,
  busy: false,
};

const nameOf = (path) => path.split('/').at(-1);
const countOf = (files) => (files.length === 1 ? `“${nameOf(files[0])}”` : `${files.length} files`);

/* ---------- Choosing files ---------- */

const picker = { folder: '', entries: [], chosen: new Set(), then: null, problem: '' };

function drawPicker() {
  const { folder, entries, chosen, problem } = picker;
  const rows = entries.map((entry) => {
    const path = folder ? `${folder}/${entry.name}` : entry.name;
    const isFolder = entry.kind === 'folder';
    const box = `<button class="pick" ${on('phone:choose', path)} role="checkbox" aria-checked="${chosen.has(path)}" aria-label="${esc(entry.name)}">${symbol('check', 3)}</button>`;
    return `<div class="pick-row">${box}<button ${on(isFolder ? 'phone:folder' : 'phone:choose', path)}>${isFolder ? folderIcon() : symbol('documents')}<span>${esc(entry.name)}</span><small>${isFolder ? '' : formatBytes(entry.bytes)}</small></button></div>`;
  });
  const up = folder.split('/').slice(0, -1).join('/');
  const list = problem || rows.join('') || 'Nothing here';
  openLayer(
    `<div class="dialog file-picker phone-picker glass thick" role="dialog" aria-label="Choose files"><header><button ${on('phone:folder', up)} aria-label="Folder above" ${folder ? '' : 'disabled'}>${symbol('back', 2)}</button><h2>${esc(folder ? nameOf(folder) : 'Home')}</h2></header><section>${rows.length && !problem ? list : `<p class="empty">${esc(list)}</p>`}</section><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('phone:picked')} ${chosen.size ? '' : 'disabled'}>${chosen.size ? `Send ${chosen.size === 1 ? '1 Item' : `${chosen.size} Items`}` : 'Send'}</button></div></div>`,
    { dim: true },
  );
}

async function openFolder(folder) {
  Object.assign(picker, { folder, problem: '' });
  picker.entries = await call('files.list', folder).catch(
    ({ message }) => ((picker.problem = message), []),
  );
  drawPicker();
}

/** Lets the user choose files and folders, and then does `then(paths)`. */
function pick(then) {
  if (!system) return notify('phone', 'Files', 'Files can only be sent on Universal OS itself.');
  Object.assign(picker, { then, chosen: new Set() });
  openFolder('');
}

/* ---------- Sending ---------- */

/** Sends to a linked device, over the link that is there. */
async function sendTo(id, files) {
  const phone = phoneOf(id);
  const link = phone && linkFor(phone, 'files');
  if (!link) return notify('phone', phone?.name ?? 'Files', 'This device is not connected now.');
  await tellPhone(`Not sent to ${phone.name}`, 'send', { device: link.id, files });
}

function sendNear(id) {
  const { files } = state;
  if (!files.length) {
    return pick((paths) => {
      state.files = paths;
      sendNear(id);
    });
  }
  state.files = [];
  draw();
  tellPhone('Not sent', 'near', { device: id, files });
}

async function openLink(files) {
  state.busy = true;
  draw();
  await ask('share', files.length ? { files } : {}).catch(fail('The link was not made'));
  state.busy = false;
  draw();
}

/** For the Share menu: linked devices, others nearby, and a link. */
export function sendRows(paths) {
  const value = (to) => JSON.stringify({ to, files: paths });
  const near = phones().filter((phone) => linkFor(phone, 'files'));
  const devices = near.map((phone) => {
    const isBlue = linkFor(phone, 'files').bluetooth;
    return item(
      `${esc(phone.name)}${isBlue ? ' (Bluetooth)' : ''}`,
      'phone:send',
      value(`device ${phone.id}`),
      { icon: phone.kind === 'phone' ? 'phone' : 'laptop' },
    );
  });
  return (
    devices.join('') +
    (devices.length ? line : '') +
    item('Nearby…', 'phone:send', value('nearby'), { icon: 'nearby' }) +
    item('Link for Any Device', 'phone:send', value('link'), { icon: 'web' }) +
    item('Bluetooth Device…', 'phone:guide', 'bluetooth', { icon: 'bluetooth' })
  );
}

/* ---------- Files on their way ---------- */

export const moveRows = (moves) =>
  `<div class="group moves">${moves
    .slice(-12)
    .reverse()
    .map((move) => {
      const { id, name, out, size, done, note, state: now } = move;
      const isMoving = now === 'moving';
      const about = isMoving
        ? `${formatBytes(done)}${size ? ` of ${formatBytes(size)}` : ''}`
        : now === 'done'
          ? `${size ? `${formatBytes(size)} · ` : ''}${out ? 'Sent' : `In ${esc(placeName(move.place || 'Downloads'))}`}`
          : esc(note || 'Did not arrive');
      const end = isMoving
        ? `<button class="move-stop" ${on('phone:stop', id)} aria-label="Stop" title="Stop">${symbol('close', 2.4)}</button>`
        : now === 'done' && !out
          ? button('phone:downloads', `${move.place || 'Downloads'}/${name}`, 'Show')
          : '';
      return `<div class="setting move ${now}" data-key="move-${id}">${symbol(out ? 'send' : 'downloads', 1.7)}<span><b dir="auto">${esc(name)}</b><small>${about}</small>${isMoving ? `<progress max="100" value="${progress(move)}"></progress>` : ''}</span>${end}</div>`;
    })
    .join('')}</div>`;

const allMoves = () => {
  const { moves } = app.data;
  const isBusy = moves.some(({ state: now }) => now === 'moving');
  return moves.length
    ? `${heading('Files')}${moveRows(moves)}<div class="setting-end">${button('phone:clear', '', 'Clear List', { disabled: isBusy })}</div>`
    : '';
};

/* ---------- The network ---------- */

/** Nothing is looked for, and nobody is let in, in a network that belongs to strangers. */
export function networkNote() {
  const { networks, closed } = app.data;
  if (closed) return `<p class="phone-note warn">${symbol('info')}<span>${esc(closed)}</span></p>`;
  if (networks.some(({ trusted }) => trusted)) return '';
  const [network] = networks;
  if (!network)
    return `<div class="phone-note warn">${symbol('info')}<span>This computer is in no network. Connect it to a Wi-Fi or with a cable, or turn on the hotspot.</span><div class="setting-buttons">${button('settings:open', 'wifi', 'Wi-Fi…')}${button('phone:page', 'hotspot', 'Hotspot')}</div></div>`;
  return `<div class="phone-note warn">${symbol('lock')}<span><b>Is “${esc(network.name)}” your own network?</b>Devices only find each other in networks that you trust, such as the one at home. Say no in a café or a hotel.</span><div class="setting-buttons">${button('phone:trust', network.id, 'It Is Mine', { primary: true })}</div></div>`;
}

/* ---------- Nearby ---------- */

const kinds = {
  mobile: 'phone',
  desktop: 'desktop',
  web: 'web',
  headless: 'terminal',
  server: 'disk',
};

export function nearbyPage() {
  const { around, nearby, noNearby, name } = app.data;
  const { files } = state;
  const chosen = files.length
    ? `<div class="phone-note">${symbol('documents')}<span><b>${esc(countOf(files))}</b>Choose who should get ${files.length === 1 ? 'it' : 'them'}.</span><div class="setting-buttons">${button('phone:forget-files', '', 'Cancel')}</div></div>`
    : '';
  const found = around
    .map(
      (one) =>
        `<button class="near-device" data-key="${esc(one.id)}" ${on('phone:near', one.id)}><i>${symbol(kinds[one.kind] ?? 'phone', 1.5)}</i><b dir="auto">${esc(one.name)}</b><small>${esc(one.model || 'Device')}</small></button>`,
    )
    .join('');
  const list = found
    ? `<div class="near-list">${found}</div>`
    : `<div class="near-none"><i></i><i></i><i></i>${symbol('nearby', 1.4)}<p>Looking for devices…</p></div>`;
  return `<div class="phone-page">${networkNote()}${noNearby ? `<p class="phone-note warn">${symbol('info')}<span>${esc(noNearby)}</span></p>` : ''}${chosen}${list}<p class="phone-hint">Open LocalSend on the other device. It is free, for iPhone, Android, Windows, Mac and Linux, and nothing has to be linked. Another Universal OS shows here while its page “Nearby” is open.</p>${group(
    switchRow(
      `Others can find “${esc(name)}”`,
      nearby,
      on('phone:nearby', nearby ? 'off' : 'on'),
      'Also when this window is closed. You are asked before anything is saved.',
    ),
  )}${allMoves()}</div>`;
}

/* ---------- A link for any device ---------- */

export function linkPage() {
  const { page } = app.data;
  const isReady = app.data.networks.some(({ trusted }) => trusted);
  if (!page)
    return `<div class="phone-page">${networkNote()}${emptyPage(
      'web',
      'For devices without any app',
      'You get a code for the camera of the other device. It opens a small page there, for files in both directions. The page is only in this network, works for one device, and closes after ten minutes. It is not encrypted.',
      button('phone:link-files', '', 'Send Files…', { disabled: !isReady || state.busy }) +
        button('phone:link-open', '', 'Receive Files', {
          primary: true,
          disabled: !isReady || state.busy,
        }),
    )}${allMoves()}</div>`;
  const files = page.files.length
    ? `${heading('On the page')}${group(...page.files.slice(0, 8).map(({ name, size }) => row(esc(name), `<span class="value">${formatBytes(size)}</span>`)))}${page.files.length > 8 ? `<p class="setting-note">And ${page.files.length - 8} more</p>` : ''}`
    : '';
  return `<div class="phone-page"><div class="phone-code">${qrCode(page.address, 'Code for the camera of the other device')}<h2>${page.visited ? 'A device opened the page' : 'Point the camera of the other device at this code'}</h2><p>Or type this address into its browser:</p><code>${esc(page.address)}</code><p>${page.files.length ? 'It can take the files below, and send you others.' : `What it sends lands in ${esc(placeName(placeOfKind('phone')))}, and pictures in ${esc(placeName(placeOfKind('phonePictures')))}.`} The page is not encrypted.</p><div class="setting-buttons">${button('phone:copy-link', page.address, 'Copy Link')}${button('phone:unshare', '', 'Close the Page')}</div></div>${files}${allMoves()}</div>`;
}

/* ---------- The hotspot ---------- */

export async function loadHotspot() {
  state.hotspot = await ask('hotspot').catch(({ message }) => ({ problem: message }));
  draw();
}

async function turnHotspot(isOn) {
  state.busy = true;
  draw();
  try {
    state.hotspot = await ask('hotspot', { on: isOn });
  } catch ({ message }) {
    state.hotspot = { ...state.hotspot, problem: message };
  }
  state.busy = false;
  draw();
}

export function hotspotPage() {
  const spot = state.hotspot;
  if (!spot) return '<p class="empty">Loading…</p>';
  const usesWifi = app.data.networks.some(({ kind }) => kind === 'wifi');
  const problem = spot.problem
    ? `<p class="phone-note warn">${symbol('info')}<span>${esc(spot.problem)}</span></p>`
    : '';
  if (!spot.there)
    return `${problem}${emptyPage('hotspot', 'No Wi-Fi here', 'This computer has no Wi-Fi, so other devices cannot join it.')}`;
  if (!spot.can)
    return `${problem}${emptyPage('hotspot', 'Not with this Wi-Fi', 'The Wi-Fi of this computer can only join networks. It cannot make one of its own.')}`;
  const warning =
    !spot.on && usesWifi
      ? `<p class="phone-note">${symbol('info')}<span>This computer uses its Wi-Fi for the internet now, and leaves that network while the hotspot is on. Files still go to devices that join. For internet too, connect this computer with a cable.</span></p>`
      : '';
  const code =
    spot.on && spot.name
      ? `<div class="phone-code">${qrCode(wifiText(spot.name, spot.password), 'Code that joins the hotspot')}<h2>Point a camera at this code to join</h2>${group(
          row('Network', `<span class="value select">${esc(spot.name)}</span>`),
          row('Password', `<span class="value select">${esc(spot.password)}</span>`),
        )}</div>`
      : '';
  return `<div class="phone-page">${problem}${group(
    switchRow(
      'Hotspot',
      Boolean(spot.on),
      on('phone:hotspot', spot.on ? 'off' : 'on'),
      state.busy
        ? 'One moment…'
        : 'Phones and computers join this computer like a Wi-Fi, to use its internet and to exchange files where there is no other network',
      state.busy,
    ),
  )}${warning}${code}</div>`;
}

/* ---------- Start ---------- */

export function initPhoneShare() {
  registerActions({
    'phone:pick': (id) => pick((files) => sendTo(id, files)),
    'phone:folder': openFolder,
    'phone:choose'(path) {
      if (!picker.chosen.delete(path)) picker.chosen.add(path);
      const top = $('.phone-picker section').scrollTop;
      drawPicker();
      $('.phone-picker section').scrollTop = top;
    },
    'phone:picked'() {
      closeLayer();
      picker.then?.([...picker.chosen]);
    },
    'phone:send'(value) {
      const { to, files } = JSON.parse(value);
      if (to.startsWith('device ')) return sendTo(to.slice(7), files);
      reveal(to);
      if (to === 'link') return openLink(files);
      state.files = files;
      draw();
    },
    'phone:near': sendNear,
    'phone:forget-files'() {
      state.files = [];
      draw();
    },
    'phone:nearby': (value) => tellPhone('This did not work', 'nearby', { on: value === 'on' }),
    'phone:link-files': () => pick(openLink),
    'phone:link-open': () => openLink([]),
    'phone:copy-link': (address) =>
      navigator.clipboard.writeText(address).then(
        () => notify('phone', 'Copied', 'The link was copied. It works in this network.'),
        () => notify('phone', 'Not copied', 'The link could not be copied.'),
      ),
    'phone:unshare': () => tellPhone('This did not work', 'unshare'),
    'phone:hotspot': (value) => turnHotspot(value === 'on'),
    'phone:trust': (network) => tellPhone('This did not work', 'trust', { network, on: true }),
    'phone:stop': (id) => tellPhone('This did not work', 'stop', { move: Number(id) }),
    'phone:clear': () => tellPhone('This did not work', 'clear'),
  });
}
