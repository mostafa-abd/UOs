/** Adding, changing and removing the accounts of Mail. A password goes to the bridge at once. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call } from '../core/system.js';
import { providers } from '../data/mail.js';
import { ask } from '../data/mail-ask.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';

let known = () => [];
let onChange = () => {};
/** Who the dialog is about: { name, address } */
let person = {};

const dialog = (form, label, content, buttons) =>
  openLayer(
    `<form class="dialog mail-dialog glass thick" data-form="${form}" role="dialog" aria-label="${label}">${content}<p class="problem" role="alert"></p><div><button type="button" ${on('layer:close')}>Cancel</button>${buttons}</div></form>`,
    { dim: true },
  );

const field = (label, name, value, more = '') =>
  `<label>${label}<input name="${name}" value="${esc(value)}" autocomplete="off" spellcheck="false" ${more}></label>`;

function askPerson() {
  dialog(
    'mail-person',
    'Add an account',
    `<h2>Add a mail account</h2><p>Mail finds the servers by the part after the @. Nothing else is sent for that.</p>${field('Your name', 'name', person.name ?? '', 'required maxlength="100"')}${field('Address', 'address', person.address ?? '', 'type="email" required maxlength="254" placeholder="name@example.com"')}`,
    '<button class="primary">Continue</button>',
  );
  $('.mail-dialog input').focus();
}

const server = (id, title, { host = '', port = '', starttls = false, user = '' }) =>
  `<h3>${title}</h3>${field('Server', `${id}-host`, host, 'required maxlength="253"')}${field('Port', `${id}-port`, port, 'type="number" min="1" max="65535" required')}<label>Encryption<select name="${id}-security"><option value="tls">From the start (TLS)</option><option value="starttls" ${starttls ? 'selected' : ''}>After hello (STARTTLS)</option></select></label>${field('User name', `${id}-user`, user, 'required maxlength="254"')}`;

const link = (page, label) =>
  page ? `<button type="button" class="link" ${on('mail:go', page)}>${label}</button>` : '';

/** `found` is what the bridge knows: { kind, imap, smtp } */
function askPassword(found) {
  const provider = providers[found.kind];
  if (!found.imap) {
    const { name, text, page } = provider ?? providers.oauth;
    dialog(
      'mail-website',
      name,
      `<h2>${name} does not work in Mail yet</h2><p>${text}</p>`,
      page
        ? `<button type="button" class="primary" ${on('mail:go', page)}>Open Website</button>`
        : '',
    );
    return;
  }
  const guess = found.kind === 'guess';
  const note = provider
    ? `<p>${provider.text}</p>${link(provider.page, 'Create an app password')}`
    : `<p>${guess ? 'The servers were not found. These are a guess, so compare them with what your provider says.' : esc(person.address)}</p>`;
  dialog(
    'mail-password',
    'Password of the account',
    `<h2>${provider ? provider.name : 'Sign in'}</h2>${note}${field(provider ? 'App password' : 'Password', 'password', '', 'type="password" required maxlength="1000"')}<details ${guess ? 'open' : ''}><summary>Servers</summary>${server('imap', 'Incoming mail (IMAP)', found.imap)}${server('smtp', 'Outgoing mail (SMTP)', found.smtp)}</details>`,
    '<button class="primary">Sign In</button>',
  );
  $('.mail-dialog [name="password"]').focus();
}

/** Does the work of a dialog and shows in it why that failed. */
async function work(form, busy, job) {
  const button = $('.primary', form);
  const label = button.textContent;
  button.disabled = true;
  button.textContent = busy;
  try {
    return await job();
  } catch ({ message }) {
    if (!form.isConnected) notify('mail', 'The account was not added', message);
    else $('.problem', form).textContent = message;
    return null;
  } finally {
    button.disabled = false;
    button.textContent = label;
  }
}

async function submitPerson(form) {
  const { name, address } = Object.fromEntries(new FormData(form));
  person = { name: name.trim(), address: address.trim() };
  const found = await work(form, 'Searching…', () => ask('find', { address: person.address }));
  if (found && form.isConnected) askPassword(found);
}

async function submitPassword(form) {
  const values = Object.fromEntries(new FormData(form));
  const read = (id) => ({
    host: values[`${id}-host`].trim().toLowerCase(),
    port: Number(values[`${id}-port`]),
    starttls: values[`${id}-security`] === 'starttls',
    user: values[`${id}-user`].trim(),
  });
  // Google shows its app passwords in groups of four letters, and people copy the spaces too.
  const { password } = values;
  const plain = /^(?:[a-z]{4} ){3}[a-z]{4}$/.test(password)
    ? password.replaceAll(' ', '')
    : password;
  const account = { ...person, password: plain, imap: read('imap'), smtp: read('smtp') };
  const done = await work(form, 'Signing in…', async () => {
    await ask('add', account);
    return true;
  });
  if (!done) return;
  if (form.isConnected) closeLayer();
  onChange(person.address);
}

function askRemove(id) {
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="Remove the account"><h2>Remove “${esc(id)}” from this computer?</h2><p>Its password and settings are deleted here. The mail stays on the server.</p><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('mail:remove', id)}>Remove</button></div></div>`,
    { dim: true },
  );
}

/** `accounts` answers with the accounts, and `changed` hears of the one that is new. */
export function initMailAccounts(accounts, changed) {
  known = accounts;
  onChange = changed;
  registerActions({
    'mail:add': () => {
      person = {};
      askPerson();
    },
    'mail:sign-in': (id) => {
      const account = known().find((one) => one.id === id);
      if (!account) return;
      person = { name: account.name, address: account.address };
      askPassword({ kind: '', imap: account.imap, smtp: account.smtp });
    },
    'mail:remove-ask': askRemove,
    'mail:remove': async (id) => {
      closeLayer();
      try {
        await ask('remove', { account: id });
      } catch ({ message }) {
        return notify('mail', 'The account was not removed', message);
      }
      onChange(null);
    },
    /** Opens a page in the real browser. Only http and https arrive there. */
    'mail:go': (page) => {
      closeLayer();
      call('web.open', page, false).catch(({ message }) =>
        notify('mail', 'The page did not open', message),
      );
    },
  });
  document.addEventListener('submit', ({ target }) => {
    if (target.dataset.form === 'mail-person') submitPerson(target);
    if (target.dataset.form === 'mail-password') submitPassword(target);
  });
}
