import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { titleIn } from '../data/note-lock.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item, line } from '../shell/menu.js';
import { openWindow, renderWindow } from '../shell/windows.js';
import {
  closedView,
  forget,
  initNoteLocks,
  isClosed,
  lockItems,
  lockTool,
  textOf,
  write,
} from './note-locks.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

let selected = prefs.notes[0]?.id;

const titleOf = (note) => note.text.split('\n').find((line) => line.trim()) ?? 'New Note';
const summaryOf = (note) =>
  note.locked
    ? 'Locked'
    : (note.text.split('\n').filter((line) => line.trim())[1] ?? 'No additional text');
const row = (note) =>
  `<button class="note-row" ${on('notes:open', note.id)} ${note.id === selected ? 'aria-current="page"' : ''}><b>${note.locked ? symbol(isClosed(note) ? 'lock' : 'unlock', 2) : ''}<span>${esc(titleOf(note))}</span></b><small>${esc(summaryOf(note))}</small></button>`;

const current = () => prefs.notes.find((note) => note.id === selected) ?? prefs.notes[0];

function render() {
  const note = current();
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
    middle: `<header class="bar"><div class="title"><b>Notes</b><small>${prefs.notes.length} ${prefs.notes.length === 1 ? 'note' : 'notes'}</small></div><span class="grow"></span>${toolGroup([lockTool(note), { action: 'notes:delete', label: 'Delete note', icon: 'trash', disabled: !note || isClosed(note) }])}</header><div class="column-list" data-scroll="middle">${prefs.notes.map(row).join('')}</div>`,
    heading: '',
    tools: toolGroup([{ action: 'notes:new', label: 'New note', icon: 'compose' }]),
    body: isClosed(note)
      ? closedView(note)
      : note
        ? `<div id="note-text" class="note-text" contenteditable="plaintext-only" role="textbox" aria-multiline="true" aria-label="Note" spellcheck="false" tabindex="0">${esc(textOf(note))}</div>`
        : '<p class="empty">No note selected</p>',
  };
}

const menus = () => ({
  File:
    item('New Note', 'notes:new', '', { keys: '⌘N', icon: 'compose' }) +
    item('Delete Note', 'notes:delete', '', {
      icon: 'trash',
      disabled: !current() || isClosed(current()),
    }) +
    line +
    lockItems(current()),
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
        $('.app-door input', $('[data-window="notes"]'))?.focus();
      },
      'notes:new': () => {
        selected = Math.max(0, ...prefs.notes.map((note) => note.id)) + 1;
        setPref('notes', [{ id: selected, text: '' }, ...prefs.notes]);
        openWindow('notes');
        renderWindow('notes');
        $('#note-text').focus();
      },
      'notes:delete': () => {
        // Nobody deletes what they cannot read.
        if (isClosed(current())) return;
        forget(selected);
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
      const shown = $('.note-row[aria-current]');
      if (current().locked) {
        $('b span', shown).textContent = titleIn(text) || 'New Note';
        return write(selected, text);
      }
      setPref(
        'notes',
        prefs.notes.map((note) => (note.id === selected ? { ...note, text } : note)),
      );
      // Update the list row in place, so the text field keeps its caret.
      const note = prefs.notes.find((n) => n.id === selected);
      $('b span', shown).textContent = titleOf(note);
      $('small', shown).textContent = summaryOf(note);
    });
    addContextMenu('.note-row', (element) => {
      if (Number(element.dataset.value) !== selected)
        runAction('notes:open', element.dataset.value);
      return (
        lockItems(current()) +
        line +
        item('Delete Note', 'notes:delete', '', { icon: 'trash', disabled: isClosed(current()) })
      );
    });
    initNoteLocks();
  },
};
