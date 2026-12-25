/** Dialogs that ask for a password and stay open until the system has accepted it. */
import { $, on } from '../core/dom.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';

export const secret = (id, label) =>
  `<input id="${id}" type="password" placeholder="${label}" aria-label="${label}" autocomplete="off" spellcheck="false" required maxlength="128">`;

/** The first field gets the keyboard. */
export function openForm(name, { title, text, fields, go, data = '' }) {
  openLayer(
    `<form class="dialog password-dialog glass thick" data-form="${name}" ${data} role="dialog" aria-label="${title}"><h2>${title}</h2><p role="status">${text}</p>${fields}<div><button type="button" ${on('layer:close')}>Cancel</button><button class="primary">${go}</button></div></form>`,
    { dim: true },
  );
  $('.password-dialog input').focus();
}

/** Whether this dialog is open. One that fades out is not in the layer any more. */
export const formIsOpen = (name) => $(`#layer [data-form="${name}"]`) !== null;

/** Does something as soon as this dialog is not open any more, such as forgetting a password. */
export function afterForm(name, done) {
  const watcher = new MutationObserver(() => {
    if (formIsOpen(name)) return;
    watcher.disconnect();
    done();
  });
  watcher.observe($('#layer'), { childList: true });
}

/** Says in the dialog what is wrong. */
export const refuse = (form, problem) => ($('p', form).textContent = problem);

/** Sends a dialog and closes it, or shows in it why that did not work. */
export async function send(form, busy, work) {
  const go = $('.primary', form);
  const label = go.textContent;
  go.disabled = true;
  go.textContent = busy;
  const problem = await work().then(
    () => '',
    ({ message }) => message,
  );
  if (!form.isConnected) {
    if (problem) notify('settings', 'This did not work', problem);
    return !problem;
  }
  if (!problem) {
    closeLayer();
    return true;
  }
  go.disabled = false;
  go.textContent = label;
  refuse(form, problem);
  $('input', form).select();
  return false;
}
