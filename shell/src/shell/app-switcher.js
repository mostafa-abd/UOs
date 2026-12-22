import { $ } from '../core/dom.js';
import { appName, iconFor } from '../data/apps.js';
import { openWindow, windows } from './windows.js';

/** Hold Alt or Ctrl and press ` to step through open apps. Release to switch. */
let order = [];
let index = 0;

function render() {
  $('#switcher').innerHTML = order
    .map(
      (id, i) =>
        `<div class="${i === index ? 'selected' : ''}">${iconFor(id)}<span>${appName(id)}</span></div>`,
    )
    .join('');
}

export function initAppSwitcher() {
  const panel = $('#switcher');
  document.addEventListener('keydown', (event) => {
    if (event.code !== 'Backquote' || !(event.altKey || event.ctrlKey) || !windows.size) return;
    event.preventDefault();
    if (panel.hidden) {
      order = [...windows].sort((a, b) => b[1].order - a[1].order).map(([id]) => id);
      index = 0;
      panel.hidden = false;
    }
    index = (index + (event.shiftKey ? order.length - 1 : 1)) % order.length;
    render();
  });
  document.addEventListener('keyup', (event) => {
    if (panel.hidden || !['Alt', 'Control'].includes(event.key)) return;
    panel.hidden = true;
    openWindow(order[index]);
  });
  addEventListener('blur', () => (panel.hidden = true));
}
