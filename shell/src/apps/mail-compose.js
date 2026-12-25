/** Writing a letter. It takes the place of the open letter in the window of Mail. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { system } from '../core/system.js';
import { formatBytes } from '../data/home-files.js';
import { isChanged, openedDraft } from '../data/mail.js';
import { ask } from '../data/mail-ask.js';
import { symbol } from '../art/icons.js';
import { notify } from '../shell/notifications.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { chooseFiles } from './file-dialog.js';
import { toolGroup } from './ui.js';

/** What a server usually takes. The bridge checks it again. */
export const MOST_BYTES = 25 * 1024 * 1024;

let accounts = () => [];
let onChange = () => {};
/**
 * The letter being written: { id, account, draft, saved, busy, problem, answered, work }.
 * `saved` is what the server has, and `work` ends with the last thing sent to it.
 */
let current = null;
let last = 0;

export const isComposing = () => Boolean(current);
export const composePage = () => `compose-${current.id}`;
const redraw = () => renderWindow('mail');

/** `answered` is the letter that gets the mark of an answered one: { box, uid } */
export async function compose(account, draft, answered = null) {
  await leaveCompose();
  if (!account) return;
  const saved = structuredClone(draft);
  current = { id: ++last, account, draft, saved, answered, busy: false, work: Promise.resolve() };
  openWindow('mail');
  redraw();
  const field = $(draft.to ? '.compose textarea' : '.compose [name="to"]');
  field?.focus();
  field?.setSelectionRange?.(0, 0);
}

/* ---------- Drafts ---------- */

/** Puts the letter into Drafts, in the place of the older one. */
function save(letter) {
  const store = async () => {
    const { draft, account } = letter;
    if (!isChanged(draft, letter.saved)) return;
    const sent = structuredClone(draft);
    const place = await ask('draft', { account, ...sent });
    letter.saved = sent;
    const old = draft.draft;
    draft.draft = place.uid ? place : null;
    // Files that were in the older draft went away together with it.
    if (
      old &&
      draft.draft &&
      sent.files.some(({ box, uid }) => box === old.box && uid === old.uid)
    ) {
      const now = openedDraft(await ask('read', { account, ...place }), place).files;
      draft.files = [...now, ...draft.files.slice(sent.files.length)];
      letter.saved.files = structuredClone(now);
    }
    onChange(account, 'drafts');
  };
  letter.work = letter.work.catch(() => {}).then(store);
  return letter.work;
}

/** Called before something else is shown. A letter that was begun stays in Drafts. */
export async function leaveCompose() {
  const letter = current;
  if (!letter || letter.busy) return;
  current = null;
  try {
    await save(letter);
  } catch ({ message }) {
    notify('mail', 'The draft was not saved', message);
    current ??= letter;
    redraw();
  }
}

async function send() {
  const letter = current;
  if (!letter || letter.busy) return;
  const { draft, account, answered } = letter;
  if (![draft.to, draft.cc, draft.bcc].some((field) => field.trim())) {
    letter.problem = 'Write an address first.';
    return redraw();
  }
  Object.assign(letter, { busy: true, problem: '' });
  redraw();
  try {
    await letter.work.catch(() => {});
    const { saved } = await ask('send', { account, answered, ...draft });
    if (!saved) notify('mail', 'Sent', 'The letter went out, but the server kept no copy in Sent.');
    if (current === letter) current = null;
    onChange(account, 'sent');
  } catch ({ message }) {
    Object.assign(letter, { busy: false, problem: message });
  }
  redraw();
}

/* ---------- Files ---------- */

async function attach() {
  const letter = current;
  const files = await chooseFiles('', 'Attach files', { go: 'Attach' });
  if (files) addFiles(letter, files);
}

function addFiles(letter, files) {
  if (!letter || current !== letter || letter.busy) return;
  let total = letter.draft.files.reduce((sum, file) => sum + (file.size ?? 0), 0);
  letter.problem = '';
  for (const { path, name, bytes = 0, size = bytes } of files) {
    total += size;
    if (total > MOST_BYTES) {
      letter.problem = `“${name}” is too large. All files together can have 25 MB.`;
      break;
    }
    letter.draft.files.push({ path, name, size });
  }
  redraw();
}

/* ---------- The window ---------- */

export const composeTools = () =>
  toolGroup([
    { action: 'mail:discard', label: 'Delete draft', icon: 'trash', disabled: current.busy },
    {
      action: 'mail:attach',
      label: 'Attach a file',
      icon: 'attach',
      disabled: current.busy || !system,
    },
  ]) + toolGroup([{ action: 'mail:send', label: 'Send', icon: 'send', disabled: current.busy }]);

export function renderCompose() {
  const { id, account, draft, problem, busy } = current;
  const line = (label, name) =>
    `<label><span>${label}</span><input name="${name}" value="${esc(draft[name])}" autocomplete="off" spellcheck="false" maxlength="20000"></label>`;
  const list = accounts();
  const sender =
    list.length > 1
      ? `<label><span>From:</span><select name="account" ${draft.draft || draft.files.some(({ uid }) => uid) ? 'disabled' : ''}>${list.map((one) => `<option value="${esc(one.id)}" ${one.id === account ? 'selected' : ''}>${esc(one.address)}</option>`).join('')}</select></label>`
      : '';
  const files = draft.files.map(
    ({ name, size }, i) =>
      `<span class="mail-file">${symbol('attach')}<span>${esc(name)}</span><small>${formatBytes(size ?? 0)}</small><button type="button" ${on('mail:detach', i)} aria-label="Remove ${esc(name)}">${symbol('close', 2.4)}</button></span>`,
  );
  return `<form class="compose" data-key="${id}" data-form="mail-compose" ${busy ? 'inert' : ''}>${problem ? `<p class="mail-note problem" role="alert">${esc(problem)}</p>` : ''}${line('To:', 'to')}${line('Cc:', 'cc')}${line('Bcc:', 'bcc')}${sender}${line('Subject:', 'subject')}${files.length ? `<div class="mail-files">${files.join('')}</div>` : ''}<textarea name="text" aria-label="Text" dir="auto">\n${esc(draft.text)}</textarea></form>`;
}

export const composeTitle = () => (current.busy ? 'Sending…' : 'New Message');

export function initMailCompose(allAccounts, changed) {
  accounts = allAccounts;
  onChange = changed;
  registerActions({
    'mail:send': send,
    'mail:attach': attach,
    'mail:add-files': (list) => addFiles(current, JSON.parse(list)),
    'mail:detach': (i) => {
      current.draft.files.splice(Number(i), 1);
      redraw();
    },
    'mail:save-draft': async () => {
      const letter = current;
      if (!letter) return;
      letter.problem = await save(letter).then(
        () => '',
        ({ message }) => message,
      );
      redraw();
    },
    'mail:discard': async () => {
      const letter = current;
      if (!letter) return;
      current = null;
      redraw();
      await letter.work.catch(() => {});
      const { draft, account } = letter;
      if (!draft.draft) return;
      await ask('move', { account, ...draft.draft, to: 'trash' }).catch(({ message }) =>
        notify('mail', 'The draft was not deleted', message),
      );
      onChange(account, 'drafts');
    },
  });
  document.addEventListener('input', ({ target }) => {
    if (!current || !target.closest('.compose')) return;
    if (target.name === 'account') current.account = target.value;
    else if (target.name) current.draft[target.name] = target.value;
  });
  // A computer that loses its power loses at most a minute of writing.
  setInterval(() => {
    if (current && !current.busy) save(current).catch(() => {});
  }, 60_000);
}
