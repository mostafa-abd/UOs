import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { avatar, symbol } from '../art/icons.js';
import { conversations } from '../data/demo.js';
import { item } from '../shell/menu.js';
import { renderWindow } from '../shell/windows.js';
import { sidebarNav, toolGroup } from './ui.js';

let selected = conversations[0].id;
const current = () => conversations.find((chat) => chat.id === selected);

const preview = (chat) =>
  `<button class="conversation" ${on('messages:open', chat.id)} ${chat.id === selected ? 'aria-current="page"' : ''}>${avatar(chat.initials, chat.hue)}<span><b>${chat.name}</b><time>${chat.time}</time><small>${esc(chat.messages.at(-1)[1])}</small></span></button>`;

/** Only the last bubble of a run from one person gets a tail. */
const bubble = ([side, text], i, all) =>
  `<p class="bubble ${side} ${all[i + 1]?.[0] === side ? '' : 'tail'}">${esc(text)}</p>`;

function render() {
  const chat = current();
  return {
    className: 'messages',
    sidebarTools: toolGroup([
      { action: 'messages:compose', label: 'Write a message', icon: 'compose' },
    ]),
    sidebar: sidebarNav(conversations.map(preview).join('')),
    heading: `<div class="contact">${avatar(chat.initials, chat.hue)}<b>${chat.name}</b></div>`,
    body: `<div class="thread"><time>${chat.time}</time>${chat.messages.map(bubble).join('')}</div>`,
    footer: `<form class="composer" data-form="message"><input id="message-input" placeholder="Message" aria-label="Message" autocomplete="off"><button aria-label="Send">${symbol('send', 2)}</button></form>`,
  };
}

const scrollDown = () => {
  const body = $('[data-window="messages"] .body');
  if (body) body.scrollTop = body.scrollHeight;
};

const menus = () => ({
  File: item('New Message', 'messages:compose', '', { keys: '⌘N', icon: 'compose' }),
  afterView: {
    Conversation: conversations
      .map((chat, i) =>
        item(chat.name, 'messages:open', chat.id, {
          keys: `⌘${i + 1}`,
          checked: chat.id === selected,
        }),
      )
      .join(''),
  },
});

export const messages = {
  render,
  menus,
  init: () =>
    registerActions({
      'messages:open': (id) => {
        selected = id;
        renderWindow('messages');
        scrollDown();
      },
      'messages:compose': () => $('#message-input').focus(),
    }),
  submit(form) {
    const text = $('input', form).value.trim();
    if (!text) return;
    current().messages.push(['out', text]);
    current().time = 'Now';
    renderWindow('messages');
    scrollDown();
    $('.thread .bubble:last-child').classList.add('new');
    $('#message-input').focus();
  },
};
