import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { item as menuItem } from '../shell/menu.js';
import { sidebarNav, toolGroup } from './ui.js';

const lists = {
  open: { name: 'Reminders', color: '#0a7aff', icon: 'list', has: (item) => !item.done },
  all: { name: 'All', color: '#5b626a', icon: 'inbox', has: () => true },
  done: { name: 'Completed', color: '#74808c', icon: 'check', has: (item) => item.done },
};
let selected = 'open';

function render() {
  const list = lists[selected];
  const rows = prefs.reminders
    .map((item, index) => ({ item, index }))
    .filter(({ item }) => list.has(item));
  return {
    className: 'reminders',
    heading: '',
    tools: toolGroup([{ action: 'reminders:new', label: 'New reminder', icon: 'plus' }]),
    sidebar: sidebarNav(
      `<div class="smart-lists">${Object.entries(lists)
        .map(
          ([id, l]) =>
            `<button ${on('reminders:list', id)} style="--color:${l.color}" ${id === selected ? 'aria-current="page"' : ''}>${symbol(l.icon, 2)}<strong>${prefs.reminders.filter(l.has).length}</strong><span>${l.name}</span></button>`,
        )
        .join('')}</div>`,
    ),
    body: `<div class="reminder-title" style="--color:${list.color}"><h2>${list.name}</h2><strong>${rows.length}</strong></div>${rows
      .map(
        ({ item, index }) =>
          `<label class="reminder"><input type="checkbox" data-reminder="${index}" ${item.done ? 'checked' : ''}><span>${esc(item.text)}</span></label>`,
      )
      .join(
        '',
      )}<form class="reminder" data-form="reminder"><i></i><input id="reminder-input" placeholder="New reminder" aria-label="New reminder" autocomplete="off"></form>`,
  };
}

const menus = () => ({
  File: menuItem('New Reminder', 'reminders:new', '', { keys: '⌘N', icon: 'plus' }),
  View: Object.entries(lists)
    .map(([id, { name }], i) =>
      menuItem(name, 'reminders:list', id, { keys: `⌘${i + 1}`, checked: id === selected }),
    )
    .join(''),
});

export const reminders = {
  render,
  menus,
  init() {
    registerActions({
      'reminders:new': () => $('#reminder-input').focus(),
      'reminders:list': (id) => {
        selected = id;
        setPref('reminders', prefs.reminders);
      },
    });
    document.addEventListener('change', ({ target }) => {
      const { reminder } = target.dataset;
      if (reminder == null) return;
      const list = prefs.reminders.map((item, i) =>
        i === Number(reminder) ? { ...item, done: target.checked } : item,
      );
      // Leave the tick visible for a moment before the row moves to another list.
      setTimeout(() => setPref('reminders', list), 350);
    });
  },
  submit(form) {
    const text = $('input', form).value.trim();
    if (!text) return;
    if (selected === 'done') selected = 'open';
    setPref('reminders', [...prefs.reminders, { text, done: false }]);
    $('#reminder-input').focus();
  },
};
