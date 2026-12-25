import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { item, line } from '../shell/menu.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import { printText } from './print-dialog.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

let selected = prefs.notes[0]?.id;

const titleOf = (note) => note.text.split('\n').find((line) => line.trim()) ?? 'New Note';
const summaryOf = (note) =>
  note.text.split('\n').filter((line) => line.trim())[1] ?? 'No additional text';
const row = (note) =>
  `<button class="note-row" ${on('notes:open', note.id)} ${note.id === selected ? 'aria-current="page"' : ''}><b>${esc(titleOf(note))}</b><small>${esc(summaryOf(note))}</small></button>`;

function render() {
  const note = prefs.notes.find((n) => n.id === selected) ?? prefs.notes[0];
  selected = note?.id;
  return {
    className: 'notes three-columns',
    sidebar: sidebarNav(
      navGroup('On This Computer', [
        {
          action: 'notes:all',
          value: '',
          name: 'Notes',
          icon: symbol('documents'),
          count: prefs.notes.length,
          selected: true,
        },
      ]),
    ),
    middle: `<header class="bar"><div class="title"><b>Notes</b><small>${prefs.notes.length} ${prefs.notes.length === 1 ? 'note' : 'notes'}</small></div><span class="grow"></span>${toolGroup([{ action: 'notes:delete', label: 'Delete note', icon: 'trash', disabled: !note }])}</header><div class="column-list" data-scroll="middle">${prefs.notes.map(row).join('')}</div>`,
    heading: '',
    tools: toolGroup([{ action: 'notes:new', label: 'New note', icon: 'compose' }]),
    body: note
      ? `<div id="note-text" class="note-text" contenteditable="plaintext-only" role="textbox" aria-multiline="true" aria-label="Note" spellcheck="false" tabindex="0">${esc(note.text)}</div>`
      : '<p class="empty">No note selected</p>',
  };
}

const menus = () => ({
  File:
    item('New Note', 'notes:new', '', { keys: '⌘N', icon: 'compose' }) +
    item('Delete Note', 'notes:delete', '', { icon: 'trash', disabled: !prefs.notes.length }) +
    line +
    item('Print…', 'notes:print', '', {
      keys: '⌘P',
      icon: 'printer',
      disabled: !prefs.notes.length,
    }),
});

export const notes = {
  render,
  menus,
  init() {
    registerActions({
      'notes:all': () => {},
      'notes:open': (id) => {
        selected = Number(id);
        renderWindow('notes');
      },
      'notes:new': () => {
        selected = Math.max(0, ...prefs.notes.map((note) => note.id)) + 1;
        setPref('notes', [{ id: selected, text: '' }, ...prefs.notes]);
        openWindow('notes');
        renderWindow('notes');
        $('#note-text').focus();
      },
      'notes:print': () => {
        const note = prefs.notes.find((n) => n.id === selected);
        if (note) printText('notes', titleOf(note), note.text);
      },
      'notes:delete': () => {
        setPref(
          'notes',
          prefs.notes.filter((note) => note.id !== selected),
        );
        renderWindow('notes');
      },
    });
    document.addEventListener('input', ({ target }) => {
      if (target.id !== 'note-text') return;
      const text = target.innerText.replace(/\n$/, '');
      setPref(
        'notes',
        prefs.notes.map((note) => (note.id === selected ? { ...note, text } : note)),
      );
      // Update the list row in place, so the text field keeps its caret.
      const note = prefs.notes.find((n) => n.id === selected);
      const current = $('.note-row[aria-current]');
      $('b', current).textContent = titleOf(note);
      $('small', current).textContent = summaryOf(note);
    });
  },
};
