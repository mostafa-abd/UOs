/** A program that came as a file and not from a store: where it is from, and what others say. */
import { esc, on } from '../core/dom.js';
import { call } from '../core/system.js';

/** Markup for the dialog that asks before such a program is opened the first time. */
export async function askWhereFrom(path) {
  const from = await call('safety.origin', path).catch(() => null);
  const origin = from ? `It came from <b>${esc(from)}</b>. ` : '';
  return `${origin}Only go on if you trust its maker. <button type="button" class="link" ${on('safety:ask', path)}>Look it up…</button>`;
}
