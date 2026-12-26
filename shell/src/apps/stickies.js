/** Sticky Notes: all notes of the desktop in one window. */
import { esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item } from '../shell/menu.js';
import { paperStyle, stickyMenu } from '../shell/stickies.js';
import { toolGroup } from './ui.js';

const paper = (note) =>
  `<button class="sticky-paper" data-key="${note.id}" data-id="${note.id}" ${on('stickies:show', note.id)} style="${paperStyle(note)}" dir="auto">${esc(note.text.trim().slice(0, 300)) || '<em>Empty</em>'}</button>`;

export const stickies = {
  render: () => ({
    className: 'stickies',
    tools: toolGroup([{ action: 'stickies:new', label: 'New sticky note', icon: 'plus' }]),
    body: prefs.stickies.length
      ? `<div class="sticky-grid">${prefs.stickies.toReversed().map(paper).join('')}</div>`
      : `<div class="sticky-none"><p>Sticky notes stay on the desktop, where you can see them. You can also right-click the desktop to make one.</p><button class="primary" ${on('stickies:new')}>New Sticky Note</button></div>`,
  }),
  menus: () => ({
    File: item('New Sticky Note', 'stickies:new', '', { keys: '⌘N', icon: 'plus' }),
  }),
  init: () => addContextMenu('.sticky-paper', ({ dataset }) => stickyMenu(dataset.id)),
};
