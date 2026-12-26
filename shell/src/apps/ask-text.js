/** A small dialog that asks for one line of text, such as a new name. */
import { $, esc, on } from '../core/dom.js';
import { closeLayer, openLayer } from '../shell/overlays.js';

let answer = null;

/** Returns what was typed, without spaces around it. Without an answer it never returns. */
export function askText({ title, text = '', label = title, value = '', done = 'OK' }) {
  openLayer(
    `<form class="dialog ask-text glass thick" data-ask role="dialog" aria-label="${esc(title)}"><h2 dir="auto" data-ours>${esc(title)}</h2>${text ? `<p>${esc(text)}</p>` : ''}<input value="${esc(value)}" aria-label="${esc(label)}" dir="auto" autocomplete="off" spellcheck="false" maxlength="200" required><div><button type="button" ${on('layer:close')}>Cancel</button><button class="primary">${esc(done)}</button></div></form>`,
    { dim: true },
  );
  $('.ask-text input').select();
  return new Promise((resolve) => (answer = resolve));
}

document.addEventListener('submit', (event) => {
  if (!('ask' in event.target.dataset)) return;
  event.preventDefault();
  const text = $('input', event.target).value.trim();
  if (!text) return;
  closeLayer();
  answer?.(text);
  answer = null;
});
