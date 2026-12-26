/** Who made a program that came as a file, in words. See publisher/mod.rs of the bridge. */
import { esc } from '../core/dom.js';

/** Markup for { is, name }. Only a name that somebody has checked is told as a fact. */
export function makerText({ is, name } = {}) {
  const who = `<b dir="auto">${esc(name ?? '')}</b>`;
  const text = {
    known: `Its maker is ${who}, as its signature proves.`,
    claims: `Its maker calls itself ${who}. Nobody has checked that name.`,
    unsigned: 'It is not signed, so nobody can say who made it.',
    broken:
      '<b>Its signature is not valid.</b> Somebody may have changed the file. Better do not open it.',
    unknown: 'It is signed, but this computer cannot check by whom.',
  }[is];
  // Each sentence stands by itself, so that it can be translated.
  return text ? `<span>${text}</span>` : '';
}
