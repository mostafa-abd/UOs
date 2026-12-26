/** Phone: adding a device, with a plain guide for each kind. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { qrCode } from '../art/qr.js';
import { ask } from '../data/phone-ask.js';
import { app, button, draw, fail, tellPhone } from './phone-state.js';
import { networkNote } from './phone-share.js';
import { group, heading, row } from './settings-rows.js';
import { segmented } from './ui.js';

const APPS = {
  android: 'https://play.google.com/store/apps/details?id=org.kde.kdeconnect_tp',
  iphone: 'https://apps.apple.com/app/kde-connect/id1580245991',
};
const guides = [
  ['android', 'Android'],
  ['iphone', 'iPhone &amp; iPad'],
  ['computer', 'Computer'],
  ['bluetooth', 'Bluetooth'],
];

let guide = 'android';
/** What is being linked, until it is linked or refused. */
let busy = '';
let go = () => {};

const steps = (...list) =>
  `<ol class="phone-steps">${list.map((step) => `<li>${step}</li>`).join('')}</ol>`;

/* ---------- Devices with the app ---------- */

const icons = { phone: 'phone', tablet: 'tablet', laptop: 'laptop', tv: 'tv' };

function foundRow({ id, name, kind, link }) {
  const control = link
    ? `<span class="value">Code <strong>${esc(link.code)}</strong></span>`
    : button('phone:link', id, busy === id ? 'Linking…' : 'Link', {
        primary: true,
        disabled: Boolean(busy),
      });
  const about = link?.ours ? 'Accept there, if the phone shows the same code' : '';
  return row(
    `<span class="found-name">${symbol(icons[kind] ?? 'desktop')}${esc(name)}</span>`,
    control,
    about,
  );
}

function found() {
  const devices = app.data.devices.filter(({ linked }) => !linked);
  // Nothing is looked for in a network of strangers. The note above asks about it.
  if (!devices.length && !app.data.networks.some(({ trusted }) => trusted)) return '';
  return `${heading('Found in your network')}${group(
    ...(devices.length
      ? devices.map(foundRow)
      : [
          row(
            'Searching for devices…',
            '<span class="spinner"></span>',
            'Open KDE Connect on the other device',
          ),
        ]),
  )}`;
}

const store = (kind, name) =>
  `<div class="phone-store">${qrCode(APPS[kind], `Code that opens KDE Connect in ${name}`)}<p>Point the camera of the ${kind === 'iphone' ? 'iPhone' : 'phone'} at this code. It opens the free app <b>KDE Connect</b> in ${name}.</p></div>`;

const network = () => {
  const own = app.data.networks.find(({ trusted }) => trusted);
  return own
    ? `“${esc(own.name)}”, the network of this computer`
    : 'the same network as this computer';
};

/* ---------- Bluetooth ---------- */

function blueRow({ address, name, paired }) {
  const label = busy === address ? 'Linking…' : paired ? 'Use' : 'Link';
  return row(
    `<span class="found-name">${symbol('phone')}${esc(name)}</span>`,
    button('phone:pair', address, label, { primary: true, disabled: Boolean(busy) }),
    paired ? 'This computer is already linked with it' : '',
  );
}

function blueList() {
  const { radio } = app.data;
  if (!radio?.there) return group(row('This computer has no Bluetooth', ''));
  if (!radio.looks)
    return group(
      row(
        'Bluetooth phones',
        button('phone:look-blue', '', 'Search', { primary: true }),
        'This computer can be seen by others while it searches',
      ),
    );
  return group(
    ...(radio.found.length
      ? radio.found.map(blueRow)
      : [
          row(
            'Searching for phones…',
            '<span class="spinner"></span>',
            'Keep the Bluetooth settings of the phone open',
          ),
        ]),
  );
}

const bluetoothGuide = () =>
  `${steps(
    'On the phone, open the settings and choose <b>Bluetooth</b>. Leave that page open.',
    'Search here and choose your phone. Both show a code. Accept if both codes are the same.',
    'Allow the phone to share <b>contacts</b> and <b>messages</b> when it asks. On an iPhone, tap the “i” next to this computer and turn on <b>Sync Contacts</b> and <b>Show Notifications</b>.',
  )}${blueList()}<p class="phone-hint">Bluetooth is for calls, which you take here with the microphone and speakers of this computer, and for messages and contacts. Its range is about ten meters.</p>`;

/* ---------- The guides ---------- */

const pages = {
  android: () =>
    `${networkNote()}<div class="phone-guide">${store('android', 'Google Play')}${steps(
      'Install the app and open it.',
      `Connect the phone to ${network()}.`,
      'Choose your phone below, compare the code, and accept on the phone.',
      'In the app, allow what should be shown here: notifications, messages, files.',
    )}</div>${found()}<p class="phone-hint">To take calls here, link the phone over Bluetooth as well. ${`<button class="link" ${on('phone:guide', 'bluetooth')}>Set up Bluetooth…</button>`}</p>`,
  iphone: () =>
    `${heading('1. Calls, messages and contacts')}${bluetoothGuide()}${heading('2. Files and the clipboard')}${networkNote()}<div class="phone-guide">${store('iphone', 'the App Store')}${steps(
      `Connect the iPhone to ${network()}, open the app, and allow it to find devices in the network.`,
      'Choose the iPhone below and accept on it.',
      'Keep the app open while files are transferred. An iPhone stops apps in the background.',
    )}</div>${found()}<p class="phone-note">${symbol('info')}<span><b>What an iPhone does not allow</b>Apple does not let other systems read older messages, write to groups, or send pictures in Messages. Only new messages from individual people appear here, and only while the iPhone is connected. Notifications of other apps cannot be shown here yet.</span></p>`,
  computer: () =>
    `${networkNote()}${steps(
      '<b>Universal OS</b>: open Phone there too, and leave this page open on both.',
      '<b>Windows, Mac or Linux</b>: install the free app KDE Connect from <b>kdeconnect.kde.org</b> and open it.',
      `Connect it to ${network()}, choose it below, and accept on it.`,
    )}${found()}<p class="phone-hint">Do you only want to send some files, without installing an app? <button class="link" ${on('phone:page', 'link')}>Use a link for any device…</button></p>`,
  bluetooth: () => bluetoothGuide(),
};

export function addPage() {
  const { problem, name } = app.data;
  return `<div class="phone-page add"><div class="phone-choice">${segmented('phone:guide', guides, guide)}</div>${problem ? `<p class="phone-note warn">${symbol('info')}<span>${esc(problem)}</span></p>` : ''}${pages[guide]()}<p class="phone-hint">Other devices see this computer as “${esc(name)}”.</p></div>`;
}

/** Ends what only runs for this page. */
export function stopLooking() {
  busy = '';
  if (app.data?.radio?.looks) ask('bluetooth', { on: false }).catch(() => {});
}

const during = async (what, name, about) => {
  busy = what;
  draw();
  await ask(name, about).catch(fail('Not linked'));
  busy = '';
  draw();
};

export function initPhoneAdd(goTo) {
  go = goTo;
  registerActions({
    'phone:guide'(next) {
      guide = next;
      if (app.page === 'add') return draw();
      go('add');
    },
    'phone:link': (device) => during(device, 'link', { device }),
    'phone:pair': (address) => during(address, 'pair', { address }),
    'phone:look-blue': () => tellPhone('Bluetooth does not search', 'bluetooth', { on: true }),
  });
}
