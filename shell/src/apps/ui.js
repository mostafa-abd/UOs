/** Building blocks that more than one app uses. */
import { esc, on } from '../core/dom.js';
import { symbol } from '../art/icons.js';

/** A round or capsule shaped group of toolbar buttons. */
/** `way` marks the buttons that a swipe and the side buttons of a mouse press, see shell/ways.js. */
export const toolGroup = (buttons) =>
  `<div class="tool-group">${buttons
    .map(
      ({ action, value = '', label, icon, pressed, disabled, way }) =>
        `<button ${on(action, value)} ${way ? `data-way="${way}"` : ''} aria-label="${label}" title="${label}" ${pressed == null ? '' : `aria-pressed="${pressed}"`} ${disabled ? 'disabled' : ''}>${symbol(icon, 1.9)}</button>`,
    )
    .join('')}</div>`;

export const segmented = (action, options, selected) =>
  `<div class="segmented" role="group">${options
    .map(
      ([id, name]) =>
        `<button ${on(action, id)} aria-pressed="${id === selected}">${name}</button>`,
    )
    .join('')}</div>`;

/** `side` is a small button of its own at the end of the row: { action, value, label, icon }. */
/** `isOwn` says that a person gave the name, so it is not translated. */
export function navItem({ action, value, name, icon, count, selected, side, isOwn }) {
  const row = `<button ${on(action, value)} ${selected ? 'aria-current="page"' : ''}>${icon ?? ''}<span${isOwn ? ' dir="auto"' : ''}>${esc(name)}</span>${count == null ? '' : `<small>${count}</small>`}</button>`;
  return side
    ? `<div class="nav-row">${row}<button class="nav-side" ${on(side.action, side.value)} aria-label="${esc(side.label)}" title="${esc(side.label)}">${symbol(side.icon, 2)}</button></div>`
    : row;
}

export const navGroup = (title, items) =>
  `${title ? `<h3>${title}</h3>` : ''}${items.map(navItem).join('')}`;

export const sidebarNav = (content) => `<nav data-scroll="sidebar">${content}</nav>`;

export const demoNote = (text) => `<p class="demo-note">${text}</p>`;
