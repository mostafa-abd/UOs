import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { avatar, symbol } from '../art/icons.js';
import { mails } from '../data/demo.js';
import { notify } from '../shell/notifications.js';
import { item } from '../shell/menu.js';
import { renderWindow } from '../shell/windows.js';
import { navGroup, sidebarNav, toolGroup } from './ui.js';

const state = {
  selected: mails[0].id,
  box: 'inbox',
  archived: [],
  flagged: [],
  read: [mails[0].id],
};

const inBox = (mail) =>
  ({
    inbox: !state.archived.includes(mail.id),
    flagged: state.flagged.includes(mail.id),
    archive: state.archived.includes(mail.id),
  })[state.box];

const row = (mail) =>
  `<button class="mail-row" ${on('mail:open', mail.id)} ${mail.id === state.selected ? 'aria-current="page"' : ''}><i class="${state.read.includes(mail.id) ? '' : 'unread'}"></i><span><b>${mail.from}</b><time>${mail.time}</time><em>${mail.subject}</em><small>${esc(mail.body)}</small></span></button>`;

function render() {
  const list = mails.filter(inBox);
  const mail = list.find((m) => m.id === state.selected) ?? list[0];
  state.selected = mail?.id;
  const box = (id, name, icon, count) => ({
    action: 'mail:box',
    value: id,
    name,
    icon: symbol(icon),
    count: count || undefined,
    selected: id === state.box,
  });
  const unread = mails.filter(
    (m) => !state.read.includes(m.id) && !state.archived.includes(m.id),
  ).length;
  return {
    className: 'mail three-columns',
    sidebar: sidebarNav(
      navGroup('Favorites', [
        box('inbox', 'Inbox', 'inbox', unread),
        box('flagged', 'Flagged', 'flag', state.flagged.length),
        box('archive', 'Archive', 'archive'),
      ]),
    ),
    middle: `<header class="bar"><div class="title"><b>${{ inbox: 'Inbox', flagged: 'Flagged', archive: 'Archive' }[state.box]}</b><small>${list.length} messages</small></div></header><div class="column-list" data-scroll="middle">${list.map(row).join('')}</div>`,
    heading: '',
    tools: mail
      ? toolGroup([
          { action: 'mail:archive', value: mail.id, label: 'Archive', icon: 'archive' },
          {
            action: 'mail:flag',
            value: mail.id,
            label: 'Flag',
            icon: 'flag',
            pressed: state.flagged.includes(mail.id),
          },
        ]) + toolGroup([{ action: 'mail:reply', label: 'Reply', icon: 'reply' }])
      : '',
    body: mail
      ? `<article class="letter"><header>${avatar(mail.initials, mail.hue)}<div><b>${mail.from}</b><span>${mail.subject}</span></div><time>${mail.time}</time></header><p>${esc(mail.body)}</p></article>`
      : '<p class="empty">No message selected</p>',
  };
}

const toggle = (list, id) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);

function update(change) {
  change();
  renderWindow('mail');
}

const menus = () => {
  const id = state.selected;
  const options = { disabled: id == null };
  return {
    afterView: {
      Mailbox: [
        ['inbox', 'Inbox'],
        ['flagged', 'Flagged'],
        ['archive', 'Archive'],
      ]
        .map(([box, name], i) =>
          item(name, 'mail:box', box, { keys: `⌘${i + 1}`, checked: state.box === box }),
        )
        .join(''),
      Message:
        item('Reply', 'mail:reply', id ?? '', { ...options, keys: '⌘R', icon: 'reply' }) +
        item(state.flagged.includes(id) ? 'Unflag' : 'Flag', 'mail:flag', id ?? '', {
          ...options,
          keys: '⇧⌘L',
          icon: 'flag',
        }) +
        item(state.archived.includes(id) ? 'Move to Inbox' : 'Archive', 'mail:archive', id ?? '', {
          ...options,
          keys: '⌃⌘A',
          icon: 'archive',
        }),
    },
  };
};

export const mail = {
  render,
  menus,
  init: () =>
    registerActions({
      'mail:open': (id) =>
        update(() => {
          state.selected = id;
          state.read = [...new Set([...state.read, id])];
        }),
      'mail:box': (id) => update(() => (state.box = id)),
      'mail:archive': (id) => update(() => (state.archived = toggle(state.archived, id))),
      'mail:flag': (id) => update(() => (state.flagged = toggle(state.flagged, id))),
      'mail:reply': () =>
        notify('mail', 'Mail', 'Mail accounts are not connected in this prototype.'),
    }),
};
