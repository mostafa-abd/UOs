/** System Settings: who may find this computer, and what each linked device may do. */
import { registerActions, runAction } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { ask } from '../data/phone-ask.js';
import { abilities, isApple } from '../data/phone.js';
import { renderWindow } from '../shell/windows.js';
import { app, phones, tellPhone } from './phone-state.js';
import {
  button,
  group,
  heading,
  intro,
  LOOKING,
  problem,
  row,
  switchRow,
} from './settings-rows.js';

const state = { problem: '', open: '', name: null };

let starting = null;

async function loadPhonePane() {
  try {
    app.data = await ask('state');
    state.problem = '';
  } catch ({ message }) {
    state.problem = message;
  }
  renderWindow('settings');
}

/** What a phone can do depends on its links, so each switch turns something off for both. */
function deviceRows(phone) {
  const links = [phone.wifi, phone.blue].filter(Boolean);
  const isApplePhone = isApple(phone);
  const known = [...new Set(links.flatMap(({ can }) => can ?? []))];
  const shown = abilities.filter(
    ([id]) =>
      (!known.length || known.includes(id)) &&
      !(isApplePhone && ['notifications', 'media', 'browse'].includes(id)),
  );
  const isOpen = state.open === phone.id;
  const head = row(
    esc(phone.name),
    `<div class="setting-buttons">${button('phone:pane-open', phone.id, isOpen ? 'Close' : 'What It May Do…')}${button('phone:unlink-ask', phone.id, 'Unlink…')}</div>`,
    phone.near ? 'Connected' : 'Not connected',
  );
  if (!isOpen) return group(head);
  return group(
    head,
    ...shown.map(([id, name, detail]) => {
      const isOn = !links.every(({ off }) => off?.includes(id));
      return switchRow(
        name,
        isOn,
        on('phone:allow', `${phone.id} ${id} ${isOn ? 'off' : 'on'}`),
        detail,
      );
    }),
  );
}

export function phonePane() {
  const head = intro(
    'phone',
    'Link phones and other computers to share files, messages and calls.',
  );
  const { data } = app;
  if (!data) starting ??= loadPhonePane().finally(() => (starting = null));
  if (!data) return `${head}${state.problem ? problem(state.problem) : group(LOOKING)}`;
  const now = data.networks.map(({ id, name, trusted, kind }) =>
    switchRow(
      esc(name),
      trusted,
      `${on('phone:trust-set', `${trusted ? 'off' : 'on'} ${id}`)} ${kind === 'hotspot' ? 'disabled' : ''}`,
      kind === 'hotspot' ? 'The hotspot of this computer' : 'This computer is in this network now',
    ),
  );
  const others = data.known
    .filter(({ id }) => !data.networks.some((network) => network.id === id))
    .map(({ id, name }) => row(esc(name), button('phone:trust-set', `off ${id}`, 'Forget')));
  const networks = [...now, ...others];
  const devices = phones();
  return `${head}${problem(state.problem || data.problem || data.closed || '')}${group(
    row(
      'Name of this computer',
      `<form class="phone-name" data-form="phone-name"><input name="name" value="${esc(state.name ?? data.name)}" aria-label="Name of this computer" maxlength="32" autocomplete="off" spellcheck="false"></form>`,
      'Other devices see it',
    ),
    switchRow(
      'Found by devices nearby',
      data.nearby,
      on('phone:nearby', data.nearby ? 'off' : 'on'),
      'Others can offer you files with LocalSend. You are asked each time.',
    ),
  )}${heading('Devices')}${devices.map(deviceRows).join('')}<div class="setting-end">${button('phone:open-add', '', 'Add Device…')}</div>${heading('Your own networks')}${group(...(networks.length ? networks : [row('No network', '')]))}<p class="setting-note">${symbol('lock')} Devices are only found, and let in, in networks that you trust. Everywhere else this computer stays silent. Everything between linked devices is encrypted and goes directly from one to the other, never over the internet.</p>`;
}

const change = async (title, name, about) => {
  await tellPhone(title, name, about);
  await loadPhonePane();
};

export function initPhonePane() {
  registerActions({
    'phone:pane-open'(id) {
      state.open = state.open === id ? '' : id;
      renderWindow('settings');
    },
    'phone:open-add'() {
      runAction('window:open', 'phone');
      runAction('phone:page', 'add');
    },
    'phone:trust-set'(value) {
      const [turn, ...network] = value.split(' ');
      return change('This did not work', 'trust', {
        network: network.join(' '),
        on: turn === 'on',
      });
    },
    async 'phone:allow'(value) {
      const [id, ability, turn] = value.split(' ');
      const { wifi, blue } = phones().find((phone) => phone.id === id) ?? {};
      for (const link of [wifi, blue].filter(Boolean))
        await tellPhone('This did not work', 'allow', {
          device: link.id,
          ability,
          on: turn === 'on',
        });
      return loadPhonePane();
    },
  });
  const rename = () => {
    const name = state.name?.trim();
    state.name = null;
    if (name && name !== app.data?.name) change('The name stays', 'name', { name });
  };
  // News of a device draws the pane again, also while somebody types.
  document.addEventListener('input', ({ target }) => {
    if (target.form?.dataset.form === 'phone-name') state.name = target.value;
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'phone-name') rename();
  });
  document.addEventListener('focusout', ({ target }) => {
    if (target.form?.dataset.form === 'phone-name') rename();
  });
}
