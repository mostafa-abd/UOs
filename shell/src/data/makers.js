/** Who made a program that came as a file, in words. See publisher/mod.rs of the bridge. */
import { esc } from '../core/dom.js';

/** Markup for { is, name }. Only a name that somebody has checked is told as a fact. */
export function makerText({ is, name } = {}) {
  const who = `<b dir="auto">${esc(name ?? '')}</b>`;
  const text = {
    known: `Its developer is ${who}, as confirmed by its signature.`,
    claims: `Its developer is listed as ${who}. This name has not been verified.`,
    unsigned: 'It is not signed, so its developer cannot be verified.',
    broken:
      '<b>Its signature is not valid.</b> The file may have been changed by another person. It is recommended not to open it.',
    unknown: 'It is signed, but this computer cannot verify by whom.',
  }[is];
  // Each sentence stands by itself, so that it can be translated.
  return text ? `<span>${text}</span>` : '';
}
